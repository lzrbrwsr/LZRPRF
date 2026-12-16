// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The containers: how lzrprf starts a program so that the system holds it, and how it asks
//! the system whether it does: the page container and the fetch container, on macOS and on Linux; the decoder's,
//! the converter's and the window's texts, and the tries of every start, are started.rs; the sound's command is
//! sounding.rs.
//!
//! What a container is, held by the tests:
//!   - the texts sandbox-exec is given (profiles.rs), and the command built around them;
//!   - bubblewrap's command on Linux, and the seccomp filter it loads, byte for byte;
//!   - the limits: 30 seconds of processor time (a model download's fetcher more, bounded: Limits::download), no byte written to a file unless the container says how
//!     many, no memory dump, 256 open files, and a shell's memory plus 2 GiB; each set as the limit that
//!     counts now and the limit that may not be raised again, and a limit the system will not set starts
//!     nothing;
//!   - the program sees the variables it is told and no other, and three descriptors and no other;
//!   - the question: the system is asked, by the number of the process, whether it may use the network,
//!     create a file, start a second process or reach a system service, and only four refusals are a yes.
//!
//! How it is done, each for a reason this file's lines show:
//!   - The question is one call of the system's own function (sandbox_check) from this process: no process is
//!     started, there is no turn to wait for, and a question costs microseconds, so it is asked again every
//!     quarter of a millisecond until it is true.
//!   - Sealing is the kernel's: on macOS the program is started with POSIX_SPAWN_CLOEXEC_DEFAULT, which
//!     hands over the three descriptors named and closes every other in one step; on Linux close_range does
//!     the same.
//!   - What a shell holds is read from the system's table of processes (proc_pidinfo, /proc), for one
//!     shell that was started for it.
//!
//! A process is started by fork, and the child does only what a child of a process with other threads may:
//! calls of the system with memory that was made before the fork. Everything it needs (the words, the
//! variables, the descriptors' numbers, the filter in its pipe) is ready before fork is called.

use crate::profiles;

/// The address space, in KiB, a container may take on top of what a shell holds: 2 GiB.
pub const PAGE_ROOM: u64 = 2_097_152;

/// The application's own folder: the bundle when the program is inside one, else the program itself.
pub fn own_of(program: &str) -> &str {
    if let Some(at) = program.rfind(".app/Contents/MacOS/") {
        let name = &program[at + ".app/Contents/MacOS/".len()..];
        if !name.is_empty() && !name.contains('/') {
            return &program[..at + 4];
        }
    }
    program
}

/// A path the container's text or bubblewrap's words can hold: whole, with no character that would end the
/// text it is written into, and never one that climbs.
fn plain(path: &str) -> bool {
    path.len() > 1 && path.starts_with('/') && !path.contains(['"', '\\', '\n', '\0']) && !path[1..].split('/').any(|part| part.is_empty() || part == "." || part == "..")
}

/// The command that starts PROGRAM in a sandbox-exec container on macOS: the page container's text,
/// the folders above the program (it may know they exist, and no more), then MORE, the lines a kind of
/// container adds, with its parameters (name, path). Nothing for a path the text cannot hold.
pub fn contain_macos(more: &str, program: &str, given: &[(&str, &str)]) -> Option<Vec<String>> {
    contain_macos_of(more, program, own_of(program), given)
}

/// The same for the browser's program in one of its roles: its file is the one program, and nothing else
/// of the application's folder may be read. Only on macOS, where the roles run.
pub fn contain_alone(program: &str, more: &str, role: &str, words: &[&str], given: &[(&str, &str)]) -> Option<Vec<String>> {
    let mut command = if cfg!(target_os = "macos") { contain_macos_of(more, program, program, given)? } else { contain_linux(program, given)? };
    command.extend(crate::own::words(role, words));
    Some(command)
}

fn contain_macos_of(more: &str, program: &str, own: &str, given: &[(&str, &str)]) -> Option<Vec<String>> {
    if !plain(program) || given.iter().any(|(name, path)| !plain(path) || name.contains('=')) {
        return None;
    }
    let mut text = String::with_capacity(profiles::CONTAINER.len() + more.len() + 256);
    text.push_str(profiles::CONTAINER);
    text.push(' ');
    let mut up = own;
    while let Some(at) = up.rfind('/').filter(|at| *at > 0) {
        up = &up[..at];
        text.push_str(" (literal \"");
        text.push_str(up);
        text.push_str("\")");
    }
    if up == own {
        text.push(' ');    // no folder above it but the first: the text keeps two spaces before its closing
    }
    text.push_str(")\n");
    text.push_str(more);
    let mut command = vec!["/usr/bin/sandbox-exec".to_string(), "-D".into(), format!("APP={program}"), "-D".into(), format!("OWN={own}")];
    for (name, path) in given {
        command.push("-D".into());
        command.push(format!("{name}={path}"));
    }
    command.extend(["-p".to_string(), text, program.to_string()]);
    Some(command)
}

