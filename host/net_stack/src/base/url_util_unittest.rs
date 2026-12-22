//! net/base/url_util_unittest.cc at 159.0.8154.112: CompliantHost, kNonUniqueNameTestData, GetHostAndPort and
//! GetHostAndOptionalPort, GetIdentityFromURL, IsLocalhost's HostStringIsLocalhost rows and IsLocalHostname case for
//! case, and this port's own cases for the CanonicalizeHost entry points, which
//! url_util_unittest.cc does not test directly.

use super::url_util::{
    canonicalize_file_host, canonicalize_host, canonicalize_host_supports_bare_ipv6,
    host_string_is_localhost, is_canonicalized_host_compliant, is_hostname_non_unique,
    is_local_hostname,
};
use crate::url::gurl::Gurl;
use crate::url::scheme_host_port::SchemeHostPort;
use crate::url::url_canon_ip::{CanonHostInfo, Family};

#[rustfmt::skip]
const COMPLIANT_HOST_CASES: &[(&[u8], bool)] = &[
    (b"", false),
    (b"a", true),
    (b"-", false),
    (b"_", false),
    (b".", false),
    (b"9", true),
    (b"9a", true),
    (b"9_", true),
    (b"a.", true),
    (b".a", false),
    (b"a.a", true),
    (b"9.a", true),
    (b"a.9", true),
    (b"_9a", false),
    (b"-9a", false),
    (b"a.a9", true),
    (b"_.9a", true),
    (b"a.-a9", false),
    (b"a+9a", false),
    (b"-a.a9", true),
    (b"a_.a9", true),
    (b"1-.a-b", true),
    (b"1_.a-b", true),
    (b"1-2.a_b", true),
    (b"a.b.c.d.e", true),
    (b"1.2.3.4.5", true),
    (b"1.2.3..4.5", false),
    (b"1.2.3.4.5.", true),
    (b"1.2.3.4.5..", false),
    (b"%20%20noodles.blorg", false),
    (b"noo dles.blorg ", false),
    (b"noo dles.blorg. ", false),
    (b"^noodles.blorg", false),
    (b"noodles^.blorg", false),
    (b"noo&dles.blorg", false),
    (b"noodles.blorg`", false),
    (b"www.noodles.blorg", true),
    (b"1www.noodles.blorg", true),
    (b"www.2noodles.blorg", true),
    (b"www.n--oodles.blorg", true),
    (b"www.noodl_es.blorg", true),
    (b"www.no-_odles.blorg", true),
    (b"www_.noodles.blorg", true),
    (b"www.noodles.blorg.", true),
    (b"_privet._tcp.local", true),
    (b"z23456789a123456789a123456789a123456789a123456789a123456789a123", true),
    (b"z23456789a123456789a123456789a123456789a123456789a123456789a123.", true),
    (b"123456789a123456789a123456789a123456789a123456789a123456789a1234", false),
    (b"123456789a123456789a123456789a123456789a123456789a123456789a1234.", false),
    (b"abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abc", true),
    (b"abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abcdefghi.abc.", true),
    (b"123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.1234", false),
    (b"123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.123456789.1234.", false),
];

#[test]
fn compliant_host() {
    for &(host, expected_output) in COMPLIANT_HOST_CASES {
        assert_eq!(
            is_canonicalized_host_compliant(host),
            expected_output,
            "{}",
            String::from_utf8_lossy(host)
        );
    }
}

#[test]
fn canonicalize_host_entry_points() {
    // (host, bare IPv6 supported, canonical host, family)
    let cases: &[(&[u8], bool, &[u8], Family)] = &[
        (
            b"WWW.Example.COM",
            false,
            b"www.example.com",
            Family::Neutral,
        ),
        (b"", false, b"", Family::Neutral),
        (b"exa mple.com", false, b"exa%20mple.com", Family::Neutral),
        (b"ex<ample.com", false, b"", Family::Broken),
        (b"0x7f.1", false, b"127.0.0.1", Family::Ipv4),
        (b"::1", false, b"", Family::Broken),
        (b"[::1]", false, b"[::1]", Family::Ipv6),
        (b"::1", true, b"[::1]", Family::Ipv6),
        (b"FEED::BEEF", true, b"[feed::beef]", Family::Ipv6),
        (b"[::1]", true, b"", Family::Broken),
        (
            b"M\xc3\x9cNCHEN.de",
            true,
            b"xn--mnchen-3ya.de",
            Family::Neutral,
        ),
    ];
    for &(host, bare_ipv6, expected, family) in cases {
        let mut host_info = CanonHostInfo::default();
        let canonical = if bare_ipv6 {
            canonicalize_host_supports_bare_ipv6(host, &mut host_info)
        } else {
            canonicalize_host(host, &mut host_info)
        };
        let name = String::from_utf8_lossy(host);
        assert_eq!(canonical, expected, "{name}");
        assert_eq!(host_info.family, family, "{name}");
    }
    // A file host canonicalizes as a special one while the space feature is at its default.
    let mut host_info = CanonHostInfo::default();
    assert_eq!(canonicalize_file_host(b"A B", &mut host_info), b"a%20b");
}

