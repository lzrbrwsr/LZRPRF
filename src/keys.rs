// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What reaches a shell from you: a key, typed text, a paste and a press, each turned into the bytes a terminal sends.
//! Only these forms are written to a shell, so nothing else can type into it. lzrprf owns them; the browser's program
//! takes this file by path until lzrprf's own terminal window reads your keys.
//! SYNC: src/pty.rs ; src/keys_tests.rs

/// The keys that write one sequence whatever the shell asked.
const NAMED: [(&str, &[u8]); 8] = [("Space", b" "), ("Enter", b"\r"), ("Tab", b"\t"), ("Backspace", b"\x7f"), ("Escape", b"\x1b"), ("Delete", b"\x1b[3~"), ("PageUp", b"\x1b[5~"), ("PageDown", b"\x1b[6~")];

/// The cursor keys: after ESC [, or ESC O while the shell asked for the cursor keys' application form.
const CURSOR: [(&str, u8); 6] = [("ArrowUp", b'A'), ("ArrowDown", b'B'), ("ArrowRight", b'C'), ("ArrowLeft", b'D'), ("Home", b'H'), ("End", b'F')];

/// The bytes a key line writes into the terminal, or none when it is no key of these forms.
pub fn key_bytes(what: &[u8], ckm: bool) -> Option<Vec<u8>> {
    if let Some(key) = what.strip_prefix(b"key ") {
        let key = key.strip_suffix(b"\n").unwrap_or(key);
        let key = key.strip_suffix(b" shift").unwrap_or(key);
        if what == b"key Tab shift" {
            return Some(b"\x1b[Z".to_vec());
        }
        if key.len() == 1 && (0x21..=0x7e).contains(&key[0]) {
            return Some(key.to_vec());    // the character the key makes, Shift already in it
        }
        if !key.is_empty() && key.iter().all(u8::is_ascii_alphabetic) {
            let key = std::str::from_utf8(key).unwrap();
            if let Some((_, bytes)) = NAMED.iter().find(|(n, _)| *n == key) {
                return Some(bytes.to_vec());
            }
            if let Some((_, end)) = CURSOR.iter().find(|(n, _)| *n == key) {
                return Some([if ckm { &b"\x1bO"[..] } else { b"\x1b[" }, &[*end]].concat());
            }
        }
        return None;
    }
    if let Some(c) = what.strip_prefix(b"ctrl ") {
        let c = c.strip_suffix(b"\n").unwrap_or(c);
        return (c.len() == 1 && (c[0].is_ascii_lowercase() || b"@[]\\^_".contains(&c[0]))).then(|| vec![c[0].to_ascii_uppercase() & 0x1f]);
    }
    let text = what.strip_prefix(b"text ").filter(|t| !t.is_empty())?;
    let codes = decode(text)?;
    codes.iter().all(|&c| c != BEYOND && !within(UNSHOWN, c)).then(|| text.to_vec())
}

/// The bytes a paste writes, from the text as the window's encodeURIComponent wrote it, at most `most` bytes: text for the
/// shell with no control character but tabs and line ends and no character that is never shown, so nothing pasted can move the cursor, end a bracketed paste
/// or act as a key of its own; inside the brackets of a bracketed paste when the shell asked for one (`bracketed`, mode
/// 2004). None when it is no such text, too long, or nothing is left.
pub fn pasted(said: &[u8], most: usize, bracketed: bool) -> Option<Vec<u8>> {
    if said.len() > 3 * most {
        return None;
    }
    let mut raw = Vec::with_capacity(said.len());
    let mut i = 0;
    while i < said.len() {
        let c = said[i];
        if c.is_ascii_alphanumeric() || b"_.!~*'()-".contains(&c) {
            raw.push(c);
            i += 1;
        } else if c == b'%' && said.len() >= i + 3 && said[i + 1..i + 3].iter().all(|h| h.is_ascii_digit() || (b'A'..=b'F').contains(h)) {
            raw.push(u8::from_str_radix(std::str::from_utf8(&said[i + 1..i + 3]).ok()?, 16).ok()?);
            i += 3;
        } else {
            return None;
        }
    }
    if raw.len() > most {
        return None;
    }
    let spans = spans(&raw)?;
    let mut text = Vec::with_capacity(raw.len());
    let mut k = 0;
    while k < spans.len() {
        let (c, bytes) = spans[k];
        if c == 0x0d {
            text.push(b'\r');    // a line end is Return, as a terminal sends it; \r\n is one line end
            if spans.get(k + 1).is_some_and(|n| n.0 == 0x0a) {
                k += 1;
            }
        } else if c == 0x0a {
            text.push(b'\r');
        } else if c == 0x09 || !(control(c) || c == BEYOND || within(UNSHOWN, c)) {
            text.extend_from_slice(bytes);    // ESC, every other control and every character never shown go
        }
        k += 1;
    }
    if text.is_empty() {
        return None;
    }
    Some(if bracketed { [&b"\x1b[200~"[..], &text, b"\x1b[201~"].concat() } else { text })
}

