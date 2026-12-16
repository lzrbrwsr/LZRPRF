// VISIBILITY: LZRPRF-OPEN-SOURCE
//! A terminal of the system and the login shell on it: its master and the name of its other end, what the new process
//! does between fork and exec to make that terminal its own, its size, and the account's name, home and login shell.
//! lzrprf starts every shell, so only lzrprf holds a shell's master; the browser's program takes this file by path.
//! SYNC: src/layer.rs ; src/roles.rs

/// The variables a shell is started with, and no other: `program` is the name the shell is told it runs in
/// (TERM_PROGRAM), `lzr` a folder put first on its PATH; `lang` and `tmpdir` are lzrprf's own, passed on when they are of
/// their one form.
pub fn shell_variables(program: &str, user: &str, home: &str, shell: &str, lzr: Option<&str>, lang: Option<&str>, tmpdir: Option<&str>) -> Vec<(&'static str, String)> {
    let of = |text: &str, most: usize, more: &str| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || more.as_bytes().contains(&b));
    let lang = lang.filter(|l| of(l, 40, "_.@-")).unwrap_or("en_US.UTF-8");
    let path = format!("{}/usr/bin:/bin:/usr/sbin:/sbin", lzr.map_or(String::new(), |lzr| format!("{lzr}:")));
    let mut own = vec![("HOME", home.to_string()), ("USER", user.into()), ("LOGNAME", user.into()), ("SHELL", shell.into()), ("PATH", path), ("TERM", "xterm-256color".into()), ("COLORTERM", "truecolor".into()), ("TERM_PROGRAM", program.into()), ("LANG", lang.into())];
    if let Some(tmpdir) = tmpdir.filter(|t| t.strip_prefix('/').is_some_and(|rest| of(rest, 200, "_./-"))) {
        own.push(("TMPDIR", tmpdir.into()));
    }
    own
}

/// Whether the system lists this login shell (`listed`, /etc/shells' text) and you may run it.
pub fn shell_listed(listed: &[u8], shell: &str) -> bool {
    shell.starts_with('/') && listed.split(|&b| b == b'\n').any(|line| line == shell.as_bytes()) && crate::files::runnable(shell)
}

/// Your account's name, home folder and login shell, as the system has them.
pub struct Account {
    pub user: String,
    pub home: String,
    pub shell: String,
}

/// A terminal of the system, by macOS's own calls.
#[cfg(target_os = "macos")]
pub mod terminal {
    use crate::sys;
    use std::ffi::{c_char, c_int, c_ulong, CString};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    extern "C" {
        pub fn ioctl(descriptor: c_int, request: c_ulong, ...) -> c_int;
        fn setsid() -> c_int;
        fn chdir(path: *const c_char) -> c_int;
        fn dup2(from: c_int, to: c_int) -> c_int;
    }
    const READ_WRITE: c_int = 2;
    const NO_CONTROL_CLOSED_ON_EXEC: c_int = 0x2_0000 | 0x100_0000;    // O_NOCTTY | O_CLOEXEC
    const TIOCPTYGRANT: c_ulong = 0x2000_7454;
    const TIOCPTYUNLK: c_ulong = 0x2000_7452;
    const TIOCPTYGNAME: c_ulong = 0x4080_7453;
    const TIOCSCTTY: c_ulong = 0x2000_7461;
    pub const TIOCSWINSZ: c_ulong = 0x8008_7467;

