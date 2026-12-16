// VISIBILITY: LZRPRF-OPEN-SOURCE
//! How this computer would send to an address: by the way it uses for the internet at large ("internet"),
//! by a route of its own ("own": a network it is in, another network behind a VPN, this computer itself),
//! or not at all. The kernel is asked over its routing socket (PF_ROUTE, RTM_GET), in this process, which is
//! what `/sbin/route -n get` itself does, once for every address a name gave and once for the default way.

use std::net::IpAddr;

/// The way to an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Internet,
    Own,
}

/// What the kernel said of the route to one address: the fields the verdict reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    /// The route is the default one: destination 0, or a mask of no bits at all.
    pub default: bool,
    /// macOS made this route as a copy of another, for an address it spoke to a moment ago.
    pub cloned: bool,
    /// The next stop, as bytes of its address (the family's address, or the link's), when there is one.
    pub gateway: Option<Vec<u8>>,
    /// The name of the interface the route leaves by, when the kernel said it.
    pub interface: Option<String>,
    /// How many bits the route's mask holds, when it has a mask.
    pub mask_bits: Option<u32>,
}

/// The verdict: the default route is the internet's; a cloned route is the internet's when it leaves
/// by the same door (gateway and interface) as the default route; a route with no mask is a host's own;
/// a route for fewer than 8 bits of mask is how some VPNs carry the whole internet, and is the internet's.
pub fn way_of(route: &Route, usual: Option<&Route>) -> Way {
    if route.default {
        return Way::Internet;
    }
    if route.cloned {
        if let Some(usual) = usual.filter(|usual| usual.default) {
            let door = |route: &Route| route.gateway.clone().zip(route.interface.clone());
            if door(route).is_some() && door(route) == door(usual) {
                return Way::Internet;
            }
        }
    }
    match route.mask_bits {
        Some(bits) if bits < 8 => Way::Internet,
        _ => Way::Own,
    }
}

/// The ways to several addresses at once, as a lookup asks them: one socket, and the default route of a
/// family asked once. The answer for each address in order.
pub fn ways(addresses: &[IpAddr]) -> Vec<Option<Way>> {
    let Some(mut ask) = system::Asking::new() else { return vec![None; addresses.len()] };
    let mut usual: [Option<Option<Route>>; 2] = [None, None];
    addresses.iter().map(|&address| {
        let route = ask.route(Some(address))?;
        let family = address.is_ipv6() as usize;
        let usual = if route.cloned && !route.default {
            usual[family].get_or_insert_with(|| ask.route_of_family(family == 1)).clone()
        } else {
            None
        };
        Some(way_of(&route, usual.as_ref()))
    }).collect()
}

#[cfg(target_os = "macos")]
pub mod system {
    use super::Route;
    use crate::sys::{close, last_error};
    use std::ffi::c_int;
    use std::net::IpAddr;

    extern "C" {
        fn read(descriptor: c_int, bytes: *mut u8, count: usize) -> isize;
        fn getpid() -> c_int;
    }
    use crate::sys::{setsockopt, socket, write};

    const PF_ROUTE: c_int = 17;
    const SOCK_RAW: c_int = 3;
    const AF_INET: u8 = 2;
    const AF_LINK: u8 = 18;
    const AF_INET6: u8 = 30;
    const RTM_VERSION: u8 = 5;
    const RTM_GET: u8 = 4;
    const RTA_DST: i32 = 0x1;
    const RTA_GATEWAY: i32 = 0x2;
    const RTA_NETMASK: i32 = 0x4;
    const RTA_IFP: i32 = 0x10;
    const RTF_WASCLONED: i32 = 0x20000;
    const RTF_UP: i32 = 0x1;
    const RTF_GATEWAY: i32 = 0x2;
    const RTF_STATIC: i32 = 0x800;
    /// struct rt_msghdr, net/route.h: 32 bytes of header and 56 of struct rt_metrics, 4 bytes of padding
    /// after the first six.
    const HEADER: usize = 92;
    const SO_RCVTIMEO: c_int = 0x1006;
    const SOL_SOCKET: c_int = 0xffff;

