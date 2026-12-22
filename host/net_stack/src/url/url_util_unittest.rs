//! url/url_util_unittest.cc at 159.0.8154.112, case for case. Each URLUtilTest runs under its own
//! ScopedSchemeRegistryForTests, as the fixture does.

use super::third_party::mozilla::url_parse::{
    Component, Parsed, parse_non_special_url, parse_standard_url,
};
use super::url_canon::{Replacements, SchemeType};
use super::url_constants::{
    FILE_SCHEME, FILE_SYSTEM_SCHEME, FTP_SCHEME, HTTP_SCHEME, HTTPS_SCHEME, WS_SCHEME, WSS_SCHEME,
};
use super::url_util::*;

fn url_util_test() -> ScopedSchemeRegistryForTests {
    ScopedSchemeRegistryForTests::new()
}

fn text(output: &[u8]) -> &str {
    std::str::from_utf8(output).expect("canonical output is ASCII")
}

#[test]
fn find_and_compare_scheme_cases() {
    let _f = url_util_test();
    let mut found_scheme = Component::default();
    let str1 = b"http://www.com/".as_slice();
    assert!(find_and_compare_scheme(str1, "http", None));
    assert!(find_and_compare_scheme(
        str1,
        "http",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::new(0, 4));
    assert!(!find_and_compare_scheme(
        str1,
        "https",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::new(0, 4));
    // A scheme with no colon is no scheme.
    assert!(!find_and_compare_scheme(
        b"httpfoobar".as_slice(),
        "http",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::default());
    // An empty scheme.
    assert!(find_and_compare_scheme(
        b":foo.com/".as_slice(),
        "",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::new(0, 0));
    assert!(!find_and_compare_scheme(
        b"".as_slice(),
        "",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::default());
    // Tabs and newlines are removed before the scheme is extracted.
    assert!(find_and_compare_scheme(
        b" \r\n\tjav\ra\nscri\tpt:alert(1)".as_slice(),
        "javascript",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::new(1, 10));
    // Other control characters are not.
    assert!(!find_and_compare_scheme(
        b"\x02jav\x02scr\x03ipt:alert(1)".as_slice(),
        "javascript",
        Some(&mut found_scheme)
    ));
    assert_eq!(found_scheme, Component::new(1, 11));
}

#[test]
fn is_standard_cases() {
    let _f = url_util_test();
    assert!(is_standard(b"http".as_slice()));
    assert!(!is_standard(b"foo".as_slice()));
}

#[test]
fn is_referrer_scheme_cases() {
    let _f = url_util_test();
    assert!(is_referrer_scheme(Some(b"http".as_slice())));
    assert!(!is_referrer_scheme(Some(b"foo".as_slice())));
}

#[test]
fn add_referrer_scheme_case() {
    let _f = url_util_test();
    assert!(!is_referrer_scheme(Some(b"foo".as_slice())));
    let _scoped = ScopedSchemeRegistryForTests::new();
    add_referrer_scheme("foo", SchemeType::SchemeWithHost);
    assert!(is_referrer_scheme(Some(b"foo".as_slice())));
}

#[test]
fn shutdown_cleans_up_schemes() {
    assert!(!is_referrer_scheme(Some(b"foo".as_slice())));
    {
        let _scoped = ScopedSchemeRegistryForTests::new();
        add_referrer_scheme("foo", SchemeType::SchemeWithHost);
        assert!(is_referrer_scheme(Some(b"foo".as_slice())));
    }
    assert!(!is_referrer_scheme(Some(b"foo".as_slice())));
}

#[test]
fn get_standard_scheme_type_cases() {
    let _f = url_util_test();
    let mut scheme_type = SchemeType::SchemeWithoutAuthority;
    assert!(get_standard_scheme_type(
        Some(b"http".as_slice()),
        &mut scheme_type
    ));
    assert_eq!(
        SchemeType::SchemeWithHostPortAndUserInformation,
        scheme_type
    );
    scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    assert!(get_standard_scheme_type(
        Some(b"filesystem".as_slice()),
        &mut scheme_type
    ));
    assert_eq!(SchemeType::SchemeWithoutAuthority, scheme_type);
    scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    assert!(!get_standard_scheme_type(
        Some(b"foo".as_slice()),
        &mut scheme_type
    ));
}

#[test]
fn get_standard_schemes_case() {
    let _f = url_util_test();
    let expected = [
        HTTPS_SCHEME,
        HTTP_SCHEME,
        FILE_SCHEME,
        FTP_SCHEME,
        WSS_SCHEME,
        WS_SCHEME,
        FILE_SYSTEM_SCHEME,
        "foo",
    ];
    add_standard_scheme("foo", SchemeType::SchemeWithoutAuthority);
    assert_eq!(expected.map(str::to_owned).to_vec(), get_standard_schemes());
}

/// Replacing components of an empty spec, with an empty Parsed, does not crash.
#[test]
fn replace_components_case() {
    let _f = url_util_test();
    let parsed = Parsed::default();
    let mut output = Vec::new();
    let mut new_parsed = Parsed::default();
    let mut replacements = Replacements::<u8>::default();
    replacements.set_ref_str(b"test");
    replace_components(
        b"",
        &parsed,
        &replacements,
        None,
        &mut output,
        &mut new_parsed,
    );
    replacements.clear_ref();
    replacements.set_host_str(b"test");
    replace_components(
        b"",
        &parsed,
        &replacements,
        None,
        &mut output,
        &mut new_parsed,
    );
    replacements.clear_host();
    replace_components(
        b"",
        &parsed,
        &replacements,
        None,
        &mut output,
        &mut new_parsed,
    );
}

fn check_replace_scheme(base_url: &str, scheme: &str) -> String {
    let mut original = Vec::new();
    let mut original_parsed = Parsed::default();
    canonicalize(
        base_url.as_bytes(),
        true,
        None,
        &mut original,
        &mut original_parsed,
    );
    let mut replacements = Replacements::<u8>::default();
    replacements.set_scheme_str(scheme.as_bytes());
    let mut output = Vec::new();
    let mut output_parsed = Parsed::default();
    replace_components(
        &original,
        &original_parsed,
        &replacements,
        None,
        &mut output,
        &mut output_parsed,
    );
    text(&output).to_owned()
}

#[test]
fn replace_scheme() {
    let _f = url_util_test();
    assert_eq!(
        "https://google.com/",
        check_replace_scheme("http://google.com/", "https")
    );
    assert_eq!(
        "file://google.com/",
        check_replace_scheme("http://google.com/", "file")
    );
    assert_eq!(
        "http://home/Build",
        check_replace_scheme("file:///Home/Build", "http")
    );
    assert_eq!(
        "javascript:foo",
        check_replace_scheme("about:foo", "javascript")
    );
    assert_eq!(
        "://google.com/",
        check_replace_scheme("http://google.com/", "")
    );
    assert_eq!(
        "http://google.com/",
        check_replace_scheme("about:google.com", "http")
    );
    assert_eq!("http:", check_replace_scheme("", "http"));
    #[cfg(windows)]
    assert_eq!(
        "file:///E:/foo/",
        check_replace_scheme("http://localhost/e:foo/", "file")
    );
    assert_eq!(
        "about://google.com/",
        check_replace_scheme("http://google.com/", "about")
    );
    assert_eq!(
        "http://example.com/%20hello%20#%20world",
        check_replace_scheme("myscheme:example.com/ hello # world ", "http")
    );
}

#[test]
fn decode_url_escape_sequences_cases() {
    let _f = url_util_test();
    let decode_cases: &[(&[u8], &str)] = &[
        (b"hello, world", "hello, world"),
        (
            b"%01%02%03%04%05%06%07%08%09%0a%0B%0C%0D%0e%0f/",
            "\u{1}\u{2}\u{3}\u{4}\u{5}\u{6}\u{7}\u{8}\u{9}\u{a}\u{b}\u{c}\u{d}\u{e}\u{f}/",
        ),
        (
            b"%10%11%12%13%14%15%16%17%18%19%1a%1B%1C%1D%1e%1f/",
            "\u{10}\u{11}\u{12}\u{13}\u{14}\u{15}\u{16}\u{17}\u{18}\u{19}\u{1a}\u{1b}\u{1c}\u{1d}\u{1e}\u{1f}/",
        ),
        (
            b"%20%21%22%23%24%25%26%27%28%29%2a%2B%2C%2D%2e%2f/",
            " !\"#$%&'()*+,-.//",
        ),
        (
            b"%30%31%32%33%34%35%36%37%38%39%3a%3B%3C%3D%3e%3f/",
            "0123456789:;<=>?/",
        ),
        (
            b"%40%41%42%43%44%45%46%47%48%49%4a%4B%4C%4D%4e%4f/",
            "@ABCDEFGHIJKLMNO/",
        ),
        (
            b"%50%51%52%53%54%55%56%57%58%59%5a%5B%5C%5D%5e%5f/",
            "PQRSTUVWXYZ[\\]^_/",
        ),
        (
            b"%60%61%62%63%64%65%66%67%68%69%6a%6B%6C%6D%6e%6f/",
            "`abcdefghijklmno/",
        ),
        (
            b"%70%71%72%73%74%75%76%77%78%79%7a%7B%7C%7D%7e%7f/",
            "pqrstuvwxyz{|}~\u{7f}/",
        ),
        (b"%e4%bd%a0%e5%a5%bd", "\u{4f60}\u{597d}"),
        (b"%ef%bf%bf", "\u{ffff}"),
        (b"%ef%b7%90", "\u{fdd0}"),
        (b"%ef%bf%bd", "\u{fffd}"),
    ];
    for &(input, output) in decode_cases {
        for mode in [DecodeUrlMode::Utf8OrIsomorphic, DecodeUrlMode::Utf8] {
            let mut out = Vec::new();
            decode_url_escape_sequences(input, mode, &mut out);
            assert_eq!(output, String::from_utf16(&out).unwrap(), "{input:?}");
            assert_eq!(
                output,
                decode_url_escape_sequences_to_string(input, mode),
                "{input:?}"
            );
        }
    }
    // An escaped NUL is decoded, not kept escaped.
    let mut zero_output = Vec::new();
    decode_url_escape_sequences(b"%00", DecodeUrlMode::Utf8, &mut zero_output);
    assert_ne!("%00", String::from_utf16(&zero_output).unwrap());
    assert_ne!(
        "%00",
        decode_url_escape_sequences_to_string(b"%00", DecodeUrlMode::Utf8)
    );
    let utf8_decode_cases: &[(&[u8], &[u16], &[u16])] = &[
        (
            b"%e4%a0%e5%a5%bd",
            &[0x00e4, 0x00a0, 0x00e5, 0x00a5, 0x00bd],
            &[0xfffd, 0x597d],
        ),
        (
            b"%e5%a5%bd%e4%a0",
            &[0x00e5, 0x00a5, 0x00bd, 0x00e4, 0x00a0],
            &[0x597d, 0xfffd],
        ),
        (
            b"%e4%a0%e5%bd",
            &[0x00e4, 0x00a0, 0x00e5, 0x00bd],
            &[0xfffd, 0xfffd],
        ),
    ];
    for &(input, expected_iso, expected_utf8) in utf8_decode_cases {
        let mut output_iso = Vec::new();
        decode_url_escape_sequences(input, DecodeUrlMode::Utf8OrIsomorphic, &mut output_iso);
        assert_eq!(expected_iso, output_iso.as_slice(), "{input:?}");
        let mut output_utf8 = Vec::new();
        decode_url_escape_sequences(input, DecodeUrlMode::Utf8, &mut output_utf8);
        assert_eq!(expected_utf8, output_utf8.as_slice(), "{input:?}");
    }
}

#[test]
fn test_encode_uri_component() {
    let _f = url_util_test();
    let encode_cases: &[(&[u8], &str)] = &[
        (b"hello, world", "hello%2C%20world"),
        (
            b"\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f",
            "%01%02%03%04%05%06%07%08%09%0A%0B%0C%0D%0E%0F",
        ),
        (
            b"\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f",
            "%10%11%12%13%14%15%16%17%18%19%1A%1B%1C%1D%1E%1F",
        ),
        (b" !\"#$%&'()*+,-./", "%20!%22%23%24%25%26%27()*%2B%2C-.%2F"),
        (b"0123456789:;<=>?", "0123456789%3A%3B%3C%3D%3E%3F"),
        (b"@ABCDEFGHIJKLMNO", "%40ABCDEFGHIJKLMNO"),
        (b"PQRSTUVWXYZ[\\]^_", "PQRSTUVWXYZ%5B%5C%5D%5E_"),
        (b"`abcdefghijklmno", "%60abcdefghijklmno"),
        (b"pqrstuvwxyz{|}~\x7f", "pqrstuvwxyz%7B%7C%7D~%7F"),
    ];
    for &(input, output) in encode_cases {
        let mut buffer = Vec::new();
        encode_uri_component(input, &mut buffer);
        assert_eq!(output, text(&buffer), "{input:?}");
    }
}

#[test]
fn potentially_dangling_markup() {
    let _f = url_util_test();
    let cases: &[(&[u8], &[u8], bool, &str)] = &[
        (
            b"https://example.com/",
            b"/path<",
            false,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"\x0a/path<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"\x0d/path<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"\x09/path<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"/pa\x0ath<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"/pa\x0dth<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"/pa\x09th<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"/path\x0a<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"/path\x0d<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"/path\x0d<",
            true,
            "https://example.com/path%3C",
        ),
        (
            b"https://example.com/",
            b"\x0a/<path",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"\x0d/<path",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"\x09/<path",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"/<pa\x0ath",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"/<pa\x0dth",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"/<pa\x09th",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"/<path\x0a",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"/<path\x0d",
            true,
            "https://example.com/%3Cpath",
        ),
        (
            b"https://example.com/",
            b"/<path\x0d",
            true,
            "https://example.com/%3Cpath",
        ),
    ];
    for &(base, rel, potentially_dangling_markup, out) in cases {
        let base_parsed = parse_standard_url(base);
        let mut resolved = Vec::new();
        let mut resolved_parsed = Parsed::default();
        assert!(
            resolve_relative(
                base,
                &base_parsed,
                rel,
                None,
                &mut resolved,
                &mut resolved_parsed
            ),
            "{rel:?}"
        );
        assert_eq!(
            potentially_dangling_markup, resolved_parsed.potentially_dangling_markup,
            "{rel:?}"
        );
        assert_eq!(out, text(&resolved), "{rel:?}");
    }
}

#[test]
fn data_url_whitespace_handling_is_scheme_case_insensitive() {
    let _f = url_util_test();
    let cases: &[(&[u8], &str, bool)] = &[
        (b"data:text/html,a\x0ab", "data:text/html,a%0Ab", false),
        (b"DATA:text/html,a\x0ab", "data:text/html,a%0Ab", false),
        (b"Data:text/html,a\x0ab", "data:text/html,a%0Ab", false),
        (b"dAtA:text/html,a\x0ab", "data:text/html,a%0Ab", false),
        (b"data:text/html,<a\x0ab", "data:text/html,<a%0Ab", false),
        (b"DATA:text/html,<a\x0ab", "data:text/html,<a%0Ab", false),
        (b"\x09data:text/html,a\x0ab", "data:text/html,a%0Ab", false),
        (b"\x09DATA:text/html,a\x0ab", "data:text/html,a%0Ab", false),
        (
            b"\x0d\x0a\x09data:text/html,<a\x0ab",
            "data:text/html,<a%0Ab",
            false,
        ),
        (b"dat\x09a:text/html,<ab", "data:text/html,<ab", true),
    ];
    for &(input, canonicalized, potentially_dangling_markup) in cases {
        let mut parsed = Parsed::default();
        let mut out = Vec::new();
        assert!(
            canonicalize(input, true, None, &mut out, &mut parsed),
            "{input:?}"
        );
        assert_eq!(canonicalized, text(&out), "{input:?}");
        assert_eq!(
            potentially_dangling_markup, parsed.potentially_dangling_markup,
            "{input:?}"
        );
        let base = b"https://example.com/".as_slice();
        let base_parsed = parse_standard_url(base);
        let mut parsed = Parsed::default();
        let mut out = Vec::new();
        assert!(
            resolve_relative(base, &base_parsed, input, None, &mut out, &mut parsed),
            "{input:?}"
        );
        assert_eq!(canonicalized, text(&out), "{input:?}");
        assert_eq!(
            potentially_dangling_markup, parsed.potentially_dangling_markup,
            "{input:?}"
        );
    }
}

#[test]
fn potentially_dangling_markup_after_replacement() {
    let _f = url_util_test();
    let mut original_parsed = Parsed::default();
    let mut original = Vec::new();
    canonicalize(
        b"htt\nps://example.com/<path".as_slice(),
        false,
        None,
        &mut original,
        &mut original_parsed,
    );
    assert!(original_parsed.potentially_dangling_markup);
    let mut replacements = Replacements::<u8>::default();
    replacements.clear_ref();
    let mut replaced_parsed = Parsed::default();
    let mut replaced = Vec::new();
    replace_components(
        &original,
        &original_parsed,
        &replacements,
        None,
        &mut replaced,
        &mut replaced_parsed,
    );
    assert!(replaced_parsed.potentially_dangling_markup);
}

#[test]
fn potentially_dangling_markup_after_scheme_only_replacement() {
    let _f = url_util_test();
    let mut original_parsed = Parsed::default();
    let mut original = Vec::new();
    canonicalize(
        b"http://example.com/\n/<path".as_slice(),
        false,
        None,
        &mut original,
        &mut original_parsed,
    );
    assert!(original_parsed.potentially_dangling_markup);
    let mut replacements = Replacements::<u8>::default();
    replacements.set_scheme_str(b"https");
    let mut replaced_parsed = Parsed::default();
    let mut replaced = Vec::new();
    replace_components(
        &original,
        &original_parsed,
        &replacements,
        None,
        &mut replaced,
        &mut replaced_parsed,
    );
    assert!(replaced_parsed.potentially_dangling_markup);
}

#[test]
fn test_domain_is() {
    let _f = url_util_test();
    let test_cases: &[(&str, &str, bool)] = &[
        ("google.com", "google.com", true),
        ("www.google.com", "google.com", true),
        ("www.google.com.cn", "google.com", false),
        ("www.google.comm", "google.com", false),
        ("www.iamnotgoogle.com", "google.com", false),
        ("www.google.com", "Google.com", false),
        ("www.google.com.", "google.com", true),
        ("www.google.com.", "google.com.", true),
        ("www.google.com.", ".com", true),
        ("www.google.com.", ".com.", true),
        ("www.google.com", "google.com.", false),
        ("www.google.com..", "google.com", false),
        ("www.google.com", "", false),
        ("", "www.google.com", false),
        ("", "", false),
    ];
    for &(canonicalized_host, lower_ascii_domain, expected_domain_is) in test_cases {
        assert_eq!(
            expected_domain_is,
            domain_is(canonicalized_host.as_bytes(), lower_ascii_domain.as_bytes()),
            "(host, domain): ({canonicalized_host}, {lower_ascii_domain})"
        );
    }
}

fn canonicalize_spec(spec: &[u8], trim_path_end: bool) -> Option<String> {
    let mut canonicalized = Vec::new();
    let mut parsed = Parsed::default();
    if !canonicalize(spec, trim_path_end, None, &mut canonicalized, &mut parsed) {
        return None;
    }
    Some(text(&canonicalized).to_owned())
}

#[cfg(windows)]
#[test]
fn test_canonicalize_windows_path_with_leading_nul() {
    let _f = url_util_test();
    assert_eq!(
        canonicalize_spec(b"\0w:", false),
        Some("file:///W:".to_owned())
    );
    assert_eq!(
        canonicalize_spec(b"\0\\\\server\\share", false),
        Some("file://server/share".to_owned())
    );
}

#[test]
fn test_canonicalize_idempotency_with_leading_control_characters() {
    let _f = url_util_test();
    let mut spec = *b"_w:";
    for c in 0..=b' ' {
        spec[0] = c;
        for trim_path_end in [false, true] {
            let canonicalized = canonicalize_spec(&spec, trim_path_end).expect("canonicalizes");
            assert_eq!(
                Some(canonicalized.clone()),
                canonicalize_spec(canonicalized.as_bytes(), trim_path_end),
                "c: {c:#x}, trim_path_end: {trim_path_end}"
            );
        }
    }
}

#[test]
fn test_has_invalid_url_escape_sequences() {
    let _f = url_util_test();
    let cases: &[(&[u8], bool)] = &[
        (b"", false),
        (b"%", true),
        (b"a", false),
        (b"g", false),
        (b"A", false),
        (b"G", false),
        (b":", false),
        (b"]", false),
        (b"", false),
        (b"\x01", false),
        (b"\xc2\xa3", false),
        (b"Hello world", false),
        (
            b"Here: [%25] <-- a percent-encoded percent character.",
            false,
        ),
        (b"%00", false),
        (b"%20", false),
        (b"%02", false),
        (b"%ff", false),
        (b"%FF", false),
        (b"%0a", false),
        (b"%0A", false),
        (b"abc%FF", false),
        (b"%FFabc", false),
        (b"abc%FFabc", false),
        (b"hello %FF world", false),
        (b"%20hello%20world", false),
        (b"%25", false),
        (b"%25%25", false),
        (b"%250", false),
        (b"%259", false),
        (b"%25A", false),
        (b"%25F", false),
        (b"%0a:", false),
        (b"%%", true),
        (b"%2", true),
        (b"%a", true),
        (b"%A", true),
        (b"%g", true),
        (b"%G", true),
        (b"%:", true),
        (b"%[", true),
        (b"%F", true),
        (b"%\xc2\xa3", true),
        (b"abc%", true),
        (b"abc%%", true),
        (b"abc%%%", true),
        (b"abc%a", true),
        (b"%a:", true),
        (b"%:a", true),
        (b"%::", true),
        (b"%ag", true),
        (b"%ga", true),
        (b"%-1", true),
        (b"%1-", true),
        (b"%0\xc2\xa3", true),
    ];
    for &(input, is_invalid) in cases {
        assert_eq!(
            is_invalid,
            has_invalid_url_escape_sequences(input),
            "Invalid result for {input:?}"
        );
    }
}

/// ResolveRelativeCase: the base, the relative input, whether it resolves, and the result.
type ResolveRelativeCase<'a> = (&'a [u8], &'a [u8], bool, Option<&'a str>);

#[test]
fn test_resolve_relative_with_non_standard_base() {
    let _f = url_util_test();
    let resolve_non_standard_cases: &[ResolveRelativeCase] = &[
        (b"scheme:opaque_data", b"/path", false, Some("")),
        (
            b"scheme://Authority/",
            b"../path",
            true,
            Some("scheme://Authority/path"),
        ),
        (
            b"data:/Blah:Blah/",
            b"file.html",
            true,
            Some("data:/Blah:Blah/file.html"),
        ),
        (
            b"data:/Path/../part/part2",
            b"file.html",
            true,
            Some("data:/Path/../part/file.html"),
        ),
        (
            b"data://text/html,payload",
            b"//user:pass@host:33////payload22",
            true,
            Some("data://user:pass@host:33////payload22"),
        ),
        (
            b"custom://Authority/",
            b"file.html",
            true,
            Some("custom://Authority/file.html"),
        ),
        (
            b"custom://Authority/",
            b"other://Auth/",
            true,
            Some("other://Auth/"),
        ),
        (
            b"custom://Authority/",
            b"../../file.html",
            true,
            Some("custom://Authority/file.html"),
        ),
        (
            b"custom://Authority/path/",
            b"file.html",
            true,
            Some("custom://Authority/path/file.html"),
        ),
        (
            b"custom://Authority:NoCanon/path/",
            b"file.html",
            true,
            Some("custom://Authority:NoCanon/path/file.html"),
        ),
        (
            b"content://content.Provider/",
            b"//other.Provider",
            true,
            Some("content://other.Provider"),
        ),
        (
            b"about:blank",
            b"custom://Authority",
            true,
            Some("custom://Authority"),
        ),
        (
            b"scheme://Authority/path",
            b"#fragment",
            true,
            Some("scheme://Authority/path#fragment"),
        ),
        (
            b"scheme://Authority/",
            b"#fragment",
            true,
            Some("scheme://Authority/#fragment"),
        ),
        (b"about:blank", b"#id42", true, Some("about:blank#id42")),
        (b"about:blank", b" #id42", true, Some("about:blank#id42")),
        (
            b"about:blank#oldfrag",
            b"#newfrag",
            true,
            Some("about:blank#newfrag"),
        ),
        (b"about:blank", b" #id:42", true, Some("about:blank#id:42")),
        (
            b"javascript:alert('foo#bar')",
            b"#badfrag",
            true,
            Some("javascript:alert('foo#badfrag"),
        ),
    ];
    for &(base, rel, is_valid, out) in resolve_non_standard_cases {
        let base_parsed = parse_non_special_url(base);
        let mut resolved = Vec::new();
        let mut resolved_parsed = Parsed::default();
        let valid = resolve_relative(
            base,
            &base_parsed,
            rel,
            None,
            &mut resolved,
            &mut resolved_parsed,
        );
        assert_eq!(is_valid, valid, "base: {base:?}, rel: {rel:?}");
        if is_valid && valid {
            assert_eq!(out, Some(text(&resolved)), "base: {base:?}, rel: {rel:?}");
        }
    }
}

#[test]
fn cannolicalize() {
    let _f = url_util_test();
    let cases: &[(&[u8], &str, bool)] = &[
        (b"git://host/..", "git://host/", true),
        (b"git:// /", "git:///", false),
        (b"git:/..", "git:/", true),
        (b"mailto:/..", "mailto:/", true),
    ];
    for &(input, expected, expected_success) in cases {
        let mut canonicalized = Vec::new();
        let mut parsed = Parsed::default();
        let success = canonicalize(input, false, None, &mut canonicalized, &mut parsed);
        assert_eq!(expected_success, success, "{input:?}");
        assert_eq!(expected, text(&canonicalized), "{input:?}");
    }
}

#[test]
fn test_resolve_relative_with_non_special_base() {
    let _f = url_util_test();
    let cases: &[(&[u8], &[u8], Option<&str>)] = &[(
        b"scheme://Authority",
        b"path",
        Some("scheme://Authority/path"),
    )];
    for &(base, rel, expected) in cases {
        let base_parsed = parse_non_special_url(base);
        let mut resolved = Vec::new();
        let mut resolved_parsed = Parsed::default();
        let valid = resolve_relative(
            base,
            &base_parsed,
            rel,
            None,
            &mut resolved,
            &mut resolved_parsed,
        );
        if valid {
            assert_eq!(
                expected,
                Some(text(&resolved)),
                "base: {base:?}, rel: {rel:?}"
            );
        } else {
            assert_eq!(expected, None, "base: {base:?}, rel: {rel:?}");
        }
    }
}

#[test]
fn opaque_non_special_scheme() {
    let _f = url_util_test();
    assert_eq!(
        canonicalize_spec(b"android://a b", false).as_deref(),
        Some("android://a b")
    );
    assert_eq!(canonicalize_spec(b"git://a b", false), None);
}
