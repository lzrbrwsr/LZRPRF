// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The bytes of a site's connection, carried between the site's socket and one end of a pair of sockets whose other end
//! the fetcher holds, and counted against an allowance each way. The layer keeps the site's socket: the brain is handed neither it nor these
//! bytes' road.
//! SYNC: layer.rs (CONNECT, ALLOW, CARRIED, CLOSED) ; README.md ("lzrprf keeps every site's socket")
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

/// The most one request may carry from a site, whatever the brain asks: the contained side sets no cap of the
/// layer's. The largest file fetched is about 22 GB (contain.rs, the download limits); 64 GiB holds it with room.
pub const DOWN_MOST: u64 = 64 << 30;
/// The most one request may send to a site: its words and a body, the largest a form or an upload sends; 4 GiB.
pub const UP_MOST: u64 = 4 << 30;
/// DECLARED(the most a window's connections may carry from sites, all of them together: a request's most, the largest
/// download, four times over, so a window that fetches a model and browses on is never stopped by it; past it the brain
/// could only be filling the disk or the line, opening one request after another under its own allowance each)
pub const WINDOW_DOWN_MOST: u64 = 4 * DOWN_MOST;
/// DECLARED(the most a window's connections may send to sites, all of them together: a request's most, the largest upload,
/// four times over. A brain that sends out more than that, request by request, is sending what no page needs to)
pub const WINDOW_UP_MOST: u64 = 4 * UP_MOST;

/// What all the connections of one window carried, each way, against the window's own most. Each request counts against
/// its allowance and against this; the first it passes closes the connection.
pub struct Window {
    down: AtomicU64,
    up: AtomicU64,
    down_most: u64,
    up_most: u64,
    /// The line saying the window's most was reached is written once.
    said: AtomicU8,
}

impl Default for Window {
    fn default() -> Window {
        Window::most(WINDOW_DOWN_MOST, WINDOW_UP_MOST)
    }
}

impl Window {
    /// A window's counts under these mosts, never above the layer's own.
    pub fn most(down_most: u64, up_most: u64) -> Window {
        Window { down: AtomicU64::new(0), up: AtomicU64::new(0), down_most: down_most.min(WINDOW_DOWN_MOST), up_most: up_most.min(WINDOW_UP_MOST), said: AtomicU8::new(0) }
    }
}

/// One connection to a site as the layer holds it: the socket, and what was carried each way against its allowance.
pub struct Carried {
    pub(crate) site: TcpStream,
    down: AtomicU64,
    up: AtomicU64,
    down_most: AtomicU64,
    up_most: AtomicU64,
    /// How many of its two directions have ended: at two the connection is closed.
    done: AtomicU8,
    window: Arc<Window>,
}

impl Carried {
    /// A new request on this connection: both counts begin again, under these allowances.
    pub fn allow(&self, down_most: u64, up_most: u64) {
        self.down.store(0, Ordering::SeqCst);
        self.up.store(0, Ordering::SeqCst);
        self.down_most.store(down_most.min(DOWN_MOST), Ordering::SeqCst);
        self.up_most.store(up_most.min(UP_MOST), Ordering::SeqCst);
    }

    pub fn close(&self) {
        let _ = self.site.shutdown(Shutdown::Both);
    }

    /// The bytes sent to the site and their allowance, the bytes that came from it and their allowance, and how many
    /// directions have ended.
    pub fn carried(&self) -> (u64, u64, u64, u64, u8) {
        (self.up.load(Ordering::SeqCst), self.up_most.load(Ordering::SeqCst), self.down.load(Ordering::SeqCst), self.down_most.load(Ordering::SeqCst), self.done.load(Ordering::SeqCst))
    }

    pub fn ended(&self) -> bool {
        self.done.load(Ordering::SeqCst) >= 2
    }
}

/// The bytes carried both ways between `ours`, the pair's end, and the site, and counted against the allowance of the
/// first request, which comes with the connect: a site may speak the moment it is reached. The bytes count against the
/// window's total too.
pub fn joined(ours: UnixStream, site: TcpStream, down_most: u64, up_most: u64, window: &Arc<Window>) -> std::io::Result<Arc<Carried>> {
    site.set_nonblocking(false)?;    // a thread waits on each side
    ours.set_nonblocking(false)?;    // the pair's end comes from the brain, whose word on how it reads is not taken: a read that would
                                     // not wait ends its direction at once, and the site's socket with it (seen as 14 of 200 lost)
    let carried = Arc::new(Carried { site, down: AtomicU64::new(0), up: AtomicU64::new(0), down_most: AtomicU64::new(down_most.min(DOWN_MOST)), up_most: AtomicU64::new(up_most.min(UP_MOST)), done: AtomicU8::new(0), window: Arc::clone(window) });
    let ours = Arc::new(ours);    // one number for both threads: the last of them to end closes it. The site's is the connection's
    for down in [true, false] {
        let (closing, own) = (&carried, &ours);
        let (carried, ours) = (Arc::clone(&carried), Arc::clone(&ours));
        std::thread::Builder::new().stack_size(256 * 1024).spawn(move || if down { carry(&carried.site, &*ours, &carried, true, &ours) } else { carry(&*ours, &carried.site, &carried, false, &ours) }).inspect_err(|_| {
            closing.close();    // the other thread is woken
            let _ = own.shutdown(Shutdown::Both);
        })?;
    }
    Ok(carried)
}