    /// The number of the next question, one count for the whole process: every routing socket hears every
    /// answer the kernel sends, so an answer is known as ours by this process's number and this count
    /// together, and two sockets of one process never ask under the same number.
    static NEXT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

    /// One routing socket, for as many questions as a lookup has.
    pub struct Asking {
        socket: c_int,
        seq: i32,
        pid: c_int,
    }
    impl Drop for Asking {
        fn drop(&mut self) {
            // SAFETY: the socket `new` made, closed once.
            unsafe { close(self.socket) };
        }
    }

    impl Asking {
        pub fn new() -> Option<Asking> {
            // SAFETY: socket takes three ints; -1 is its failure.
            let socket = unsafe { socket(PF_ROUTE, SOCK_RAW, 0) };
            if socket < 0 {
                eprintln!("{} WARN [lzrprf route] intention=ask the kernel the way to an address action=open a routing socket observed=refused, errno {}; the way is unknown and every address is judged by its number alone", crate::stamp::utc_now(), crate::sys::last_error());
                return None;
            }
            // A second at most for an answer: the kernel answers at once, or never (struct timeval, 16 bytes).
            let limit: [i64; 2] = [1, 0];
            // SAFETY: the value is as long as the length given.
            unsafe { setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, limit.as_ptr().cast(), 16) };
            // SAFETY: getpid cannot fail.
            Some(Asking { socket, seq: 0, pid: unsafe { getpid() } })
        }

        /// The route of the address, or the default route when the address is nothing.
        pub fn route(&mut self, address: Option<IpAddr>) -> Option<Route> {
            self.ask(address.unwrap_or(IpAddr::from([0u8; 4])), address.is_none())
        }

        /// The default route of one family.
        pub fn route_of_family(&mut self, six: bool) -> Option<Route> {
            self.ask(if six { IpAddr::from([0u16; 8]) } else { IpAddr::from([0u8; 4]) }, true)
        }

        fn ask(&mut self, address: IpAddr, default: bool) -> Option<Route> {
            self.seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut message = vec![0u8; HEADER];
            message[2] = RTM_VERSION;
            message[3] = RTM_GET;
            let mut addrs = RTA_DST | RTA_IFP;
            message[8..12].copy_from_slice(&(RTF_UP | RTF_GATEWAY | RTF_STATIC).to_ne_bytes());
            message.extend(sockaddr(address));
            if default {
                // The question /sbin/route asks for "default": the zero address with a mask of no bits.
                addrs |= RTA_NETMASK;
                message.extend(sockaddr(address));
            }
            message.extend([20, AF_LINK, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);    // an empty sockaddr_dl: tell me the interface
            let length = message.len() as u16;
            message[0..2].copy_from_slice(&length.to_ne_bytes());
            message[12..16].copy_from_slice(&addrs.to_ne_bytes());
            message[20..24].copy_from_slice(&self.seq.to_ne_bytes());
            // SAFETY: the buffer and its length.
            if unsafe { write(self.socket, message.as_ptr(), message.len()) } != message.len() as isize {
                return None;    // ESRCH: no route there at all
            }
            let mut answer = vec![0u8; 2048];
            loop {
                // SAFETY: the buffer and its length; the socket's limit ends a wait after a second.
                let got = unsafe { read(self.socket, answer.as_mut_ptr(), answer.len()) };
                if got < HEADER as isize {
                    let _ = last_error();
                    return None;
                }
                let answer = &answer[..got as usize];
                let pid = c_int::from_ne_bytes(answer[16..20].try_into().ok()?);
                let seq = i32::from_ne_bytes(answer[20..24].try_into().ok()?);
                if answer[3] != RTM_GET || pid != self.pid || seq != self.seq {
                    continue;    // a message of the kernel's for someone else, read past
                }
                return parse(answer);
            }
        }
    }

    /// A sockaddr of the address, as the routing socket takes it.
    fn sockaddr(address: IpAddr) -> Vec<u8> {
        match address {
            IpAddr::V4(four) => {
                let mut bytes = vec![16, AF_INET, 0, 0];
                bytes.extend(four.octets());
                bytes.extend([0u8; 8]);
                bytes
            }
            IpAddr::V6(six) => {
                let mut bytes = vec![28, AF_INET6, 0, 0, 0, 0, 0, 0];
                bytes.extend(six.octets());
                bytes.extend([0u8; 4]);
                bytes
            }
        }
    }

