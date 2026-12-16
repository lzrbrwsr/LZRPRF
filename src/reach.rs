// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The one connection to the site, made by lzrprf: to an address that was just checked and written
//! down (lookup.rs), never to the name again: each address in
//! the order the lookup gave, each tried for what is left of the request's time and never more than ten
//! seconds, and the first that answers is the connection.
//!
//! What the caller has done first: a Tor window connects to nothing but Tor.
//! SYNC: src/lookup.rs

use crate::lookup::Place;
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// The most one address is tried.
pub const ONE_TRY: Duration = Duration::from_secs(10);

/// The connection and the number it reached, or nothing when no address answered before `until`. `host` is the name the
/// places are of: the contained brain asks the layer for it, which finds and judges the addresses itself.
pub fn reach(host: &str, places: &[Place], until: Instant) -> Option<(TcpStream, String)> {
    if let Some(answer) = crate::child::reached(host, places, until) {
        return answer;
    }
    for place in places.iter().filter(|place| !place.address.ip().is_unspecified()) {    // NOWHERE is never connected to
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        // connect_timeout is three steps in one: a socket without blocking, connect, and a
        // wait for it to be writable with SO_ERROR read after.
        if let Ok(site) = TcpStream::connect_timeout(&place.address, left.min(ONE_TRY)) {
            return Some((site, place.text.clone()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{SocketAddr, TcpListener};

    fn place(address: SocketAddr) -> Place {
        Place { address, text: address.ip().to_string(), own: true }
    }

    /// A port nothing listens on: one a listener had a moment ago.
    fn closed() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    }

    #[test]
    fn the_first_address_that_answers_is_the_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        let (site, text) = reach("a.test", &[place(closed()), place(open)], Instant::now() + Duration::from_secs(5)).expect("the second answers");
        assert_eq!(text, "127.0.0.1");
        assert_eq!(site.peer_addr().unwrap(), open);
        let (came, _) = listener.accept().unwrap();
        assert_eq!(came.peer_addr().unwrap(), site.local_addr().unwrap(), "the connection reached is the one returned");
    }

    #[test]
    fn nothing_when_no_address_answers_or_the_time_is_over() {
        assert!(reach("a.test", &[place(closed()), place(closed())], Instant::now() + Duration::from_secs(5)).is_none());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(reach("a.test", &[place(listener.local_addr().unwrap())], Instant::now()).is_none(), "no time left: nothing is tried");
        assert!(reach("a.test", &[], Instant::now() + Duration::from_secs(5)).is_none());
    }
}
