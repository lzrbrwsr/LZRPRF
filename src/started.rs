// VISIBILITY: LZRPRF-OPEN-SOURCE
// OBSERVABILITY-EXEMPT(NONE_IS_THE_ANSWER: inside_started returns nothing when the system did not say the program is in its container; every caller reports that refusal in its own line)
//! The decoder's, the converter's and the window's containers, a program run and read within some seconds, how a
//! process is waited for and ended, and the tries of every start, which prove that the containers refuse. The reasons
//! for each container's lines stand in profiles.rs. The page and
//! fetch containers, the limits and the questions put to the system are contain.rs; the sound's command is sounding.rs.
//!
//! The witness (subs witnessed, witness_lost) has no part here: contain.rs asks the system itself, from this process.
//! SYNC: src/contain.rs

use crate::contain::{self, contain, contain_alone, Limits, Start};
use crate::child;
pub use crate::own::{AVCONVERT, SIPS};
use crate::profiles;
use crate::sys;
use std::ffi::c_int;
use std::io::{self, PipeReader, PipeWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A kind of container: the bytes one file may hold, and the variables its program sees: those told always, those told
/// only when they hold something, and those told under another name.
#[derive(Debug, PartialEq, Eq)]
pub struct Kind {
    pub bytes: u64,
    pub told: &'static [&'static str],
    pub set: &'static [&'static str],
    pub told_as: &'static [(&'static str, &'static str)],
}

pub const TMPDIR: &[(&str, &str)] = &[("TMPDIR", "LZRPRF_TMPDIR")];
/// The limits and variables of the page, fetch, decoder and converter containers.
pub const PAGE: Kind = Kind { bytes: 0, told: &["LZRPRF_CONTAINED", "LZRPRF_SEAL"], set: &["LZRPRF_EARLY", "LZRPRF_SOON", "LZRPRF_TIMES", "LZRPRF_PICTURE", "LZRPRF_TOOL", "LZRPRF_JUDGE", "LZRPRF_JAR", "LZRPRF_TOR", "LZRPRF_HOME"], told_as: &[] };
pub const FETCH: Kind = Kind { bytes: 0, told: &[], set: &[], told_as: &[] };
/// The profiles' role writes a name, and no file larger.
pub const PROFILE: Kind = Kind { bytes: 64 * 1024, told: &[], set: &[], told_as: &[] };
pub const DECODE: Kind = Kind { bytes: 16 * 1024 * 1024, told: &[], set: &[], told_as: TMPDIR };
pub const CONVERT: Kind = Kind { bytes: 96 * 1024 * 1024, told: &[], set: &[], told_as: TMPDIR };

/// shell_measured: what a shell holds, in KiB, measured once for every container of this process.
pub fn shell_measured() -> Option<u64> {
    static HELD: OnceLock<u64> = OnceLock::new();
    HELD.get().copied().or_else(|| contain::held().map(|held| *HELD.get_or_init(|| held)))
}

/// A program to start: its command; its kind of container and the variables given for it, or none, and then it sees
/// this process's own variables.
#[derive(Clone, Debug)]
pub struct Run {
    pub command: Vec<String>,
    pub kind: Option<&'static Kind>,
    pub given: Vec<(String, String)>,
}

impl Run {
    pub fn free(command: &[&str]) -> Run {
        Run { command: command.iter().map(|word| word.to_string()).collect(), kind: None, given: Vec::new() }
    }

    /// The variables the program sees, those of its kind and no other.
    pub fn told(&self) -> Vec<(String, String)> {
        let Some(kind) = self.kind else {
            return std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))).collect();
        };
        let value = |name: &str| self.given.iter().find(|(given, _)| given == name).map_or("", |(_, value)| value.as_str());
        let always = kind.told.iter().map(|&name| (name, value(name)));
        let some = kind.set.iter().map(|&name| (name, value(name))).filter(|(_, value)| !value.is_empty());
        let others = kind.told_as.iter().map(|&(name, of)| (name, value(of)));
        always.chain(some).chain(others).map(|(name, value)| (name.to_string(), value.to_string())).collect()
    }

    /// The program, started in a process of its own: its number, or nothing when it could not be started.
    pub fn start(&self, input: Option<c_int>, output: Option<c_int>, error: Option<c_int>) -> Option<i32> {
        let limits = match self.kind {
            Some(kind) => Some(Limits::of(kind.bytes, shell_measured()?)),
            None => None,
        };
        let told = self.told();
        let told: Vec<(&str, &str)> = told.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        contain::start(&Start { command: &self.command, told: &told, input, output, error, limits })
    }
}

