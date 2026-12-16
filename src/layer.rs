// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The layer's side of the link: HELLO to the brain, then every ask of it, until either ends. What it started is ended
//! with it.
//!
//! A process is reaped under the same lock a signal is sent under, so a signal never reaches a number that was given to
//! another process meanwhile. START is taken on a thread of its own: putting a program into its container takes about
//! 25 ms, and no other ask waits for it.
//! SYNC: README.md ; src/roles.rs ; src/frame.rs
use crate::place::{self, Installing};
use crate::roles::{self, Refused, Run};
use crate::{carry, connect, contain, frame, profile, sys, terminal, windows};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const VERSION: &[u8] = b"1";
pub const START: u8 = 1;
pub const END: u8 = 2;
/// A shell's size: its handle, columns and rows. lzrprf sets it on the master it keeps.
pub const SIZE: u8 = 7;
pub const CONNECT: u8 = 3;
pub const FIND: u8 = 4;
pub const PLACE: u8 = 11;
pub const WINDOW: u8 = 12;
pub const AGAIN: u8 = 13;
pub const HOLDS: u8 = 16;
pub const PROFILE: u8 = 17;
/// A new request on a connection the layer carries: its number, then the most to carry down and up (two u64).
pub const ALLOW: u8 = 20;
/// What a connection carried: answered with up, up's most, down, down's most (four u64) and how many directions have
/// ended (one byte).
pub const CARRIED: u8 = 21;
/// The brain is done with a connection: the layer shuts the site's socket and forgets its number.
pub const CLOSED: u8 = 22;
/// A question to LZRGNT's model: its handle, with one end of a socket pair. lzrprf connects to the model's own port on
/// the loopback and carries the bytes; the brain never names a port.
pub const MODEL: u8 = 23;
pub const HELLO: u8 = 64;
pub const STARTED: u8 = 65;
pub const ENDED: u8 = 66;
pub const CONNECTED: u8 = 67;
pub const FOUND: u8 = 68;
pub const ANSWER: u8 = 69;
pub const REFUSED: u8 = 71;
/// LZRGNT's model answers: its handle and its port, which the brain uses as the model's name alone (it can reach no
/// port). Said once, when its health says ready and its own process holds its port.
pub const READY: u8 = 72;

/// One process the brain asked for, by its handle. The number is 0 until it is started.
struct One {
    role: &'static str,
    process: c_int,
}

#[derive(Default)]
struct Running {
    all: HashMap<u32, One>,
    last: u32,
    /// The run is over: what is being started is ended at once.
    over: bool,
}

pub struct Layer {
    link: UnixStream,
    sending: Mutex<()>,
    run: Run,
    brain: c_int,
    running: Mutex<Running>,
    fewer: Condvar,
    net: connect::Net,
    /// The connections to sites, each kept here with the bytes it carries: the brain knows one by its ask's number alone.
    carried: Mutex<HashMap<u32, Arc<carry::Carried>>>,
    /// What all of them carried together, against the window's most: a brain cannot pass it by opening more.
    window: Arc<carry::Window>,
    opened: AtomicU32,
    again: AtomicBool,
    /// An installer is being judged or runs: one at a time.
    placing: AtomicBool,
    /// Signature checks asked for and not answered: they wait for each other, so a few at most.
    judging: AtomicU32,
    installing: Mutex<Option<Installing>>,
    /// The shells started, each with lzrprf's end of its terminal: only lzrprf's terminal window writes there.
    shells: terminal::Shells,
    /// lzrprf's terminal window is open: one at a time, cleared when it closes.
    terminal: Arc<AtomicBool>,
    /// LZRGNT's models by handle: the process, its port, and whether it was found ready.
    models: Mutex<HashMap<u32, (c_int, u16, bool)>>,
}

