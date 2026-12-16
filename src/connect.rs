// VISIBILITY: LZRPRF-OPEN-SOURCE
//! FIND and CONNECT: the layer finds a name itself, judges every address itself, and connects to public ones alone. No
//! container rule can say "public addresses only", so this is where that promise is kept.
//!
//! An address is judged again when it is connected to: a way can have changed since it was found. The brain may narrow a
//! CONNECT to some of the addresses found for that name, and add none.
//! SYNC: README.md (CONNECT, FIND) ; src/lookup.rs ; src/reach.rs
use crate::lookup::{self, Place};
use crate::roles::{Refused, Run};
use std::collections::HashMap;
use std::net::{IpAddr, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many finds and connections may be under way at once.
pub const MOST: usize = 64;
/// How long the addresses found for a name may be connected to: longer than the longest request that names them.
const STANDS: Duration = Duration::from_secs(600);
const NAMES: usize = 256;
const ADDRESSES: usize = 64;
const PORT: u16 = 443;

#[derive(Default)]
pub struct Net {
    found: Mutex<HashMap<String, (Instant, Vec<IpAddr>)>>,
    busy: Arc<AtomicUsize>,
}

/// One ask under way; it is over when this is dropped.
pub struct Busy(Arc<AtomicUsize>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A name or a number as a lookup takes it, and nothing else.
pub fn plain(host: &[u8]) -> Option<String> {
    let host = std::str::from_utf8(host).ok().filter(|host| (1..=253).contains(&host.len()))?;
    (host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_')) || host.parse::<IpAddr>().is_ok()).then(|| host.to_string())
}

impl Net {
    pub fn busy(&self) -> Option<Busy> {
        let one = Busy(self.busy.clone());
        (self.busy.fetch_add(1, Ordering::Relaxed) < MOST).then_some(one)
    }

    pub fn find(&self, run: &Run, host: &str) -> Result<Vec<Place>, Refused> {
        if run.kind == "tor" {
            return Err(Refused::Tor);
        }
        let places = lookup::looked_up(host).map_err(|why| if why == lookup::NO_WAY { Refused::NoWay } else { Refused::NoHost })?;
        let mut found = self.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if found.len() >= NAMES && !found.contains_key(host) {
            found.clear();
        }
        // A name that gives other addresses each time keeps those a request under way was told.
        let (when, all) = found.entry(host.to_string()).or_insert_with(|| (Instant::now(), Vec::new()));
        if when.elapsed() > STANDS {
            all.clear();
        }
        *when = Instant::now();
        let mut now: Vec<IpAddr> = places.iter().map(|place| place.address.ip()).collect();
        now.extend(all.iter().filter(|old| !places.iter().any(|place| place.address.ip() == **old)));
        now.truncate(ADDRESSES);
        *all = now;
        Ok(places)
    }

    /// The connection and the number it reached. `only` narrows it to these; empty, every address found now is tried.
    pub fn connect(&self, run: &Run, host: &str, port: u16, only: &[IpAddr], until: Instant) -> Result<(TcpStream, String), Refused> {
        if run.kind == "tor" {
            return Err(Refused::Tor);
        }
        if let Some(peer) = run.peer {    // "lzrprf try" only
            let place = Place { address: peer, text: peer.ip().to_string(), own: true };
            return crate::reach::reach(host, &[place], until).ok_or(Refused::NotReached);
        }
        if port != PORT {
            return Err(Refused::Value);
        }
        let standing = || self.found.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(host).filter(|(when, _)| when.elapsed() <= STANDS).map(|(_, all)| all.clone());
        let found = match standing().filter(|_| !only.is_empty()) {
            Some(found) => found,
            None => self.find(run, host)?.iter().map(|place| place.address.ip()).collect(),
        };
        // In the brain's order, which is the order the addresses were told in.
        let wanted: Vec<IpAddr> = if only.is_empty() { found } else { only.iter().filter(|one| found.contains(one)).copied().collect() };
        let places = lookup::places(&wanted);
        let public: Vec<Place> = places.iter().filter(|place| !place.own).cloned().collect();
        if public.is_empty() {
            return Err(if places.is_empty() { Refused::NoWay } else { Refused::Own });
        }
        crate::reach::reach(host, &public, until).ok_or(Refused::NotReached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(tor: bool, peer: Option<std::net::SocketAddr>) -> Run {
        Run { home: String::new(), names: Default::default(), browser: String::new(), arguments: Vec::new(), brain: String::new(), own: String::new(), folder: String::new(), roots: String::new(), shell: 0, root: String::new(), settings: String::new(), kind: if tor { "tor" } else { "run" }, profile: String::new(), peer, trying: peer.is_some(), release: 0, ask: |_, _| Some(false) }
    }
    fn soon() -> Instant { Instant::now() + Duration::from_secs(5) }

    #[test]
    fn a_name_is_plain_or_none() {
        for good in ["a.test", "xn--bcher-kva.example", "a_b.test", "1.2.3.4", "2001:db8::1"] {
            assert!(plain(good.as_bytes()).is_some(), "{good}");
        }
        for bad in ["", "a b", "a/b", "a\0b", "a:443", "[::1]", "ä.test", &"a".repeat(254)] {
            assert!(plain(bad.as_bytes()).is_none(), "{bad}");
        }
    }

    #[test]
    fn an_address_of_this_computer_is_never_connected_to() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let (net, run) = (Net::default(), run(false, None));
        for host in ["127.0.0.1", "localhost"] {
            assert!(net.find(&run, host).unwrap().iter().all(|place| place.own));
            assert_eq!(net.connect(&run, host, 443, &[], soon()).unwrap_err(), Refused::Own, "{host}");
            assert_eq!(net.connect(&run, host, 443, &["127.0.0.1".parse().unwrap()], soon()).unwrap_err(), Refused::Own, "{host}");
            assert_eq!(net.connect(&run, host, listener.local_addr().unwrap().port(), &[], soon()).unwrap_err(), Refused::Value, "another port");
        }
        assert!(listener.accept().is_err(), "nothing came");
    }

    #[test]
    fn an_address_that_was_not_found_for_the_name_is_passed_over() {
        let (net, run) = (Net::default(), run(false, None));
        net.find(&run, "127.0.0.1").unwrap();
        assert_eq!(net.connect(&run, "127.0.0.1", 443, &["192.0.2.1".parse().unwrap()], soon()).unwrap_err(), Refused::NoWay);
    }

    #[test]
    fn a_tor_window_finds_nothing_and_connects_to_nothing() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let (net, run) = (Net::default(), run(true, listener.local_addr().ok()));
        assert_eq!(net.find(&run, "127.0.0.1").unwrap_err(), Refused::Tor);
        assert_eq!(net.connect(&run, "127.0.0.1", 443, &[], soon()).unwrap_err(), Refused::Tor);
        assert!(listener.accept().is_err(), "nothing came");
    }

    #[test]
    fn in_a_try_every_name_leads_to_the_tests_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let (site, text) = Net::default().connect(&run(false, Some(at)), "a.test", 443, &[], soon()).unwrap();
        assert_eq!((site.peer_addr().unwrap(), text.as_str()), (at, "127.0.0.1"));
    }

    #[test]
    fn no_more_than_the_most_are_under_way() {
        let net = Net::default();
        let mut all: Vec<Busy> = (0..MOST).map(|_| net.busy().unwrap()).collect();
        assert!(net.busy().is_none() && net.busy().is_none());
        all.pop();
        assert!(net.busy().is_some());
    }
}
