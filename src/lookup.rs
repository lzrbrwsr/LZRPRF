// VISIBILITY: LZRPRF-OPEN-SOURCE
//! Where a host is. The name is looked up by getaddrinfo in this process, on a thread so that a lookup has a
//! time limit and can be begun ahead, and the way to every address is asked of the kernel over one routing
//! socket (route.rs). No process is started for either.
//!
//! What the caller has done first: refused a listed name, and refused every
//! lookup in a Tor window. This file looks up only what it is handed.
//! SYNC: src/route.rs

use crate::address::public_number;
use crate::route::{self, Way};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// The most a name lookup may take.
pub const FIND: Duration = Duration::from_secs(10);
/// The most addresses of one name that are taken: the first eight this computer has a way to.
pub const FOUND: usize = 8;
/// The most addresses of one name that are looked at for that.
pub const LOOKED: usize = 16;
/// How long a lookup stands: a page asks a host for dozens of requests in its first seconds.
pub const FOUND_FOR: Duration = Duration::from_secs(30);
/// The most names looked up ahead at a time.
pub const FINDING_MOST: usize = 4;
/// The most names kept: past it the whole store is emptied, as `%FOUND = ()` does.
const KEPT_MOST: usize = 256;

/// One address a name leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The address to connect to, on port 443.
    pub address: SocketAddr,
    /// The number as text, as the log writes it.
    pub text: String,
    /// Not on the public internet, or reached by a route of its own: you are asked before it is used.
    pub own: bool,
}

pub const NO_HOST: &str = "no such host";
pub const NO_WAY: &str = "this computer has no way to that host";

/// What a lookup gives, on a thread so that it has a time limit: the layer's answer when this process is the contained brain.
fn looked_up_on_a_thread(host: &str) -> Receiver<Result<Vec<Place>, &'static str>> {
    let (tell, told) = mpsc::channel();
    let host = host.to_string();
    std::thread::spawn(move || {
        let _ = tell.send(crate::child::found(&host).unwrap_or_else(|| looked_up(&host)));    // nobody waits any more when it took too long: the answer is dropped
    });
    told
}

/// The addresses of a name in the system's order, each judged, or why there are none.
pub fn looked_up(host: &str) -> Result<Vec<Place>, &'static str> {
    let found: Vec<IpAddr> = (host, 443).to_socket_addrs().map(|all| all.map(|address| address.ip()).collect()).unwrap_or_default();
    let numbers = numbers(&found);
    let places = places(&numbers);
    if places.is_empty() {
        return Err(if numbers.is_empty() { NO_HOST } else { NO_WAY });
    }
    Ok(places)
}

/// The first LOOKED distinct numbers of a lookup, in its order.
pub fn numbers(found: &[IpAddr]) -> Vec<IpAddr> {
    let mut seen = Vec::new();
    for &number in found {
        if !seen.contains(&number) {
            seen.push(number);
            if seen.len() == LOOKED {
                break;
            }
        }
    }
    seen
}

/// The places of a lookup: the first FOUND numbers this computer has a way to, each with whether it is
/// its own. On a system where the way cannot be asked (Linux, for now), a
/// number is its own when it is not public.
pub fn places(numbers: &[IpAddr]) -> Vec<Place> {
    let ways = route::ways(numbers);
    let asked = ways.iter().any(Option::is_some);
    numbers.iter().zip(ways).filter_map(|(&number, way)| {
        let own = match (asked, way) {
            (true, None) => return None,    // this computer has no way there at all
            (true, Some(way)) => way == Way::Own || !public_number(number),
            (false, _) => !public_number(number),
        };
        Some(Place { address: SocketAddr::new(number, 443), text: number.to_string(), own })
    }).take(FOUND).collect()
}

