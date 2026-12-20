//! quiche/common/quiche_socket_address_test.cc at 0b2bc13f, case for case. The sockaddr cases build a
//! std::net::SocketAddr, the port's OS socket address, so FromSockaddrIPv4 and FromSockaddrIPv6 each check the
//! one constructor. Not ported: FromSocket, which binds a UDP socket, as FromSocket itself is not.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};

use super::quiche_ip_address::QuicheIpAddress;
use super::quiche_socket_address::QuicheSocketAddress;

#[test]
fn uninitialized() {
    let uninitialized = QuicheSocketAddress::default();
    assert!(!uninitialized.is_initialized());
}

#[test]
fn explicit_construction() {
    let ipv4_address = QuicheSocketAddress::new(QuicheIpAddress::loopback4(), 443);
    let ipv6_address = QuicheSocketAddress::new(QuicheIpAddress::loopback6(), 443);
    assert!(ipv4_address.is_initialized());
    assert_eq!("127.0.0.1:443", ipv4_address.to_string());
    assert_eq!("[::1]:443", ipv6_address.to_string());
    assert_eq!(QuicheIpAddress::loopback4(), ipv4_address.host());
    assert_eq!(QuicheIpAddress::loopback6(), ipv6_address.host());
    assert_eq!(443, ipv4_address.port());
}

#[test]
fn output_to_stream() {
    let ipv4_address = QuicheSocketAddress::new(QuicheIpAddress::loopback4(), 443);
    assert_eq!("127.0.0.1:443", format!("{ipv4_address}"));
}

#[test]
fn from_sockaddr_ipv4() {
    let address = SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::from(QuicheIpAddress::loopback4().get_ipv4()),
        443,
    ));
    assert_eq!(
        "127.0.0.1:443",
        QuicheSocketAddress::from_socket_addr(&address).to_string()
    );
}

#[test]
fn from_sockaddr_ipv6() {
    let address = SocketAddr::V6(SocketAddrV6::new(
        Ipv6Addr::from(QuicheIpAddress::loopback6().get_ipv6()),
        443,
        0,
        0,
    ));
    assert_eq!(
        "[::1]:443",
        QuicheSocketAddress::from_socket_addr(&address).to_string()
    );
}

#[test]
fn to_sockaddr_ipv4() {
    let address = QuicheSocketAddress::new(QuicheIpAddress::loopback4(), 443).generic_address();
    let Some(SocketAddr::V4(v4)) = address else {
        panic!("{address:?} is not an IPv4 socket address");
    };
    assert_eq!(
        QuicheIpAddress::loopback4(),
        QuicheIpAddress::from_ipv4(v4.ip().octets())
    );
    assert_eq!(443, v4.port());
}

#[test]
fn normalize() {
    let mut dual_stacked = QuicheIpAddress::default();
    assert!(dual_stacked.from_string("::ffff:127.0.0.1"));
    assert!(dual_stacked.is_ipv6());
    let not_normalized = QuicheSocketAddress::new(dual_stacked, 443);
    let normalized = not_normalized.normalized();
    assert_eq!("[::ffff:127.0.0.1]:443", not_normalized.to_string());
    assert_eq!("127.0.0.1:443", normalized.to_string());
}