/// kNonUniqueNameTestData: (is_unique, hostname).
#[rustfmt::skip]
const NON_UNIQUE_NAME_CASES: &[(bool, &str)] = &[
    // eTLDs
    (true, "com"),
    (true, "com."),
    (true, ".com"),
    (true, "co.uk"),
    (true, "co.uk."),
    (true, ".co.uk"),
    (false, "notarealtld"),
    (false, ".notarealtld"),
    (false, "notarealtld."),
    // Domains under ICANN-assigned domains.
    (true, "google.com"),
    (true, "google.co.uk"),
    // Domains under private registries.
    (true, "appspot.com"),
    (true, "test.appspot.com"),
    // Unreserved IPv4 addresses (in various forms).
    (true, "8.8.8.8"),
    (true, "99.64.0.0"),
    (true, "212.15.0.0"),
    (true, "212.15"),
    (true, "212.15.0"),
    (true, "3557752832"),
    // Reserved IPv4 addresses (in various forms).
    (false, "192.168.0.0"),
    (false, "192.168.0.6"),
    (false, "10.0.0.5"),
    (false, "10.0"),
    (false, "10.0.0"),
    (false, "3232235526"),
    // Unreserved IPv6 addresses.
    (true, "FFC0:ba98:7654:3210:FEDC:BA98:7654:3210"),
    (true, "2000:ba98:7654:2301:EFCD:BA98:7654:3210"),
    // Reserved IPv6 addresses.
    (false, "::192.9.5.5"),
    (false, "FEED::BEEF"),
    (false, "FEC0:ba98:7654:3210:FEDC:BA98:7654:3210"),
    // 'internal'/non-IANA assigned domains.
    (false, "intranet"),
    (false, "intranet."),
    (false, "intranet.example"),
    (false, "host.intranet.example"),
    // gTLDs under discussion, but not yet assigned.
    (false, "intranet.corp"),
    (false, "intranet.internal"),
    // Invalid host names are treated as unique - but expected to be
    // filtered out before then.
    (true, "junk)(\u{a3})$*!@~#"),
    (true, "w$w.example.com"),
    (true, "nocolonsallowed:example"),
    (true, "[::4.5.6.9]"),
];

#[test]
fn is_hostname_non_unique_cases() {
    for &(is_unique, hostname) in NON_UNIQUE_NAME_CASES {
        assert_eq!(
            !is_hostname_non_unique(hostname.as_bytes()),
            is_unique,
            "{hostname}"
        );
    }
}

/// UrlUtilTest.SimplifyUrlForRequest.
#[test]
fn simplify_url_for_request_cases() {
    let cases = [
        // The fragment goes, # and all.
        (
            "http://www.google.com:78/foobar?query=1#hash",
            "http://www.google.com:78/foobar?query=1",
        ),
        (
            "http://192.168.0.1?query=1#hash#10#11#13#14",
            "http://192.168.0.1?query=1",
        ),
        // So do the username and password.
        ("http://user:pass@google.com", "http://google.com/"),
        (
            "http://user:pass@google.com:80/sup?yo#X#X",
            "http://google.com/sup?yo",
        ),
        (
            "https://user:pass@google.com:80/sup?yo#X#X",
            "https://google.com:80/sup?yo",
        ),
        (
            "ftp://user:pass@google.com:80/sup?yo#X#X",
            "ftp://google.com:80/sup?yo",
        ),
        (
            "foobar://user:pass@google.com:80/sup?yo#X#X",
            "foobar://google.com:80/sup?yo",
        ),
    ];
    for (input, expected) in cases {
        let input = Gurl::new(input);
        let expected = Gurl::new(expected);
        assert_eq!(
            super::url_util::simplify_url_for_request(&input),
            expected,
            "{input}"
        );
    }
}

#[test]
fn get_host_and_port() {
    let cases = [
        ("http://www.foo.com/x", "www.foo.com:80"),
        ("http://www.foo.com:21/x", "www.foo.com:21"),
        // For IPv6 literals should always include the brackets.
        ("http://[1::2]/x", "[1::2]:80"),
        ("http://[::a]:33/x", "[::a]:33"),
    ];
    for (url, expected_host_and_port) in cases {
        let url = Gurl::new(url);
        assert_eq!(
            expected_host_and_port,
            super::url_util::get_host_and_port(&url)
        );
    }
}

#[test]
fn get_host_and_optional_port() {
    let cases = [
        ("http://www.foo.com/x", "www.foo.com"),
        ("http://www.foo.com:21/x", "www.foo.com:21"),
        ("http://www.foo.com:443/x", "www.foo.com:443"),
        ("https://www.foo.com/x", "www.foo.com"),
        ("https://www.foo.com:80/x", "www.foo.com:80"),
        // For IPv6 literals should always include the brackets.
        ("http://[1::2]/x", "[1::2]"),
        ("http://[::a]:33/x", "[::a]:33"),
    ];
    for (url, expected_host_and_port) in cases {
        let url = Gurl::new(url);
        assert_eq!(
            expected_host_and_port,
            super::url_util::get_host_and_optional_port(&url),
            "{url}"
        );
        // Also the SchemeHostPort variant.
        assert_eq!(
            expected_host_and_port,
            super::url_util::get_host_and_optional_port_for_scheme_host_port(
                &SchemeHostPort::from_url(&url)
            ),
            "{url}"
        );
    }
}