/// What a decoder's or converter's container is started with.
#[derive(Clone, Copy)]
pub enum What<'a> {
    Program(&'a str, &'a [&'a str]),
    /// lzrprf itself in a role: its gate waits until the system said it is contained, then becomes the program.
    Role(&'a str, &'a [&'a str]),
}

pub fn beside(folder: &Path, kind: &'static Kind, profile: &str, input: &str, output: &str, what: What) -> Option<Run> {
    let folder = folder.to_str().filter(|folder| !folder.contains(['"', '\\', '\n']))?;
    let mut above = format!("(literal \"{folder}\")"); // the folder and those above it: it may know they exist, and no more
    let mut up = folder;
    while let Some(at) = up.rfind('/').filter(|&at| at > 0) {
        up = &up[..at];
        above.push_str(&format!(" (literal \"{up}\")"));
    }
    if let What::Role("gate", [program, ..]) = &what {    // sips ends at once when it may not know that the folder it stands in exists
        let mut up: &str = program;
        while let Some(at) = up.rfind('/').filter(|&at| at > 0) {
            up = &up[..at];
            above.push_str(&format!(" (literal \"{up}\")"));
        }
    }
    let (input, output, own) = (format!("{folder}/{input}"), format!("{folder}/{output}"), format!("{folder}/t"));
    let (more, given) = (format!("{profile}(allow file-read-metadata {above})\n"), [("IN", input.as_str()), ("OUT", &output), ("TMP", &own)]);
    let command = match what {
        What::Program(program, arguments) => contain(&more, program, &given)?.into_iter().chain(arguments.iter().map(|word| word.to_string())).collect(),
        What::Role(role, arguments) => contain_alone(&crate::own::myself(), &more, role, arguments, &given)?,
    };
    Some(Run { command, kind: Some(kind), given: vec![("LZRPRF_TMPDIR".into(), format!("{folder}/t/"))] })
}

/// A program in the decoder container for the picture in `folder`; nothing for a folder whose name
/// the container's text cannot hold.
pub fn decoding(folder: &Path, what: What) -> Option<Run> {
    beside(folder, &DECODE, profiles::DECODER, "in", "out.png", what)
}

/// The decoder's command: sips behind the gate, a PNG of the picture in `folder`, told -Z `smaller` when it is
/// given. The brain's own and the layer's role "picture" (roles.rs) are this one command.
pub fn sips_gated(folder: &Path, smaller: Option<i64>, input: &Path, output: &Path) -> Option<Run> {
    let (input, output) = (input.to_str()?, output.to_str()?);
    let side = smaller.map(|side| side.to_string());
    let mut words = vec![SIPS, "-s", "format", "png"];
    if let Some(side) = &side {
        words.extend(["-Z", side]);
    }
    words.extend([input, "--out", output]);
    decoding(folder, What::Role("gate", &words))
}

/// A program in the converter container for the stream in `folder`.
pub fn converting(folder: &Path, what: What) -> Option<Run> {
    beside(folder, &CONVERT, profiles::CONVERTER, "in.ts", "out.mp4", what)
}

/// The converter's command: avconvert behind the gate, an MP4 of the stream in `folder` (PresetPassthrough). The
/// brain's own and the layer's role "video" (roles.rs) are this one command.
pub fn avconvert_gated(folder: &Path, input: &Path, output: &Path) -> Option<Run> {
    let (input, output) = (input.to_str()?, output.to_str()?);
    converting(folder, What::Role("gate", &[AVCONVERT, "--preset", "PresetPassthrough", "--source", input, "--output", output]))
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

/// Which of these can be read now or have ended, within `left`.
fn readable(of: &[Option<c_int>], left: Duration) -> Vec<bool> {
    polled(of, left.as_millis().clamp(1, 1000) as c_int)
}

/// Waits, however long, until this can be read or has ended.
pub fn comes(of: c_int) {
    while !polled(&[Some(of)], -1)[0] {}
}

/// Whether this can be read or has ended before `most` is over.
pub fn comes_within(of: c_int, most: Duration) -> bool {
    let until = Instant::now() + most;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || polled(&[Some(of)], left.as_millis().clamp(1, 60_000) as c_int)[0] {
            return !left.is_zero();
        }
    }
}

fn polled(of: &[Option<c_int>], most: c_int) -> Vec<bool> {
    #[cfg(target_os = "macos")]
    type Count = std::ffi::c_uint;
    #[cfg(not(target_os = "macos"))]
    type Count = std::ffi::c_ulong;
    extern "C" {
        fn poll(of: *mut PollFd, count: Count, most: c_int) -> c_int;
    }
    let mut list: Vec<PollFd> = of.iter().map(|fd| PollFd { fd: fd.unwrap_or(-1), events: 1, revents: 0 }).collect();
    // SAFETY: the list is as long as the count says; a descriptor below 0 is passed over.
    let ready = unsafe { poll(list.as_mut_ptr(), list.len() as Count, most) };
    list.iter().map(|one| ready > 0 && one.fd >= 0 && one.revents != 0).collect()
}

/// A pipe of this process only.
pub fn pipe() -> Option<(PipeReader, PipeWriter)> {
    let _made = sys::opening();
    io::pipe().ok()
}

/// Waits this long for a process of ours to end, then ends it; how it ended, as waitpid says it; -1 when it
/// was no process of ours or was ended here and said nothing.
pub fn ended(process: i32, patience: Duration) -> i32 {
    let until = Instant::now() + patience;
    let mut nap = Duration::from_millis(1);
    let mut status = 0;
    loop {
        // SAFETY: waitpid writes one int of this function's own. WNOHANG is 1.
        match unsafe { child::waitpid(process, &mut status, 1) } {
            gone if gone == process => return status,
            gone if gone < 0 && sys::last_error() != 4 => return -1,
            _ => {}
        }
        if Instant::now() >= until {
            break;
        }
        std::thread::sleep(nap);
        nap = if nap < Duration::from_millis(10) { nap * 2 } else { Duration::from_millis(20) }; // looked at again 1, 2, 4, 8 and 16 ms on, then every 20 ms
    }
    // SAFETY: a process of ours that was not waited for yet, so its number is still its own.
    unsafe {
        child::kill(process, 9);
        while child::waitpid(process, &mut status, 0) < 0 && sys::last_error() == 4 {}
    }
    if status == 0 { -1 } else { status }
}

/// A program started whose words are read later, beside others.
pub struct Started {
    /// The read end of the program's output; the browser makes one itself for a start through the layer.
    pub from: PipeReader,
    pub process: i32,
}


pub fn said_started(run: &Run) -> Option<Started> {
    let (from, to) = pipe()?;
    let process = run.start(None, Some(to.as_raw_fd()), None)?;
    Some(Started { from, process })
}

const SAID_MOST: usize = 4 * 1024 * 1024;

/// For each started program, read side by side within the same seconds: what it printed, and whether it
/// ended by itself without an error; in the order given.
pub fn said_read(seconds: f64, runs: Vec<Option<Started>>) -> Vec<(Vec<u8>, bool)> {
    said_until(seconds, runs, None)
}

#[cfg(test)]
thread_local! {
    /// The gates this thread opened: a test sees whether a program got its byte.
    pub static GATES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How long a flag that ends a run may stand raised before it is looked at.
const LOOKED: Duration = Duration::from_millis(50);

/// The same; with `stop` raised, each program still running is ended at the next look and waited for.
pub fn said_until(seconds: f64, runs: Vec<Option<Started>>, stop: Option<&AtomicBool>) -> Vec<(Vec<u8>, bool)> {
    let until = Instant::now() + Duration::from_secs_f64(seconds.max(0.0));
    let mut from: Vec<Option<PipeReader>> = Vec::new();
    let mut process = Vec::new();
    for run in runs {
        process.push(run.as_ref().map(|run| run.process));
        from.push(run.map(|run| run.from));
    }
    let mut said: Vec<(Vec<u8>, bool)> = process.iter().map(|_| (Vec::new(), false)).collect();
    let mut bytes = vec![0; 65536];
    while from.iter().any(Option::is_some) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || stop.is_some_and(|stop| stop.load(Ordering::SeqCst)) {
            break;
        }
        let left = if stop.is_some() { left.min(LOOKED) } else { left };
        let of: Vec<Option<c_int>> = from.iter().map(|one| one.as_ref().map(AsRawFd::as_raw_fd)).collect();
        for (at, _) in readable(&of, left).into_iter().enumerate().filter(|(_, ready)| *ready) {
            let Some(one) = from[at].as_mut() else { continue };
            match one.read(&mut bytes) {
                Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
                Ok(got) if got > 0 => {
                    said[at].0.extend_from_slice(&bytes[..got]);
                    if said[at].0.len() >= SAID_MOST {
                        from[at] = None;
                    }
                }
                got => {
                    said[at].1 = got.is_ok();
                    from[at] = None;
                }
            }
        }
    }
    drop(from);
    for (one, process) in said.iter_mut().zip(process) {
        let Some(process) = process else { continue };
        let well = ended(process, Duration::from_secs(if one.1 { 2 } else { 0 })) == 0;
        one.1 &= well;
    }
    said
}

/// What a program printed within some seconds, and whether it ended by itself, without an error, in that time.
pub fn said(seconds: f64, run: &Run) -> (Vec<u8>, bool) {
    said_read(seconds, vec![said_started(run)]).remove(0)
}

/// A program started with words to read later, once the system said that it is in its container: it waits on its input for
/// lzrprf's one byte, and `input` is that byte and what follows it. Nothing when the system does not say so.
pub fn inside_started(run: &Run, input: &[u8]) -> Option<Started> {
    let ((gate, mut open), (from, to)) = (pipe()?, pipe()?);
    let process = run.start(Some(gate.as_raw_fd()), Some(to.as_raw_fd()), None)?;
    if !(contain::inside(process, false) && open.write_all(input).is_ok()) { // Rust ignores SIGPIPE: a write to a process that is gone fails at once
        ended(process, Duration::ZERO);
        return None;
    }
    Some(Started { from, process })
}

/// A program's words, read only once it is inside: the system is asked first whether the program is in its container, while it waits on
/// its input for lzrprf's one byte; nothing when the system does not say so or the byte could not be written.
pub fn said_inside(seconds: f64, run: &Run) -> Option<(Vec<u8>, bool)> {
    said_inside_until(seconds, run, None)
}

/// The same; with `stop` raised the program is ended by the number it was started under and waited for, and one that still
/// waits for its byte never gets it. It is one process: its container lets it start no second one.
pub fn said_inside_until(seconds: f64, run: &Run, stop: Option<&AtomicBool>) -> Option<(Vec<u8>, bool)> {
    let (Some((gate, open)), Some((from, to))) = (pipe(), pipe()) else { return Some((Vec::new(), false)) };
    let Some(process) = run.start(Some(gate.as_raw_fd()), Some(to.as_raw_fd()), None) else { return Some((Vec::new(), false)) };
    drop((gate, to));
    let inside = contain::inside(process, false);
    said_gated(seconds, process, inside, open, from, stop)
}

/// The rest of said_inside_until, for a program that waits on `open` for its byte and writes to `from`: also one the layer
/// started (the role "picture"), which it said STARTED of only once the system said it is contained.
pub fn said_gated(seconds: f64, process: i32, inside: bool, mut open: PipeWriter, from: PipeReader, stop: Option<&AtomicBool>) -> Option<(Vec<u8>, bool)> {
    if inside && stop.is_some_and(|stop| stop.load(Ordering::SeqCst)) {
        ended(process, Duration::ZERO);
        return Some((Vec::new(), false));
    }
    #[cfg(test)]
    GATES.with(|gates| gates.set(gates.get() + u32::from(inside)));
    if !(inside && open.write_all(b"g").is_ok()) { // Rust ignores SIGPIPE: a write to a process that is gone fails at once
        ended(process, Duration::ZERO);
        return None;
    }
    drop(open);
    Some(said_until(seconds, vec![Some(Started { from, process })], stop).remove(0))
}

/// The eight tries of every start: what each says when it was refused, the last one inside alone.
const TRIED: [&str; 7] = ["network", "read", "write", "hard link", "signal", "memory", "second process"];

/// What the tries said.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub inside: Vec<u8>,
    pub decoder: Vec<u8>,
    pub sips: Vec<u8>,
    pub gated: (Vec<u8>, bool),
    pub outside: Vec<u8>,
    /// decoder_named: the decoder may ask for the video decoder's service, and not for the clipboard's.
    pub named: bool,
}

/// Whether the tries show that the containers hold.
pub fn held(of: &Held) -> bool {
    let refused = TRIED.iter().map(|what| format!("{what} refused\n")).collect::<String>() + "other program refused\n";
    let done = TRIED.iter().map(|what| format!("{what} done\n")).collect::<String>(); // the last try turns the program into another one, which says nothing
    let version = of.sips.strip_prefix(b"sips-").and_then(|rest| rest.strip_suffix(b"\n")).is_some_and(|rest| !rest.is_empty() && rest.iter().all(u8::is_ascii_digit));
    of.named && version && of.gated == (Vec::new(), false) && of.inside == refused.as_bytes() && of.decoder == refused.as_bytes() && of.outside == done.as_bytes()
}

/// While a process waits in the decoder container, the system is asked by its number whether it
/// may ask for the video decoder's service, which it may, and for the clipboard's, which it must not.
pub fn decoder_named(folder: &Path) -> bool {
    let Some(run) = decoding(folder, What::Role("wait", &[])) else { return false };
    let Some((wait, go)) = pipe() else { return false };
    let Some(process) = run.start(Some(wait.as_raw_fd()), None, None) else { return false };
    drop(wait);
    let said = contain::inside(process, false) && contain::named_asked(process, &["com.apple.coremedia.videodecoder", "com.apple.pasteboard.1"]) == Some(vec![false, true]);
    drop(go);
    ended(process, Duration::from_secs(2));
    said
}

/// A new file of this user alone.
fn written(file: &Path, text: &[u8]) -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).is_ok_and(|mut file| file.write_all(text).is_ok())
}

