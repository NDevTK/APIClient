//! quiche/common/quiche_ip_address_test.cc at 0b2bc13f, case for case. The IPv6 case reads the in6_addr as
//! 16-bit words in host order on a little-endian host; it checks the same bytes here in network order.
//! glibc_presentation_forms is the port's own: inet_ntop's and inet_pton's edges, against glibc 2.39's answers.

use super::quiche_ip_address::{QuicheIpAddress, QuicheIpPrefix};
use super::quiche_ip_address_family::IpAddressFamily;

#[test]
fn ipv4() {
    let mut ip_address = QuicheIpAddress::default();
    assert!(!ip_address.is_initialized());

    assert!(ip_address.from_string("127.0.52.223"));
    assert!(ip_address.is_initialized());

    assert_eq!(IpAddressFamily::IP_V4, ip_address.address_family());
    assert!(ip_address.is_ipv4());
    assert!(!ip_address.is_ipv6());

    assert_eq!("127.0.52.223", ip_address.to_string());
    assert_eq!([127, 0, 52, 223], ip_address.get_ipv4());
}

#[test]
fn ipv6() {
    let mut ip_address = QuicheIpAddress::default();
    assert!(!ip_address.is_initialized());

    assert!(ip_address.from_string("fe80::1ff:fe23:4567"));
    assert!(ip_address.is_initialized());

    assert_eq!(IpAddressFamily::IP_V6, ip_address.address_family());
    assert!(!ip_address.is_ipv4());
    assert!(ip_address.is_ipv6());

    assert_eq!("fe80::1ff:fe23:4567", ip_address.to_string());
    assert_eq!(
        [
            0xfe, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0xff, 0xfe, 0x23,
            0x45, 0x67
        ],
        ip_address.get_ipv6()
    );

    assert_eq!(ip_address, ip_address.normalized());
    assert_eq!(ip_address, ip_address.dual_stacked());
}

#[test]
fn from_packed_string() {
    let mut loopback4 = QuicheIpAddress::default();
    let mut loopback6 = QuicheIpAddress::default();
    let loopback4_packed = b"\x7f\0\0\x01";
    let loopback6_packed = b"\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x01";
    assert!(loopback4.from_packed_string(loopback4_packed));
    assert!(loopback6.from_packed_string(loopback6_packed));
    assert_eq!(loopback4, QuicheIpAddress::loopback4());
    assert_eq!(loopback6, QuicheIpAddress::loopback6());
}

#[test]
fn mapped_address() {
    let mut ipv4_address = QuicheIpAddress::default();
    let mut mapped_address = QuicheIpAddress::default();

    assert!(ipv4_address.from_string("127.0.0.1"));
    assert!(mapped_address.from_string("::ffff:7f00:1"));

    assert_eq!(mapped_address, ipv4_address.dual_stacked());
    assert_eq!(ipv4_address, mapped_address.normalized());
}

#[test]
fn subnets() {
    let test_cases: [(&str, &str, u32, bool); 21] = [
        ("127.0.0.1", "127.0.0.2", 24, true),
        ("8.8.8.8", "127.0.0.1", 24, false),
        ("8.8.8.8", "127.0.0.1", 16, false),
        ("8.8.8.8", "127.0.0.1", 8, false),
        ("8.8.8.8", "127.0.0.1", 2, false),
        ("8.8.8.8", "127.0.0.1", 1, true),
        ("127.0.0.1", "127.0.0.128", 24, true),
        ("127.0.0.1", "127.0.0.128", 25, false),
        ("127.0.0.1", "127.0.0.127", 25, true),
        ("127.0.0.1", "127.0.0.0", 30, true),
        ("127.0.0.1", "127.0.0.1", 30, true),
        ("127.0.0.1", "127.0.0.2", 30, true),
        ("127.0.0.1", "127.0.0.3", 30, true),
        ("127.0.0.1", "127.0.0.4", 30, false),
        ("127.0.0.1", "127.0.0.2", 31, false),
        ("127.0.0.1", "127.0.0.0", 31, true),
        ("::1", "fe80::1", 8, false),
        ("::1", "fe80::1", 1, false),
        ("::1", "fe80::1", 0, true),
        ("fe80::1", "fe80::2", 126, true),
        ("fe80::1", "fe80::2", 127, false),
    ];

    for (address1_str, address2_str, subnet_size, same_subnet) in test_cases {
        let mut address1 = QuicheIpAddress::default();
        let mut address2 = QuicheIpAddress::default();
        assert!(address1.from_string(address1_str));
        assert!(address2.from_string(address2_str));
        assert_eq!(
            same_subnet,
            address1.in_same_subnet(&address2, subnet_size),
            "Addresses: {address1_str}, {address2_str}; subnet: /{subnet_size}"
        );
    }
}

#[test]
fn loopback_addresses() {
    let mut loopback4 = QuicheIpAddress::default();
    let mut loopback6 = QuicheIpAddress::default();
    assert!(loopback4.from_string("127.0.0.1"));
    assert!(loopback6.from_string("::1"));
    assert_eq!(loopback4, QuicheIpAddress::loopback4());
    assert_eq!(loopback6, QuicheIpAddress::loopback6());
}

