//! url/url_canon_unittest.cc at 159.0.8154.112, case for case, but for the host and IP address cases, which are
//! in url_canon_host_unittest.rs and url_canon_ip_unittest.rs. Each URLCanonTest runs with
//! kDisallowSpaceCharacterInURLHostParsing enabled, as the fixture enables it.

use super::third_party::mozilla::url_parse::{
    Component, PORT_UNSPECIFIED, Parsed, parse_file_system_url, parse_mailto_url,
    parse_non_special_url, parse_path_url, parse_standard_url,
};
use super::url_canon::{CanonMode, Replacements, SchemeType};
use super::url_canon_etc::{
    canonicalize_port, canonicalize_ref, canonicalize_scheme, canonicalize_user_info,
};
use super::url_canon_filesystemurl::{canonicalize_file_system_url, replace_file_system_url};
use super::url_canon_fileurl::{
    canonicalize_file_url, find_windows_drive_letter, replace_file_url,
};
use super::url_canon_internal::{
    append_utf8_escaped_char, append_utf8_value, convert_utf8_to_utf16, convert_utf16_to_utf8,
    string_to_uint64_with_base,
};
use super::url_canon_mailtourl::{canonicalize_mailto_url, replace_mailto_url};
use super::url_canon_non_special_url::canonicalize_non_special_url;
use super::url_canon_path::{canonicalize_partial_path, canonicalize_path_with_mode};
use super::url_canon_pathurl::{
    canonicalize_path_url, canonicalize_path_url_path, replace_path_url,
};
use super::url_canon_query::canonicalize_query;
use super::url_canon_relative::{is_relative_url, resolve_relative_url};
use super::url_canon_stdurl::{
    canonicalize_standard_url, default_port_for_scheme, replace_standard_url,
};
use super::url_features::{ScopedUrlFeatures, UrlFeatures};
use super::url_parse_file::parse_file_url;
use super::url_test_utils::w;

/// URLCanonTest's fixture: kDisallowSpaceCharacterInURLHostParsing enabled.
fn url_canon_test() -> ScopedUrlFeatures {
    ScopedUrlFeatures::new(UrlFeatures {
        disallow_space_character_in_url_host_parsing: true,
        ..UrlFeatures::default()
    })
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(output: &[u8]) -> &str {
    std::str::from_utf8(output).expect("canonical output is ASCII")
}

/// DualComponentCase: 8-bit input, 16-bit input, expected output, its range, expected success.
type DualComponentCase = (
    Option<&'static [u8]>,
    Option<&'static [u16]>,
    &'static [u8],
    Component,
    bool,
);

/// ComponentCase: input, expected output, its range, expected success.
type ComponentCase = (&'static [u8], &'static [u8], Component, bool);

#[test]
fn do_append_utf8() {
    let _f = url_canon_test();
    let utf_cases: &[(i32, &[u8])] = &[
        (0x24, b"$"),
        (0xA2, b"\xc2\xa2"),
        (0x20AC, b"\xe2\x82\xac"),
        (0x24B62, b"\xf0\xa4\xad\xa2"),
        (0x10FFFF, b"\xf4\x8f\xbf\xbf"),
    ];
    for &(input, output) in utf_cases {
        let mut out = Vec::new();
        append_utf8_value(input, &mut out);
        assert_eq!(output, out.as_slice());
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "not a code point")]
fn do_append_utf8_invalid() {
    let _f = url_canon_test();
    // A code point too large.
    append_utf8_value(0x110000, &mut Vec::new());
}

/// UTF's case: the 8-bit and 16-bit inputs, whether they convert, and the escaped output.
type UtfCase<'a> = (Option<&'a [u8]>, Option<&'a [u16]>, bool, &'a str);

#[test]
fn utf() {
    let _f = url_canon_test();
    let utf_cases: &[UtfCase] = &[
        (
            Some(b"\xe4\xbd\xa0\xe5\xa5\xbd"),
            Some(w!("\u{4f60}\u{597d}")),
            true,
            "%E4%BD%A0%E5%A5%BD",
        ),
        (
            Some(b"\xf0\x90\x8c\x80"),
            Some(w!("\u{10300}")),
            true,
            "%F0%90%8C%80",
        ),
        (
            Some(b"\xf0\x84\xbd\xa0\xe5\xa5\xbd"),
            None,
            false,
            "%EF%BF%BD%EF%BF%BD%EF%BF%BD%EF%BF%BD%E5%A5%BD",
        ),
        (
            Some(b"\xe4\xa0\xe5\xa5\xbd"),
            Some(&[0xd800, 0x597d]),
            false,
            "%EF%BF%BD%E5%A5%BD",
        ),
        (
            Some(b"\xe4\xbd\xa0\xe5\xa5"),
            Some(&[0x4f60, 0xd800]),
            false,
            "%E4%BD%A0%EF%BF%BD",
        ),
        (None, Some(&[0xdc00]), false, "%EF%BF%BD"),
        (
            Some(b"\xed\xa0\x80"),
            None,
            false,
            "%EF%BF%BD%EF%BF%BD%EF%BF%BD",
        ),
        (
            Some(b"\xed\xa0\x80\xed\xb0\x80"),
            None,
            false,
            "%EF%BF%BD%EF%BF%BD%EF%BF%BD%EF%BF%BD%EF%BF%BD%EF%BF%BD",
        ),
    ];
    for &(input8, input16, expected_success, output) in utf_cases {
        if let Some(input8) = input8 {
            let mut out = Vec::new();
            let mut success = true;
            let mut ch = 0;
            while ch < input8.len() {
                success &= append_utf8_escaped_char(input8, &mut ch, &mut out);
                ch += 1;
            }
            assert_eq!(expected_success, success, "{input8:?}");
            assert_eq!(output, text(&out));
        }
        if let Some(input16) = input16 {
            let mut out = Vec::new();
            let mut success = true;
            let mut ch = 0;
            while ch < input16.len() {
                success &= append_utf8_escaped_char(input16, &mut ch, &mut out);
                ch += 1;
            }
            assert_eq!(expected_success, success, "{input16:?}");
            assert_eq!(output, text(&out));
        }
        if let (Some(input8), Some(input16), true) = (input8, input16, expected_success) {
            // The UTF-8 and UTF-16 inputs are the same text.
            let mut utf8 = Vec::new();
            assert!(convert_utf16_to_utf8(input16, &mut utf8));
            assert_eq!(input8, utf8.as_slice());
            let mut wide = Vec::new();
            assert!(convert_utf8_to_utf16(input8, &mut wide));
            assert_eq!(input16, wide.as_slice());
        }
    }
}

#[test]
fn scheme() {
    let _f = url_canon_test();
    // The canonicalizer appends the colon, which the output range leaves out.
    let scheme_cases: &[ComponentCase] = &[
        (b"http", b"http:", Component::new(0, 4), true),
        (b"HTTP", b"http:", Component::new(0, 4), true),
        (b" HTTP ", b"%20http%20:", Component::new(0, 10), false),
        (b"htt: ", b"htt%3A%20:", Component::new(0, 9), false),
        (
            b"\xe4\xbd\xa0\xe5\xa5\xbdhttp",
            b"%E4%BD%A0%E5%A5%BDhttp:",
            Component::new(0, 22),
            false,
        ),
        (b"ht%3Atp", b"ht%3atp:", Component::new(0, 7), false),
        (b"", b":", Component::new(0, 0), false),
    ];
    for &(input, expected, expected_component, expected_success) in scheme_cases {
        let mut out_comp = Component::default();
        let mut out = Vec::new();
        let success = canonicalize_scheme(Some(input), &mut out, &mut out_comp);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, out.as_slice());
        assert_eq!(expected_component, out_comp);
        let wide_input = utf16(std::str::from_utf8(input).unwrap());
        let mut out = Vec::new();
        let success = canonicalize_scheme(Some(wide_input.as_slice()), &mut out, &mut out_comp);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, out.as_slice());
        assert_eq!(expected_component, out_comp);
    }
    // A scheme that is not there becomes an empty one.
    let mut out_comp = Component::default();
    let mut out = Vec::new();
    assert!(!canonicalize_scheme::<u8>(None, &mut out, &mut out_comp));
    assert_eq!(b":", out.as_slice());
    assert_eq!(Component::new(0, 0), out_comp);
}

#[test]
fn user_info() {
    let _f = url_canon_test();
    let user_info_cases: &[(&str, &str, Component, Component, bool)] = &[
        (
            "http://user:pass@host.com/",
            "user:pass@",
            Component::new(0, 4),
            Component::new(5, 4),
            true,
        ),
        (
            "http://@host.com/",
            "",
            Component::new(0, -1),
            Component::new(0, -1),
            true,
        ),
        (
            "http://:@host.com/",
            "",
            Component::new(0, -1),
            Component::new(0, -1),
            true,
        ),
        (
            "http://foo:@host.com/",
            "foo@",
            Component::new(0, 3),
            Component::new(0, -1),
            true,
        ),
        (
            "http://:foo@host.com/",
            ":foo@",
            Component::new(0, 0),
            Component::new(1, 3),
            true,
        ),
        (
            "http://^ :$\u{9}@host.com/",
            "%5E%20:$%09@",
            Component::new(0, 6),
            Component::new(7, 4),
            true,
        ),
        (
            "http://user:pass@/",
            "user:pass@",
            Component::new(0, 4),
            Component::new(5, 4),
            true,
        ),
        (
            "http://%2540:bar@domain.com/",
            "%2540:bar@",
            Component::new(0, 5),
            Component::new(6, 3),
            true,
        ),
        (
            "ftp://me\\mydomain:pass@foo.com/",
            "",
            Component::new(0, -1),
            Component::new(0, -1),
            true,
        ),
    ];
    for &(input, expected, expected_username, expected_password, expected_success) in
        user_info_cases
    {
        let parsed = parse_standard_url(input.as_bytes());
        let mut out_user = Component::default();
        let mut out_pass = Component::default();
        let mut out = Vec::new();
        let success = canonicalize_user_info(
            parsed.username.maybe_as_view_on(input.as_bytes()),
            parsed.password.maybe_as_view_on(input.as_bytes()),
            &mut out,
            &mut out_user,
            &mut out_pass,
        );
        assert_eq!(expected_success, success, "{input}");
        assert_eq!(expected, text(&out), "{input}");
        assert_eq!(expected_username, out_user, "{input}");
        assert_eq!(expected_password, out_pass, "{input}");
        let wide_input = utf16(input);
        let mut out = Vec::new();
        let success = canonicalize_user_info(
            parsed.username.maybe_as_view_on(&wide_input),
            parsed.password.maybe_as_view_on(&wide_input),
            &mut out,
            &mut out_user,
            &mut out_pass,
        );
        assert_eq!(expected_success, success, "{input}");
        assert_eq!(expected, text(&out), "{input}");
        assert_eq!(expected_username, out_user, "{input}");
        assert_eq!(expected_password, out_pass, "{input}");
    }
}

