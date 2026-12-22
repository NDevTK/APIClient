//! url/url_canon_unittest.cc at 159.0.8154.112: the host cases (Host, SpecialHostPuncutationChar,
//! ForbiddenHostCodePoint, CanonicalizeHostSubstring, IDNToASCII, OpaqueHost and NonSpecialHostIPv6Address),
//! case for case over the 8-bit and 16-bit input alike.

use super::third_party::mozilla::url_parse::Component;
use super::url_canon_host::{
    CanonMode, canonicalize_host_substring, canonicalize_non_special_host,
    canonicalize_non_special_host_verbose, canonicalize_special_host, do_host,
};
use super::url_canon_internal::CanonChar;
use super::url_canon_ip::{CanonHostInfo, Family};
use super::url_features::{ScopedUrlFeatures, UrlFeatures};
use super::url_idna::idn_to_ascii;

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// IPAddressCase: the 8-bit input, the 16-bit input, the expected output, its range, the family, the IPv4
/// component count and the address in upper-case hex.
type IpAddressCase = (
    Option<&'static [u8]>,
    Option<&'static str>,
    &'static str,
    Component,
    Family,
    i32,
    &'static str,
);

/// URLCanonTest's and URLCanonHostTest's fixtures both enable kDisallowSpaceCharacterInURLHostParsing.
const FIXTURE_FEATURES: UrlFeatures = UrlFeatures {
    disallow_space_character_in_url_host_parsing: true,
    use_idna_context_j_rules: true,
    non_special_leading_slash_handling: true,
    preserve_percent_encoded_dot_in_path: true,
};

/// DoHost with `features` in force, as the test fixtures' ScopedFeatureList puts them.
fn do_host_with<C: CanonChar>(
    spec: &[C],
    host: Component,
    output: &mut Vec<u8>,
    host_info: &mut CanonHostInfo,
    canon_mode: CanonMode,
    features: UrlFeatures,
) {
    let _features = ScopedUrlFeatures::new(features);
    do_host(spec, host, output, host_info, canon_mode);
}

