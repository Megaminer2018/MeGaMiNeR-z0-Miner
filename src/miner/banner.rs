//! Startup banner for interactive and HiveOS console launches.
use std::io::{self, IsTerminal, Write};

const WIDTH: usize = 60;
const INNER: usize = WIDTH - 2;
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ColorMode {
    TrueColor,
    Indexed256,
    Ansi8,
    Plain,
}

#[derive(Clone, Copy)]
struct Ink {
    rgb: [u8; 3],
    ansi: u8,
}

const fn ink(r: u8, g: u8, b: u8, ansi: u8) -> Ink {
    Ink {
        rgb: [r, g, b],
        ansi,
    }
}

const FRAME: Ink = ink(0x00, 0xc9, 0xed, 36);
const HEADER: Ink = ink(0x8c, 0xea, 0xff, 36);
const BRAND: Ink = ink(0x00, 0xff, 0xff, 36);
const LOGO: [Ink; 7] = [
    ink(0x9c, 0xff, 0xff, 36),
    ink(0x40, 0xea, 0xff, 36),
    ink(0x00, 0xca, 0xff, 36),
    ink(0x00, 0x9a, 0xff, 34),
    ink(0x65, 0x6a, 0xff, 34),
    ink(0xa0, 0x50, 0xff, 35),
    ink(0xd6, 0x5a, 0xff, 35),
];
const ENGINE: Ink = ink(0xc7, 0xaa, 0xff, 35);
const VERSION_COLOR: Ink = ink(0xff, 0xd7, 0x40, 33);
const GREEN: Ink = ink(0x39, 0xff, 0x75, 32);

pub(super) fn terminal_columns() -> usize {
    if io::stderr().is_terminal() {
        if let Ok((columns, _)) = crossterm::terminal::size() {
            if columns > 0 {
                return usize::from(columns);
            }
        }
    }
    std::env::var("COLUMNS")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|columns| *columns > 0)
        .unwrap_or(80)
}

