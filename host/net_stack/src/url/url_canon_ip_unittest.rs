//! url/url_canon_unittest.cc at 159.0.8154.112: the IPv4, IPv6 and IPEmpty cases, case for case. Each case's
//! 16-bit input is the same text as its 8-bit one, so it is read again as UTF-16.

use super::third_party::mozilla::url_parse::Component;
use super::url_canon_internal::CanonChar;
use super::url_canon_ip::{CanonHostInfo, Family, canonicalize_ip_address};

/// IPAddressCase without its 16-bit input: input, expected output, its (begin, len), the family, the IPv4
/// component count and the address in upper-case hex.
type IpAddressCase = (
    &'static [u8],
    &'static str,
    Component,
    Family,
    i32,
    &'static str,
);

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// The loop both tests run: the family and address always, the output and its range only for `family`.
fn run(cases: &[IpAddressCase], family: Family) {
    for case in cases {
        run_case(case.0, case, family);
        if let Ok(text) = std::str::from_utf8(case.0) {
            run_case(&text.encode_utf16().collect::<Vec<u16>>(), case, family);
        }
    }
}

fn run_case<C: CanonChar>(input: &[C], case: &IpAddressCase, family: Family) {
    {
        let &(_, expected, component, expected_family, num_ipv4_components, address_hex) = case;
        let mut output = Vec::new();
        let mut host_info = CanonHostInfo::default();
        canonicalize_ip_address(input, &mut output, &mut host_info);
        assert_eq!(host_info.family, expected_family, "{input:?}");
        assert_eq!(
            hex_encode(host_info.address_span()),
            address_hex,
            "{input:?}"
        );
        if host_info.family == family {
            assert_eq!(output, expected.as_bytes(), "{input:?}");
            assert_eq!(host_info.out_host, component, "{input:?}");
            if family == Family::Ipv4 {
                assert_eq!(
                    host_info.num_ipv4_components, num_ipv4_components,
                    "{input:?}"
                );
            }
        }
    }
}

