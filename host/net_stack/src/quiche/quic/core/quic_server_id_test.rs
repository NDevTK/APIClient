//! quiche/quic/core/quic_server_id_test.cc at ac027f30, case for case. QuicServerIdHash is the derived Hash
//! over the fields absl::Hash combines, through std's hasher.

use std::hash::{BuildHasher, RandomState};

use super::quic_server_id::QuicServerId;

#[test]
fn constructor() {
    let google_server_id = QuicServerId::new("google.com", 10);
    assert_eq!("google.com", google_server_id.host());
    assert_eq!(10, google_server_id.port());

    let private_server_id = QuicServerId::new("mail.google.com", 12);
    assert_eq!("mail.google.com", private_server_id.host());
    assert_eq!(12, private_server_id.port());
}

#[test]
#[allow(clippy::eq_op, reason = "LessThan asks a < a")]
fn less_than() {
    let a_10_https = QuicServerId::new("a.com", 10);
    let a_11_https = QuicServerId::new("a.com", 11);
    let b_10_https = QuicServerId::new("b.com", 10);
    let b_11_https = QuicServerId::new("b.com", 11);

    // Host and port the same on both sides.
    assert!(!(a_10_https < a_10_https));
    assert!(a_10_https < a_11_https);

    // Host or port different on the two sides.
    assert!(a_10_https < a_11_https);
    assert!(a_10_https < b_10_https);
    assert!(a_10_https < b_11_https);
    assert!(!(a_11_https < a_10_https));
    assert!(!(a_11_https < b_10_https));
    assert!(a_11_https < b_11_https);
    assert!(!(b_10_https < a_10_https));
    assert!(b_10_https < a_11_https);
    assert!(b_10_https < b_11_https);
    assert!(!(b_11_https < a_10_https));
    assert!(!(b_11_https < a_11_https));
    assert!(!(b_11_https < b_10_https));
}

#[test]
fn equals() {
    let a_10_https = QuicServerId::new("a.com", 10);
    let a_11_https = QuicServerId::new("a.com", 11);
    let b_10_https = QuicServerId::new("b.com", 10);
    let b_11_https = QuicServerId::new("b.com", 11);

    assert_ne!(a_10_https.cache_key(), a_11_https.cache_key());
    assert_ne!(a_10_https.cache_key(), b_10_https.cache_key());
    assert_ne!(a_10_https.cache_key(), b_11_https.cache_key());
    assert_ne!(a_10_https, a_11_https);
    assert_ne!(a_10_https, b_10_https);
    assert_ne!(a_10_https, b_11_https);

    let new_a_10_https = QuicServerId::new("a.com", 10);
    let new_a_11_https = QuicServerId::new("a.com", 11);
    let new_b_10_https = QuicServerId::new("b.com", 10);
    let new_b_11_https = QuicServerId::new("b.com", 11);

    assert_eq!(new_a_10_https.cache_key(), a_10_https.cache_key());
    assert_eq!(new_a_11_https.cache_key(), a_11_https.cache_key());
    assert_eq!(new_b_10_https.cache_key(), b_10_https.cache_key());
    assert_eq!(new_b_11_https.cache_key(), b_11_https.cache_key());
    assert_eq!(new_a_10_https, a_10_https);
    assert_eq!(new_a_11_https, a_11_https);
    assert_eq!(new_b_10_https, b_10_https);
    assert_eq!(new_b_11_https, b_11_https);
}

fn parse_host_and_port(host_port_string: &str) -> Option<(String, u16)> {
    QuicServerId::parse_from_host_port_string(host_port_string)
        .map(|id| (id.host().to_owned(), id.port()))
}

#[test]
fn parse() {
    assert_eq!(
        parse_host_and_port("host.test:500"),
        Some(("host.test".to_owned(), 500))
    );
}

#[test]
fn cannot_parse_missing_port() {
    assert_eq!(QuicServerId::parse_from_host_port_string("host.test"), None);
}

#[test]
fn cannot_parse_empty_port() {
    assert_eq!(
        QuicServerId::parse_from_host_port_string("host.test:"),
        None
    );
}

#[test]
fn cannot_parse_empty_host() {
    assert_eq!(QuicServerId::parse_from_host_port_string(":500"), None);
}