/// A press at a cell, told to a shell that asked for presses: a left press and its release, in the SGR form (mode 1006)
/// when the shell asked for it, else in the old form, which has no room past column or row 223 (none then).
pub fn reported(col: u32, row: u32, sgr: bool) -> Option<Vec<u8>> {
    if sgr {
        return Some(format!("\x1b[<0;{col};{row}M\x1b[<0;{col};{row}m").into_bytes());
    }
    let (c, r) = (u8::try_from(32 + col).ok().filter(|_| col <= 223)?, u8::try_from(32 + row).ok().filter(|_| row <= 223)?);
    Some(vec![0x1b, b'[', b'M', 32, c, r, 0x1b, b'[', b'M', 35, c, r])
}

/// A control character: C0, DEL and C1.
pub fn control(c: u32) -> bool {
    c < 0x20 || (0x7f..=0x9f).contains(&c)
}

/// The code points of `bytes` as `decode` reads them, each with its bytes.
pub fn spans(bytes: &[u8]) -> Option<Vec<(u32, &[u8])>> {
    let codes = decode(bytes)?;
    let mut at = 0;
    Some(codes.into_iter().map(|c| {
        let len = match bytes[at] {
            0x00..=0x7f => 1,
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            0xf8..=0xfb => 5,
            0xfc..=0xfd => 6,
            _ => 7,
        };
        at += len;
        (c, &bytes[at - len..at])
    }).collect())
}

/// Every code point above U+10FFFF, which no class names: replaced before anything reads it.
pub const BEYOND: u32 = 0x11_0000;

/// UTF-8 read leniently: surrogates, non-characters and code points above U+10FFFF (all as BEYOND) are held, an
/// overlong form is not. None when the bytes are no such text.
pub fn decode(bytes: &[u8]) -> Option<Vec<u32>> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let (more, first, least): (usize, u64, u64) = match b {
            0x00..=0x7f => (0, b as u64, 0),
            0xc2..=0xdf => (1, (b & 0x1f) as u64, 0x80),
            0xe0..=0xef => (2, (b & 0x0f) as u64, 0x800),
            0xf0..=0xf7 => (3, (b & 0x07) as u64, 0x1_0000),
            0xf8..=0xfb => (4, (b & 0x03) as u64, 0x20_0000),
            0xfc..=0xfd => (5, (b & 0x01) as u64, 0x400_0000),
            0xfe => (6, 0, 0x8000_0000),
            _ => return None,
        };
        let mut c = first;
        for k in 1..=more {
            let next = *bytes.get(i + k)?;
            if next & 0xc0 != 0x80 {
                return None;
            }
            c = c << 6 | (next & 0x3f) as u64;
        }
        if c < least {
            return None;
        }
        out.push(if c > 0x10_ffff { BEYOND } else { c as u32 });
        i += 1 + more;
    }
    Some(out)
}

/// The code points never shown and never typed: controls, format characters, surrogates, private use, non-characters.
pub const UNSHOWN: &[(u32, u32)] = &[
    (0x0, 0x1f), (0x7f, 0x9f), (0xad, 0xad), (0x600, 0x605), (0x61c, 0x61c), (0x6dd, 0x6dd),
    (0x70f, 0x70f), (0x8e2, 0x8e2), (0x180e, 0x180e), (0x200b, 0x200f), (0x2028, 0x202e), (0x2060, 0x2064),
    (0x2066, 0x206f), (0xd800, 0xf8ff), (0xfdd0, 0xfdef), (0xfeff, 0xfeff), (0xfff9, 0xfffb), (0xfffe, 0xffff),
    (0x110bd, 0x110bd), (0x110cd, 0x110cd), (0x13430, 0x13438), (0x1bca0, 0x1bca3), (0x1d173, 0x1d17a), (0x1fffe, 0x1ffff),
    (0x2fffe, 0x2ffff), (0x3fffe, 0x3ffff), (0x4fffe, 0x4ffff), (0x5fffe, 0x5ffff), (0x6fffe, 0x6ffff), (0x7fffe, 0x7ffff),
    (0x8fffe, 0x8ffff), (0x9fffe, 0x9ffff), (0xafffe, 0xaffff), (0xbfffe, 0xbffff), (0xcfffe, 0xcffff), (0xdfffe, 0xdffff),
    (0xe0001, 0xe0001), (0xe0020, 0xe007f), (0xefffe, 0x10ffff),
];

/// Whether code point `c` is in `class`.
pub fn within(class: &[(u32, u32)], c: u32) -> bool {
    class.binary_search_by(|&(from, to)| if to < c { std::cmp::Ordering::Less } else if from > c { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }).is_ok()
}
