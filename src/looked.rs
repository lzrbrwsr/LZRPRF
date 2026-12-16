// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The look a test takes at the contained brain: how many internet sockets it holds. The
//! layer keeps every site's socket (carry.rs); the brain holds one end of a pair of sockets on this Mac for each, and
//! nothing that reaches the network. This reads that from outside the brain, from the system's table of processes, so
//! a brain that kept a site's socket would be seen whatever it said of itself.
//!
//! Only a test build holds it: the feature "looked", which the browser's test of a whole page turns on for the layer it
//! builds. The layer that ships is built without it, and that test reads the shipped program's bytes for the line this
//! module says.
//! SYNC: Cargo.toml (features) ; README.md

use std::os::raw::{c_int, c_void};
#[cfg(feature = "looked")]
use std::time::Duration;

/// The line the look says on standard error, followed by the most sockets it saw. The spine test reads it.
#[cfg(feature = "looked")]
pub const SAID: &str = "test brain internet sockets ";

// MEASURED(the values and offsets of <sys/proc_info.h> in this Mac's SDK; soi_family is socket_info's sixth field, after vinfo_stat (136 bytes), soi_so, soi_pcb, soi_type and
// soi_protocol, and socket_info starts after proc_fileinfo (24 bytes). The test in this file reads them back from a
// TCP socket and a pair of this process's own.)
const PROC_PIDLISTFDS: c_int = 1;
const PROC_PIDFDSOCKETINFO: c_int = 3;
const PROX_FDTYPE_SOCKET: u32 = 2;
const SOCKET_INFO: usize = 792;
const FAMILY: usize = 24 + 160;
const AF_INET: i32 = 2;
const AF_INET6: i32 = 30;

extern "C" {
    fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, size: c_int) -> c_int;
    fn proc_pidfdinfo(pid: c_int, fd: c_int, flavor: c_int, buffer: *mut c_void, size: c_int) -> c_int;
}

/// The sockets `process` holds now, each its descriptor and family; nothing when its table could not be read.
pub fn families(process: c_int) -> Option<Vec<(c_int, i32)>> {
    let word = |b: &[u8], at: usize| i32::from_ne_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let mut fds = vec![0u8; 16 * 1024];
    // SAFETY: the buffer is ours and its size is told; the call writes at most that many bytes.
    let got = unsafe { proc_pidinfo(process, PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), fds.len() as c_int) };
    if got <= 0 {
        return None;
    }
    let mut info = vec![0u8; SOCKET_INFO];
    Some(fds[..got as usize].chunks_exact(8).filter(|one| word(one, 4) as u32 == PROX_FDTYPE_SOCKET).filter_map(|one| {
        // SAFETY: as above, for one descriptor of the process's.
        let read = unsafe { proc_pidfdinfo(process, word(one, 0), PROC_PIDFDSOCKETINFO, info.as_mut_ptr().cast(), SOCKET_INFO as c_int) };
        (read as usize == SOCKET_INFO).then(|| (word(one, 0), word(&info, FAMILY)))
    }).collect())
}

/// How many internet sockets `process` holds now.
pub fn internet(process: c_int) -> Option<usize> {
    families(process).map(|all| all.into_iter().filter(|(_, family)| matches!(*family, AF_INET | AF_INET6)).count())
}

/// After a connection was handed to the brain: looks at it ten times in the next 300 ms, while its fetcher reads the
/// site, and says the most internet sockets it held, or that its table could not be read.
#[cfg(feature = "looked")]    // said by the layer of the feature "looked" alone
pub fn after_connect(brain: c_int) {
    let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
        let mut most = Some(0);
        for _ in 0..10 {
            most = most.zip(internet(brain)).map(|(was, now)| was.max(now));
            std::thread::sleep(Duration::from_millis(30));
        }
        match most {
            Some(most) => eprintln!("{SAID}{most}"),
            None => eprintln!("{SAID}unread"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd;

    extern "C" {
        fn getpid() -> c_int;
    }

    /// The offsets are right: a TCP socket of this process's own is read as an internet socket, a pair on this Mac as
    /// AF_UNIX. By descriptor, since the other tests of this process open sockets of their own meanwhile.
    #[test]
    fn the_look_reads_an_internet_socket_and_a_pair_of_this_processs_own() {
        // SAFETY: getpid takes nothing.
        let me = unsafe { getpid() };
        let (pair, _other) = std::os::unix::net::UnixStream::pair().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let six = std::net::TcpListener::bind("[::1]:0").ok();
        let all = families(me).expect("this process's own table is read");
        let of = |fd: c_int| all.iter().find(|(at, _)| *at == fd).map(|(_, family)| *family);
        assert_eq!(of(pair.as_raw_fd()), Some(1), "{all:?}");
        assert_eq!(of(listener.as_raw_fd()), Some(AF_INET), "{all:?}");
        if let Some(six) = six {
            assert_eq!(of(six.as_raw_fd()), Some(AF_INET6), "{all:?}");
        }
        assert!(internet(me).unwrap() >= 1);
    }
}
