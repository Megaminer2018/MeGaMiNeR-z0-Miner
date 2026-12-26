//! z0-miner client: receives pool jobs and runs Quantus engines (CPU, CUDA, wgpu) over the low
//! half of the nonce with the high half fixed to the job's z0 commitment.
//!
//! The pool server builds the same sources: keep them free of pool-only dependencies.
//! `crate::proto`, `crate::tls` and `crate::nonce_with_prefix` are all they may use from the
//! crate root.

mod banner;
#[path = "miner/bench.rs"]
pub mod bench;
#[path = "miner/cli.rs"]
pub mod cli;
#[path = "miner/endpoint.rs"]
pub mod endpoint;
mod pool_link;
use pool_link::{Link, Route};
#[path = "miner/engines.rs"]
pub mod engines;
mod fee;
mod health;
use std::sync::Mutex;
use std::time::Instant;
mod monitor;
mod telemetry;
mod ui;

fn device() -> Option<usize> {
    #[cfg(feature = "cuda")]
    return engine_cuda::hive_device_index();
    #[cfg(not(feature = "cuda"))]
    None
}

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock, Weak};
use std::time::Duration;

use engine_cpu::{EngineRange, EngineStatus, JobIdCancelCheck, MinerEngine};
use pow_core::JobContext;
use primitive_types::U512;
use rand::RngCore;
use tokio::sync::mpsc;

use crate::nonce_with_prefix;
use crate::proto::{self, PoolJob, PoolMessage};

#[derive(Debug)]
struct ActiveJob {
    job_id: u64,
    pre_hash: [u8; 32],
    prefix: [u8; 32],
    share_target: U512,
    connection_epoch: u64,
    valid: AtomicBool,
}

impl ActiveJob {
    fn parse(j: &PoolJob, connection_epoch: u64) -> Option<Self> {
        let share_target = U512::from_big_endian(&proto::hex64(&j.share_target)?);
        if share_target.is_zero() {
            return None;
        }
        Some(Self {
            job_id: j.job_id,
            pre_hash: proto::hex32(&j.pre_hash)?,
            prefix: proto::hex32(&j.nonce_prefix)?,
            share_target,
            connection_epoch,
            valid: AtomicBool::new(true),
        })
    }

    fn same_work(&self, other: &Self) -> bool {
        self.job_id == other.job_id
            && self.pre_hash == other.pre_hash
            && self.prefix == other.prefix
            && self.share_target == other.share_target
    }
}

#[derive(Default)]
pub struct MinerStats {
    pub hashes: AtomicU64,
    pub hive_hashes: Vec<AtomicU64>,
    pub shares_sent: AtomicU64,
    pub shares_accepted: AtomicU64,
    pub shares_rejected: AtomicU64,
    pub quantus_blocks: AtomicU64,
    pub z0_blocks: AtomicU64,
}

struct Shared {
    // Includes repeat announcements that intentionally keep the active search running.
    job_announcements: AtomicU64,
    job: RwLock<Option<Arc<ActiveJob>>>,
    /// Bumped on every new job; engines cancel when it changes.
    generation: AtomicU64,
    /// Set when Workers is dropped: workers leave.
    stop: AtomicBool,
    health: Vec<Mutex<health::Worker>>,
    activity: Mutex<health::Activity>,
}

impl Shared {
    fn set_job(&self, job: Option<Arc<ActiveJob>>) {
        let mut active = self.job.write().unwrap();
        if let Some(incoming) = &job {
            self.job_announcements.fetch_add(1, Ordering::Relaxed);
            if active
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, incoming))
            {
                return;
            }
        }
        // Publish the job and its generation under the same lock so a worker
        // cannot tag an old job with the replacement's generation.
        self.generation.fetch_add(1, Ordering::SeqCst);
        *active = job;
    }
}

struct Share {
    device: Option<usize>,
    job: Arc<ActiveJob>,
    nonce: [u8; 64],
}

/// The worker threads, one per engine handle. They outlive pool connections: GPU engines bind
/// device state to the thread that first used it, and the CUDA engine does not survive that
/// thread exiting (seen on Windows: CUDA_ERROR_NOT_INITIALIZED on the next thread), so a
/// reconnect must reuse the same threads.
pub struct Workers {
    fee: fee::Schedule,
    shared: Arc<Shared>,
    shares: mpsc::UnboundedReceiver<Share>,
    connection_epoch: u64,
}