#[test]
fn port() {
    let _f = url_canon_test();
    let port_cases: &[(&str, i32, &str, Component, bool)] = &[
        ("as df", 80, ":as%20df", Component::new(1, 7), false),
        ("-2", 80, ":-2", Component::new(1, 2), false),
        ("80", 80, "", Component::new(0, -1), true),
        ("8080", 80, ":8080", Component::new(1, 4), true),
        ("80", PORT_UNSPECIFIED, ":80", Component::new(1, 2), true),
    ];
    for &(input, default_port, expected, expected_component, expected_success) in port_cases {
        let mut out_comp = Component::default();
        let mut out = Vec::new();
        let success = canonicalize_port(
            Some(input.as_bytes()),
            default_port,
            &mut out,
            &mut out_comp,
        );
        assert_eq!(expected_success, success, "{input}");
        assert_eq!(expected, text(&out), "{input}");
        assert_eq!(expected_component, out_comp, "{input}");
        let wide_input = utf16(input);
        let mut out = Vec::new();
        let success = canonicalize_port(
            Some(wide_input.as_slice()),
            default_port,
            &mut out,
            &mut out_comp,
        );
        assert_eq!(expected_success, success, "{input}");
        assert_eq!(expected, text(&out), "{input}");
        assert_eq!(expected_component, out_comp, "{input}");
    }
}

const COMMON_PATH_CASES: &[DualComponentCase] = &[
    (
        Some(b"/././foo"),
        Some(w!("/././foo")),
        b"/foo",
        Component::new(0, 4),
        true,
    ),
    (
        Some(b"/./.foo"),
        Some(w!("/./.foo")),
        b"/.foo",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo/."),
        Some(w!("/foo/.")),
        b"/foo/",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo/./"),
        Some(w!("/foo/./")),
        b"/foo/",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo/bar/.."),
        Some(w!("/foo/bar/..")),
        b"/foo/",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo/bar/../"),
        Some(w!("/foo/bar/../")),
        b"/foo/",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo/..bar"),
        Some(w!("/foo/..bar")),
        b"/foo/..bar",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/foo/bar/../ton"),
        Some(w!("/foo/bar/../ton")),
        b"/foo/ton",
        Component::new(0, 8),
        true,
    ),
    (
        Some(b"/foo/bar/../ton/../../a"),
        Some(w!("/foo/bar/../ton/../../a")),
        b"/a",
        Component::new(0, 2),
        true,
    ),
    (
        Some(b"/foo/../../.."),
        Some(w!("/foo/../../..")),
        b"/",
        Component::new(0, 1),
        true,
    ),
    (
        Some(b"/foo/../../../ton"),
        Some(w!("/foo/../../../ton")),
        b"/ton",
        Component::new(0, 4),
        true,
    ),
    (
        Some(b"/foo/%2e"),
        Some(w!("/foo/%2e")),
        b"/foo/",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo/%2e%2"),
        Some(w!("/foo/%2e%2")),
        b"/foo/%2e%2",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/foo/%2e./%2e%2e/.%2e/%2e.bar"),
        Some(w!("/foo/%2e./%2e%2e/.%2e/%2e.bar")),
        b"/%2e.bar",
        Component::new(0, 8),
        true,
    ),
    (
        Some(b"/foo%2Ebar"),
        Some(w!("/foo%2Ebar")),
        b"/foo%2Ebar",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/foo%2ehtml"),
        Some(w!("/foo%2ehtml")),
        b"/foo%2ehtml",
        Component::new(0, 11),
        true,
    ),
    (
        Some(b"////../.."),
        Some(w!("////../..")),
        b"//",
        Component::new(0, 2),
        true,
    ),
    (
        Some(b"/foo"),
        Some(w!("/foo")),
        b"/foo",
        Component::new(0, 4),
        true,
    ),
    (
        Some(b"/%20foo"),
        Some(w!("/%20foo")),
        b"/%20foo",
        Component::new(0, 7),
        true,
    ),
    (
        Some(b"/foo%"),
        Some(w!("/foo%")),
        b"/foo%",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/foo%2"),
        Some(w!("/foo%2")),
        b"/foo%2",
        Component::new(0, 6),
        true,
    ),
    (
        Some(b"/foo%2zbar"),
        Some(w!("/foo%2zbar")),
        b"/foo%2zbar",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/foo%2\xc2\xa9zbar"),
        None,
        b"/foo%2%C2%A9zbar",
        Component::new(0, 16),
        true,
    ),
    (
        None,
        Some(w!("/foo%2\u{c2}\u{a9}zbar")),
        b"/foo%2%C3%82%C2%A9zbar",
        Component::new(0, 22),
        true,
    ),
    (
        Some(b"/foo%41%7a"),
        Some(w!("/foo%41%7a")),
        b"/foo%41%7a",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/foo\x09\x91%91"),
        None,
        b"/foo%09%91%91",
        Component::new(0, 13),
        true,
    ),
    (
        None,
        Some(w!("/foo\u{9}\u{91}%91")),
        b"/foo%09%C2%91%91",
        Component::new(0, 16),
        true,
    ),
    (
        Some(b"/foo%00%51"),
        Some(w!("/foo%00%51")),
        b"/foo%00%51",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/(%28:%3A%29)"),
        Some(w!("/(%28:%3A%29)")),
        b"/(%28:%3A%29)",
        Component::new(0, 13),
        true,
    ),
    (
        Some(b"/%3A%3a%3C%3c"),
        Some(w!("/%3A%3a%3C%3c")),
        b"/%3A%3a%3C%3c",
        Component::new(0, 13),
        true,
    ),
    (
        Some(b"/foo\x09bar"),
        Some(w!("/foo\u{9}bar")),
        b"/foo%09bar",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/foo#bar"),
        Some(w!("/foo#bar")),
        b"/foo%23bar",
        Component::new(0, 10),
        true,
    ),
    (
        Some(b"/%7Ffp3%3Eju%3Dduvgw%3Dd"),
        Some(w!("/%7Ffp3%3Eju%3Dduvgw%3Dd")),
        b"/%7Ffp3%3Eju%3Dduvgw%3Dd",
        Component::new(0, 24),
        true,
    ),
    (
        Some(b"/@asdf%40"),
        Some(w!("/@asdf%40")),
        b"/@asdf%40",
        Component::new(0, 9),
        true,
    ),
    (
        Some(b"/%A%42"),
        Some(w!("/%A%42")),
        b"/%A%42",
        Component::new(0, 6),
        true,
    ),
    (
        Some(b"/%%41B"),
        Some(w!("/%%41B")),
        b"/%%41B",
        Component::new(0, 6),
        true,
    ),
    (
        Some(b"/%%41%42"),
        Some(w!("/%%41%42")),
        b"/%%41%42",
        Component::new(0, 8),
        true,
    ),
    (
        Some(b"/%%41"),
        Some(w!("/%%41")),
        b"/%%41",
        Component::new(0, 5),
        true,
    ),
    (
        Some(b"/%%470"),
        Some(w!("/%%470")),
        b"/%%470",
        Component::new(0, 6),
        true,
    ),
    (
        Some(b"/%%2D%41"),
        Some(w!("/%%2D%41")),
        b"/%%2D%41",
        Component::new(0, 8),
        true,
    ),
    (
        None,
        Some(w!("/%%41\u{130}")),
        b"/%%41%C4%B0",
        Component::new(0, 11),
        true,
    ),
    (
        Some(b"/\xe4\xbd\xa0\xe5\xa5\xbd\xe4\xbd\xa0\xe5\xa5\xbd"),
        Some(w!("/\u{4f60}\u{597d}\u{4f60}\u{597d}")),
        b"/%E4%BD%A0%E5%A5%BD%E4%BD%A0%E5%A5%BD",
        Component::new(0, 37),
        true,
    ),
    (
        Some(b"/\xef\xb7\x90zyx"),
        None,
        b"/%EF%B7%90zyx",
        Component::new(0, 13),
        true,
    ),
    (
        None,
        Some(w!("/\u{fdd0}zyx")),
        b"/%EF%B7%90zyx",
        Component::new(0, 13),
        true,
    ),
];

type CanonFunc8 = fn(Option<&[u8]>, &mut Vec<u8>, &mut Component) -> bool;
type CanonFunc16 = fn(Option<&[u16]>, &mut Vec<u8>, &mut Component) -> bool;

fn do_path_test(
    path_cases: &[DualComponentCase],
    canon_func_8: CanonFunc8,
    canon_func_16: CanonFunc16,
) {
    for &(input8, input16, expected, expected_component, expected_success) in path_cases {
        if let Some(input8) = input8 {
            let mut out_comp = Component::default();
            let mut out = Vec::new();
            let success = canon_func_8(Some(input8), &mut out, &mut out_comp);
            assert_eq!(expected_success, success, "{input8:?}");
            assert_eq!(expected_component, out_comp, "{input8:?}");
            assert_eq!(expected, out.as_slice(), "{input8:?}");
        }
        if let Some(input16) = input16 {
            let mut out_comp = Component::default();
            let mut out = Vec::new();
            let success = canon_func_16(Some(input16), &mut out, &mut out_comp);
            assert_eq!(expected_success, success, "{input16:?}");
            assert_eq!(expected_component, out_comp, "{input16:?}");
            assert_eq!(expected, out.as_slice(), "{input16:?}");
        }
    }
}

