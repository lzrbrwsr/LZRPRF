// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The account's home, and what is asked of a file before it counts: whether it runs, its SHA-256, the one a release names.
//! SYNC: src/begin.rs
use crate::sys;
use std::ffi::{c_char, c_int, CStr};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// O_NOFOLLOW: an open that refuses a link in the last place. Linux numbers it by architecture: 0o400000 on
/// arm64 is O_LARGEFILE, which refuses nothing.
#[cfg(target_os = "macos")]
pub const NOFOLLOW: c_int = 0x100;
#[cfg(all(not(target_os = "macos"), target_arch = "aarch64"))]
pub const NOFOLLOW: c_int = 0o100000;
#[cfg(all(not(target_os = "macos"), not(target_arch = "aarch64")))]
pub const NOFOLLOW: c_int = 0o400000;
/// O_NONBLOCK: an open that never waits, so a pipe put where a file was expected is not waited for.
#[cfg(target_os = "macos")]
pub const NONBLOCK: c_int = 0x4;
#[cfg(not(target_os = "macos"))]
pub const NONBLOCK: c_int = 0o4000;

/// A new file of the user's own alone, no link followed at its name.
pub fn put_new(file: &Path, text: &[u8]) -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).is_ok_and(|mut file| std::io::Write::write_all(&mut file, text).is_ok())
}

/// Whether an application carries the program `own`.
pub fn carried(own: &Path) -> bool {
    own.parent().is_some_and(|folder| folder.ends_with("Contents/MacOS") && folder.ancestors().nth(2).is_some_and(|app| app.extension().is_some_and(|e| e == "app")))
}

/// The home lzrprf keeps its folder in: the account's own, from the system's list of accounts and never from the
/// environment. None when the account has no home.
pub fn home() -> Option<PathBuf> {
    account_home().and_then(|h| std::fs::canonicalize(h).ok())
}

#[repr(C)]
pub struct Passwd {
    pub name: *mut c_char,
    password: *mut c_char,
    uid: u32,
    gid: u32,
    #[cfg(target_os = "macos")]
    change: i64,
    #[cfg(target_os = "macos")]
    class: *mut c_char,
    gecos: *mut c_char,
    dir: *mut c_char,
    shell: *mut c_char,
    #[cfg(target_os = "macos")]
    expire: i64,
}

extern "C" {
    pub fn getpwuid_r(uid: u32, entry: *mut Passwd, buffer: *mut c_char, size: usize, found: *mut *mut Passwd) -> c_int;
}

/// The home the system's list of accounts names for this account.
fn account_home() -> Option<PathBuf> {
    let mut buffer = vec![0 as c_char; 16384];
    // SAFETY: an all-zero Passwd is a valid place for the call to fill; the buffer outlives the read below.
    let mut entry: Passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut Passwd = std::ptr::null_mut();
    let code = unsafe { getpwuid_r(sys::uid(), &mut entry, buffer.as_mut_ptr(), buffer.len(), &mut found) };
    if code != 0 || found.is_null() || entry.dir.is_null() {
        return None;
    }
    // SAFETY: on success the system wrote a terminated string into `buffer`, which is still alive.
    let dir = unsafe { CStr::from_ptr(entry.dir) };
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(dir.to_bytes())))
}

/// The SHA-256 of a plain file read to its end, as hex; a link, a pipe put in its place or
/// what cannot be read has none.
pub fn sum_of(path: &str) -> Option<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = {
        let _open = crate::sys::opening();
        std::fs::OpenOptions::new().read(true).custom_flags(NOFOLLOW | NONBLOCK).open(path).ok()?
    };
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    (&file).read_to_end(&mut bytes).ok()?;
    Some(crate::digest::hex(&crate::digest::sha256(&bytes)))
}

/// Whether this process may run the file (access with X_OK).
pub fn runnable(path: &str) -> bool {
    extern "C" {
        fn access(path: *const std::ffi::c_char, mode: std::ffi::c_int) -> std::ffi::c_int;
    }
    let Ok(path) = std::ffi::CString::new(path) else { return false };
    // SAFETY: a path of our own, NUL-ended, for the length of the call; 1 is X_OK.
    unsafe { access(path.as_ptr(), 1) == 0 }
}

/// The SHA-256 the release file (`release`, its lines) names for the file `name` beside the program.
pub fn named_sum<'a>(name: &str, release: &'a [String]) -> Option<&'a str> {
    release.iter().find_map(|line| {
        let line = line.strip_suffix('\n').unwrap_or(line);
        let sum = line.strip_prefix("file ")?.strip_prefix(name)?.strip_prefix(' ')?;
        (sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some(sum)
    })
}
