// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What stands between your shells, lzrprf's terminal window and the program that draws your terminal. That program
//! lays the panes out and draws what the shells print; lzrprf checks every line of it before the window draws it, and
//! keeps your keys to itself: a key goes to one shell only, the one whose pane you pressed in last, and never to the
//! program that draws. lzrprf draws that pane's outline and its shell's number itself, over the frame, so a frame cannot
//! show you one shell while your keys go to another.
//! SYNC: window/terminal.js ; src/keys.rs ; src/lines.rs ; src/layer.rs (WINDOW terminal) ; src/terminal_tests.rs
use crate::lines::{self, Screen};
use crate::{keys, stamp};
#[cfg(not(test))]
use crate::profiles;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The most points of a frame's side: a run's place is said in 64ths of a point, in at most six digits.
const SIDE: u64 = 15_000;
/// The most panes of one frame, and the least points of a pane's side (its outline and number fit in it).
pub const PANES: usize = 64;
const PANE_SIDE: u64 = 24;
/// The most bytes of one paste.
pub const PASTE: usize = 1 << 20;
/// The outline of the pane your keys go to, and its shell's number: lzrprf's own, drawn last.
const OUTLINE: &str = "ffd60aff";
const NUMBER_INK: &str = "000000";
/// The colour a line of the drawing program's takes instead of one near the outline's: an outline and a number of its
/// own, drawn on a pane your keys do not go to, would show you one shell while your keys go to another. A colour is near
/// when each of red, green and blue is within NEAR of the outline's; a colour only equal to it would leave ffd50a, which
/// looks the same. Recoloured, not refused: a terminal's own yellow text still shows.
const APART: &str = "a08000";
const NEAR: u8 = 0x40;

/// A checked line of the drawing program's with any colour near the outline's made APART.
fn kept_apart(line: String) -> String {
    let near = |rgb: &str| {
        let channel = |at: usize| u8::from_str_radix(&rgb[at..at + 2], 16).ok();
        [(0, 0xffu8), (2, 0xd6), (4, 0x0a)].iter().all(|&(at, outline)| channel(at).is_some_and(|c| c.abs_diff(outline) <= NEAR))
    };
    // R<x>,<y>,<w>,<h>,<rrggbbaa> and X<x>u,<y>,<size>,<looks>,<rrggbb>[~<span>],<text>, as lines::checked gave them
    let mut fields: Vec<&str> = if line.starts_with('R') { line.split(',').collect() } else { line.splitn(6, ',').collect() };
    let at = 4;    // the colour is the fifth field of both
    let Some(colour) = fields.get(at).copied() else { return line };
    if colour.len() < 6 || !near(&colour[..6]) {
        return line;
    }
    let apart = format!("{APART}{}", &colour[6..]);
    fields[at] = &apart;
    fields.join(",")
}

/// The modes a shell's own output asked for, read from what it prints: the cursor keys' application form (mode 1) and
/// bracketed paste (mode 2004). Only the shell sets them; nothing else is read for them.
#[derive(Default)]
pub struct Modes {
    pub cursor_keys: AtomicBool,
    pub bracketed: AtomicBool,
    /// Presses told to the shell (1000, 1002, 1003), and in the SGR form (1006).
    pub mouse: AtomicBool,
    pub sgr: AtomicBool,
    /// The last bytes read, where a sequence that comes in two reads begins.
    tail: Mutex<Vec<u8>>,
}

impl Modes {
    /// Whether the shell asked for presses: in the SGR form or not; none when it did not ask.
    pub fn presses(&self) -> Option<bool> {
        self.mouse.load(Ordering::Relaxed).then(|| self.sgr.load(Ordering::Relaxed))
    }