fn canonicalize_special_path<C: super::url_canon_internal::CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    canonicalize_path_with_mode(path, CanonMode::SpecialUrl, output, out_path)
}

fn canonicalize_non_special_path<C: super::url_canon_internal::CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    canonicalize_path_with_mode(path, CanonMode::NonSpecialUrl, output, out_path)
}

#[test]
fn special_path() {
    let _f = url_canon_test();
    do_path_test(
        COMMON_PATH_CASES,
        canonicalize_special_path,
        canonicalize_special_path,
    );
    // A NUL inside the path is escaped.
    let mut out_comp = Component::default();
    let mut out = Vec::new();
    assert!(canonicalize_special_path(
        Some(b"/ab\0c".as_slice()),
        &mut out,
        &mut out_comp
    ));
    assert_eq!("/ab%00c", text(&out));
    let special_path_cases: &[DualComponentCase] = &[
        (Some(b""), Some(w!("")), b"/", Component::new(0, 1), true),
        (
            Some(b"\\a\\b"),
            Some(w!("\\a\\b")),
            b"/a/b",
            Component::new(0, 4),
            true,
        ),
        (
            Some(b"/a\\..\\b"),
            Some(w!("/a\\..\\b")),
            b"/b",
            Component::new(0, 2),
            true,
        ),
        (
            Some(b"/a\\.\\b"),
            Some(w!("/a\\.\\b")),
            b"/a/b",
            Component::new(0, 4),
            true,
        ),
    ];
    do_path_test(
        special_path_cases,
        canonicalize_special_path,
        canonicalize_special_path,
    );
}

#[test]
fn non_special_path() {
    let _f = url_canon_test();
    do_path_test(
        COMMON_PATH_CASES,
        canonicalize_non_special_path,
        canonicalize_non_special_path,
    );
    let non_special_path_cases: &[DualComponentCase] = &[
        (Some(b""), Some(w!("")), b"", Component::new(0, 0), true),
        (
            Some(b"/a\\..\\b"),
            Some(w!("/a\\..\\b")),
            b"/a\\..\\b",
            Component::new(0, 7),
            true,
        ),
        (
            Some(b"/a\\./b"),
            Some(w!("/a\\./b")),
            b"/a\\./b",
            Component::new(0, 6),
            true,
        ),
    ];
    do_path_test(
        non_special_path_cases,
        canonicalize_non_special_path,
        canonicalize_non_special_path,
    );
}

#[test]
fn partial_path() {
    let _f = url_canon_test();
    let partial_path_cases: &[DualComponentCase] = &[
        (
            Some(b".html"),
            Some(w!(".html")),
            b".html",
            Component::new(0, 5),
            true,
        ),
        (Some(b""), Some(w!("")), b"", Component::new(0, 0), true),
    ];
    do_path_test(
        COMMON_PATH_CASES,
        canonicalize_partial_path,
        canonicalize_partial_path,
    );
    do_path_test(
        partial_path_cases,
        canonicalize_partial_path,
        canonicalize_partial_path,
    );
}

/// URLCanonPathPreservePercentEncodedDotDisabledTest.DecodesPercentDot.
#[test]
fn preserve_percent_encoded_dot_disabled_decodes_percent_dot() {
    let _f = ScopedUrlFeatures::new(UrlFeatures {
        preserve_percent_encoded_dot_in_path: false,
        ..UrlFeatures::default()
    });
    let path_cases: &[DualComponentCase] = &[
        (
            Some(b"/foo%2Ebar"),
            Some(w!("/foo%2Ebar")),
            b"/foo.bar",
            Component::new(0, 8),
            true,
        ),
        (
            Some(b"/foo%2ehtml"),
            Some(w!("/foo%2ehtml")),
            b"/foo.html",
            Component::new(0, 9),
            true,
        ),
        (
            Some(b"/foo/%2e%2"),
            Some(w!("/foo/%2e%2")),
            b"/foo/.%2",
            Component::new(0, 8),
            true,
        ),
        (
            Some(b"/foo/%2e./%2e%2e/.%2e/%2e.bar"),
            Some(w!("/foo/%2e./%2e%2e/.%2e/%2e.bar")),
            b"/..bar",
            Component::new(0, 6),
            true,
        ),
    ];
    for &(input8, input16, expected, _, expected_success) in path_cases {
        if let Some(input8) = input8 {
            let mut out = Vec::new();
            let mut out_comp = Component::default();
            assert_eq!(
                expected_success,
                canonicalize_special_path(Some(input8), &mut out, &mut out_comp)
            );
            assert_eq!(expected, out.as_slice(), "{input8:?}");
        }
        if let Some(input16) = input16 {
            let mut out = Vec::new();
            let mut out_comp = Component::default();
            assert_eq!(
                expected_success,
                canonicalize_special_path(Some(input16), &mut out, &mut out_comp)
            );
            assert_eq!(expected, out.as_slice(), "{input16:?}");
        }
    }
}

/// QueryCase: the 8-bit and 16-bit inputs and the canonical query.
type QueryCase<'a> = (Option<&'a [u8]>, Option<&'a [u16]>, &'a str);

#[test]
fn query() {
    let _f = url_canon_test();
    let query_cases: &[QueryCase] = &[
        (Some(b"foo=bar"), Some(w!("foo=bar")), "?foo=bar"),
        (Some(b"as?df"), Some(w!("as?df")), "?as?df"),
        (Some(b"as#df"), Some(w!("as#df")), "?as%23df"),
        (
            Some(b"\x02hello\x7f bye"),
            Some(w!("\u{2}hello\u{7f} bye")),
            "?%02hello%7F%20bye",
        ),
        (Some(b"%40%41123"), Some(w!("%40%41123")), "?%40%41123"),
        (
            Some(b"q=\xe4\xbd\xa0\xe5\xa5\xbd"),
            Some(w!("q=\u{4f60}\u{597d}")),
            "?q=%E4%BD%A0%E5%A5%BD",
        ),
        (
            Some(b"q=\xed\xed"),
            Some(&[0x0071, 0x003d, 0xd800, 0xd800]),
            "?q=%EF%BF%BD%EF%BF%BD",
        ),
        (Some(b"q=<asdf>"), Some(w!("q=<asdf>")), "?q=%3Casdf%3E"),
        (Some(b"q=\"asdf\""), Some(w!("q=\"asdf\"")), "?q=%22asdf%22"),
    ];
    for &(input8, input16, expected) in query_cases {
        let mut out_comp = Component::default();
        if let Some(input8) = input8 {
            let mut out = Vec::new();
            canonicalize_query(Some(input8), None, &mut out, &mut out_comp);
            assert_eq!(expected, text(&out), "{input8:?}");
        }
        if let Some(input16) = input16 {
            let mut out = Vec::new();
            canonicalize_query(Some(input16), None, &mut out, &mut out_comp);
            assert_eq!(expected, text(&out), "{input16:?}");
        }
    }
    let mut out = Vec::new();
    let mut out_comp = Component::default();
    canonicalize_query(
        Some(b"a \x00z\x01".as_slice()),
        None,
        &mut out,
        &mut out_comp,
    );
    assert_eq!("?a%20%00z%01", text(&out));
}

#[test]
fn r#ref() {
    let _f = url_canon_test();
    let ref_cases: &[DualComponentCase] = &[
        (
            Some(b"hello!"),
            Some(w!("hello!")),
            b"#hello!",
            Component::new(1, 6),
            true,
        ),
        (
            Some(b"hello, world"),
            Some(w!("hello, world")),
            b"#hello,%20world",
            Component::new(1, 14),
            true,
        ),
        (
            Some(b"hello,\"world"),
            Some(w!("hello,\"world")),
            b"#hello,%22world",
            Component::new(1, 14),
            true,
        ),
        (
            Some(b"hello,<world"),
            Some(w!("hello,<world")),
            b"#hello,%3Cworld",
            Component::new(1, 14),
            true,
        ),
        (
            Some(b"hello,>world"),
            Some(w!("hello,>world")),
            b"#hello,%3Eworld",
            Component::new(1, 14),
            true,
        ),
        (
            Some(b"hello,`world"),
            Some(w!("hello,`world")),
            b"#hello,%60world",
            Component::new(1, 14),
            true,
        ),
        (
            Some(b"\xc2\xa9"),
            Some(w!("\u{a9}")),
            b"#%C2%A9",
            Component::new(1, 6),
            true,
        ),
        (
            Some(b"\xf0\x90\x8c\x80ss"),
            Some(w!("\u{10300}ss")),
            b"#%F0%90%8C%80ss",
            Component::new(1, 14),
            true,
        ),
        (
            Some(b"%41%a"),
            Some(w!("%41%a")),
            b"#%41%a",
            Component::new(1, 5),
            true,
        ),
        (
            Some(b"\xc2"),
            None,
            b"#%EF%BF%BD",
            Component::new(1, 9),
            true,
        ),
        (
            None,
            Some(&[0xd800, 0x597d]),
            b"#%EF%BF%BD%E5%A5%BD",
            Component::new(1, 18),
            true,
        ),
        (
            Some(b"a\xef\xb7\x90"),
            Some(w!("a\u{fdd0}")),
            b"#a%EF%B7%90",
            Component::new(1, 10),
            true,
        ),
        (
            Some(b"asdf#qwer"),
            Some(w!("asdf#qwer")),
            b"#asdf#qwer",
            Component::new(1, 9),
            true,
        ),
        (
            Some(b"#asdf"),
            Some(w!("#asdf")),
            b"##asdf",
            Component::new(1, 5),
            true,
        ),
    ];
    for &(input8, input16, expected, expected_component, _) in ref_cases {
        if let Some(input8) = input8 {
            let mut out_comp = Component::default();
            let mut out = Vec::new();
            canonicalize_ref(Some(input8), &mut out, &mut out_comp);
            assert_eq!(expected_component, out_comp, "{input8:?}");
            assert_eq!(expected, out.as_slice(), "{input8:?}");
        }
        if let Some(input16) = input16 {
            let mut out_comp = Component::default();
            let mut out = Vec::new();
            canonicalize_ref(Some(input16), &mut out, &mut out_comp);
            assert_eq!(expected_component, out_comp, "{input16:?}");
            assert_eq!(expected, out.as_slice(), "{input16:?}");
        }
    }
    // A NUL inside the ref is escaped.
    let mut out_comp = Component::default();
    let mut out = Vec::new();
    canonicalize_ref(Some(b"ab\x00z".as_slice()), &mut out, &mut out_comp);
    assert_eq!(Component::new(1, 6), out_comp);
    assert_eq!("#ab%00z", text(&out));
}