#[rustfmt::skip]
const HOST_CASES: &[IpAddressCase] = &[
    (Some(b"GoOgLe.CoM"), Some("GoOgLe.CoM"), "google.com", Component::new(0, 10), Family::Neutral, -1, ""),
    (Some(b"Goo%20 goo.com"), Some("Goo%20 goo.com"), "goo%20%20goo.com", Component::new(0, 16), Family::Broken, -1, ""),
    (Some(b"Goo%2a*goo.com"), Some("Goo%2a*goo.com"), "goo%2A%2Agoo.com", Component::new(0, 16), Family::Neutral, -1, ""),
    (None, Some("GOO\u{a0}\u{3000}goo.com"), "goo%20%20goo.com", Component::new(0, 16), Family::Broken, -1, ""),
    (None, Some("GOO\u{200b}\u{2060}\u{feff}goo.com"), "googoo.com", Component::new(0, 10), Family::Neutral, -1, ""),
    (None, Some("www.foo\u{3002}bar.com"), "www.foo.bar.com", Component::new(0, 15), Family::Neutral, -1, ""),
    (Some(b"\xef\xb7\x90zyx.com"), Some("\u{fdd0}zyx.com"), "%EF%B7%90zyx.com", Component::new(0, 16), Family::Broken, -1, ""),
    (Some(b"%ef%b7%90zyx.com"), Some("%ef%b7%90zyx.com"), "%EF%B7%90zyx.com", Component::new(0, 16), Family::Broken, -1, ""),
    (Some(b"\xef\xbc\xa7\xef\xbd\x8f.com"), Some("\u{ff27}\u{ff4f}.com"), "go.com", Component::new(0, 6), Family::Neutral, -1, ""),
    (Some(b"\xef\xbc\x85\xef\xbc\x94\xef\xbc\x91.com"), Some("\u{ff05}\u{ff14}\u{ff11}.com"), "a.com", Component::new(0, 5), Family::Neutral, -1, ""),
    (Some(b"%ef%bc%85%ef%bc%94%ef%bc%91.com"), Some("%ef%bc%85%ef%bc%94%ef%bc%91.com"), "a.com", Component::new(0, 5), Family::Neutral, -1, ""),
    (Some(b"\xef\xbc\x85\xef\xbc\x90\xef\xbc\x90.com"), Some("\u{ff05}\u{ff10}\u{ff10}.com"), "%00.com", Component::new(0, 7), Family::Broken, -1, ""),
    (Some(b"%ef%bc%85%ef%bc%90%ef%bc%90.com"), Some("%ef%bc%85%ef%bc%90%ef%bc%90.com"), "%00.com", Component::new(0, 7), Family::Broken, -1, ""),
    (Some(b"\xef\xb9\xaa41.com"), Some("\u{fe6a}41.com"), "a.com", Component::new(0, 5), Family::Neutral, -1, ""),
    (Some(b"%ef%b9%aa41.com"), Some("\u{fe6a}41.com"), "a.com", Component::new(0, 5), Family::Neutral, -1, ""),
    (Some(b"\xef\xb9\xaa81.com"), Some("\u{fe6a}81.com"), "%81.com", Component::new(0, 7), Family::Broken, -1, ""),
    (Some(b"%ef%b9%aa81.com"), Some("\u{fe6a}81.com"), "%81.com", Component::new(0, 7), Family::Broken, -1, ""),
    (Some(b"\xe4\xbd\xa0\xe5\xa5\xbd\xe4\xbd\xa0\xe5\xa5\xbd"), Some("\u{4f60}\u{597d}\u{4f60}\u{597d}"), "xn--6qqa088eba", Component::new(0, 14), Family::Neutral, -1, ""),
    (Some(b"fu\xc3\x9fball.de"), Some("fu\u{df}ball.de"), "xn--fuball-cta.de", Component::new(0, 17), Family::Neutral, -1, ""),
    (Some(b"\xcf\x83\xcf\x8c\xce\xbb\xce\xbf\xcf\x82"), Some("\u{3c3}\u{3cc}\u{3bb}\u{3bf}\u{3c2}"), "xn--wxaijb9b", Component::new(0, 12), Family::Neutral, -1, ""),
    (Some(b"a\xe2\x80\x8cb\xe2\x80\x8dc"), Some("a\u{200c}b\u{200d}c"), "a%E2%80%8Cb%E2%80%8Dc", Component::new(0, 21), Family::Broken, -1, ""),
    (Some(b"\xe0\xa4\x95\xe0\xa5\x8d\xe2\x80\x8d\xe0\xa4\x9c"), Some("\u{915}\u{94d}\u{200d}\u{91c}"), "xn--11bo0mv54g", Component::new(0, 14), Family::Neutral, -1, ""),
    (Some(b"wow\xef\xbc\x81"), Some("wow\u{ff01}"), "wow!", Component::new(0, 4), Family::Neutral, -1, ""),
    (Some(b"\xe2\x84\xb2oo"), Some("\u{2132}oo"), "xn--oo-3tu", Component::new(0, 10), Family::Neutral, -1, ""),
    (Some(b"\xf0\xaf\xa1\xa8\xe5\xa7\xbb.cn"), Some("\u{2f868}\u{59fb}.cn"), "xn--snl080h.cn", Component::new(0, 14), Family::Neutral, -1, ""),
    (Some(b"M\xc3\x9cNCHEN"), Some("M\u{dc}NCHEN"), "xn--mnchen-3ya", Component::new(0, 14), Family::Neutral, -1, ""),
    (Some(b"xn--mnchen-3ya"), Some("xn--mnchen-3ya"), "xn--mnchen-3ya", Component::new(0, 14), Family::Neutral, -1, ""),
    (Some(b"\xe2\x99\xa5ny.us"), Some("\u{2665}ny.us"), "xn--ny-s0x.us", Component::new(0, 13), Family::Neutral, -1, ""),
    (Some(b"\xf0\x91\x80\x93.com"), Some("\u{11013}.com"), "xn--n00d.com", Component::new(0, 12), Family::Neutral, -1, ""),
    (Some(b"\xd8\x82.eg"), Some("\u{602}.eg"), "%D8%82.eg", Component::new(0, 9), Family::Broken, -1, ""),
    (Some(b"\xe2\x82\xb7.com"), Some("\u{20b7}.com"), "xn--wzg.com", Component::new(0, 11), Family::Neutral, -1, ""),
    (Some(b"bc\xc8\xba.com"), Some("bc\u{23a}.com"), "xn--bc-is1a.com", Component::new(0, 15), Family::Neutral, -1, ""),
    (Some(b"ab\xef\xbd\x83.xyz"), Some("ab\u{ff43}.xyz"), "abc.xyz", Component::new(0, 7), Family::Neutral, -1, ""),
    (Some(b"ab\xf0\x9d\x9a\x8c.xyz"), Some("ab\u{1d68c}.xyz"), "abc.xyz", Component::new(0, 7), Family::Neutral, -1, ""),
    (Some(b"\xde\x8b\xde\xa8\xde\x88\xde\xac\xde\x80\xde\xa8"), Some("\u{78b}\u{7a8}\u{788}\u{7ac}\u{780}\u{7a8}"), "xn--hqbpi0jcw", Component::new(0, 13), Family::Neutral, -1, ""),
    (Some(b"\xd8\xac\xd8\xa7\xd8\xb1xyz"), Some("\u{62c}\u{627}\u{631}xyz"), "%D8%AC%D8%A7%D8%B1xyz", Component::new(0, 21), Family::Broken, -1, ""),
    (Some(b"\xd8\xac\xd8\xa7\xd8\xb12"), Some("\u{62c}\u{627}\u{631}2"), "xn--2-ymcov", Component::new(0, 11), Family::Neutral, -1, ""),
    (Some(b"\xd8\xac\xd8\xa7\xd8\xb1xy2"), Some("\u{62c}\u{627}\u{631}xy2"), "%D8%AC%D8%A7%D8%B1xy2", Component::new(0, 21), Family::Broken, -1, ""),
    (Some(b"\xd8\xac\xd8\xa7\xd8\xb1\xd9\xa2"), Some("\u{62c}\u{627}\u{631}\u{662}"), "xn--mgbjq0r", Component::new(0, 11), Family::Neutral, -1, ""),
    (Some(b"\xd8\xac\xd8\xa7\xd8\xb1xy\xd9\xa2"), Some("\u{62c}\u{627}\u{631}xy\u{662}"), "%D8%AC%D8%A7%D8%B1xy%D9%A2", Component::new(0, 26), Family::Broken, -1, ""),
    (Some(b"\xd8\xac\xd8\xa7\xd8\xb1xy2\xd9\xa2"), Some("\u{62c}\u{627}\u{631}xy2\u{662}"), "%D8%AC%D8%A7%D8%B1xy2%D9%A2", Component::new(0, 27), Family::Broken, -1, ""),
    (Some(b"\xe2\x83\x8f.com"), Some("\u{20cf}.com"), "%E2%83%8F.com", Component::new(0, 13), Family::Broken, -1, ""),
    (Some(b"\xc2\x80.com"), Some("\u{80}.com"), "%C2%80.com", Component::new(0, 10), Family::Broken, -1, ""),
    (Some(b"%E4%BD%A0%E5%A5%BD\xe4\xbd\xa0\xe5\xa5\xbd"), Some("%E4%BD%A0%E5%A5%BD\u{4f60}\u{597d}"), "xn--6qqa088eba", Component::new(0, 14), Family::Neutral, -1, ""),
    (Some(b"%zz%66%a"), Some("%zz%66%a"), "%25zzf%25a", Component::new(0, 10), Family::Broken, -1, ""),
    (Some(b"%25"), Some("%25"), "%25", Component::new(0, 3), Family::Broken, -1, ""),
    (Some(b"hello%00"), Some("hello%00"), "hello%00", Component::new(0, 8), Family::Broken, -1, ""),
    (Some(b"%30%78%63%30%2e%30%32%35%30.01"), Some("%30%78%63%30%2e%30%32%35%30.01"), "192.168.0.1", Component::new(0, 11), Family::Ipv4, 3, "C0A80001"),
    (Some(b"%30%78%63%30%2e%30%32%35%30.01%2e"), Some("%30%78%63%30%2e%30%32%35%30.01%2e"), "192.168.0.1", Component::new(0, 11), Family::Ipv4, 3, "C0A80001"),
    (Some(b"%3g%78%63%30%2e%30%32%35%30%2E.01"), Some("%3g%78%63%30%2e%30%32%35%30%2E.01"), "%253gxc0.0250..01", Component::new(0, 17), Family::Broken, -1, ""),
    (Some(b"192.168.0.1 hello"), Some("192.168.0.1 hello"), "192.168.0.1%20hello", Component::new(0, 19), Family::Broken, -1, ""),
    (Some(b"\xef\xbc\x90%Ef%bc\xb8%ef%Bd%83\xef\xbc\x90%EF%BC%8E\xef\xbc\x90\xef\xbc\x92\xef\xbc\x95\xef\xbc\x90\xef\xbc%8E\xef\xbc\x90\xef\xbc\x91"), Some("\u{ff10}\u{ff38}\u{ff43}\u{ff10}\u{ff0e}\u{ff10}\u{ff12}\u{ff15}\u{ff10}\u{ff0e}\u{ff10}\u{ff11}"), "192.168.0.1", Component::new(0, 11), Family::Ipv4, 3, "C0A80001"),
    (Some(b"192.168.0.257"), Some("192.168.0.257"), "192.168.0.257", Component::new(0, 13), Family::Broken, -1, ""),
    (Some(b"[google.com]"), Some("[google.com]"), "[google.com]", Component::new(0, 12), Family::Broken, -1, ""),
    (Some(b"\xd1\x82("), Some("\u{442}("), "xn--(-8tb", Component::new(0, 9), Family::Neutral, -1, ""),
    (Some(b"12345678912345.de"), Some("12345678912345.de"), "12345678912345.de", Component::new(0, 17), Family::Neutral, -1, ""),
    (Some(b"1.12345678912345.de"), Some("1.12345678912345.de"), "1.12345678912345.de", Component::new(0, 19), Family::Neutral, -1, ""),
    (Some(b"12345678912345.12345678912345.de"), Some("12345678912345.12345678912345.de"), "12345678912345.12345678912345.de", Component::new(0, 32), Family::Neutral, -1, ""),
    (Some(b"1.2.0xB3A73CE5B59.de"), Some("1.2.0xB3A73CE5B59.de"), "1.2.0xb3a73ce5b59.de", Component::new(0, 20), Family::Neutral, -1, ""),
    (Some(b"12345678912345.0xde"), Some("12345678912345.0xde"), "12345678912345.0xde", Component::new(0, 19), Family::Broken, -1, ""),
    (Some(b"xn--m\xc3\xbcnchen"), Some("xn--m\u{fc}nchen"), "xn--m%C3%BCnchen", Component::new(0, 16), Family::Broken, -1, ""),
];