/// Waits until the process has ended and leaves it to be reaped, so its number stays its own.
/// A login shell on a terminal lzrprf opens: lzrprf keeps its master, and a thread of its own copies what the shell
/// writes to `output`, the brain's pipe, until the shell's terminal closes. The brain is handed no end of the terminal,
/// so no byte of the brain's reaches the shell. Its process, or nothing.
fn shell_started(command: &[String], told: &[(&str, &str)], (cols, rows): (u32, u32), folders: &[String], output: Option<std::os::fd::OwnedFd>, kept: (u32, &terminal::Shells)) -> Option<c_int> {
    let output = std::fs::File::from(output?);
    let (master, name) = crate::pty::terminal::opened().ok()?;
    let master = std::fs::File::from(master);
    let modes = Arc::new(terminal::Modes::default());
    let writer = master.try_clone().ok()?;
    let folders: Vec<std::ffi::CString> = folders.iter().filter_map(|folder| std::ffi::CString::new(folder.as_str()).ok()).collect();
    let start = contain::Start { command, told, input: None, output: None, error: None, limits: None };
    let process = contain::start_after(&start, Some(&|three| crate::pty::terminal::pty_taken(&name, rows, cols, &folders, three)))?;
    let read = modes.clone();
    let copied = std::thread::Builder::new().stack_size(64 * 1024).spawn(move || {
        let (mut master, mut output, mut some) = (master, output, vec![0u8; 64 * 1024]);
        // Until the shell's terminal closes, or the brain's pipe. Its modes are read from what it writes, by lzrprf.
        while let Ok(got @ 1..) = std::io::Read::read(&mut master, &mut some) {
            read.seen(&some[..got]);
            if std::io::Write::write_all(&mut output, &some[..got]).is_err() {
                break;
            }
        }
    });
    if copied.is_err() {
        killed(process, 9);
    }
    kept.1.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(kept.0, (writer, modes));
    Some(process)
}

fn ended(process: c_int) {
    extern "C" {
        fn waitid(kind: c_int, which: u32, said: *mut c_void, options: c_int) -> c_int;
    }
    const BY_NUMBER: c_int = 1;
    const ENDED_AND_LEFT: c_int = 4 | if cfg!(target_os = "macos") { 0x20 } else { 0x0100_0000 };
    let mut said = [0u64; 16];    // siginfo_t: 104 bytes on macOS, 128 on Linux
    // SAFETY: the buffer is as large as siginfo_t and lives for the call.
    while unsafe { waitid(BY_NUMBER, process as u32, said.as_mut_ptr().cast(), ENDED_AND_LEFT) } != 0 && sys::last_error() == 4 {}
}

fn killed(process: c_int, signal: c_int) {
    if process != 0 && process != -1 {    // a group is a negative number, never 0 or -1 (every process)
        // SAFETY: a child of this process that is not reaped yet: the caller holds the lock reaping needs.
        unsafe { sys::kill(process, signal) };
    }
}

impl Layer {
    pub fn new(link: UnixStream, run: Run, brain: c_int) -> Layer {
        Layer { link, sending: Mutex::new(()), run, brain, running: Mutex::default(), fewer: Condvar::new(), net: connect::Net::default(), carried: Mutex::default(), window: Arc::default(), opened: AtomicU32::new(0), again: AtomicBool::new(false), placing: AtomicBool::new(false), judging: AtomicU32::new(0), installing: Mutex::new(None), shells: terminal::Shells::default(), terminal: Arc::new(AtomicBool::new(false)), models: Mutex::default() }
    }

    fn running(&self) -> MutexGuard<'_, Running> {
        self.running.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A frame to the brain. One that cannot be sent ends the run: the brain reads no more.
    pub fn say(&self, kind: u8, number: u32, fields: &[&[u8]], handed: &[BorrowedFd]) {
        let _alone = self.sending.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if frame::send(&self.link, kind, number, fields, handed).is_err() {
            let _ = self.link.shutdown(std::net::Shutdown::Both);
        }
    }

    fn refused(&self, number: u32, why: Refused) {
        self.say(REFUSED, number, &[&[why as u8]], &[]);
    }

