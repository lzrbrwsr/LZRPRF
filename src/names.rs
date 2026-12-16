// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The names the layer enforces that belong to the browser and not to the layer: which files of the state folder a brain
//! may write or read, which modules an install may choose. The application carries them beside its program, in
//! Contents/Resources/layer-names, where no brain can write; the layer reads them once at the start of a window and holds
//! no such name in its own source.
//!
//! The file is one name a line, after the list it belongs to: "shared NAME", "settings NAME", "tried NAME", "module NAME",
//! and "looked PATH": a folder under the home whose being there the window may see (a path of plain words, "/" between).
//! Blank lines and lines that begin with "#" are skipped. A list the layer does not know, a name that is not a plain word
//! (a-z, 0-9, ".", "-", "_", not begun with "."), a file that is missing, a link, not a plain file or larger than its most:
//! each is refused whole, and the window is not started. A name list never falls back to an empty one, so a broken file
//! cannot change what is allowed or protected; it only stops the window.
//! SYNC: src/roles.rs (shared) ; src/place.rs (modules) ; src/main.rs (the start) ; src/names_tests.rs ; README.md
use crate::files::{NOFOLLOW, NONBLOCK};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// DECLARED(the most bytes of the names file: a few hundred names)
const MOST: u64 = 64 * 1024;
/// DECLARED(the longest name: a file name of the state folder or a module's)
const LONGEST: usize = 64;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Names {
    /// What the brain of a window that keeps its profile may read and write in the state folder (with ".new" for each).
    pub shared: Vec<String>,
    /// The settings an incognito window reads of the profile it was opened from, and never writes.
    pub settings: Vec<String>,
    /// Files of a test's folder that stand for what the system or a service would say; a test's window only, read alone.
    pub tried: Vec<String>,
    /// The modules an install may choose beside the browser itself, in the installer's order.
    pub modules: Vec<String>,
    /// Folders under the home whose being there (and nothing else of them) the window may see, as paths from the home.
    pub looked: Vec<String>,
}

/// Where the application carries the file: Contents/Resources, beside Contents/MacOS where its program is.
pub fn file_of(browser: &str) -> PathBuf {
    Path::new(browser).parent().and_then(Path::parent).unwrap_or(Path::new("/nonexistent")).join("Resources/layer-names")
}

/// The names of the application whose program is `browser`; nothing when the file cannot be read whole or holds a line
/// that is refused.
pub fn read(browser: &str) -> Option<Names> {
    let file = std::fs::OpenOptions::new().read(true).custom_flags(NOFOLLOW | NONBLOCK).open(file_of(browser)).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(MOST + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > MOST {
        return None;
    }
    of_text(&text)
}

fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= LONGEST && !name.starts_with('.') && name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
}

/// A path from the home: words of letters, digits, " ", ".", "-" and "_" between single "/", none "." or "..".
fn path(of: &str) -> bool {
    of.len() <= 4 * LONGEST && of.split('/').all(|word| !word.is_empty() && word != "." && word != ".." && !word.starts_with(' ') && !word.ends_with(' ')
        && word.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'.' | b'-' | b'_')))
}

/// The names in `text`, or nothing when any line is refused.
pub fn of_text(text: &str) -> Option<Names> {
    let mut names = Names::default();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (list, name) = line.split_once(' ')?;
        if !if list == "looked" { path(name) } else { plain(name) } {
            return None;
        }
        let into = match list {
            "shared" => &mut names.shared,
            "settings" => &mut names.settings,
            "tried" => &mut names.tried,
            "module" => &mut names.modules,
            "looked" => &mut names.looked,
            _ => return None,
        };
        if !into.iter().any(|known| known == name) {
            into.push(name.to_string());
        }
    }
    Some(names)
}
