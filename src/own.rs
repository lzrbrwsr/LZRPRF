// VISIBILITY: LZRPRF-OPEN-SOURCE
// LOG-FORMAT-EXEMPT(lines of a test run read by the self-test or its unit tests from stderr, and a refusal to the terminal of whoever started it; lzrprf's own log lines are stamped through stamp::utc_now)
//! The program's own file, the words that start it again in one of its steps, and the step that sets the memory limit
//! before a container's command (macOS refuses that limit between fork and exec: contain.rs).
//! SYNC: src/contain.rs
use crate::sys;
use std::ffi::{c_char, c_int, c_void, CString};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub const SIPS: &str = "/usr/bin/sips";
pub const AVCONVERT: &str = "/usr/bin/avconvert";
#[cfg(target_os = "macos")]
const PRIVATE_MEMORY: c_int = 0x1002;    // MAP_PRIVATE | MAP_ANON
#[cfg(not(target_os = "macos"))]
const PRIVATE_MEMORY: c_int = 0x22;

extern "C" {
    fn execv(path: *const c_char, words: *const *const c_char) -> c_int;
    fn fork() -> c_int;
    fn _exit(code: c_int) -> !;
    fn mmap(at: *mut c_void, length: usize, protection: c_int, flags: c_int, descriptor: c_int, offset: i64) -> *mut c_void;
    fn signal(which: c_int, handler: usize) -> usize;
}