    /// Its master, and the name of its other end.
    pub fn opened() -> Result<(OwnedFd, CString), &'static str> {
        // SAFETY: a constant path; a descriptor of 0 or more is ours, held by the OwnedFd at once.
        let master = unsafe {
            let fd = sys::open(c"/dev/ptmx".as_ptr(), READ_WRITE | NO_CONTROL_CLOSED_ON_EXEC);
            if fd < 0 {
                return Err("the system gave no terminal");
            }
            OwnedFd::from_raw_fd(fd)
        };
        let mut name = [0u8; 128];
        // SAFETY: our own descriptor; GNAME writes at most the 128 bytes of the buffer.
        let given = unsafe { ioctl(master.as_raw_fd(), TIOCPTYGRANT, 0) == 0 && ioctl(master.as_raw_fd(), TIOCPTYUNLK, 0) == 0 && ioctl(master.as_raw_fd(), TIOCPTYGNAME, name.as_mut_ptr()) == 0 };
        if !given {
            return Err("the system gave no terminal");
        }
        named(&name).map(|name| (master, name)).ok_or("the system gave a terminal of no name lzrprf knows")
    }

    /// /dev/ttys and 3 to 5 digits, NUL-ended.
    pub fn named(name: &[u8]) -> Option<CString> {
        let name = &name[..name.iter().position(|&b| b == 0)?];
        let digits = name.strip_prefix(b"/dev/ttys")?;
        ((3..=5).contains(&digits.len()) && digits.iter().all(u8::is_ascii_digit)).then(|| CString::new(name).ok())?
    }

    /// In the new process, between fork and exec: a session of its own, whose terminal this is, its size, the folder
    /// (the first that can be entered), and the terminal put where its input, output and errors are to come from.
    /// The folder "/", which names none of yours, for a program started in it: a step taken between fork and exec, so
    /// it only calls the system.
    pub fn rooted() -> bool {
        // SAFETY: a constant path, and the system alone is called.
        unsafe { chdir(c"/".as_ptr()) == 0 }
    }

    pub fn pty_taken(name: &CString, rows: u32, cols: u32, folders: &[CString], three: [c_int; 3]) -> bool {
        let size = [rows as u16, cols as u16, 0, 0];
        // SAFETY: calls of the system alone, with memory made before the fork.
        unsafe {
            if setsid() < 0 {
                return false;
            }
            let terminal = sys::open(name.as_ptr(), READ_WRITE);
            if terminal < 0 || ioctl(terminal, TIOCSCTTY, 0) < 0 || ioctl(terminal, TIOCSWINSZ, size.as_ptr()) < 0 {
                return false;
            }
            for folder in folders {
                if chdir(folder.as_ptr()) == 0 {
                    break;
                }
            }
            three.iter().all(|&to| dup2(terminal, to) >= 0)
        }
    }


    /// TIOCSWINSZ on the master lzrprf keeps: its shell is told the new size.
    pub fn resized(master: &impl AsRawFd, rows: u16, cols: u16) -> bool {
        let size = [rows, cols, 0, 0];
        // SAFETY: our own descriptor; TIOCSWINSZ reads the four u16 of a winsize.
        unsafe { ioctl(master.as_raw_fd(), TIOCSWINSZ, size.as_ptr()) == 0 }
    }

    #[repr(C)]
    struct Passwd {
        name: *const c_char,
        password: *const c_char,
        uid: u32,
        gid: u32,
        change: i64,
        class: *const c_char,
        gecos: *const c_char,
        dir: *const c_char,
        shell: *const c_char,
        expire: i64,
    }

    /// The account this process runs as, by getpwuid.
    pub fn account() -> Option<super::Account> {
        extern "C" {
            fn getpwuid(uid: u32) -> *const Passwd;
        }
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());    // the system keeps one record for every caller
        let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // SAFETY: null, or the system's record, whose NUL-ended strings are copied before the next call here.
        unsafe {
            let is = getpwuid(sys::uid()).as_ref()?;
            let text = |at: *const c_char| if at.is_null() { None } else { std::ffi::CStr::from_ptr(at).to_str().ok().map(String::from) };
            Some(super::Account { user: text(is.name)?, home: text(is.dir)?, shell: text(is.shell)? })
        }
    }
}

/// Elsewhere there is no terminal: the system gives none.
#[cfg(not(target_os = "macos"))]
pub mod terminal {
    use std::ffi::{c_int, CString};
    use std::os::fd::OwnedFd;

    pub fn opened() -> Result<(OwnedFd, CString), &'static str> {
        Err("the system gave no terminal")
    }
    pub fn rooted() -> bool {
        false
    }
    pub fn pty_taken(_name: &CString, _rows: u32, _cols: u32, _folders: &[CString], _three: [c_int; 3]) -> bool {
        false
    }
    pub fn account() -> Option<super::Account> {
        None
    }
    /// No terminal, so no size to set: the layer refuses the SIZE it is asked.
    pub fn resized(_master: &impl std::os::fd::AsRawFd, _rows: u16, _cols: u16) -> bool {
        false
    }
}