/// CanonicalizeHost (non-verbose) and CanonicalizeHostVerbose over one input width, under `features`.
fn check_host_case<C: CanonChar>(input: &[C], case: &IpAddressCase, features: UrlFeatures) {
    let &(_, _, expected, component, family, num_ipv4_components, address_hex) = case;
    let host = Component::create(0, input.len());
    let mut output = Vec::new();
    let mut host_info = CanonHostInfo::default();
    do_host_with(
        input,
        host,
        &mut output,
        &mut host_info,
        CanonMode::SpecialUrl,
        features,
    );
    assert_eq!(host_info.family, family, "{case:?}");
    assert_eq!(String::from_utf8_lossy(&output), expected, "{case:?}");
    assert_eq!(host_info.out_host, component, "{case:?}");
    assert_eq!(
        hex_encode(host_info.address_span()),
        address_hex,
        "{case:?}"
    );
    if family == Family::Ipv4 {
        assert_eq!(
            host_info.num_ipv4_components, num_ipv4_components,
            "{case:?}"
        );
    }
}

#[test]
fn host() {
    for case in HOST_CASES {
        if let Some(input8) = case.0 {
            check_host_case(input8, case, FIXTURE_FEATURES);
        }
        if let Some(input16) = case.1 {
            check_host_case(&utf16(input16), case, FIXTURE_FEATURES);
        }
    }
}