/// The armed control: a URL's default port is not optional for GetHostAndPort.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_host_and_port_without_default() {
    let url = Gurl::new("https://www.foo.com/x");
    assert_eq!("www.foo.com", super::url_util::get_host_and_port(&url));
}

#[test]
fn get_identity_from_url() {
    let tests = [
        (
            "http://username:password@google.com",
            "username",
            "password",
        ),
        (
            "http://username:p@ssword@google.com",
            "username",
            "p@ssword",
        ),
        // Special URL characters are unescaped.
        (
            "http://username:p%3fa%26s%2fs%23@google.com",
            "username",
            "p?a&s/s#",
        ),
        // The username holds %20 and the password %25.
        (
            "http://use rname:password%25@google.com",
            "use rname",
            "password%",
        ),
        // Forward and backward slashes.
        (
            "http://username%2F:password%5C@google.com",
            "username/",
            "password\\",
        ),
        // %00 and %01 are kept as they are, and so are the other escapes beside them.
        (
            "http://use%00rname%20:pass%01word%25@google.com",
            "use%00rname%20",
            "pass%01word%25",
        ),
        // So are CR and LF.
        (
            "http://use%0Arname:pass%0Dword@google.com",
            "use%0Arname",
            "pass%0Dword",
        ),
        (
            "http://use+rname:password@google.com",
            "use+rname",
            "password",
        ),
        (
            "http://username:p&ssword@google.com",
            "username",
            "p&ssword",
        ),
        // UTF-8 that UnescapeURLComponent considers unsafe is unescaped in an identity.
        (
            "http://%F0%9F%94%92:%E2%80%82@google.com",
            "\u{1f512}",
            "\u{2002}",
        ),
        // Invalid UTF-8 is left escaped, and so is the whole string around it.
        (
            "http://%81:%E2%80%82%E2%80@google.com",
            "%81",
            "%E2%80%82%E2%80",
        ),
    ];
    for (input_url, expected_username, expected_password) in tests {
        let (username, password) = super::url_util::get_identity_from_url(&Gurl::new(input_url));
        assert_eq!(username, expected_username, "{input_url}");
        assert_eq!(password, expected_password, "{input_url}");
    }
}

#[test]
fn get_identity_from_url_utf8() {
    let url = Gurl::new("http://foo:\u{4f60}\u{597d}@blah.com");
    assert_eq!(url.username(), "foo");
    assert_eq!(url.password(), "%E4%BD%A0%E5%A5%BD");
    let (username, password) = super::url_util::get_identity_from_url(&url);
    assert_eq!(username, "foo");
    assert_eq!(password, "\u{4f60}\u{597d}");
}

/// IsLocalhost, its HostStringIsLocalhost rows; IsLocalhost(GURL) is not ported.
#[test]
fn is_localhost() {
    for host in [
        "localhost",
        "localHosT",
        "localhost.",
        "localHost.",
        "127.0.0.1",
        "127.0.1.0",
        "127.1.0.0",
        "127.0.0.255",
        "127.0.255.0",
        "127.255.0.0",
        "::1",
        "0:0:0:0:0:0:0:1",
        "foo.localhost",
        "foo.localhost.",
        "foo.localhoST",
        "foo.localhoST.",
    ] {
        assert!(host_string_is_localhost(host.as_bytes()), "{host}");
    }
    for host in [
        "localhost.localdomain",
        "localhost.localDOMain",
        "localhost.localdomain.",
        "localhost6",
        "localhost6.",
        "localhost6.localdomain6",
        "localhost6.localdomain6.",
        "localhostx",
        "localhost.x",
        "foo.localdomain",
        "foo.localdomain.x",
        "localhost6x",
        "localhost.localdomain6",
        "localhost6.localdomain",
        "127.0.0.1.1",
        ".127.0.0.255",
        "::2",
        "::1:1",
        "0:0:0:0:1:0:0:1",
        "::1:1",
        "0:0:0:0:0:0:0:0:1",
        "foo.localhost.com",
        "foo.localhoste",
        "foo.localhos",
        "[::1]",
    ] {
        assert!(!host_string_is_localhost(host.as_bytes()), "{host}");
    }
}

#[test]
fn is_local_hostname_cases() {
    for host in [
        "localhost",
        "localhost.",
        "LOCALhost",
        "LOCALhost.",
        "abc.localhost",
        "abc.localhost.",
        "abc.LOCALhost",
        "abc.LOCALhost.",
        "abc.def.localhost",
    ] {
        assert!(is_local_hostname(host.as_bytes()), "{host}");
    }
    for host in [
        "localhost.actuallynot",
        "notlocalhost",
        "notlocalhost.",
        "still.notlocalhost",
        "localhostjustkidding",
    ] {
        assert!(!is_local_hostname(host.as_bytes()), "{host}");
    }
}