#[test]
fn canonicalize_standard_url_cases() {
    let _f = url_canon_test();
    let cases: &[(&[u8], &str, bool)] = &[
        (
            b"http://www.google.com/foo?bar=baz#",
            "http://www.google.com/foo?bar=baz#",
            true,
        ),
        (
            b"http:\\\\www.google.com\\foo",
            "http://www.google.com/foo",
            true,
        ),
        (
            b"http://www.google.com/asdf#\xc2",
            "http://www.google.com/asdf#%EF%BF%BD",
            true,
        ),
        (b"http://foo:80/", "http://foo/", true),
        (b"http://foo:81/", "http://foo:81/", true),
        (b"httpa://foo:80/", "httpa://foo:80/", true),
        (b"http://foo:-80/", "http://foo:-80/", false),
        (b"https://foo:443/", "https://foo/", true),
        (b"https://foo:80/", "https://foo:80/", true),
        (b"ftp://foo:21/", "ftp://foo/", true),
        (b"ftp://foo:80/", "ftp://foo:80/", true),
        (b"gopher://foo:70/", "gopher://foo:70/", true),
        (b"gopher://foo:443/", "gopher://foo:443/", true),
        (b"ws://foo:80/", "ws://foo/", true),
        (b"ws://foo:81/", "ws://foo:81/", true),
        (b"ws://foo:443/", "ws://foo:443/", true),
        (b"ws://foo:815/", "ws://foo:815/", true),
        (b"wss://foo:80/", "wss://foo:80/", true),
        (b"wss://foo:81/", "wss://foo:81/", true),
        (b"wss://foo:443/", "wss://foo/", true),
        (b"wss://foo:815/", "wss://foo:815/", true),
        (b"ws:)W\x1eW\xef\xb9\xaa81:80/", "ws://)w%1ew%81/", false),
    ];
    for &(input, expected, expected_success) in cases {
        let parsed = parse_standard_url(input);
        let mut out_parsed = Parsed::default();
        let mut out = Vec::new();
        let success = canonicalize_standard_url(
            input,
            &parsed,
            SchemeType::SchemeWithHostPortAndUserInformation,
            None,
            &mut out,
            &mut out_parsed,
        );
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, text(&out), "{input:?}");
    }
}

#[test]
fn canonicalize_non_special_url_cases() {
    let _f = url_canon_test();
    let cases: &[(&[u8], &str, bool)] = &[
        (
            b"git://host:80/path?a=b#ref",
            "git://host:80/path?a=b#ref",
            true,
        ),
        (b"git://host", "git://host", true),
        (b"git://host/", "git://host/", true),
        (b"git://HosT/", "git://HosT/", true),
        (b"git://..", "git://..", true),
        (b"git://../", "git://../", true),
        (b"git://../..", "git://../", true),
        (b"git://", "git://", true),
        (b"git:///", "git:///", true),
        (b"git:////", "git:////", true),
        (b"git:///a", "git:///a", true),
        (b"git:///a/../b", "git:///b", true),
        (b"git:///..", "git:///", true),
        (b"git:/", "git:/", true),
        (b"git:/a", "git:/a", true),
        (b"git:/a/../b", "git:/b", true),
        (b"git:/..", "git:/", true),
        (b"git:/../", "git:/", true),
        (b"git:/../..", "git:/", true),
        (b"git:/.//a", "git:/.//a", true),
        (b"git://@host", "git://host", true),
        (b"git:// @host", "git://%20@host", true),
        (b"git://\\@host", "git://%5C@host", true),
        (b"git://host/path", "git://host/path", true),
        (b"git://host/p ath", "git://host/p%20ath", true),
        (b"git://host/a/../b", "git://host/b", true),
        (b"git://host/..", "git://host/", true),
        (b"git://host/../", "git://host/", true),
        (b"git://host/../..", "git://host/", true),
        (b"git://host/.", "git://host/", true),
        (b"git://host/./", "git://host/", true),
        (b"git://host/./.", "git://host/", true),
        (b"git://host/a\\..\\b", "git://host/a\\..\\b", true),
        (b"git://[1:2:0:0:5:0:0:0]", "git://[1:2:0:0:5::]", true),
        (b"git://[1:2:0:0:5:0:0:0]/", "git://[1:2:0:0:5::]/", true),
        (
            b"git://[1:2:0:0:5:0:0:0]/path",
            "git://[1:2:0:0:5::]/path",
            true,
        ),
        (b"git://127.00.0.1", "git://127.00.0.1", true),
        (b"git://127.1000.0.1", "git://127.1000.0.1", true),
        (b"git://@", "git://", false),
        (b"git://<", "git://", false),
        (b"git:// /", "git:///", false),
        (b"git://host\\a/../b", "git://host/b", false),
        (b"git:", "git:", true),
        (b"git:opaque", "git:opaque", true),
        (b"git:o p a q u e", "git:o p a q u e", true),
        (b"git: <", "git: <", true),
        (b"git:opaque/a/../b", "git:opaque/a/../b", true),
        (b"git:opaque\\a\\..\\b", "git:opaque\\a\\..\\b", true),
        (b"git:\\a", "git:\\a", true),
        (b"git:a:b:c:123", "git:a:b:c:123", true),
    ];
    for &(input, expected, expected_success) in cases {
        let parsed = parse_non_special_url(input);
        let mut out_parsed = Parsed::default();
        let mut out = Vec::new();
        let success = canonicalize_non_special_url(input, &parsed, None, &mut out, &mut out_parsed);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, text(&out), "{input:?}");
    }
}

#[test]
fn canonicalize_non_special_url_output_parsed() {
    let _f = url_canon_test();
    let cases: &[(&[u8], Component, i32)] = &[
        (b"git:", Component::new(0, -1), 4),
        (b"git:opaque", Component::new(0, -1), 10),
        (b"git:/", Component::new(0, -1), 5),
        (b"git://", Component::new(6, 0), 6),
        (b"git:///", Component::new(6, 0), 7),
        (b"git://[1:2:0:0:5:0:0:0]/", Component::new(6, 13), 20),
    ];
    for &(input, expected_host, expected_length) in cases {
        let parsed = parse_non_special_url(input);
        let mut out_parsed = Parsed::default();
        let mut unused_out = Vec::new();
        assert!(canonicalize_non_special_url(
            input,
            &parsed,
            None,
            &mut unused_out,
            &mut out_parsed
        ));
        assert_eq!(expected_host, out_parsed.host, "{input:?}");
        assert_eq!(expected_length, out_parsed.length(), "{input:?}");
    }
}

/// ReplaceCase: base, scheme, username, password, host, port, path, query, ref, expected. "|" (kDeleteComp)
/// clears a component.
type ReplaceCase = (
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    &'static str,
);

/// SetupReplComp for each component of `cur`. The scheme's clear function is ClearRef, as Chromium's test has it.
fn setup_replacements(cur: &ReplaceCase) -> Replacements<'static, u8> {
    let mut r = Replacements::default();
    macro_rules! comp {
        ($str:expr, $set:ident, $clear:ident) => {
            match $str {
                Some("|") => r.$clear(),
                Some(s) => r.$set(s.as_bytes()),
                None => {}
            }
        };
    }
    comp!(cur.1, set_scheme_str, clear_ref);
    comp!(cur.2, set_username_str, clear_username);
    comp!(cur.3, set_password_str, clear_password);
    comp!(cur.4, set_host_str, clear_host);
    comp!(cur.5, set_port_str, clear_port);
    comp!(cur.6, set_path_str, clear_path);
    comp!(cur.7, set_query_str, clear_query);
    comp!(cur.8, set_ref_str, clear_ref);
    r
}

