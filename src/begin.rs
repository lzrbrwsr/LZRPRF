// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What a window's start looks at and makes: what runs that have ended left, an incognito window's folder, the window's
//! own program and container, the state folder. run.rs is the start itself.
//! SYNC: src/run.rs ; src/profiles.rs (WINDOW_CONTAINER) ; src/begin_tests.rs
use crate::contain::{start_after, Start};
use crate::files::{named_sum, put_new, runnable, sum_of, NOFOLLOW, NONBLOCK};
use crate::own;
use crate::profiles::WINDOW_CONTAINER;
use crate::sys;
use std::ffi::c_int;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SCRIPT: &str = "/usr/bin/osascript";

// ---- What is removed

/// O_NOFOLLOW_ANY: an open that refuses a link in any place of the path. Linux has it in another call, and no layer yet.
const NO_LINK: c_int = if cfg!(target_os = "macos") { 0x2000_0000 } else { NOFOLLOW };

/// A file, a link itself, or a folder with all that is in it. What is removed may be changed meanwhile by a program in its
/// container, so no name is followed twice: remove_dir_all opens each folder from the one above it and follows no link.
/// A folder that may not be written is made to be first, as File::Path's remove_tree does with safe => 0. What could not
/// be removed stays, and its folder too.
pub fn tree_removed(path: &Path) {
    let Ok(is) = std::fs::symlink_metadata(path) else { return };
    if !is.is_dir() {
        let _ = std::fs::remove_file(path);
    } else if std::fs::remove_dir_all(path).is_err() {
        writable(path);
        let _ = std::fs::remove_dir_all(path);
    }
}

fn writable(folder: &Path) {
    let held = {
        let _open = sys::opening();
        std::fs::OpenOptions::new().read(true).custom_flags(NO_LINK | NONBLOCK).open(folder)
    };
    let Some(held) = held.ok().filter(|held| held.metadata().is_ok_and(|is| is.is_dir())) else { return };
    let _ = held.set_permissions(std::fs::Permissions::from_mode(0o700));
    for one in std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|one| one.file_type().is_ok_and(|is| is.is_dir())) {
        writable(&one.path());
    }
}

/// Whether a process of this number is there; `others`: one that is not yours counts too.
fn there(number: &[u8], others: bool) -> bool {
    let Some(number) = std::str::from_utf8(number).ok().and_then(|n| n.parse::<c_int>().ok()) else { return false };
    // SAFETY: signal 0 is sent to no process: it asks whether it is there. 1 is EPERM.
    unsafe { sys::kill(number, 0) == 0 || (others && sys::last_error() == 1) }
}

/// The names in a folder that begin so, sorted.
fn named(folder: &Path, head: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.as_bytes().starts_with(head.as_bytes()))).collect();
    all.sort();
    all
}

/// What runs that have ended left in a folder: a request's socket, the folder of the tries at the start.
pub fn runs_swept(folder: &Path) {
    for old in named(folder, "way.").into_iter().chain(named(folder, "tries.")) {
        let name = old.file_name().map_or(&b""[..], |n| n.as_bytes());
        let number = name.rsplit(|b| *b == b'.').next().unwrap_or_default();
        if !number.is_empty() && number.iter().all(u8::is_ascii_digit) && there(number, false) {
            continue;
        }
        tree_removed(&old);
    }
}

/// The process number in an incognito folder's name, `lzrprf-i.NUMBER.` and 12 hex digits; none for any other name.
pub fn incognito_number(folder: &Path) -> Option<&[u8]> {
    let rest = folder.file_name()?.as_bytes().strip_prefix(b"lzrprf-i.")?;
    let dot = rest.iter().position(|b| *b == b'.')?;
    let (number, random) = (&rest[..dot], &rest[dot + 1..]);
    let fits = !number.is_empty() && number.iter().all(u8::is_ascii_digit) && random.len() == 12 && random.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    fits.then_some(number)
}

/// Incognito folders of runs whose window process is gone.
pub fn swept(temp: &Path) {
    for old in named(temp, "lzrprf-i.") {
        let Some(number) = incognito_number(&old) else { continue };
        let mine = std::fs::symlink_metadata(&old).is_ok_and(|is| is.is_dir() && is.uid() == sys::uid());
        if mine && !there(number, true) {
            removed(&old);
        }
    }
}

/// An incognito folder, whole; nothing else is ever removed by this.
pub fn removed(folder: &Path) {
    if incognito_number(folder).is_some() && std::fs::symlink_metadata(folder).is_ok_and(|is| is.is_dir()) {
        tree_removed(folder);
    }
}

// ---- An incognito window's folder

/// Your own temporary folder: TMPDIR when it is a folder of yours that nobody else may read, else the
/// one of yours under `folders`, which is /private/var/folders.
pub fn temp_folder(tmpdir: Option<&str>, folders: &Path) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = tmpdir.filter(|t| !t.is_empty()).map(PathBuf::from).into_iter().collect();
    for one in named(folders, "").iter().flat_map(|f| named(f, "")) {
        all.push(one.join("T"));
    }
    all.into_iter().filter_map(|one| one.canonicalize().ok()).find(|one| {
        let plain = one.as_os_str().len() > 1 && one.as_os_str().as_bytes().iter().all(u8::is_ascii_graphic);
        plain && std::fs::symlink_metadata(one).is_ok_and(|is| is.is_dir() && is.uid() == sys::uid() && is.mode() & 0o077 == 0)
    })
}

