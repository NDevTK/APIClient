//! net/base/ip_address_unittest.cc at 159.0.8154.112: the cases for what this port has, AssignFromIPLiteral,
//! ToString, IsLoopback, IsPubliclyRoutable, IsIPv4MappedIPv6, the IPv4-mapped conversions and ParseURLHostnameToAddress. Tables are (address, is_reserved),
//! extracted from the file.

use super::ip_address::{
    IpAddress, convert_ipv4_mapped_ipv6_to_ipv4, convert_ipv4_to_ipv4_mapped_ipv6,
    parse_url_hostname_to_address,
};

#[rustfmt::skip]
const PUBLICLY_ROUTABLE_IPV4: &[(&[u8], bool)] = &[
    (b"0.0.0.0", true),
    (b"0.255.255.255", true),
    (b"1.0.0.0", false),
    (b"9.255.255.255", false),
    (b"10.0.0.0", true),
    (b"10.255.255.255", true),
    (b"11.0.0.0", false),
    (b"100.63.255.255", false),
    (b"100.64.0.0", true),
    (b"100.127.255.255", true),
    (b"100.128.0.0", false),
    (b"126.255.255.255", false),
    (b"127.0.0.0", true),
    (b"127.255.255.255", true),
    (b"128.0.0.0", false),
    (b"169.253.255.255", false),
    (b"169.254.0.0", true),
    (b"169.254.255.255", true),
    (b"169.255.0.0", false),
    (b"172.15.255.255", false),
    (b"172.16.0.0", true),
    (b"172.31.255.255", true),
    (b"172.32.0.0", false),
    (b"191.255.255.255", false),
    (b"192.0.0.0", true),
    (b"192.0.0.255", true),
    (b"192.0.1.0", false),
    (b"192.0.1.255", false),
    (b"192.0.2.0", true),
    (b"192.0.2.255", true),
    (b"192.0.3.0", false),
    (b"192.31.195.255", false),
    (b"192.31.196.0", false),
    (b"192.31.196.255", false),
    (b"192.32.197.0", false),
    (b"192.52.192.255", false),
    (b"192.52.193.0", false),
    (b"192.52.193.255", false),
    (b"192.52.194.0", false),
    (b"192.88.98.255", false),
    (b"192.88.99.0", true),
    (b"192.88.99.255", true),
    (b"192.88.100.0", false),
    (b"192.167.255.255", false),
    (b"192.168.0.0", true),
    (b"192.168.255.255", true),
    (b"192.169.0.0", false),
    (b"192.175.47.255", false),
    (b"192.175.48.0", false),
    (b"192.175.48.255", false),
    (b"192.175.49.0", false),
    (b"198.17.255.255", false),
    (b"198.18.0.0", true),
    (b"198.19.255.255", true),
    (b"198.20.0.0", false),
    (b"198.51.99.255", false),
    (b"198.51.100.0", true),
    (b"198.51.100.255", true),
    (b"198.51.101.0", false),
    (b"203.0.112.255", false),
    (b"203.0.113.0", true),
    (b"203.0.113.255", true),
    (b"203.0.114.0", false),
    (b"223.255.255.255", false),
    (b"224.0.0.0", true),
    (b"255.255.255.255", true),
];