/// The lookups of one window: what was found a moment ago, and what is being looked up ahead.
#[derive(Default)]
pub struct Finder {
    found: HashMap<String, (Instant, Vec<Place>)>,
    /// Begun ahead and not asked for yet.
    pub ahead: HashMap<String, (Instant, Receiver<Result<Vec<Place>, &'static str>>)>,
}

impl Finder {
    /// Begins the lookup of a name that will soon be asked for, unless it stands already, is being looked
    /// up, or FINDING_MOST are being looked up.
    pub fn ahead(&mut self, host: &str) {
        if self.ahead.contains_key(host) || self.ahead.len() >= FINDING_MOST || self.standing(host).is_some() {
            return;
        }
        self.ahead.insert(host.to_string(), (Instant::now(), looked_up_on_a_thread(host)));
    }

    fn standing(&self, host: &str) -> Option<&Vec<Place>> {
        self.found.get(host).filter(|(when, _)| when.elapsed() < FOUND_FOR).map(|(_, places)| places)
    }

    /// The addresses the name leads to, or why there are none.
    pub fn find(&mut self, host: &str) -> Result<Vec<Place>, &'static str> {
        if let Some(places) = self.standing(host) {
            return Ok(places.clone());    // looked up a moment ago in this window: the same addresses and ways
        }
        let (began, told) = self.ahead.remove(host).unwrap_or_else(|| (Instant::now(), looked_up_on_a_thread(host)));
        let left = FIND.saturating_sub(began.elapsed());
        let places = told.recv_timeout(left).unwrap_or(Err(NO_HOST))?;
        if self.found.len() >= KEPT_MOST {
            self.found.clear();
        }
        self.found.insert(host.to_string(), (Instant::now(), places.clone()));    // only an answer with addresses is kept
        Ok(places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sixteen_distinct_numbers_are_looked_at() {
        let all: Vec<IpAddr> = (0..40u8).map(|n| IpAddr::from([1, 1, 1, n % 20])).collect();
        let looked = numbers(&all);
        assert_eq!(looked.len(), LOOKED);
        assert_eq!(looked[0], IpAddr::from([1, 1, 1, 0]));
        assert_eq!(looked[15], IpAddr::from([1, 1, 1, 15]), "in the lookup's order, each once");
    }

    #[test]
    fn a_number_is_found_without_the_network_and_judged() {
        let mut finder = Finder::default();
        let places = finder.find("127.0.0.1").unwrap();
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].text, "127.0.0.1");
        assert_eq!(places[0].address.port(), 443);
        assert!(places[0].own, "loopback is this computer's own");
    }

    #[test]
    fn localhost_is_this_computers_own_and_stands_for_a_while() {
        let mut finder = Finder::default();
        let first = finder.find("localhost").unwrap();
        assert!(!first.is_empty() && first.len() <= FOUND);
        assert!(first.iter().all(|place| place.own), "{first:?}");
        let began = Instant::now();
        assert_eq!(finder.find("localhost").unwrap(), first, "the same answer, from what stands");
        assert!(began.elapsed() < Duration::from_millis(5), "no lookup the second time");
    }

    #[test]
    fn a_lookup_begun_ahead_is_the_one_waited_for() {
        let mut finder = Finder::default();
        finder.ahead("localhost");
        assert_eq!(finder.ahead.len(), 1);
        finder.ahead("localhost");
        assert_eq!(finder.ahead.len(), 1, "one lookup for one name");
        let places = finder.find("localhost").unwrap();
        assert!(!places.is_empty());
        assert!(finder.ahead.is_empty(), "taken");
        finder.ahead("localhost");
        assert!(finder.ahead.is_empty(), "a name that stands is not looked up again");
    }

    #[test]
    fn no_more_than_four_are_looked_up_ahead() {
        let mut finder = Finder::default();
        for n in 0..6 {
            finder.ahead(&format!("127.0.0.{}", n + 1));
        }
        assert_eq!(finder.ahead.len(), FINDING_MOST);
    }

    #[test]
    fn a_name_that_is_not_one_is_no_such_host() {
        let mut finder = Finder::default();
        assert_eq!(finder.find("not a name"), Err("no such host"));
        assert_eq!(finder.find(""), Err("no such host"));
        assert!(finder.found.is_empty(), "a failure is not kept: it is looked up again");
    }
}