/// How each parameter's path is given to a Linux container: read, or written too.
const LINUX_GIVEN: [(&str, &str); 6] = [("IN", "--ro-bind"), ("OUT", "--bind"), ("OWN", "--ro-bind"), ("ROOTS", "--ro-bind"), ("TMP", "--bind"), ("WAY", "--bind")];

/// The command that starts PROGRAM in a bubblewrap container on Linux, given the same parameters.
/// Every namespace is new: no network but its own loopback, no other process, a user namespace of its own
/// with every capability dropped. It sees /usr, the certificate authorities, a /dev of six devices, the
/// application's own folder, and each parameter's path as LINUX_GIVEN says. The seccomp filter is read by
/// bwrap from descriptor 3 (`start` puts it there). A parameter this list does not know gives nothing: no
/// container is better than a wrong one.
pub fn contain_linux(program: &str, given: &[(&str, &str)]) -> Option<Vec<String>> {
    if !plain(program) {
        return None;
    }
    let mut told: Vec<(&str, &str)> = vec![("OWN", own_of(program))];
    for (name, path) in given {
        if !plain(path) {
            return None;
        }
        told.retain(|(known, _)| known != name);    // told again: the later one stands
        told.push((name, path));
    }
    told.sort();
    let mut command: Vec<String> = [
        "/usr/bin/bwrap", "--unshare-all", "--die-with-parent", "--new-session", "--cap-drop", "ALL", "--ro-bind", "/usr", "/usr",
        "--symlink", "usr/bin", "/bin", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
        "--ro-bind-try", "/etc/ssl", "/etc/ssl", "--dev", "/dev", "--seccomp", "3",
    ].iter().map(|word| word.to_string()).collect();
    for (name, path) in told {
        let how = LINUX_GIVEN.iter().find(|(known, _)| *known == name)?.1;
        command.extend([how.to_string(), path.to_string(), path.to_string()]);
    }
    command.extend(["--".to_string(), program.to_string()]);
    Some(command)
}

/// The command for this system.
pub fn contain(more: &str, program: &str, given: &[(&str, &str)]) -> Option<Vec<String>> {
    if cfg!(target_os = "macos") { contain_macos(more, program, given) } else { contain_linux(program, given) }
}

/// The calls a Linux container may not make: the System V calls macOS's text refuses by name, and what lets
/// a program reach past its namespaces or the kernel itself. Each row: the call, its number on x86_64
/// (syscall_64.tbl) and on aarch64 (asm-generic/unistd.h).
#[cfg(any(target_os = "linux", test))]    // macOS has no such filter: it is in no program built there
pub const SECCOMP_REFUSED: [(&str, u32, u32); 22] = [
    ("shmget", 29, 194), ("semget", 64, 190), ("msgget", 68, 186), ("ptrace", 101, 117), ("process_vm_readv", 310, 270),
    ("process_vm_writev", 311, 271), ("keyctl", 250, 219), ("add_key", 248, 217), ("request_key", 249, 218), ("bpf", 321, 280),
    ("userfaultfd", 323, 282), ("perf_event_open", 298, 241), ("mount", 165, 40), ("umount2", 166, 39), ("pivot_root", 155, 41),
    ("unshare", 272, 97), ("setns", 308, 268), ("kexec_load", 246, 104), ("init_module", 175, 105), ("finit_module", 313, 273),
    ("swapon", 167, 224), ("reboot", 169, 142),
];
#[cfg(any(target_os = "linux", test))]
const AUDIT_X86_64: u32 = 0xC000_003E;
#[cfg(any(target_os = "linux", test))]
const AUDIT_AARCH64: u32 = 0xC000_00B7;

/// The filter as the kernel takes it (struct sock_filter, 8 bytes an instruction) for ARCH, "x86_64" or
/// "aarch64"; nothing for a machine not listed. A call of another architecture's table ends the process
/// (x86_64's x32 calls among them); a refused call answers EPERM; every other call is the namespaces' and
/// the limits' to hold.
#[cfg(any(target_os = "linux", test))]
pub fn seccomp_program(arch: &str) -> Option<Vec<u8>> {
    let (audit, x86) = match arch { "x86_64" => (AUDIT_X86_64, true), "aarch64" => (AUDIT_AARCH64, false), _ => return None };
    let mut program = Vec::with_capacity(8 * 51);
    let mut op = |code: u16, yes: u8, no: u8, constant: u32| {
        program.extend_from_slice(&code.to_ne_bytes());
        program.extend_from_slice(&[yes, no]);
        program.extend_from_slice(&constant.to_ne_bytes());
    };
    op(0x20, 0, 0, 4);    // the call's architecture
    op(0x15, 1, 0, audit);
    op(0x06, 0, 0, 0x8000_0000);    // any other ends the process
    op(0x20, 0, 0, 0);    // then its number
    if x86 {
        op(0x35, 0, 1, 0x4000_0000);
        op(0x06, 0, 0, 0x8000_0000);
    }
    for (_, on_x86, on_arm) in SECCOMP_REFUSED {
        op(0x15, 0, 1, if x86 { on_x86 } else { on_arm });
        op(0x06, 0, 0, 0x0005_0001);    // EPERM
    }
    op(0x06, 0, 0, 0x7FFF_0000);
    Some(program)
}