    /// Reads what the shell printed for ESC [ ? <modes> h and ESC [ ? <modes> l.
    pub fn seen(&self, bytes: &[u8]) {
        let mut tail = self.tail.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let all = [tail.as_slice(), bytes].concat();
        let mut at = 0;
        while let Some(found) = all[at..].windows(3).position(|w| w == b"\x1b[?") {
            let start = at + found + 3;
            let end = all[start..].iter().position(|b| !(b.is_ascii_digit() || *b == b';')).map(|n| start + n);
            let Some(end) = end else { break };
            if let set @ (b'h' | b'l') = all[end] {
                for mode in all[start..end].split(|b| *b == b';') {
                    match mode {
                        b"1" => self.cursor_keys.store(set == b'h', Ordering::Relaxed),
                        b"2004" => self.bracketed.store(set == b'h', Ordering::Relaxed),
                        b"1000" | b"1002" | b"1003" => self.mouse.store(set == b'h', Ordering::Relaxed),
                        b"1006" => self.sgr.store(set == b'h', Ordering::Relaxed),
                        _ => {}
                    }
                }
            }
            at = end;
        }
        // A sequence may be cut at the end: the last bytes are read again with the next. Read twice, a sequence sets
        // the same mode again, in the same order, so nothing is changed by it.
        *tail = all[all.len().saturating_sub(32)..].to_vec();
    }
}

/// One pane of a frame: the shell whose output it shows, and its place in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub shell: u32,
    pub x: u64,
    pub y: u64,
    pub w: u64,
    pub h: u64,
}

impl Pane {
    fn holds(&self, x: u64, y: u64) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
    fn meets(&self, other: &Pane) -> bool {
        self.x < other.x + other.w && other.x < self.x + self.w && self.y < other.y + other.h && other.y < self.y + self.h
    }
}

/// A frame being read: its size, its checked lines and its panes. One line of no form refuses all of it.
struct Coming {
    screen: Screen,
    lines: Vec<String>,
    panes: Vec<Pane>,
}

/// What the window is to be told, what a shell is to be written, what the drawing program is to be told.
#[derive(Debug, PartialEq)]
pub enum Act {
    Window(Vec<String>),
    Shell(u32, Vec<u8>),
    Drawer(String),
    /// The window is drawn again (your keys go to another shell: lzrprf's outline moved) and the drawing program is told.
    Both(Vec<String>, Vec<String>),
    /// Each of these, in order.
    All(Vec<Act>),
    Nothing,
}

/// The terminal window's state as lzrprf keeps it.
#[derive(Default)]
pub struct Relay {
    coming: Option<Coming>,
    /// The frame shown: its size, its lines and its panes.
    shown: Option<(u64, u64, Vec<String>, Vec<Pane>)>,
    /// The shell your keys go to: chosen by your press alone.
    focus: Option<u32>,
    /// Frames refused, for the log.
    pub refused: u64,
    /// Your selection, kept by lzrprf: where you pressed, and where you dragged to or let go.
    selection: Option<((u64, u64), Option<(u64, u64)>)>,
}


/// The most lines one turn of the wheel scrolls.
const WHEEL: u64 = 100;

/// What lzrprf has read of a shell for the window's lines: its cursor keys and bracketed paste, whether it asked for
/// presses (in the SGR form or not), and its terminal's columns and rows as lzrprf set them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub cursor_keys: bool,
    pub bracketed: bool,
    pub presses: Option<bool>,
    pub cols: u32,
    pub rows: u32,
}

pub type ShellModes<'a> = &'a dyn Fn(u32) -> Seen;

/// A run of text as lzrprf checked it (src/lines.rs): x in 1/64 point, its top, its size, its colour, its span in
/// points, its text.
struct TextRun<'a> {
    x: u64,
    y: u64,
    size: u64,
    colour: [u8; 3],
    span: Option<u64>,
    text: &'a str,
}

impl TextRun<'_> {
    /// A character's width in 1/64 point: its share of the span, or for a run of one, three fifths of its size.
    fn cell(&self) -> u64 {
        let count = self.text.chars().count() as u64;
        self.span.map_or(self.size * 64 * 3 / 5, |span| span * 64 / count.max(1))
    }
    /// Whether two runs' boxes overlap.
    fn meets(&self, other: &TextRun) -> bool {
        let wide = |r: &TextRun| r.cell() * r.text.chars().count() as u64;
        self.x < other.x + wide(other) && other.x < self.x + wide(self) && self.y < other.y + other.size && other.y < self.y + self.size
    }
}

