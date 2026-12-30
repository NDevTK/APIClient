//! Local Network Access §2.1 "IP Address Space": what a connection reaches, by the address at its other end, as
//! services/network/public/cpp/ip_address_space_util.cc has it (159.0.8154.112).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The less public first. A connection by way of a proxy is taken for a public one, since who is behind that is not known: `CollapseUnknown`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Space {
    /// Of this machine.
    Loopback,
    /// Of its network.
    Local,
    #[default]
    Public,
}

impl Space {
    pub const ALL: [Space; 3] = [Space::Loopback, Space::Local, Space::Public];

    /// NonPublicAddressSpaceMap, whose first entry that the address stands under has it. As in net::IPAddressMatchesPrefix, an IPv4 address and the
    /// same in the form of an IPv6 one are one.
    pub fn of(address: IpAddr) -> Space {
        let v4 = |a, b, c, d, length: u32| {
            let of = Ipv4Addr::new(a, b, c, d).to_ipv6_mapped();
            (of, 96 + length)
        };
        let v6 = |a, b, length| (Ipv6Addr::new(a, b, 0, 0, 0, 0, 0, 0), length);
        let blocks = [
            ((Ipv6Addr::LOCALHOST, 128), Space::Loopback),
            (v6(0xfc00, 0, 7), Space::Local),
            (v6(0xfe80, 0, 10), Space::Local),
            (v4(127, 0, 0, 0, 8), Space::Loopback),
            (v4(10, 0, 0, 0, 8), Space::Local),
            (v4(172, 16, 0, 0, 12), Space::Local),
            (v4(192, 168, 0, 0, 16), Space::Local),
            (v4(169, 254, 0, 0, 16), Space::Local),
            (v4(0, 0, 0, 0, 32), Space::Loopback),
            (v4(0, 0, 0, 0, 8), Space::Local),
            ((Ipv6Addr::UNSPECIFIED, 128), Space::Loopback),
            // RFC 6598 "Shared Address Space".
            (v4(100, 64, 0, 0, 10), Space::Local),
            // The two of the documentation, which nothing routes.
            (v6(0x2001, 0x0db8, 32), Space::Local),
            (v6(0x3fff, 0, 20), Space::Local),
            // RFC 3513 "Site-Local", deprecated and still in use.
            (v6(0xfec0, 0, 10), Space::Local),
        ];
        let address = match address {
            IpAddr::V4(of) => of.to_ipv6_mapped(),
            IpAddr::V6(of) => of,
        };
        let is_under = |(prefix, length): (Ipv6Addr, u32)| {
            (address.to_bits() ^ prefix.to_bits()) >> (128 - length) == 0
        };
        let found = blocks.into_iter().find(|(block, _)| is_under(*block));
        found.map_or(Space::Public, |(_, space)| space)
    }

    /// §3.2.1: the word of `targetAddressSpace` and of a permission.
    pub fn word(self) -> &'static str {
        match self {
            Space::Loopback => "loopback",
            Space::Local => "local",
            Space::Public => "public",
        }
    }
}

/// The spaces that a request goes to with nobody asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spaces(u8);

impl Spaces {
    pub const ALL: Spaces = Spaces(0b111);

    /// Those that are no less public than this one.
    pub fn from(least: Space) -> Spaces {
        let all = Space::ALL.into_iter().filter(|of| *of >= least);
        Spaces(all.fold(0, |all, of| all | 1 << of as u8))
    }

    pub fn only(self, space: Space) -> Spaces {
        Spaces(self.0 & 1 << space as u8)
    }

    pub fn has(self, space: Space) -> bool {
        self.0 & 1 << space as u8 != 0
    }

    pub(crate) fn bits(self) -> u8 {
        self.0
    }

    pub(crate) fn of_bits(bits: u8) -> Option<Spaces> {
        (bits <= Spaces::ALL.0).then_some(Spaces(bits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_the_space_that_chromium_gives_it() {
        let of = |text: &str| Space::of(text.parse().expect("an address"));
        for (space, all) in [
            (
                Space::Loopback,
                &["127.0.0.1", "127.9.9.9", "::1", "0.0.0.0", "::"][..],
            ),
            (Space::Loopback, &["::ffff:127.0.0.1", "::ffff:0.0.0.0"]),
            (
                Space::Local,
                &["10.0.0.1", "172.31.255.255", "192.168.1.1", "169.254.1.1"],
            ),
            (
                Space::Local,
                &["0.1.2.3", "100.127.0.1", "::ffff:192.168.0.1"],
            ),
            (Space::Local, &["fd00::1", "fe80::1", "fec0::1"]),
            (Space::Local, &["2001:db8::1", "3fff:fff::1"]),
            (
                Space::Public,
                &["8.8.8.8", "172.32.0.1", "100.128.0.1", "128.0.0.1"],
            ),
            (
                Space::Public,
                &["2001:4860::8888", "::2", "4000::1", "::ffff:8.8.8.8"],
            ),
        ] {
            for text in all {
                assert_eq!(of(text), space, "{text}");
            }
        }
    }

    #[test]
    fn the_spaces_of_a_request_are_those_at_least_as_public() {
        let has = |of: Spaces| Space::ALL.map(|space| of.has(space));
        assert_eq!(Spaces::from(Space::Loopback), Spaces::ALL);
        assert_eq!(has(Spaces::from(Space::Local)), [false, true, true]);
        assert_eq!(has(Spaces::from(Space::Public)), [false, false, true]);
        let only = Spaces::ALL.only(Space::Local);
        assert_eq!(has(only), [false, true, false]);
        assert_eq!(Spaces::of_bits(only.bits()), Some(only));
        assert_eq!(Spaces::of_bits(8), None);
    }
}
