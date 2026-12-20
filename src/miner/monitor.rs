//! MeGaMiNeR runtime counters and bounded, off-thread diagnostic output.
use serde_json::{json, Value};
use std::{
    io::Write,
    sync::{mpsc, LazyLock, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Default)]
struct State {
    pool: String,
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
    totals: [u64; 2],
    position: u64,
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
    json!({"pool":s.pool,"rig":s.rig,"worker":s.worker,"engine":s.engine,
        "connected":s.since.is_some(),"connection_secs":age(s.since),"job_age":age(s.job),
        "share_age":age(s.accepted),"latency_ms":s.latency,"difficulty":s.difficulty,
        "fee":format!("2% {phase}"),"developer_ar":&s.ar[1][..2],"developer_stale":s.ar[1][2],
        "active_ms":s.totals,"cycle_ms":s.position,"blocks":s.blocks,"stale":s.ar[0][2],
        "ar":&s.ar[0][..2],"gpu_ar":s.gpu,"gpu_unassigned":s.unknown,
        "pool_10m":s.rates[0],"pool_1h":s.rates[1]})
}
pub fn clock(t: [u64; 2], pos: u64) {
    let mut s = STATE.lock().unwrap();
    s.totals = t;
    s.position = pos;
}
pub fn init(pool: &str, account: &str, n: usize, engine: String, enabled: bool) {
    let (worker, rig) = account.split_once('.').unwrap_or((account, ""));
    *STATE.lock().unwrap() = State {
        worker: worker.into(),
        rig: rig.into(),
        pool: pool.into(),
        engine,
        gpu: vec![[0; 4]; n],
        enabled,
        ..Default::default()
    };
    if !enabled || !worker.chars().all(|c| c.is_ascii_alphanumeric()) {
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
pub fn connected(dev: bool) {
    let mut s = STATE.lock().unwrap();
    s.since = Some(Instant::now());
    s.dev = dev;
    s.latency = None;
    s.difficulty = None;
    s.job = None;
}
pub fn offline() {
    let mut s = STATE.lock().unwrap();
    s.since = None;
    s.dev = false;
}
pub fn job(id: u64, target: primitive_types::U512) {
    let d = primitive_types::U512::MAX
        .to_string()
        .parse::<f64>()
        .unwrap()
        / target.to_string().parse::<f64>().unwrap();
    {
        let mut s = STATE.lock().unwrap();
        s.job = Some(Instant::now());
        s.difficulty = Some(d);
    }
    log::info!("JOB #{id}  height N/A  difficulty {d:.3}");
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
pub fn ack(dev: bool, id: u64, sent: Option<(Option<usize>, Instant)>, ok: bool, reason: &str) {
    let stale = !ok && reason.to_ascii_lowercase().contains("stale");
    let gpu = sent.and_then(|p| p.0);
    let latency = sent.map(|p| p.1.elapsed().as_secs_f64() * 1000.);
    {
        let mut s = STATE.lock().unwrap();
        s.credit(dev, gpu, ok, stale);
        s.latency = latency;
    }
    let label = if ok {
        "ACCEPTED"
    } else if stale {
        "STALE"
    } else {
        "REJECTED"
    };
    log::info!(
        "{label} {} job #{id} GPU {} {} {reason}",
        if dev { "developer" } else { "user" },
        gpu.map(|i| i.to_string()).unwrap_or_else(|| "N/A".into()),
        latency
            .map(|ms| format!("{ms:.1} ms"))
            .unwrap_or_else(|| "N/A".into())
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