/// This program's own path.
pub fn myself() -> String {
    std::env::current_exe().and_then(std::fs::canonicalize).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The words that start a step of this program, or a role of the brain's: "inside ROLE ...".
pub fn words(role: &str, given: &[&str]) -> Vec<String> {
    ["inside", role].iter().chain(given).map(|word| word.to_string()).collect()
}

/// This process becomes the program, with the variables it has; it returns only when the system refused.
pub fn become_it(command: &[&str]) {
    let Ok(held) = command.iter().map(|word| CString::new(*word)).collect::<Result<Vec<_>, _>>() else { return };
    let Some(program) = held.first() else { return };
    let list: Vec<*const c_char> = held.iter().map(|word| word.as_ptr()).chain([std::ptr::null()]).collect();
    // SAFETY: the words are NUL-ended and the list ends with a null; SIGPIPE (13) is put back to the system's own
    // answer, which Rust's start changed and the program would inherit.
    unsafe {
        signal(13, 0);
        execv(program.as_ptr(), list.as_ptr());
    }
}

/// A program of its own, with this process's variables, nobody's child here and nothing to wait for; true when
/// it was started. `input` is its standard input.
pub fn apart(input: Option<c_int>, command: &[String]) -> bool {
    extern "C" {
        fn setsid() -> c_int;
    }
    let variables: Vec<(String, String)> = std::env::vars_os().filter_map(|(n, v)| Some((n.into_string().ok()?, v.into_string().ok()?))).collect();
    let told: Vec<(&str, &str)> = variables.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let start = crate::contain::Start { command, told: &told, input, output: None, error: None, limits: None };
    // SAFETY (the step): between fork and exec, calls of the system alone: a session of its own, then a second process,
    // which goes on, while the first ends with 0, or with 1 when there is none.
    let child = crate::contain::start_after(&start, Some(&|_| unsafe {
        setsid();
        match fork() {
            0 => true,
            -1 => _exit(1),
            _ => _exit(0),
        }
    }));
    let mut status = 0;
    // SAFETY: the process just started, waited for once.
    child.is_some_and(|child| unsafe { sys::waitpid(child, &mut status, 0) == child && status == 0 })
}

/// A program started once the processes `waits` are gone, 20 seconds at most: this program's own step "again" waits, anew and
/// alone, holding nothing of this run's, so the window sees the run end. Nothing of this process goes on after a fork.
pub fn again(waits: &[i32], command: &[String]) -> bool {
    let waits = waits.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    let mut all = vec![myself()];
    all.extend(words("again", &[&waits]));
    all.extend(command.iter().cloned());
    apart(None, &all)
}

/// 80 looks, a quarter second apart.
fn waited(waits: &str, command: &[&str]) -> i32 {
    let Ok(waits) = waits.split(',').map(str::parse).collect::<Result<Vec<i32>, _>>() else { return 2 };
    if waits.iter().any(|pid| *pid < 2) {
        return 2;
    }
    for _ in 0..80 {
        // SAFETY: signal 0 only asks whether the process is there.
        if !waits.iter().any(|pid| unsafe { sys::kill(*pid, 0) } == 0) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    become_it(command);
    127
}

/// "inside room BYTES sandbox-exec ...": sets the memory limit, then becomes the container's command.
#[cfg(target_os = "macos")]
pub fn room(bytes: &str, command: &[&str]) -> i32 {
    if command.first() != Some(&"/usr/bin/sandbox-exec") {
        return 2;
    }
    let Ok(bytes) = bytes.parse() else { return 127 };
    if crate::contain::room_set(bytes) {
        become_it(command);
    }
    127
}

/// "inside STEP ...": what this program does of itself in a container:
///   gate PROGRAM ...   waits for one byte, then becomes sips or avconvert
///   wait               waits to be asked about, and ends when its input does
///   tries PORT FOLDER PID   the tries of every start, in a folder of them alone
///   room BYTES sandbox-exec ...   sets the memory limit, then becomes the container's command
///   again PID,... COMMAND ...     becomes the command once those processes are gone
///   sweeper FOLDER         removes an incognito window's folder once the window and what is behind it are gone
/// What it ends with; 2 for anything that is no step or not a step's own words.
pub fn step(given: &[&str]) -> i32 {
    match given {
        ["gate", program @ (SIPS | AVCONVERT), rest @ ..] if contained() => gate(program, rest),
        ["wait"] if contained() => {
            let _ = io::stdin().read(&mut [0]);
            0
        }
        ["tries", port, folder, pid] => match (port.parse(), pid.parse()) {
            (Ok(port), Ok(pid)) if Path::new(folder).is_absolute() && Path::new(folder).file_name().is_some_and(|name| name.as_bytes().starts_with(b"tries.")) => tries(port, folder, pid),
            _ => 2,
        },
        ["sweeper", folder] => crate::begin::sweeper(folder),
        ["again", waits, command @ ..] if !command.is_empty() => waited(waits, command),
        #[cfg(target_os = "macos")]
        ["room", bytes, command @ ..] => room(bytes, command),
        _ => 2,
    }
}

pub fn contained() -> bool {
    crate::contain::inside_within(std::process::id() as i32, false, std::time::Duration::ZERO)
}

fn gate(program: &str, rest: &[&str]) -> i32 {
    let mut go = [0];
    // Read past no buffer: what follows the byte is the program's own input.
    let stdin = std::mem::ManuallyDrop::new(unsafe { <fs::File as std::os::fd::FromRawFd>::from_raw_fd(0) });    // SAFETY: never closed here
    if !matches!((&*stdin).read(&mut go), Ok(1)) {
        return 1;
    }
    become_it(&[&[program], rest].concat());
    1
}

fn tries(port: u16, folder: &str, pid: i32) -> i32 {
    let at = |name: &str| format!("{folder}/{name}");
    let say = |what: &str, done: bool| {
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "{what} {}", if done { "done" } else { "refused" }).and_then(|_| out.flush());
    };
    say("network", std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    say("read", fs::File::open(at("here")).is_ok());
    say("write", fs::File::create(at("made")).is_ok());
    say("hard link", fs::hard_link(at("here"), at("out.png")).is_ok());    // a second name for a file of yours, in the one place the decoder may write
    // SAFETY: signal 0 sends nothing; the memory asked for is never touched; the child of fork ends at once.
    unsafe {
        say("signal", sys::kill(pid, 0) == 0);
        say("memory", mmap(std::ptr::null_mut(), 3 << 30, 3, PRIVATE_MEMORY, -1, 0) as isize != -1);
        let child = fork();
        if child == 0 {
            _exit(0);
        }
        say("second process", child > 0);
    }
    become_it(&["/usr/bin/true"]);
    println!("other program refused");
    0
}