/// The two space cases are Broken only because the fixture enables the feature; at its default (disabled) the
/// space is escaped and the host is a name.
#[test]
fn host_space_at_feature_default() {
    let mut output = Vec::new();
    let mut out_host = Component::default();
    assert!(canonicalize_special_host(
        b"Goo%20 goo.com",
        Component::new(0, 14),
        &mut output,
        &mut out_host
    ));
    assert_eq!(output, b"goo%20%20goo.com");
    output.clear();
    assert!(canonicalize_special_host(
        b"192.168.0.1 hello",
        Component::new(0, 17),
        &mut output,
        &mut out_host
    ));
    assert_eq!(output, b"192.168.0.1%20hello");
    // A file host never refuses the space.
    for mode in [CanonMode::FileUrl, CanonMode::SpecialUrl] {
        output.clear();
        let mut host_info = CanonHostInfo::default();
        do_host_with(
            b"a b",
            Component::new(0, 3),
            &mut output,
            &mut host_info,
            mode,
            FIXTURE_FEATURES,
        );
        let expected = if mode == CanonMode::FileUrl {
            Family::Neutral
        } else {
            Family::Broken
        };
        assert_eq!(host_info.family, expected, "{mode:?}");
    }
}

#[test]
fn special_host_puncutation_char() {
    let allowed_host_chars = [
        "!", "\"", "$", "&", "'", "(", ")", "+", ",", "-", ".", ";", "=", "_", "`", "{", "}", "~",
    ];
    let forbidden_host_chars = [
        " ", "#", "/", ":", "<", ">", "?", "@", "[", "\\", "]", "^", "|",
    ];
    let escaped_host_chars = [("*", "%2A")];
    for input in allowed_host_chars {
        let mut output = Vec::new();
        let mut out_host = Component::default();
        assert!(
            canonicalize_special_host(
                input.as_bytes(),
                Component::create(0, input.len()),
                &mut output,
                &mut out_host
            ),
            "{input}"
        );
        assert_eq!(output, input.as_bytes(), "{input}");
    }
    // The space is refused only under the fixture's kDisallowSpaceCharacterInURLHostParsing.
    for input in forbidden_host_chars {
        let mut output = Vec::new();
        let mut host_info = CanonHostInfo::default();
        do_host_with(
            input.as_bytes(),
            Component::create(0, input.len()),
            &mut output,
            &mut host_info,
            CanonMode::SpecialUrl,
            FIXTURE_FEATURES,
        );
        assert_eq!(host_info.family, Family::Broken, "{input}");
    }
    for (input, expected) in escaped_host_chars {
        let mut output = Vec::new();
        let mut out_host = Component::default();
        assert!(
            canonicalize_special_host(
                input.as_bytes(),
                Component::create(0, input.len()),
                &mut output,
                &mut out_host
            ),
            "{input}"
        );
        assert_eq!(output, expected.as_bytes(), "{input}");
    }
}