impl Workers {
    pub fn spawn(engines: Vec<Arc<dyn MinerEngine>>, stats: Arc<MinerStats>) -> Self {
        let mut health: Vec<Mutex<health::Worker>> = engines
            .iter()
            .map(|engine| {
                Mutex::new(health::Worker {
                    identity: engine.name().to_owned(),
                    ..Default::default()
                })
            })
            .collect();
        #[cfg(feature = "cuda")]
        if let Some(cuda) = engines
            .iter()
            .find_map(|e| e.as_any().downcast_ref::<engine_cuda::CudaEngine>())
        {
            health.extend(cuda.unavailable.iter().map(|id| {
                Mutex::new(health::Worker {
                    identity: id.clone(),
                    failed: true,
                    ..Default::default()
                })
            }));
        }
        let shared = Arc::new(Shared {
            job: RwLock::new(None),
            generation: AtomicU64::new(0),
            job_announcements: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            health,
            activity: Default::default(),
        });
        let (share_tx, shares) = mpsc::unbounded_channel();
        #[cfg(feature = "cuda")]
        let mut next_cuda = 0;
        for (slot, engine) in engines.into_iter().enumerate() {
            let (shared, tx, stats) = (shared.clone(), share_tx.clone(), stats.clone());
            #[cfg(feature = "cuda")]
            let binding = engine.as_any().is::<engine_cuda::CudaEngine>().then(|| {
                let i = next_cuda;
                next_cuda += 1;
                i
            });
            std::thread::spawn(move || {
                #[cfg(feature = "cuda")]
                if let Some(index) = binding {
                    let cuda = engine
                        .as_any()
                        .downcast_ref::<engine_cuda::CudaEngine>()
                        .unwrap();
                    shared.health[slot].lock().unwrap().identity = cuda.bind_worker(index);
                }
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    worker(engine, &shared, slot, tx, stats)
                }));
                if result.is_err() {
                    log::error!("Worker {slot} exited unexpectedly");
                }
                shared.health[slot].lock().unwrap().failed = true;
            });
        }
        Self {
            shared,
            shares,
            connection_epoch: 0,
            fee: Default::default(),
        }
    }

    /// No pool connection: stop searching and forget shares of the old connection's jobs.
    fn idle(&mut self) {
        self.connection_epoch = self.connection_epoch.wrapping_add(1);
        self.shared.set_job(None);
        self.shared
            .activity
            .lock()
            .unwrap()
            .reset(self.connection_epoch);
        while self.shares.try_recv().is_ok() {}
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
    }
}