/// A container's limits: the bytes one file may hold, the memory in bytes (what a shell holds and 2 GiB), and the seconds
/// of processor time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub bytes: u64,
    pub room: u64,
    pub seconds: u64,    // processor time: PROCESSOR for every role but the sound process, which plays for as long as a page does, and a model's download (Limits::download)
}

/// The processor time of every container but a model's download: 30 seconds.
pub const PROCESSOR: u64 = 30;
/// A model download's fetcher is given PROCESSOR and a second for each DOWNLOAD_RATE bytes of the file,
/// and never more than DOWNLOAD_MOST: a file of 22 GB is given about 12 minutes, and a stuck fetcher still ends.
// MEASURED(policy, not a size: 32 MiB of TLS and frames per processor second is a fraction of what one core decrypts,
// so a download is never ended by its limit; one hour bounds any fetcher whatever bytes it is told)
pub const DOWNLOAD_RATE: u64 = 32 << 20;
// MEASURED(policy, not a size: see DOWNLOAD_RATE)
pub const DOWNLOAD_MOST: u64 = 3600;

impl Limits {
    /// The limits of a container whose files may hold BYTES, on a system where a shell holds HELD KiB.
    pub fn of(bytes: u64, held: u64) -> Limits {
        Limits { bytes, room: (held + PAGE_ROOM) * 1024, seconds: PROCESSOR }
    }

    /// The fetch container's limits for a model file of `file` bytes: the same container and limits, with the processor
    /// time alone made long enough for the file, and bounded.
    pub fn download(bytes: u64, held: u64, file: u64) -> Limits {
        Limits { seconds: PROCESSOR.saturating_add(file / DOWNLOAD_RATE).min(DOWNLOAD_MOST), ..Limits::of(bytes, held) }
    }
}

/// On macOS the system sets no memory limit below what a process holds already (EINVAL). A child of an
/// lzrprf that grew past a shell and 2 GiB becomes a fresh lzrprf first ("inside room"), which sets it and becomes the
/// container: room_set is that step.
#[cfg(target_os = "macos")]
pub use system::room_set;

/// What is started: the words of the command, the variables it sees (these and no other), the three
/// descriptors it is handed (one not given leads nowhere), and the limits when it is a container.
pub struct Start<'a> {
    pub command: &'a [String],
    pub told: &'a [(&'a str, &'a str)],
    pub input: Option<i32>,
    pub output: Option<i32>,
    pub error: Option<i32>,
    pub limits: Option<Limits>,
}

#[cfg(unix)]
#[allow(unused_imports)]
pub use system::{held, inside, inside_within, named_asked, start, start_after};

#[cfg(unix)]
mod system {
    use super::{Limits, Start};
    #[cfg(target_os = "macos")]
    use std::ffi::c_void;
    use std::ffi::{c_char, c_int, CString};
    use std::time::{Duration, Instant};

    #[repr(C)]
    struct Limit {
        now: u64,
        most: u64,
    }

    extern "C" {
        fn fork() -> c_int;
        fn _exit(code: c_int) -> !;
        fn setrlimit(which: c_int, limit: *const Limit) -> c_int;
        fn getrlimit(which: c_int, limit: *mut Limit) -> c_int;
    }
    use crate::sys::{close, fcntl, kill, last_error, open, write};

    /// The child's end when nothing could be started: one line on the error output it was started with,
    /// saying which step the system refused and with which error number, and then 127. Called in the
    /// child: the line is put together in this function's own memory, and written by one call.
    unsafe fn ends_unstarted(step: &[u8], error: c_int) -> ! {
        let mut line = [0u8; 160];
        let mut at = 0;
        let mut digits = [0u8; 10];
        let mut count = 0;
        let mut left = error.unsigned_abs();
        loop {
            digits[count] = b'0' + (left % 10) as u8;
            count += 1;
            left /= 10;
            if left == 0 {
                break;
            }
        }
        digits[..count].reverse();
        for part in [&b"lzrprf: nothing was started: the system refused "[..], step, b" (error ", &digits[..count], b")\n"] {
            let fits = part.len().min(line.len() - at);
            line[at..at + fits].copy_from_slice(&part[..fits]);
            at += fits;
        }
        write(2, line.as_ptr(), at);
        _exit(127)
    }