#[test]
fn forbidden_host_code_point() {
    let forbidden_host_chars = [
        "\x09", "\x0A", "\x0D", " ", "#", "/", ":", "<", ">", "?", "@", "[", "\\", "]", "^", "|",
    ];
    for input in forbidden_host_chars {
        let mut output = Vec::new();
        let mut out_host = Component::default();
        assert!(
            !canonicalize_non_special_host(
                input.as_bytes(),
                Component::create(0, input.len()),
                &mut output,
                &mut out_host
            ),
            "{input:?}"
        );
    }
    let mut output = Vec::new();
    let mut out_host = Component::default();
    assert!(!canonicalize_non_special_host(
        b"a\0b",
        Component::new(0, 3),
        &mut output,
        &mut out_host
    ));
}

#[test]
fn canonicalize_host_substring_cases() {
    let mut output = Vec::new();
    assert!(canonicalize_host_substring(
        b"M\xc3\x9cNCHEN.com",
        &mut output
    ));
    assert_eq!(output, b"xn--mnchen-3ya.com");

    let mut output = Vec::new();
    assert!(!canonicalize_host_substring(
        &utf16("\u{fdd0}zyx.com"),
        &mut output
    ));
    assert_eq!(output, b"%EF%B7%90zyx.com");

    let mut output = Vec::new();
    assert!(canonicalize_host_substring(b"", &mut output));
    assert_eq!(output, b"");

    let mut output = Vec::new();
    assert!(canonicalize_host_substring(b"01.02.03.04", &mut output));
    assert_eq!(output, b"01.02.03.04");
}