/// The folder of an incognito window, made the way mkdtemp makes one: 12 random hex digits after the window's number,
/// by one mkdir that fails when the name is taken, readable by you alone.
pub fn incognito_folder(temp: &Path, window: u32) -> Option<PathBuf> {
    for _ in 0..8 {
        let mut bytes = [0; 6];
        let random = {
            let _open = sys::opening();
            std::fs::File::open("/dev/urandom")
        };
        random.ok()?.read_exact(&mut bytes).ok()?;
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let folder = temp.join(format!("lzrprf-i.{window}.{hex}"));
        if std::fs::DirBuilder::new().mode(0o700).create(&folder).is_ok() {
            return Some(folder);
        }
    }
    None
}

extern "C" {
    fn setsid() -> c_int;
    fn getppid() -> c_int;
    fn signal(number: c_int, handler: usize) -> usize;
}

/// The folder, and the sweeper that removes it once the window and the process behind it are gone.
pub fn incognito_begun(temp: Option<&Path>) -> Result<PathBuf, String> {
    let Some(temp) = temp else { return Err("lzrprf: no temporary folder of yours was found that nobody else may read, so no incognito window was started\n".into()) };
    let Some(folder) = incognito_folder(temp, std::process::id()) else { return Err(format!("lzrprf: the incognito window's folder could not be made in {}, so nothing was started\n", temp.display())) };
    let mut command = vec![own::myself()];
    command.extend(own::words("sweeper", &[&folder.to_string_lossy()]));
    let start = Start { command: &command, told: &[], input: None, output: None, error: None, limits: None };
    // SAFETY (the step): one call of the system, between fork and exec: a session of its own, so a terminal's Ctrl-C or its closing ends the window and not this.
    if start_after(&start, Some(&|_| unsafe { setsid() } >= 0)).is_none() {
        removed(&folder);
        return Err("lzrprf: cannot start the process that cleans after the window\n".into());
    }
    Ok(folder)
}

/// "inside sweeper FOLDER": the process that cleans after an incognito window. Its exit code.
pub fn sweeper(folder: &str) -> i32 {
    let folder = Path::new(folder);
    let window = incognito_number(folder).filter(|_| folder.is_absolute()).and_then(|n| std::str::from_utf8(n).ok()?.parse::<c_int>().ok());
    let Some(window) = window else {
        eprintln!("{} ERROR [lzrprf-native] intention=clean after an incognito window action=refused observed=it takes the window's folder alone. Nothing was removed.", crate::stamp::utc_now());
        return 2;
    };
    // SAFETY: five numbers of signals (INT, TERM, HUP, QUIT, PIPE) and 1, SIG_IGN.
    unsafe {
        for number in [2, 15, 1, 3, 13] {
            signal(number, 1);
        }
    }
    put_new(&folder.join("sweeper"), format!("{}\n", std::process::id()).as_bytes());    // its number, for a test that ends it too
    // SAFETY: getppid takes nothing. The window is this process's parent until it is gone.
    while unsafe { getppid() } == window {
        std::thread::sleep(Duration::from_millis(250));
    }
    if let Ok(held) = std::fs::OpenOptions::new().read(true).custom_flags(NOFOLLOW | NONBLOCK).open(folder.join("held")) {
        // SAFETY: a descriptor of ours, waited on: the process behind the window holds this while it lives.
        unsafe { sys::flock(held.as_raw_fd(), sys::LOCK_EXCLUSIVE) };
    }
    removed(folder);
    0
}

// ---- The window's program

/// `/LZRBRWSR.app/Contents/MacOS/lzrbrwsr-bin` at the end of a program's path (or LZRBRWSR-Staging): its bundle.
fn bundle_of(program: &str) -> Option<&str> {
    let bundle = program.strip_suffix("/Contents/MacOS/lzrbrwsr-bin")?;
    (bundle.ends_with("/LZRBRWSR.app") || bundle.ends_with("/LZRBRWSR-Staging.app")).then_some(bundle).filter(|b| !b.contains('\n'))
}

/// The folders under the home whose being there the window may see (names.rs "looked"), as one rule of its container.
pub fn looked(folders: &[String]) -> String {
    if folders.is_empty() {
        return String::new();
    }
    let each: Vec<String> = folders.iter().map(|folder| format!("(literal (string-append (param \"HOME\") \"/{folder}\"))")).collect();
    format!("(allow file-read-metadata {})\n", each.join(" "))
}