#[test]
fn replace_standard_url_cases() {
    let _f = url_canon_test();
    let replace_cases: &[ReplaceCase] = &[
        (
            "http://www.google.com/foo?bar=baz#ref",
            None,
            None,
            None,
            None,
            None,
            Some("/"),
            Some("|"),
            Some("|"),
            "http://www.google.com/",
        ),
        (
            "http://a:b@google.com:22/foo;bar?baz@cat",
            Some("https"),
            Some("me"),
            Some("pw"),
            Some("host.com"),
            Some("99"),
            Some("/path"),
            Some("query"),
            Some("ref"),
            "https://me:pw@host.com:99/path?query#ref",
        ),
        (
            "http://a:b@google.com:22/foo?baz@cat",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "http://a:b@google.com:22/foo?baz@cat",
        ),
        (
            "http://a:b@google.com:22/foo?baz@cat",
            Some("filesystem"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "filesystem://a:b@google.com:22/foo?baz@cat",
        ),
    ];
    for cur in replace_cases {
        let parsed = parse_standard_url(cur.0.as_bytes());
        let r = setup_replacements(cur);
        let mut out = Vec::new();
        let mut out_parsed = Parsed::default();
        replace_standard_url(
            cur.0.as_bytes(),
            &parsed,
            &r,
            SchemeType::SchemeWithHostPortAndUserInformation,
            None,
            &mut out,
            &mut out_parsed,
        );
        assert_eq!(cur.9, text(&out), "{cur:?}");
    }
    // A path set from a source that is there but empty, or not there, is "/".
    let src = b"http://www.google.com/here_is_the_path";
    let parsed = parse_standard_url(src.as_slice());
    let mut r = Replacements::<u8>::default();
    r.set_path(b"x", Component::new(0, 0));
    let mut out1 = Vec::new();
    let mut new_parsed = Parsed::default();
    replace_standard_url(
        src.as_slice(),
        &parsed,
        &r,
        SchemeType::SchemeWithHostPortAndUserInformation,
        None,
        &mut out1,
        &mut new_parsed,
    );
    assert_eq!("http://www.google.com/", text(&out1));
    r.set_path(b"x", Component::default());
    let mut out2 = Vec::new();
    replace_standard_url(
        src.as_slice(),
        &parsed,
        &r,
        SchemeType::SchemeWithHostPortAndUserInformation,
        None,
        &mut out2,
        &mut new_parsed,
    );
    assert_eq!("http://www.google.com/", text(&out2));
}

#[test]
fn replace_file_url_cases() {
    let _f = url_canon_test();
    let replace_cases: &[ReplaceCase] = &[
        (
            "file:///C:/gaba?query#ref",
            None,
            None,
            None,
            Some("filer"),
            None,
            Some("/foo"),
            Some("b"),
            Some("c"),
            "file://filer/foo?b#c",
        ),
        (
            "file:///C:/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///C:/gaba?query#ref",
        ),
        (
            "file:///Y:",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///Y:",
        ),
        (
            "file:///Y:/",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///Y:/",
        ),
        (
            "file:///./Y",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///Y",
        ),
        (
            "file:///./Y:",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///Y:",
        ),
        (
            "file:///C:/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            Some("|"),
            "file:///C:/gaba",
        ),
        (
            "file:///C:/gaba",
            None,
            None,
            None,
            None,
            None,
            Some("interesting/"),
            None,
            None,
            "file:///interesting/",
        ),
        (
            "file:///home/gaba?query#ref",
            None,
            None,
            None,
            Some("filer"),
            None,
            Some("/foo"),
            Some("b"),
            Some("c"),
            "file://filer/foo?b#c",
        ),
        (
            "file:///home/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///home/gaba?query#ref",
        ),
        (
            "file:///home/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            Some("|"),
            "file:///home/gaba",
        ),
        (
            "file:///home/gaba",
            None,
            None,
            None,
            None,
            None,
            Some("interesting/"),
            None,
            None,
            "file:///interesting/",
        ),
        (
            "file:///C:/gaba?query#ref",
            Some("http"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "file:///C:/gaba?query#ref",
        ),
    ];
    for cur in replace_cases {
        let parsed = parse_file_url(cur.0.as_bytes());
        let r = setup_replacements(cur);
        let mut out = Vec::new();
        let mut out_parsed = Parsed::default();
        replace_file_url(
            cur.0.as_bytes(),
            &parsed,
            &r,
            None,
            &mut out,
            &mut out_parsed,
        );
        assert_eq!(cur.9, text(&out), "{cur:?}");
    }
}

#[test]
fn replace_file_system_url_cases() {
    let _f = url_canon_test();
    let replace_cases: &[ReplaceCase] = &[
        (
            "filesystem:file:///temporary/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            Some("/foo"),
            Some("b"),
            Some("c"),
            "filesystem:file:///temporary/foo?b#c",
        ),
        (
            "filesystem:file:///temporary/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "filesystem:file:///temporary/gaba?query#ref",
        ),
        (
            "filesystem:file:///temporary/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            Some("|"),
            "filesystem:file:///temporary/gaba",
        ),
        (
            "filesystem:file:///temporary/gaba?query#ref",
            None,
            None,
            None,
            None,
            None,
            Some("interesting/"),
            None,
            None,
            "filesystem:file:///temporary/interesting/?query#ref",
        ),
        (
            "filesystem:http://u:p@bar.com/t/gaba?query#ref",
            Some("http"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "filesystem:http://bar.com/t/gaba?query#ref",
        ),
        (
            "filesystem:http://u:p@bar.com/t/gaba?query#ref",
            None,
            Some("u2"),
            None,
            None,
            None,
            None,
            None,
            None,
            "filesystem:http://bar.com/t/gaba?query#ref",
        ),
        (
            "filesystem:http://u:p@bar.com/t/gaba?query#ref",
            None,
            None,
            Some("pw2"),
            None,
            None,
            None,
            None,
            None,
            "filesystem:http://bar.com/t/gaba?query#ref",
        ),
        (
            "filesystem:http://u:p@bar.com:80/t/gaba?query#ref",
            None,
            None,
            None,
            Some("foo.com"),
            None,
            None,
            None,
            None,
            "filesystem:http://bar.com/t/gaba?query#ref",
        ),
        (
            "filesystem:http://u:p@bar.com:40/t/gaba?query#ref",
            None,
            None,
            None,
            None,
            Some("41"),
            None,
            None,
            None,
            "filesystem:http://bar.com:40/t/gaba?query#ref",
        ),
    ];
    for cur in replace_cases {
        let parsed = parse_file_system_url(cur.0.as_bytes());
        let r = setup_replacements(cur);
        let mut out = Vec::new();
        let mut out_parsed = Parsed::default();
        replace_file_system_url(
            cur.0.as_bytes(),
            &parsed,
            &r,
            None,
            &mut out,
            &mut out_parsed,
        );
        assert_eq!(cur.9, text(&out), "{cur:?}");
    }
}

#[test]
fn replace_path_url_cases() {
    let _f = url_canon_test();
    let replace_cases: &[ReplaceCase] = &[
        (
            "data:foo",
            Some("javascript"),
            None,
            None,
            None,
            None,
            Some("alert('foo?');"),
            None,
            None,
            "javascript:alert('foo?');",
        ),
        (
            "data:foo", None, None, None, None, None, None, None, None, "data:foo",
        ),
        (
            "data:foo",
            Some("javascript"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "javascript:foo",
        ),
        (
            "data:foo",
            None,
            None,
            None,
            None,
            None,
            Some("bar"),
            None,
            None,
            "data:bar",
        ),
        (
            "data:foo",
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            None,
            None,
            "data:",
        ),
    ];
    for cur in replace_cases {
        let r = setup_replacements(cur);
        let mut out = Vec::new();
        let mut out_parsed = Parsed::default();
        replace_path_url(
            cur.0.as_bytes(),
            &parse_path_url(cur.0.as_bytes(), false),
            &r,
            &mut out,
            &mut out_parsed,
        );
        assert_eq!(cur.9, text(&out), "{cur:?}");
    }
}

#[test]
fn replace_mailto_url_cases() {
    let _f = url_canon_test();
    let replace_cases: &[ReplaceCase] = &[
        (
            "mailto:jon@foo.com?body=sup",
            Some("mailto"),
            None,
            None,
            None,
            None,
            Some("addr1"),
            Some("to=tony"),
            None,
            "mailto:addr1?to=tony",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "mailto:jon@foo.com?body=sup",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            Some("jason"),
            None,
            None,
            "mailto:jason?body=sup",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            None,
            Some("custom=1"),
            None,
            "mailto:jon@foo.com?custom=1",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            Some("jason"),
            Some("custom=1"),
            None,
            "mailto:jason?custom=1",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            None,
            Some(""),
            None,
            "mailto:jon@foo.com?",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            None,
            "mailto:jon@foo.com",
        ),
        (
            "mailto:jon@foo.com?body=sup",
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            None,
            None,
            "mailto:?body=sup",
        ),
        (
            "mailto:",
            None,
            None,
            None,
            None,
            None,
            Some("|"),
            Some("|"),
            None,
            "mailto:",
        ),
        (
            "mailto:addr1",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("BLAH"),
            "mailto:addr1",
        ),
    ];
    for cur in replace_cases {
        let parsed = parse_mailto_url(cur.0.as_bytes());
        let r = setup_replacements(cur);
        let mut out = Vec::new();
        let mut out_parsed = Parsed::default();
        replace_mailto_url(cur.0.as_bytes(), &parsed, &r, &mut out, &mut out_parsed);
        assert_eq!(cur.9, text(&out), "{cur:?}");
    }
}

/// CanonicalizeFileUrl's URLCase: input, expected, expected success, host, path.
type FileUrlCase = (&'static [u8], &'static str, bool, Component, Component);

#[cfg(windows)]
const FILE_URL_CASES: &[FileUrlCase] = &[
    (
        b"file:c:\\foo\\bar.html",
        "file:///C:/foo/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 16),
    ),
    (
        b"  File:c|////foo\\bar.html",
        "file:///C:////foo/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 19),
    ),
    (
        b"file:",
        "file:///",
        true,
        Component::new(0, -1),
        Component::new(7, 1),
    ),
    (
        b"file:UNChost/path",
        "file://unchost/path",
        true,
        Component::new(7, 7),
        Component::new(14, 5),
    ),
    (
        b"c:\\foo\\bar",
        "file:///C:/foo/bar",
        true,
        Component::new(0, -1),
        Component::new(7, 11),
    ),
    (
        b"C|/foo/bar",
        "file:///C:/foo/bar",
        true,
        Component::new(0, -1),
        Component::new(7, 11),
    ),
    (
        b"/C|\\foo\\bar",
        "file:///C:/foo/bar",
        true,
        Component::new(0, -1),
        Component::new(7, 11),
    ),
    (
        b"//C|/foo/bar",
        "file:///C:/foo/bar",
        true,
        Component::new(0, -1),
        Component::new(7, 11),
    ),
    (
        b"//server/file",
        "file://server/file",
        true,
        Component::new(7, 6),
        Component::new(13, 5),
    ),
    (
        b"\\\\server\\file",
        "file://server/file",
        true,
        Component::new(7, 6),
        Component::new(13, 5),
    ),
    (
        b"/\\server/file",
        "file://server/file",
        true,
        Component::new(7, 6),
        Component::new(13, 5),
    ),
    (
        b"file:c:foo/bar.html",
        "file:///C:/foo/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 16),
    ),
    (
        b"file:/\\/\\C:\\\\//foo\\bar.html",
        "file:///C:////foo/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 19),
    ),
    (
        b"file:///foo/bar.txt",
        "file:///foo/bar.txt",
        true,
        Component::new(0, -1),
        Component::new(7, 12),
    ),
    (
        b"FILE:/\\/\\7:\\\\//foo\\bar.html",
        "file://7:////foo/bar.html",
        false,
        Component::new(7, 2),
        Component::new(9, 16),
    ),
    (
        b"file:filer/home\\me",
        "file://filer/home/me",
        true,
        Component::new(7, 5),
        Component::new(12, 8),
    ),
    (
        b"file:///C:/foo/../../../bar.html",
        "file:///C:/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 12),
    ),
    (
        b"file:///C:/asdf#\xc2",
        "file:///C:/asdf#%EF%BF%BD",
        true,
        Component::new(0, -1),
        Component::new(7, 8),
    ),
    (
        b"file:///./s:",
        "file:///S:",
        true,
        Component::new(0, -1),
        Component::new(7, 3),
    ),
];

#[cfg(not(windows))]
const FILE_URL_CASES: &[FileUrlCase] = &[
    (
        b"file:///home/me",
        "file:///home/me",
        true,
        Component::new(0, -1),
        Component::new(7, 8),
    ),
    (
        b"file:c:\\foo\\bar.html",
        "file:///c:/foo/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 16),
    ),
    (
        b"file:c|//foo\\bar.html",
        "file:///c%7C//foo/bar.html",
        true,
        Component::new(0, -1),
        Component::new(7, 19),
    ),
    (
        b"file:///./s:",
        "file:///s:",
        true,
        Component::new(0, -1),
        Component::new(7, 3),
    ),
    (
        b"//",
        "file:///",
        true,
        Component::new(0, -1),
        Component::new(7, 1),
    ),
    (
        b"///",
        "file:///",
        true,
        Component::new(0, -1),
        Component::new(7, 1),
    ),
    (
        b"///test",
        "file:///test",
        true,
        Component::new(0, -1),
        Component::new(7, 5),
    ),
    (
        b"file://test",
        "file://test/",
        true,
        Component::new(7, 4),
        Component::new(11, 1),
    ),
    (
        b"file://localhost",
        "file://localhost/",
        true,
        Component::new(7, 9),
        Component::new(16, 1),
    ),
    (
        b"file://localhost/",
        "file://localhost/",
        true,
        Component::new(7, 9),
        Component::new(16, 1),
    ),
    (
        b"file://localhost/test",
        "file://localhost/test",
        true,
        Component::new(7, 9),
        Component::new(16, 5),
    ),
];

#[test]
fn canonicalize_file_url_cases() {
    let _f = url_canon_test();
    for &(input, expected, expected_success, expected_host, expected_path) in FILE_URL_CASES {
        let parsed = parse_file_url(input);
        let mut out_parsed = Parsed::default();
        let mut out = Vec::new();
        let success = canonicalize_file_url(input, &parsed, None, &mut out, &mut out_parsed);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, text(&out), "{input:?}");
        assert_eq!(Component::new(0, 4), out_parsed.scheme, "{input:?}");
        assert_eq!(expected_host, out_parsed.host, "{input:?}");
        assert_eq!(expected_path, out_parsed.path, "{input:?}");
    }
}

#[test]
fn canonicalize_file_system_url_cases() {
    let _f = url_canon_test();
    let cases: &[(&[u8], &str, bool)] = &[
        (
            b"Filesystem:htTp://www.Foo.com:80/tempoRary",
            "filesystem:http://www.foo.com/tempoRary/",
            true,
        ),
        (
            b"filesystem:httpS://www.foo.com/temporary/",
            "filesystem:https://www.foo.com/temporary/",
            true,
        ),
        (
            b"filesystem:http://www.foo.com//",
            "filesystem:http://www.foo.com//",
            false,
        ),
        (
            b"filesystem:http://www.foo.com/persistent/bob?query#ref",
            "filesystem:http://www.foo.com/persistent/bob?query#ref",
            true,
        ),
        (
            b"filesystem:fIle://\\temporary/",
            "filesystem:file:///temporary/",
            true,
        ),
        (
            b"filesystem:fiLe:///temporary",
            "filesystem:file:///temporary/",
            true,
        ),
        (
            b"filesystem:File:///temporary/Bob?qUery#reF",
            "filesystem:file:///temporary/Bob?qUery#reF",
            true,
        ),
        (b"FilEsysteM:htTp:E=/.", "filesystem:http://e=//", false),
    ];
    for &(input, expected, expected_success) in cases {
        let parsed = parse_file_system_url(input);
        let mut out_parsed = Parsed::default();
        let mut out = Vec::new();
        let success = canonicalize_file_system_url(input, &parsed, None, &mut out, &mut out_parsed);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, text(&out), "{input:?}");
        assert_eq!(Component::new(0, 10), out_parsed.scheme, "{input:?}");
        if success {
            assert!(out_parsed.path.len > 0, "{input:?}");
        }
    }
}

#[test]
fn canonicalize_path_url_cases() {
    let _f = url_canon_test();
    let path_cases: &[(&[u8], &str)] = &[
        (b"javascript:", "javascript:"),
        (b"JavaScript:Foo", "javascript:Foo"),
        (
            b"Foo:\":This /is interesting;?#",
            "foo:\":This /is interesting;?#",
        ),
        (b"javascript:\xef\xbf\xbf", "javascript:%EF%BF%BF"),
    ];
    for &(input, expected) in path_cases {
        let mut out_parsed = Parsed::default();
        let mut out = Vec::new();
        let success = canonicalize_path_url(
            input,
            &parse_path_url(input, true),
            &mut out,
            &mut out_parsed,
        );
        assert!(success, "{input:?}");
        assert_eq!(expected, text(&out), "{input:?}");
        assert_eq!(Component::default(), out_parsed.host, "{input:?}");
        if input.ends_with(b":") {
            assert_eq!(Component::default(), out_parsed.get_content(), "{input:?}");
        }
    }
}

#[test]
fn canonicalize_path_url_path_cases() {
    let _f = url_canon_test();
    let path_cases: &[(&[u8], &[u16], &str)] = &[
        (b"Foo", w!("Foo"), "Foo"),
        (
            b"\":This /is interesting;?#",
            w!("\":This /is interesting;?#"),
            "\":This /is interesting;?#",
        ),
        (b"\xef\xbf\xbf", w!("\u{ffff}"), "%EF%BF%BF"),
    ];
    for &(input, input16, expected) in path_cases {
        let mut out = Vec::new();
        let mut out_component = Component::default();
        canonicalize_path_url_path(Some(input), &mut out, &mut out_component);
        assert_eq!(expected, text(&out));
        assert_eq!(Component::create(0, expected.len()), out_component);
        let mut out16 = Vec::new();
        let mut out_component16 = Component::default();
        canonicalize_path_url_path(Some(input16), &mut out16, &mut out_component16);
        assert_eq!(expected, text(&out16));
        assert_eq!(Component::create(0, expected.len()), out_component16);
    }
}

#[test]
fn canonicalize_mailto_url_cases() {
    let _f = url_canon_test();
    let cases: &[(&[u8], &str, bool, Component, Component)] = &[
        (b"mailto:addr1\x00addr2?foo", "mailto:addr1%00addr2?foo", true, Component::new(7, 13), Component::new(21, 3)),
        (b"mailto:addr1", "mailto:addr1", true, Component::new(7, 5), Component::new(0, -1)),
        (b"mailto:addr1@foo.com", "mailto:addr1@foo.com", true, Component::new(7, 13), Component::new(0, -1)),
        (b"MaIlTo:addr1 \x09 ", "mailto:addr1", true, Component::new(7, 5), Component::new(0, -1)),
        (b"MaIlTo:addr1?to=jon", "mailto:addr1?to=jon", true, Component::new(7, 5), Component::new(13, 6)),
        (b"mailto:addr1,addr2", "mailto:addr1,addr2", true, Component::new(7, 11), Component::new(0, -1)),
        (b"mailto:addr1, addr2", "mailto:addr1,%20addr2", true, Component::new(7, 14), Component::new(0, -1)),
        (b"mailto:addr1, addr2?subject=one two ", "mailto:addr1,%20addr2?subject=one%20two", true, Component::new(7, 14), Component::new(22, 17)),
        (b"mailto:addr1%2caddr2", "mailto:addr1%2caddr2", true, Component::new(7, 13), Component::new(0, -1)),
        (b"mailto:\xf0\x90\x8c\x80", "mailto:%F0%90%8C%80", true, Component::new(7, 12), Component::new(0, -1)),
        (b"mailto:\xed\xa0\x80", "mailto:%EF%BF%BD%EF%BF%BD%EF%BF%BD", false, Component::new(7, 27), Component::new(0, -1)),
        (b"mailto:addr1?", "mailto:addr1?", true, Component::new(7, 5), Component::new(13, 0)),
        (b"mailto:! \"$&()+,-./09:;<=>@AZ[\\]&_`az{|}~\x7f?Query! \"$&()+,-./09:;<=>@AZ[\\]&_`az{|}~", "mailto:!%20%22$&()+,-./09:;%3C=%3E@AZ[\\]&_%60az%7B%7C%7D~%7F?Query!%20%22$&()+,-./09:;%3C=%3E@AZ[\\]&_`az{|}~", true, Component::new(7, 53), Component::new(61, 47)),
    ];
    for (i, &(input, expected, expected_success, expected_path, expected_query)) in
        cases.iter().enumerate()
    {
        // The first case's NUL is part of its input; the others end at their first NUL, as strlen ends them.
        let input = if i == 0 {
            &input[..22]
        } else {
            &input[..input.iter().position(|&b| b == 0).unwrap_or(input.len())]
        };
        let mut out_parsed = Parsed::default();
        let mut out = Vec::new();
        let success =
            canonicalize_mailto_url(input, &parse_mailto_url(input), &mut out, &mut out_parsed);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, text(&out), "{input:?}");
        assert_eq!(Component::new(0, 6), out_parsed.scheme, "{input:?}");
        assert_eq!(expected_path, out_parsed.path, "{input:?}");
        assert_eq!(expected_query, out_parsed.query, "{input:?}");
    }
}

/// ParsedIsEqual: every component but the inner URL's.
fn parsed_is_equal(a: &Parsed, b: &Parsed) -> bool {
    a.scheme == b.scheme
        && a.username == b.username
        && a.password == b.password
        && a.host == b.host
        && a.port == b.port
        && a.path == b.path
        && a.query == b.query
        && a.r#ref == b.r#ref
}

/// RelativeCase: base (canonical), base hierarchical, base is file, input, IsRelativeUrl succeeds, input is
/// relative, ResolveRelativeUrl succeeds, resolved.
type RelativeCase = (
    &'static str,
    bool,
    bool,
    &'static str,
    bool,
    bool,
    bool,
    Option<&'static str>,
);

const RELATIVE_CASES: &[RelativeCase] = &[
    (
        "http://host/a",
        true,
        false,
        "http://another/",
        true,
        false,
        false,
        None,
    ),
    (
        "http://host/a",
        true,
        false,
        "http:////another/",
        true,
        false,
        false,
        None,
    ),
    (
        "http://foo/bar",
        true,
        false,
        "",
        true,
        true,
        true,
        Some("http://foo/bar"),
    ),
    (
        "http://foo/bar#ref",
        true,
        false,
        "",
        true,
        true,
        true,
        Some("http://foo/bar"),
    ),
    (
        "http://foo/bar#",
        true,
        false,
        "",
        true,
        true,
        true,
        Some("http://foo/bar"),
    ),
    (
        "http://foo/bar",
        true,
        false,
        "  another  ",
        true,
        true,
        true,
        Some("http://foo/another"),
    ),
    (
        "http://foo/bar",
        true,
        false,
        "  .  ",
        true,
        true,
        true,
        Some("http://foo/"),
    ),
    (
        "http://foo/bar",
        true,
        false,
        " \u{9} ",
        true,
        true,
        true,
        Some("http://foo/bar"),
    ),
    (
        "http://host/a",
        true,
        false,
        "http:path",
        true,
        true,
        true,
        Some("http://host/path"),
    ),
    (
        "http://host/a/",
        true,
        false,
        "http:path",
        true,
        true,
        true,
        Some("http://host/a/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "http:/path",
        true,
        true,
        true,
        Some("http://host/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "HTTP:/path",
        true,
        true,
        true,
        Some("http://host/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "https:host2",
        true,
        false,
        false,
        None,
    ),
    (
        "http://host/a",
        true,
        false,
        "htto:/host2",
        true,
        false,
        false,
        None,
    ),
    (
        "http://host/a",
        true,
        false,
        "/b/c/d",
        true,
        true,
        true,
        Some("http://host/b/c/d"),
    ),
    (
        "http://host/a",
        true,
        false,
        "\\b\\c\\d",
        true,
        true,
        true,
        Some("http://host/b/c/d"),
    ),
    (
        "http://host/a",
        true,
        false,
        "/b/../c",
        true,
        true,
        true,
        Some("http://host/c"),
    ),
    (
        "http://host/a?b#c",
        true,
        false,
        "/b/../c",
        true,
        true,
        true,
        Some("http://host/c"),
    ),
    (
        "http://host/a",
        true,
        false,
        "\\b/../c?x#y",
        true,
        true,
        true,
        Some("http://host/c?x#y"),
    ),
    (
        "http://host/a?b#c",
        true,
        false,
        "/b/../c?x#y",
        true,
        true,
        true,
        Some("http://host/c?x#y"),
    ),
    (
        "http://host/a",
        true,
        false,
        "b",
        true,
        true,
        true,
        Some("http://host/b"),
    ),
    (
        "http://host/a",
        true,
        false,
        "bc/de",
        true,
        true,
        true,
        Some("http://host/bc/de"),
    ),
    (
        "http://host/a/",
        true,
        false,
        "bc/de?query#ref",
        true,
        true,
        true,
        Some("http://host/a/bc/de?query#ref"),
    ),
    (
        "http://host/a/",
        true,
        false,
        ".",
        true,
        true,
        true,
        Some("http://host/a/"),
    ),
    (
        "http://host/a/",
        true,
        false,
        "..",
        true,
        true,
        true,
        Some("http://host/"),
    ),
    (
        "http://host/a/",
        true,
        false,
        "./..",
        true,
        true,
        true,
        Some("http://host/"),
    ),
    (
        "http://host/a/",
        true,
        false,
        "../.",
        true,
        true,
        true,
        Some("http://host/"),
    ),
    (
        "http://host/a/",
        true,
        false,
        "././.",
        true,
        true,
        true,
        Some("http://host/a/"),
    ),
    (
        "http://host/a?query#ref",
        true,
        false,
        "../../../foo",
        true,
        true,
        true,
        Some("http://host/foo"),
    ),
    (
        "http://host/a",
        true,
        false,
        "?foo=bar",
        true,
        true,
        true,
        Some("http://host/a?foo=bar"),
    ),
    (
        "http://host/a?x=y#z",
        true,
        false,
        "?",
        true,
        true,
        true,
        Some("http://host/a?"),
    ),
    (
        "http://host/a?x=y#z",
        true,
        false,
        "?foo=bar#com",
        true,
        true,
        true,
        Some("http://host/a?foo=bar#com"),
    ),
    (
        "http://host/a",
        true,
        false,
        "#ref",
        true,
        true,
        true,
        Some("http://host/a#ref"),
    ),
    (
        "http://host/a#b",
        true,
        false,
        "#",
        true,
        true,
        true,
        Some("http://host/a#"),
    ),
    (
        "http://host/a?foo=bar#hello",
        true,
        false,
        "#bye",
        true,
        true,
        true,
        Some("http://host/a?foo=bar#bye"),
    ),
    (
        "data:foobar",
        false,
        false,
        "baz.html",
        false,
        false,
        false,
        None,
    ),
    (
        "data:foobar",
        false,
        false,
        "data:baz",
        true,
        false,
        false,
        None,
    ),
    (
        "data:foobar",
        false,
        false,
        "data:/base",
        true,
        false,
        false,
        None,
    ),
    (
        "data:foobar",
        false,
        false,
        "http://host/",
        true,
        false,
        false,
        None,
    ),
    (
        "data:foobar",
        false,
        false,
        "http:host",
        true,
        false,
        false,
        None,
    ),
    ("data:foobar", false, false, "", false, false, false, None),
    (
        "http://foo/bar",
        true,
        false,
        "./asd:fgh",
        true,
        true,
        true,
        Some("http://foo/asd:fgh"),
    ),
    (
        "http://foo/bar",
        true,
        false,
        ":foo",
        true,
        true,
        true,
        Some("http://foo/:foo"),
    ),
    (
        "http://foo/bar",
        true,
        false,
        " hello world",
        true,
        true,
        true,
        Some("http://foo/hello%20world"),
    ),
    ("data:asdf", false, false, ":foo", false, false, false, None),
    (
        "data:asdf",
        false,
        false,
        "bad(':foo')",
        false,
        false,
        false,
        None,
    ),
    (
        "http://host/a",
        true,
        false,
        ";foo",
        true,
        true,
        true,
        Some("http://host/;foo"),
    ),
    (
        "http://host/a;",
        true,
        false,
        ";foo",
        true,
        true,
        true,
        Some("http://host/;foo"),
    ),
    (
        "http://host/a",
        true,
        false,
        ";/../bar",
        true,
        true,
        true,
        Some("http://host/bar"),
    ),
    (
        "http://host/a",
        true,
        false,
        "//another",
        true,
        true,
        true,
        Some("http://another/"),
    ),
    (
        "http://host/a",
        true,
        false,
        "//another/path?query#ref",
        true,
        true,
        true,
        Some("http://another/path?query#ref"),
    ),
    (
        "http://host/a",
        true,
        false,
        "///another/path",
        true,
        true,
        true,
        Some("http://another/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "//Another\\path",
        true,
        true,
        true,
        Some("http://another/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "//",
        true,
        true,
        false,
        Some("http:"),
    ),
    (
        "http://host/a",
        true,
        false,
        "\\/another/path",
        true,
        true,
        true,
        Some("http://another/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "/\\Another\\path",
        true,
        true,
        true,
        Some("http://another/path"),
    ),
    (
        "http://host/a",
        true,
        false,
        "/c:\\foo",
        true,
        true,
        true,
        Some("http://host/c:/foo"),
    ),
    (
        "http://host/a",
        true,
        false,
        "//c:\\foo",
        true,
        true,
        true,
        Some("http://c/foo"),
    ),
    (
        "file://host/a",
        true,
        true,
        "/",
        true,
        true,
        true,
        Some("file://host/"),
    ),
    (
        "file://host/a",
        true,
        true,
        "//",
        true,
        true,
        true,
        Some("file:///"),
    ),
    (
        "file://host/a",
        true,
        true,
        "/b",
        true,
        true,
        true,
        Some("file://host/b"),
    ),
    (
        "file://host/a",
        true,
        true,
        "//b",
        true,
        true,
        true,
        Some("file://b/"),
    ),
    (
        "file:///foo.txt",
        true,
        true,
        "//host:80/bar.txt",
        true,
        true,
        false,
        Some("file://host:80/bar.txt"),
    ),
    (
        "filesystem:http://host/t/path",
        true,
        false,
        "filesystem:http://host/t/path2",
        true,
        false,
        false,
        None,
    ),
    (
        "filesystem:http://host/t/path",
        true,
        false,
        "filesystem:https://host/t/path2",
        true,
        false,
        false,
        None,
    ),
    (
        "filesystem:http://host/t/path",
        true,
        false,
        "http://host/t/path2",
        true,
        false,
        false,
        None,
    ),
    (
        "http://host/t/path",
        true,
        false,
        "filesystem:http://host/t/path2",
        true,
        false,
        false,
        None,
    ),
    (
        "filesystem:http://host/t/path",
        true,
        false,
        "./path2",
        true,
        true,
        true,
        Some("filesystem:http://host/t/path2"),
    ),
    (
        "filesystem:http://host/t/path/",
        true,
        false,
        "path2",
        true,
        true,
        true,
        Some("filesystem:http://host/t/path/path2"),
    ),
    (
        "filesystem:http://host/t/path",
        true,
        false,
        "filesystem:http:path2",
        true,
        false,
        false,
        None,
    ),
    (
        "about:blank",
        false,
        false,
        "http://X/A",
        true,
        false,
        true,
        Some(""),
    ),
    (
        "about:blank",
        false,
        false,
        "content://content.Provider/",
        true,
        false,
        true,
        Some(""),
    ),
];

#[cfg(windows)]
const PLATFORM_RELATIVE_CASES: &[RelativeCase] = &[
    (
        "file:///C:/foo",
        true,
        true,
        "http://host/",
        true,
        false,
        false,
        None,
    ),
    (
        "file:///C:/foo",
        true,
        true,
        "bar",
        true,
        true,
        true,
        Some("file:///C:/bar"),
    ),
    (
        "file:///C:/foo",
        true,
        true,
        "../../../bar.html",
        true,
        true,
        true,
        Some("file:///C:/bar.html"),
    ),
    (
        "file:///C:/foo",
        true,
        true,
        "/../bar.html",
        true,
        true,
        true,
        Some("file:///C:/bar.html"),
    ),
    (
        "http://host/a",
        true,
        false,
        "\\\\another\\path",
        true,
        false,
        false,
        None,
    ),
    (
        "file:///C:/something",
        true,
        true,
        "//c:/foo",
        true,
        true,
        true,
        Some("file:///C:/foo"),
    ),
    (
        "file:///C:/something",
        true,
        true,
        "//localhost/c:/foo",
        true,
        true,
        true,
        Some("file:///C:/foo"),
    ),
    ("file:///C:/foo", true, true, "c:", true, false, false, None),
    (
        "file:///C:/foo",
        true,
        true,
        "c:/foo",
        true,
        false,
        false,
        None,
    ),
    (
        "http://host/a",
        true,
        false,
        "c:\\foo",
        true,
        false,
        false,
        None,
    ),
    (
        "file:///C:/foo",
        true,
        true,
        "/z:/bar",
        true,
        true,
        true,
        Some("file:///Z:/bar"),
    ),
    (
        "file:///C:/foo",
        true,
        true,
        "/bar",
        true,
        true,
        true,
        Some("file:///C:/bar"),
    ),
    (
        "file://localhost/C:/foo",
        true,
        true,
        "/bar",
        true,
        true,
        true,
        Some("file://localhost/C:/bar"),
    ),
    (
        "file:///C:/foo/com/",
        true,
        true,
        "/bar",
        true,
        true,
        true,
        Some("file:///C:/bar"),
    ),
    (
        "file:///C:/something",
        true,
        true,
        "//somehost/path",
        true,
        true,
        true,
        Some("file://somehost/path"),
    ),
    (
        "file:///C:/something",
        true,
        true,
        "/\\//somehost/path",
        true,
        true,
        true,
        Some("file://somehost/path"),
    ),
];

#[cfg(not(windows))]
const PLATFORM_RELATIVE_CASES: &[RelativeCase] = &[(
    "http://host/a",
    true,
    false,
    "\\\\Another\\path",
    true,
    true,
    true,
    Some("http://another/path"),
)];

#[test]
fn resolve_relative_url_cases() {
    let _f = url_canon_test();
    for &(
        base,
        is_base_hier,
        is_base_file,
        test,
        succeed_relative,
        is_rel,
        succeed_resolve,
        resolved,
    ) in RELATIVE_CASES.iter().chain(PLATFORM_RELATIVE_CASES)
    {
        let parse = |spec: &[u8]| {
            if is_base_file {
                parse_file_url(spec)
            } else if is_base_hier {
                parse_standard_url(spec)
            } else {
                parse_path_url(spec, false)
            }
        };
        let parsed = parse(base.as_bytes());
        let mut is_relative = false;
        let mut relative_component = Component::default();
        let succeed_is_rel = is_relative_url(
            base.as_bytes(),
            &parsed,
            test.as_bytes(),
            is_base_hier,
            &mut is_relative,
            &mut relative_component,
        );
        assert_eq!(
            succeed_relative, succeed_is_rel,
            "succeed is rel failure on {test}"
        );
        assert_eq!(is_rel, is_relative, "is rel failure on {test}");
        if succeed_is_rel && is_relative && is_rel {
            let mut out = Vec::new();
            let mut resolved_parsed = Parsed::default();
            let succeed = resolve_relative_url(
                base.as_bytes(),
                &parsed,
                is_base_file,
                test.as_bytes(),
                relative_component,
                None,
                &mut out,
                &mut resolved_parsed,
            );
            assert_eq!(succeed_resolve, succeed, "on {test}");
            assert_eq!(resolved, Some(text(&out)), "on {test}");
            assert!(parsed_is_equal(&parse(&out), &resolved_parsed), "on {test}");
        }
    }
}

/// URLCanonTest::TestNonSpecialResolveRelativeURL's case: base, input, base hierarchical, base valid, relative,
/// resolves, resolved.
type ResolveRelativeUrlCase = (
    &'static str,
    &'static str,
    bool,
    bool,
    bool,
    bool,
    &'static str,
);

#[test]
fn non_special_resolve_relative_url() {
    let _f = url_canon_test();
    let cases: &[ResolveRelativeUrlCase] = &[(
        "git://host",
        "path",
        true,
        true,
        true,
        true,
        "git://host/path",
    )];
    for &(
        base,
        rel,
        is_base_hier,
        _,
        expected_is_relative,
        expected_succeed_resolve,
        expected_resolved_url,
    ) in cases
    {
        let parsed = parse_non_special_url(base.as_bytes());
        let mut is_relative = false;
        let mut relative_component = Component::default();
        let succeed_is_rel = is_relative_url(
            base.as_bytes(),
            &parsed,
            rel.as_bytes(),
            is_base_hier,
            &mut is_relative,
            &mut relative_component,
        );
        assert_eq!(expected_is_relative, is_relative, "{base} {rel}");
        if succeed_is_rel && is_relative {
            let mut out = Vec::new();
            let mut resolved_parsed = Parsed::default();
            let succeed_resolve = resolve_relative_url(
                base.as_bytes(),
                &parsed,
                is_base_hier,
                rel.as_bytes(),
                relative_component,
                None,
                &mut out,
                &mut resolved_parsed,
            );
            assert_eq!(expected_succeed_resolve, succeed_resolve, "{base} {rel}");
            assert_eq!(expected_resolved_url, text(&out), "{base} {rel}");
        }
    }
}

#[test]
fn replacement_overflow() {
    let _f = url_canon_test();
    // A replacement far longer than the base is written whole.
    let src = b"file:///C:/foo/bar";
    let parsed = parse_file_url(src.as_slice());
    let new_query: Vec<u16> = vec![u16::from(b'a'); 4800];
    let new_path = utf16("/foo");
    let mut repl = Replacements::<u16>::default();
    repl.set_path_str(&new_path);
    repl.set_query_str(&new_query);
    let mut repl_parsed = Parsed::default();
    let mut out = Vec::new();
    replace_file_url(
        src.as_slice(),
        &parsed,
        &repl,
        None,
        &mut out,
        &mut repl_parsed,
    );
    let expected = format!("file:///foo?{}", "a".repeat(new_query.len()));
    assert_eq!(expected, text(&out));
}

#[test]
fn default_port_for_scheme_cases() {
    let _f = url_canon_test();
    let cases: &[(&str, i32)] = &[
        ("http", 80),
        ("https", 443),
        ("ftp", 21),
        ("ws", 80),
        ("wss", 443),
        ("fake-scheme", -1),
        ("HTTP", -1),
        ("HTTPS", -1),
        ("FTP", -1),
        ("WS", -1),
        ("WSS", -1),
    ];
    for &(scheme, expected_port) in cases {
        assert_eq!(
            expected_port,
            default_port_for_scheme(scheme.as_bytes()),
            "{scheme}"
        );
    }
}

#[test]
fn find_windows_drive_letter_cases() {
    let _f = url_canon_test();
    let cases: &[(&str, i32, i32, Option<usize>)] = &[
        ("/", 0, -1, None),
        ("c:/foo", 0, -1, Some(0)),
        ("/c:/foo", 0, -1, Some(1)),
        ("//c:/foo", 0, -1, None),
        ("\\C|\\foo", 0, -1, Some(1)),
        ("/cd:/foo", 0, -1, None),
        ("/./c:/foo", 0, -1, Some(3)),
        ("/.//c:/foo", 0, -1, None),
        ("/././c:/foo", 0, -1, Some(5)),
        ("/abc/c:/foo", 0, -1, None),
        ("/abc/./../c:/foo", 0, -1, Some(10)),
        ("/c:/c:/foo", 3, -1, Some(1)),
        ("/c:/foo", 3, -1, None),
        ("/c:/foo", 0, 1, None),
    ];
    for &(spec, begin, end, expected_drive_letter_pos) in cases {
        let end = if end == -1 { spec.len() as i32 } else { end };
        let range = super::third_party::mozilla::url_parse::make_range(begin, end);
        assert_eq!(
            expected_drive_letter_pos,
            find_windows_drive_letter(range.maybe_as_view_on(spec.as_bytes())),
            "for {spec}[{begin}:{end}] (UTF-8)"
        );
        let spec16 = utf16(spec);
        assert_eq!(
            expected_drive_letter_pos,
            find_windows_drive_letter(range.maybe_as_view_on(&spec16)),
            "for {spec}[{begin}:{end}] (UTF-16)"
        );
    }
}

#[test]
fn string_to_uint64_with_base_cases() {
    let _f = url_canon_test();
    let test_cases: &[(&str, u64, u64)] = &[
        ("1", 10, 1),
        ("-1", 10, 0),
        ("a", 10, 0),
        ("a", 16, 10),
        ("123", 10, 123),
        ("0", 10, 0),
        ("18446744073709551615", 10, 18446744073709551615),
        ("1A", 16, 26),
        ("FF", 16, 255),
        ("FFFFFFFFFFFFFFFF", 16, 18446744073709551615),
        ("10", 8, 8),
        ("77", 8, 63),
        ("1010", 2, 10),
        ("1111", 2, 15),
        (
            "1000000000000000000000000000000000000000000000000000000000000000",
            2,
            9223372036854775808,
        ),
        ("123Z", 10, 123),
        ("1G", 16, 1),
        ("08", 8, 0),
        ("", 10, 0),
        (" 1", 10, 0),
        ("+2", 10, 0),
        ("0644", 10, 644),
        ("0xFF", 10, 0),
        ("0xFF", 16, 0),
        ("1e10", 10, 1),
        ("eF", 16, 239),
        ("1z", 36, 71),
        ("1 001", 10, 1),
        ("1,001", 10, 1),
        ("1_001", 10, 1),
        ("1'001", 10, 1),
        ("1.001", 10, 1),
        ("1000000000000000F", 16, 15),
    ];
    for &(input, base, expected) in test_cases {
        assert_eq!(
            expected,
            string_to_uint64_with_base(input.as_bytes(), base),
            "{input} in base {base}"
        );
    }
}