/// The tries made, up to their answer. `dir` is the folder of the tries; `beside` runs while they do (the list is read then).
pub fn tried(dir: &Path, beside: impl FnOnce()) -> Option<Held> {
    let listen = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listen.local_addr().ok()?.port().to_string();
    let me = std::process::id().to_string();
    let folder = std::fs::canonicalize(dir).ok()?.join(format!("tries.{me}")); // the folder's real path, as the decoder container names it
    let apart = dir.join(format!("tries.free.{me}")); // the tries outside, in a folder of their own: what they make is never in the way of a try inside
    let made = [folder, apart];
    let got = tried_in(&made, &port, &me, beside);
    for one in &made {
        for file in ["here", "made", "out.png"] {
            let _ = std::fs::remove_file(one.join(file));
        }
        let _ = std::fs::remove_dir(one);
    }
    drop(listen);
    got
}

fn tried_in(made: &[PathBuf; 2], port: &str, me: &str, beside: impl FnOnce()) -> Option<Held> {
    for one in made {
        std::fs::create_dir(one).ok()?;
        if !written(&one.join("here"), b"a file of yours\n") {
            return None;
        }
    }
    let [folder, apart] = made;
    let words = [port, folder.to_str()?, me];
    let page = contain_alone(&crate::own::myself(), "", "tries", &words, &[])?;
    let all = [
        Run { command: page, kind: Some(&PAGE), given: Vec::new() }, // started as a page is started, limits and all
        decoding(folder, What::Role("tries", &words))?, // and as the system's decoder is
        decoding(folder, What::Program(SIPS, &["--version"]))?,
        decoding(folder, What::Role("gate", &[SIPS, "--version"]))?, // sent no byte, it never starts
    ];
    let own: Vec<String> = [crate::own::myself()].into_iter().chain(crate::own::words("tries", &[port, apart.to_str()?, me])).collect();
    let free = said_started(&Run { command: own, kind: None, given: Vec::new() }); // outside every container it needs no number, so it runs while a shell is measured
    let mut runs: Vec<Option<Started>> = all.iter().map(said_started).collect();
    runs.push(free);
    let named = decoder_named(folder); // asked while the tries run beside it
    beside();
    let mut said = said_read(10.0, runs).into_iter();
    let mut next = || said.next().unwrap_or_default();
    Some(Held { inside: next().0, decoder: next().0, sips: next().0, gated: next(), outside: next().0, named })
}

/// The proof, made at every start, that the containers hold. Unless it is true, nothing is started.
pub fn holds(dir: &Path, beside: impl FnOnce()) -> bool {
    tried(dir, beside).is_some_and(|of| held(&of))
}
