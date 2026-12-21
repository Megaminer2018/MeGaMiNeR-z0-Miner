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
    env,
    io::{self, IsTerminal},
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
pub fn start() {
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
            if interactive(&rx).is_ok() {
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
        match self.color {
            0 => Color::Rgb(r, g, b),
            1 => Color::Indexed(16 + 36 * (r / 43) + 6 * (g / 43) + b / 43),
            _ => Color::White,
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
                if self.samples.back().map_or(true, |s| s.0 != uptime) {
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
        rows.push(Line::from(vec![
            s(
                if connected { OK } else { ERR },
                if connected {
                    " ONLINE ".into()
                } else {
                    " OFFLINE ".into()
                },
            ),
            s(
                POOL,
                format!(
                    "{} QUIC/UDP  {}  {} ms",
                    show(&v["pool"]),
                    age(&v["connection_secs"]),
                    number(v["latency_ms"].as_f64())
                ),
            ),
        ]));
        rows.push(Line::from(s(
            POOL,
            format!(
                " Pool 10m {}  1h {}  Local 1m {} MH/s",
                rate(v["pool_10m"].as_f64()),
                rate(v["pool_1h"].as_f64()),
                rate(sum(&v["averages"][0]))
            ),
        )));
        if self.page == 'p' || height >= 24 {
            rows.push(Line::from(s(
                POOL,
                format!(
                    " Diff {}  Last job {}  Last accepted {}",
                    number(v["difficulty"].as_f64()),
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
        if self.page == 'h' {
            for line in [
                " D  extended GPU   G  graphs   I  system   E export report",
                " C  color mode     Space  pause/resume log     End  live",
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
        let name_len = if width >= 80 { 28 } else { 14 };
        let labels = format!(
            " {:3} {:name_len$} {:>9} {:>8} {:>7} {:>5}",
            "GPU", "Model", "MH/s", "Power W", "MH/W", "°C"
        );
        rows.push(Line::from(s(
            CY,
            format!("─ DEVICES {}", "─".repeat(width.saturating_sub(10))),
        )));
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
            let cells = vec![
                s(
                    WHITE,
                    format!(" {:3} {:name_len$.name_len$}", show(&g["index"]), name),
                ),
                s(CY, format!(" {:>9}", rate(h))).bold(),
                s(W, format!(" {:>8}", number(p))),
                s(EFF, format!(" {:>6}", efficiency(h, p))),
                s(
                    if t >= 90. {
                        ERR
                    } else if t >= 80. {
                        W
                    } else {
                        OK
                    },
                    format!(" {:>5}", number(g["temp"].as_f64())),
                ),
            ];
            rows.push(Line::from(cells));
        }
        rows.push(Line::from(s(
            CY,
            " D Extended GPU Info | G Graphs | I System Info | E Export | C Colors | H Help".into(),
        )));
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
                " Architecture N/A     Memory {} MiB     Manufacturer N/A",
                whole("total")
            )),
            row(" CUDA cores N/A*      Tensor cores N/A*   SM count N/A*".into()),
            row(" Compute capability N/A*     VBIOS N/A     Memory bus N/A*".into()),
            row(format!(" PCIe {}     PCIe retries N/A", show(&g["pci"]))),
            Line::from(self.span(JOB, " CLOCKS & OC SETTINGS".into()).bold()),
            row(format!(
                " Actual core {} MHz   Actual memory {} MHz   Core offset {} MHz",
                whole("core"),
                whole("memory"),
                show(&g["offset"])
            )),
            row(format!(
                " Core voltage {} mV   Power limit N/A   Fan setting N/A",
                show(&g["voltage"])
            )),
            Line::from(self.span(JOB, " LIVE TELEMETRY".into()).bold()),
            row(format!(
                " Hashrate {} MH/s   Power {} W   Efficiency {} MH/W",
                rate(v["hs"][i].as_f64()),
                number(g["power"].as_f64()),
                efficiency(v["hs"][i].as_f64(), g["power"].as_f64())
            )),
            row(format!(
                " Temperature {}°C   Fan {}%   Utilization N/A   VRAM {}/{} MiB",
                number(g["temp"].as_f64()),
                whole("fan"),
                whole("used"),
                whole("total")
            )),
            Line::from(self.span(JOB, " PERFORMANCE & HEALTH".into()).bold()),
            row(format!(
                " Shares A/R/S {}/{}/{}   Hardware errors {}",
                show(&ar[0]),
                show(&ar[1]),
                show(&ar[2]),
                show(&ar[3])
            )),
            {
                let target_core = env::var("Z0_EXPECT_CORE_CLOCK")
                    .ok()
                    .and_then(|x| x.parse::<f64>().ok());
                let target_mem = env::var("Z0_EXPECT_MEMORY_CLOCK")
                    .ok()
                    .and_then(|x| x.parse::<f64>().ok());
                let mismatch = target_core
                    .zip(g["core"].as_f64())
                    .is_some_and(|(a, b)| (a - b).abs() > 15.)
                    || target_mem
                        .zip(g["memory"].as_f64())
                        .is_some_and(|(a, b)| (a - b).abs() > 15.);
                let oc = if target_core.is_some() || target_mem.is_some() {
                    if mismatch {
                        "Mismatch"
                    } else {
                        "Matches configured target"
                    }
                } else {
                    "Not evaluated (no expected clock configured)"
                };
                row(format!(
                    " Effective hashrate N/A   Thermal/power throttling N/A   OC mismatch {oc}"
                ))
            },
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
        let cost = env::var("Z0_ELECTRICITY_COST_PER_KWH")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite() && *x >= 0.);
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
                " Electricity cost {}",
                cost.zip(kwh)
                    .map(|(c, k)| format!("{:.4} (Z0_ELECTRICITY_COST_PER_KWH={c})", k * c))
                    .unwrap_or_else(|| {
                        "not configured or telemetry unavailable (set Z0_ELECTRICITY_COST_PER_KWH)"
                            .into()
                    })
            )),
            Line::from(self.span(
                TIME,
                " Estimate uses current GPU watts × miner uptime; excludes system overhead.".into(),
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
            _ => " S stats  P pool  L log  C color  Space pause  H help  R restart  Q quit",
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
        let path = format!("megaminer-diagnostic-{stamp}.json");
        let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"exported_unix":stamp,"stats":self.v,"history":self.samples.iter().map(|(t,h,p)|serde_json::json!({"uptime_secs":t,"hashrate_hs":h,"gpu_power_w":p})).collect::<Vec<_>>()});
        match std::fs::write(
            &path,
            serde_json::to_vec_pretty(&report).unwrap_or_default(),
        ) {
            Ok(()) => self.receive(Message::Event(
                "EXPORT".into(),
                format!("Diagnostic report written to {path}"),
            )),
            Err(e) => self.receive(Message::Event(
                "ERROR".into(),
                format!("Diagnostic export failed: {e}"),
            )),
        }
    }
}
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}
fn interactive(rx: &mpsc::Receiver<Message>) -> io::Result<()> {
    let mut ui = Ui::default();
    ui.color = match env::var("Z0_COLOR").as_deref() {
        Ok("mono") => 2,
        Ok("256") => 1,
        Ok("truecolor") => 0,
        _ if env::var_os("NO_COLOR").is_some() => 2,
        _ if matches!(env::var("COLORTERM").as_deref(), Ok("truecolor" | "24bit")) => 0,
        _ if env::var("TERM").unwrap_or_default().contains("256") => 1,
        _ => 2,
    };
    let period = Duration::from_millis(
        env::var("Z0_DISPLAY_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1000)
            .clamp(100, 60000),
    );
    enable_raw_mode()?;
    let guard = Restore;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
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
        if dirty || last.elapsed() >= period {
            terminal.draw(|f| ui.render(f))?;
            last = Instant::now();
            dirty = false;
        }
        if input::poll(Duration::from_millis(40))? {
            match input::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                        break 'q';
                    }
                    if let Some(c) = ui.key(k.code) {
                        break c;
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
}