#[test]
fn idn_to_ascii_cases() {
    let cases: &[(&str, Option<&str>)] = &[
        ("hello", Some("hello")),
        ("hell\u{f6}", Some("xn--hell-8qa")),
        ("\u{4f60}\u{597d}", Some("xn--6qq79v")),
        ("\u{bc}", Some("xn--14-c6t")),
        ("xn--hell-8qa", Some("xn--hell-8qa")),
        ("xn--hell\u{f6}", None),
        ("xn--1\u{2044}4", None),
    ];
    for &(input, expected) in cases {
        let mut output = Vec::new();
        let success = idn_to_ascii(&utf16(input), &mut output);
        assert_eq!(success, expected.is_some(), "{input}");
        if let Some(expected) = expected {
            assert_eq!(output, utf16(expected), "{input}");
        }
    }
}

/// DualComponentCase: input, expected output, its range, success.
type DualComponentCase = (&'static str, &'static str, Component, bool);

#[test]
fn opaque_host() {
    let cases: &[DualComponentCase] = &[
        ("", "", Component::new(0, -1), true),
        ("google.com", "google.com", Component::new(0, 10), true),
        ("gooGle.com", "gooGle.com", Component::new(0, 10), true),
        ("\x41", "A", Component::new(0, 1), true),
        ("\x61", "a", Component::new(0, 1), true),
        ("\x10", "%10", Component::new(0, 3), true),
        ("%41", "%41", Component::new(0, 3), true),
        ("%zz", "%zz", Component::new(0, 3), true),
        ("\u{3042}", "%E3%81%82", Component::new(0, 9), true),
    ];
    for &(input, expected, component, expected_success) in cases {
        let mut output = Vec::new();
        let mut out_host = Component::default();
        let success = canonicalize_non_special_host(
            input.as_bytes(),
            Component::create(0, input.len()),
            &mut output,
            &mut out_host,
        );
        assert_eq!(success, expected_success, "{input:?}");
        assert_eq!(output, expected.as_bytes(), "{input:?}");
        assert_eq!(out_host, component, "{input:?}");

        let input16 = utf16(input);
        let mut output = Vec::new();
        let mut out_host = Component::default();
        let success = canonicalize_non_special_host(
            &input16,
            Component::create(0, input16.len()),
            &mut output,
            &mut out_host,
        );
        assert_eq!(success, expected_success, "{input:?}");
        assert_eq!(output, expected.as_bytes(), "{input:?}");
        assert_eq!(out_host, component, "{input:?}");
    }
}

#[test]
fn non_special_host_ipv6_address() {
    // IPAddressCaseMatches reads the family, the output and the address; the range is not compared.
    let cases: &[(&str, &str, Family, &str)] = &[
        ("192.168.0.1", "192.168.0.1", Family::Neutral, ""),
        ("192", "192", Family::Neutral, ""),
        ("192.168.0.257", "192.168.0.257", Family::Neutral, ""),
        (
            "[1:0:0:2::3:0]",
            "[1::2:0:0:3:0]",
            Family::Ipv6,
            "00010000000000020000000000030000",
        ),
        (
            "[::]",
            "[::]",
            Family::Ipv6,
            "00000000000000000000000000000000",
        ),
        ("#[::]", "", Family::Broken, ""),
        ("[]", "[]", Family::Broken, ""),
        ("a]", "a]", Family::Broken, ""),
        ("[a", "[a", Family::Broken, ""),
        ("a[]", "a[]", Family::Broken, ""),
        ("[]a", "[]a", Family::Broken, ""),
    ];
    for &(input, expected, family, address_hex) in cases {
        let mut output = Vec::new();
        let mut host_info = CanonHostInfo::default();
        canonicalize_non_special_host_verbose(
            input.as_bytes(),
            Component::create(0, input.len()),
            &mut output,
            &mut host_info,
        );
        assert_eq!(host_info.family, family, "{input}");
        assert_eq!(output, expected.as_bytes(), "{input}");
        assert_eq!(hex_encode(host_info.address_span()), address_hex, "{input}");

        let input16 = utf16(input);
        let mut output = Vec::new();
        let mut host_info = CanonHostInfo::default();
        canonicalize_non_special_host_verbose(
            &input16,
            Component::create(0, input16.len()),
            &mut output,
            &mut host_info,
        );
        assert_eq!(host_info.family, family, "{input}");
        assert_eq!(output, expected.as_bytes(), "{input}");
        assert_eq!(hex_encode(host_info.address_span()), address_hex, "{input}");
    }
}

