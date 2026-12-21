//! Nonblocking miner observations, measured over monotonic intervals.
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    fs,
    path::Path,
    process::Command,
    sync::{atomic::Ordering, Arc},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const WINDOWS: [u64; 4] = [60, 900, 3600, 21600];
type History = VecDeque<(f64, Vec<u64>)>;

// Interpolate the single interval straddling the window boundary.
fn rates(h: &History, window: f64) -> Vec<f64> {
    let (end, last) = h.back().unwrap();
    let start = (end - window).max(h[0].0);
    let i = h.partition_point(|(s, _)| *s <= start).saturating_sub(1);
    let (t, a) = &h[i];
    let (u, b) = &h[(i + 1).min(h.len() - 1)];
    let fraction = if u > t { (start - t) / (u - t) } else { 0. };
    last.iter()
        .enumerate()
        .map(|(k, count)| {
            if *end <= start {
                0.
            } else {
                (count.saturating_sub(a[k]) as f64 - fraction * b[k].saturating_sub(a[k]) as f64)
                    / (end - start)
            }
        })
        .collect()
}

fn parse_gpu(line: &str) -> Option<Value> {
    let p: Vec<_> = line.split(',').map(str::trim).collect();
    if p.len() < 10 {
        return None;
    }
    let bus = u32::from_str_radix(p[2].split(':').nth(1)?, 16).ok()?;
    let n = |i: usize| p.get(i)?.parse::<f64>().ok();
    // HiveOS and the terminal dashboard require a numeric fan field. The
    // owner requests 0 when NVIDIA reports N/A; do not invent a support flag.
    let fan = n(4).unwrap_or(0.);
    Some(
        json!({"index":p[0].parse::<usize>().ok()?,"name":p[1],"bus":bus,"pci":p[2],
        "temp":n(3),"fan":fan,"power":n(5),"core":n(6),"memory":n(7),"used":n(8),"total":n(9),
        "voltage":n(10),"offset":null}),
    )
}

fn sensors(devices: &[usize]) -> Vec<Value> {
    let fields="index,name,pci.bus_id,temperature.gpu,fan.speed,power.draw,clocks.gr,clocks.mem,memory.used,memory.total";
    let mut rows = vec![];
    static NO_VOLTAGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    for extra in [",voltage.graphics", ""] {
        if !extra.is_empty() && NO_VOLTAGE.load(Ordering::Relaxed) {
            continue;
        }
        if let Ok(out) = Command::new("timeout")
            .args([
                "3",
                "nvidia-smi",
                &format!("--query-gpu={fields}{extra}"),
                "--format=csv,noheader,nounits",
            ])
            .output()
        {
            if !extra.is_empty()
                && String::from_utf8_lossy(&out.stdout).contains("not a valid field")
            {
                NO_VOLTAGE.store(true, Ordering::Relaxed);
            }
            if out.status.success() {
                rows = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(parse_gpu)
                    .collect();
                break;
            }
        }
    }
    rows.sort_by_key(|r| r["pci"].as_str().unwrap_or_default().to_owned());
    devices
        .iter()
        .map(|&i| rows.get(i).cloned().unwrap_or(Value::Null))
        .collect()
}

fn publish(path: &Path, data: &Value) -> std::io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec(data)?)?;
    fs::rename(temp, path)
}

pub fn start(stats: Arc<super::MinerStats>, devices: Vec<usize>) {
    thread::spawn(move || {
        let period = std::env::var("Z0_RATE_SECS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(10)
            .clamp(1, 60);
        let path = std::env::var_os("Z0_STATS_FILE");
        let started = Instant::now();
        let mut h = History::new();
        let n = stats.hive_hashes.len();
        let devices = if devices.is_empty() {
            (0..n).collect()
        } else {
            devices
        };
        let mut gpus = vec![Value::Null; n];
        let mut hs = vec![0.; n];
        let mut averages = vec![hs.clone(); 4];
        let mut next = started;
        let mut next_hardware = started;
        let mut sample = started;
        let mut failed = false;
        loop {
            if next >= sample {
                let counts = stats
                    .hive_hashes
                    .iter()
                    .map(|c| c.load(Ordering::Relaxed))
                    .collect();
                h.push_back((started.elapsed().as_secs_f64(), counts));
                let end = h.back().unwrap().0;
                while h.len() > 2 && h[1].0 <= end - 21600. {
                    h.pop_front();
                }
                if h.len() > 1 {
                    hs = rates(&h, end - h[h.len() - 2].0);
                }
                averages = WINDOWS.iter().map(|w| rates(&h, *w as f64)).collect();
                sample += Duration::from_secs(period);
            }
            if next_hardware <= Instant::now() {
                gpus = sensors(&devices);
                next_hardware = Instant::now() + Duration::from_secs(30);
            }
            let mut data = super::monitor::snapshot();
            let field = |k: &str| gpus.iter().map(|r| r[k].clone()).collect::<Vec<_>>();
            data["timestamp"] = json!(SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs());
            data["uptime"] = json!(started.elapsed().as_secs());
            data["hs"] = json!(hs);
            data["hs_units"] = json!("hs");
            data["averages"] = json!(averages);
            data["complete"] =
                json!(WINDOWS.map(|w| h.back().unwrap().0 - h.front().unwrap().0 >= w as f64));
            data["gpus"] = json!(gpus);
            data["algo"] = json!("qpow");
            data["bus_numbers"] = json!(field("bus"));
            data["temp"] = json!(field("temp"));
            data["fan"] = json!(field("fan"));
            if let Some(path) = &path {
                if let Err(e) = publish(Path::new(path), &data) {
                    if !failed {
                        super::ui::event(format!("Statistics write error: {e}"));
                    }
                    failed = true;
                } else {
                    failed = false;
                }
            }
            super::ui::update(data);
            next += Duration::from_secs(1);
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_partial_and_full_windows() {
        let h = History::from([
            (0., vec![0, 0]),
            (50., vec![100, 200]),
            (80., vec![400, 500]),
        ]);
        assert_eq!(rates(&h, 60.), vec![6., 7.]);
        assert_eq!(rates(&h, 900.), vec![5., 6.25]);
    }
    #[test]
    fn unavailable_fan_is_reported_as_zero() {
        let r =
            parse_gpu("1, RTX, 00000000:2D:00.0, 70, [N/A], 60, 1700, 7001, 512, 12288").unwrap();
        assert_eq!(r["bus"], 45);
        assert_eq!(r["fan"], 0.0);
    }

    #[test]
    fn measured_fan_speed_is_preserved() {
        let r = parse_gpu("1, RTX, 00000000:2D:00.0, 70, 47, 60, 1700, 7001, 512, 12288").unwrap();
        assert_eq!(r["fan"], 47.0);
    }
}
