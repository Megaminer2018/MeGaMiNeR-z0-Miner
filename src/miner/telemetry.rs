//! Nonblocking miner observations, measured over monotonic intervals.
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    env, fs,
    path::Path,
    process::Command,
    sync::{atomic::Ordering, Arc},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[path = "nvidia_read.rs"]
mod nvidia_read;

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
    // HiveOS expects zero when the fan sensor is unavailable.
    let fan = n(4).unwrap_or(0.);
    Some(
        json!({"index":p[0].parse::<usize>().ok()?,"name":p[1],"bus":bus,"pci":p[2],
        "temp":n(3),"fan":fan,"power":n(5),"core":n(6),"memory":n(7),"used":n(8),"total":n(9),
        "voltage":null,"core_lock":null,"core_offset":null,"memory_lock":null,"memory_offset":null,
        "hive_core_config":null,"hive_memory_config":null,
        "power_limit":n(10),"max_core":n(11),"max_memory":n(12),"fan_setting":null,
        "enforced_power_limit":n(13)}),
    )
}

fn hive_oc_values(path: &Path, bus_path: &Path, pci: &str) -> [Option<String>; 8] {
    let Ok(text) = fs::read_to_string(path) else {
        return [None, None, None, None, None, None, None, None];
    };
    let pci_slot = pci.split_once(':').map_or(pci, |(_, slot)| slot);
    let config_index = fs::read_to_string(bus_path).ok().and_then(|text| {
        let value = text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "BUSID_NVIDIA").then_some(value)
        })?;
        value.split_whitespace().position(|bus| {
            let bus = bus.trim_matches(['"', '\'']);
            bus.split_once(':').map_or(bus, |(_, slot)| slot) == pci_slot
        })
    });
    let positional = |key: &str| {
        text.lines()
            .find_map(|line| {
                let (name, value) = line.split_once('=')?;
                (name.trim() == key).then_some(value.trim())
            })
            .map(|value| {
                value
                    .trim_matches(|c| c == '\'' || c == '"' || c == '(' || c == ')')
                    .split_whitespace()
                    .collect::<Vec<_>>()
            })
            .and_then(|xs| match xs.as_slice() {
                [single] => Some(*single),
                _ => config_index.and_then(|i| xs.get(i).copied()),
            })
            .map(|v| v.trim_matches(|c| c == ',' || c == '\'' || c == '"'))
            .filter(|v| !v.is_empty() && *v != "null")
            .map(str::to_owned)
    };
    let clock = positional("CLOCK");
    let (derived_lock, core_offset) = clock.as_ref().map_or((None, None), |value| {
        match value.parse::<f64>() {
            // HiveOS documents values above 500 MHz as a locked core clock,
            // and values below 499 MHz as a core offset. Preserve the
            // undocumented 499/500 boundary as unknown.
            Ok(n) if n > 500. => (Some(value.clone()), None),
            Ok(n) if n < 499. => (None, Some(value.clone())),
            _ => (None, None),
        }
    });
    // HiveOS writes the independent lock controls as LCLOCK and LMEM. These
    // must take precedence over interpreting CLOCK/MEM offset fields.
    let core_lock = positional("LCLOCK").or(derived_lock);
    let memory = positional("MEM");
    let memory_lock = positional("LMEM");
    let power = positional("PLIMIT");
    let fan = positional("FAN");
    // Preserve configured locks and offsets as four distinct values.
    [
        clock,
        core_lock,
        core_offset,
        memory,
        memory_lock,
        positional("MEM"),
        fan,
        power,
    ]
}

fn attach_hive_oc(rows: &mut [Value]) {
    let path = std::env::var_os("Z0_HIVE_NVIDIA_OC_CONF")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/hive-config/nvidia-oc.conf".into());
    let bus_path = std::env::var_os("Z0_HIVE_BUSID_CONF")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/hive-config/busid.conf".into());
    for row in rows.iter_mut() {
        let pci = row["pci"].as_str().unwrap_or_default();
        let [hive_core_config, core_lock, core_offset, hive_memory_config, memory_lock, memory_offset, fan_setting, power_limit] =
            hive_oc_values(&path, &bus_path, pci);
        row["hive_core_config"] = hive_core_config.map_or(Value::Null, Value::String);
        row["hive_memory_config"] = hive_memory_config.map_or(Value::Null, Value::String);
        row["core_lock"] = core_lock.map_or(Value::Null, Value::String);
        row["core_offset"] = core_offset.map_or(Value::Null, Value::String);
        row["memory_lock"] = memory_lock.map_or(Value::Null, Value::String);
        row["memory_offset"] = memory_offset.map_or(Value::Null, Value::String);
        row["hive_power_limit"] = power_limit.map_or(Value::Null, Value::String);
        row["fan_setting"] = fan_setting.map_or(Value::Null, Value::String);
    }
}