    /// Every ask of the brain until its end of the link closes or sends something that is no ask; then all it started is
    /// ended and reaped. Why it ended, for the one who started the run.
    pub fn serve(self: &Arc<Layer>) -> std::io::Result<()> {
        let end = loop {
            match frame::receive(&self.link) {
                Ok(Some(asked)) => {
                    if !self.taken(asked) {
                        break Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "an ask that is none"));
                    }
                }
                Ok(None) => break Ok(()),
                Err(why) => break Err(why),
            }
        };
        let _ = self.link.shutdown(std::net::Shutdown::Both);
        let mut running = self.running();
        running.over = true;
        running.all.values().for_each(|one| killed(one.process, 9));
        let until = Instant::now() + Duration::from_secs(12);    // a start asks the system for 10 seconds at most
        while !running.all.is_empty() && Instant::now() < until {
            running = self.fewer.wait_timeout(running, Duration::from_millis(100)).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
        end
    }

    /// False for a frame that is no ask of the set: the run ends, and nothing is repaired.
    fn taken(self: &Arc<Layer>, mut asked: frame::Frame) -> bool {
        match (asked.kind, asked.fields.as_slice(), asked.handed.len()) {
            (START, [_, ..], 1..=3) => self.start(asked),
            (END, [handle, how], 0) => {
                let (Ok(handle), [how]) = (<[u8; 4]>::try_from(handle.as_slice()), how.as_slice()) else { return false };
                let signal = match how {
                    b't' => 15,
                    b'k' => 9,
                    b's' => sys::STOP,
                    b'c' => sys::CONTINUE,
                    b'h' => 1,    // a shell's group hung up, as a closed terminal does: shells alone
                    _ => return false,
                };
                let handle = u32::from_le_bytes(handle);
                if signal == 1 && !self.shells.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&handle) {
                    return { self.refused(asked.number, Refused::Value); true };
                }
                // A handle that is gone is no fault: its end and this ask can cross.
                if let Some(one) = self.running().all.get(&handle) {
                    // a shell leads its own session (pty_taken's setsid), so its group is its own number
                    killed(if signal == 1 { -one.process } else { one.process }, signal);
                }
            }
            (SIZE, [handle, cols, rows], 0) => {
                let Ok(handle) = <[u8; 4]>::try_from(handle.as_slice()) else { return false };
                let side = |value: &[u8]| std::str::from_utf8(value).ok().filter(|t| (1..=3).contains(&t.len()) && !t.starts_with('0') && t.bytes().all(|b| b.is_ascii_digit()))?.parse::<u16>().ok();
                let shells = self.shells.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                match (shells.get(&u32::from_le_bytes(handle)), side(cols), side(rows)) {
                    (Some((master, _)), Some(cols), Some(rows)) if crate::pty::terminal::resized(master, rows, cols) => self.say(ANSWER, asked.number, &[], &[]),
                    _ => self.refused(asked.number, Refused::Value),
                }
            }
            (FIND, [host], 0) => {
                let Some(host) = connect::plain(host) else { return false };
                self.apart(asked.number, move |layer, number| match layer.net.find(&layer.run, &host) {
                    Ok(places) => {
                        let said: Vec<Vec<u8>> = places.iter().map(|place| [if place.own { b"o" } else { b"p" }, place.text.as_bytes()].concat()).collect();
                        layer.say(FOUND, number, &said.iter().map(Vec::as_slice).collect::<Vec<_>>(), &[]);
                    }
                    Err(why) => layer.refused(number, why),
                });
            }
            (CONNECT, [host, port, millis, down, up, only @ ..], 1) => {
                let (Some(host), Ok(port), Ok(millis)) = (connect::plain(host), <[u8; 2]>::try_from(port.as_slice()), <[u8; 4]>::try_from(millis.as_slice())) else { return false };
                let (Ok(down), Ok(up)) = (<[u8; 8]>::try_from(down.as_slice()), <[u8; 8]>::try_from(up.as_slice())) else { return false };    // the first request's allowance
                let (down, up) = (u64::from_le_bytes(down), u64::from_le_bytes(up));
                let Some(only) = only.iter().map(|one| std::str::from_utf8(one).ok()?.parse().ok()).collect::<Option<Vec<std::net::IpAddr>>>() else { return false };
                let until = Instant::now() + Duration::from_millis(u32::from_le_bytes(millis).into());
                let Some(pair) = asked.handed.pop() else { return false };    // the end of the fetcher's pair: the layer carries the bytes itself
                self.apart(asked.number, move |layer, number| match layer.net.connect(&layer.run, &host, u16::from_le_bytes(port), &only, until) {
                    Ok((site, at)) => layer.connected(number, site, UnixStream::from(pair), (down, up), &at),
                    Err(why) => layer.refused(number, why),
                });
            }
            (ALLOW, [of, down, up], 0) => {
                let (Ok(of), Ok(down), Ok(up)) = (<[u8; 4]>::try_from(of.as_slice()), <[u8; 8]>::try_from(down.as_slice()), <[u8; 8]>::try_from(up.as_slice())) else { return false };
                match self.carried().get(&u32::from_le_bytes(of)) {
                    Some(one) => one.allow(u64::from_le_bytes(down), u64::from_le_bytes(up)),
                    None => return { self.refused(asked.number, Refused::Value); true },
                }
                self.say(ANSWER, asked.number, &[], &[]);
            }
            (CARRIED, [of], 0) => {
                let Ok(of) = <[u8; 4]>::try_from(of.as_slice()) else { return false };
                let Some((up, up_most, down, down_most, done)) = self.carried().get(&u32::from_le_bytes(of)).map(|one| one.carried()) else { return { self.refused(asked.number, Refused::Value); true } };
                self.say(ANSWER, asked.number, &[&up.to_le_bytes(), &up_most.to_le_bytes(), &down.to_le_bytes(), &down_most.to_le_bytes(), &[done]], &[]);
            }
            (CLOSED, [of], 0) => {
                let Ok(of) = <[u8; 4]>::try_from(of.as_slice()) else { return false };
                if let Some(one) = self.carried().remove(&u32::from_le_bytes(of)) {
                    one.close();
                }
            }
            (MODEL, [handle], 1) => {
                let Ok(handle) = <[u8; 4]>::try_from(handle.as_slice()) else { return false };
                let Some(pair) = asked.handed.pop() else { return false };
                let found = self.models.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&u32::from_le_bytes(handle)).copied();
                // Ready, and the port still its own process's: another program could take a port a model let go.
                let Some((_, port, true)) = found.filter(|&(process, port, _)| crate::model::listens_on(process, port)) else {
                    return { self.refused(asked.number, Refused::Value); true };
                };
                match crate::model::carried(port, UnixStream::from(pair)) {
                    true => self.say(ANSWER, asked.number, &[], &[]),
                    false => self.refused(asked.number, Refused::NotStarted),
                }
            }
            (WINDOW, [kind, a, b], 1) if kind == b"terminal" && a.is_empty() && b.is_empty() => self.terminal_window(asked),
            (WINDOW, [_, _, _], 0 | 1) => self.window(asked),
            (AGAIN, [], 0) => self.again.store(true, Ordering::Relaxed),    // done when the run has ended: the brain puts its things away first
            (PLACE, [_, _, _, _], 1) => self.place(asked),
            (HOLDS, [_, _, _], 0) => {
                let fields = asked.fields;
                self.judged(asked.number, move |layer, number| {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
                    layer.say(ANSWER, number, &[&[u8::from(place::holds(&layer.run, &fields[0], &fields[1], &fields[2], now))]], &[]);
                });
            }
            (PROFILE, [_, _, _], 0) => {
                let fields = asked.fields;
                self.judged(asked.number, move |layer, number| match profile::changed(&layer.run, &fields) {
                    Ok(said) => layer.say(ANSWER, number, &[&said], &[]),
                    Err(why) => layer.refused(number, why),
                });
            }
            _ => return false,
        }
        true
    }

    /// An ask that waits for a role or the user, on a thread of its own, at most eight at once.
    fn judged(self: &Arc<Layer>, number: u32, work: impl FnOnce(&Layer, u32) + Send + 'static) {
        if self.judging.fetch_add(1, Ordering::AcqRel) >= 8 {
            self.judging.fetch_sub(1, Ordering::AcqRel);
            return self.refused(number, Refused::TooMany);
        }
        let layer = self.clone();
        let begun = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || {
            work(&layer, number);
            layer.judging.fetch_sub(1, Ordering::AcqRel);
        });
        if begun.is_err() {
            self.judging.fetch_sub(1, Ordering::AcqRel);
            self.refused(number, Refused::NotStarted);
        }
    }

    /// An install, on a thread of its own, one at a time.
    fn alone(self: &Arc<Layer>, number: u32, work: impl FnOnce(&Layer, u32) + Send + 'static) {
        if self.placing.swap(true, Ordering::AcqRel) {
            return self.refused(number, Refused::TooMany);
        }
        let layer = self.clone();
        let begun = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || {
            work(&layer, number);
            layer.placing.store(false, Ordering::Release);
        });
        if begun.is_err() {
            self.placing.store(false, Ordering::Release);
            self.refused(number, Refused::NotStarted);
        }
    }

    /// The installer is not among what is ended with the run, and the brain's handle of it ends nothing: it runs to its own end.
    fn place(self: &Arc<Layer>, mut asked: frame::Frame) {
        let Some(installer) = asked.handed.pop() else { return };
        self.alone(asked.number, move |layer, number| {
            let mut begun = match place::begun(&layer.run, &asked.fields, installer.into()) {
                Ok(begun) => begun,
                Err(why) => return layer.refused(number, why),
            };
            let handle = {
                let mut running = layer.running();
                running.last = running.last.saturating_add(1);
                running.last
            };
            let (process, until) = (begun.process, begun.until);
            let theirs = begun.theirs.take();
            *layer.installing() = Some(begun);
            if let Some(theirs) = theirs {
                layer.say(STARTED, number, &[&handle.to_le_bytes(), &process.to_le_bytes()], &[theirs.as_fd()]);
            }
            let status = place::waited(process, until);
            layer.say(ENDED, 0, &[&handle.to_le_bytes(), &status.to_le_bytes()], &[]);
            layer.installing().take();
        });
    }

    fn installing(&self) -> MutexGuard<'_, Option<Installing>> {
        self.installing.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The installer that was started and may still run, once the run is over: its lines are this process's to read then.
    pub fn left(&self) -> Option<Installing> {
        let until = Instant::now() + Duration::from_secs(1);
        while self.placing.load(Ordering::Acquire) && self.installing().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));    // one being started as the run ended
        }
        self.installing().take()
    }

    fn carried(&self) -> MutexGuard<'_, HashMap<u32, Arc<carry::Carried>>> {
        self.carried.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The connection to a site, kept here: its bytes are carried between it and `pair`, the end of the fetcher's pair
    /// the brain sent. The brain is told the number reached and is handed nothing.
    fn connected(&self, number: u32, site: TcpStream, pair: UnixStream, (down, up): (u64, u64), at: &str) {
        {
            let mut carried = self.carried();
            carried.retain(|_, one| !one.ended());
            if carried.len() >= connect::MOST {
                drop(carried);
                return self.refused(number, Refused::TooMany);
            }
            let Ok(one) = carry::joined(pair, site, down, up, &self.window) else {
                drop(carried);
                return self.refused(number, Refused::NotReached);
            };
            carried.insert(number, one);
        }
        // The plant of the whole-page test's red (feature "socket-handed", never built but by hand): the site's socket handed over
        // as the layer did before it kept them, so the look below is seen to find one.
        #[cfg(feature = "socket-handed")]
        let site = self.carried().get(&number).and_then(|one| one.site.try_clone().ok());
        #[cfg(feature = "socket-handed")]
        let handed: Vec<std::os::fd::BorrowedFd> = site.iter().map(std::os::fd::AsFd::as_fd).collect();
        #[cfg(not(feature = "socket-handed"))]
        let handed = [];
        self.say(CONNECTED, number, &[at.as_bytes()], &handed);
        #[cfg(all(target_os = "macos", feature = "looked"))]
        if self.run.trying {
            crate::looked::after_connect(self.brain);    // the whole-page test's look at the brain: no internet socket
        }
    }

    /// An ask that waits for the network, on a thread of its own.
    fn apart(self: &Arc<Layer>, number: u32, work: impl FnOnce(&Layer, u32) + Send + 'static) {
        let Some(busy) = self.net.busy() else { return self.refused(number, Refused::TooMany) };
        let layer = self.clone();
        let begun = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || {
            work(&layer, number);
            drop(busy);
        });
        if begun.is_err() {
            self.refused(number, Refused::NotStarted);
        }
    }

    /// Asks of one link are taken one after another, so the count is right without a lock.
    fn window(&self, asked: frame::Frame) {
        if self.opened.load(Ordering::Relaxed) >= windows::MOST {
            return self.refused(asked.number, Refused::TooMany);
        }
        match windows::opened(&self.run, &asked.fields, &asked.handed) {
            Ok(()) => {
                self.opened.fetch_add(1, Ordering::Relaxed);
                self.say(ANSWER, asked.number, &[&[1]], &[]);
            }
            Err(why) => self.refused(asked.number, why),
        }
    }

    /// lzrprf's terminal window, for the drawing program at the end of the socket it handed: one for each program.
    fn terminal_window(&self, mut asked: frame::Frame) {
        let Some(socket) = asked.handed.pop() else { return self.refused(asked.number, Refused::Value) };
        if self.terminal.swap(true, Ordering::Relaxed) {
            return self.refused(asked.number, Refused::TooMany);
        }
        let drawer = UnixStream::from(socket);
        if terminal::window_kept(self.shells.clone(), drawer, self.terminal.clone()) {
            self.say(ANSWER, asked.number, &[&[1]], &[]);
        } else {
            self.terminal.store(false, Ordering::Relaxed);
            self.refused(asked.number, Refused::NotStarted);
        }
    }

    /// The words that start the application again, when the brain asked for that and there are any.
    pub fn again(&self) -> Option<Vec<String>> {
        self.again.load(Ordering::Relaxed).then(|| windows::again_words(&self.run))?
    }

    fn start(self: &Arc<Layer>, asked: frame::Frame) {
        let ready = match roles::ready(&self.run, self.brain, &asked.fields) {
            Ok(ready) => ready,
            Err(why) => return self.refused(asked.number, why),
        };
        let handle = {
            let mut running = self.running();
            if running.all.values().filter(|one| one.role == ready.role).count() >= roles::most(ready.role) || running.last == u32::MAX {
                drop(running);
                if let Some(model) = &ready.model {
                    crate::model::removed(model);
                }
                return self.refused(asked.number, Refused::TooMany);
            }
            running.last += 1;
            let handle = running.last;
            running.all.insert(handle, One { role: ready.role, process: 0 });
            handle
        };
        let layer = self.clone();
        let number = asked.number;
        let model = ready.model.clone();
        let begun = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || layer.kept(handle, number, ready, asked.handed));
        if begun.is_err() {
            self.running().all.remove(&handle);
            if let Some(model) = &model {
                crate::model::removed(model);    // the thread did not take the role (kept removes it otherwise)
            }
            self.refused(number, Refused::NotStarted);
        }
    }

    /// A model, asked for its health until it is ready or the time a model is given to be ready has passed: READY once
    /// its own process holds its port; a model that answered ready on a port it does not hold is ended, and nothing asks it.
    fn model_watched(&self, handle: u32, process: c_int, port: u16) {
        let until = Instant::now() + crate::model::READY_WITHIN;
        while Instant::now() < until && self.models.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&handle) {
            match crate::model::health(port).as_deref() {
                Some("ready") if crate::model::listens_on(process, port) => {
                    if let Some(found) = self.models.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_mut(&handle) {
                        found.2 = true;
                    }
                    return self.say(READY, 0, &[&handle.to_le_bytes(), &port.to_le_bytes()], &[]);
                }
                Some("ready") | Some("failed") => break,
                _ => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        if self.models.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&handle) {
            killed(process, 9);
        }
    }

    /// One process from its start to its end.
    fn kept(self: &Arc<Layer>, handle: u32, number: u32, ready: roles::Ready, handed: Vec<std::os::fd::OwnedFd>) {
        // A model is handed nothing of the brain's: it answers on its port alone, through lzrprf.
        let mut handed = if ready.model.is_some() { Vec::new() } else { handed };
        // The person's yes in lzrprf's own dialog, and lzrprf's own record, before anything is started (launchd.rs).
        if let Some(before) = &ready.before {
            let refused = match before.ask.as_ref().map(|(question, button)| (self.run.ask)(question, button)) {
                None | Some(Some(true)) => (!crate::launchd::done(before)).then_some(Refused::NotStarted),
                Some(Some(false)) => Some(Refused::No),
                Some(None) => Some(Refused::TooMany),    // another question is open
            };
            // A file lzrprf opens itself is the program's input, in place of the brain's (look.rs `opened`).
            let refused = refused.or_else(|| match before.input.as_deref().map(crate::look::opened) {
                None => None,
                Some(None) => Some(Refused::NotStarted),
                Some(Some(file)) if handed.is_empty() => {
                    handed.push(file.into());
                    None
                }
                Some(Some(file)) => {
                    handed[0] = file.into();
                    None
                }
            });
            if let Some(why) = refused {
                self.running().all.remove(&handle);
                self.fewer.notify_all();
                return self.refused(number, why);
            }
        }
        let told: Vec<(&str, &str)> = ready.told.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        let of = |at: usize| handed.get(at).map(AsRawFd::as_raw_fd);
        let process = match &ready.terminal {
            None => {
                let start = contain::Start { command: &ready.command, told: &told, input: of(0), output: of(1), error: of(2), limits: Some(ready.limits) };
                // A drawing program starts in the folder "/": its step, written where it is given, only calls the system.
                let process = if roles::rooted(ready.role) {
                    contain::start_after(&start, Some(&|_| crate::pty::terminal::rooted()))
                } else {
                    contain::start_after(&start, None)
                };
                drop(handed);
                process
            }
            Some((cols, rows, folders)) => shell_started(&ready.command, &told, (*cols, *rows), folders, handed.into_iter().next(), (handle, &self.shells)),
        };
        let Some(process) = process else {
            self.running().all.remove(&handle);
            self.fewer.notify_all();
            if let Some(model) = &ready.model {
                crate::model::removed(model);
            }
            return self.refused(number, Refused::NotStarted);
        };
        {
            let mut running = self.running();
            if let Some(one) = running.all.get_mut(&handle) {
                one.process = process;
            }
            if running.over {
                killed(process, 9);
            }
        }
        // The program waits for the brain's first word, and the brain has no handle of it before the system answered.
        // A shell is yours and runs as you, as in Terminal: it is in no container, and its terminal is lzrprf's.
        // launchctl acts for the person, and the look reads for it, with every word lzrprf's (launchd.rs, look.rs):
        // outside a container, as a shell is.
        let contained = ready.terminal.is_some() || matches!(ready.role, "launchd" | "look") || contain::inside(process, false);
        if contained {
            self.say(STARTED, number, &[&handle.to_le_bytes(), &process.to_le_bytes()], &[]);
            if let Some(model) = &ready.model {
                self.models.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(handle, (process, model.port, false));
                let (layer, port) = (self.clone(), model.port);
                let watched = std::thread::Builder::new().stack_size(64 * 1024).spawn(move || layer.model_watched(handle, process, port));
                if watched.is_err() {
                    killed(process, 9);
                }
            }
        } else {
            killed(process, 9);
        }
        ended(process);
        let mut status = 0;
        {
            let mut running = self.running();
            // SAFETY: this process's own child, ended and not reaped yet; the status is this function's own.
            while unsafe { sys::waitpid(process, &mut status, 0) } < 0 && sys::last_error() == 4 {}
            running.all.remove(&handle);
        }
        self.shells.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&handle);
        if let Some(model) = &ready.model {
            self.models.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&handle);
            crate::model::removed(model);
        }
        self.fewer.notify_all();
        if contained {
            self.say(ENDED, 0, &[&handle.to_le_bytes(), &status.to_le_bytes()], &[]);
        } else {
            self.refused(number, Refused::NotContained);
        }
    }
}
