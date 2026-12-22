//! quiche/common/quiche_ip_address.cc at ac027f30: an IPv4 or IPv6 address, or none, and an address prefix.
//! quiche formats and parses addresses with the OS's inet_ntop and inet_pton; Chrome's Linux build reaches glibc's,
//! so their algorithms (glibc 2.39 resolv/inet_ntop.c and resolv/inet_pton.c) are ported below as this module's
//! own. AddressFamilyToInt is not ported: it hands the family to an OS call this crate does not make.

use std::fmt::{self, Write};

use super::quiche_ip_address_family::IpAddressFamily;

/// kMappedAddressPrefix: an IPv4-mapped IPv6 address's first 12 bytes (RFC 4291 §2.5.5.2 IPv4-Mapped IPv6
/// Address).
const MAPPED_ADDRESS_PREFIX: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff];

#[derive(Clone, Copy, Debug)]
pub struct QuicheIpAddress {
    /// The address in network byte order: its first 4 bytes for IPv4, all 16 for IPv6. Bytes past the family's
    /// size are what quiche's union would hold there, and nothing reads them as part of the address.
    address: [u8; QuicheIpAddress::MAX_ADDRESS_SIZE],
    family: IpAddressFamily,
}

impl Default for QuicheIpAddress {
    /// No address.
    fn default() -> Self {
        Self {
            address: [0; Self::MAX_ADDRESS_SIZE],
            family: IpAddressFamily::IP_UNSPEC,
        }
    }
}

impl QuicheIpAddress {
    pub const IPV4_ADDRESS_SIZE: usize = 32 / 8;
    pub const IPV6_ADDRESS_SIZE: usize = 128 / 8;
    pub const MAX_ADDRESS_SIZE: usize = Self::IPV6_ADDRESS_SIZE;

    /// 127.0.0.1.
    pub fn loopback4() -> Self {
        Self::from_ipv4([127, 0, 0, 1])
    }

    /// ::1.
    pub fn loopback6() -> Self {
        let mut address = [0; Self::IPV6_ADDRESS_SIZE];
        address[15] = 1;
        Self::from_ipv6(address)
    }

    /// 0.0.0.0.
    pub fn any4() -> Self {
        Self::from_ipv4([0; Self::IPV4_ADDRESS_SIZE])
    }

    /// ::.
    pub fn any6() -> Self {
        Self::from_ipv6([0; Self::IPV6_ADDRESS_SIZE])
    }

    /// The IPv4 address whose in_addr bytes, network order, are `ipv4_address`.
    pub fn from_ipv4(ipv4_address: [u8; Self::IPV4_ADDRESS_SIZE]) -> Self {
        let mut address = [0; Self::MAX_ADDRESS_SIZE];
        address[..Self::IPV4_ADDRESS_SIZE].copy_from_slice(&ipv4_address);
        Self {
            address,
            family: IpAddressFamily::IP_V4,
        }
    }

    /// The IPv6 address whose in6_addr bytes are `ipv6_address`.
    pub fn from_ipv6(ipv6_address: [u8; Self::IPV6_ADDRESS_SIZE]) -> Self {
        Self {
            address: ipv6_address,
            family: IpAddressFamily::IP_V6,
        }
    }

    pub fn is_initialized(&self) -> bool {
        self.family != IpAddressFamily::IP_UNSPEC
    }

    pub fn address_family(&self) -> IpAddressFamily {
        self.family
    }

    /// The address's bytes in network order: 4 for IPv4, 16 for IPv6, none without an address.
    pub fn to_packed_string(&self) -> Vec<u8> {
        self.packed().to_vec()
    }

    fn packed(&self) -> &[u8] {
        match self.family {
            IpAddressFamily::IP_V4 => &self.address[..Self::IPV4_ADDRESS_SIZE],
            IpAddressFamily::IP_V6 => &self.address[..Self::IPV6_ADDRESS_SIZE],
            IpAddressFamily::IP_UNSPEC => &[],
        }
    }