    /// The kernel's answer, read into the fields of a route.
    pub fn parse(answer: &[u8]) -> Option<Route> {
        let flags = i32::from_ne_bytes(answer[8..12].try_into().ok()?);
        let addrs = i32::from_ne_bytes(answer[12..16].try_into().ok()?);
        let errno = i32::from_ne_bytes(answer[24..28].try_into().ok()?);
        if errno != 0 {
            return None;
        }
        let mut route = Route { cloned: flags & RTF_WASCLONED != 0, ..Route::default() };
        let mut at = HEADER;
        let mut destination_zero = false;
        for bit in 0..8 {
            if addrs & (1 << bit) == 0 {
                continue;
            }
            let length = *answer.get(at)? as usize;
            let room = if length == 0 { 4 } else { (length + 3) & !3 };    // ROUNDUP to 4 bytes, an empty one taking 4
            let one = answer.get(at..at + length)?;
            if one.len() < 2 {
                // An empty sockaddr: for a mask, the mask of no bits (route prints "mask: default").
                if 1 << bit == RTA_NETMASK {
                    route.mask_bits = Some(0);
                }
                at += room;
                continue;
            }
            match 1 << bit {
                RTA_DST => destination_zero = address_bytes(one).is_some_and(|bytes| bytes.iter().all(|&b| b == 0)),
                RTA_GATEWAY => route.gateway = address_bytes(one).map(<[u8]>::to_vec).or_else(|| link_index(one)),
                RTA_NETMASK => route.mask_bits = Some(mask_bits(one)),
                RTA_IFP => route.interface = link_name(one),
                _ => {}
            }
            at += room;
        }
        // route prints the zero address of the older kind as "default", and a mask of no bits as "mask:
        // default"; over the newer kind the default route's destination reads "::" and only its mask says so.
        route.default = destination_zero || route.mask_bits == Some(0);
        Some(route)
    }

    /// The address of a sockaddr of either family, as its bytes.
    fn address_bytes(one: &[u8]) -> Option<&[u8]> {
        match one.get(1)? {
            &AF_INET => one.get(4..8),
            &AF_INET6 => one.get(8..24),
            _ => None,
        }
    }

    /// A gateway that is a link (sockaddr_dl): its interface index, two bytes, as its identity.
    fn link_index(one: &[u8]) -> Option<Vec<u8>> {
        (*one.get(1)? == AF_LINK).then(|| one.get(2..4).map(<[u8]>::to_vec)).flatten()
    }

    /// The interface's name a sockaddr_dl carries: sdl_nlen bytes after its eight bytes of header.
    fn link_name(one: &[u8]) -> Option<String> {
        if *one.get(1)? != AF_LINK {
            return None;
        }
        let length = *one.get(5)? as usize;
        String::from_utf8(one.get(8..8 + length)?.to_vec()).ok().filter(|name| !name.is_empty())
    }

    /// The bits of a mask: the kernel cuts a mask short after its last byte that is not zero, and gives an
    /// empty one (length 0) for a mask of no bits. Only the address bytes are counted.
    fn mask_bits(one: &[u8]) -> u32 {
        let start = match one.get(1) {
            Some(&AF_INET6) => 8,
            _ => 4,
        };
        one.get(start..).map_or(0, |bytes| bytes.iter().map(|byte| byte.count_ones()).sum())
    }
}

#[cfg(not(target_os = "macos"))]
pub mod system {
    use super::Route;
    use std::net::IpAddr;

    /// Linux has no route question yet; until it has, nothing is asked, and a caller
    /// judges by the number alone (crate::address::public).
    pub struct Asking;
    impl Asking {
        pub fn new() -> Option<Asking> {
            None
        }
        pub fn route(&mut self, _address: Option<IpAddr>) -> Option<Route> {
            None
        }
        pub fn route_of_family(&mut self, _six: bool) -> Option<Route> {
            None
        }
    }
}
