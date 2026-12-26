//! Non-blocking console bridge. All terminal state belongs to the renderer.
use crossterm::{
    event::{self as input, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::*,
};
use ratatui::{prelude::*, widgets::Paragraph};
use serde_json::Value as V;
use std::{
    collections::VecDeque,
    env, fs,
    io::{self, IsTerminal},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, OnceLock,
    },
    time::{Duration, Instant, SystemTime},
};

enum Message {
    Event(String, String),
    Stats(V),
}
static QUEUE: OnceLock<mpsc::SyncSender<Message>> = OnceLock::new();

fn theme_path() -> Option<PathBuf> {
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(root.join("megaminer").join("z0-color.txt"))
}

fn parse_theme(value: &str) -> Option<u8> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "neon" => Some(0),
        "2" | "black-and-white" | "black and white" => Some(1),
        "3" | "grayscale" | "greyscale" => Some(2),
        _ => None,
    }
}

fn load_theme() -> u8 {
    env::var("Z0_THEME")
        .ok()
        .and_then(|value| parse_theme(&value))
        .or_else(|| theme_path().and_then(|path| read_theme(&path)))
        .unwrap_or(0)
}

fn read_theme(path: &std::path::Path) -> Option<u8> {
    fs::read_to_string(path)
        .ok()
        .and_then(|value| parse_theme(&value))
}

fn save_theme(theme: u8) -> io::Result<()> {
    let Some(path) = theme_path() else {
        return Ok(());
    };
    save_theme_at(&path, theme)
}

fn save_theme_at(path: &std::path::Path, theme: u8) -> io::Result<()> {
    let parent = path.parent().expect("theme path has a parent");
    fs::create_dir_all(parent)?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, format!("{}\n", theme + 1))?;
    fs::rename(temp, path)
}

fn theme_name(theme: u8) -> &'static str {
    match theme % 3 {
        0 => "neon",
        1 => "black and white",
        _ => "grayscale",
    }
}

fn power_limit_display(gpu: &V) -> String {
    gpu["hive_power_limit"]
        .as_str()
        .filter(|setting| *setting != "0" && !setting.is_empty())
        .map(|setting| format!("{setting}C"))
        .or_else(|| {
            gpu["enforced_power_limit"]
                .as_f64()
                .map(|watts| format!("{watts:.0}E"))
        })
        .unwrap_or_else(|| "N/A".into())
}

fn limit_detail(gpu: &V) -> String {
    let configured = gpu["hive_power_limit"]
        .as_str()
        .filter(|setting| *setting != "0" && !setting.is_empty())
        .map(|setting| format!("{setting} W (HiveOS configured)"))
        .unwrap_or_else(|| "Not configured".into());
    let enforced = gpu["enforced_power_limit"]
        .as_f64()
        .map(|watts| format!("{watts:.0} W (NVIDIA driver)"))
        .unwrap_or_else(|| "unavailable".into());
    format!(" Configured PL {configured}   Enforced PL {enforced}")
}

// Preserve HiveOS configuration when present. A suffix identifies a live
// driver measurement, so a measured clock can never be mistaken for a lock.
fn clock_column(g: &V, configured: &str, actual: &str, lock: bool) -> String {
    if let Some(value) = g[configured]
        .as_str()
        .filter(|s| s.parse::<i32>().ok().is_some_and(|n| !lock || n > 0))
    {
        return value.to_owned();
    }
    g[actual]
        .as_f64()
        .filter(|n| n.is_finite() && (!lock || *n > 0.))
        .map(|n| format!("{n:.0}A"))
        .unwrap_or_else(|| "N/A".into())
}

fn clock_status(g: &V) -> &'static str {
    let configured = |key: &str| {
        g[key]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|n| n.is_finite() && *n > 0.)
    };
    let core =
        configured("core_lock").or_else(|| env::var("Z0_EXPECT_CORE_CLOCK").ok()?.parse().ok());
    // HiveOS LMEM and NVIDIA-reported memory clock use different conventions
    // on hardware reporting doubled memory clocks (405 configured, 810 reported). Accept either documented
    // representation; do not infer which mode an unverified device uses.
    let memory = configured("memory_lock");
    let expected_mem = env::var("Z0_EXPECT_MEMORY_CLOCK")
        .ok()
        .and_then(|s| s.parse::<f64>().ok());
    if core.is_none() && memory.is_none() && expected_mem.is_none() {
        return "Not configured";
    }
    let close = |a: f64, b: f64| (a - b).abs() <= 15.;
    let core_match = core.map(|a| g["core"].as_f64().map(|b| close(a, b)));
    let mem_match = if let Some(a) = expected_mem {
        Some(g["memory"].as_f64().map(|b| close(a, b)))
    } else {
        memory.map(|a| {
            g["memory"]
                .as_f64()
                .map(|b| close(a, b) || close(a * 2., b))
        })
    };
    if [core_match, mem_match].contains(&Some(Some(false))) {
        "Mismatch"
    } else if [core_match, mem_match].contains(&Some(None)) {
        "Telemetry unavailable"
    } else {
        "Matches configured target"
    }
}

fn fee_summary(v: &V) -> String {
    let elapsed = |i: usize| {
        age(&serde_json::json!(v["active_ms"][i]
            .as_u64()
            .map(|ms| ms / 1000)))
    };
    let countdown = age(&serde_json::json!(v["fee_next_ms"]
        .as_u64()
        .map(|ms| ms.div_ceil(1000))));
    format!(
        " User {}   Developer {}   Achieved {}%   Next developer {}{}",
        elapsed(0),
        elapsed(1),
        number(v["fee_achieved_pct"].as_f64()),
        countdown,
        if v["fee_history_partial"] == true {
            " (since upgrade)"
        } else {
            ""
        }
    )
}

fn terminal_color_mode_from(z0_color: &str, colorterm: &str, term: &str) -> u8 {
    if z0_color == "mono" {
        3 // Explicit monochrome request.
    } else if z0_color == "256" || term.contains("256") {
        1 // ANSI 256-color.
    } else if colorterm == "truecolor" || colorterm == "24bit" {
        0 // ANSI 24-bit.
    } else if term.contains("screen") || term.contains("tmux") || term.contains("xterm") {
        2 // Legacy screen/tmux sessions reliably support the ANSI 8-color palette.
    } else {
        3
    }
}

fn terminal_color_mode() -> u8 {
    terminal_color_mode_from(
        &env::var("Z0_COLOR").unwrap_or_default(),
        &env::var("COLORTERM").unwrap_or_default(),
        &env::var("TERM").unwrap_or_default(),
    )
}