fn text_run(line: &str) -> Option<TextRun<'_>> {
    let [x, y, size, _, colour, text] = <[&str; 6]>::try_from(line.strip_prefix('X')?.splitn(6, ',').collect::<Vec<_>>()).ok()?;
    let (colour, span) = match colour.split_once('~') {
        Some((colour, span)) => (colour, Some(span.parse().ok()?)),
        None => (colour, None),
    };
    let colour = [0, 2, 4].map(|at| colour.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok()));
    let [Some(r), Some(g), Some(b)] = colour else { return None };
    Some(TextRun { x: x.strip_suffix('u')?.parse().ok()?, y: y.parse().ok()?, size: size.parse().ok()?, colour: [r, g, b], span, text })
}

/// A rectangle lzrprf checked, R<x>,<y>,<w>,<h>,<rrggbbaa>: its box in points and its colour.
fn rect(line: &str) -> Option<([u64; 4], [u8; 4])> {
    let [x, y, w, h, colour] = <[&str; 5]>::try_from(line.strip_prefix('R')?.split(',').collect::<Vec<_>>()).ok()?;
    let colour = [0, 2, 4, 6].map(|at| colour.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok()));
    let [Some(r), Some(g), Some(b), Some(a)] = colour else { return None };
    Some(([x.parse().ok()?, y.parse().ok()?, w.parse().ok()?, h.parse().ok()?], [r, g, b, a]))
}

/// The least contrast between a character and what is beneath it for the character to count as shown: 3 to 1, the
/// contrast the web asks of large text (WCAG 2), the most lenient it names.
const CONTRAST: f64 = 3.0;

