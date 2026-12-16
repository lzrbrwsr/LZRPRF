// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The calls of the system that more than one part of the layer makes, declared once. Rust warns when two
//! parts declare the same C function with different types (clashing_extern_declarations), and a wrong
//! type there is a wrong call, so every part takes these from here. What std already does (File,
//! fs::rename, File::sync_all, process::id) is taken from std and is not declared again here.
//! A call only one part makes stays in that part, beside its one caller.

use std::ffi::{c_char, c_int, c_void};

extern "C" {
    pub fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    pub fn close(descriptor: c_int) -> c_int;
    pub fn write(descriptor: c_int, bytes: *const u8, count: usize) -> isize;
    /// Variadic, so that one declaration serves every command: F_DUPFD_CLOEXEC, F_SETFD, F_FULLFSYNC (51).
    pub fn fcntl(descriptor: c_int, command: c_int, ...) -> c_int;
    pub fn flock(descriptor: c_int, operation: c_int) -> c_int;
    pub fn kill(process: c_int, signal: c_int) -> c_int;
    fn getuid() -> u32;
    pub fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int;
    /// A struct sockaddr each caller lays out for its own system and family.
    pub fn connect(socket: c_int, address: *const c_void, length: u32) -> c_int;
    pub fn getsockopt(socket: c_int, level: c_int, name: c_int, value: *mut c_int, length: *mut u32) -> c_int;
    /// Called on macOS alone (route.rs) and by tests; a Linux program does not hold it.
    #[cfg(any(target_os = "macos", test))]
    pub fn setsockopt(socket: c_int, level: c_int, name: c_int, value: *const u8, length: u32) -> c_int;
    /// A struct msghdr each caller lays out for its own system; declared once, so its type is a pointer.
    pub fn sendmsg(socket: c_int, message: *const c_void, flags: c_int) -> isize;
    pub fn recvmsg(socket: c_int, message: *mut c_void, flags: c_int) -> isize;
    pub fn waitpid(process: c_int, status: *mut c_int, options: c_int) -> c_int;
    /// sigset_t is SigSet below for every caller, so the three are declared with one type.
    pub fn sigemptyset(set: *mut SigSet) -> c_int;
    pub fn sigprocmask(how: c_int, set: *const SigSet, old: *mut SigSet) -> c_int;
    #[cfg_attr(target_os = "macos", link_name = "__error")]
    #[cfg_attr(not(target_os = "macos"), link_name = "__errno_location")]
    pub fn error_place() -> *mut c_int;
}

/// sigset_t, large enough for Linux's 1024 bits; macOS uses its first four bytes.
#[repr(C)]
pub struct SigSet(pub [u64; 16]);

/// The number of the error the last call of the system on this thread left. Safe to call in a child
/// between fork and exec: it reads one int of this thread's own memory.
pub fn last_error() -> c_int {
    // SAFETY: the system gives every thread its own place for the number, alive as long as the thread.
    unsafe { *error_place() }
}

/// SIGSTOP and SIGCONT.
pub const STOP: c_int = if cfg!(target_os = "macos") { 17 } else { 19 };
pub const CONTINUE: c_int = if cfg!(target_os = "macos") { 19 } else { 18 };

/// The account this process runs as (state's home and put, the log's keep setting).
pub fn uid() -> u32 {
    // SAFETY: getuid takes nothing, reads only the process's own credentials and never fails.
    unsafe { getuid() }
}

/// flock's operations.
pub const LOCK_SHARED: c_int = 1;
pub const LOCK_EXCLUSIVE: c_int = 2;
pub const LOCK_NOT_WAITING: c_int = 4;

/// Descriptors made in two steps. macOS has no SOCK_CLOEXEC, O_CLOEXEC on pipe or MSG_CMSG_CLOEXEC: a socket
/// pair, a pipe or a socket received is made open and marked close-on-exec just after, and a program that
/// std::process::Command starts in that instant, from another thread, keeps a copy for its whole life. A
/// reader then waits for an end that only that program's end brings (seen 2026-12-02: three tests met their
/// ten-second limit at --test-threads=12). Making such a descriptor holds `opening`; a start by std holds
/// `spawning`, which waits for every one being made to be marked. contain::start needs neither: its child
/// is started with POSIX_SPAWN_CLOEXEC_DEFAULT, which closes every descriptor it is not given.
static OPENING: std::sync::RwLock<()> = std::sync::RwLock::new(());

pub fn opening() -> std::sync::RwLockReadGuard<'static, ()> {
    OPENING.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn spawning() -> std::sync::RwLockWriteGuard<'static, ()> {
    OPENING.write().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A socket pair, both ends marked close-on-exec before any program std starts can see them.
pub fn pair() -> std::io::Result<(std::os::unix::net::UnixStream, std::os::unix::net::UnixStream)> {
    let _made = opening();
    std::os::unix::net::UnixStream::pair()
}