fn worker(
    engine: Arc<dyn MinerEngine>,
    shared: &Shared,
    slot: usize,
    shares: mpsc::UnboundedSender<Share>,
    stats: Arc<MinerStats>,
) {
    // Nonces per `search_range` call. The engines report their hash count only when a call
    // returns, so the range is searched in slices of about one second: the hashrate display
    // then follows the device instead of jumping between zero and a multiple.
    let health = &shared.health[slot];
    let mut failures = 0u32;
    let mut last_failure = None::<Instant>;
    let mut slice: u64 = 1 << 16;
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
        let (job, generation) = {
            let active = shared.job.read().unwrap();
            (active.clone(), shared.generation.load(Ordering::SeqCst))
        };
        let Some(job) = job else {
            health.lock().unwrap().since_progress = None;
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let ctx = JobContext {
            header: job.pre_hash,
            difficulty: U512::MAX / job.share_target,
            target: job.share_target,
        };
        let mut low = [0u8; 32];
        rand::rng().fill_bytes(&mut low);
        let mut start = nonce_with_prefix(&job.prefix, &low);
        let end = nonce_with_prefix(&job.prefix, &[0xff; 32]);
        let cancel = JobIdCancelCheck {
            current_job_id: &shared.generation,
            my_job_id: generation,
        };
        loop {
            let slice_end = start.saturating_add(U512::from(slice - 1)).min(end);
            let t0 = std::time::Instant::now();
            health.lock().unwrap().since_progress.get_or_insert(t0);
            let result = engine.search_range(
                &ctx,
                EngineRange {
                    start,
                    end: slice_end,
                },
                &cancel,
            );
            let count = match &result {
                EngineStatus::Exhausted { hash_count }
                | EngineStatus::Cancelled { hash_count }
                | EngineStatus::Found { hash_count, .. }
                | EngineStatus::Running { hash_count } => *hash_count,
                EngineStatus::DeviceLost { .. } => 0,
            };
            if count > 0 {
                let mut state = health.lock().unwrap();
                state.since_progress = None;
                state.retrying = false;
                shared
                    .activity
                    .lock()
                    .unwrap()
                    .complete(job.connection_epoch, t0, Instant::now());
                if last_failure.is_some_and(|at| at.elapsed() >= Duration::from_secs(60)) {
                    failures = 0;
                }
            }
            match result {
                EngineStatus::Exhausted { hash_count } if slice_end < end => {
                    stats.record_hashes(hash_count);
                    start = slice_end + U512::one();
                    let secs = t0.elapsed().as_secs_f64();
                    if secs < 0.5 && slice < 1 << 40 {
                        slice *= 2;
                    } else if secs > 2.0 && slice > 1 << 10 {
                        slice /= 2;
                    }
                }
                EngineStatus::Found {
                    candidate,
                    hash_count,
                    ..
                } => {
                    // The search resumes right after the hit, so only the nonces up to it are
                    // new work (GPU engines count the whole launch).
                    stats.record_hashes(bench::found_progress(start, candidate.nonce, hash_count));
                    // Engines may only vary the low half; never send a nonce off the prefix.
                    if candidate.work[..32] == job.prefix {
                        let _ = shares.send(Share {
                            device: device(),
                            job: job.clone(),
                            nonce: candidate.work,
                        });
                    }
                    if candidate.nonce >= end {
                        break;
                    }
                    start = candidate.nonce + U512::one();
                }
                EngineStatus::Exhausted { hash_count } | EngineStatus::Cancelled { hash_count } => {
                    stats.record_hashes(hash_count);
                    break;
                }
                EngineStatus::DeviceLost { .. } => {
                    monitor::hardware(device());
                    failures += 1;
                    let identity = {
                        let mut state = health.lock().unwrap();
                        state.retrying = true;
                        state.identity.clone()
                    };
                    log::error!(
                        "{} device {identity} lost; failure {failures}",
                        engine.name()
                    );
                    if failures > 3 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(1 << (failures - 1)));
                    if shared.stop.load(Ordering::SeqCst) {
                        return;
                    }
                    #[cfg(feature = "cuda")]
                    if let Some(cuda) = engine.as_any().downcast_ref::<engine_cuda::CudaEngine>() {
                        cuda.retry_worker();
                    }
                    last_failure = Some(Instant::now());
                    break;
                }
                EngineStatus::Running { .. } => {}
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct NoWorkers;
impl std::fmt::Display for NoWorkers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("All mining workers failed or stalled; supervisor restart required")
    }
}
impl std::error::Error for NoWorkers {}

/// Connect to the pool and mine until the connection fails (the workers stop with it).
pub async fn run(
    pool: SocketAddr,
    fingerprint: &str,
    token: &str,
    account: &str,
    engines: Vec<Arc<dyn MinerEngine>>,
    stats: Arc<MinerStats>,
) -> anyhow::Result<()> {
    let mut workers = Workers::spawn(engines, stats.clone());
    run_with(&mut workers, pool, fingerprint, token, account, stats).await
}

/// Connect to the pool and mine on existing workers until the connection fails. The workers
/// are left idle and can be used for the next connection.
pub async fn run_with(
    workers: &mut Workers,
    pool: SocketAddr,
    fingerprint: &str,
    token: &str,
    account: &str,
    stats: Arc<MinerStats>,
) -> anyhow::Result<()> {
    run_route(
        workers,
        Route::Quic(pool, fingerprint, token),
        account,
        stats,
    )
    .await
}
async fn run_route(
    workers: &mut Workers,
    route: Route<'_>,
    account: &str,
    stats: Arc<MinerStats>,
) -> anyhow::Result<()> {
    workers.idle();
    let shared = workers.shared.clone();
    let result = tokio::select! {
        result = session(workers, route, account, stats) => result,
        () = supervise(&shared) => Err(NoWorkers.into()),
    };
    workers
        .fee
        .credit(workers.shared.activity.lock().unwrap().take_ms(), true);
    monitor::offline();
    workers.idle();
    result
}

// This timer remains runnable during a blocked pool write, handshake or read.
async fn supervise(shared: &Shared) {
    loop {
        let now = Instant::now();
        let states: Vec<_> = shared
            .health
            .iter()
            .map(|slot| {
                let state = slot.lock().unwrap();
                (state.identity.clone(), state.status(now))
            })
            .collect();
        let all_failed = !states.is_empty()
            && states
                .iter()
                .all(|(_, s)| matches!(*s, "stalled" | "failed"));
        monitor::workers(states);
        if all_failed {
            return;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn session(
    workers: &mut Workers,
    route: Route<'_>,
    account: &str,
    stats: Arc<MinerStats>,
) -> anyhow::Result<()> {
    let (label, address) = match &route {
        Route::Quic(addr, _, _) => ("QUIC/UDP", addr.to_string()),
        Route::Stratum(url, _) => (
            if url.scheme() == "stratum+tcp" {
                "Stratum/TCP"
            } else {
                "Stratum/TLS"
            },
            url.to_string(),
        ),
    };
    let mut link = Link::connect(route, account).await?;
    let dev = workers.fee.dev;
    monitor::connected(dev, label, &address);
    log::info!(
        "CONNECTED {} via {}",
        if dev { "developer" } else { "user" },
        label
    );
    let mut pending = SharePipeline::default();
    let mut deadline = tokio::time::Instant::now();
    let opened = std::time::Instant::now();
    let shared = workers.shared.clone();
    let share_rx = &mut workers.shares;
    let connection_epoch = workers.connection_epoch;
    // Track identities while workers or queued shares still refer to them. Weak
    // entries avoid retaining every job seen during a long-lived connection.
    let mut jobs: HashMap<u64, Weak<ActiveJob>> = HashMap::new();
    loop {
        tokio::select! {
            _=tokio::time::sleep_until(deadline) => {
                workers.fee.credit(shared.activity.lock().unwrap().take_ms(), false);
                deadline=tokio::time::Instant::now()+workers.fee.remaining();
                if workers.fee.changed {return Ok(());}
                if workers.fee.waiting() && opened.elapsed()>Duration::from_secs(12){anyhow::bail!("no developer job");}
            },
            event = link.receive() => { let (msg,clean)=event?; match msg {
                PoolMessage::Job(j) => match ActiveJob::parse(&j, connection_epoch) {
                    Some(job) => {
                        log::debug!("job {} prefix {}", job.job_id, &j.nonce_prefix[..16]);
                        if clean {
                            for (id,previous) in &jobs {
                                if *id!=job.job_id {
                                    if let Some(old)=previous.upgrade(){old.valid.store(false,Ordering::SeqCst);}
                                }
                            }
                        }
                        let previous = jobs.get(&job.job_id).and_then(Weak::upgrade);
                        let job = match previous {
                            Some(previous) if previous.same_work(&job) => previous,
                            previous => {
                                if let Some(previous) = previous {
                                    previous.valid.store(false, Ordering::SeqCst);
                                }
                                Arc::new(job)
                            }
                        };
                        jobs.retain(|_, job| job.strong_count() != 0);
                        jobs.insert(job.job_id, Arc::downgrade(&job));
                        link.retain_jobs(|id|jobs.contains_key(id));
                        monitor::job(job.job_id,job.share_target);
                        workers.fee.job();
                        deadline=deadline.min(tokio::time::Instant::now()+workers.fee.remaining());
                        shared.set_job(Some(job));
                    }
                    None => log::warn!("ignoring malformed job {}", j.job_id),
                },
                PoolMessage::ShareAck { job_id, accepted, reason, found } => {
                    let (receipt, next)=pending.ack(job_id);
                    let Some(receipt)=receipt else {
                        log::warn!("ignoring unmatched or duplicate share acknowledgement for job #{job_id}");
                        continue;
                    };
                    monitor::ack(dev,job_id,receipt,accepted,reason.as_deref().unwrap_or(""));
                    if accepted {
                        stats.shares_accepted.fetch_add(1, Ordering::Relaxed);
                    } else {
                        stats.shares_rejected.fetch_add(1, Ordering::Relaxed);
                        log::warn!("share rejected: {}", reason.unwrap_or_default());
                    }
                    for f in found {
                        if f == "quantus" {
                            monitor::block(false);
                            stats.quantus_blocks.fetch_add(1, Ordering::Relaxed);
                            log::info!("share was a Quantus block");
                        } else {
                            monitor::block(true);
                            stats.z0_blocks.fetch_add(1, Ordering::Relaxed);
                            log::info!("share was a z0 block ({f})");
                        }
                    }
                    if let Some(share)=next {
                        stats.shares_sent.fetch_add(1, Ordering::Relaxed);
                        link.submit(share.job.job_id, hex::encode(share.nonce)).await?;
                    }
                }
                _ => anyhow::bail!("unexpected message from pool"),
            }},
            Some(share) = share_rx.recv() => {
                // Older jobs on this connection can still earn credit. Discard
                // only results from another connection or a reassigned job ID.
                if share.job.connection_epoch != connection_epoch || !share.job.valid.load(Ordering::SeqCst) {
                    continue;
                }
                anyhow::ensure!(pending.len()<4096,"pool stopped acknowledging shares");
                if let Some(share)=pending.enqueue(share) {
                    stats.shares_sent.fetch_add(1, Ordering::Relaxed);
                    link.submit(share.job.job_id, hex::encode(share.nonce)).await?;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "miner/tests.rs"]
mod tests;

// MeGaMiNeR modification: mirror upstream progress for HiveOS.
impl MinerStats {
    fn record_hashes(&self, count: u64) {
        self.hashes.fetch_add(count, Ordering::Relaxed);
        #[cfg(feature = "cuda")]
        if !self.hive_hashes.is_empty() {
            if let Some(counter) =
                engine_cuda::hive_device_index().and_then(|i| self.hive_hashes.get(i))
            {
                counter.fetch_add(count, Ordering::Relaxed);
            }
        }
    }
}

// The pool verdict contains a job ID but no nonce/request ID. Keep at most one
// share in flight per job so the originating GPU is unambiguous even when
// results from multiple devices arrive concurrently. Other jobs can remain in
// flight independently because their acknowledgements include their job IDs.
type Receipt = (Option<usize>, std::time::Instant, U512);
#[derive(Default)]
struct SharePipeline {
    in_flight: HashMap<u64, Receipt>,
    queued: HashMap<u64, std::collections::VecDeque<Share>>,
}
impl SharePipeline {
    fn len(&self) -> usize {
        self.in_flight.len() + self.queued.values().map(|q| q.len()).sum::<usize>()
    }
    fn enqueue(&mut self, share: Share) -> Option<Share> {
        let id = share.job.job_id;
        if self.in_flight.contains_key(&id) {
            self.queued.entry(id).or_default().push_back(share);
            None
        } else {
            self.in_flight.insert(
                id,
                (
                    share.device,
                    std::time::Instant::now(),
                    share.job.share_target,
                ),
            );
            Some(share)
        }
    }
    fn ack(&mut self, id: u64) -> (Option<Receipt>, Option<Share>) {
        let receipt = self.in_flight.remove(&id);
        let next = if receipt.is_some() {
            self.queued.get_mut(&id).and_then(|q| {
                while let Some(share) = q.pop_front() {
                    // A queued search may have completed after its job was
                    // invalidated. Preserve the existing stale-job guard.
                    if share.job.valid.load(Ordering::SeqCst) {
                        return Some(share);
                    }
                }
                None
            })
        } else {
            None
        };
        if let Some(ref share) = next {
            self.in_flight.insert(
                id,
                (
                    share.device,
                    std::time::Instant::now(),
                    share.job.share_target,
                ),
            );
        }
        if self.queued.get(&id).is_some_and(|q| q.is_empty()) {
            self.queued.remove(&id);
        }
        (receipt, next)
    }
}

#[cfg(test)]
#[path = "miner/pipeline_tests.rs"]
mod pipeline_tests;