fn select_devices_by_pci(rows: &[Value], device_pci: &[String]) -> Vec<Value> {
    device_pci
        .iter()
        .map(|pci| {
            rows.iter()
                .find(|row| {
                    row["pci"]
                        .as_str()
                        .is_some_and(|row_pci| row_pci.eq_ignore_ascii_case(pci))
                })
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect()
}

fn nvctrl_attribute(output: &str, gpu: usize, attribute: &str) -> Option<f64> {
    let target = format!("[gpu:{gpu}]");
    let marker = format!("'{attribute}'");
    output.lines().find_map(|line| {
        if !line.contains(&marker) || !line.contains(&target) {
            return None;
        }
        line.rsplit_once("):")?.1.trim().parse::<f64>().ok()
    })
}

fn voltage_mv_for_pci(output: &str, gpu: usize, pci: &str) -> Option<f64> {
    let parts: Vec<_> = pci.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let domain = u32::from_str_radix(parts[0], 16).ok()?;
    let bus = u32::from_str_radix(parts[1], 16).ok()?;
    let (device, function) = parts[2].split_once('.')?;
    let device = u32::from_str_radix(device, 16).ok()?;
    let function = u32::from_str_radix(function, 16).ok()?;
    if nvctrl_attribute(output, gpu, "PCIDomain")? as u32 != domain
        || nvctrl_attribute(output, gpu, "PCIBus")? as u32 != bus
        || nvctrl_attribute(output, gpu, "PCIDevice")? as u32 != device
        || nvctrl_attribute(output, gpu, "PCIFunc")? as u32 != function
    {
        return None;
    }
    let microvolts = nvctrl_attribute(output, gpu, "GPUCurrentCoreVoltage")?;
    (microvolts > 0.).then_some(microvolts / 1000.)
}

fn attach_nvctrl_voltages(rows: &mut [Value]) {
    for row in rows.iter_mut() {
        let Some(gpu) = row["index"].as_u64().map(|index| index as usize) else {
            continue;
        };
        let query = [
            "PCIDomain",
            "PCIBus",
            "PCIDevice",
            "PCIFunc",
            "GPUCurrentCoreVoltage",
        ];
        let mut command = Command::new("timeout");
        command.args(["3", "nvidia-settings"]);
        for attribute in query {
            command.args(["-q", &format!("[gpu:{gpu}]/{attribute}")]);
        }
        if let Ok(output) = command
            .env(
                "DISPLAY",
                env::var("DISPLAY").unwrap_or_else(|_| ":0".into()),
            )
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            let pci = row["pci"].as_str().unwrap_or_default();
            if let Some(voltage) = voltage_mv_for_pci(&text, gpu, pci) {
                row["voltage"] = json!(voltage);
            }
        }
    }
}

fn sensors(
    nvml: Option<&nvidia_read::Nvml>,
    device_pci: &[String],
    cached: &[Value],
) -> Vec<Value> {
    let extended="index,name,pci.bus_id,temperature.gpu,fan.speed,power.draw,clocks.gr,clocks.mem,memory.used,memory.total,power.limit,clocks.max.gr,clocks.max.mem,enforced.power.limit";
    let basic="index,name,pci.bus_id,temperature.gpu,fan.speed,power.draw,clocks.gr,clocks.mem,memory.used,memory.total";
    let mut rows = vec![];
    for fields in [extended, basic] {
        if let Ok(out) = Command::new("timeout")
            .args([
                "3",
                "nvidia-smi",
                &format!("--query-gpu={fields}"),
                "--format=csv,noheader,nounits",
            ])
            .output()
        {
            {
                rows = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(parse_gpu)
                    .collect();
                if !rows.is_empty() {
                    break;
                }
            }
        }
    }
    rows.sort_by_key(|r| r["pci"].as_str().unwrap_or_default().to_owned());
    nvidia_read::attach(nvml, &mut rows, cached);
    let mut missing: Vec<_> = rows
        .iter()
        .filter(|r| r["voltage"].is_null())
        .cloned()
        .collect();
    attach_nvctrl_voltages(&mut missing);
    for row in &mut rows {
        if let Some(other) = missing
            .iter()
            .find(|r| r["pci"] == row["pci"] && !r["voltage"].is_null())
        {
            row["voltage"] = other["voltage"].clone();
            row["voltage_source"] = json!("NVIDIA Settings");
        }
    }
    let mut selected = select_devices_by_pci(&rows, device_pci);
    attach_hive_oc(&mut selected);
    selected
}

fn publish(path: &Path, data: &Value) -> std::io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec(data)?)?;
    fs::rename(temp, path)
}