    /// The address with an IPv4-mapped IPv6 address ("::ffff:a.b.c.d") made IPv4; any other unchanged.
    pub fn normalized(&self) -> Self {
        if !self.is_ipv6() || self.address[..MAPPED_ADDRESS_PREFIX.len()] != MAPPED_ADDRESS_PREFIX {
            return *self;
        }
        let mut ipv4 = [0; Self::IPV4_ADDRESS_SIZE];
        ipv4.copy_from_slice(&self.address[MAPPED_ADDRESS_PREFIX.len()..]);
        Self::from_ipv4(ipv4)
    }

    /// The address an IPv6-aware context uses, normalized()'s opposite: an IPv4 address becomes its IPv4-mapped
    /// IPv6 address; any other is unchanged.
    pub fn dual_stacked(&self) -> Self {
        if !self.is_ipv4() {
            return *self;
        }
        let mut address = [0; Self::IPV6_ADDRESS_SIZE];
        address[..MAPPED_ADDRESS_PREFIX.len()].copy_from_slice(&MAPPED_ADDRESS_PREFIX);
        address[MAPPED_ADDRESS_PREFIX.len()..]
            .copy_from_slice(&self.address[..Self::IPV4_ADDRESS_SIZE]);
        Self::from_ipv6(address)
    }

    /// Becomes the address whose network-order bytes are `data`, 4 or 16 of them; false, unchanged, for any other
    /// length.
    pub fn from_packed_string(&mut self, data: &[u8]) -> bool {
        self.family = match data.len() {
            Self::IPV4_ADDRESS_SIZE => IpAddressFamily::IP_V4,
            Self::IPV6_ADDRESS_SIZE => IpAddressFamily::IP_V6,
            _ => return false,
        };
        self.address[..data.len()].copy_from_slice(data);
        true
    }

    /// Becomes the address `str` presents, read as IPv6 and then as IPv4 by inet_pton's rules; false, unchanged,
    /// when it is neither. quiche passes the string's c_str(), so a NUL ends it.
    pub fn from_string(&mut self, str: &str) -> bool {
        let src = str.as_bytes();
        let src = &src[..src.iter().position(|&b| b == 0).unwrap_or(src.len())];
        if let Some(ipv6) = inet_pton6(src) {
            *self = Self::from_ipv6(ipv6);
            return true;
        }
        if let Some(ipv4) = inet_pton4(src) {
            *self = Self::from_ipv4(ipv4);
            return true;
        }
        false
    }

    pub fn is_ipv4(&self) -> bool {
        self.family == IpAddressFamily::IP_V4
    }

    pub fn is_ipv6(&self) -> bool {
        self.family == IpAddressFamily::IP_V6
    }

    /// Whether the first `subnet_length` bits of this address and `other` agree. Asking of no address, or past
    /// the family's bits, is the caller's bug (a QUICHE_BUG), false on the release arm.
    pub fn in_same_subnet(&self, other: &Self, subnet_length: u32) -> bool {
        if !self.is_initialized() {
            apiclient_check::dfail!("Attempting to do subnet matching on undefined address");
            return false;
        }
        if (self.is_ipv4() && subnet_length > 32) || (self.is_ipv6() && subnet_length > 128) {
            apiclient_check::dfail!("Subnet mask is out of bounds");
            return false;
        }
        let bytes_to_check = (subnet_length / 8) as usize;
        let bits_to_check = subnet_length % 8;
        let (lhs, rhs) = (&self.address, &other.address);
        if lhs[..bytes_to_check] != rhs[..bytes_to_check] {
            return false;
        }
        if bits_to_check == 0 {
            return true;
        }
        debug_assert!(
            bytes_to_check < Self::MAX_ADDRESS_SIZE,
            "{bytes_to_check} whole bytes leave no byte for {bits_to_check} more bits"
        );
        let mask = 0xffu8 << (8 - bits_to_check);
        lhs[bytes_to_check] & mask == rhs[bytes_to_check] & mask
    }