    /// The child's last line at the ends of what it can be given: it ends with 127 and by no signal, whatever the number and
    /// however long the step's name.
    #[cfg(test)]
    #[test]
    fn a_start_that_is_refused_ends_with_127_whatever_it_says() {
        let long = [b'x'; 400];
        for (error, step) in [(i32::MIN, &b"a limit"[..]), (i32::MAX, b"a limit"), (0, b""), (i32::MIN, &long[..]), (i32::MAX, &long[..159])] {
            let mut status = 0;
            // SAFETY: the child calls only the function under test, which ends it.
            unsafe {
                let child = fork();
                if child == 0 {
                    ends_unstarted(step, error);
                }
                assert!(child > 0, "no child: -1 would wait for another test's");
                assert_eq!(crate::sys::waitpid(child, &mut status, 0), child);
            }
            assert_eq!((status & 0x7f, status >> 8 & 0xff), (0, 127), "{error}, a step of {} bytes", step.len());
        }
    }

    const CPU: c_int = 0;
    const FSIZE: c_int = 1;
    const CORE: c_int = 4;
    #[cfg(target_os = "macos")]
    const NOFILE: c_int = 8;
    #[cfg(target_os = "macos")]
    const ADDRESS_SPACE: c_int = 5;
    #[cfg(not(target_os = "macos"))]
    const NOFILE: c_int = 7;
    #[cfg(not(target_os = "macos"))]
    const ADDRESS_SPACE: c_int = 9;
    #[cfg(target_os = "macos")]
    const DUPLICATE_CLOSED_ON_EXEC: c_int = 67;    // F_DUPFD_CLOEXEC
    #[cfg(not(target_os = "macos"))]
    const DUPLICATE_CLOSED_ON_EXEC: c_int = 1030;
    #[cfg(target_os = "macos")]
    const READ_WRITE_CLOSED_ON_EXEC: c_int = 0x2 | 0x0100_0000;    // O_RDWR | O_CLOEXEC
    #[cfg(not(target_os = "macos"))]
    const READ_WRITE_CLOSED_ON_EXEC: c_int = 0x2 | 0o2_000_000;

    /// Sets one limit as the limit that counts now and the limit that may not be raised again, both.
    /// Called in the child: a call of the system and nothing else.
    unsafe fn set(which: c_int, value: u64) -> bool {
        setrlimit(which, &Limit { now: value, most: value }) == 0
    }

    /// The memory limit alone, for a process that becomes a container's command next.
    #[cfg(target_os = "macos")]
    pub fn room_set(bytes: u64) -> bool {
        // SAFETY: one call of the system with a struct of this function's own.
        unsafe { set(ADDRESS_SPACE, bytes) }
    }