/// The contrast of two colours (each 0 to 1 in sRGB), as WCAG 2 measures it: 1 to 21.
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let luminance = |c: [f64; 3]| {
        let linear = c.map(|v| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Text as encodeURIComponent writes it, which the window reads back with decodeURIComponent.
fn encoded(text: &str) -> String {
    text.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

/// The terminal's actions the window says by name, from its shortcuts: the drawing program hears the name alone, and a
/// focus action is lzrprf's own.
const ACTIONS: [&str; 19] = ["split-right", "split-down", "close-pane", "focus-left", "focus-right", "focus-up", "focus-down", "size-left", "size-right",
    "size-up", "size-down", "equalise", "tab-new", "tab-close", "tab-next", "tab-prev", "tab-left", "tab-right", "save"];

/// A number of the window's lines: "0" or 1 to 6 digits with no leading 0.
fn number(text: &str) -> Option<u64> {
    (text == "0" || (!text.starts_with('0') && (1..=6).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()))).then(|| text.parse().ok())?
}

impl Relay {
    /// The title the window shows: lzrprf's, never the drawing program's.
    pub fn titled() -> Act {
        Act::Window(vec!["T Terminal".into()])
    }

    /// The shell your keys go to, for the tests.
    #[cfg(test)]
    pub fn focus(&self) -> Option<u32> {
        self.focus
    }

    /// A line of the drawing program. `ours` says whether a shell is one this program started.
    pub fn drawn(&mut self, line: &str, ours: &dyn Fn(u32) -> bool) -> Act {
        if let Some(size) = line.strip_prefix("F ") {
            let sides: Vec<Option<u64>> = size.split(' ').map(number).collect();
            self.coming = match sides[..] {
                [Some(wide), Some(high)] if (1..=SIDE).contains(&wide) && (1..=SIDE).contains(&high) => Some(Coming { screen: Screen::new(wide, high), lines: Vec::new(), panes: Vec::new() }),
                _ => None,
            };
            if self.coming.is_none() {
                self.refused += 1;
            }
            return Act::Nothing;
        }
        let Some(coming) = self.coming.as_mut() else { return Act::Nothing };    // a line of a refused frame, or of none
        let taken = if let Some(pane) = line.strip_prefix("P ") {
            let all: Vec<Option<u64>> = pane.split(' ').map(number).collect();
            match all[..] {
                [Some(shell), Some(x), Some(y), Some(w), Some(h)] => {
                    let pane = Pane { shell: shell as u32, x, y, w, h };
                    let inside = w >= PANE_SIDE && h >= PANE_SIDE && x + w <= coming.screen.wide && y + h <= coming.screen.high;
                    let alone = coming.panes.iter().all(|other| other.shell != pane.shell && !other.meets(&pane));
                    let fits = coming.panes.len() < PANES && inside && alone && ours(pane.shell);
                    if fits {
                        coming.panes.push(pane);
                    }
                    fits
                }
                _ => false,
            }
        } else if line == "E" {
            let coming = self.coming.take().expect("read above");
            let (wide, high) = (coming.screen.wide, coming.screen.high);
            self.shown = Some((wide, high, coming.lines, coming.panes));
            return self.shown_again();
        } else {
            match lines::checked(line, &mut coming.screen) {
                Some(line) => {
                    coming.lines.push(kept_apart(line));
                    true
                }
                None => false,
            }
        };
        if !taken {
            self.coming = None;
            self.refused += 1;
        }
        Act::Nothing
    }

    /// The frame shown, with lzrprf's outline and number over it: after a frame, and after your press moved the focus.
    /// The text lzrprf drew inside your selection, in reading order: each character of a run it drew whose cell lies
    /// between the two points, a line for each row. A cell is the run's span shared by its characters (a run with no span
    /// is one cell); its row is from the run's top to its size below. None without a selection, or with nothing inside.
    fn copied(&self) -> Option<String> {
        let ((ax, ay), Some((bx, by))) = self.selection? else { return None };
        let (from, to) = if (ay, ax) <= (by, bx) { ((ax, ay), (bx, by)) } else { ((bx, by), (ax, ay)) };
        let (_, _, lines, _) = self.shown.as_ref()?;
        let runs: Vec<(usize, TextRun)> = lines.iter().enumerate().filter_map(|(at, line)| Some((at, text_run(line)?))).collect();
        let rects: Vec<(usize, [u64; 4], [u8; 4])> = lines.iter().enumerate().filter_map(|(at, line)| Some((at, rect(line)?))).map(|(at, (b, c))| (at, b, c)).collect();
        let mut rows: std::collections::BTreeMap<u64, Vec<(u64, char)>> = Default::default();
        for (at, run) in &runs {
            // Runs drawn over one another: neither is text you could read.
            if runs.iter().any(|(other, them)| other != at && run.meets(them)) {
                continue;
            }
            let cell = run.cell();
            for (n, c) in run.text.chars().enumerate() {
                let left = run.x + n as u64 * cell;
                let (centre, top, bottom) = ((left + cell / 2) / 64, run.y, run.y + run.size);
                let middle = top + run.size / 2;
                let covers = |b: &[u64; 4]| (b[0]..b[0] + b[2]).contains(&centre) && (b[1]..b[1] + b[3]).contains(&middle);
                // A character a later rectangle covers is not shown; one in a colour too near what is beneath is not read.
                if rects.iter().any(|(r, b, _)| r > at && covers(b)) {
                    continue;
                }
                let beneath = rects.iter().filter(|(r, b, _)| r < at && covers(b)).fold([0.0f64; 3], |under, (_, _, c)| {
                    let a = f64::from(c[3]) / 255.0;
                    [0, 1, 2].map(|i| under[i] * (1.0 - a) + f64::from(c[i]) / 255.0 * a)
                });
                if contrast(run.colour.map(|v| f64::from(v) / 255.0), beneath) < CONTRAST {
                    continue;
                }
                let before = bottom <= from.1 || (top <= from.1 && from.1 < bottom && centre < from.0);
                let after = top > to.1 || (top <= to.1 && to.1 < bottom && centre > to.0);
                if !before && !after {
                    rows.entry(top).or_default().push((left, c));
                }
            }
        }
        let text: Vec<String> = rows.into_values().map(|mut row| {
            row.sort_by_key(|(left, _)| *left);
            row.into_iter().map(|(_, c)| c).collect::<String>().trim_end().to_string()
        }).collect();
        let text = text.join("\n");
        (!text.is_empty() && text.len() <= PASTE).then_some(text)
    }

    /// A point of the window's lines, "<x> <y>", inside the frame shown.
    fn inside(&self, at: &str) -> Option<(u64, u64)> {
        let at: Vec<Option<u64>> = at.split(' ').map(number).collect();
        let [Some(x), Some(y)] = at[..] else { return None };
        let (wide, high, _, _) = self.shown.as_ref()?;
        (x < *wide && y < *high).then_some((x, y))
    }

    /// A focus action: your keys go to the pane beside the one they go to, on that side, the nearest, and of those the one
    /// whose edge is nearest; lzrprf moves its outline and the drawing program is told. Nothing without such a pane.
    fn focus_moved(&mut self, side: &str) -> Act {
        let Some((_, _, _, panes)) = &self.shown else { return Act::Nothing };
        let Some(at) = panes.iter().find(|pane| Some(pane.shell) == self.focus) else { return Act::Nothing };
        let across = |p: &Pane| p.y < at.y + at.h && at.y < p.y + p.h;
        let along = |p: &Pane| p.x < at.x + at.w && at.x < p.x + p.w;
        let beside = |p: &Pane| -> Option<(u64, u64)> {
            match side {
                "right" if p.x >= at.x + at.w && across(p) => Some((p.x - (at.x + at.w), p.y.abs_diff(at.y))),
                "left" if p.x + p.w <= at.x && across(p) => Some((at.x - (p.x + p.w), p.y.abs_diff(at.y))),
                "down" if p.y >= at.y + at.h && along(p) => Some((p.y - (at.y + at.h), p.x.abs_diff(at.x))),
                "up" if p.y + p.h <= at.y && along(p) => Some((at.y - (p.y + p.h), p.x.abs_diff(at.x))),
                _ => None,
            }
        };
        let Some(next) = panes.iter().filter_map(|p| beside(p).map(|key| (key, p.shell))).min().map(|(_, shell)| shell) else { return Act::Nothing };
        self.focus = Some(next);
        match self.shown_again() {
            Act::Window(lines) => Act::Both(lines, vec![format!("focus {next}")]),
            other => other,
        }
    }

    fn shown_again(&mut self) -> Act {
        let Some((wide, high, lines, panes)) = &self.shown else { return Act::Nothing };
        // Your keys go to a shell you see: when the frame no longer shows it, to none until you press in a pane. A frame
        // of one pane shows the one shell keys can go to.
        if !panes.iter().any(|pane| Some(pane.shell) == self.focus) {
            self.focus = if let [only] = panes[..] { Some(only.shell) } else { None };
        }
        let mut all = Vec::with_capacity(lines.len() + 8);
        all.push(format!("F {wide} {high}"));
        all.extend(lines.iter().cloned());
        if let Some(pane) = panes.iter().find(|pane| Some(pane.shell) == self.focus) {
            all.extend(outlined(pane));
        }
        all.push("E".into());
        Act::Window(all)
    }

    /// A line of the window: what you did. Only these forms are read.
    pub fn done(&mut self, line: &str, modes: ShellModes) -> Act {
        if let Some(name) = line.strip_prefix("action ") {
            return match ACTIONS.iter().find(|action| **action == name) {
                None => Act::Nothing,
                Some(name) => match name.strip_prefix("focus-") {
                    Some(side) => self.focus_moved(side),
                    None => Act::Drawer(format!("action {name}")),
                },
            };
        }
        if let Some(at) = line.strip_prefix("click ") {
            let Some((x, y)) = self.inside(at) else { return Act::Nothing };
            let press = format!("press {x} {y}");
            self.selection = Some(((x, y), None));
            let Some((_, _, _, panes)) = &self.shown else { return Act::Nothing };
            let Some(pane) = panes.iter().find(|pane| pane.holds(x, y)).copied() else { return Act::Drawer(press) };
            let pressed = pane.shell;
            // A shell that asked for presses is told this one by lzrprf, at the cell lzrprf finds under it: its pane
            // shared in the columns and rows lzrprf set on its terminal. The drawing program names no cell.
            let seen = modes(pressed);
            let report = seen.presses.filter(|_| seen.cols > 0 && seen.rows > 0).and_then(|sgr| {
                let col = ((x - pane.x) * u64::from(seen.cols) / pane.w.max(1)).min(u64::from(seen.cols) - 1) + 1;
                let row = ((y - pane.y) * u64::from(seen.rows) / pane.h.max(1)).min(u64::from(seen.rows) - 1) + 1;
                keys::reported(col as u32, row as u32, sgr)
            });
            let act = if self.focus == Some(pressed) {
                Act::Drawer(press)
            } else {
                self.focus = Some(pressed);
                match self.shown_again() {
                    Act::Window(lines) => Act::Both(lines, vec![format!("focus {pressed}"), press]),
                    _ => Act::Drawer(press),
                }
            };
            return match report {
                Some(report) => Act::All(vec![act, Act::Shell(pressed, report)]),
                None => act,
            };
        }
        for word in ["drag ", "release "] {
            if let Some(at) = line.strip_prefix(word) {
                let Some((x, y)) = self.inside(at) else { return Act::Nothing };
                if let Some((_, to)) = &mut self.selection {
                    *to = Some((x, y));
                }
                return Act::Drawer(format!("{word}{x} {y}"));
            }
        }
        if line == "copy" {
            return self.copied().map_or(Act::Nothing, |text| Act::Window(vec![format!("C {}", encoded(&text))]));
        }
        if let Some(rest) = line.strip_prefix("wheel ") {
            let Some((at, lines)) = rest.rsplit_once(' ') else { return Act::Nothing };
            let (up, count) = match lines.strip_prefix('-') {
                Some(count) => (true, count),
                None => (false, lines),
            };
            return match (self.inside(at), number(count)) {
                (Some((x, y)), Some(count)) if (1..=WHEEL).contains(&count) => Act::Drawer(format!("wheel {x} {y} {}{count}", if up { "-" } else { "" })),
                _ => Act::Nothing,
            };
        }
        if let Some(size) = line.strip_prefix("size ") {
            let sides: Vec<Option<u64>> = size.split(' ').map(number).collect();
            return match sides[..] {
                [Some(wide), Some(high)] if wide <= SIDE && high <= SIDE => Act::Drawer(format!("size {wide} {high}")),
                _ => Act::Nothing,
            };
        }
        let Some(shell) = self.focus else { return Act::Nothing };
        let Seen { cursor_keys, bracketed, .. } = modes(shell);
        let bytes = match line.strip_prefix("paste ") {
            Some(said) => keys::pasted(said.as_bytes(), PASTE, bracketed),
            None => keys::key_bytes(line.as_bytes(), cursor_keys),
        };
        bytes.map_or(Act::Nothing, |bytes| Act::Shell(shell, bytes))
    }
}

/// The outline of a pane and its shell's number, in lzrprf's colour.
fn outlined(pane: &Pane) -> Vec<String> {
    let Pane { shell, x, y, w, h } = *pane;
    let number = shell.to_string();
    let label = (8 * number.len() as u64 + 6).min(w - 4);
    vec![
        format!("R{x},{y},{w},2,{OUTLINE}"),
        format!("R{x},{},{w},2,{OUTLINE}", y + h - 2),
        format!("R{x},{y},2,{h},{OUTLINE}"),
        format!("R{},{y},2,{h},{OUTLINE}", x + w - 2),
        format!("R{},{},{label},16,{OUTLINE}", x + 2, y + 2),
        format!("X{}u,{},12,D,{NUMBER_INK},{number}", (x + 5) * 64, y + 15),
    ]
}

// ---- The window, the drawing program's socket and the shells, joined

/// The shells this program started, by handle: lzrprf's own end of each one's terminal to write your keys into, and the
/// modes its output asked for.
pub type Shells = Arc<Mutex<HashMap<u32, (std::fs::File, Arc<Modes>)>>>;

/// The window's text, in lzrprf itself: what lzrprf's own sum covers is what draws your terminal.
#[cfg(not(test))]
const SOURCE: &str = include_str!("../window/terminal.js");
/// The most bytes of one line from the drawing program or the window: a run of 2000 characters and its fields fit.
const LINE: usize = 16 * 1024;

#[cfg(test)]
pub static STAND_IN: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// Held by a test while it sets STAND_IN, so two tests never start each other's window.
#[cfg(test)]
pub static STAND_IN_HELD: Mutex<()> = Mutex::new(());

/// The window's program: osascript with the window's text, in the window's container.
#[cfg(not(test))]
fn window_words() -> Option<Vec<String>> {
    let home = std::env::var("HOME").ok().filter(|home| !home.contains(['"', '\\', '\n']))?;
    let home = format!("HOME={home}");
    Some(["/usr/bin/sandbox-exec", "-D", &home, "-p", profiles::WINDOW_CONTAINER, "/usr/bin/osascript", "-l", "JavaScript", "-e", SOURCE, "window"].map(String::from).to_vec())
}

/// In the tests, the stand-in alone: never a window on a screen.
#[cfg(test)]
fn window_words() -> Option<Vec<String>> {
    STAND_IN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// Each line read, at most LINE bytes; a longer one is passed over whole. Ends when `each` says so or the reading does,
/// and says which.
fn lines_read(from: impl Read, mut each: impl FnMut(&str) -> bool) -> String {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        line.clear();
        match (&mut from).take(LINE as u64 + 1).read_until(b'\n', &mut line) {
            Ok(0) => return "its end".into(),
            Err(why) => return format!("a failed read: {why}"),
            Ok(_) => {}
        }
        if line.last() != Some(&b'\n') {
            if line.len() <= LINE {
                return "its end, after a line with no line end".into();
            }
            let mut rest = Vec::new();
            if !matches!(from.read_until(b'\n', &mut rest), Ok(n) if n > 0) {
                return "its end, in a line too long".into();
            }
            continue;
        }
        line.pop();
        let text = String::from_utf8_lossy(&line);
        if !each(&text) {
            return "a write that failed".into();
        }
    }
}

fn written(to: &Mutex<impl Write>, lines: &[String]) -> bool {
    let mut to = to.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let all: String = lines.iter().map(|line| format!("{line}\n")).collect();
    to.write_all(all.as_bytes()).and_then(|()| to.flush()).is_ok()
}

/// lzrprf's terminal window for the drawing program at the other end of `drawer`: started, and kept until either ends.
/// What the drawing program says goes to the window only through the relay; what you do goes to your shells only through it.
/// `open` is set while the window is: it is cleared once the window and the drawing program have both ended, so a later
/// drawing program can have the next one.
/// The size a terminal holds, rows and columns, as lzrprf's window reads it from the master it keeps; elsewhere than
/// macOS there is no terminal.
pub fn size_of(master: &impl std::os::fd::AsRawFd) -> Option<(u16, u16)> {
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn ioctl(descriptor: std::ffi::c_int, request: std::ffi::c_ulong, ...) -> std::ffi::c_int;
        }
        const TIOCGWINSZ: std::ffi::c_ulong = 0x4008_7468;
        let mut size = [0u16; 4];
        // SAFETY: our own descriptor; TIOCGWINSZ writes the four u16 of a winsize.
        (unsafe { ioctl(master.as_raw_fd(), TIOCGWINSZ, size.as_mut_ptr()) } == 0).then_some((size[0], size[1]))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = master.as_raw_fd();
        None
    }
}

