//! Chromium url/scheme_host_port_unittest.cc at 159.0.8154.112, case for case. Each case holds its own scheme
//! registry (ScopedSchemeRegistryForTests), as the fixture does.

use super::gurl::Gurl;
use super::scheme_host_port::SchemeHostPort;
use super::url_canon::SchemeType;
use super::url_util::{ScopedSchemeRegistryForTests, add_local_scheme, add_standard_scheme};

/// ExpectParsedUrlsEqual: the URLs, and each component's place in them.
fn expect_parsed_urls_equal(a: &Gurl, b: &Gurl) {
    assert!(
        a == b,
        "{:?} == {:?}",
        a.possibly_invalid_spec(),
        b.possibly_invalid_spec()
    );
    let a_parsed = a.parsed_for_possibly_invalid_spec();
    let b_parsed = b.parsed_for_possibly_invalid_spec();
    let components = |p: &super::third_party::mozilla::url_parse::Parsed| {
        [
            p.scheme, p.username, p.password, p.host, p.port, p.path, p.query, p.r#ref,
        ]
    };
    assert_eq!(
        components(a_parsed),
        components(b_parsed),
        "{:?}",
        a.possibly_invalid_spec()
    );
}

fn expect_invalid(tuple: &SchemeHostPort) {
    assert_eq!("", tuple.scheme());
    assert_eq!("", tuple.host());
    assert_eq!(0, tuple.port());
    assert!(!tuple.is_valid());
    assert_eq!(*tuple, tuple.clone());
}

#[test]
fn invalid() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    let invalid = SchemeHostPort::default();
    expect_invalid(&invalid);

    let urls = [
        // about:, data:, javascript: and the other no-access schemes.
        "about:blank",
        "about:blank#ref",
        "about:blank?query=123",
        "about:srcdoc",
        "about:srcdoc#ref",
        "about:srcdoc?query=123",
        "data:text/html,Hello!",
        "javascript:alert(1)",
        // Non-special URLs which don't have an opaque path.
        "git:/",
        "git://",
        "git:///",
        "git://host/",
        "git://host/path",
        // GURLs that are not valid.
        "file://example.com:443/etc/passwd",
        "#!^%!$!&*",
        // Schemes that do not follow the generic syntax: blob is not standard, and filesystem has no authority.
        "blob:https://example.com/uuid-goes-here",
        "filesystem:https://example.com/temporary/yay.png",
    ];

    for test in urls {
        let url = Gurl::new(test);
        let tuple = SchemeHostPort::from_url(&url);
        expect_invalid(&tuple);
        assert_eq!(tuple, invalid, "{test}");
        assert_eq!(invalid, tuple, "{test}");
        expect_parsed_urls_equal(&Gurl::new(&tuple.serialize()), &tuple.get_url());
    }
}

#[test]
fn explicit_construction() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    let cases: [(&str, &str, u16); 7] = [
        ("http", "example.com", 80),
        ("http", "example.com", 123),
        // 0 is a valid port for http.
        ("http", "example.com", 0),
        ("https", "example.com", 443),
        ("https", "example.com", 123),
        // 0 is "no port" for file:.
        ("file", "", 0),
        ("file", "example.com", 0),
    ];

    for (scheme, host, port) in cases {
        let tuple = SchemeHostPort::new(scheme, host, port);
        assert_eq!(scheme, tuple.scheme());
        assert_eq!(host, tuple.host());
        assert_eq!(port, tuple.port());
        assert!(tuple.is_valid(), "{scheme}://{host}:{port}");
        assert_eq!(tuple, tuple.clone());
        expect_parsed_urls_equal(&Gurl::new(&tuple.serialize()), &tuple.get_url());
    }
}

#[test]
fn invalid_construction() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    let cases: [(&str, &str, u16); 18] = [
        ("", "", 0),
        ("data", "", 0),
        ("blob", "", 0),
        ("filesystem", "", 0),
        ("http", "", 80),
        ("data", "example.com", 80),
        ("git", "", 0),
        ("git", "example.com", 80),
        ("http", "☃.net", 80),
        ("http\nmore", "example.com", 80),
        ("http\rmore", "example.com", 80),
        ("http\n", "example.com", 80),
        ("http\r", "example.com", 80),
        ("http", "example.com\nnot-example.com", 80),
        ("http", "example.com\rnot-example.com", 80),
        ("http", "example.com\n", 80),
        ("http", "example.com\r", 80),
        // file: has no port.
        ("file", "", 80),
    ];

    for (scheme, host, port) in cases {
        let tuple = SchemeHostPort::new(scheme, host, port);
        expect_invalid(&tuple);
        expect_parsed_urls_equal(&Gurl::new(&tuple.serialize()), &tuple.get_url());
    }
}

