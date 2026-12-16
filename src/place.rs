// VISIBILITY: LZRPRF-OPEN-SOURCE
//! PLACE: a newer release, installed from the window. The closed program fetches it and hands over the manifest, its two
//! signatures and the installer; nothing of that is believed. Here the manifest is held to its form, both signatures to the
//! keys the layer carries, its number to the release that runs, and the installer to the sum the manifest names. The user is
//! asked in the layer's own words. Then exactly the file the layer wrote itself is started, in a folder no role may write.
//! It is the one program the layer starts outside a container: the release's own installer, a readable sh that puts the
//! files in place by a contained program, checks them and undoes. It has a session of its own and runs to its end or its own
//! undo whatever becomes of the window; what it prints after the closed program is gone goes into install.txt.
//! SYNC: README.md (PLACE) ; src/signed.rs ; src/place_tests.rs
use crate::roles::{Refused, Run};
use crate::{contain, digest, signed, started, sys};
use std::ffi::c_int;
use std::io::{PipeReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The installer is ended after this long.
pub const SECONDS: u64 = 1800;
const INSTALLER_MOST: u64 = 4 * 1024 * 1024;
pub const NOFOLLOW: c_int = if cfg!(target_os = "macos") { 0x100 } else { 0x20000 };
pub const NONBLOCK: c_int = if cfg!(target_os = "macos") { 4 } else { 0x800 };

/// The browser itself, the one module every install keeps; the others are the names the application carries (names.rs).
const ALWAYS: &str = "lzrbrwsr";

/// The installer while it runs: its output, read here only once the brain is gone, the brain's own end of it until it is
/// handed over, and until when it may run.
pub struct Installing {
    pub process: c_int,
    pub from: PipeReader,
    pub theirs: Option<PipeReader>,
    pub until: Instant,
}

/// The release number beside the browser, read before there is a brain.
pub fn release(file: &str) -> u32 {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines().filter_map(|line| line.strip_prefix("release ")).filter(|of| (1..=6).contains(&of.len()) && of.bytes().all(|b| b.is_ascii_digit())).last().and_then(|of| of.parse().ok()).unwrap_or(0)
}

/// Where the manifest's check and the installer stand: both names are refused every brain (profiles::BRAIN).
fn beside(run: &Run, what: &str) -> PathBuf {
    Path::new(&run.root).join(format!("{what}.{}", std::process::id()))
}

/// Whether both signatures hold for the keys the layer carries ("lzrprf try" may be given a test's).
pub fn holds(run: &Run, manifest: &[u8], signature: &[u8], which: &[u8], now: i64) -> bool {
    static ONE: Mutex<()> = Mutex::new(());    // the folder of the check is one
    let _alone = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let test = run.trying.then(|| Path::new(&run.root));
    let work = beside(run, "verify");
    match which {
        b"approval" => signed::held(&work, manifest, signature, signed::APPROVAL_NAMESPACE, "ECDSA", &signed::approval_keys(test, now)),
        b"release" => signed::held(&work, manifest, signature, signed::RELEASE_NAMESPACE, "ED25519", &[signed::release_key(test)]),
        _ => false,
    }
}

/// The number of the release the installer is of; refused when it is none to be installed. An older one never is, and the one
/// that runs only with parts named: that is how modules are added and removed.
pub fn judged(run: &Run, manifest: &[u8], signature: &[u8], approval: &[u8], parts: &str, installer: &[u8], now: i64) -> Result<u32, Refused> {
    let is = signed::manifest_read(manifest).map_err(|_| Refused::Release)?;
    let good = run.release > 0
        && signed::signed_checks(&is, is.release, run.release - u32::from(!parts.is_empty()), now).is_ok()
        && is.file("install.sh") == Some(&digest::hex(&digest::sha256(installer)))
        && holds(run, manifest, approval, b"approval", now)
        && holds(run, manifest, signature, b"release", now);
    good.then_some(is.release).ok_or(Refused::Release)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// What the install does to the modules, in the question: the word comes from the brain, and no signature covers it.
fn modules(parts: &str, known: &[String]) -> Option<String> {
    if parts.is_empty() {
        return Some("The modules stay as the last install chose them.".into());
    }
    let given: Vec<&str> = parts.split(',').collect();
    let said: Vec<String> = std::iter::once(ALWAYS).chain(known.iter().map(String::as_str).filter(|one| given.contains(one))).map(str::to_uppercase).collect();
    given.iter().all(|one| *one == ALWAYS || known.iter().any(|known| known == one)).then(|| format!("Modules after it: {}. Any other module is taken away.", said.join(", ")))
}

/// PLACE to the installer's start.
pub fn begun(run: &Run, fields: &[Vec<u8>], installer: std::fs::File) -> Result<Installing, Refused> {
    let [manifest, signature, approval, parts] = fields else { return Err(Refused::Value) };
    let parts = std::str::from_utf8(parts).ok().ok_or(Refused::Value)?;
    let modules = modules(parts, &run.names.modules).ok_or(Refused::Value)?;
    let mut bytes = Vec::new();
    if !installer.metadata().is_ok_and(|is| is.is_file() && is.len() <= INSTALLER_MOST) || installer.take(INSTALLER_MOST).read_to_end(&mut bytes).is_err() {
        return Err(Refused::Value);
    }
    let release = judged(run, manifest, signature, approval, parts, &bytes, now())?;
    let folder = signed::folder(&beside(run, "install")).ok_or(Refused::NotStarted)?;
    let begun = asked(run, fields, &folder, &bytes, release, (parts, &modules));
    if begun.is_err() {    // nothing was started from it
        let _ = std::fs::remove_dir_all(&folder);
    }
    begun
}

/// The checked installer put in the folder, the question, and after a yes the same checks again and the start.
fn asked(run: &Run, fields: &[Vec<u8>], folder: &str, bytes: &[u8], release: u32, (parts, modules): (&str, &str)) -> Result<Installing, Refused> {
    let file = format!("{folder}/install.sh");
    if !signed::put(&file, bytes) {
        return Err(Refused::NotStarted);
    }
    let what = if release == run.release { format!("Run the installer of release {release} of LZRBRWSR again, to add or remove modules?") } else { format!("Install release {release} of LZRBRWSR? Release {} runs now.", run.release) };
    let says = format!("{what}\n\n{modules}\n\nIts signature and its approval hold for the keys this release carries. The installer is in this file, to read:\n{file}");
    match (run.ask)(&says, "Install") {
        Some(true) => {}
        Some(false) => return Err(Refused::No),
        None => return Err(Refused::TooMany),
    }
    // What is started is what was checked: the file is read again, after the question, from the folder only the user may write.
    if !std::fs::symlink_metadata(&file).is_ok_and(|is| is.is_file() && is.nlink() == 1 && is.uid() == sys::uid()) || std::fs::read(&file).ok().as_deref() != Some(bytes) {
        return Err(Refused::Release);
    }
    judged(run, &fields[0], &fields[1], &fields[2], parts, bytes, now())?;    // the question may have stood for minutes: it still holds
    let home = Path::new(&run.root).parent().and_then(Path::to_str).ok_or(Refused::NotStarted)?;
    start(home, folder, parts).ok_or(Refused::NotStarted)
}

fn start(home: &str, folder: &str, parts: &str) -> Option<Installing> {
    extern "C" {
        fn setsid() -> c_int;
    }
    // SIGPIPE ignored, so that it goes on when no one reads any more; then the bare environment of every install.
    let mut command: Vec<String> = ["/bin/sh", "-c", "trap '' PIPE; cd \"$0\" && exec /usr/bin/env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME=\"$1\" TERM=dumb /bin/sh install.sh auto ${2:+\"parts=$2\"}", folder, home].map(String::from).to_vec();
    command.push(parts.to_string());
    let (from, to) = std::io::pipe().ok()?;
    let theirs = Some(from.try_clone().ok()?);    // before the start, so that the brain is never told "not started" of one that runs
    let start = contain::Start { command: &command, told: &[("PATH", "/usr/bin:/bin")], input: None, output: Some(to.as_raw_fd()), error: Some(to.as_raw_fd()), limits: None };
    // SAFETY (the step): setsid alone, between fork and exec: the window's signals do not reach it, nor its own the window.
    let process = contain::start_after(&start, Some(&|_| unsafe { setsid() } != -1))?;
    Some(Installing { process, from, theirs, until: Instant::now() + Duration::from_secs(SECONDS) })
}

/// Waits for the installer, and ends it when its time is over: its status.
pub fn waited(process: c_int, until: Instant) -> c_int {
    let mut status = 0;
    loop {
        // SAFETY: this process's own child, reaped here alone.
        let gone = unsafe { sys::waitpid(process, &mut status, 1) };
        if gone == process || (gone < 0 && sys::last_error() != 4) {
            return status;
        }
        if Instant::now() >= until {
            // SAFETY: as above, not reaped yet.
            unsafe { sys::kill(process, 9) };
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

impl Installing {
    /// The closed program is gone: this process lets go of the window, which then sees the run end, and reads the installer's
    /// lines on into install.txt, without what a terminal would obey: to its end, or until its time is over and a program it
    /// left still holds the pipe.
    pub fn read_on(mut self, root: &str, quiet: bool) {
        extern "C" {
            fn dup2(from: c_int, to: c_int) -> c_int;
            fn signal(which: c_int, handler: usize) -> usize;
        }
        if quiet {
            let Ok(nowhere) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/null") else { return };
            // SAFETY: this process's own three descriptors and signals (HUP, INT, QUIT, TERM ignored); nothing else uses them now.
            unsafe {
                (0..3).for_each(|place| { dup2(nowhere.as_raw_fd(), place); });
                [1, 2, 3, 15].into_iter().for_each(|which| { signal(which, 1); });
            }
        }
        let log = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).custom_flags(NOFOLLOW | NONBLOCK).open(Path::new(root).join("install.txt")).ok();
        let mut log = log.filter(|log| log.metadata().is_ok_and(|is| is.is_file() && is.nlink() == 1 && is.uid() == sys::uid()));
        let mut bytes = [0; 4096];
        while started::comes_within(self.from.as_raw_fd(), self.until.saturating_duration_since(Instant::now())) {
            let Ok(got @ 1..) = self.from.read(&mut bytes) else { break };
            let kept: Vec<u8> = bytes[..got].iter().copied().filter(|b| matches!(b, b'\n' | b'\t' | 0x20..=0x7e | 0x80..)).collect();
            if let Some(log) = &mut log {
                let _ = log.write_all(&kept);
            }
        }
    }
}