/// Each row's bytes and presentation are glibc 2.39's (Ubuntu 2.39-0ubuntu8.12) inet_pton and inet_ntop, read
/// through Python's socket module; each refused string is one glibc's inet_pton refuses for both families.
#[test]
fn glibc_presentation_forms() {
    let presented: [(&str, &str, &str); 15] = [
        ("::", "00000000000000000000000000000000", "::"),
        ("::1", "00000000000000000000000000000001", "::1"),
        ("::2", "00000000000000000000000000000002", "::2"),
        ("::1.2.3.4", "00000000000000000000000001020304", "::1.2.3.4"),
        (
            "::ffff:1.2.3.4",
            "00000000000000000000ffff01020304",
            "::ffff:1.2.3.4",
        ),
        ("1::", "00010000000000000000000000000000", "1::"),
        (
            "1:0:0:2:0:0:0:3",
            "00010000000000020000000000000003",
            "1:0:0:2::3",
        ),
        (
            "1:0:2:0:3:0:4:0",
            "00010000000200000003000000040000",
            "1:0:2:0:3:0:4:0",
        ),
        (
            "0:0:1:0:0:0:0:0",
            "00000000000100000000000000000000",
            "0:0:1::",
        ),
        (
            "2001:db8::ffff:1.2.3.4",
            "20010db8000000000000ffff01020304",
            "2001:db8::ffff:102:304",
        ),
        (
            "::ffff:0:1.2.3.4",
            "0000000000000000ffff000001020304",
            "::ffff:0:102:304",
        ),
        (
            "1:2:3:4:5:6:7:8",
            "00010002000300040005000600070008",
            "1:2:3:4:5:6:7:8",
        ),
        (
            "0:0:0:0:0:1:0:0",
            "00000000000000000000000100000000",
            "::1:0:0",
        ),
        (
            "::fffe:1.2.3.4",
            "00000000000000000000fffe01020304",
            "::fffe:102:304",
        ),
        (
            "1:2:3:4:5:6:1.2.3.4",
            "00010002000300040005000601020304",
            "1:2:3:4:5:6:102:304",
        ),
    ];
    for (input, hex, output) in presented {
        let mut address = QuicheIpAddress::default();
        assert!(address.from_string(input), "{input}");
        let bytes: Vec<u8> = (0..16)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        assert_eq!(bytes, address.to_packed_string(), "{input}");
        assert_eq!(output, address.to_string(), "{input}");
    }

    let mut address = QuicheIpAddress::default();
    assert!(address.from_string("255.255.255.255"));
    assert_eq!(vec![255, 255, 255, 255], address.to_packed_string());
    assert!(address.from_string("0.0.0.0"));
    assert_eq!(vec![0, 0, 0, 0], address.to_packed_string());

    let refused = [
        "",
        ":",
        ":::",
        "1:::2",
        "::1::2",
        "12345::",
        "00000::",
        "1:2:3:4:5:6:7:8:9",
        "1:2:3:4:5:6:7::8",
        "1:2:3:4:5:6:7:8::",
        "::1.2.3",
        "::1.2.3.04",
        "::256.1.1.1",
        "::1:",
        ":1::",
        "1::2:",
        "g::",
        "::1.2.3.4:5",
        "1:2:3:4:5:6:7:1.2.3.4",
        "::1.2.3.4.5",
        "1:2:3:4:5:6::1.2.3.4",
        "01.2.3.4",
        "1.2.3",
        "1.2.3.4.5",
        "256.0.0.1",
        "1..2.3",
        "1.2.3.4.",
        ".1.2.3.4",
        "1.2.3.a",
        "00.1.2.3",
        "1.2.3.4 ",
    ];
    for input in refused {
        let mut address = QuicheIpAddress::loopback4();
        assert!(!address.from_string(input), "{input}");
        assert_eq!(QuicheIpAddress::loopback4(), address, "{input}");
    }

    // quiche hands inet_pton the string's c_str(), which a NUL ends.
    assert!(address.from_string("1.2.3.4\0junk"));
    assert_eq!(vec![1, 2, 3, 4], address.to_packed_string());
}

/// The port's own: QuicheIpPrefix, which quiche's test file does not reach.
#[test]
fn ip_prefix() {
    let loopback6 = QuicheIpPrefix::from_address(QuicheIpAddress::loopback6());
    assert_eq!(128, loopback6.prefix_length());
    assert_eq!("::1/128", loopback6.to_string());
    let net = QuicheIpPrefix::new(QuicheIpAddress::loopback4(), 8);
    assert_eq!("127.0.0.1/8", net.to_string());
    assert_eq!(QuicheIpAddress::loopback4(), net.address());
    assert_ne!(
        net,
        QuicheIpPrefix::from_address(QuicheIpAddress::loopback4())
    );
    assert_eq!(0, QuicheIpPrefix::default().prefix_length());
    assert_eq!("/0", QuicheIpPrefix::default().to_string());
}
