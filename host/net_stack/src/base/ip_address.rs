//! Chromium net/base/ip_address.cc and ip_address.h at 159.0.8154.112: an IPv4 or IPv6 address, parsed from a
//! literal by url's IP parsers, and whether it is publicly routable.

use crate::url::url_canon_ip::{
    Family, append_ipv4_address, append_ipv6_address, ipv4_address_to_number,
    ipv6_address_to_number,
};

/// kIPv4MappedPrefix: an IPv4-mapped IPv6 address's first 12 bytes (RFC 4291 §2.5.5.2).
const IPV4_MAPPED_PREFIX: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff];

/// ToString: the address as url's canonicalizer writes it; empty when invalid.
impl std::fmt::Display for IpAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut output = Vec::new();
        if self.is_ipv4() {
            append_ipv4_address(&self.ip_address, &mut output);
        } else if let Ok(address) = <&[u8; 16]>::try_from(self.ip_address.as_slice()) {
            append_ipv6_address(address, &mut output);
        }
        f.write_str(std::str::from_utf8(&output).expect("an address is written in ASCII"))
    }
}

/// IPAddress: 4 bytes for IPv4, 16 for IPv6, or none when invalid.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct IpAddress {
    ip_address: Vec<u8>,
}

/// IPAddressPrefixCheck: whether the first `prefix_length_in_bits` bits of `ip_address` and `ip_prefix` agree;
/// both hold at least that many bits.
fn ip_address_prefix_check(
    ip_address: &[u8],
    ip_prefix: &[u8],
    prefix_length_in_bits: usize,
) -> bool {
    let num_entire_bytes_in_prefix = prefix_length_in_bits / 8;
    if ip_address[..num_entire_bytes_in_prefix] != ip_prefix[..num_entire_bytes_in_prefix] {
        return false;
    }
    let remaining_bits = prefix_length_in_bits % 8;
    if remaining_bits != 0 {
        let mask = 0xffu8 << (8 - remaining_bits);
        let i = num_entire_bytes_in_prefix;
        if ip_address[i] & mask != ip_prefix[i] & mask {
            return false;
        }
    }
    true
}

/// IsPubliclyRoutableIPv4: false when `ip_address` is in one of IANA's reserved IPv4 ranges, some consolidated
/// (the IPv4 address space and special-purpose registries).
fn is_publicly_routable_ipv4(ip_address: &[u8]) -> bool {
    debug_assert_eq!(ip_address.len(), IpAddress::IPV4_ADDRESS_SIZE);
    const RESERVED_IPV4_RANGES: [([u8; 4], usize); 14] = [
        ([0, 0, 0, 0], 8),
        ([10, 0, 0, 0], 8),
        ([100, 64, 0, 0], 10),
        ([127, 0, 0, 0], 8),
        ([169, 254, 0, 0], 16),
        ([172, 16, 0, 0], 12),
        ([192, 0, 0, 0], 24),
        ([192, 0, 2, 0], 24),
        ([192, 88, 99, 0], 24),
        ([192, 168, 0, 0], 16),
        ([198, 18, 0, 0], 15),
        ([198, 51, 100, 0], 24),
        ([203, 0, 113, 0], 24),
        ([224, 0, 0, 0], 3),
    ];
    !RESERVED_IPV4_RANGES
        .iter()
        .any(|(address, prefix)| ip_address_prefix_check(ip_address, address, *prefix))
}

/// IsPubliclyRoutableIPv6: true for global unicast (2000::/3) and multicast (ff00::/8), and for an IPv4-mapped
/// address whose IPv4 address is publicly routable; false for every other range.
fn is_publicly_routable_ipv6(ip_address: &[u8]) -> bool {
    debug_assert_eq!(ip_address.len(), IpAddress::IPV6_ADDRESS_SIZE);
    const PUBLIC_IPV6_RANGES: [([u8; 2], usize); 2] = [([0x20, 0], 3), ([0xff, 0], 8)];
    if PUBLIC_IPV6_RANGES
        .iter()
        .any(|(prefix, length)| ip_address_prefix_check(ip_address, prefix, *length))
    {
        return true;
    }
    let addr = IpAddress {
        ip_address: ip_address.to_vec(),
    };
    if addr.is_ipv4_mapped_ipv6() {
        return is_publicly_routable_ipv4(convert_ipv4_mapped_ipv6_to_ipv4(&addr).bytes());
    }
    false
}

impl IpAddress {
    pub const IPV4_ADDRESS_SIZE: usize = 4;
    pub const IPV6_ADDRESS_SIZE: usize = 16;

