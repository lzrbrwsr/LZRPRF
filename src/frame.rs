// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The frame between the layer and the brain: one message, whole and checked, with up to three descriptors.
//!
//!     length u32 (of what follows) | kind u8 | number u32 | fields, each: length u16, bytes     (little end first)
//!
//! The descriptors go with the frame's first bytes (SCM_RIGHTS). The head of nine bytes is received alone, and the
//! smallest frame is nine bytes, so one frame's read never takes a byte or a descriptor of the next. Anything that is not
//! a frame is an error, and the caller ends the run: there is no repair and no skipping on.
//! Two threads that send on one socket hold a lock of their own around `send`.
//! SYNC: README.md ("The frame")

use crate::sys;
use std::ffi::{c_int, c_void};
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

/// The most bytes after the length: a page's start with its variables is the largest, and stays well under it.
pub const MOST: usize = 16_384;
/// The most descriptors with one frame: an input, an output and an error.
pub const HANDED: usize = 3;
/// The most fields of one frame: a start's role, its words and its values.
pub const FIELDS: usize = 64;
const HEAD: usize = 9;

#[derive(Debug)]
pub struct Frame {
    pub kind: u8,
    pub number: u32,
    pub fields: Vec<Vec<u8>>,
    pub handed: Vec<OwnedFd>,
}

#[repr(C)]
struct IoVec {
    base: *mut c_void,
    length: usize,
}

#[cfg(target_os = "macos")]
type Count = c_int;
#[cfg(target_os = "macos")]
type Room = u32;
#[cfg(not(target_os = "macos"))]
type Count = usize;
#[cfg(not(target_os = "macos"))]
type Room = usize;

/// struct msghdr of the two systems.
#[repr(C)]
struct Message {
    name: *mut c_void,
    name_length: u32,
    io: *mut IoVec,
    io_count: Count,
    control: *mut c_void,
    control_length: Room,
    flags: c_int,
}

/// struct cmsghdr: its length (4 bytes on macOS, 8 on Linux), the level and the type; then the descriptors.
const CONTROL: usize = if cfg!(target_os = "macos") { 12 } else { 16 };
const SOCKET_LEVEL: i32 = if cfg!(target_os = "macos") { 0xffff } else { 1 };
const RIGHTS: i32 = 1;
/// MSG_CTRUNC: more control data came than there was room for.
const CUT: c_int = if cfg!(target_os = "macos") { 0x20 } else { 0x8 };
/// MSG_CMSG_CLOEXEC, which macOS has not: there the mark is set just after, and every start closes what it is not given.
const ARRIVING: c_int = if cfg!(target_os = "macos") { 0 } else { 0x4000_0000 };
/// Room for eight descriptors, so one too many is seen and closed here rather than cut by the system.
const SPACE: usize = 48;

/// The control bytes, aligned as cmsghdr asks.
#[repr(C, align(8))]
struct Control([u8; SPACE]);