    /// The IPv4 address's in_addr bytes, network order.
    pub fn get_ipv4(&self) -> [u8; Self::IPV4_ADDRESS_SIZE] {
        debug_assert!(self.is_ipv4(), "{:?} is not IPv4", self.family);
        let mut ipv4 = [0; Self::IPV4_ADDRESS_SIZE];
        ipv4.copy_from_slice(&self.address[..Self::IPV4_ADDRESS_SIZE]);
        ipv4
    }

    /// The IPv6 address's in6_addr bytes.
    pub fn get_ipv6(&self) -> [u8; Self::IPV6_ADDRESS_SIZE] {
        debug_assert!(self.is_ipv6(), "{:?} is not IPv6", self.family);
        self.address
    }
}

/// Addresses of one family with the same bytes; any two without an address are equal.
impl PartialEq for QuicheIpAddress {
    fn eq(&self, other: &Self) -> bool {
        self.family == other.family && self.packed() == other.packed()
    }
}

impl Eq for QuicheIpAddress {}

/// ToString: inet_ntop's presentation of the address, or nothing without one.
impl fmt::Display for QuicheIpAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.family {
            IpAddressFamily::IP_V4 => f.write_str(&inet_ntop4(&self.get_ipv4())),
            IpAddressFamily::IP_V6 => f.write_str(&inet_ntop6(&self.address)),
            IpAddressFamily::IP_UNSPEC => Ok(()),
        }
    }
}

/// An address and how many of its leading bits name a network.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct QuicheIpPrefix {
    address: QuicheIpAddress,
    prefix_length: u8,
}

impl QuicheIpPrefix {
    /// The prefix holding just `address`: all of its bits, or none without an address.
    pub fn from_address(address: QuicheIpAddress) -> Self {
        let prefix_length = match address.address_family() {
            IpAddressFamily::IP_V6 => QuicheIpAddress::IPV6_ADDRESS_SIZE * 8,
            IpAddressFamily::IP_V4 => QuicheIpAddress::IPV4_ADDRESS_SIZE * 8,
            IpAddressFamily::IP_UNSPEC => 0,
        } as u8;
        Self {
            address,
            prefix_length,
        }
    }

    /// The first `prefix_length` bits of `address`, at most the family's bits.
    pub fn new(address: QuicheIpAddress, prefix_length: u8) -> Self {
        let longest = Self::from_address(address).prefix_length;
        debug_assert!(
            prefix_length <= longest,
            "prefix_length {prefix_length} cannot be longer than the size of the IP address, {longest}"
        );
        Self {
            address,
            prefix_length,
        }
    }

    pub fn address(&self) -> QuicheIpAddress {
        self.address
    }

    pub fn prefix_length(&self) -> u8 {
        self.prefix_length
    }
}

/// ToString: "address/length".
impl fmt::Display for QuicheIpPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix_length)
    }
}

/// glibc's inet_ntop4: dotted decimal.
fn inet_ntop4(src: &[u8; 4]) -> String {
    format!("{}.{}.{}.{}", src[0], src[1], src[2], src[3])
}

/// glibc's inet_ntop6: eight 16-bit groups in lowercase hex, the longest run of two or more zero groups (the first
/// of equal runs) shortened to "::", and the last 32 bits in dotted decimal after a 96-bit zero prefix or the
/// IPv4-mapped prefix.
fn inet_ntop6(src: &[u8; 16]) -> String {
    let words: [u16; 8] = std::array::from_fn(|i| u16::from_be_bytes([src[2 * i], src[2 * i + 1]]));
    let mut best: Option<(usize, usize)> = None;
    let mut cur: Option<(usize, usize)> = None;
    for (i, &word) in words.iter().enumerate() {
        if word == 0 {
            cur = Some(cur.map_or((i, 1), |(base, len)| (base, len + 1)));
        } else if let Some(run) = cur.take()
            && best.is_none_or(|(_, len)| run.1 > len)
        {
            best = Some(run);
        }
    }
    if let Some(run) = cur
        && best.is_none_or(|(_, len)| run.1 > len)
    {
        best = Some(run);
    }
    let best = best.filter(|&(_, len)| len >= 2);

    let mut out = String::new();
    for (i, &word) in words.iter().enumerate() {
        if let Some((base, len)) = best
            && (base..base + len).contains(&i)
        {
            if i == base {
                out.push(':');
            }
            continue;
        }
        if i != 0 {
            out.push(':');
        }
        if i == 6
            && let Some((0, len)) = best
            && (len == 6 || (len == 5 && words[5] == 0xffff))
        {
            out.push_str(&inet_ntop4(&[src[12], src[13], src[14], src[15]]));
            break;
        }
        write!(out, "{word:x}").expect("a String takes any write");
    }
    if let Some((base, len)) = best
        && base + len == words.len()
    {
        out.push(':');
    }
    out
}