/// Only the named, hash-paired browser helper may replace the system's script host. The helper, when
/// there is one, and the container the window is started in, with the folders it may see (`looked`); or why nothing is
/// started.
pub fn window_host(program: &str, release: &[String], folders: &[String]) -> Result<(Option<String>, String), &'static str> {
    let fallback = || Ok((None, WINDOW_CONTAINER.to_string() + &looked(folders)));
    let Some(bundle) = bundle_of(program) else { return fallback() };
    let host = format!("{bundle}/Contents/MacOS/lzrbrwsr-window");
    if !runnable(&host) || std::fs::symlink_metadata(&host).map_or(true, |is| is.is_symlink()) {
        return fallback();
    }
    let Some(expected) = named_sum("lzrbrwsr-window", release) else { return fallback() };
    if sum_of(&host).as_deref() != Some(expected) {
        return fallback();
    }
    if host.contains(['"', '\\', '\n']) {
        return Err("lzrprf: the window host path holds a character lzrprf does not pass on\n");
    }
    const SCRIPT_HOST: &str = "(literal \"/usr/bin/osascript\")";
    if !WINDOW_CONTAINER.contains(SCRIPT_HOST) {
        return Err("lzrprf: the window container names no script host for the window host to replace\n");
    }
    let profile = WINDOW_CONTAINER.replacen(SCRIPT_HOST, &format!("(literal \"{host}\")"), 1);
    // the exact entries let CoreFoundation identify the bundle without reading any sibling file, program or user folder
    let more = format!("(allow file-read* (literal \"{host}\") (literal \"{bundle}/Contents/Info.plist\")\n  (literal \"{bundle}\") (literal \"{bundle}/Contents\") (literal \"{bundle}/Contents/MacOS\"))\n");
    Ok((Some(host), profile + &more + &looked(folders)))
}

/// The word lzrprf sets on a window's process for a "lzrprf try" start only (a self-test): such a window is shown
/// without taking the Mac's focus or rising above other apps' windows (the window's windowOrdered), so a test run never
/// takes the screen from the person at the Mac.
pub const TRIED_WINDOW: &str = "LZRPRF_TRIED";

/// The words the window is started with, sandbox-exec first. `kind` is the window's kind ("window", "incognito", "tor",
/// with a "+" when its frame was given), `frame` the frame it opens at.
pub fn window_command(home: &str, host: Option<&str>, profile: &str, source: &str, app: &str, kind: &str, frame: &str) -> Result<Vec<String>, &'static str> {
    if home.contains(['"', '\\', '\n']) {
        return Err("lzrprf: the home folder's path holds a character lzrprf does not pass on\n");
    }
    let home = format!("HOME={home}");
    let mut all = vec!["/usr/bin/sandbox-exec", "-D", &home, "-p", profile];
    match host {
        Some(host) => all.extend([host, source, app, kind, frame, "bundled"]),
        None => all.extend([SCRIPT, "-l", "JavaScript", "-e", source, app, kind, frame]),
    }
    Ok(all.into_iter().map(String::from).collect())
}

/// The name the window calls the program by: the application's, from its path, or "the application".
pub fn called(program: &str) -> String {
    // m{([^/]+?)(?:\.app/Contents/MacOS/[^/]+)?$}: the last name, or the application's when the last name is
    // the one program in its Contents/MacOS (not the first ".app" anywhere in the path).
    let program = program.strip_suffix('\n').unwrap_or(program);    // one newline at the end is not part of the path
    let (rest, last) = program.rsplit_once('/').unwrap_or(("", program));
    let bundle = rest.strip_suffix(".app/Contents/MacOS").map(|name| name.rsplit('/').next().unwrap_or(name)).filter(|name| !name.is_empty());
    let app = if last.is_empty() { "" } else { bundle.unwrap_or(last) };
    let fits = (1..=40).contains(&app.len()) && app.bytes().all(|c| c.is_ascii_alphanumeric() || b" ._-".contains(&c));
    if fits { app.to_string() } else { "the application".to_string() }
}

/// The window's kind, as the window is told it.
pub fn window_kind(tor: bool, incognito: bool, framed: bool) -> String {
    format!("{}{}", if tor { "tor" } else if incognito { "incognito" } else { "window" }, if framed { "+" } else { "" })
}

/// The start's own checks of the state folder: made when it is not there, a folder and no link, yours, and yours alone.
pub fn state_folder(dir: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir(dir);
    if !std::fs::symlink_metadata(dir).is_ok_and(|is| is.is_dir() && is.uid() == sys::uid()) {
        return Err(format!("lzrprf: {} is not a folder of yours\n", dir.display()));
    }
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    Ok(())
}

/// The frame a window closed with, as it is kept: "full" or a frame.
pub fn kept_frame(text: &str) -> bool {
    text == "full" || frame(text)
}

/// A frame as it is kept: `-?[0-9]{1,5} -?[0-9]{1,5} [1-9][0-9]{1,4} [1-9][0-9]{1,4}`.
pub fn frame(text: &str) -> bool {
    let digits = |t: &str, most: usize| (1..=most).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
    let side = |t: &str| digits(t, 5) && t.len() > 1 && !t.starts_with('0');
    let place = |t: &str| digits(t.strip_prefix('-').unwrap_or(t), 5);
    matches!(text.split(' ').collect::<Vec<_>>()[..], [x, y, w, h] if place(x) && place(y) && side(w) && side(h))
}