/// This port's own cases, each read from Chrome 155.0.8059.84's `new URL("http://" + host + "/").host`: a host
/// that UTS 46 maps to nothing fails, and ICU's Punycode encode limit counts UTF-16 units.
#[test]
fn idn_empty_and_encode_limit() {
    let cases: &[(String, Option<&str>)] = &[
        ("\u{ad}".to_string(), None),
        ("\u{200b}".to_string(), None),
        ("a.\u{ad}".to_string(), Some("a.")),
        ("\u{ad}.com".to_string(), Some(".com")),
        // 999 UTF-16 units encode; 1002 do not, though idna's own limit counts 501 scalar values.
        ("\u{10000}".repeat(499) + "a", Some("")),
        ("\u{10000}".repeat(501), None),
        ("\u{e9}".repeat(1000), Some("")),
        ("\u{e9}".repeat(1001), None),
    ];
    for (input, expected) in cases {
        let mut output = Vec::new();
        let mut out_host = Component::default();
        let success = canonicalize_special_host(
            input.as_bytes(),
            Component::create(0, input.len()),
            &mut output,
            &mut out_host,
        );
        assert_eq!(success, expected.is_some(), "{input:.20}");
        if let Some(expected) = expected.filter(|e| !e.is_empty()) {
            assert_eq!(output, expected.as_bytes(), "{input:.20}");
        }
    }
}

/// An ACE label decoding to more than 1000 code points, beside a label that sends the host through IDN: Chrome
/// keeps it, and the idna crate refuses it, so the binding reaches its unbuilt capability.
#[test]
#[should_panic(expected = "ACE label decoding to more than 1000 code points")]
fn idn_long_ace_label_is_unbuilt() {
    let ace: String = "a".repeat(1100) + "-pj9g";
    let input = format!("\u{e9}.xn--{ace}");
    let mut output = Vec::new();
    let mut out_host = Component::default();
    canonicalize_special_host(
        input.as_bytes(),
        Component::create(0, input.len()),
        &mut output,
        &mut out_host,
    );
}

/// This port's own cases: ill-formed UTF-8 fails ConvertUtf8ToUtf16 and is written back with one escaped U+FFFD
/// per maximal ill-formed subpart, as CBU8_NEXT reads it. Chrome cannot be asked directly: a script's string
/// reaches the URL parser as well-formed UTF-16.
#[test]
fn ill_formed_utf8_host() {
    let cases: &[(&[u8], &str)] = &[
        (b"\xc0\x80.com", "%EF%BF%BD%EF%BF%BD.com"),
        (b"\xe2\x82.com", "%EF%BF%BD.com"),
        (b"\xed\xa0\x80.com", "%EF%BF%BD%EF%BF%BD%EF%BF%BD.com"),
        (
            b"a\xf4\x90\x80\x80",
            "a%EF%BF%BD%EF%BF%BD%EF%BF%BD%EF%BF%BD",
        ),
        (b"\xf0\x9f\x98", "%EF%BF%BD"),
    ];
    for &(input, expected) in cases {
        let mut output = Vec::new();
        let mut out_host = Component::default();
        assert!(
            !canonicalize_special_host(
                input,
                Component::create(0, input.len()),
                &mut output,
                &mut out_host
            ),
            "{input:?}"
        );
        assert_eq!(String::from_utf8_lossy(&output), expected, "{input:?}");
        assert_eq!(out_host, Component::create(0, expected.len()), "{input:?}");
    }
}