/// glibc's inet_pton4: exactly four dotted decimal octets, each at most 255 and without a leading zero.
pub(crate) fn inet_pton4(src: &[u8]) -> Option<[u8; 4]> {
    let mut tmp = [0u8; 4];
    let mut tp = 0;
    let mut saw_digit = false;
    let mut octets = 0;
    for &ch in src {
        if ch.is_ascii_digit() {
            let new = u32::from(tmp[tp]) * 10 + u32::from(ch - b'0');
            if saw_digit && tmp[tp] == 0 {
                return None;
            }
            tmp[tp] = u8::try_from(new).ok()?;
            if !saw_digit {
                octets += 1;
                if octets > 4 {
                    return None;
                }
                saw_digit = true;
            }
        } else if ch == b'.' && saw_digit {
            if octets == 4 {
                return None;
            }
            tp += 1;
            saw_digit = false;
        } else {
            return None;
        }
    }
    (octets == 4).then_some(tmp)
}

/// glibc's inet_pton6 (RFC 4291 §2.2 Text Representation of Addresses): up to eight groups of one to four hex
/// digits, at most one "::" standing for one or more zero groups, and optionally a dotted quad as the last 32 bits.
pub(crate) fn inet_pton6(src: &[u8]) -> Option<[u8; 16]> {
    const ENDP: usize = 16;
    let mut tmp = [0u8; ENDP];
    let mut tp = 0;
    let mut colonp = None;
    let mut i = 0;
    // A leading "::" is one colon here and one in the loop.
    match src {
        [] | [b':'] => return None,
        [b':', second, ..] if *second != b':' => return None,
        [b':', ..] => i = 1,
        _ => {}
    }
    let mut curtok = i;
    let mut xdigits_seen = 0;
    let mut val = 0u16;
    while i < src.len() {
        let ch = src[i];
        i += 1;
        if let Some(digit) = char::from(ch).to_digit(16) {
            if xdigits_seen == 4 {
                return None;
            }
            val = (val << 4) | digit as u16;
            xdigits_seen += 1;
            continue;
        }
        if ch == b':' {
            curtok = i;
            if xdigits_seen == 0 {
                if colonp.is_some() {
                    return None;
                }
                colonp = Some(tp);
                continue;
            } else if i == src.len() {
                return None;
            }
            if tp + 2 > ENDP {
                return None;
            }
            tmp[tp..tp + 2].copy_from_slice(&val.to_be_bytes());
            tp += 2;
            xdigits_seen = 0;
            val = 0;
            continue;
        }
        if ch == b'.'
            && tp + 4 <= ENDP
            && let Some(ipv4) = inet_pton4(&src[curtok..])
        {
            tmp[tp..tp + 4].copy_from_slice(&ipv4);
            tp += 4;
            xdigits_seen = 0;
            break;
        }
        return None;
    }
    if xdigits_seen > 0 {
        if tp + 2 > ENDP {
            return None;
        }
        tmp[tp..tp + 2].copy_from_slice(&val.to_be_bytes());
        tp += 2;
    }
    if let Some(colonp) = colonp {
        // "::" stands for at least one zero group.
        if tp == ENDP {
            return None;
        }
        let n = tp - colonp;
        tmp.copy_within(colonp..tp, ENDP - n);
        tmp[colonp..ENDP - n].fill(0);
        tp = ENDP;
    }
    (tp == ENDP).then_some(tmp)
}
