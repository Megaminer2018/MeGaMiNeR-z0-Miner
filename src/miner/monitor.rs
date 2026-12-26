//! MeGaMiNeR runtime counters and bounded, off-thread diagnostic output.
use serde_json::{json, Value};
use std::{
    io::Write,
    sync::{mpsc, LazyLock, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Default)]
struct State {
    workers: Vec<(String, &'static str)>,
    pool: String,
    transport: &'static str,
    session_endpoint: String,
    rig: String,
    worker: String,
    engine: String,
    since: Option<Instant>,
    job: Option<Instant>,
    accepted: Option<Instant>,
    difficulty: Option<f64>,
    latency: Option<f64>,
    dev: bool,
    enabled: bool,
    ar: [[u64; 3]; 2],
    blocks: [u64; 2],
    gpu: Vec<[u64; 4]>,
    unknown: u64,
    rates: [Option<f64>; 2],
    z0_height: Option<u64>,
    totals: [u64; 2],
    position: u64,
    session_totals: [u64; 2],
    legacy_history: bool,
    accepted_work: [f64; 2],
    gpu_work: Vec<f64>,
}
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
fn age(t: Option<Instant>) -> Option<u64> {
    t.map(|x| x.elapsed().as_secs())
}
pub fn snapshot() -> Value {
    let s = STATE.lock().unwrap();
    let phase = if !s.enabled {
        "inactive"
    } else if s.dev {
        "developer"
    } else {
        "user"
    };
    json!({"workers":s.workers,"pool":if s.since.is_some() && s.dev { &s.session_endpoint } else { &s.pool },"transport":s.transport,"rig":s.rig,"worker":s.worker,"engine":s.engine,
        "connected":s.since.is_some(),"connection_secs":age(s.since),"job_age":age(s.job),
        "share_age":age(s.accepted),"latency_ms":s.latency,"difficulty":s.difficulty,
        "fee":format!("2% {phase}"),"developer_ar":&s.ar[1][..2],"developer_stale":s.ar[1][2],
        "active_ms":s.totals,"cycle_ms":s.position,"session_active_ms":s.session_totals,
        "fee_history_partial":s.legacy_history,"fee_next_ms":super::fee::Schedule::next_developer_ms(s.position),
        "fee_achieved_pct":(s.totals.iter().sum::<u64>()>0).then(||100.*s.totals[1] as f64/s.totals.iter().sum::<u64>() as f64),
        "accepted_target_work":s.accepted_work,"gpu_accepted_target_work":s.gpu_work,
        "gpu_effective_hs":s.gpu_work.iter().map(|w| (s.session_totals[0]>0).then(||w*1000./s.session_totals[0] as f64)).collect::<Vec<_>>(),"blocks":s.blocks,"stale":s.ar[0][2],
        "ar":&s.ar[0][..2],"gpu_ar":s.gpu,"gpu_unassigned":s.unknown,
        "pool_10m":s.rates[0],"pool_1h":s.rates[1],"z0_height":s.z0_height})
}
pub fn workers(states: Vec<(String, &'static str)>) {
    let mut state = STATE.lock().unwrap();
    if state.workers != states {
        for (id, status) in &states {
            if *status != "available" {
                log::warn!("Mining worker {id}: {status}");
            }
        }
        state.workers = states;
    }
}
pub fn clock(t: [u64; 2], pos: u64, session: [u64; 2], legacy: bool) {
    let mut s = STATE.lock().unwrap();
    s.totals = t;
    s.position = pos;
    s.session_totals = session;
    s.legacy_history = legacy;
}
pub fn init(pool: &str, account: &str, n: usize, engine: String, enabled: bool, official: bool) {
    let (worker, rig) = account.split_once('.').unwrap_or((account, ""));
    *STATE.lock().unwrap() = State {
        worker: worker.into(),
        rig: rig.into(),
        pool: pool.into(),
        engine,
        gpu: vec![[0; 4]; n],
        gpu_work: vec![0.; n],
        enabled,
        ..Default::default()
    };
    if official {
        std::thread::spawn(|| loop {
            let height = ureq::get("https://pool.z0.network/api/stats")
                .timeout(Duration::from_secs(5))
                .call()
                .ok()
                .and_then(|r| r.into_string().ok())
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|data| z0_pool_height(&data));
            STATE.lock().unwrap().z0_height = height;
            std::thread::sleep(Duration::from_secs(30));
        });
    }
    if !official || !worker.chars().all(|c| c.is_ascii_alphanumeric()) {
        return;
    }
    let url = format!("https://pool.z0.network/api/miner/{worker}");
    let rig = rig.to_owned();
    std::thread::spawn(move || loop {
        let data = ureq::get(&url)
            .timeout(Duration::from_secs(8))
            .call()
            .ok()
            .and_then(|r| r.into_string().ok())
            .and_then(|r| serde_json::from_str::<Value>(&r).ok());
        let row = data
            .as_ref()
            .and_then(|d| d["rigs"].as_array())
            .and_then(|rows| rows.iter().find(|r| r["rig"] == rig && r["algo"] == "qpow"));
        STATE.lock().unwrap().rates =
            ["hashrate", "hashrate_1h"].map(|k| row.and_then(|r| r[k].as_f64()));
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn z0_pool_height(data: &Value) -> Option<u64> {
    let z0 = &data["z0"];
    if z0["ok"] != true || z0["stale"] != false {
        return None;
    }
    z0["height"].as_u64()
}
pub fn connected(dev: bool, transport: &'static str, endpoint: &str) {
    let mut s = STATE.lock().unwrap();
    s.since = Some(Instant::now());
    s.dev = dev;
    s.transport = transport;
    s.session_endpoint = endpoint.to_owned();
    s.latency = None;
    s.difficulty = None;
    s.job = None;
}
pub fn offline() {
    let mut s = STATE.lock().unwrap();
    s.since = None;
    s.dev = false;
}
pub(super) fn compact_difficulty(d: Option<f64>) -> String {
    let Some(d) = d.filter(|d| d.is_finite() && *d >= 0.0) else {
        return "N/A".into();
    };
    for (scale, suffix) in [(1e12, "T"), (1e9, "G"), (1e6, "M"), (1e3, "K")] {
        if d >= scale {
            return format!("{:.3}{suffix}", d / scale);
        }
    }
    format!("{d:.3}")
}

fn job_event(id: u64, difficulty: f64) -> String {
    format!(
        "JOB #{id}  difficulty {}",
        compact_difficulty(Some(difficulty))
    )
}

// Local estimate from the actual 512-bit target and strict hash < target
// comparator, assuming uniform output. This is not a pool-reconciled work measure.
fn target_work(target: primitive_types::U512) -> f64 {
    primitive_types::U512::MAX
        .to_string()
        .parse::<f64>()
        .unwrap()
        / target.to_string().parse::<f64>().unwrap()
}
pub fn job(id: u64, target: primitive_types::U512) {
    let d = target_work(target);
    {
        let mut s = STATE.lock().unwrap();
        s.job = Some(Instant::now());
        s.difficulty = Some(d);
    }
    log::info!("{}", job_event(id, d));
}
pub fn hardware(i: Option<usize>) {
    if let Some(row) = i.and_then(|i| {
        STATE.lock().unwrap().gpu.get_mut(i).map(|r| {
            r[3] += 1;
            r[3]
        })
    }) {
        log::error!("HARDWARE GPU {i:?} device lost ({row})");
    }
}
pub fn block(z0: bool) {
    STATE.lock().unwrap().blocks[(!z0) as usize] += 1;
}
impl State {
    fn credit(&mut self, dev: bool, gpu: Option<usize>, ok: bool, stale: bool) {
        let i = (!ok) as usize;
        let row = &mut self.ar[dev as usize];
        row[i] += 1;
        row[2] += stale as u64;
        if dev {
            return;
        }
        if ok {
            self.accepted = Some(Instant::now());
        }
        if let Some(r) = gpu.and_then(|g| self.gpu.get_mut(g)) {
            r[i] += 1;
            r[2] += stale as u64;
        } else {
            self.unknown += 1;
        }
    }
}
pub fn ack(dev: bool, id: u64, sent: super::Receipt, ok: bool, reason: &str) {
    let stale = !ok && reason.to_ascii_lowercase().contains("stale");
    let gpu = sent.0;
    let latency = sent.1.elapsed().as_secs_f64() * 1000.;
    {
        let mut s = STATE.lock().unwrap();
        s.credit(dev, gpu, ok, stale);
        if ok {
            let work = target_work(sent.2);
            s.accepted_work[dev as usize] += work;
            if !dev {
                if let Some(w) = gpu.and_then(|i| s.gpu_work.get_mut(i)) {
                    *w += work;
                }
            }
        }
        s.latency = Some(latency);
    }
    let label = if ok {
        "ACCEPTED"
    } else if stale {
        "STALE"
    } else {
        "REJECTED"
    };
    log::info!(
        "{label} {} job #{id} GPU {} {} diff {} {reason}",
        if dev { "developer" } else { "user" },
        gpu.map(|i| i.to_string()).unwrap_or_else(|| "N/A".into()),
        format!("{latency:.1} ms"),
        compact_difficulty(Some(target_work(sent.2)))
    );
}
pub fn logger() {
    let (tx, rx) = mpsc::sync_channel::<String>(1024);
    std::thread::spawn(move || {
        let path = std::env::var_os("Z0_LOG_FILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "megaminer-z0.log".into());
        let open = || {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .ok()
        };
        let mut file = open();
        if file.is_none() {
            eprintln!("Cannot open diagnostic log {}", path.display());
        }
        for text in rx {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if file
                .as_ref()
                .and_then(|f| f.metadata().ok())
                .is_some_and(|m| m.len() > 4 * 1024 * 1024)
            {
                if std::fs::rename(&path, path.with_extension("log.1")).is_ok() {
                    file = open();
                }
            }
            if let Some(f) = &mut file {
                let _ = writeln!(f, "{ts} {text}");
            }
            super::ui::event(text);
        }
    });
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .filter_module("cuda_engine", log::LevelFilter::Warn)
        .filter_module("gpu_engine", log::LevelFilter::Warn)
        .format(move |_, r| {
            let line = format!("{}", r.args()).replace(char::is_control, " ");
            let _ = tx.try_send(if r.level() <= log::Level::Warn {
                format!("{} {line}", r.level())
            } else {
                line
            });
            Ok(())
        })
        .init();
}

#[cfg(test)]
mod pool_stats_tests {
    use super::*;

    #[test]
    fn difficulty_is_compact_and_job_events_do_not_invent_height() {
        assert_eq!(compact_difficulty(Some(2_147_483_648.0)), "2.147G");
        assert_eq!(compact_difficulty(Some(3_037_000_500.0)), "3.037G");
        assert_eq!(compact_difficulty(Some(4_294_967_296.0)), "4.295G");
        let event = job_event(7, 3_037_000_500.0);
        assert_eq!(event, "JOB #7  difficulty 3.037G");
        assert!(!event.contains("height"));
    }

    #[test]
    fn reads_only_confirmed_fresh_pool_tip_height() {
        let data = json!({"z0":{"ok":true,"stale":false,"height":32778}});
        assert_eq!(z0_pool_height(&data), Some(32778));
    }

    #[test]
    fn rejects_missing_failed_or_stale_pool_tip() {
        for data in [
            json!({"z0":{"ok":false,"stale":false,"height":32778}}),
            json!({"z0":{"ok":true,"stale":true,"height":32778}}),
            json!({"z0":{"ok":true,"stale":false}}),
            json!({}),
        ] {
            assert_eq!(z0_pool_height(&data), None);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_ledgers() {
        let mut s = State {
            gpu: vec![[0; 4]; 2],
            ..Default::default()
        };
        s.credit(false, Some(1), true, false);
        s.credit(true, Some(1), true, false);
        s.credit(false, Some(0), false, true);
        s.credit(true, Some(0), false, false);
        assert_eq!(s.ar, [[1, 1, 1], [1, 1, 0]]);
        assert_eq!(s.gpu, [[0, 1, 1, 0], [1, 0, 0, 0]]);
    }
}