#[test]
fn cannot_parse_user_info() {
    assert_eq!(
        QuicServerId::parse_from_host_port_string("userinfo@host.test:500"),
        None
    );
}

#[test]
fn parse_ipv6_literal() {
    assert_eq!(
        parse_host_and_port("[::1]:400"),
        Some(("[::1]".to_owned(), 400))
    );
}

#[test]
fn parse_unbracketed_ipv6_literal() {
    assert_eq!(
        parse_host_and_port("::1:400"),
        Some(("::1".to_owned(), 400))
    );
}

#[test]
fn add_brackets_to_ipv6() {
    let server_id = QuicServerId::new("::1", 100);
    assert_eq!(server_id.get_host_with_ipv6_brackets(), "[::1]");
    assert_eq!(server_id.to_host_port_string(), "[::1]:100");
}

#[test]
fn add_brackets_already_included() {
    let server_id = QuicServerId::new("[::1]", 100);
    assert_eq!(server_id.get_host_with_ipv6_brackets(), "[::1]");
    assert_eq!(server_id.to_host_port_string(), "[::1]:100");
}

#[test]
fn add_brackets_not_added_to_non_ipv6() {
    let server_id = QuicServerId::new("host.test", 100);
    assert_eq!(server_id.get_host_with_ipv6_brackets(), "host.test");
    assert_eq!(server_id.to_host_port_string(), "host.test:100");
}

#[test]
fn remove_brackets_from_ipv6() {
    let server_id = QuicServerId::new("[::1]", 100);
    assert_eq!(server_id.get_host_without_ipv6_brackets(), "::1");
}

#[test]
fn remove_brackets_not_included() {
    let server_id = QuicServerId::new("::1", 100);
    assert_eq!(server_id.get_host_without_ipv6_brackets(), "::1");
}

#[test]
fn remove_brackets_from_non_ipv6() {
    let server_id = QuicServerId::new("host.test", 100);
    assert_eq!(server_id.get_host_without_ipv6_brackets(), "host.test");
}

#[test]
fn cache_key_equals() {
    let a_10_https = QuicServerId::with_cache_key("a.com", 10, "key1");
    let a_11_https = QuicServerId::with_cache_key("a.com", 11, "key1");
    let b_10_https = QuicServerId::with_cache_key("b.com", 10, "key2");
    let b_11_https = QuicServerId::with_cache_key("b.com", 11, "key2");

    assert_eq!(a_10_https.cache_key(), a_10_https.cache_key());
    assert_eq!(a_10_https.cache_key(), a_11_https.cache_key());
    assert_eq!(b_10_https.cache_key(), b_11_https.cache_key());
    assert_ne!(a_10_https.cache_key(), b_10_https.cache_key());
    assert_ne!(a_10_https.cache_key(), b_11_https.cache_key());
    assert_ne!(a_11_https.cache_key(), b_10_https.cache_key());
    assert_ne!(a_11_https.cache_key(), b_11_https.cache_key());

    assert_eq!(a_10_https, a_10_https.clone());
    assert_ne!(a_10_https, a_11_https);
    assert_ne!(b_10_https, b_11_https);
    assert_ne!(a_10_https, b_10_https);
    assert_ne!(a_10_https, b_11_https);
    assert_ne!(a_11_https, b_10_https);
    assert_ne!(a_11_https, b_11_https);

    let hasher = RandomState::new();
    let hash = |id: &QuicServerId| hasher.hash_one(id);
    assert_eq!(hash(&a_10_https), hash(&a_10_https));
    assert_ne!(hash(&a_10_https), hash(&a_11_https));
    assert_ne!(hash(&b_10_https), hash(&b_11_https));
}

#[test]
fn cache_key_less_than() {
    let mut server_ids = Vec::new();
    for port in [10, 11] {
        for host in ["a.com", "b.com"] {
            for cache_key in ["key1", "key2"] {
                server_ids.push(QuicServerId::with_cache_key(host, port, cache_key));
            }
        }
    }
    for pair in server_ids.windows(2) {
        assert!(pair[0] < pair[1], "{:?} < {:?}", pair[0], pair[1]);
    }
}