#[rustfmt::skip]
const IPV4_CASES: &[IpAddressCase] = &[
    (b"", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b".", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"192.168.0.1", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 4, "C0A80001"),
    (b"0300.0250.00.01", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 4, "C0A80001"),
    (b"0xC0.0Xa8.0x0.0x1", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 4, "C0A80001"),
    (b"192.168.9.com", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"19a.168.0.1", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"19a.168.0.1.", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0308.0250.00.01", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0308.0250.00.01.", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0xCG.0xA8.0x0.0x1", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0xCG.0xA8.0x0.0x1.", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"19.168.0.1a", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"0xC.0xA8.0x0.0x1G", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"19a.168.0.1..", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"0308.0250.00.01..", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"0xCG.0xA8.0x0.0x1..", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"1.2.3.08", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"1.2.3.08.", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192", "0.0.0.192", Component::new(0, 9), Family::Ipv4, 1, "000000C0"),
    (b"0xC0a80001", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 1, "C0A80001"),
    (b"030052000001", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 1, "C0A80001"),
    (b"000030052000001", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 1, "C0A80001"),
    (b"192.168", "192.0.0.168", Component::new(0, 11), Family::Ipv4, 2, "C00000A8"),
    (b"192.0x00A80001", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 2, "C0A80001"),
    (b"0xc0.052000001", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 2, "C0A80001"),
    (b"192.168.1", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 3, "C0A80001"),
    (b"192.168.0.0.1", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192.168.0.1.", "192.168.0.1", Component::new(0, 11), Family::Ipv4, 4, "C0A80001"),
    (b"192.168.0.1. hello", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"192.168.0.1..", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"192.168..1", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192.168..1.", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0x100.0", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0x100.0.0", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0x100.0.0.0", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0.0x100.0.0", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0.0.0x100.0", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0.0.0.0x100", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0.0.0x10000", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0.0x1000000", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0x100000000", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0xFF.0", "255.0.0.0", Component::new(0, 9), Family::Ipv4, 2, "FF000000"),
    (b"0xFF.0.0", "255.0.0.0", Component::new(0, 9), Family::Ipv4, 3, "FF000000"),
    (b"0xFF.0.0.0", "255.0.0.0", Component::new(0, 9), Family::Ipv4, 4, "FF000000"),
    (b"0.0xFF.0.0", "0.255.0.0", Component::new(0, 9), Family::Ipv4, 4, "00FF0000"),
    (b"0.0.0xFF.0", "0.0.255.0", Component::new(0, 9), Family::Ipv4, 4, "0000FF00"),
    (b"0.0.0.0xFF", "0.0.0.255", Component::new(0, 9), Family::Ipv4, 4, "000000FF"),
    (b"0.0.0xFFFF", "0.0.255.255", Component::new(0, 11), Family::Ipv4, 3, "0000FFFF"),
    (b"0.0xFFFFFF", "0.255.255.255", Component::new(0, 13), Family::Ipv4, 2, "00FFFFFF"),
    (b"0xFFFFFFFF", "255.255.255.255", Component::new(0, 15), Family::Ipv4, 1, "FFFFFFFF"),
    (b"276.256.0xf1a2.077777", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192.168.0.257", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192.168.0xa20001", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192.015052000001", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0X12C0a80001", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"276.1.2", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"255.255.255.255.255", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"256.256.256.256.256", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"192.168.0.1 hello", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"0000000000000300.0x00000000000000fF.00000000000000001", "192.255.0.1", Component::new(0, 11), Family::Ipv4, 3, "C0FF0001"),
    (b"0000000000000300.0xffffffffFFFFFFFF.3022415481470977", "", Component::new(0, 11), Family::Broken, -1, ""),
    (b"00000000000000000001", "0.0.0.1", Component::new(0, 7), Family::Ipv4, 1, "00000001"),
    (b"0000000000000000100000000000000001", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"0.0.0.000000000000000000z", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"0.0.0.100000000000000000z", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"0.00.0x.0x0", "0.0.0.0", Component::new(0, 7), Family::Ipv4, 4, "00000000"),
    (b"1.2.3.\xF0\x9F\x92\xA9", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"1.2.3.4\xF0\x9F\x92\xA9", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"1.2.3.0x\xF0\x9F\x92\xA9", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"1.2.3.0\xF0\x9F\x92\xA9", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b"1.2.\xF0\x9F\x92\xA9.4", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"1.2.3\xF0\x9F\x92\xA9.4", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"1.2.0x\xF0\x9F\x92\xA9.4", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"1.2.0\xF0\x9F\x92\xA9.4", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"\xF0\x9F\x92\xA9.2.3.4", "", Component::new(0, -1), Family::Broken, -1, ""),
];

#[rustfmt::skip]
const IPV6_CASES: &[IpAddressCase] = &[
    (b"", "", Component::new(0, -1), Family::Neutral, -1, ""),
    (b":", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[:", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b":]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[:]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"2001:db8::1", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[2001:db8::1", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"2001:db8::1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::]", "[::]", Component::new(0, 4), Family::Ipv6, -1, "00000000000000000000000000000000"),
    (b"[::1]", "[::1]", Component::new(0, 5), Family::Ipv6, -1, "00000000000000000000000000000001"),
    (b"[1::]", "[1::]", Component::new(0, 5), Family::Ipv6, -1, "00010000000000000000000000000000"),
    (b"[000:01:02:003:004:5:6:007]", "[0:1:2:3:4:5:6:7]", Component::new(0, 17), Family::Ipv6, -1, "00000001000200030004000500060007"),
    (b"[A:b:c:DE:fF:0:1:aC]", "[a:b:c:de:ff:0:1:ac]", Component::new(0, 20), Family::Ipv6, -1, "000A000B000C00DE00FF0000000100AC"),
    (b"[1:0:0:2::3:0]", "[1::2:0:0:3:0]", Component::new(0, 14), Family::Ipv6, -1, "00010000000000020000000000030000"),
    (b"[1::2:0:0:3:0]", "[1::2:0:0:3:0]", Component::new(0, 14), Family::Ipv6, -1, "00010000000000020000000000030000"),
    (b"[::192.168.0.1]", "[::c0a8:1]", Component::new(0, 10), Family::Ipv6, -1, "000000000000000000000000C0A80001"),
    (b"[::ffff:192.168.0.1]", "[::ffff:c0a8:1]", Component::new(0, 15), Family::Ipv6, -1, "00000000000000000000FFFFC0A80001"),
    (b"[::eeee:192.168.0.1]", "[::eeee:c0a8:1]", Component::new(0, 15), Family::Ipv6, -1, "00000000000000000000EEEEC0A80001"),
    (b"[2001::192.168.0.1]", "[2001::c0a8:1]", Component::new(0, 14), Family::Ipv6, -1, "200100000000000000000000C0A80001"),
    (b"[1:2:192.168.0.1:5:6]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::ffff:192.1.2]", "[::ffff:c001:2]", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::ffff:192.1]", "[::ffff:c000:1]", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::ffff:192.1.2.3.4]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::ffff:0xC0.0Xa8.0x0.0x1]", "[::ffff:c0a8:1]", Component::new(0, 15), Family::Ipv6, -1, "00000000000000000000FFFFC0A80001"),
    (b"[0:0::0:0:8]", "[::8]", Component::new(0, 5), Family::Ipv6, -1, "00000000000000000000000000000008"),
    (b"[2001:db8::1]", "[2001:db8::1]", Component::new(0, 13), Family::Ipv6, -1, "20010DB8000000000000000000000001"),
    (b"[2001::db8::1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[2001:db8:::1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[:::]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[2001::.com]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::192.168.0.0.1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::ffff:192.168.0.0.1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1:2:3:4:5:6:7:8:9]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[0:0:0:0:0:0:0:192.168.0.1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1:2:3:4:5:6::192.168.0.1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1:2:3:4:5:6::8]", "[1:2:3:4:5:6:0:8]", Component::new(0, 17), Family::Ipv6, -1, "00010002000300040005000600000008"),
    (b"[1:2:3:4:5:6:7:8:]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1:2:3:4:5:6:192.168.0.1:]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[-1:2:3:4:5:6:7:8]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1::%1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1::%eth0]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[1::%]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[%]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::%:]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[:0:0::0:0:8]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[0:0::0:0:8:]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[:0:0::0:0:8:]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::192.168..1]", "", Component::new(0, -1), Family::Broken, -1, ""),
    (b"[::1 hello]", "", Component::new(0, -1), Family::Broken, -1, ""),
];

#[test]
fn ipv4() {
    run(IPV4_CASES, Family::Ipv4);
}

#[test]
fn ipv6() {
    run(IPV6_CASES, Family::Ipv6);
}

#[test]
fn ip_empty() {
    let mut output = Vec::new();
    let mut host_info = CanonHostInfo::default();
    canonicalize_ip_address(b"", &mut output, &mut host_info);
    assert!(!host_info.is_ip_address());
}

/// This port's own: an embedded IPv4 address with a trailing dot is not part of an IPv6 address, which
/// IPv4AddressToNumber alone would accept.
#[test]
fn ipv6_embedded_ipv4_trailing_dot() {
    let mut output = Vec::new();
    let mut host_info = CanonHostInfo::default();
    canonicalize_ip_address(b"[::1.2.3.4.]", &mut output, &mut host_info);
    assert_eq!(host_info.family, Family::Broken);
    canonicalize_ip_address(b"[::1.2.3.4]", &mut output, &mut host_info);
    assert_eq!(host_info.family, Family::Ipv6);
}
