use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Stricter than the unstable `IpAddr::is_global`: also refuses multicast and IPv6 that can embed IPv4.
pub fn is_global(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_global_v4(ip),
        IpAddr::V6(ip) => is_global_v6(ip),
    }
}

fn is_global_v4(ip: Ipv4Addr) -> bool {
    !matches!(
        ip.octets(),
        [0, ..]                       // this network
            | [10, ..]                // private
            | [100, 64..=127, ..]     // shared address space (CGNAT)
            | [127, ..]               // loopback
            | [169, 254, ..]          // link-local
            | [172, 16..=31, ..]      // private
            | [192, 0, 0, _]          // IETF protocol assignments
            | [192, 0, 2, _]          // documentation
            | [192, 88, 99, _]        // 6to4 relay anycast
            | [192, 168, ..]          // private
            | [198, 18..=19, ..]      // benchmarking
            | [198, 51, 100, _]       // documentation
            | [203, 0, 113, _]        // documentation
            | [224..=255, ..] // multicast, reserved, broadcast
    )
}

fn is_global_v6(ip: Ipv6Addr) -> bool {
    match ip.segments() {
        [0x2001, 0..=0x1ff, ..] => false, // IETF protocol assignments, including Teredo
        [0x2001, 0xdb8, ..] => false,     // documentation
        [0x2002, ..] => false,            // 6to4
        [0x3fff, 0..=0xfff, ..] => false, // documentation
        // Only 2000::/3 is allocated for global unicast
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::is_global;

    #[test]
    fn blocks_non_global_ranges() {
        let cases = [
            ("unspecified", "0.0.0.0"),
            ("this network, last", "0.255.255.255"),
            ("10/8, first", "10.0.0.0"),
            ("10/8, last", "10.255.255.255"),
            ("CGNAT, first", "100.64.0.0"),
            ("CGNAT, last", "100.127.255.255"),
            ("loopback", "127.0.0.1"),
            ("loopback, last", "127.255.255.255"),
            ("link-local, first", "169.254.0.0"),
            ("cloud metadata", "169.254.169.254"),
            ("link-local, last", "169.254.255.255"),
            ("172.16/12, first", "172.16.0.0"),
            ("172.16/12, last", "172.31.255.255"),
            ("IETF assignments, first", "192.0.0.0"),
            ("PCP anycast", "192.0.0.9"),
            ("TURN anycast", "192.0.0.10"),
            ("IETF assignments, last", "192.0.0.255"),
            ("TEST-NET-1, first", "192.0.2.0"),
            ("TEST-NET-1, last", "192.0.2.255"),
            ("6to4 relay, first", "192.88.99.0"),
            ("6a44 relay", "192.88.99.2"),
            ("6to4 relay, last", "192.88.99.255"),
            ("192.168/16, first", "192.168.0.0"),
            ("192.168/16, last", "192.168.255.255"),
            ("benchmarking, first", "198.18.0.0"),
            ("benchmarking, last", "198.19.255.255"),
            ("TEST-NET-2, first", "198.51.100.0"),
            ("TEST-NET-2, last", "198.51.100.255"),
            ("TEST-NET-3, first", "203.0.113.0"),
            ("TEST-NET-3, last", "203.0.113.255"),
            ("multicast, first", "224.0.0.0"),
            ("multicast, last", "239.255.255.255"),
            ("reserved, first", "240.0.0.0"),
            ("reserved, last", "255.255.255.254"),
            ("broadcast", "255.255.255.255"),
            ("v6 unspecified", "::"),
            ("v6 loopback", "::1"),
            ("IPv4-compatible loopback", "::127.0.0.1"),
            ("IPv4-compatible public", "::8.8.8.8"),
            ("IPv4-mapped loopback", "::ffff:127.0.0.1"),
            ("IPv4-mapped private", "::ffff:10.0.0.1"),
            ("IPv4-mapped metadata", "::ffff:169.254.169.254"),
            ("IPv4-mapped public", "::ffff:8.8.8.8"),
            ("IPv4-translated", "::ffff:0:127.0.0.1"),
            ("NAT64 loopback", "64:ff9b::127.0.0.1"),
            ("NAT64 public", "64:ff9b::8.8.8.8"),
            ("local-use NAT64", "64:ff9b:1::10.0.0.1"),
            ("discard-only", "100::1"),
            ("dummy prefix", "100:0:0:1::1"),
            (
                "below global unicast",
                "1fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            ),
            ("Teredo", "2001::1"),
            ("PCP anycast v6", "2001:1::1"),
            ("v6 benchmarking", "2001:2::1"),
            ("ORCHIDv2", "2001:20::1"),
            ("2001::/23, last", "2001:1ff:ffff:ffff:ffff:ffff:ffff:ffff"),
            ("v6 documentation, first", "2001:db8::"),
            (
                "v6 documentation, last",
                "2001:db8:ffff:ffff:ffff:ffff:ffff:ffff",
            ),
            ("6to4 loopback", "2002:7f00:1::"),
            ("6to4 private", "2002:a00:1::"),
            ("6to4 public", "2002:808:808::1"),
            ("3fff::/20, first", "3fff::"),
            ("3fff::/20, last", "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff"),
            ("above global unicast", "4000::"),
            ("SRv6 SIDs", "5f00::1"),
            ("unique local, first", "fc00::"),
            ("AWS metadata v6", "fd00:ec2::254"),
            (
                "unique local, last",
                "fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            ),
            ("v6 link-local, first", "fe80::"),
            (
                "v6 link-local, last",
                "febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            ),
            ("site-local", "fec0::1"),
            ("v6 multicast", "ff02::1"),
            ("v6 multicast, global scope", "ff0e::1"),
        ];

        for (name, ip) in cases {
            assert!(!is_global(ip.parse().unwrap()), "{name}: {ip}");
        }
    }

    #[test]
    fn allows_global_addresses() {
        let cases = [
            ("first public v4", "1.0.0.0"),
            ("Google DNS", "8.8.8.8"),
            ("below 10/8", "9.255.255.255"),
            ("above 10/8", "11.0.0.0"),
            ("below CGNAT", "100.63.255.255"),
            ("above CGNAT", "100.128.0.0"),
            ("below loopback", "126.255.255.255"),
            ("above loopback", "128.0.0.0"),
            ("below link-local", "169.253.255.255"),
            ("above link-local", "169.255.0.0"),
            ("below 172.16/12", "172.15.255.255"),
            ("above 172.16/12", "172.32.0.0"),
            ("above 192.0.0/24", "192.0.1.0"),
            ("above TEST-NET-1", "192.0.3.0"),
            ("below 6to4 relay", "192.88.98.255"),
            ("above 6to4 relay", "192.88.100.0"),
            ("below 192.168/16", "192.167.255.255"),
            ("above 192.168/16", "192.169.0.0"),
            ("below benchmarking", "198.17.255.255"),
            ("above benchmarking", "198.20.0.0"),
            ("above TEST-NET-2", "198.51.101.0"),
            ("above TEST-NET-3", "203.0.114.0"),
            ("last public v4", "223.255.255.255"),
            ("first v6 global unicast", "2000::"),
            ("above 2001::/23", "2001:200::"),
            ("Google DNS v6", "2001:4860:4860::8888"),
            ("above v6 documentation", "2001:db9::"),
            ("above 6to4", "2003::"),
            ("Cloudflare DNS v6", "2606:4700:4700::1111"),
            ("Hetzner v6", "2a01:4f8::1"),
            ("above 3fff::/20", "3fff:1000::"),
            (
                "last v6 global unicast",
                "3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            ),
        ];

        for (name, ip) in cases {
            assert!(is_global(ip.parse().unwrap()), "{name}: {ip}");
        }
    }
}