/// A shell's modes as the window's lines need them; a shell not kept has none.
fn shell_modes(shells: &Shells, shell: u32) -> Seen {
    let shells = shells.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    shells.get(&shell).map_or(Seen::default(), |(master, modes)| {
        let (rows, cols) = size_of(master).unwrap_or((0, 0));
        Seen {
            cursor_keys: modes.cursor_keys.load(Ordering::Relaxed),
            bracketed: modes.bracketed.load(Ordering::Relaxed),
            presses: modes.presses(),
            cols: u32::from(cols),
            rows: u32::from(rows),
        }
    })
}

pub fn window_kept(shells: Shells, drawer: UnixStream, open: Arc<AtomicBool>) -> bool {
    let Some(words) = window_words() else { return false };
    // The brain's word on how its end of the socket reads is not taken: a read that would wait waits.
    if drawer.set_nonblocking(false).is_err() {
        return false;
    }
    let child = Command::new(&words[0]).args(&words[1..]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn();
    let Ok(mut child) = child else {
        eprintln!("{} ERROR [lzrprf terminal] intention=open your terminal's window action=start it observed=it was not started", stamp::utc_now());
        return false;
    };
    let (Some(to_window), Some(from_window), Ok(to_drawer)) = (child.stdin.take(), child.stdout.take(), drawer.try_clone()) else {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    };
    let relay = Arc::new(Mutex::new(Relay::default()));
    let to_window = Arc::new(Mutex::new(to_window));
    if let Act::Window(title) = Relay::titled() {
        written(&to_window, &title);
    }
    // The window's two readers: the last of them to end says the window is no longer open.
    let left = Arc::new(std::sync::atomic::AtomicU32::new(2));
    let ended = move |left: &std::sync::atomic::AtomicU32, open: &AtomicBool| {
        if left.fetch_sub(1, Ordering::SeqCst) == 1 {
            open.store(false, Ordering::SeqCst);
            eprintln!("{} INFO [lzrprf terminal] intention=let the next drawing program have a window action=cleared the window's open flag observed=the window and its drawing program have both ended", stamp::utc_now());
        }
    };
    let (left_d, open_d) = (left.clone(), open.clone());
    let (relay_d, window_d, shells_d) = (relay.clone(), to_window.clone(), shells.clone());
    let drawing = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
        let ours = |shell: u32| shells_d.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&shell);
        let why = lines_read(&drawer, |line| {
            let act = relay_d.lock().unwrap_or_else(std::sync::PoisonError::into_inner).drawn(line, &ours);
            !matches!(act, Act::Window(lines) if !written(&window_d, &lines))
        });
        let refused = relay_d.lock().unwrap_or_else(std::sync::PoisonError::into_inner).refused;
        eprintln!("{} INFO [lzrprf terminal] intention=draw your terminal action=read the drawing program to its end observed=it ended by {why}; {refused} frame(s) refused", stamp::utc_now());
        drop(window_d.lock().map(|mut to| to.flush()));
        let _ = drawer.shutdown(std::net::Shutdown::Both);
        ended(&left_d, &open_d);
    });
    let doing = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
        let modes = |shell: u32| shell_modes(&shells, shell);
        let mut to_drawer = to_drawer;
        let why = lines_read(from_window, |line| {
            let act = relay.lock().unwrap_or_else(std::sync::PoisonError::into_inner).done(line, &modes);
            let acts = match act {
                Act::All(acts) => acts,
                act => vec![act],
            };
            acts.into_iter().all(|act| match act {
                Act::Shell(shell, bytes) => {
                    let mut shells = shells.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    if let Some((master, _)) = shells.get_mut(&shell) {
                        let _ = master.write_all(&bytes);
                    }
                    true
                }
                Act::Drawer(said) => to_drawer.write_all(format!("{said}\n").as_bytes()).is_ok(),
                Act::Window(lines) => written(&to_window, &lines),
                Act::Both(lines, said) => written(&to_window, &lines) && said.iter().all(|said| to_drawer.write_all(format!("{said}\n").as_bytes()).is_ok()),
                Act::Nothing | Act::All(_) => true,
            })
        });
        eprintln!("{} INFO [lzrprf terminal] intention=hear what you do in your terminal's window action=read it to its end observed=it ended by {why}; the window is closed", stamp::utc_now());
        // The window is closed: so is the drawing program's way to it.
        let _ = to_drawer.shutdown(std::net::Shutdown::Both);
        let _ = child.kill();
        let _ = child.wait();
        ended(&left, &open);
    });
    drawing.is_ok() && doing.is_ok()
}