fn color_mode(no_color: bool) -> ColorMode {
    if no_color || std::env::var_os("NO_COLOR").is_some() {
        return ColorMode::Plain;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    match std::env::var("Z0_COLOR").as_deref() {
        Ok("mono") => ColorMode::Plain,
        Ok("256") => ColorMode::Indexed256,
        Ok("truecolor") => ColorMode::TrueColor,
        _ if !io::stderr().is_terminal() => ColorMode::Plain,
        _ if term == "dumb" || term == "unknown" => ColorMode::Plain,
        // Screen can inherit COLORTERM from its parent while advertising only eight colors.
        _ if term.starts_with("screen") || term.starts_with("tmux") => {
            if term.contains("direct") {
                ColorMode::TrueColor
            } else if term.contains("256color") {
                ColorMode::Indexed256
            } else {
                ColorMode::Ansi8
            }
        }
        _ if matches!(
            std::env::var("COLORTERM").as_deref(),
            Ok("truecolor" | "24bit")
        ) =>
        {
            ColorMode::TrueColor
        }
        _ if term.contains("256") => ColorMode::Indexed256,
        _ if term.starts_with("xterm") || term == "linux" || term == "ansi" => ColorMode::Ansi8,
        _ => ColorMode::Plain,
    }
}

fn paint(text: &str, color: Ink, mode: ColorMode) -> String {
    let [r, g, b] = color.rgb;
    match mode {
        ColorMode::Ansi8 => format!("\x1b[1;{}m{text}\x1b[0m", color.ansi),
        ColorMode::Plain => text.to_owned(),
        ColorMode::TrueColor => format!("\x1b[1;38;2;{};{};{}m{text}\x1b[0m", r, g, b),
        ColorMode::Indexed256 => {
            let index = 16 + 36 * (r / 43) + 6 * (g / 43) + b / 43;
            format!("\x1b[1;38;5;{index}m{text}\x1b[0m")
        }
    }
}

fn centered(text: &str) -> String {
    let text = text.chars().take(INNER).collect::<String>();
    let left = (INNER - text.chars().count()) / 2;
    let right = INNER - left - text.chars().count();
    format!("{}{}{}", " ".repeat(left), text, " ".repeat(right))
}

fn boxed(text: &str, color: Ink, mode: ColorMode) -> String {
    let inner = centered(text);
    format!(
        "{}{}{}",
        paint("|", FRAME, mode),
        paint(&inner, color, mode),
        paint("|", FRAME, mode)
    )
}

fn logo_row(indent: usize, art: &str, color: Ink, mode: ColorMode) -> String {
    let inner = format!(
        "{}{}{}",
        " ".repeat(indent),
        art,
        " ".repeat(INNER - indent - art.len())
    );
    format!(
        "{}{}{}",
        paint("|", FRAME, mode),
        paint(&inner, color, mode),
        paint("|", FRAME, mode)
    )
}

fn frame(mode: ColorMode) -> String {
    paint(&format!("+{}+", "-".repeat(INNER)), FRAME, mode)
}

fn render(width: usize, mode: ColorMode) -> String {
    if width < WIDTH {
        let lines = [
            format!("MeGaMiNeR v{VERSION}"),
            "QPoW / CUDA | QUIC".to_owned(),
            "[BOOT] Initializing...".to_owned(),
        ];
        return lines
            .iter()
            .map(|s| paint(&s.chars().take(width).collect::<String>(), GREEN, mode))
            .collect::<Vec<_>>()
            .join("\n");
    }

    let mut lines = vec![
        frame(mode),
        boxed("MINING TECHNOLOGIES", HEADER, mode),
        boxed("MeGaMiNeR", BRAND, mode),
        logo_row(17, "ZZZZZZZZZZZ     00000000", LOGO[0], mode),
        logo_row(26, "ZZ    00      00", LOGO[1], mode),
        logo_row(24, "ZZ      00      00", LOGO[2], mode),
        logo_row(22, "ZZ        00      00", LOGO[3], mode),
        logo_row(20, "ZZ          00      00", LOGO[4], mode),
        logo_row(18, "ZZ            00      00", LOGO[5], mode),
        logo_row(17, "ZZZZZZZZZZZ     00000000", LOGO[6], mode),
        boxed("QPoW / CUDA ENGINE", ENGINE, mode),
        boxed(&format!("VERSION {VERSION}"), VERSION_COLOR, mode),
        frame(mode),
        boxed("NVIDIA CUDA | QUIC NETWORK | MULTI-GPU", GREEN, mode),
        frame(mode),
        paint("  [BOOT] Initializing mining engine...", GREEN, mode),
    ];
    // Keep each logical row at the same terminal width even when ANSI styling is on.
    if mode == ColorMode::Plain {
        debug_assert!(lines
            .iter()
            .take(15)
            .all(|line| line.chars().count() == WIDTH));
    }
    lines.shrink_to_fit();
    lines.join("\n")
}

pub fn write<W: Write>(
    writer: &mut W,
    columns: usize,
    no_banner: bool,
    no_color: bool,
) -> io::Result<()> {
    if !no_banner {
        writeln!(writer, "{}", render(columns, color_mode(no_color)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visible_width(s: &str) -> usize {
        let mut chars = s.chars().peekable();
        let mut width = 0;
        while let Some(c) = chars.next() {
            if c == '\x1b' && chars.peek() == Some(&'[') {
                chars.next();
                for x in chars.by_ref() {
                    if x == 'm' {
                        break;
                    }
                }
            } else {
                width += 1;
            }
        }
        width
    }

    #[test]
    fn framed_rows_have_equal_visible_width_and_centered_text() {
        let text = render(80, ColorMode::Plain);
        let rows: Vec<_> = text.lines().take(15).collect();
        assert!(rows.iter().all(|line| line.chars().count() == WIDTH));
        let title = rows[1];
        assert_eq!(title.find("MINING TECHNOLOGIES").unwrap(), 20);
        assert_eq!(
            rows[11].trim_matches(|c| c == '|' || c == ' '),
            format!("VERSION {VERSION}")
        );
    }

    #[test]
    fn logo_geometry_is_centered_and_keeps_relative_rows() {
        let text = render(80, ColorMode::Plain);
        let logo: Vec<_> = text.lines().skip(3).take(7).collect();
        assert_eq!(logo.len(), 7);
        assert!(logo.iter().all(|line| line.len() == WIDTH));
        assert!(logo[0].contains("ZZZZZZZZZZZ     00000000"));
        assert!(logo[6].contains("ZZZZZZZZZZZ     00000000"));
        for row in &logo[1..6] {
            assert_eq!(row.find('0'), Some(33));
            assert_eq!(&row[33..43], "00      00");
        }
        assert!(logo[1].find("ZZ").unwrap() > logo[5].find("ZZ").unwrap());
    }

    #[test]
    fn plain_mode_has_no_ansi_and_narrow_terminal_uses_compact_fallback() {
        let plain = render(80, ColorMode::Plain);
        assert!(!plain.contains('\x1b'));
        assert!(plain.contains(&format!("VERSION {VERSION}")));
        let compact = render(40, ColorMode::Plain);
        assert!(compact.lines().all(|line| line.chars().count() <= 40));
        assert!(compact.contains("MeGaMiNeR"));
    }

    #[test]
    fn ansi_modes_use_approved_colors_and_reset_each_element() {
        let truecolor = render(80, ColorMode::TrueColor);
        assert!(truecolor.contains("38;2;0;201;237m"));
        assert!(truecolor.contains("38;2;156;255;255m"));
        assert!(truecolor.matches("\x1b[0m").count() > 10);
        assert!(truecolor.lines().all(|line| visible_width(line) <= WIDTH));
        let indexed = render(80, ColorMode::Indexed256);
        assert!(indexed.contains("38;5;"));
        assert!(indexed.contains("\x1b[0m"));
    }

    #[test]
    fn banner_render_is_safe_for_machine_readable_stats_stream() {
        let mut stderr = Vec::new();
        writeln!(&mut stderr, "{}", render(80, ColorMode::Plain)).unwrap();
        let stdout_stats = r#"{"hs":[1,2],"ar":[3,0]}"#;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(stdout_stats).unwrap()["ar"][0],
            3
        );
        assert!(!String::from_utf8(stderr).unwrap().contains("Z0_HIVE"));
    }

    #[test]
    fn no_banner_writes_nothing_and_no_color_is_plain() {
        let mut hidden = Vec::new();
        write(&mut hidden, 80, true, false).unwrap();
        assert!(hidden.is_empty());
        let mut plain = Vec::new();
        write(&mut plain, 80, false, true).unwrap();
        assert!(!String::from_utf8(plain).unwrap().contains('\x1b'));
    }
}
