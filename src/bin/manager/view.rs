//! A single, responsive frame for Setup and the installed manager.
use super::{Ui, VERSION, term};
use std::{
    fmt::Write as _,
    io::{self, Write as _},
};
use term::Key;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Copy, Clone)]
pub enum Tone {
    Ink,
    Dim,
    Mint,
    Lime,
    Gold,
    Iris,
    Rose,
}
use Tone::*;
impl Tone {
    fn ansi(self) -> &'static str {
        match self {
            Ink => "\x1b[38;2;246;243;255m",
            Dim => "\x1b[38;2;189;181;216m",
            Iris => "\x1b[38;2;190;169;255m",
            Mint => "\x1b[38;2;94;245;212m",
            Lime => "\x1b[38;2;219;255;107m",
            Gold => "\x1b[38;2;255;206;129m",
            Rose => "\x1b[38;2;255;152;147m",
        }
    }
}
const BASE: &str = "\x1b[48;2;22;19;45m";
const FOCUS: &str = "\x1b[48;2;56;46;92m";
const STRONG: &str = "\x1b[1m";
const NORMAL: &str = "\x1b[22m";
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .collect()
}
fn width(s: &str) -> usize {
    s.width()
}
fn clip(s: &str, n: usize) -> String {
    if width(s) <= n {
        return s.into();
    }
    if n == 0 {
        return String::new();
    }
    let mut used = 1;
    let mut body = String::new();
    for c in s.chars() {
        used += c.width().unwrap_or(0);
        if used > n {
            break;
        }
        body.push(c);
    }
    body.push('…');
    body
}
pub fn tail(s: &str, n: usize) -> String {
    let s = clean(s);
    if width(&s) <= n {
        return s;
    }
    clip(&s.chars().rev().collect::<String>(), n)
        .chars()
        .rev()
        .collect()
}
fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in s.lines() {
        let mut line = String::new();
        let mut used = 0;
        for c in clean(raw).chars() {
            let cells = c.width().unwrap_or(0);
            if used + cells > w && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            line.push(c);
            used += cells;
        }
        lines.push(line);
    }
    lines
}
pub struct Row {
    left: String,
    right: String,
    tone: Tone,
    hint: String,
}
impl Row {
    pub fn new(label: impl AsRef<str>) -> Self {
        Self {
            left: clean(label.as_ref()),
            right: String::new(),
            tone: Ink,
            hint: String::new(),
        }
    }
    pub fn tag(mut self, value: impl AsRef<str>, tone: Tone) -> Self {
        self.right = clean(value.as_ref());
        self.tone = tone;
        self
    }
    pub fn hint(mut self, text: impl AsRef<str>) -> Self {
        self.hint = clean(text.as_ref());
        self
    }
    fn render(&self, cols: usize, selected: Option<bool>, color: bool) -> String {
        let focus = selected == Some(true);
        let left = if focus {
            Ink
        } else if selected.is_none() {
            Dim
        } else {
            Ink
        };
        let mark = match selected {
            None => "  ",
            Some(true) => " ›  ",
            Some(false) => "    ",
        };
        let free = cols.saturating_sub(width(mark) + 2);
        let max_tag = free.saturating_sub(width(&self.left).min(11) + 1);
        let value = clip(&self.right, max_tag);
        let text = clip(
            &self.left,
            free.saturating_sub(width(&value) + usize::from(!value.is_empty())),
        );
        let gap = " ".repeat(free.saturating_sub(width(&text) + width(&value)));
        if !color {
            return format!("{mark}{text}{gap}{value}  ");
        }
        let bg = if focus { FOCUS } else { BASE };
        let bold = if focus { STRONG } else { NORMAL };
        let accent = if focus { Lime } else { Iris };
        format!(
            "{bg}{bold}{}{mark}{}{text}{NORMAL}{gap}{}{value}  {BASE}",
            accent.ansi(),
            left.ansi(),
            self.tone.ansi()
        )
    }
}
#[derive(Default, Clone, Copy)]
pub struct Cursor {
    pub at: usize,
    pub scroll: usize,
}
impl Cursor {
    pub fn step(&mut self, k: Key, len: usize) {
        if len == 0 {
            return;
        }
        match k {
            Key::Up | Key::Char('k') => self.at = (self.at + len - 1) % len,
            Key::Down | Key::Char('j') => self.at = (self.at + 1) % len,
            Key::Home => self.at = 0,
            Key::End => self.at = len - 1,
            Key::PageUp => self.scroll = self.scroll.saturating_sub(1),
            Key::PageDown => self.scroll = self.scroll.saturating_add(1),
            _ => (),
        }
    }
}