pub fn start(stats: Arc<super::MinerStats>, device_pci: Vec<String>) {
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
        let device_pci = if device_pci.len() == n {
            device_pci
        } else {
            vec![String::new(); n]
        };
        let mut gpus = vec![Value::Null; n];
        let mut hs = vec![0.; n];
        let mut averages = vec![hs.clone(); 4];
        let mut next = started;
        // Hold the initialized NVML library across polls. Reloading the driver
        // on each sample can retain an eventfd for every load.
        let nvml = nvidia_read::Nvml::open();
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
                gpus = sensors(nvml.as_ref(), &device_pci, &gpus);
                next_hardware = Instant::now() + Duration::from_secs(5);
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

    #[test]
    fn hive_oc_values_follow_bus_id_mapping_without_executing_config() {
        let dir = std::env::temp_dir().join(format!("z0-oc-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let oc = dir.join("nvidia-oc.conf");
        let bus = dir.join("busid.conf");
        fs::write(&oc, "CLOCK=100 200\nMEM=300 400\nPLIMIT=50 0\nFAN=35 0\n").unwrap();
        fs::write(&bus, "BUSID_NVIDIA=0000:2D:00.0 0000:23:00.0\n").unwrap();

        let first = hive_oc_values(&oc, &bus, "00000000:23:00.0");
        assert_eq!(
            first,
            [
                Some("200".into()),
                None,
                Some("200".into()),
                Some("400".into()),
                None,
                Some("400".into()),
                Some("0".into()),
                Some("0".into())
            ]
        );

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hive_clock_values_split_into_lock_or_offset_by_documented_boundary() {
        let dir = std::env::temp_dir().join(format!("z0-clock-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let oc = dir.join("nvidia-oc.conf");
        let bus = dir.join("busid.conf");
        fs::write(&bus, "BUSID_NVIDIA=0000:23:00.0\n").unwrap();

        for (configured, lock, offset) in [
            ("1800", Some("1800"), None),
            ("150", None, Some("150")),
            ("-150", None, Some("-150")),
            ("499", None, None),
            ("500", None, None),
        ] {
            fs::write(&oc, format!("CLOCK={configured}\n")).unwrap();
            let values = hive_oc_values(&oc, &bus, "00000000:23:00.0");
            assert_eq!(values[0].as_deref(), Some(configured));
            assert_eq!(values[1].as_deref(), lock);
            assert_eq!(values[2].as_deref(), offset);
        }

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hive_separate_lclock_lmem_values_do_not_alias_offsets() {
        let dir = std::env::temp_dir().join(format!("z0-lock-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let oc = dir.join("nvidia-oc.conf");
        fs::write(
            &oc,
            "CLOCK=\"150\"\nLCLOCK=\"1800\"\nMEM=\"0\"\nLMEM=\"405\"\nFAN=\"0\"\nPLIMIT=\"\"\n",
        )
        .unwrap();

        let missing_bus_file = dir.join("busid.conf");
        for pci in ["00000000:27:00.0", "00000000:29:00.0"] {
            let values = hive_oc_values(&oc, &missing_bus_file, pci);
            assert_eq!(values[0].as_deref(), Some("150"));
            assert_eq!(values[1].as_deref(), Some("1800"));
            assert_eq!(values[2].as_deref(), Some("150"));
            assert_eq!(values[3].as_deref(), Some("0"));
            assert_eq!(values[4].as_deref(), Some("405"));
            assert_eq!(values[5].as_deref(), Some("0"));
        }

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn per_gpu_oc_values_follow_pci_mapping_not_nvidia_index_order() {
        let dir = std::env::temp_dir().join(format!("z0-map-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let oc = dir.join("nvidia-oc.conf");
        let bus = dir.join("busid.conf");
        fs::write(
            &oc,
            "CLOCK=150 390\nLCLOCK=1800 1950\nMEM=0 50\nLMEM=405 810\n",
        )
        .unwrap();
        // HiveOS order is GPU 1 then GPU 0; NVIDIA reports bus IDs explicitly.
        fs::write(&bus, "BUSID_NVIDIA=0000:29:00.0 0000:27:00.0\n").unwrap();

        let gpu0 = hive_oc_values(&oc, &bus, "00000000:27:00.0");
        let gpu1 = hive_oc_values(&oc, &bus, "00000000:29:00.0");
        assert_eq!(gpu0[1].as_deref(), Some("1950"));
        assert_eq!(gpu0[2].as_deref(), Some("390"));
        assert_eq!(gpu0[4].as_deref(), Some("810"));
        assert_eq!(gpu0[5].as_deref(), Some("50"));
        assert_eq!(gpu1[1].as_deref(), Some("1800"));
        assert_eq!(gpu1[2].as_deref(), Some("150"));
        assert_eq!(gpu1[4].as_deref(), Some("405"));
        assert_eq!(gpu1[5].as_deref(), Some("0"));

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn per_gpu_oc_values_without_pci_mapping_remain_unassigned() {
        let dir = std::env::temp_dir().join(format!("z0-unmapped-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let oc = dir.join("nvidia-oc.conf");
        let missing_bus = dir.join("busid.conf");
        fs::write(
            &oc,
            "CLOCK=150 390\nLCLOCK=1800 1950\nMEM=0 50\nLMEM=405 810\n",
        )
        .unwrap();
        let values = hive_oc_values(&oc, &missing_bus, "00000000:27:00.0");
        assert_eq!(values[0], None);
        assert_eq!(values[1], None);
        assert_eq!(values[2], None);
        assert_eq!(values[3], None);
        assert_eq!(values[4], None);
        assert_eq!(values[5], None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn selects_worker_telemetry_by_pci_not_nvidia_index_or_row_order() {
        let rows = vec![
            json!({"index":7,"pci":"00000000:29:00.0","name":"GPU at 29"}),
            json!({"index":2,"pci":"00000000:27:00.0","name":"GPU at 27"}),
        ];
        let selected = select_devices_by_pci(
            &rows,
            &["00000000:29:00.0".into(), "00000000:27:00.0".into()],
        );
        assert_eq!(selected[0]["index"], 7);
        assert_eq!(selected[0]["name"], "GPU at 29");
        assert_eq!(selected[1]["index"], 2);
        assert_eq!(selected[1]["name"], "GPU at 27");
    }

    #[test]
    fn missing_cuda_pci_identity_does_not_guess_nvidia_index_mapping() {
        let rows = vec![json!({"index":0,"pci":"00000000:27:00.0","name":"GPU 0"})];
        let selected = select_devices_by_pci(&rows, &[String::new()]);
        assert_eq!(selected[0], Value::Null);
    }

    #[test]
    fn extended_nvidia_query_fields_are_parsed_when_available() {
        let row = parse_gpu(
            "0, RTX, 00000000:23:00.0, 57, [N/A], 34, 1800, 810, 193, 6144, [N/A], 2100, 7001, 80",
        )
        .unwrap();
        assert_eq!(row["max_core"], 2100.0);
        assert_eq!(row["max_memory"], 7001.0);
        assert_eq!(row["power_limit"], Value::Null);
        assert_eq!(row["enforced_power_limit"], 80.0);
    }

    #[test]
    fn nvidia_settings_voltage_is_converted_and_matched_by_pci_bus() {
        let output = "Attribute 'PCIDomain' (dev:0[gpu:0]): 0.\nAttribute 'PCIBus' (dev:0[gpu:0]): 35.\nAttribute 'PCIDevice' (dev:0[gpu:0]): 0.\nAttribute 'PCIFunc' (dev:0[gpu:0]): 0.\nAttribute 'GPUCurrentCoreVoltage' (dev:0[gpu:0]): 925000.\n";
        assert_eq!(
            voltage_mv_for_pci(output, 0, "00000000:23:00.0"),
            Some(925.0)
        );
        assert_eq!(voltage_mv_for_pci(output, 0, "00000000:2D:00.0"), None);
        assert_eq!(voltage_mv_for_pci("", 0, "00000000:23:00.0"), None);
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a reserved NVIDIA GPU and native libraries"]
fn native_sensor_polls_keep_eventfds_bounded() {
    fn eventfds() -> usize {
        fs::read_dir("/proc/self/fd")
            .unwrap()
            .flatten()
            .filter_map(|f| fs::read_link(f.path()).ok())
            .filter(|p| p.as_os_str() == "anon_inode:[eventfd]")
            .count()
    }
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=pci.bus_id", "--format=csv,noheader"])
        .output()
        .unwrap();
    let ids: Vec<_> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert!(!ids.is_empty());
    let nvml = nvidia_read::Nvml::open().expect("NVML required for hardware test");
    let mut rows = sensors(Some(&nvml), &ids, &[]);
    let start = eventfds();
    for _ in 0..20 {
        rows = sensors(Some(&nvml), &ids, &rows);
        assert!(rows.iter().any(|r| r["gpu_utilization"].is_number()));
    }
    let end = eventfds();
    eprintln!("NVML polls=20 eventfds start={start} end={end}");
    assert_eq!(start, end);
}