#[rustfmt::skip]
const PUBLICLY_ROUTABLE_IPV6: &[(&[u8], bool)] = &[
    (b"0:0:0:0:0:0:0:0", true),
    (b"ff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"100:0:0:0:0:0:0:0", true),
    (b"1ff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"200:0:0:0:0:0:0:0", true),
    (b"3ff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"400:0:0:0:0:0:0:0", true),
    (b"7ff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"800:0:0:0:0:0:0:0", true),
    (b"fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"1000:0:0:0:0:0:0:0", true),
    (b"1fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"2000:0:0:0:0:0:0:0", false),
    (b"3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", false),
    (b"4000:0:0:0:0:0:0:0", true),
    (b"5fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"6000:0:0:0:0:0:0:0", true),
    (b"7fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"8000:0:0:0:0:0:0:0", true),
    (b"9fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"c000:0:0:0:0:0:0:0", true),
    (b"dfff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"e000:0:0:0:0:0:0:0", true),
    (b"efff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"f000:0:0:0:0:0:0:0", true),
    (b"f7ff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"f800:0:0:0:0:0:0:0", true),
    (b"fbff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"fc00:0:0:0:0:0:0:0", true),
    (b"fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"fe00:0:0:0:0:0:0:0", true),
    (b"fe7f:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"fe80:0:0:0:0:0:0:0", true),
    (b"febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"fec0:0:0:0:0:0:0:0", true),
    (b"feff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", true),
    (b"ff00:0:0:0:0:0:0:0", false),
    (b"ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", false),
];

#[test]
fn is_publicly_routable_ipv4() {
    for &(literal, is_reserved) in PUBLICLY_ROUTABLE_IPV4 {
        let mut address = IpAddress::default();
        assert!(address.assign_from_ip_literal(literal));
        assert!(address.is_valid());
        assert_eq!(address.is_publicly_routable(), !is_reserved, "{literal:?}");
        let mapped_address = convert_ipv4_to_ipv4_mapped_ipv6(&address);
        assert_eq!(
            mapped_address.is_publicly_routable(),
            !is_reserved,
            "{literal:?} mapped"
        );
    }
}

#[test]
fn is_publicly_routable_ipv6() {
    let mut address = IpAddress::default();
    for &(literal, is_reserved) in PUBLICLY_ROUTABLE_IPV6 {
        assert!(address.assign_from_ip_literal(literal));
        assert_eq!(address.is_publicly_routable(), !is_reserved, "{literal:?}");
    }
}

#[test]
fn assign_from_ip_literal_fail_parse() {
    let mut address = IpAddress::default();
    for literal in [
        b"bad value".as_slice(),
        b"bad:value",
        b"",
        b"192.168.0.1:30",
        b"  192.168.0.1  ",
        b"[::1]",
    ] {
        assert!(!address.assign_from_ip_literal(literal), "{literal:?}");
    }
}

#[test]
fn assign_from_ip_literal_reset_on_failure() {
    let mut address = IpAddress::from_bytes(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert!(address.is_valid());
    assert!(!address.is_empty());
    assert!(!address.assign_from_ip_literal(b"bad value"));
    assert!(!address.is_valid());
    assert!(address.is_empty());
}

#[test]
fn assign_from_ip_literal_ipv4_and_ipv6() {
    let mut address = IpAddress::default();
    assert!(address.assign_from_ip_literal(b"192.168.0.1"));
    assert_eq!(address.bytes(), [192, 168, 0, 1]);
    assert!(address.assign_from_ip_literal(b"1:abcd::3:4:ff"));
    assert_eq!(
        address.bytes(),
        [0, 1, 171, 205, 0, 0, 0, 0, 0, 0, 0, 3, 0, 4, 0, 255]
    );
}

#[test]
fn is_ipv4_mapped_ipv6() {
    assert!(!IpAddress::from_bytes(&[192, 168, 0, 1]).is_ipv4_mapped_ipv6());
    assert!(
        !IpAddress::from_bytes(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1])
            .is_ipv4_mapped_ipv6()
    );
    assert!(
        IpAddress::from_bytes(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 1, 1, 0, 1])
            .is_ipv4_mapped_ipv6()
    );
}

#[test]
fn convert_ipv4_mapped_ipv6_to_ipv4_case() {
    let mut ipv4mapped_address = IpAddress::default();
    assert!(ipv4mapped_address.assign_from_ip_literal(b"::ffff:c0a8:1"));
    assert_eq!(
        convert_ipv4_mapped_ipv6_to_ipv4(&ipv4mapped_address),
        IpAddress::from_bytes(&[192, 168, 0, 1])
    );
}

#[test]
fn is_loopback() {
    let literal = |s: &[u8]| IpAddress::from_ip_literal(s).expect("a literal");
    assert!(literal(b"127.0.0.1").is_loopback());
    assert!(!literal(b"128.0.0.1").is_loopback());
    assert!(literal(b"::1").is_loopback());
    assert!(!literal(b"::2").is_loopback());
    assert!(!literal(b"1::1").is_loopback());
    assert!(!IpAddress::default().is_loopback());
}

#[test]
fn parse_url_hostname_to_address_fail_parse() {
    for bad in [
        &b"bad value"[..],
        b"bad:value",
        b"",
        b"192.168.0.1:30",
        b"  192.168.0.1  ",
        b"::1",
        b"[192.169.0.1]",
        b"[]",
    ] {
        assert_eq!(parse_url_hostname_to_address(bad), None, "{bad:?}");
    }
}

#[test]
fn parse_url_hostname_to_address_ipv4() {
    let address = parse_url_hostname_to_address(b"192.168.0.1").expect("an IPv4 host");
    assert_eq!(address.bytes(), [192, 168, 0, 1]);
}

#[test]
fn parse_url_hostname_to_address_ipv6() {
    let address = parse_url_hostname_to_address(b"[1:abcd::3:4:ff]").expect("an IPv6 host");
    assert_eq!(
        address.bytes(),
        [0, 1, 171, 205, 0, 0, 0, 0, 0, 0, 0, 3, 0, 4, 0, 255]
    );
}

#[test]
fn to_string() {
    assert_eq!(IpAddress::from_bytes(&[0, 0, 0, 0]).to_string(), "0.0.0.0");
    assert_eq!(
        IpAddress::from_bytes(&[192, 168, 0, 1]).to_string(),
        "192.168.0.1"
    );
    let mut address2 = [0u8; 16];
    address2[..4].copy_from_slice(&[0xFE, 0xDC, 0xBA, 0x98]);
    assert_eq!(IpAddress::from_bytes(&address2).to_string(), "fedc:ba98::");
    // An invalid address is written as nothing.
    assert_eq!(IpAddress::from_bytes(&[0, 0]).to_string(), "");
    assert_eq!(IpAddress::default().to_string(), "");
}