pub struct Screen {
    pub title: String,
    pub intro: Vec<Row>,
    pub body: String,
    pub choices: Vec<Row>,
    pub footer: String,
    pub break_before: Option<usize>,
}
impl Screen {
    pub fn new(s: impl AsRef<str>) -> Self {
        Self {
            title: clean(s.as_ref()),
            intro: Vec::new(),
            body: String::new(),
            choices: Vec::new(),
            footer: String::new(),
            break_before: None,
        }
    }
    pub fn with_text(mut self, s: impl Into<String>) -> Self {
        self.body = s.into();
        self
    }
    pub fn row(&mut self, row: Row) {
        self.intro.push(row)
    }
    pub fn push(&mut self, row: Row) {
        self.choices.push(row)
    }
    pub fn footer(&mut self, s: &str) {
        self.footer = s.into();
    }
}
fn header(cols: usize, color: bool) -> String {
    let logo = if cols >= 54 {
        "RAVE  /  Unity Editor"
    } else {
        "RAVE"
    };
    let version = format!("v{VERSION}");
    let mark = if color {
        format!("{}[{}✓{}]", Iris.ansi(), Lime.ansi(), Iris.ansi())
    } else {
        "[✓]".to_owned()
    };
    let gap = " ".repeat(cols.saturating_sub(width(logo) + version.len() + 8));
    if color {
        format!(
            " {mark}  {STRONG}{}{logo}{NORMAL}{gap}{}{version}  ",
            Ink.ansi(),
            Dim.ansi()
        )
    } else {
        format!(" {mark}  {logo}{gap}{version}  ")
    }
}
impl Ui {
    pub fn draw(&self, screen: &Screen, cursor: &mut Cursor) {
        let (columns, height) = term::size();
        let cols = columns.saturating_sub(4).clamp(12, 84);
        let left = " ".repeat(columns.saturating_sub(cols) / 2);
        let color = self.color;
        let ink = |tone: Tone| if color { tone.ansi() } else { "" };
        let strong = if color { STRONG } else { "" };
        let base = if color { BASE } else { "" };
        let regular = if color { NORMAL } else { "" };
        let compact = height < 17;
        let roomy = height >= 24;
        let mut rows = Vec::<String>::new();
        rows.push(header(cols, color));
        if !compact {
            rows.push(format!(
                " {}━━{}━━{}{}",
                ink(Iris),
                ink(Lime),
                ink(Dim),
                "─".repeat(cols.saturating_sub(6))
            ))
        }
        if roomy {
            rows.push(String::new());
        }
        let count = screen.choices.len();
        cursor.at = cursor.at.min(count.saturating_sub(1));
        let pos = if count > 1 && (screen.break_before.is_none() || count + 11 > height) {
            format!("{} / {}", cursor.at + 1, count)
        } else {
            String::new()
        };
        let name = clip(&screen.title, cols.saturating_sub(pos.len() + 5));
        let space = " ".repeat(cols.saturating_sub(width(&name) + pos.len() + 4));
        rows.push(format!(
            "  {strong}{}{name}{regular}{space}{}{pos}  ",
            ink(Iris),
            ink(Dim)
        ));

        let mut info: Vec<String> = screen
            .intro
            .iter()
            .map(|r| r.render(cols, None, color))
            .collect();
        info.extend(
            wrap(&screen.body, cols - 4)
                .into_iter()
                .map(|v| format!("  {}{v}", ink(Ink))),
        );
        let hint = screen
            .choices
            .get(cursor.at)
            .map(|r| r.hint.as_str())
            .unwrap_or("");
        let show_hint = !hint.is_empty() && height >= 11;
        let reserve = 2
            + usize::from(!compact)
            + usize::from(show_hint)
            + usize::from(roomy && !info.is_empty());
        let available = height.saturating_sub(rows.len() + reserve);
        let info_n = info.len().min(available.saturating_sub(count.clamp(1, 3)));
        let overflow = info.len().saturating_sub(info_n);
        cursor.scroll = cursor.scroll.min(overflow);
        if roomy && !info.is_empty() {
            rows.push(String::new());
        }
        rows.extend(info.into_iter().skip(cursor.scroll).take(info_n));
        if !compact {
            rows.push(String::new());
        }
        let visible = available.saturating_sub(info_n).max(1);
        let offset = (cursor.at + 1).saturating_sub(visible);
        for (i, row) in screen.choices.iter().enumerate().skip(offset).take(visible) {
            if Some(i) == screen.break_before && visible > count {
                rows.push(format!("  {}{}", ink(Dim), "─".repeat(cols - 4)));
            }
            rows.push(row.render(cols, Some(cursor.at == i), color));
        }
        if show_hint {
            if roomy && rows.len() + 3 < height {
                rows.push(String::new());
            }
            rows.push(format!(
                "  {}↳  {}{}",
                ink(Iris),
                ink(Dim),
                tail(hint, cols - 7)
            ));
        }
        let default_help = if cols < 46 {
            self.t(
                "↑↓ 이동   Enter 선택   Esc 뒤로",
                "↑↓ Move   Enter Select   Esc Back",
            )
        } else {
            self.t(
                "↑↓  이동    Enter  선택    Esc  뒤로",
                "↑↓  Move    Enter  Select    Esc  Back",
            )
        };
        let footer = if screen.footer.is_empty() {
            default_help
        } else {
            &screen.footer
        };
        let help = if overflow > 0 {
            format!(
                "PgUp/Dn {}/{}   {}",
                cursor.scroll + 1,
                overflow + 1,
                footer
            )
        } else {
            footer.to_owned()
        };
        rows.push(String::new());
        rows.push(format!("  {}{}", ink(Dim), clip(&help, cols - 3)));
        if columns < 23 || height < 8 {
            rows = vec![
                format!("{}{}", ink(Mint), clip("RAVE", columns.saturating_sub(1))),
                clip("Resize   Esc", columns.saturating_sub(1)),
            ];
        }
        // Emit a frame as one write. Cursor addressing avoids tearing and
        // terminal scrollback churn, including on the last row.
        let top = (height.saturating_sub(rows.len()) / 3).min(3);
        let mut out = String::with_capacity(4096);
        for i in 0..height {
            let row = i
                .checked_sub(top)
                .and_then(|r| rows.get(r))
                .map_or("", String::as_str);
            let _ = write!(out, "\x1b[{};1H{base}{left}{row}\x1b[K", i + 1);
        }
        let mut stdout = io::stdout().lock();
        let _ = stdout.write_all(out.as_bytes());
        let _ = stdout.flush();
    }
    pub fn choose(&self, screen: &Screen, cursor: &mut Cursor) -> Option<usize> {
        loop {
            self.draw(screen, cursor);
            match term::key() {
                Key::Back | Key::Left => return None,
                Key::Enter | Key::Right | Key::Char(' ') if !screen.choices.is_empty() => {
                    return Some(cursor.at);
                }
                key => cursor.step(key, screen.choices.len()),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_fits_both_layouts_without_color() {
        for cols in 19..=84 {
            let title = header(cols, false);
            assert_eq!(width(&title), cols);
            assert!(title.starts_with(" [✓]  RAVE"));
            assert_eq!(title.contains("Unity Editor"), cols >= 54);
            assert!(!title.contains('\x1b'));
        }
    }
    #[test]
    fn fits_korean_rows_and_strips_escape_sequences() {
        let row = Row::new("한글 프로젝트 Unity \x1b[2J").tag("Extended   1.0.0 → 1.3.0", Gold);
        for w in 20..86 {
            let line = row.render(w, Some(true), false);
            assert_eq!(width(&line), w);
            assert!(!line.contains('\x1b'));
        }
        assert_eq!(clip("프로젝트", 5), "프로…");
        assert_eq!(tail("A:/테스트", 5), "…스트");
    }
}
