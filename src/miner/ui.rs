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
            Message::Stats(v) => self.v = v,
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
                " S  GPU details    P  pool     L  expanded log    H  help",
                " C  color mode     Space  pause/resume log     End  live",
                " ↑↓ / PgUp PgDn  history     ←→  GPU selection",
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
        let wide = width >= 105;
        let name_len = if wide { 24 } else { 13 };
        let mut labels = format!(
            " {:3} {:name_len$} {:>8} {:>8} {:>7} {:>6} {:>5} {:>5}",
            "GPU", "Model", "MH/s", "Avg 1m", "W", "MH/W", "Fan%", "°C"
        );
        if wide {
            labels.push_str("   Core   Mem    VRAM MiB")
        }
        rows.push(Line::from(s(
            CY,
            format!("─ DEVICES {}", "─".repeat(width.saturating_sub(10))),
        )));
        rows.push(Line::from(s(CY, labels)).bold());
        let count = v["hs"].as_array().map_or(0, Vec::len);
        let first = self.gpu.min(count.saturating_sub(1));
        for i in first..count {
            if i > first
                && rows.len() + if self.page == 's' { 4 } else { 1 } > height.saturating_sub(6)
            {
                break;
            }
            let g = &v["gpus"][i];
            let h = v["hs"][i].as_f64();
            let p = g["power"].as_f64();
            let name = show(&g["name"])
                .replace("NVIDIA ", "")
                .replace("GeForce ", "");
            let t = g["temp"].as_f64().unwrap_or_default();
            let whole = |field: &str| {
                g[field]
                    .as_f64()
                    .map(|n| format!("{n:.0}"))
                    .unwrap_or_else(|| "N/A".into())
            };
            let mut cells = vec![
                s(
                    WHITE,
                    format!(" {:3} {:name_len$.name_len$}", show(&g["index"]), name),
                ),
                s(
                    CY,
                    format!(" {:>8} {:>8}", rate(h), rate(v["averages"][0][i].as_f64())),
                )
                .bold(),
                s(W, format!(" {:>7}", number(p))),
                s(EFF, format!(" {:>6}", efficiency(h, p))),
                s(0x00bfff, format!(" {:>5}", whole("fan"))),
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
            if wide {
                cells.push(s(
                    WHITE,
                    format!(
                        " {:>6} {:>5}  {}/{}",
                        whole("core"),
                        whole("memory"),
                        whole("used"),
                        whole("total")
                    ),
                ))
            }
            rows.push(Line::from(cells));
            if self.page == 's' {
                let ar = &v["gpu_ar"][i];
                rows.push(Line::from(s(
                    WHITE,
                    format!(
                        " PCI {}  Core {} MHz  Offset {}  {} mV  Mem {} MHz",
                        show(&g["pci"]),
                        whole("core"),
                        show(&g["offset"]),
                        show(&g["voltage"]),
                        whole("memory")
                    ),
                )));
                rows.push(Line::from(s(
                    WHITE,
                    format!(
                        " VRAM {}/{} MiB   A/R/S {}/{}/{}   HW errors {}",
                        whole("used"),
                        whole("total"),
                        show(&ar[0]),
                        show(&ar[1]),
                        show(&ar[2]),
                        show(&ar[3])
                    ),
                )));
                rows.push(Line::from(s(JOB, averages(Some(i)))));
            }
        }
        rows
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
            KeyCode::Left => self.gpu = self.gpu.saturating_sub(1),
            KeyCode::Right => {
                self.gpu = (self.gpu + 1).min(
                    self.v["hs"]
                        .as_array()
                        .map_or(0, Vec::len)
                        .saturating_sub(1),
                )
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
                's' | 'p' | 'h' | 'l' => self.page = if self.page == c { '\0' } else { c },
                _ => self.page = '\0',
            },
        }
        None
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
}
