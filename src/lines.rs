// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The lines lzrprf's terminal window draws, checked by lzrprf before it draws any. The terminal's drawing is closed
//! code, so its lines are held to two forms and no other: a rectangle, and a run of text. A line of any other form, or
//! outside the window, or past a limit, is refused; a character that is never shown becomes U+FFFD.
//! SYNC: src/keys.rs ; src/lines_tests.rs

/// The window's size in points, and what its lines have used so far.
pub struct Screen {
    pub wide: u64,
    pub high: u64,
    rects: usize,
    runs: usize,
    text: usize,
}

impl Screen {
    pub fn new(wide: u64, high: u64) -> Screen {
        Screen { wide, high, rects: 0, runs: 0, text: 0 }
    }
}

/// The most rectangles, runs of text and characters of text the window is told: as for a page.
const RECTS: usize = 20_000;
const RUNS: usize = 30_000;
const TEXT: usize = 1_000_000;
/// The most characters of one run.
const RUN: usize = 2000;

/// The line in the form the window draws it, or None when it is refused.
pub fn checked(line: &str, screen: &mut Screen) -> Option<String> {
    match line.as_bytes().first()? {
        b'R' => rect(&line[1..], screen),
        b'X' => run(&line[1..], screen),
        _ => None,
    }
}

/// R<x>,<y>,<width>,<height>,<rrggbbaa>, inside the window.
fn rect(fields: &str, screen: &mut Screen) -> Option<String> {
    let [x, y, w, h, colour] = <[&str; 5]>::try_from(fields.split(',').collect::<Vec<_>>()).ok()?;
    let (x, y, w, h) = (number(x)?, number(y)?, number(w)?, number(h)?);
    let fits = w >= 1 && h >= 1 && x + w <= screen.wide && y + h <= screen.high && hex(colour, 8);
    (fits && screen.rects < RECTS).then(|| {
        screen.rects += 1;
        format!("R{fields}")
    })
}

/// X<x>u,<y>,<size>,<looks>,<rrggbb>[~<span>],<text>: x in 1/64 point, the size from 6 to 96, the looks one letter from
/// @ to O, the text 1 to 2000 characters, each never shown one as U+FFFD; a span is for two characters or more.
fn run(fields: &str, screen: &mut Screen) -> Option<String> {
    let [x, y, size, looks, colour, text] = <[&str; 6]>::try_from(fields.splitn(6, ',').collect::<Vec<_>>()).ok()?;
    let (x, y, size) = (number(x.strip_suffix('u')?)?, number(y)?, number(size)?);
    let (colour, span) = match colour.split_once('~') {
        Some((colour, span)) => (colour, Some(number(span)?)),
        None => (colour, None),
    };
    let chars = text.chars().count();
    let looks_fit = looks.len() == 1 && (b'@'..=b'O').contains(&looks.as_bytes()[0]);
    let fits = looks_fit && hex(colour, 6) && (1..=RUN).contains(&chars) && x < screen.wide * 64 && y <= screen.high && (6..=96).contains(&size)
        && span.is_none_or(|span| span >= 1 && x / 64 + span < screen.wide && chars >= 2);
    if !fits || screen.runs >= RUNS || screen.text + chars > TEXT {
        return None;
    }
    (screen.runs, screen.text) = (screen.runs + 1, screen.text + chars);
    let shown: String = text.chars().map(|c| if crate::keys::within(crate::keys::UNSHOWN, c as u32) { '\u{fffd}' } else { c }).collect();
    Some(format!("X{}", &fields[..fields.len() - text.len()]) + &shown)
}

/// A number in its one form: 0, or 1 to 6 digits with no 0 first.
fn number(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    (text == "0" || ((1..=6).contains(&b.len()) && b[0] != b'0' && b.iter().all(u8::is_ascii_digit))).then(|| text.parse().ok())?
}

/// Lowercase hexadecimal of exactly `digits` digits.
fn hex(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