fn wrong(what: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

/// The frame's bytes, or why there is none.
fn written(kind: u8, number: u32, fields: &[&[u8]]) -> Result<Vec<u8>> {
    let length = HEAD - 4 + fields.iter().map(|field| 2 + field.len()).sum::<usize>();
    if fields.len() > FIELDS || length > MOST || fields.iter().any(|field| field.len() > usize::from(u16::MAX)) {
        return Err(wrong("a frame larger than one may be"));
    }
    let mut all = Vec::with_capacity(4 + length);
    all.extend_from_slice(&(length as u32).to_le_bytes());
    all.push(kind);
    all.extend_from_slice(&number.to_le_bytes());
    for field in fields {
        all.extend_from_slice(&(field.len() as u16).to_le_bytes());
        all.extend_from_slice(field);
    }
    Ok(all)
}

/// Sends one frame whole, with `handed` at its first byte. The sender keeps its own copies, and closes none before
/// the other end has answered: macOS ends a socket that is only in flight (frame_tests.rs).
pub fn send(link: &UnixStream, kind: u8, number: u32, fields: &[&[u8]], handed: &[BorrowedFd]) -> Result<()> {
    if handed.len() > HANDED {
        return Err(wrong("more descriptors than a frame may carry"));
    }
    let mut all = written(kind, number, fields)?;
    let mut io = IoVec { base: all.as_mut_ptr().cast(), length: all.len() };
    let mut control = Control([0; SPACE]);
    let mut message = Message { name: std::ptr::null_mut(), name_length: 0, io: &mut io, io_count: 1, control: std::ptr::null_mut(), control_length: 0, flags: 0 };
    if !handed.is_empty() {
        let length = CONTROL + 4 * handed.len();
        let room = &mut control.0;
        room[..4].copy_from_slice(&(length as u32).to_ne_bytes());    // Linux's eight bytes: both our systems there are little-endian, and the rest is zero
        room[CONTROL - 8..CONTROL - 4].copy_from_slice(&SOCKET_LEVEL.to_ne_bytes());
        room[CONTROL - 4..CONTROL].copy_from_slice(&RIGHTS.to_ne_bytes());
        for (at, one) in handed.iter().enumerate() {
            room[CONTROL + 4 * at..CONTROL + 4 * at + 4].copy_from_slice(&one.as_raw_fd().to_ne_bytes());
        }
        message.control = room.as_mut_ptr().cast();
        message.control_length = (if cfg!(target_os = "macos") { length } else { (length + 7) & !7 }) as Room;
    }
    loop {
        // SAFETY: every pointer in `message` points into this call's own values, alive for the call.
        let sent = unsafe { sys::sendmsg(link.as_raw_fd(), (&message as *const Message).cast(), 0) };
        if sent > 0 {
            return (&*link).write_all(&all[sent as usize..]);    // the descriptors went with the first byte
        }
        let why = Error::last_os_error();
        if sent == 0 || why.kind() != ErrorKind::Interrupted {
            return Err(why);
        }
    }
}

/// The descriptors in the control bytes the system gave, each owned (and so closed when the frame is refused) and marked
/// close-on-exec.
fn taken(control: &Control, length: usize) -> Result<Vec<OwnedFd>> {
    let room = &control.0[..length.min(SPACE)];
    if room.is_empty() {
        return Ok(Vec::new());
    }
    if room.len() < CONTROL {
        return Err(wrong("control data that is no head"));
    }
    let said = u32::from_ne_bytes(room[..4].try_into().unwrap()) as usize;
    let word = |at: usize| i32::from_ne_bytes(room[at..at + 4].try_into().unwrap());
    if word(CONTROL - 8) != SOCKET_LEVEL || word(CONTROL - 4) != RIGHTS {
        return Err(wrong("control data that is no descriptor"));
    }
    let all: Vec<OwnedFd> = (CONTROL..said.min(room.len()).saturating_sub(3)).step_by(4).map(|at| {
        let one: RawFd = word(at);
        // SAFETY: a descriptor the system just gave this process, owned by no one else. F_SETFD (2), FD_CLOEXEC (1).
        unsafe {
            sys::fcntl(one, 2, 1);
            OwnedFd::from_raw_fd(one)
        }
    }).collect();
    Ok(all)
}

/// The next frame; nothing when the other end closed between two frames. Any error ends the run.
pub fn receive(link: &UnixStream) -> Result<Option<Frame>> {
    let mut head = [0u8; HEAD];
    let mut control = Control([0; SPACE]);
    crate::started::comes(link.as_raw_fd());    // waited for without the lock below: a start by std waits for that one, and this end alone reads the link
    let (got, handed) = {
        let _made = sys::opening();    // no program std starts sees a descriptor before its mark
        let mut io = IoVec { base: head.as_mut_ptr().cast(), length: HEAD };
        let mut message = Message { name: std::ptr::null_mut(), name_length: 0, io: &mut io, io_count: 1, control: control.0.as_mut_ptr().cast(), control_length: SPACE as Room, flags: 0 };
        let got = loop {
            // SAFETY: as in send.
            let got = unsafe { sys::recvmsg(link.as_raw_fd(), (&mut message as *mut Message).cast(), ARRIVING) };
            if got >= 0 {
                break got as usize;
            }
            let why = Error::last_os_error();
            if why.kind() != ErrorKind::Interrupted {
                return Err(why);
            }
        };
        let handed = taken(&control, message.control_length as usize)?;
        if message.flags & CUT != 0 {
            return Err(wrong("descriptors cut short"));
        }
        (got, handed)
    };
    if got == 0 {
        return if handed.is_empty() { Ok(None) } else { Err(wrong("descriptors without a frame")) };
    }
    if handed.len() > HANDED {
        return Err(wrong("more descriptors than a frame may carry"));
    }
    (&*link).read_exact(&mut head[got..])?;    // descriptors with a later byte are closed by the system, as read takes none
    let length = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
    if !(HEAD - 4..=MOST).contains(&length) {
        return Err(wrong("a frame of a length none has"));
    }
    let mut rest = vec![0u8; length - (HEAD - 4)];
    (&*link).read_exact(&mut rest)?;
    let (mut fields, mut left) = (Vec::new(), &rest[..]);
    while !left.is_empty() {
        let (size, after) = left.split_first_chunk::<2>().ok_or_else(|| wrong("a field cut short"))?;
        let size = usize::from(u16::from_le_bytes(*size));
        if size > after.len() || fields.len() == FIELDS {
            return Err(wrong("a field longer than its frame, or one too many"));
        }
        fields.push(after[..size].to_vec());
        left = &after[size..];
    }
    Ok(Some(Frame { kind: head[4], number: u32::from_le_bytes(head[5..9].try_into().unwrap()), fields, handed }))
}