    /// The container's limits, memory last. The name of the one that
    /// could not be set, and then the child starts nothing.
    /// True when all are set; false when only the memory limit is left, and a fresh lzrprf is to set it.
    unsafe fn limited(limits: &Limits) -> Result<bool, &'static [u8]> {
        if !set(CPU, limits.seconds) {
            return Err(b"the limit of processor time");
        }
        if !set(FSIZE, limits.bytes) {
            return Err(b"the limit of a file's bytes");
        }
        if !set(CORE, 0) {
            return Err(b"the limit of a memory dump");
        }
        if !set(NOFILE, 256) {    // 256, or a lower limit already set that no process may raise
            let mut was = Limit { now: 0, most: u64::MAX };
            if getrlimit(NOFILE, &mut was) != 0 || was.most > 256 {
                return Err(b"the limit of open files");
            }
        }
        if !set(ADDRESS_SPACE, limits.room) {
            return if cfg!(target_os = "macos") && last_error() == 22 { Ok(false) } else { Err(b"the limit of memory") };    // EINVAL
        }
        Ok(true)
    }

    /// Words as the system takes them: each NUL-ended, and the list ended by a null pointer.
    struct Words {
        held: Vec<CString>,
        list: Vec<*const c_char>,
    }
    impl Words {
        fn of(words: impl Iterator<Item = String>) -> Option<Words> {
            let held = words.map(CString::new).collect::<Result<Vec<_>, _>>().ok()?;
            let mut list: Vec<*const c_char> = held.iter().map(|word| word.as_ptr()).collect();
            list.push(std::ptr::null());
            Some(Words { held, list })
        }
    }

    /// A descriptor of this process only, numbered 10 or more, that leads where GIVEN leads, or nowhere.
    /// Above 10 so that putting the three in place can never write over one still to be placed.
    fn kept(given: Option<c_int>, nowhere: c_int) -> Option<c_int> {
        // SAFETY: fcntl with F_DUPFD_CLOEXEC takes one int and returns a new descriptor or -1.
        let copy = unsafe { fcntl(given.unwrap_or(nowhere), DUPLICATE_CLOSED_ON_EXEC, 10 as c_int) };
        (copy >= 0).then_some(copy)
    }

    /// Starts what `what` says and returns the number of its process, or nothing when it could not be
    /// started. The process that fork gives ends with 127 when a limit could not be set or the program
    /// could not be started, having started nothing.
    pub fn start(what: &Start) -> Option<i32> {
        start_after(what, None)
    }

    /// `start`, with a step the new process takes first (a shell's own session and terminal), given
    /// the three descriptors that are to be its 0, 1 and 2. The step runs between fork and exec: it may only call
    /// the system, with memory made before. With such a step a start that fails says nothing and ends with 127.
    pub fn start_after(what: &Start, first: Option<&dyn Fn([c_int; 3]) -> bool>) -> Option<i32> {
        let command = Words::of(what.command.iter().cloned())?;
        let told = Words::of(what.told.iter().map(|(name, value)| format!("{name}={value}")))?;
        let program = command.held.first()?.as_ptr();
        #[cfg(target_os = "macos")]
        let grown = match &what.limits {
            Some(limits) => Some(Words::of([crate::own::myself()].into_iter().chain(crate::own::words("room", &[&limits.room.to_string()])).chain(what.command.iter().cloned()))?),
            None => None,
        };
        #[cfg(not(target_os = "macos"))]
        let grown: Option<Words> = None;
        let (grown_program, grown_words) = grown.as_ref().map_or((program, command.list.as_ptr()), |words| (words.held[0].as_ptr(), words.list.as_ptr()));
        // SAFETY: a constant path; the descriptor is this function's until it closes it below.
        let nowhere = unsafe { open(c"/dev/null".as_ptr(), READ_WRITE_CLOSED_ON_EXEC) };
        if nowhere < 0 {
            return None;
        }
        let three = [kept(what.input, nowhere), kept(what.output, nowhere), kept(what.error, nowhere)];
        let ready = prepared(what, &three);
        let child = match (&ready, three) {
            (Some(ready), [Some(input), Some(output), Some(error)]) => {
                // SAFETY: the child calls only the system, with memory made above; see `turn_into`.
                let child = unsafe { fork() };
                if child == 0 {
                    unsafe {
                        let (mut program, mut words) = (program, command.list.as_ptr());
                        if let Some(limits) = &what.limits {
                            match limited(limits) {
                                Ok(true) => {}
                                Ok(false) => (program, words) = (grown_program, grown_words),
                                Err(which) => ends_unstarted(which, last_error()),
                            }
                        }
                        if first.is_some_and(|first| !first([input, output, error])) {
                            _exit(127);
                        }
                        let refused = turn_into(ready, program, words, told.list.as_ptr(), [input, output, error]);
                        if first.is_some() {
                            _exit(127);
                        }
                        ends_unstarted(b"the program's start", refused);
                    }
                }
                (child > 0).then_some(child)
            }
            _ => None,
        };
        // SAFETY: these are this function's own descriptors, made above.
        unsafe {
            for descriptor in three.into_iter().flatten().chain([nowhere]) {
                close(descriptor);
            }
        }
        drop(ready);
        child
    }

    #[cfg(target_os = "macos")]
    mod os {
        use super::super::Start;
        use std::ffi::{c_char, c_int, c_short, c_void};

        extern "C" {
            fn posix_spawnattr_init(attributes: *mut *mut c_void) -> c_int;
            fn posix_spawnattr_destroy(attributes: *mut *mut c_void) -> c_int;
            fn posix_spawnattr_setflags(attributes: *mut *mut c_void, flags: c_short) -> c_int;
            fn posix_spawnattr_setsigdefault(attributes: *mut *mut c_void, signals: *const u32) -> c_int;
            fn posix_spawnattr_setsigmask(attributes: *mut *mut c_void, signals: *const u32) -> c_int;
            fn posix_spawn_file_actions_init(actions: *mut *mut c_void) -> c_int;
            fn posix_spawn_file_actions_destroy(actions: *mut *mut c_void) -> c_int;
            fn posix_spawn_file_actions_addinherit_np(actions: *mut *mut c_void, descriptor: c_int) -> c_int;
            fn dup2(from: c_int, to: c_int) -> c_int;
            fn posix_spawn(process: *mut c_int, path: *const c_char, actions: *const *mut c_void, attributes: *const *mut c_void, words: *const *const c_char, told: *const *const c_char) -> c_int;
        }

        /// POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETEXEC | POSIX_SPAWN_CLOEXEC_DEFAULT:
        /// every signal as a new program expects it, this process becomes the program, and every
        /// descriptor the actions do not name is closed by the kernel as it does.
        const FLAGS: c_short = 0x0004 | 0x0008 | 0x0040 | 0x4000;

        /// What the child needs that takes memory to make: made before fork.
        pub struct Ready {
            attributes: *mut c_void,
            actions: *mut c_void,
        }
        impl Drop for Ready {
            fn drop(&mut self) {
                // SAFETY: both were made by their init functions in `prepared` and are destroyed once.
                unsafe {
                    posix_spawnattr_destroy(&mut self.attributes);
                    posix_spawn_file_actions_destroy(&mut self.actions);
                }
            }
        }

        pub fn prepared(_what: &Start, three: &[Option<c_int>; 3]) -> Option<Ready> {
            let mut ready = Ready { attributes: std::ptr::null_mut(), actions: std::ptr::null_mut() };
            let (every, none): (u32, u32) = (!0, 0);
            // SAFETY: each call is given the object its init made, and constants.
            unsafe {
                if posix_spawnattr_init(&mut ready.attributes) != 0 {
                    return None;
                }
                if posix_spawn_file_actions_init(&mut ready.actions) != 0 {
                    posix_spawnattr_destroy(&mut ready.attributes);
                    std::mem::forget(ready);
                    return None;
                }
                let mut fine = posix_spawnattr_setflags(&mut ready.attributes, FLAGS) == 0
                    && posix_spawnattr_setsigdefault(&mut ready.attributes, &every) == 0
                    && posix_spawnattr_setsigmask(&mut ready.attributes, &none) == 0;
                // CLOEXEC_DEFAULT closes every descriptor the actions do not name; inherit names the three,
                // which the child has put on 0, 1 and 2 itself (a dup2 action from a descriptor above them
                // was refused with EBADF under SETEXEC, measured 2026-12-02).
                three.iter().try_for_each(|given| given.map(|_| ()))?;
                for kept in 0..3 {
                    fine = fine && posix_spawn_file_actions_addinherit_np(&mut ready.actions, kept) == 0;
                }
                fine.then_some(ready)
            }
        }

        /// The child becomes the program: the three descriptors put on 0, 1 and 2, then one call of the
        /// system, which closes every other and starts it. It returns only when a step failed, with the
        /// error's number.
        pub unsafe fn turn_into(ready: &Ready, program: *const c_char, words: *const *const c_char, told: *const *const c_char, three: [c_int; 3]) -> c_int {
            for (to, from) in three.iter().enumerate() {
                if dup2(*from, to as c_int) < 0 {
                    return crate::sys::last_error();
                }
            }
            posix_spawn(std::ptr::null_mut(), program, &ready.actions, &ready.attributes, words, told)
        }
    }

    #[cfg(not(target_os = "macos"))]
    mod os {
        use super::super::{seccomp_program, Start};
        use std::ffi::{c_char, c_int, c_long, c_uint};
        use crate::sys::close;

        extern "C" {
            fn dup2(from: c_int, to: c_int) -> c_int;
            fn pipe2(pair: *mut c_int, flags: c_int) -> c_int;
            fn execve(path: *const c_char, words: *const *const c_char, told: *const *const c_char) -> c_int;
            fn syscall(number: c_long, ...) -> c_long;
            fn signal(number: c_int, handler: usize) -> usize;
        }
        const CLOSE_RANGE: c_long = 436;    // the same number in syscall_64.tbl and asm-generic/unistd.h

        /// The filter for bwrap, already in a pipe whose writing end is closed, when the command is bwrap's.
        pub struct Ready {
            filter: Option<c_int>,
        }
        impl Drop for Ready {
            fn drop(&mut self) {
                if let Some(filter) = self.filter {
                    // SAFETY: the reading end `prepared` made, closed once.
                    unsafe { close(filter) };
                }
            }
        }

        pub fn prepared(what: &Start, _three: &[Option<c_int>; 3]) -> Option<Ready> {
            if what.command.first().map(String::as_str) != Some("/usr/bin/bwrap") {
                return Some(Ready { filter: None });
            }
            let program = seccomp_program(std::env::consts::ARCH)?;    // a machine not listed starts no container
            let mut pair = [0 as c_int; 2];
            // SAFETY: pipe2 fills the two numbers; O_CLOEXEC (0o2000000) keeps both ends this process's own.
            unsafe {
                if pipe2(pair.as_mut_ptr(), 0o2_000_000) != 0 {
                    return None;
                }
                let wrote = super::write(pair[1], program.as_ptr(), program.len());    // a few hundred bytes: well inside a pipe's buffer
                close(pair[1]);
                if wrote != program.len() as isize {
                    close(pair[0]);
                    return None;
                }
            }
            // Numbered 10 or more, as the three are, so that placing them cannot write over it.
            let high = super::kept(Some(pair[0]), pair[0]);
            // SAFETY: the first reading end is this function's own.
            unsafe { close(pair[0]) };
            Some(Ready { filter: Some(high?) })
        }

        /// The child becomes the program: the three descriptors in place, the filter on 3 when there is
        /// one, every other descriptor closed by the kernel (close_range), signals as a new program expects
        /// them. It returns only when a step failed, with the error's number.
        pub unsafe fn turn_into(ready: &Ready, program: *const c_char, words: *const *const c_char, told: *const *const c_char, three: [c_int; 3]) -> c_int {
            for (to, from) in three.iter().enumerate() {
                if dup2(*from, to as c_int) < 0 {
                    return super::last_error();
                }
            }
            let mut first = 3;
            if let Some(filter) = ready.filter {
                if dup2(filter, 3) < 0 {
                    return super::last_error();
                }
                first = 4;
            }
            if syscall(CLOSE_RANGE, first as c_uint, !0 as c_uint, 0 as c_uint) != 0 {
                return super::last_error();    // a kernel without close_range (before 5.9) starts nothing
            }
            let mut none = crate::sys::SigSet([0u64; 16]);
            crate::sys::sigemptyset(&mut none);
            crate::sys::sigprocmask(2, &none, std::ptr::null_mut());    // SIG_SETMASK
            signal(13, 0);    // SIGPIPE as a new program expects it; this process ignores it
            execve(program, words, told);
            super::last_error()
        }
    }

    use os::{prepared, turn_into};

    /// What a shell holds, in KiB, as the system's table of processes says it: one /bin/sh is started, says
    /// one line when it is the shell it will stay, and is read while it waits for a line that never comes.
    pub fn held() -> Option<u64> {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let spawned = crate::sys::spawning();    // no socket another thread is making is open to it
        let mut shell = Command::new("/bin/sh").args(["-c", "echo; read line"]).env_clear()
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        drop(spawned);
        let mut line = String::new();
        let said = BufReader::new(shell.stdout.take()?).read_line(&mut line).ok();
        let size = if said == Some(1) { size_of(shell.id() as c_int) } else { None };
        drop(shell.stdin.take());    // the end of its input ends it
        let _ = shell.wait();
        size
    }

    #[cfg(target_os = "macos")]
    fn size_of(process: c_int) -> Option<u64> {
        extern "C" {
            fn proc_pidinfo(process: c_int, flavor: c_int, argument: u64, buffer: *mut c_void, size: c_int) -> c_int;
        }
        let mut info = [0u64; 12];    // struct proc_taskinfo, 96 bytes; its first field is pti_virtual_size, in bytes
        // SAFETY: the buffer is as large as the size given; PROC_PIDTASKINFO is 4.
        let got = unsafe { proc_pidinfo(process, 4, 0, info.as_mut_ptr().cast(), 96) };
        (got == 96).then_some(info[0] / 1024)
    }

    #[cfg(not(target_os = "macos"))]
    fn size_of(process: c_int) -> Option<u64> {
        let status = std::fs::read_to_string(format!("/proc/{process}/status")).ok()?;
        status.lines().find_map(|line| line.strip_prefix("VmSize:"))?.trim().strip_suffix("kB")?.trim().parse().ok()
    }

    /// True when the system says that this process is contained. It is asked for ten seconds from the first
    /// question, and then the answer is no.
    ///
    /// A process that ended and was not yet waited for is still there by its number, and the system answers
    /// for it as for a contained one. That says nothing of a process that ran, so every caller holds the
    /// process it asks about before that process does anything of its own, until the answer came: each
    /// waits for lzrprf's word, so one that ended while it was asked about ended having done nothing.
    pub fn inside(process: i32, window: bool) -> bool {
        inside_within(process, window, Duration::from_secs(10))
    }

    /// The same, asked for no longer than `most`.
    pub fn inside_within(process: i32, window: bool, most: Duration) -> bool {
        let until = Instant::now() + most;
        loop {
            // SAFETY: signal 0 sends nothing; it asks whether the process is there.
            if unsafe { kill(process, 0) } != 0 && std::io::Error::last_os_error().raw_os_error() == Some(3) {
                return false;    // a process that is gone is said to refuse everything: no is the answer, at once
            }
            if contained(process, window) {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            // Not yet: the process is still being put into its container, which takes about 25 ms.
            std::thread::sleep(Duration::from_micros(250));
        }
    }

    /// The eight questions the system is asked of a process by its number, nothing being asked of the
    /// process itself: may it use the network, create a file, start a second process, reach a system
    /// service; open something through the system, command another program, write your settings, signal
    /// another process. The page and fetch containers are contained when the first four are refused (what
    /// the last four say of them is not what holds them); the window when all eight are.
    #[cfg(target_os = "macos")]
    fn contained(process: i32, window: bool) -> bool {
        extern "C" {
            fn sandbox_check(process: c_int, operation: *const c_char, kind: c_int, ...) -> c_int;
        }
        const ASKED: [&std::ffi::CStr; 8] = [
            c"network-outbound", c"file-write-create", c"process-fork", c"mach-lookup",
            c"lsopen", c"appleevent-send", c"user-preference-write", c"signal",
        ];
        ASKED.iter().enumerate().all(|(at, what)| {
            // SAFETY: a NUL-ended constant name and no filter (kind 0), which takes no further argument.
            let refused = unsafe { sandbox_check(process, what.as_ptr(), 0) };
            refused == 1 || (at >= 4 && !window && refused == 0)
        })
    }

    /// What the system says of the process for each service's name: true, it may not look it up.
    /// Nothing when a name is not one, or the system gave no plain answer.
    #[cfg(target_os = "macos")]
    pub fn named_asked(process: i32, names: &[&str]) -> Option<Vec<bool>> {
        extern "C" {
            fn sandbox_check(process: c_int, operation: *const c_char, kind: c_int, ...) -> c_int;
        }
        if names.is_empty() || names.iter().any(|name| name.is_empty() || name.len() > 100 || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')) {
            return None;
        }
        names.iter().map(|name| {
            let name = CString::new(*name).ok()?;
            // SAFETY: kind 2 (a global name) takes one further argument, the NUL-ended name.
            match unsafe { sandbox_check(process, c"mach-lookup".as_ptr(), 2, name.as_ptr()) } {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            }
        }).collect()
    }

    /// Linux's answer: bwrap stays outside and starts the contained program as its child, so it is every
    /// process under the one fork gave that is asked about. Each must be in a network namespace other than
    /// lzrprf's own, have no new privilege, and run under a seccomp filter, as /proc says them; and there
    /// must be at least one. Anything else, or anything /proc does not say, is no.
    #[cfg(not(target_os = "macos"))]
    fn contained(process: i32, _window: bool) -> bool {
        let Ok(mine) = std::fs::read_link("/proc/self/ns/net") else { return false };
        let (mut under, mut next) = (Vec::new(), vec![process]);
        while let Some(at) = next.pop() {
            if under.len() >= 16 {
                break;
            }
            let Ok(children) = std::fs::read_to_string(format!("/proc/{at}/task/{at}/children")) else { return false };
            for child in children.split_ascii_whitespace() {
                let Ok(child) = child.parse::<i32>() else { return false };
                under.push(child);
                next.push(child);
            }
        }
        !under.is_empty() && under.iter().all(|one| {
            let Ok(net) = std::fs::read_link(format!("/proc/{one}/ns/net")) else { return false };
            let Ok(status) = std::fs::read_to_string(format!("/proc/{one}/status")) else { return false };
            let says = |name: &str, value: &str| status.lines().any(|line| line.strip_prefix(name).is_some_and(|rest| rest.trim() == value));
            net != mine && says("NoNewPrivs:", "1") && says("Seccomp:", "2")
        })
    }

    /// Linux has no services looked up by name inside a container: there is no bus in it.
    #[cfg(not(target_os = "macos"))]
    pub fn named_asked(_process: i32, _names: &[&str]) -> Option<Vec<bool>> {
        None
    }
}

