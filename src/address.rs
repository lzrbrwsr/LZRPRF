// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The address verdict: whether a number is on the public internet, or this computer or a network of
//! your own. lzrprf connects only to public numbers, unless you told it a host of your own; the verdict is
//! a few comparisons of the number, made in this process, with nothing asked of the system and nothing
//! started. Each block below is a range the internet's registries keep for this computer, a private network or a use
//! that is not the public internet.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The blocks of the older kind that are not the public internet: this network, private networks, the
/// carriers' shared block, loopback, link-local, special uses, the examples, the old relay, benchmarking,
/// and multicast and everything above it.
const NOT_PUBLIC_4: [(u32, u32); 14] = [
    (0x0000_0000, 8),    // 0.0.0.0/8
    (0x0a00_0000, 8),    // 10.0.0.0/8
    (0x6440_0000, 10),   // 100.64.0.0/10
    (0x7f00_0000, 8),    // 127.0.0.0/8
    (0xa9fe_0000, 16),   // 169.254.0.0/16
    (0xac10_0000, 12),   // 172.16.0.0/12
    (0xc000_0000, 24),   // 192.0.0.0/24
    (0xc000_0200, 24),   // 192.0.2.0/24
    (0xc058_6300, 24),   // 192.88.99.0/24
    (0xc0a8_0000, 16),   // 192.168.0.0/16
    (0xc612_0000, 15),   // 198.18.0.0/15
    (0xc633_6400, 24),   // 198.51.100.0/24
    (0xcb00_7100, 24),   // 203.0.113.0/24
    (0xe000_0000, 3),    // 224.0.0.0/3
];

/// True when the number, of either kind, is on the public internet.
pub fn public_number(number: IpAddr) -> bool {
    match number {
        IpAddr::V4(four) => public4(four),
        IpAddr::V6(six) => public6(six),
    }
}

fn public4(four: Ipv4Addr) -> bool {
    let number = u32::from(four);
    !NOT_PUBLIC_4.iter().any(|&(net, bits)| number & (u32::MAX << (32 - bits)) == net)
}

fn public6(six: Ipv6Addr) -> bool {
    let part = six.segments();
    let inside = Ipv4Addr::from(((part[6] as u32) << 16) | part[7] as u32);    // where a number of the older kind is carried
    if part[..5].iter().all(|&p| p == 0) && part[5] == 0xffff {
        return public4(inside);    // ::ffff:a.b.c.d, the older number itself
    }
    if part[0] == 0x64 && part[1] == 0xff9b && part[2..6].iter().all(|&p| p == 0) {
        return public4(inside);    // 64:ff9b::/96, the older number through a translator
    }
    if part[0] & 0xe000 != 0x2000 {
        return false;    // only the block the public internet uses, 2000::/3
    }
    // Tunnels (2002::/16), special uses (2001:0000::/23), the examples (2001:db8::/32), and 3ff0::/12.
    !(part[0] == 0x2002 || part[0] == 0x2001 && (part[1] < 0x200 || part[1] == 0xdb8) || part[0] & 0xfff0 == 0x3ff0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public(text: &str) -> bool { text.parse::<IpAddr>().is_ok_and(public_number) }    // a text that is no number is not public

    /// Every block of the older kind, at its first and last number, and the numbers just outside it.
    #[test]
    fn the_older_kind_is_judged_block_by_block() {
        for not in ["0.0.0.0", "0.255.255.255", "10.0.0.0", "10.255.255.255", "100.64.0.0", "100.127.255.255", "127.0.0.1",
            "169.254.1.1", "172.16.0.0", "172.31.255.255", "192.0.0.1", "192.0.2.1", "192.88.99.1", "192.168.1.1", "198.18.0.0",
            "198.19.255.255", "198.51.100.1", "203.0.113.1", "224.0.0.1", "239.255.255.255", "240.0.0.1", "255.255.255.255"] {
            assert!(!public(not), "{not} is not public");
        }
        for yes in ["1.1.1.1", "8.8.8.8", "9.255.255.255", "11.0.0.0", "100.63.255.255", "100.128.0.0", "126.255.255.255", "128.0.0.0",
            "169.253.255.255", "172.15.255.255", "172.32.0.0", "192.0.1.0", "192.0.3.0", "192.167.255.255", "192.169.0.0",
            "198.17.255.255", "198.20.0.0", "203.0.112.255", "223.255.255.255", "185.199.108.153"] {
            assert!(public(yes), "{yes} is public");
        }
    }

    #[test]
    fn the_newer_kind_is_public_only_in_the_block_the_internet_uses() {
        for yes in ["2a00:1450:4001:80e::200e", "2606:4700::6810:84e5", "2001:200::1", "2001:4860:4860::8888", "3fef::1"] {
            assert!(public(yes), "{yes} is public");
        }
        for not in ["::1", "::", "fe80::1", "fc00::1", "fd12:3456::1", "ff02::1", "2002:c000:0204::1", "2001::1", "2001:1ff::1",
            "2001:db8::1", "3ff0::1", "3fff::1", "4000::1", "1fff::1"] {
            assert!(!public(not), "{not} is not public");
        }
    }

    #[test]
    fn an_older_number_carried_in_a_newer_one_is_judged_as_itself() {
        assert!(public("::ffff:8.8.8.8"));
        assert!(!public("::ffff:127.0.0.1"));
        assert!(!public("::ffff:192.168.1.1"));
        assert!(public("64:ff9b::808:808"));
        assert!(!public("64:ff9b::a00:1"), "10.0.0.1 through a translator");
        assert!(!public("64:ff9b:1::808:808"), "not the well-known translator block: judged as a newer number, outside 2000::/3");
    }

    #[test]
    fn what_is_not_a_number_is_not_public() {
        for not in ["", "example.org", "8.8.8", "8.8.8.8.8", "256.1.1.1", " 8.8.8.8", "8.8.8.8 ", "[2001:4860::1]", "2001:4860::1%en0"] {
            assert!(!public(not), "{not:?}");
        }
    }
}
