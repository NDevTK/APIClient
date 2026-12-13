//! net/base/url_util_unittest.cc at 155.0.8059.84: CompliantHost case for case, and this port's own cases for
//! the CanonicalizeHost entry points, which url_util_unittest.cc does not test directly.

use super::url_util::{
    canonicalize_file_host, canonicalize_host, canonicalize_host_supports_bare_ipv6,
    is_canonicalized_host_compliant,
};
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