#[test]
fn invalid_construction_with_embedded_nulls() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    let cases: [(&str, &str, u16); 6] = [
        ("http\0more", "example.com", 80),
        ("http\0", "example.com", 80),
        ("\0http", "example.com", 80),
        ("http", "example.com\0not-example.com", 80),
        ("http", "example.com\0", 80),
        ("http", "\0example.com", 80),
    ];

    for (scheme, host, port) in cases {
        let tuple = SchemeHostPort::new(scheme, host, port);
        assert_eq!("", tuple.scheme());
        assert_eq!("", tuple.host());
        assert_eq!(0, tuple.port());
        assert!(!tuple.is_valid());
        expect_parsed_urls_equal(&Gurl::new(&tuple.serialize()), &tuple.get_url());
    }
}

#[test]
fn gurl_construction() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    let cases: [(&str, &str, &str, u16); 13] = [
        ("http://192.168.9.1/", "http", "192.168.9.1", 80),
        ("http://[2001:db8::1]/", "http", "[2001:db8::1]", 80),
        ("http://☃.net/", "http", "xn--n3h.net", 80),
        ("http://example.com/", "http", "example.com", 80),
        ("http://example.com:123/", "http", "example.com", 123),
        ("https://example.com/", "https", "example.com", 443),
        ("https://example.com:123/", "https", "example.com", 123),
        ("file:///etc/passwd", "file", "", 0),
        ("file://example.com/etc/passwd", "file", "example.com", 0),
        ("http://u:p@example.com/", "http", "example.com", 80),
        ("http://u:p@example.com/path", "http", "example.com", 80),
        ("http://u:p@example.com/path?123", "http", "example.com", 80),
        (
            "http://u:p@example.com/path?123#hash",
            "http",
            "example.com",
            80,
        ),
    ];

    for (url, scheme, host, port) in cases {
        let url = Gurl::new(url);
        assert!(url.is_valid());
        let tuple = SchemeHostPort::from_url(&url);
        assert_eq!(scheme, tuple.scheme());
        assert_eq!(host, tuple.host());
        assert_eq!(port, tuple.port());
        assert!(tuple.is_valid());
        assert_eq!(tuple, tuple.clone());
        expect_parsed_urls_equal(&Gurl::new(&tuple.serialize()), &tuple.get_url());
    }
}

#[test]
fn serialization() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    let cases = [
        ("http://192.168.9.1/", "http://192.168.9.1"),
        ("http://[2001:db8::1]/", "http://[2001:db8::1]"),
        ("http://☃.net/", "http://xn--n3h.net"),
        ("http://example.com/", "http://example.com"),
        ("http://example.com:123/", "http://example.com:123"),
        ("https://example.com/", "https://example.com"),
        ("https://example.com:123/", "https://example.com:123"),
        ("file:///etc/passwd", "file://"),
        ("file://example.com/etc/passwd", "file://example.com"),
        ("https://example.com:0/", "https://example.com:0"),
    ];

    for (url, expected) in cases {
        let tuple = SchemeHostPort::from_url(&Gurl::new(url));
        assert_eq!(expected, tuple.serialize());
        expect_parsed_urls_equal(&Gurl::new(&tuple.serialize()), &tuple.get_url());
    }
}

#[test]
fn comparison() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    // In increasing order.
    let tuples = [
        ("http", "a", 80),
        ("http", "b", 80),
        ("https", "a", 80),
        ("https", "b", 80),
        ("http", "a", 81),
        ("http", "b", 81),
        ("https", "a", 81),
        ("https", "b", 81),
    ];

    for (i, &(scheme, host, port)) in tuples.iter().enumerate() {
        let current = SchemeHostPort::new(scheme, host, port);
        for (j, &(scheme, host, port)) in tuples.iter().enumerate().skip(i) {
            let to_compare = SchemeHostPort::new(scheme, host, port);
            assert_eq!(i < j, current < to_compare, "{i} < {j}");
            assert_eq!(j < i, to_compare < current, "{j} < {i}");
        }
    }
}

/// A tuple with an empty host is valid for file: and for a non-standard local scheme alone, and then converts as
/// its serialization parses.
#[test]
fn empty_host_gurl_conversion() {
    let _scoped_registry = ScopedSchemeRegistryForTests::new();
    add_standard_scheme("chrome", SchemeType::SchemeWithHost);
    add_local_scheme("local-nonstandard");

    assert!(!Gurl::new("chrome:").is_valid());
    assert!(!Gurl::new("chrome://").is_valid());
    let chrome_tuple = SchemeHostPort::new("chrome", "", 0);
    assert!(!chrome_tuple.is_valid());
    assert!(!chrome_tuple.get_url().is_valid());
    expect_parsed_urls_equal(
        &Gurl::new(&chrome_tuple.serialize()),
        &chrome_tuple.get_url(),
    );

    let file_tuple = SchemeHostPort::new("file", "", 0);
    assert!(file_tuple.is_valid());
    expect_parsed_urls_equal(&Gurl::new("file:///"), &file_tuple.get_url());
    expect_parsed_urls_equal(&Gurl::new(&file_tuple.serialize()), &file_tuple.get_url());

    let local_tuple = SchemeHostPort::new("local-nonstandard", "", 0);
    assert!(local_tuple.is_valid());
    expect_parsed_urls_equal(&Gurl::new(&local_tuple.serialize()), &local_tuple.get_url());
}