/// Carries bytes from `from` to `to`, counting them against the request's allowance and the window's most; past either,
/// both are closed.
fn carry(mut from: impl Read, mut to: impl Write, carried: &Carried, down: bool, ours: &UnixStream) {
    let mut buffer = vec![0u8; 65536];
    let (count, most) = if down { (&carried.down, &carried.down_most) } else { (&carried.up, &carried.up_most) };
    let window = &carried.window;
    let (total, total_most) = if down { (&window.down, window.down_most) } else { (&window.up, window.up_most) };
    loop {
        let n = match from.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        let past_window = total.fetch_add(n as u64, Ordering::SeqCst) + n as u64 > total_most;
        if past_window && window.said.swap(1, Ordering::SeqCst) == 0 {
            eprintln!("{} WARN [lzrbrwsr layer] intention=carry a site's bytes {} action=count them against the window's most of {total_most} bytes observed=the most is reached; this connection is closed, and so is every one that carries a byte more in this window", crate::stamp::utc_now(), if down { "from it" } else { "to it" });
        }
        if past_window || count.fetch_add(n as u64, Ordering::SeqCst) + n as u64 > most.load(Ordering::SeqCst) {
            carried.close();    // nothing past the allowance is passed on
            let _ = ours.shutdown(Shutdown::Both);
            carried.done.fetch_add(1, Ordering::SeqCst);
            return;
        }
        if to.write_all(&buffer[..n]).is_err() {
            break;
        }
    }
    if down {
        let _ = ours.shutdown(Shutdown::Write);    // the site closed, and all it sent is passed on: the fetcher reads its end
    } else {
        carried.close();    // the fetcher closed its connection: the site's is closed with it
    }
    carried.done.fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod window_tests {
    use super::{joined, Window, UP_MOST};
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;

    /// Two connections of one window, each well within its own allowance: the second passes the window's most, and is
    /// closed both ways with nothing of it passed on, while the first carried all it sent.
    #[test]
    fn a_window_s_connections_together_stop_at_its_most() {
        let window = Arc::new(Window::most(1 << 20, 10));
        let sites = TcpListener::bind("127.0.0.1:0").unwrap();
        let reach = || {
            let site = TcpStream::connect(sites.local_addr().unwrap()).unwrap();
            let (at_site, _) = sites.accept().unwrap();
            let (ours, theirs) = crate::sys::pair().unwrap();
            let carried = joined(theirs, site, 1 << 20, UP_MOST, &window).unwrap();
            (ours, at_site, carried)
        };
        let (mut first, mut first_site, _first) = reach();
        first.write_all(b"six by").unwrap();
        let mut got = [0; 6];
        first_site.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"six by");

        let (mut second, mut second_site, second_carried) = reach();
        let wait = Some(std::time::Duration::from_secs(2));    // a connection the window failed to close is a red, not a hang
        second_site.set_read_timeout(wait).unwrap();
        second.set_read_timeout(wait).unwrap();
        second.write_all(b"six by").unwrap();
        let mut passed = Vec::new();
        let _ = second_site.read_to_end(&mut passed);
        assert_eq!(passed.len(), 0, "nothing past the window's most reaches the site");
        let mut back = Vec::new();
        let _ = second.read_to_end(&mut back);    // the end comes: the connection is closed
        assert_eq!(window.up.load(std::sync::atomic::Ordering::SeqCst), 12);
        let mut waited = 0;
        while !second_carried.ended() && waited < 200 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            waited += 1;
        }
        assert!(second_carried.ended(), "both directions of the second connection ended");
    }

    /// The window's most is never above the layer's own, whatever is asked.
    #[test]
    fn a_window_s_most_is_capped() {
        let window = Window::most(u64::MAX, u64::MAX);
        assert_eq!((window.down_most, window.up_most), (super::WINDOW_DOWN_MOST, super::WINDOW_UP_MOST));
    }
}