    /// IPAddress(bytes): an address of exactly the given bytes.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            ip_address: bytes.to_vec(),
        }
    }

    /// bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.ip_address
    }

    /// IsIPv4.
    pub fn is_ipv4(&self) -> bool {
        self.ip_address.len() == Self::IPV4_ADDRESS_SIZE
    }

    /// IsIPv6.
    pub fn is_ipv6(&self) -> bool {
        self.ip_address.len() == Self::IPV6_ADDRESS_SIZE
    }

    /// IsValid: an IPv4 or IPv6 address.
    pub fn is_valid(&self) -> bool {
        self.is_ipv4() || self.is_ipv6()
    }

    /// empty.
    pub fn is_empty(&self) -> bool {
        self.ip_address.is_empty()
    }

    /// AssignFromIPLiteral through internal::ParseIPLiteralToBytes: a literal holding `:` is IPv6, read with
    /// brackets added as url reads a host; any other is IPv4, accepted only when url's parser calls it IPv4.
    /// On failure the address is left empty.
    #[must_use]
    pub fn assign_from_ip_literal(&mut self, ip_literal: &[u8]) -> bool {
        let success = if ip_literal.contains(&b':') {
            let host_with_brackets = [b"[".as_slice(), ip_literal, b"]"].concat();
            let mut bytes = [0u8; 16];
            let ok = ipv6_address_to_number(&host_with_brackets, &mut bytes);
            self.ip_address = bytes.to_vec();
            ok
        } else {
            let mut bytes = [0u8; 4];
            let mut num_components = 0;
            let family = ipv4_address_to_number(ip_literal, &mut bytes, &mut num_components);
            self.ip_address = bytes.to_vec();
            family == Family::Ipv4
        };
        if !success {
            self.ip_address.clear();
        }
        success
    }

    /// FromIPLiteral.
    pub fn from_ip_literal(ip_literal: &[u8]) -> Option<Self> {
        let mut address = Self::default();
        if !address.assign_from_ip_literal(ip_literal) {
            return None;
        }
        debug_assert!(address.is_valid(), "a parsed literal is IPv4 or IPv6");
        Some(address)
    }

    /// IsLoopback: 127.0.0.0/8, or ::1.
    pub fn is_loopback(&self) -> bool {
        if self.is_ipv4() {
            return self.ip_address[0] == 127;
        }
        if self.is_ipv6() {
            let (last, rest) = self
                .ip_address
                .split_last()
                .expect("an IPv6 address has 16 bytes");
            return rest.iter().all(|&b| b == 0) && *last == 1;
        }
        false
    }

    /// IsPubliclyRoutable: false for an address in an IANA range reserved for networks that are not publicly
    /// routable; an address that is neither IPv4 nor IPv6 is routable.
    pub fn is_publicly_routable(&self) -> bool {
        if self.is_ipv4() {
            is_publicly_routable_ipv4(&self.ip_address)
        } else if self.is_ipv6() {
            is_publicly_routable_ipv6(&self.ip_address)
        } else {
            true
        }
    }

    /// IsIPv4MappedIPv6.
    pub fn is_ipv4_mapped_ipv6(&self) -> bool {
        self.is_ipv6() && self.ip_address.starts_with(&IPV4_MAPPED_PREFIX)
    }

    /// IsZero: a non-empty address of zero bytes only.
    pub fn is_zero(&self) -> bool {
        !self.ip_address.is_empty() && self.ip_address.iter().all(|&b| b == 0)
    }

    /// IsLinkLocal: 169.254.0.0/16, [::ffff:169.254.0.0]/112, or fe80::/10.
    pub fn is_link_local(&self) -> bool {
        let a = &self.ip_address;
        if self.is_ipv4() {
            return a[0] == 169 && a[1] == 254;
        }
        if self.is_ipv4_mapped_ipv6() {
            return a[12] == 169 && a[13] == 254;
        }
        self.is_ipv6() && a[0] == 0xfe && a[1] & 0xc0 == 0x80
    }
}

/// ConvertIPv4ToIPv4MappedIPv6.
/// ParseURLHostnameToAddress: `hostname` as a URL's host spells an IP address: IPv6 in brackets, IPv4 without.
pub fn parse_url_hostname_to_address(hostname: &[u8]) -> Option<IpAddress> {
    if hostname.len() >= 2 && hostname[0] == b'[' && hostname[hostname.len() - 1] == b']' {
        return IpAddress::from_ip_literal(&hostname[1..hostname.len() - 1])
            .filter(IpAddress::is_ipv6);
    }
    IpAddress::from_ip_literal(hostname).filter(IpAddress::is_ipv4)
}

pub fn convert_ipv4_to_ipv4_mapped_ipv6(address: &IpAddress) -> IpAddress {
    assert!(address.is_ipv4(), "only an IPv4 address is mapped");
    IpAddress {
        ip_address: [IPV4_MAPPED_PREFIX.as_slice(), address.bytes()].concat(),
    }
}

/// ConvertIPv4MappedIPv6ToIPv4.
pub fn convert_ipv4_mapped_ipv6_to_ipv4(address: &IpAddress) -> IpAddress {
    assert!(
        address.is_ipv4_mapped_ipv6(),
        "only a mapped address is unmapped"
    );
    IpAddress {
        ip_address: address.bytes()[IPV4_MAPPED_PREFIX.len()..].to_vec(),
    }
}