/// Here and not beside the other tests, so that each crate that takes this file tests the filter it holds. The sums are
/// of the filter as it was first checked on Linux on 2026-12-02: a change to it must change them here, on purpose.
#[cfg(test)]
mod filter_tests {
    use super::{seccomp_program, SECCOMP_REFUSED};

    fn sum(bytes: &[u8]) -> u64 {    // FNV-1a, 64 bits
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3))
    }

    #[test]
    fn the_seccomp_filter_is_the_one_checked_byte_for_byte() {
        let x86 = seccomp_program("x86_64").unwrap();
        let arm = seccomp_program("aarch64").unwrap();
        assert_eq!((x86.len(), sum(&x86)), (408, 0xda88_e28e_9c6d_c599));
        assert_eq!((arm.len(), sum(&arm)), (392, 0x85bc_ab85_6041_e334));
        let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        assert_eq!(hex(&x86[..48]), "2000000004000000150001003e0000c00600000000000080200000000000000035000001000000400600000000000080");
        assert_eq!(hex(&arm[..48]), "200000000400000015000100b70000c00600000000000080200000000000000015000001c20000000600000001000500");
        assert_eq!(hex(&x86[400..]), "060000000000ff7f", "every call not refused is allowed");
        assert_eq!(seccomp_program("riscv64"), None, "a machine not listed gets no filter, and then no container");
        assert_eq!(SECCOMP_REFUSED.iter().map(|row| row.0).collect::<Vec<_>>().join(" "),
            "shmget semget msgget ptrace process_vm_readv process_vm_writev keyctl add_key request_key bpf userfaultfd perf_event_open mount umount2 pivot_root unshare setns kexec_load init_module finit_module swapon reboot");
    }
}