fn ansi8(r: u8, g: u8, b: u8) -> Color {
    // Nearest of the standard ANSI colors supported by HiveOS screen sessions.
    let palette = [
        (Color::Black, (0_i32, 0_i32, 0_i32)),
        (Color::Red, (205, 0, 0)),
        (Color::Green, (0, 205, 0)),
        (Color::Yellow, (205, 205, 0)),
        (Color::Blue, (0, 0, 238)),
        (Color::Magenta, (205, 0, 205)),
        (Color::Cyan, (0, 205, 205)),
        (Color::White, (229, 229, 229)),
    ];
    let (color, _) = palette
        .iter()
        .min_by_key(|(_, (pr, pg, pb))| {
            (i32::from(r) - pr).pow(2) + (i32::from(g) - pg).pow(2) + (i32::from(b) - pb).pow(2)
        })
        .unwrap();
    *color
}

fn visible_grayscale(c: u32) -> u8 {
    let (r, g, b) = ((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let gray = ((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000) as u8;
    160 + (u16::from(gray) * 95 / 255) as u8
}
pub fn event(text: String) {
    let t = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let stamp = format!("{:02}:{:02}:{:02}", t / 3600 % 24, t / 60 % 60, t % 60);
    let clean: String = text.chars().filter(|c| !c.is_control()).take(512).collect();
    if let Some(q) = QUEUE.get() {
        let _ = q.try_send(Message::Event(stamp, clean));
    }
}
pub fn update(snapshot: V) {
    if let Some(q) = QUEUE.get() {
        let _ = q.try_send(Message::Stats(snapshot));
    }
}
pub fn start(dashboard_at: Option<Instant>) {
    let (tx, rx) = mpsc::sync_channel(512);
    if QUEUE.set(tx).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let term = env::var("TERM").unwrap_or_default();
        if io::stdin().is_terminal()
            && io::stdout().is_terminal()
            && !matches!(term.as_str(), "" | "dumb" | "unknown")
            && env::var("Z0_CONSOLE").as_deref() != Ok("plain")
        {
            if interactive(&rx, dashboard_at).is_ok() {
                return;
            }
        }
        for msg in rx {
            match msg {
                Message::Event(t, s) => println!("{t} {s}"),
                Message::Stats(v) if v["uptime"].as_u64().unwrap_or(0) % 10 == 0 => println!(
                    "{} | {} MH/s | shares {} / {} | {}",
                    age(&v["uptime"]),
                    rate(sum(&v["hs"])),
                    show(&v["ar"][0]),
                    show(&v["ar"][1]),
                    show(&v["fee"])
                ),
                _ => {}
            }
        }
    });
}

const CY: u32 = 0x00ffff;
const OK: u32 = 0x39ff14;
const ERR: u32 = 0xff003c;
const JOB: u32 = 0xff00ff;
const W: u32 = 0xff6600;
const EFF: u32 = 0xccff00;
const POOL: u32 = 0x00ffd5;
const WHITE: u32 = 0xffffff;
const TIME: u32 = 0xcccccc;
type Row = Line<'static>;
fn show(v: &V) -> String {
    match v {
        V::Null => "N/A".into(),
        V::String(s) => s.chars().filter(|c| !c.is_control()).take(100).collect(),
        _ => v.to_string(),
    }
}
fn number(n: Option<f64>) -> String {
    n.map(|x| format!("{x:.2}")).unwrap_or_else(|| "N/A".into())
}
fn rate(n: Option<f64>) -> String {
    number(n.map(|r| r / 1e6))
}
fn sum(v: &V) -> Option<f64> {
    v.as_array()?.iter().map(V::as_f64).sum()
}
fn age(v: &V) -> String {
    v.as_u64()
        .map(|t| format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60))
        .unwrap_or_else(|| "N/A".into())
}
fn efficiency(h: Option<f64>, w: Option<f64>) -> String {
    rate(h.zip(w).filter(|(_, p)| *p > 0.).map(|(r, p)| r / p))
}
fn total_power(v: &V) -> Option<f64> {
    let g = v["gpus"].as_array()?;
    if g.is_empty() || g.len() != v["hs"].as_array()?.len() {
        return None;
    }
    g.iter().map(|x| x["power"].as_f64()).sum()
}
fn electricity_rate(value: Option<&str>) -> f64 {
    value
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|x| x.is_finite() && (0.0..=1000.0).contains(x))
        .unwrap_or(0.10)
}
fn event_color(s: &str) -> u32 {
    let s = s.to_lowercase();
    if ["reject", "error", "lost", "stale", "disconnect", "failed"]
        .iter()
        .any(|w| s.contains(w))
    {
        ERR
    } else if s.contains("accept") {
        OK
    } else if s.contains("job") {
        JOB
    } else if s.contains("block") {
        0xffff00
    } else {
        POOL
    }
}
#[derive(Default)]
struct Ui {
    v: V,
    history: VecDeque<(String, String)>,
    offset: usize,
    paused: bool,
    page: char,
    color: u8,
    confirm: Option<char>,
    gpu: usize,
    samples: VecDeque<(u64, f64, f64)>,
}
impl Ui {
    fn color(&self, c: u32) -> Color {
        let (r, g, b) = ((c >> 16) as u8, (c >> 8) as u8, c as u8);
        let mode = terminal_color_mode();
        if mode == 3 || self.color == 1 {
            return Color::White;
        }
        let (r, g, b) = if self.color == 2 {
            // Keep the grayscale theme legible on HiveOS's black terminal.
            // Pure black/near-black theme colors otherwise map to ANSI 232–235.
            let visible_gray = visible_grayscale(c);
            (visible_gray, visible_gray, visible_gray)
        } else {
            (r, g, b)
        };
        if mode == 0 {
            Color::Rgb(r, g, b)
        } else if mode == 2 {
            if self.color == 2 {
                // ANSI basic terminals offer fewer gray shades. Use foreground
                // gray, bright gray and white; never select black.
                if r < 190 {
                    Color::DarkGray
                } else if r < 230 {
                    Color::Gray
                } else {
                    Color::White
                }
            } else {
                ansi8(r, g, b)
            }
        } else if self.color == 2 {
            Color::Indexed(248 + (u16::from(r.saturating_sub(160)) * 7 / 95) as u8)
        } else {
            Color::Indexed(16 + 36 * (r / 43) + 6 * (g / 43) + b / 43)
        }
    }
    fn span(&self, c: u32, s: String) -> Span<'static> {
        Span::styled(s, Style::default().fg(self.color(c)))
    }
    fn receive(&mut self, msg: Message) {
        match msg {
            Message::Stats(v) => {
                let uptime = v["uptime"].as_u64().unwrap_or(0);
                let total = sum(&v["hs"]).unwrap_or(0.);
                let power = total_power(&v).unwrap_or(0.);
                if self.samples.back().is_none_or(|s| s.0 != uptime) {
                    self.samples.push_back((uptime, total, power));
                    while self.samples.len() > 360 {
                        self.samples.pop_front();
                    }
                }
                let count = v["hs"].as_array().map_or(0, Vec::len);
                if count > 0 {
                    self.gpu = self.gpu.min(count - 1);
                } else {
                    self.gpu = 0;
                }
                self.v = v;
            }
            Message::Event(t, s) => {
                if self.history.len() >= 512 {
                    self.history.pop_front();
                }
                self.history.push_back((t, s));
                if self.paused {
                    self.offset = (self.offset + 1).min(self.history.len());
                }
            }
        }
    }
    fn header(&self, width: usize, height: usize) -> Vec<Row> {
        let v = &self.v;
        let s = |c, x| self.span(c, x);
        if self.page == 's' {
            return self.statistics();
        }
        if self.page == 'd' {
            return self.extended_gpu(width);
        }
        if self.page == 'i' {
            return self.system_info(width);
        }
        if self.page == 'g' {
            return self.graphs(width);
        }
        let hs = sum(&v["hs"]);
        let w = total_power(v);
        let a = &v["ar"];
        let pct = a[0]
            .as_f64()
            .zip(a[1].as_f64())
            .and_then(|(n, r)| (n + r > 0.).then_some(100. * n / (n + r)));
        let mut rows = vec![
            Line::from(vec![
                s(CY, format!(" MeGaMiNeR  v{} ", env!("CARGO_PKG_VERSION"))).bold(),
                s(
                    WHITE,
                    format!(
                        " QPoW / {}  {}  ",
                        v["engine"].as_str().unwrap_or("CUDA"),
                        age(&v["uptime"])
                    ),
                ),
                s(
                    POOL,
                    format!("{} • {}", show(&v["rig"]), show(&v["worker"])),
                ),
            ]),
            Line::from(vec![
                s(0xffff00, format!(" {} MH/s ", rate(hs))).bold(),
                s(W, format!(" {} W ", number(w))).bold(),
                s(EFF, format!(" {} MH/s/W ", efficiency(hs, w))).bold(),
                s(CY, format!(" Fee {}", show(&v["fee"]))),
            ]),
            Line::from(vec![
                s(OK, format!(" Accepted {} ", show(&a[0]))).bold(),
                s(
                    ERR,
                    format!("Rejected {}  Stale {} ", show(&a[1]), show(&v["stale"])),
                ),
                s(OK, format!("{}% ", number(pct))),
                s(
                    WHITE,
                    format!(
                        " Z0 {}  Quantus {}",
                        show(&v["blocks"][0]),
                        show(&v["blocks"][1])
                    ),
                ),
            ]),
        ];
        if self.page == 'l' {
            return rows;
        }
        let averages = |idx: Option<usize>| {
            ["1m", "15m", "1h", "6h"]
                .iter()
                .enumerate()
                .map(|(j, label)| {
                    let a = &v["averages"][j];
                    format!(
                        " {label} {}{}",
                        rate(match idx {
                            Some(i) => a[i].as_f64(),
                            None => sum(a),
                        }),
                        if v["complete"][j] == true { "" } else { "*" }
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        rows.push(Line::from(s(
            JOB,
            format!("{} MH/s  *partial", averages(None)),
        )));
        let connected = v["connected"] == true;
        let degraded = v["workers"]
            .as_array()
            .is_some_and(|workers| workers.iter().any(|w| w[1] != "available"));
        rows.push(Line::from(vec![
            s(
                if connected { OK } else { ERR },
                if connected && degraded {
                    " ONLINE / DEGRADED ".into()
                } else if connected {
                    " ONLINE ".into()
                } else {
                    " OFFLINE ".into()
                },
            ),
            s(
                POOL,
                format!(
                    "{} {}  {}  {} ms",
                    show(&v["pool"]),
                    v["transport"].as_str().unwrap_or(""),
                    age(&v["connection_secs"]),
                    number(v["latency_ms"].as_f64())
                ),
            ),
        ]));
        rows.push(Line::from(s(
            POOL,
            format!(
                " Pool 10m {}  1h {}  Local 1m {} MH/s  Z0 Block: {}",
                rate(v["pool_10m"].as_f64()),
                rate(v["pool_1h"].as_f64()),
                rate(sum(&v["averages"][0])),
                show(&v["z0_height"])
            ),
        )));
        if self.page == 'p' || height >= 24 {
            rows.push(Line::from(s(
                POOL,
                format!(
                    " Diff {}  Last job {}  Last accepted {}",
                    super::monitor::compact_difficulty(v["difficulty"].as_f64()),
                    age(&v["job_age"]),
                    age(&v["share_age"])
                ),
            )));
            rows.push(Line::from(s(
                CY,
                format!(
                    " Developer A/R {}/{}  {}   |   GPU unattributed {}",
                    show(&v["developer_ar"][0]),
                    show(&v["developer_ar"][1]),
                    show(&v["fee"]),
                    show(&v["gpu_unassigned"])
                ),
            )));
        }
        if height >= 25 {
            rows.push(Line::from(s(CY, fee_summary(v))));
        }
        if self.page == 'h' {
            for line in [
                " D  extended GPU   G  graphs   I  system   E export report",
                " C  themes: 1 Neon  2 Black/White  3 Grayscale",
                " LCC/LMC = configured core/memory locks; A = actual NVIDIA clock or offset",
                " MV = live GPU core voltage (mV)",
                " PL C = configured by HiveOS   E = enforced by NVIDIA",
                " Space  pause/resume log     End  live",
                " ↑↓ / PgUp PgDn  history     ←→  select GPU in D view",
                " R  restart    Q  quit    Y  confirm    Esc  cancel",
                " Rates in MH/s   * incomplete window   Timestamps UTC",
            ] {
                rows.push(Line::from(s(WHITE, line.into())));
            }
            return rows;
        }
        if self.page == 'p' {
            return rows;
        }
        rows.push(Line::from(s(
            CY,
            format!("─ DEVICES {}", "─".repeat(width.saturating_sub(10))),
        )));
        let labels = format!(
            "{:>3}  {:<20} {:>7} {:>6} {:>5} {:>6} {:>5} {:>5} {:>5} {:>5} {:>3} {:>5} {:>4}",
            "GPU",
            "MODEL",
            "MH/s",
            "W",
            "MH/W",
            "°C",
            "LCC",
            "CCO",
            "LMC",
            "MCO",
            "FAN",
            "PL",
            "MV"
        );
        rows.push(Line::from(s(CY, labels)).bold());
        let count = v["hs"].as_array().map_or(0, Vec::len);
        for i in 0..count {
            if i > 0 && rows.len() + 1 > height.saturating_sub(6) {
                break;
            }
            let g = &v["gpus"][i];
            let h = v["hs"][i].as_f64();
            let p = g["power"].as_f64();
            let name = show(&g["name"])
                .replace("NVIDIA ", "")
                .replace("GeForce ", "");
            let t = g["temp"].as_f64().unwrap_or_default();
            let fan = g["fan_setting"]
                .as_str()
                .map(|setting| match setting {
                    "Auto" | "0" => "0".to_owned(),
                    value => value.trim_end_matches('%').to_owned(),
                })
                .or_else(|| g["fan"].as_f64().map(|value| format!("{value:.0}")))
                .unwrap_or_else(|| "0".into());
            let numeric = |key: &str| {
                g[key]
                    .as_f64()
                    .map_or_else(|| "N/A".into(), |value| format!("{value:.0}"))
            };
            let table_row = format!(
                "{:>3}  {:<20.20} {:>7} {:>6} {:>5} {:>6} {:>5} {:>5} {:>5} {:>5} {:>3} {:>5} {:>4}",
                show(&g["index"]), name, rate(h), number(p), efficiency(h, p),
                number(g["temp"].as_f64()), clock_column(g,"core_lock","core",true),
                clock_column(g,"core_offset","actual_core_offset",false), clock_column(g,"memory_lock","memory",true), clock_column(g,"memory_offset","actual_memory_offset",false),
                fan, power_limit_display(g), numeric("voltage")
            );
            let color = if t >= 90. {
                ERR
            } else if t >= 80. {
                W
            } else {
                WHITE
            };
            rows.push(Line::from(s(color, table_row)));
        }
        let total_hash = sum(&v["hs"]);
        let total_watts = total_power(v);
        rows.push(Line::from(
            s(
                0xffff00,
                format!(
                    "{:>3}  {:<20.20} {:>7} {:>6} {:>5}",
                    "",
                    "TOTAL",
                    rate(total_hash),
                    number(total_watts),
                    efficiency(total_hash, total_watts)
                ),
            )
            .bold(),
        ));
        rows.push(Line::from(s(CY, "─".repeat(width))));
        rows.push(Line::from(s(
            CY,
            " D Extended GPU Info | G Graphs | I System Info | E Export".into(),
        )));
        rows
    }

    fn statistics(&self) -> Vec<Row> {
        let v = &self.v;
        let hs = sum(&v["hs"]);
        let power = total_power(v);
        let accepted = v["ar"][0].as_u64().unwrap_or(0);
        let rejected = v["ar"][1].as_u64().unwrap_or(0);
        let stale = v["stale"].as_u64().unwrap_or(0);
        let mut rows = vec![
            Line::from(self.span(CY, " MINING STATISTICS".into()).bold()),
            Line::from(self.span(WHITE, format!(" Uptime {}", age(&v["uptime"])))),
            Line::from(
                self.span(0xffff00, format!(" Combined hashrate {} MH/s", rate(hs)))
                    .bold(),
            ),
            Line::from(self.span(
                W,
                format!(
                    " GPU power {} W   Efficiency {} MH/s/W",
                    number(power),
                    efficiency(hs, power)
                ),
            )),
            Line::from(self.span(
                OK,
                format!(" User shares: accepted {accepted}   rejected {rejected}   stale {stale}"),
            )),
            Line::from(self.span(
                JOB,
                format!(
                    " Developer shares: accepted {}   rejected {}   stale {}",
                    show(&v["developer_ar"][0]),
                    show(&v["developer_ar"][1]),
                    show(&v["developer_stale"])
                ),
            )),
            Line::from(self.span(CY, fee_summary(v))),
            Line::from(self.span(
                WHITE,
                format!(
                    " Accepted target work: user {} developer {}",
                    show(&v["accepted_target_work"][0]),
                    show(&v["accepted_target_work"][1])
                ),
            )),
            Line::from(self.span(CY, " PER-GPU SHARES AND HASHRATE".into()).bold()),
        ];
        let rates = v["hs"].as_array();
        let gpus = v["gpus"].as_array();
        let counts = v["gpu_ar"].as_array();
        if let Some(rates) = rates {
            for (i, hash) in rates.iter().enumerate() {
                let gpu = gpus.and_then(|xs| xs.get(i)).unwrap_or(&V::Null);
                let ar = counts.and_then(|xs| xs.get(i));
                rows.push(Line::from(self.span(
                    WHITE,
                    format!(
                        " GPU {} {}: {} MH/s | accepted {} rejected {} stale {} hardware errors {}",
                        show(&gpu["index"]),
                        show(&gpu["name"]),
                        rate(hash.as_f64()),
                        ar.map(|x| show(&x[0])).unwrap_or_else(|| "N/A".into()),
                        ar.map(|x| show(&x[1])).unwrap_or_else(|| "N/A".into()),
                        ar.map(|x| show(&x[2])).unwrap_or_else(|| "N/A".into()),
                        ar.map(|x| show(&x[3])).unwrap_or_else(|| "N/A".into()),
                    ),
                )));
            }
        }
        rows.push(Line::from(self.span(
            ERR,
            format!(" Unattributed user shares {}", show(&v["gpu_unassigned"])),
        )));
        rows.push(Line::from(self.span(CY, " S / Esc return".into())));
        rows
    }

    fn extended_gpu(&self, width: usize) -> Vec<Row> {
        let v = &self.v;
        let count = v["hs"].as_array().map_or(0, Vec::len);
        if count == 0 {
            return vec![Line::from("No GPU telemetry available")];
        }
        let i = self.gpu.min(count - 1);
        let g = &v["gpus"][i];
        let ar = &v["gpu_ar"][i];
        let whole = |key: &str| {
            g[key]
                .as_f64()
                .map(|n| format!("{n:.0}"))
                .unwrap_or_else(|| "N/A".into())
        };
        let row = |s: String| Line::from(self.span(WHITE, s));
        let mut rows = vec![
            Line::from(
                self.span(
                    CY,
                    format!(
                        " GPU {} — {}  | Device {} of {}",
                        show(&g["index"]),
                        show(&g["name"]),
                        i + 1,
                        count
                    ),
                )
                .bold(),
            ),
            Line::from(self.span(JOB, " HARDWARE".into()).bold()),
            row(format!(
                " Architecture {}     Memory {} MiB     GPU vendor {}",
                show(&g["architecture"]),
                whole("total"),
                show(&g["gpu_manufacturer"])
            )),
            row(format!(
                " CUDA cores {}   Tensor cores {} (derived)   SM count {}",
                whole("cuda_cores"),
                whole("tensor_cores"),
                whole("sm_count")
            )),
            row(format!(
                " Compute capability {}   VBIOS {}   Memory bus {} bit",
                show(&g["compute_capability"]),
                show(&g["vbios"]),
                whole("memory_bus")
            )),
            row(format!(
                " PCIe {}   PCIe retries {}   Board vendor {}",
                show(&g["pci"]),
                whole("pcie_retries"),
                show(&g["board_manufacturer"])
            )),
            Line::from(self.span(JOB, " LIVE TELEMETRY".into()).bold()),
            row(format!(
                " Hashrate {} MH/s   Power {} W   Efficiency {} MH/W",
                rate(v["hs"][i].as_f64()),
                number(g["power"].as_f64()),
                efficiency(v["hs"][i].as_f64(), g["power"].as_f64())
            )),
            row(format!(
                " Temperature {}°C   Fan {}%   Utilization {}%   VRAM {}/{} MiB",
                number(g["temp"].as_f64()),
                whole("fan"),
                whole("gpu_utilization"),
                whole("used"),
                whole("total")
            )),
            row(format!(
                " Core voltage {} mV ({})   Hotspot {}°C   Memory temp {}°C",
                whole("voltage"),
                show(&g["voltage_source"]),
                whole("hotspot_temperature"),
                whole("memory_temperature")
            )),
            row(format!(
                " Core configured {} / actual {} MHz   Memory configured {} / actual {} MHz",
                g["core_lock"]
                    .as_str()
                    .filter(|v| *v != "0")
                    .unwrap_or("Not configured"),
                whole("core"),
                g["memory_lock"]
                    .as_str()
                    .filter(|v| *v != "0")
                    .unwrap_or("Not configured"),
                whole("memory")
            )),
            row(format!(
                " CCO {}   MCO {}   Max core {} MHz   Max memory {} MHz",
                clock_column(g, "core_offset", "actual_core_offset", false),
                clock_column(g, "memory_offset", "actual_memory_offset", false),
                whole("max_core"),
                whole("max_memory")
            )),
            row(limit_detail(g)),
            Line::from(self.span(JOB, " PERFORMANCE & HEALTH".into()).bold()),
            row(format!(
                " Shares A/R/S {}/{}/{}   Hardware errors {}",
                show(&ar[0]),
                show(&ar[1]),
                show(&ar[2]),
                show(&ar[3])
            )),
            row(format!(
                " Effective hashrate {} MH/s (local target estimate)   OC {}",
                rate(v["gpu_effective_hs"][i].as_f64()),
                clock_status(g)
            )),
            row(format!(
                " Thermal throttling {}   Power throttling {}",
                show(&g["thermal_throttling"]),
                show(&g["power_throttling"])
            )),
            Line::from(self.span(
                CY,
                format!(
                    " ← Previous GPU | → Next GPU | D / Esc Return{}",
                    if width < 60 {
                        ""
                    } else {
                        "   (selection wraps)"
                    }
                ),
            )),
        ];
        rows.truncate(usize::MAX);
        rows
    }

    fn graphs(&self, width: usize) -> Vec<Row> {
        let mut out = vec![Line::from(
            self.span(CY, " PERFORMANCE HISTORY  (last 6 minutes)".into())
                .bold(),
        )];
        let samples: Vec<_> = self.samples.iter().collect();
        let start = samples
            .len()
            .saturating_sub(width.saturating_sub(20).max(1));
        let slice = &samples[start..];
        let max = slice.iter().map(|s| s.1).fold(1f64, f64::max);
        out.push(Line::from(
            self.span(0xffff00, format!(" Hashrate MH/s  max {:.1}", max / 1e6)),
        ));
        out.push(Line::from(
            self.span(
                CY,
                slice
                    .iter()
                    .map(|s| {
                        let n = (s.1 / max * 8.).round() as usize;
                        "▁▂▃▄▅▆▇█".chars().nth(n.min(7)).unwrap_or('▁')
                    })
                    .collect::<String>(),
            ),
        ));
        out.push(Line::from(self.span(W, " GPU power W".into())));
        let pmax = slice.iter().map(|s| s.2).fold(1f64, f64::max);
        out.push(Line::from(
            self.span(
                W,
                slice
                    .iter()
                    .map(|s| {
                        let n = (s.2 / pmax * 8.).round() as usize;
                        "▁▂▃▄▅▆▇█".chars().nth(n.min(7)).unwrap_or('▁')
                    })
                    .collect::<String>(),
            ),
        ));
        out.push(Line::from(self.span(
            TIME,
            format!(
                " {} samples; history bounded to 360 one-second points",
                samples.len()
            ),
        )));
        out
    }

    fn system_info(&self, _width: usize) -> Vec<Row> {
        let v = &self.v;
        let power = total_power(v);
        let hours = v["uptime"].as_f64().unwrap_or(0.) / 3600.;
        let kwh = power.map(|w| w * hours / 1000.);
        let cost = electricity_rate(env::var("Z0_ELECTRICITY_COST_PER_KWH").ok().as_deref());
        vec![
            Line::from(self.span(CY, " SYSTEM INFORMATION".into()).bold()),
            Line::from(format!(
                " Rig {}   Worker {}   Algorithm QPoW   Engine {}",
                show(&v["rig"]),
                show(&v["worker"]),
                show(&v["engine"])
            )),
            Line::from(format!(
                " Miner uptime {}   GPUs {}   Pool {}   Connection {}",
                age(&v["uptime"]),
                v["hs"].as_array().map_or(0, Vec::len),
                show(&v["pool"]),
                if v["connected"] == true {
                    "online"
                } else {
                    "offline"
                }
            )),
            Line::from(format!(
                " Estimated GPU energy at current draw {} kWh",
                kwh.map(|x| format!("{x:.4}"))
                    .unwrap_or_else(|| "N/A".into())
            )),
            Line::from(format!(
                " Estimated electricity cost {}",
                kwh.map(|k| format!("${:.4} (rate ${cost:.2}/kWh)", k * cost))
                    .unwrap_or_else(|| "N/A (GPU power telemetry unavailable)".into())
            )),
            Line::from(self.span(
                TIME,
                format!(
                    " Active rate ${cost:.2}/kWh. Set with --electricity-cost or Z0_ELECTRICITY_COST_PER_KWH."
                ),
            )),
            Line::from(self.span(CY, " E export report | Esc return".into())),
        ]
    }

    fn render(&self, f: &mut Frame) {
        let area = f.area();
        let h = area.height as usize;
        let mut rows = self.header(area.width as usize, h);
        rows.truncate(h.saturating_sub(3));
        let title = if self.paused {
            "─ ACTIVITY PAUSED "
        } else {
            "─ ACTIVITY UTC "
        };
        rows.push(Line::from(self.span(
            CY,
            format!(
                "{title}{}",
                "─".repeat((area.width as usize).saturating_sub(title.chars().count()))
            ),
        )));
        let end = self.history.len().saturating_sub(self.offset);
        for (t, s) in self
            .history
            .range(end.saturating_sub(h.saturating_sub(rows.len() + 1))..end)
        {
            rows.push(Line::from(vec![
                self.span(TIME, format!(" {t} ")),
                self.span(event_color(s), s.clone()),
            ]));
        }
        rows.resize(h.saturating_sub(1), Line::default());
        let footer = match self.confirm {
            Some('r') => " Restart? Y / N",
            Some(_) => " Quit? Y / N",
            _ => " S Stats | P Pool | L Log | C Color | Space Log Pause | H Help | R Restart | Q Quit",
        };
        rows.push(Line::from(self.span(CY, footer.into())).bold());
        f.render_widget(Paragraph::new(rows).bg(Color::Black), area);
    }
    fn key(&mut self, key: KeyCode) -> Option<char> {
        let c = if let KeyCode::Char(c) = key {
            c.to_ascii_lowercase()
        } else {
            '\0'
        };
        if let Some(p) = self.confirm.take() {
            return (c == 'y').then_some(p);
        }
        match key {
            KeyCode::Up | KeyCode::PageUp => {
                self.paused = true;
                self.offset = (self.offset + if key == KeyCode::Up { 1 } else { 10 })
                    .min(self.history.len().saturating_sub(1));
            }
            KeyCode::Down | KeyCode::PageDown => {
                self.offset = self
                    .offset
                    .saturating_sub(if key == KeyCode::Down { 1 } else { 10 })
            }
            KeyCode::End => {
                self.offset = 0;
                self.paused = false
            }
            KeyCode::Left if self.page == 'd' => {
                let n = self.v["hs"].as_array().map_or(0, Vec::len);
                if n > 0 {
                    self.gpu = (self.gpu + n - 1) % n;
                }
            }
            KeyCode::Right if self.page == 'd' => {
                let n = self.v["hs"].as_array().map_or(0, Vec::len);
                if n > 0 {
                    self.gpu = (self.gpu + 1) % n;
                }
            }
            _ => match c {
                'q' | 'r' => self.confirm = Some(c),
                'c' => self.color = (self.color + 1) % 3,
                ' ' => {
                    self.paused = !self.paused;
                    if !self.paused {
                        self.offset = 0
                    }
                }
                's' | 'p' | 'h' | 'l' | 'd' | 'g' | 'i' => {
                    self.page = if self.page == c { '\0' } else { c }
                }
                'e' => {
                    self.export_report();
                }
                _ => self.page = '\0',
            },
        }
        None
    }

    fn export_report(&mut self) {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let path = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(format!("megaminer-diagnostic-{stamp}.json"));
        let checksum = (|| -> io::Result<String> {
            use sha2::{Digest, Sha256};
            let mut file = fs::File::open(std::env::current_exe()?)?;
            let mut hash = Sha256::new();
            io::copy(&mut file, &mut hash)?;
            Ok(hex::encode(hash.finalize()))
        })()
        .ok();
        let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"source_commit":option_env!("MEGAMINER_SOURCE_COMMIT"),"executable_sha256":checksum,"exported_unix":stamp,"stats":self.v,"history":self.samples.iter().map(|(t,h,p)|serde_json::json!({"uptime_secs":t,"hashrate_hs":h,"gpu_power_w":p})).collect::<Vec<_>>(),"system":{"os":env::consts::OS,"arch":env::consts::ARCH,"logical_cpus":std::thread::available_parallelism().ok().map(|n|n.get()),"memory":fs::read_to_string("/proc/meminfo").ok().map(|s|s.lines().filter(|l|l.starts_with("MemTotal:")||l.starts_with("MemAvailable:")).collect::<Vec<_>>().join("\n"))}});
        match std::fs::write(
            &path,
            serde_json::to_vec_pretty(&report).unwrap_or_default(),
        ) {
            Ok(()) => self.receive(Message::Event(
                "EXPORT".into(),
                format!("Diagnostic report written to {}", path.display()),
            )),
            Err(e) => self.receive(Message::Event(
                "ERROR".into(),
                format!("Diagnostic export failed: {e}"),
            )),
        }
    }
}
struct Restore {
    alternate: bool,
}
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        if self.alternate {
            let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
        }
    }
}
fn interactive(rx: &mpsc::Receiver<Message>, mut dashboard_at: Option<Instant>) -> io::Result<()> {
    let mut ui = Ui::default();
    ui.color = load_theme();
    let period = Duration::from_millis(
        env::var("Z0_DISPLAY_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1000)
            .clamp(100, 60000),
    );
    enable_raw_mode()?;
    let mut guard = Restore { alternate: false };
    let mut terminal = None;
    let stop = Arc::new(AtomicBool::new(false));
    let mut ids = vec![];
    let mut signals = vec![signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM];
    #[cfg(unix)]
    signals.push(signal_hook::consts::SIGHUP);
    for sig in signals {
        ids.push(signal_hook::flag::register(sig, stop.clone())?);
    }
    let mut dirty = true;
    let mut last = Instant::now();
    let action = loop {
        if stop.load(Ordering::Relaxed) {
            break 'q';
        }
        for m in rx.try_iter().take(128) {
            dirty |= matches!(&m, Message::Event(..)) && !ui.paused;
            ui.receive(m);
        }
        if terminal.is_none() && dashboard_at.is_none_or(|at| Instant::now() >= at) {
            execute!(io::stdout(), EnterAlternateScreen)?;
            guard.alternate = true;
            terminal = Some(Terminal::new(CrosstermBackend::new(io::stdout()))?);
        }
        if let Some(screen) = &mut terminal {
            if dirty || last.elapsed() >= period {
                screen.draw(|f| ui.render(f))?;
                last = Instant::now();
                dirty = false;
            }
        }
        if input::poll(Duration::from_millis(40))? {
            match input::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                        break 'q';
                    }
                    dashboard_at = None;
                    let previous_theme = ui.color;
                    if let Some(c) = ui.key(k.code) {
                        break c;
                    }
                    if ui.color != previous_theme {
                        let theme = ui.color;
                        let status = match save_theme(theme) {
                            Ok(()) => {
                                format!("COLOR Theme {}: {} (saved)", theme + 1, theme_name(theme))
                            }
                            Err(error) => format!(
                                "COLOR Theme {}: {} (save failed: {error})",
                                theme + 1,
                                theme_name(theme)
                            ),
                        };
                        let stamp = SystemTime::now()
                            .duration_since(SystemTime::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs();
                        ui.receive(Message::Event(
                            format!(
                                "{:02}:{:02}:{:02}",
                                stamp / 3600 % 24,
                                stamp / 60 % 60,
                                stamp % 60
                            ),
                            status,
                        ));
                    }
                    dirty = true;
                }
                Event::Resize(..) => dirty = true,
                _ => {}
            }
        }
    };
    for id in ids {
        signal_hook::low_level::unregister(id);
    }
    drop(terminal);
    drop(guard);
    #[cfg(unix)]
    if action == 'r' {
        use std::os::unix::process::CommandExt;
        let err = std::process::Command::new(env::current_exe()?)
            .args(env::args_os().skip(1))
            .exec();
        eprintln!("Restart failed: {err}");
        std::process::exit(1)
    }
    std::process::exit(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_and_color() {
        let mut ui = Ui::default();
        ui.receive(Message::Stats(serde_json::json!({"hs":[120000000,110000000],"gpus":[{"power":55},{"power":45}],"ar":[10,1]})));
        assert_eq!(total_power(&ui.v), Some(100.));
        assert_eq!(efficiency(sum(&ui.v["hs"]), total_power(&ui.v)), "2.30");
        for mode in 0..3 {
            ui.color = mode;
            for (w, h) in [(1, 1), (80, 24), (132, 40)] {
                let mut term = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
                for page in ['s', 'p', 'h', 'l'] {
                    ui.page = page;
                    term.draw(|f| ui.render(f)).unwrap();
                }
            }
        }
    }

    #[test]
    fn theme_one_is_neon_and_c_cycles_three_themes() {
        let mut ui = Ui::default();
        assert_eq!(ui.color, 0, "new sessions default to theme 1 neon");
        for expected in [1, 2, 0] {
            assert_eq!(ui.key(KeyCode::Char('c')), None);
            assert_eq!(ui.color, expected);
        }
        assert_eq!(parse_theme("1"), Some(0));
        assert_eq!(parse_theme("2"), Some(1));
        assert_eq!(parse_theme("3"), Some(2));
        assert_eq!(theme_name(0), "neon");
        assert_eq!(theme_name(1), "black and white");
        assert_eq!(theme_name(2), "grayscale");
        assert_eq!(ui.key(KeyCode::Char('h')), None);
        assert_eq!(ui.page, 'h');
    }

    #[test]
    fn hiveos_screen_terminal_keeps_color_and_explicit_mono_option_works() {
        assert_eq!(terminal_color_mode_from("", "", "screen"), 2);
        assert_eq!(terminal_color_mode_from("", "", "screen-256color"), 1);
        assert_eq!(terminal_color_mode_from("", "truecolor", "screen"), 0);
        assert_eq!(terminal_color_mode_from("mono", "truecolor", "xterm"), 3);
        assert_eq!(ansi8(0, 255, 255), Color::Cyan);
    }

    #[test]
    fn clock_columns_use_actual_only_when_no_configured_value_exists() {
        let g = serde_json::json!({"core":2002,"memory":7001,"actual_core_offset":0,"actual_memory_offset":-100});
        assert_eq!(clock_column(&g, "core_lock", "core", true), "2002A");
        assert_eq!(clock_column(&g, "memory_lock", "memory", true), "7001A");
        assert_eq!(
            clock_column(&g, "core_offset", "actual_core_offset", false),
            "0A"
        );
        assert_eq!(
            clock_column(&g, "memory_offset", "actual_memory_offset", false),
            "-100A"
        );
        let g = serde_json::json!({"core_lock":"1800","core":1800,"memory_lock":"405","memory":810,"core_offset":"150","actual_core_offset":0,"memory_offset":"0","actual_memory_offset":500});
        assert_eq!(clock_column(&g, "core_lock", "core", true), "1800");
        assert_eq!(clock_column(&g, "memory_lock", "memory", true), "405");
        assert_eq!(
            clock_column(&g, "core_offset", "actual_core_offset", false),
            "150"
        );
        assert_eq!(
            clock_column(&g, "memory_offset", "actual_memory_offset", false),
            "0"
        );
        assert_eq!(
            clock_column(
                &serde_json::json!({"core":1800}),
                "core_offset",
                "actual_core_offset",
                false
            ),
            "N/A"
        );
        assert_eq!(
            clock_column(
                &serde_json::json!({"core_lock":"0","core":210}),
                "core_lock",
                "core",
                true
            ),
            "210A"
        );
    }

    #[test]
    fn configured_and_measured_clocks_use_correct_units() {
        let mut gpu = serde_json::json!({"core_lock":"1800","core":1800,"memory_lock":"405","memory":810,"core_offset":"150","memory_offset":"0"});
        assert_eq!(clock_status(&gpu), "Matches configured target");
        gpu["memory"] = serde_json::json!(7001);
        assert_eq!(clock_status(&gpu), "Mismatch");
        gpu["memory"] = V::Null;
        assert_eq!(clock_status(&gpu), "Telemetry unavailable");
    }

    #[test]
    fn grayscale_theme_raises_dark_palette_colors_for_black_background() {
        assert!(visible_grayscale(0x000000) >= 160);
        assert!(visible_grayscale(0x333333) >= 160);
        assert_eq!(visible_grayscale(0xffffff), 255);
    }

    #[test]
    fn selected_theme_persists_as_a_user_setting() {
        let dir = env::temp_dir().join(format!("z0-theme-test-{}", std::process::id()));
        let path = dir.join("megaminer/z0-color.txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        save_theme_at(&path, 2).unwrap();
        assert_eq!(read_theme(&path), Some(2));
        save_theme_at(&path, 0).unwrap();
        assert_eq!(read_theme(&path), Some(0));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn power_limit_labels_identify_configured_and_enforced_sources() {
        let gpu = serde_json::json!({"hive_power_limit":"180","enforced_power_limit":250.0});
        assert_eq!(power_limit_display(&gpu), "180C");
        assert_eq!(
            limit_detail(&gpu),
            " Configured PL 180 W (HiveOS configured)   Enforced PL 250 W (NVIDIA driver)"
        );
        let enforced_only = serde_json::json!({"hive_power_limit":"0","enforced_power_limit":80.0});
        assert_eq!(power_limit_display(&enforced_only), "80E");
    }
    #[test]
    fn scroll_and_confirm() {
        let mut ui = Ui::default();
        for _ in 0..600 {
            ui.receive(Message::Event("t".into(), "event".into()));
        }
        assert_eq!(ui.history.len(), 512);
        ui.key(KeyCode::PageUp);
        assert_eq!(ui.offset, 10);
        ui.key(KeyCode::End);
        assert!(!ui.paused);
        assert_eq!(ui.key(KeyCode::Char('R')), None);
        assert_eq!(ui.key(KeyCode::Char('n')), None);
        ui.key(KeyCode::Char('Q'));
        assert_eq!(ui.key(KeyCode::Char('Y')), Some('q'));
    }

    #[test]
    fn s_key_opens_statistics_page_with_share_and_gpu_details() {
        let mut ui = Ui::default();
        let mut snapshot = two_gpus();
        snapshot["ar"] = serde_json::json!([12, 2]);
        snapshot["stale"] = serde_json::json!(1);
        snapshot["gpu_ar"] = serde_json::json!([[7, 1, 1, 0], [5, 1, 0, 0]]);
        snapshot["gpu_unassigned"] = serde_json::json!(0);
        snapshot["developer_ar"] = serde_json::json!([3, 1]);
        snapshot["developer_stale"] = serde_json::json!(0);
        ui.receive(Message::Stats(snapshot));

        ui.key(KeyCode::Char('S'));
        assert_eq!(ui.page, 's');
        let page = ui.statistics();
        let text = page.iter().map(ToString::to_string).collect::<String>();
        assert!(text.contains("MINING STATISTICS"));
        assert!(text.contains("User shares: accepted 12"));
        assert!(text.contains("GPU A"));
        assert!(text.contains("accepted 7 rejected 1 stale 1"));

        ui.key(KeyCode::Esc);
        assert_eq!(ui.page, '\0');
        let device_hints = ui
            .header(120, 30)
            .iter()
            .map(ToString::to_string)
            .collect::<String>();
        assert!(device_hints.contains("D Extended GPU Info"));
        assert!(!device_hints.contains("C Color"));
        assert!(!device_hints.contains("H Help"));
    }

    #[test]
    fn main_footer_shows_color_and_help_shortcuts() {
        use ratatui::backend::TestBackend;
        let mut ui = Ui::default();
        ui.page = '\0';
        let mut term = Terminal::new(TestBackend::new(140, 24)).unwrap();
        term.draw(|f| ui.render(f)).unwrap();
        let text = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(
            text.contains("S Stats | P Pool | L Log | C Color"),
            "{text}"
        );
        assert!(
            text.contains("Space Log Pause | H Help | R Restart | Q Quit"),
            "{text}"
        );
    }

    #[test]
    fn devices_view_shows_oc_values_and_hides_color_help_hints() {
        let mut ui = Ui::default();
        let mut snap = two_gpus();
        snap["gpus"][0] = serde_json::json!({
            "index":0,"name":"RTX 3060","temp":57,"power":34.3,"core":1800,"memory":810,
            "hive_core_config":"150","core_lock":"1800","core_offset":"150",
            "hive_memory_config":"0","memory_lock":"405","memory_offset":"0",
            "hive_power_limit":"80","enforced_power_limit":80.0,"fan_setting":"0","voltage":null
        });
        ui.receive(Message::Stats(snap));
        ui.page = '\0';

        let rows = ui.header(260, 30);
        let text = rows.iter().map(ToString::to_string).collect::<String>();
        for label in [
            "GPU  MODEL",
            "MH/s",
            "W",
            "MH/W",
            "°C",
            "LCC",
            "CCO",
            "LMC",
            "MCO",
            "FAN",
            "PL",
            "MV",
            "TOTAL",
        ] {
            assert!(text.contains(label), "missing {label} from {text}");
        }
        let header = rows
            .iter()
            .map(ToString::to_string)
            .find(|r| r.contains("LCC"))
            .unwrap();
        let gpu_row = rows
            .iter()
            .map(ToString::to_string)
            .find(|r| r.contains("RTX 3060"))
            .unwrap();
        let expected_gpu = format!(
            "{:>3}  {:<20.20} {:>7} {:>6} {:>5} {:>6} {:>5} {:>5} {:>5} {:>5} {:>3} {:>5} {:>4}",
            "0",
            "RTX 3060",
            "10.00",
            "34.30",
            "0.29",
            "57.00",
            "1800",
            "150",
            "405",
            "0",
            "0",
            "80C",
            "N/A"
        );
        assert_eq!(gpu_row, expected_gpu);
        let total_row = rows
            .iter()
            .map(ToString::to_string)
            .find(|r| r.contains("TOTAL"))
            .unwrap();
        assert_eq!(
            total_row,
            format!(
                "{:>3}  {:<20.20} {:>7} {:>6} {:>5}",
                "", "TOTAL", "30.00", "54.30", "0.55"
            )
        );
        assert!(!header.contains("CORE"));
        assert!(!header.contains("MEM"));
        assert!(!text.contains("C Color"));
        assert!(!text.contains("H Help"));

        let mut term = Terminal::new(ratatui::backend::TestBackend::new(260, 30)).unwrap();
        term.draw(|f| ui.render(f)).unwrap();
        let screen = term
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(!screen.contains("C color"));
        assert!(!screen.contains("H help"));

        ui.page = 'd';
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(260, 30)).unwrap();
        term.draw(|f| ui.render(f)).unwrap();
        let screen = term
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(!screen.contains("C color"));
        assert!(!screen.contains("H help"));
        assert!(screen.contains("Configured PL 80 W (HiveOS configured)"));
        assert!(screen.contains("Enforced PL 80 W (NVIDIA driver)"));
        assert!(!ui
            .extended_gpu(260)
            .iter()
            .any(|r| r.to_string().contains("Core offset")));
    }

    #[test]
    fn dashboard_shows_pool_tip_separately_from_job_events() {
        let mut ui = Ui::default();
        let mut snap = two_gpus();
        snap["z0_height"] = serde_json::json!(32778);
        ui.receive(Message::Stats(snap));
        let text = ui
            .header(200, 20)
            .iter()
            .map(ToString::to_string)
            .collect::<String>();
        assert!(text.contains("Z0 Block: 32778"));
        assert!(!text.contains("height"));
    }

    fn two_gpus() -> V {
        serde_json::json!({"uptime":12,"hs":[10_000_000,20_000_000],"gpus":[{"index":0,"name":"GPU A","power":10.0},{"index":1,"name":"GPU B","power":20.0}]})
    }

    #[test]
    fn gpu_navigation_wraps_and_stats_refresh_preserves_selection() {
        let mut ui = Ui::default();
        ui.receive(Message::Stats(two_gpus()));
        ui.page = 'd';
        ui.key(KeyCode::Left);
        assert_eq!(ui.gpu, 1);
        assert!(ui
            .extended_gpu(100)
            .iter()
            .any(|r| r.to_string().contains("Device 2 of 2")));
        ui.receive(Message::Stats(two_gpus()));
        assert_eq!(ui.gpu, 1);
        ui.key(KeyCode::Right);
        assert_eq!(ui.gpu, 0);
    }

    #[test]
    fn history_is_bounded_and_dashboard_pages_render() {
        let mut ui = Ui::default();
        for n in 0..500 {
            ui.receive(Message::Stats(
                serde_json::json!({"uptime":n,"hs":[10_000_000],"gpus":[{"power":5.0}]}),
            ));
        }
        assert_eq!(ui.samples.len(), 360);
        for page in ['\0', 'd', 'g', 'i', 'p', 'h', 'l'] {
            ui.page = page;
            let mut term = Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
            term.draw(|f| ui.render(f)).unwrap();
        }
        ui.page = 'i';
        assert!(ui
            .system_info(100)
            .iter()
            .any(|r| r.to_string().contains("Estimated GPU energy")));
    }

    #[test]
    fn electricity_rate_defaults_and_accepts_override() {
        assert_eq!(electricity_rate(None), 0.10);
        assert_eq!(electricity_rate(Some("0.25")), 0.25);
        assert_eq!(electricity_rate(Some("0")), 0.0);
        assert_eq!(electricity_rate(Some("1000")), 1000.0);
        assert_eq!(electricity_rate(Some("-1")), 0.10);
        assert_eq!(electricity_rate(Some("1000.01")), 0.10);
        assert_eq!(electricity_rate(Some("invalid")), 0.10);
    }
}
