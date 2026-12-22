//! url/gurl_unittest.cc at 159.0.8154.112, and WPT url/resources/urltestdata.json at the same Chromium tag run
//! through GURL as Blink's URL constructor runs it: a case passes as WPT expects, or fails as Chrome 155 on this
//! OS fails it, per that OS's url-constructor.any -expected.txt files under web_tests/platform (testdata/linux
//! from platform/linux, whose platform/mac files are byte-identical at the tag; testdata/win from platform/win,
//! where url_canon_relative.cc's WIN32 drive-letter and UNC arms make thirteen more rows differ).

use super::gurl::Gurl;
use super::third_party::mozilla::url_parse::{PORT_INVALID, PORT_UNSPECIFIED};
use super::url_canon::Replacements;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The value of URL's getters (URL Standard §6.1 URL class) for a GURL, as Blink's DOMURLUtilsReadOnly computes
/// them, in the order url-constructor.any.js checks them.
fn getters(url: &Gurl) -> [String; 10] {
    let port = url.port().to_string();
    let host = if port.is_empty() {
        url.host().to_string()
    } else {
        format!("{}:{}", url.host(), port)
    };
    let search = if url.query().is_empty() {
        String::new()
    } else {
        format!("?{}", url.query())
    };
    let hash = if url.r#ref().is_empty() {
        String::new()
    } else {
        format!("#{}", url.r#ref())
    };
    [
        url.spec().to_string(),
        format!("{}:", url.scheme()),
        url.username().to_string(),
        url.password().to_string(),
        host,
        url.host().to_string(),
        port,
        url.path().to_string(),
        search,
        hash,
    ]
}

const GETTER_NAMES: [&str; 10] = [
    "href", "protocol", "username", "password", "host", "hostname", "port", "pathname", "search",
    "hash",
];

/// testharnessreport.js's escaping of a test name or message: backslash, NUL, CR and LF.
fn report_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\0', "\\0")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}

/// A string as testharness.js's format_value quotes it inside an assertion message, then as the report escapes
/// the message. Canonical getter values are printable ASCII, so only the backslash and quote are escaped.
fn reported_value(value: &str) -> String {
    report_escape(&format!(
        "\"{}\"",
        value.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

/// What Chrome 155 does where it fails a url-constructor.any.js case on this OS: its -expected.txt lines, by test
/// name, with the assertion that failed.
fn chrome_failures() -> std::collections::HashMap<String, String> {
    let mut failures = std::collections::HashMap::new();
    for file in [
        "url-constructor.any_include=file-expected.txt",
        "url-constructor.any_exclude=(file_javascript_mailto)-expected.txt",
    ] {
        let platform = if cfg!(windows) { "win" } else { "linux" };
        let path = format!(
            "{}/src/url/testdata/{platform}/{file}",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            if let Some(name) = line.strip_prefix("[FAIL] ") {
                let assertion = lines
                    .next()
                    .expect("a failure names its assertion")
                    .trim_start()
                    .to_string();
                failures.insert(name.to_string(), assertion);
            }
        }
    }
    failures
}

#[test]
fn wpt_urltestdata() {
    let path = format!(
        "{}/src/url/testdata/urltestdata.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let cases = crate::url::url_test_utils::json_cases(&text);
    let failures = chrome_failures();
    let (mut passed, mut failed_as_chrome) = (0, 0);
    for case in &cases {
        let input = String::from_utf16_lossy(&case.input);
        let name = match &case.base {
            Some(base) => format!(
                "Parsing: <{}> against <{}>",
                report_escape(&input),
                report_escape(&String::from_utf16_lossy(base))
            ),
            None => format!("Parsing: <{}> without base", report_escape(&input)),
        };
        let url = match &case.base {
            None => Gurl::from_utf16(&case.input),
            Some(base) => {
                let base_url = Gurl::from_utf16(base);
                if base_url.is_valid() {
                    base_url.resolve_utf16(&case.input)
                } else {
                    Gurl::empty()
                }
            }
        };
        if let Some(assertion) = failures.get(&name) {
            // Chrome fails this case; the port must fail it the same way.
            failed_as_chrome += 1;
            if assertion.contains("did not throw") {
                assert!(case.failure && url.is_valid(), "{name}: Chrome accepts it");
                continue;
            }
            if assertion == "Failed to construct 'URL': Invalid URL" {
                assert!(
                    !case.failure && !url.is_valid(),
                    "{name}: Chrome refuses it"
                );
                continue;
            }
            let (property, got) = assertion
                .strip_prefix("assert_equals: ")
                .and_then(|a| a.split_once(" expected "))
                .and_then(|(p, rest)| Some((p, rest.split_once(" but got ")?.1)))
                .unwrap_or_else(|| {
                    panic!("{name}: an assertion this test does not read: {assertion}")
                });
            assert!(url.is_valid(), "{name}: Chrome accepts it");
            let ours = getters(&url);
            let first = (0..10)
                .find(|&i| ours[i] != case.expected[i])
                .expect("Chrome differs from WPT here");
            assert_eq!(GETTER_NAMES[first], property, "{name}");
            assert_eq!(reported_value(&ours[first]), got, "{name}");
            continue;
        }
        passed += 1;
        if case.failure {
            assert!(
                !url.is_valid(),
                "{name} is invalid, not {}",
                url.possibly_invalid_spec()
            );
            continue;
        }
        assert!(
            url.is_valid(),
            "{name} is valid: {}",
            url.possibly_invalid_spec()
        );
        let ours = getters(&url);
        for i in 0..10 {
            assert_eq!(case.expected[i], ours[i], "{} of {name}", GETTER_NAMES[i]);
        }
    }
    // Every expected failure was met, and every other case passed.
    assert_eq!(
        failed_as_chrome,
        failures.len(),
        "an expected failure names no case"
    );
    assert_eq!(passed + failed_as_chrome, cases.len());
}

#[test]
fn types() {
    let types_test_case = |src: &str| Gurl::new(src).possibly_invalid_spec().to_string();
    assert_eq!(
        "something:///HOSTNAME.com/",
        types_test_case("something:///HOSTNAME.com/")
    );
    assert_eq!("http://hostname.com/", types_test_case("http:HOSTNAME.com"));
    assert_eq!(
        "http://hostname.com/",
        types_test_case("http:/HOSTNAME.com")
    );
    assert_eq!(
        "http://hostname.com/",
        types_test_case("http://HOSTNAME.com")
    );
    assert_eq!(
        "http://hostname.com/",
        types_test_case("http:///HOSTNAME.com")
    );
    #[cfg(windows)]
    {
        assert_eq!("file:///C:/foo.txt", types_test_case("c:\\foo.txt"));
        assert_eq!("file:///Z:/foo.txt", types_test_case("Z|foo.txt"));
        assert_eq!(
            "file://server/foo.txt",
            types_test_case("\\\\server\\foo.txt")
        );
        assert_eq!("file://server/foo.txt", types_test_case("//server/foo.txt"));
    }
}

#[test]
fn components() {
    let empty_url = Gurl::from_utf16(&[]);
    assert!(empty_url.is_empty());
    assert!(!empty_url.is_valid());
    let url = Gurl::from_utf16(&utf16("http://user:pass@google.com:99/foo;bar?q=a#ref"));
    assert!(!url.is_empty());
    assert!(url.is_valid());
    assert!(url.scheme_is("http"));
    assert!(!url.scheme_is_file());
    assert_eq!("http://user:pass@google.com:99/foo;bar?q=a#ref", url.spec());
    assert_eq!("http", url.scheme());
    assert_eq!("user", url.username());
    assert_eq!("pass", url.password());
    assert_eq!("google.com", url.host());
    assert_eq!("99", url.port());
    assert_eq!(99, url.int_port());
    assert_eq!("/foo;bar", url.path());
    assert_eq!("q=a", url.query());
    assert_eq!("ref", url.r#ref());
    let url_special_pass = Gurl::new("http://user:%40!$&'()*+,;=:@google.com:12345");
    assert!(url_special_pass.is_valid());
    assert_eq!("%40!$&%27()*+,%3B%3D%3A", url_special_pass.password());
    assert_eq!("google.com", url_special_pass.host());
    assert_eq!("12345", url_special_pass.port());
    assert_eq!(
        "/a/b/e",
        Gurl::new("http://example.com/a/./b/c/d/../../e").path()
    );
    assert_eq!(
        "xn--bcher-kva.example",
        Gurl::new("http://B\u{fc}cher.exAMple/").host()
    );
    let url_non_ascii = Gurl::new("http://example.com/foo/a\u{3b2}c%2Etxt?q=r\u{1f642}s");
    assert_eq!("/foo/a%CE%B2c%2Etxt", url_non_ascii.path());
    assert_eq!("q=r%F0%9F%99%82s", url_non_ascii.query());
    let url_percent_escaped = Gurl::new("http://example.com/a/./%2e/i%2E%2F%2fj?q=r%2Es");
    assert_eq!("/a/i%2E%2F%2fj", url_percent_escaped.path());
    assert_eq!("q=r%2Es", url_percent_escaped.query());
}

fn assert_empty_components(url: &Gurl) {
    assert!(!url.is_valid());
    assert_eq!("", url.spec());
    assert_eq!("", url.scheme());
    assert_eq!("", url.username());
    assert_eq!("", url.password());
    assert_eq!("", url.host());
    assert_eq!("", url.port());
    assert_eq!(PORT_UNSPECIFIED, url.int_port());
    assert_eq!("", url.path());
    assert_eq!("", url.query());
    assert_eq!("", url.r#ref());
}

#[test]
fn empty() {
    assert_empty_components(&Gurl::empty());
}

/// GURLTest.Copy and GURLTest.Assign: a clone.
#[test]
fn copy() {
    let url = Gurl::from_utf16(&utf16("http://user:pass@google.com:99/foo;bar?q=a#ref"));
    let url2 = url.clone();
    assert!(url2.is_valid());
    assert_eq!(
        "http://user:pass@google.com:99/foo;bar?q=a#ref",
        url2.spec()
    );
    assert_eq!(
        ("http", "user", "pass", "google.com", "99"),
        (
            url2.scheme(),
            url2.username(),
            url2.password(),
            url2.host(),
            url2.port()
        )
    );
    assert_eq!(99, url2.int_port());
    assert_eq!(
        ("/foo;bar", "q=a", "ref"),
        (url2.path(), url2.query(), url2.r#ref())
    );
    assert_empty_components(&Gurl::empty().clone());
}

#[test]
fn copy_file_system() {
    let url = Gurl::from_utf16(&utf16(
        "filesystem:https://user:pass@google.com:99/t/foo;bar?q=a#ref",
    ));
    let url2 = url.clone();
    assert!(url2.is_valid());
    assert_eq!(
        "filesystem:https://google.com:99/t/foo;bar?q=a#ref",
        url2.spec()
    );
    assert_eq!("filesystem", url2.scheme());
    assert_eq!(
        ("", "", "", ""),
        (url2.username(), url2.password(), url2.host(), url2.port())
    );
    assert_eq!(PORT_UNSPECIFIED, url2.int_port());
    assert_eq!(
        ("/foo;bar", "q=a", "ref"),
        (url2.path(), url2.query(), url2.r#ref())
    );
    let inner = url2.inner_url().expect("an inner URL");
    assert_eq!("https", inner.scheme());
    assert_eq!(
        ("", "", "google.com", "99"),
        (
            inner.username(),
            inner.password(),
            inner.host(),
            inner.port()
        )
    );
    assert_eq!(99, inner.int_port());
    assert_eq!(("/t", "", ""), (inner.path(), inner.query(), inner.r#ref()));
}

#[test]
fn is_valid() {
    let valid_cases: &[&str] = &[
        "http://google.com",
        "unknown://google.com",
        "http://user:pass@google.com",
        "http://google.com:12345",
        "http://google.com:0",
        "http://google.com/path",
        "http://google.com//path",
        "http://google.com?k=v#fragment",
        "http://user:pass@google.com:12345/path?k=v#fragment",
        "http:/path",
        "http:path",
    ];
    for case in valid_cases {
        assert!(Gurl::new(case).is_valid(), "Case: {case}");
    }
    let invalid_cases: &[&str] = &[
        "http://?k=v",
        "http:://google.com",
        "http//google.com",
        "http://google.com:12three45",
        "file://server:123",
        "file://server:0",
        "://google.com",
        "path",
    ];
    for case in invalid_cases {
        assert!(!Gurl::new(case).is_valid(), "Case: {case}");
    }
}

#[test]
fn extra_slashes_before_authority() {
    let url = Gurl::new("http:///host");
    assert_eq!("host", url.host());
    assert_eq!("/", url.path());
}

#[test]
fn component_getters_work_even_for_invalid_url() {
    for (input, spec, scheme, host, port, path) in [
        (
            "http:google.com:foo",
            "http://google.com:foo/",
            "http",
            "google.com",
            "foo",
            "/",
        ),
        (
            "https:google.com:foo",
            "https://google.com:foo/",
            "https",
            "google.com",
            "foo",
            "/",
        ),
    ] {
        let url = Gurl::new(input);
        assert!(!url.is_valid());
        assert_eq!(spec, url.possibly_invalid_spec());
        assert_eq!(
            (scheme, "", "", host, port),
            (
                url.scheme(),
                url.username(),
                url.password(),
                url.host(),
                url.port()
            )
        );
        assert_eq!(PORT_INVALID, url.int_port());
        assert_eq!((path, "", ""), (url.path(), url.query(), url.r#ref()));
    }
}

#[test]
fn resolve() {
    // ResolveCase: base, relative, expected validity, expected spec.
    let resolve_cases: &[(&str, &str, bool, Option<&str>)] = &[
        (
            "http://www.google.com/",
            "foo.html",
            true,
            Some("http://www.google.com/foo.html"),
        ),
        (
            "http://www.google.com/foo/",
            "bar",
            true,
            Some("http://www.google.com/foo/bar"),
        ),
        (
            "http://www.google.com/foo/",
            "/bar",
            true,
            Some("http://www.google.com/bar"),
        ),
        (
            "http://www.google.com/foo",
            "bar",
            true,
            Some("http://www.google.com/bar"),
        ),
        (
            "http://www.google.com/",
            "http://images.google.com/foo.html",
            true,
            Some("http://images.google.com/foo.html"),
        ),
        (
            "http://www.google.com/",
            "http://images.\u{9}google.\u{a}com/\u{d}foo.html",
            true,
            Some("http://images.google.com/foo.html"),
        ),
        (
            "http://www.google.com/blah/bloo?c#d",
            "../../../hello/./world.html?a#b",
            true,
            Some("http://www.google.com/hello/world.html?a#b"),
        ),
        (
            "http://www.google.com/foo#bar",
            "#com",
            true,
            Some("http://www.google.com/foo#com"),
        ),
        (
            "http://www.google.com/",
            "Https:images.google.com",
            true,
            Some("https://images.google.com/"),
        ),
        (
            "data:blahblah",
            "http://google.com/",
            true,
            Some("http://google.com/"),
        ),
        (
            "data:blahblah",
            "http:google.com",
            true,
            Some("http://google.com/"),
        ),
        (
            "data:blahblah",
            "https:google.com",
            true,
            Some("https://google.com/"),
        ),
        ("git:opaque", "", false, Some("")),
        ("git:opaque", "path", false, Some("")),
        ("git:/a", "b", true, Some("git:/b")),
        (
            "filesystem:http://www.google.com/type/",
            "foo.html",
            true,
            Some("filesystem:http://www.google.com/type/foo.html"),
        ),
        (
            "filesystem:http://www.google.com/type/",
            "../foo.html",
            true,
            Some("filesystem:http://www.google.com/type/foo.html"),
        ),
        (
            "file:///some/dir/ip-relative.html",
            "10.0.0.7:8080/foo.html",
            true,
            Some("file:///some/dir/10.0.0.7:8080/foo.html"),
        ),
        (
            "file:///some/dir/",
            "1://host",
            true,
            Some("file:///some/dir/1://host"),
        ),
        ("file:///some/dir/", "x1://host", true, Some("x1://host")),
        ("file:///some/dir/", "X1://host", true, Some("x1://host")),
        ("file:///some/dir/", "x.://host", true, Some("x.://host")),
        ("file:///some/dir/", "x+://host", true, Some("x+://host")),
        ("file:///some/dir/", "x-://host", true, Some("x-://host")),
        (
            "file:///some/dir/",
            "x!://host",
            true,
            Some("file:///some/dir/x!://host"),
        ),
        (
            "file:///some/dir/",
            "://host",
            true,
            Some("file:///some/dir/://host"),
        ),
        ("git://host", "", true, Some("git://host")),
        ("git://host", ".", true, Some("git://host/")),
        ("git://host", "..", true, Some("git://host/")),
        ("git://host", "a", true, Some("git://host/a")),
        ("git://host", "/a", true, Some("git://host/a")),
        ("git://host/", "", true, Some("git://host/")),
        ("git://host/", ".", true, Some("git://host/")),
        ("git://host/", "..", true, Some("git://host/")),
        ("git://host/", "a", true, Some("git://host/a")),
        ("git://host/", "/a", true, Some("git://host/a")),
        ("git://host/b", "a", true, Some("git://host/a")),
        ("git://host/b/c", "a", true, Some("git://host/b/a")),
        ("git://host/b/c", "../a", true, Some("git://host/a")),
        ("git://host", "git:opaque", true, Some("git:opaque")),
        (
            "git://host/path#ref",
            "git:opaque",
            true,
            Some("git:opaque"),
        ),
        ("git:/path", "git:opaque", true, Some("git:opaque")),
        ("https://host/path", "git:opaque", true, Some("git:opaque")),
        ("git:/", "", true, Some("git:/")),
        ("git:/", ".", true, Some("git:/")),
        ("git:/", "..", true, Some("git:/")),
        ("git:/", "a", true, Some("git:/a")),
        ("git:/", "/a", true, Some("git:/a")),
        ("git:/#ref", "", true, Some("git:/")),
        ("git:/#ref", "a", true, Some("git:/a")),
        ("git://", "", true, Some("git://")),
        ("git://", ".", true, Some("git:///")),
        ("git://", "..", true, Some("git:///")),
        ("git://", "a", true, Some("git:///a")),
        ("git://", "/a", true, Some("git:///a")),
        ("git:///", "", true, Some("git:///")),
        ("git:///", ".", true, Some("git:///")),
        ("git:///", "..", true, Some("git:///")),
        ("git:///", "a", true, Some("git:///a")),
        ("git:///", "/a", true, Some("git:///a")),
        ("git:///#ref", "", true, Some("git:///")),
        ("git:///#ref", "a", true, Some("git:///a")),
        ("git://host/", "//", true, Some("git://")),
        ("git://host/", "//a", true, Some("git://a")),
        ("git://host/", "///", true, Some("git:///")),
        ("git://host/", "////", true, Some("git:////")),
        ("git://host/", "////..", true, Some("git:///")),
        ("git://host/", "////../..", true, Some("git:///")),
        ("git://host/", "////../../..", true, Some("git:///")),
    ];
    for &(base, relative, expected_valid, expected) in resolve_cases {
        let input = Gurl::new(base);
        let output = input.resolve(relative);
        assert_eq!(expected_valid, output.is_valid(), "{base} {relative}");
        assert_eq!(expected.unwrap_or(""), output.spec(), "{base} {relative}");
        assert_eq!(output.scheme_is_file_system(), output.inner_url().is_some());
        let outputw = input.resolve_utf16(&utf16(relative));
        assert_eq!(expected_valid, outputw.is_valid(), "{base} {relative}");
        assert_eq!(expected.unwrap_or(""), outputw.spec(), "{base} {relative}");
        assert_eq!(
            outputw.scheme_is_file_system(),
            outputw.inner_url().is_some()
        );
    }
}

#[test]
fn get_origin() {
    let cases: &[(&str, &str)] = &[
        ("http://www.google.com", "http://www.google.com/"),
        ("javascript:window.alert(\"hello,world\");", ""),
        (
            "http://user:pass@www.google.com:21/blah#baz",
            "http://www.google.com:21/",
        ),
        ("http://user@www.google.com", "http://www.google.com/"),
        ("http://:pass@www.google.com", "http://www.google.com/"),
        ("http://:@www.google.com", "http://www.google.com/"),
        (
            "filesystem:http://www.google.com/temp/foo?q#b",
            "http://www.google.com/",
        ),
        (
            "filesystem:http://user:pass@google.com:21/blah#baz",
            "http://google.com:21/",
        ),
        ("blob:null/guid-goes-here", ""),
        ("blob:http://origin/guid-goes-here", ""),
    ];
    for &(input, expected) in cases {
        assert_eq!(
            expected,
            Gurl::new(input).deprecated_get_origin_as_url().spec(),
            "{input}"
        );
    }
}

#[test]
fn get_as_referrer() {
    let cases: &[(&str, &str)] = &[
        ("http://www.google.com", "http://www.google.com/"),
        (
            "http://user:pass@www.google.com:21/blah#baz",
            "http://www.google.com:21/blah",
        ),
        ("http://user@www.google.com", "http://www.google.com/"),
        ("http://:pass@www.google.com", "http://www.google.com/"),
        ("http://:@www.google.com", "http://www.google.com/"),
        (
            "http://www.google.com/temp/foo?q#b",
            "http://www.google.com/temp/foo?q",
        ),
        ("not a url", ""),
        ("unknown-scheme://foo.html", ""),
        ("file:///tmp/test.html", ""),
        ("https://www.google.com", "https://www.google.com/"),
    ];
    for &(input, expected) in cases {
        assert_eq!(
            expected,
            Gurl::new(input).get_as_referrer().spec(),
            "{input}"
        );
    }
}

#[test]
fn get_with_empty_path() {
    let cases: &[(&str, &str)] = &[
        ("http://www.google.com", "http://www.google.com/"),
        ("javascript:window.alert(\"hello, world\");", ""),
        (
            "http://www.google.com/foo/bar.html?baz=22",
            "http://www.google.com/",
        ),
        (
            "filesystem:http://www.google.com/temporary/bar.html?baz=22",
            "filesystem:http://www.google.com/temporary/",
        ),
        (
            "filesystem:file:///temporary/bar.html?baz=22",
            "filesystem:file:///temporary/",
        ),
    ];
    for &(input, expected) in cases {
        assert_eq!(
            expected,
            Gurl::new(input).get_with_empty_path().spec(),
            "{input}"
        );
    }
}

#[test]
fn get_without_filename() {
    let cases: &[(&str, &str)] = &[
        ("https://www.google.com", "https://www.google.com/"),
        ("https://www.google.com/", "https://www.google.com/"),
        ("https://www.google.com/maps.htm", "https://www.google.com/"),
        (
            "https://www.google.com/maps/",
            "https://www.google.com/maps/",
        ),
        (
            "https://www.google.com/index.html",
            "https://www.google.com/",
        ),
        (
            "https://www.google.com/index.html?q=maps",
            "https://www.google.com/",
        ),
        (
            "https://www.google.com/index.html#maps/",
            "https://www.google.com/",
        ),
        (
            "https://foo:bar@www.google.com/maps.htm",
            "https://foo:bar@www.google.com/",
        ),
        (
            "https://www.google.com/maps/au/index.html",
            "https://www.google.com/maps/au/",
        ),
        (
            "https://www.google.com/maps/au/north",
            "https://www.google.com/maps/au/",
        ),
        (
            "https://www.google.com/maps/au/north/",
            "https://www.google.com/maps/au/north/",
        ),
        (
            "https://www.google.com/maps/au/index.html?q=maps#fragment/",
            "https://www.google.com/maps/au/",
        ),
        (
            "http://www.google.com:8000/maps/au/index.html?q=maps#fragment/",
            "http://www.google.com:8000/maps/au/",
        ),
        (
            "https://www.google.com/maps/au/north/?q=maps#fragment",
            "https://www.google.com/maps/au/north/",
        ),
        (
            "https://www.google.com/maps/au/north?q=maps#fragment",
            "https://www.google.com/maps/au/",
        ),
        (
            "filesystem:http://www.google.com/temporary/bar.html?baz=22",
            "filesystem:http://www.google.com/temporary/",
        ),
        ("file:///temporary/bar.html?baz=22", "file:///temporary/"),
        ("ftp://foo/test/index.html", "ftp://foo/test/"),
        ("gopher://foo/test/index.html", "gopher://foo/test/"),
        ("ws://foo/test/index.html", "ws://foo/test/"),
        ("chrome://foo/bar.html", "chrome://foo/"),
        ("httpa://foo/test/index.html", "httpa://foo/test/"),
        ("blob:https://foo.bar/test/index.html", ""),
        ("about:blank", ""),
        ("data:foobar", ""),
        ("scheme:opaque_data", ""),
        ("foobar", ""),
    ];
    for &(input, expected) in cases {
        assert_eq!(
            expected,
            Gurl::new(input).get_without_filename().spec(),
            "{input}"
        );
    }
}

#[test]
fn get_without_ref() {
    let cases: &[(&str, &str)] = &[
        (
            "https://www.google.com/index.html",
            "https://www.google.com/index.html",
        ),
        (
            "https://www.google.com/index.html#maps/",
            "https://www.google.com/index.html",
        ),
        (
            "https://foo:bar@www.google.com/maps.htm",
            "https://foo:bar@www.google.com/maps.htm",
        ),
        (
            "https://foo:bar@www.google.com/maps.htm#fragment",
            "https://foo:bar@www.google.com/maps.htm",
        ),
        (
            "https://www.google.com/maps/au/index.html?q=maps",
            "https://www.google.com/maps/au/index.html?q=maps",
        ),
        (
            "https://www.google.com/maps/au/index.html?q=maps#fragment/",
            "https://www.google.com/maps/au/index.html?q=maps",
        ),
        (
            "http://www.google.com:8000/maps/au/index.html?q=maps",
            "http://www.google.com:8000/maps/au/index.html?q=maps",
        ),
        (
            "http://www.google.com:8000/maps/au/index.html?q=maps#fragment/",
            "http://www.google.com:8000/maps/au/index.html?q=maps",
        ),
        (
            "https://www.google.com/maps/au/north/?q=maps",
            "https://www.google.com/maps/au/north/?q=maps",
        ),
        (
            "https://www.google.com/maps/au/north?q=maps#fragment",
            "https://www.google.com/maps/au/north?q=maps",
        ),
        (
            "filesystem:http://www.google.com/temporary/bar.html?baz=22",
            "filesystem:http://www.google.com/temporary/bar.html?baz=22",
        ),
        (
            "file:///temporary/bar.html?baz=22#fragment",
            "file:///temporary/bar.html?baz=22",
        ),
        ("ftp://foo/test/index.html", "ftp://foo/test/index.html"),
        (
            "ftp://foo/test/index.html#fragment",
            "ftp://foo/test/index.html",
        ),
        (
            "gopher://foo/test/index.html",
            "gopher://foo/test/index.html",
        ),
        (
            "gopher://foo/test/index.html#fragment",
            "gopher://foo/test/index.html",
        ),
        ("ws://foo/test/index.html", "ws://foo/test/index.html"),
        (
            "ws://foo/test/index.html#fragment",
            "ws://foo/test/index.html",
        ),
        ("chrome://foo/bar.html", "chrome://foo/bar.html"),
        ("chrome://foo/bar.html#fragment", "chrome://foo/bar.html"),
        ("httpa://foo/test/index.html", "httpa://foo/test/index.html"),
        (
            "httpa://foo/test/index.html#fragment",
            "httpa://foo/test/index.html",
        ),
        (
            "blob:https://foo.bar/test/index.html",
            "blob:https://foo.bar/test/index.html",
        ),
        (
            "blob:https://foo.bar/test/index.html#fragment",
            "blob:https://foo.bar/test/index.html",
        ),
        ("about:blank", "about:blank"),
        ("about:blank#ref", "about:blank"),
        ("data:foobar", "data:foobar"),
        ("scheme:opaque_data", "scheme:opaque_data"),
        ("foobar", ""),
    ];
    for &(input, expected) in cases {
        assert_eq!(
            expected,
            Gurl::new(input).get_without_ref().spec(),
            "{input}"
        );
    }
}

#[test]
fn replacements() {
    type ApplyReplacements = fn(&Gurl) -> Gurl;
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut replace_cases: Vec<(&str, ApplyReplacements, &str)> = vec![
        (
            "http://www.google.com/foo/bar.html?foo#bar",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_path_str(b"/");
                r.clear_query();
                r.clear_ref();
                url.replace_components(&r)
            },
            "http://www.google.com/",
        ),
        (
            "file:///C:/foo/bar.txt",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_scheme_str(b"http");
                r.set_host_str(b"www.google.com");
                r.set_port_str(b"99");
                r.set_path_str(b"/foo");
                r.set_query_str(b"search");
                r.set_ref_str(b"ref");
                url.replace_components(&r)
            },
            "http://www.google.com:99/foo?search#ref",
        ),
        (
            "filesystem:http://www.google.com/foo/bar.html?foo#bar",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_path_str(b"/");
                r.clear_query();
                r.clear_ref();
                url.replace_components(&r)
            },
            "filesystem:http://www.google.com/foo/",
        ),
        (
            "filesystem:http://www.google.com/foo/",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_path_str(b"bar.html");
                r.set_query_str(b"foo");
                r.set_ref_str(b"bar");
                url.replace_components(&r)
            },
            "filesystem:http://www.google.com/foo/bar.html?foo#bar",
        ),
        (
            "steam:a",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_path_str(b"b");
                url.replace_components(&r)
            },
            "steam:b",
        ),
        (
            "git://a1/a2?a3=a4#a5",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_host_str(b"b1");
                r.set_port_str(b"99");
                r.set_path_str(b"b2");
                r.set_query_str(b"b3=b4");
                r.set_ref_str(b"b5");
                url.replace_components(&r)
            },
            "git://b1:99/b2?b3=b4#b5",
        ),
        (
            "git:///",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_username_str(b"x");
                url.replace_components(&r)
            },
            "git:///",
        ),
        (
            "git:///",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_password_str(b"x");
                url.replace_components(&r)
            },
            "git:///",
        ),
        (
            "git:///",
            |url: &Gurl| {
                let mut r = Replacements::<u8>::default();
                r.set_port_str(b"80");
                url.replace_components(&r)
            },
            "git:///",
        ),
    ];
    #[cfg(windows)]
    replace_cases.extend::<[(&str, ApplyReplacements, &str); _]>([(
        "http://www.google.com/foo/bar.html?foo#bar",
        |url: &Gurl| {
            let mut r = Replacements::<u8>::default();
            r.set_scheme_str(b"file");
            r.clear_username();
            r.clear_password();
            r.clear_host();
            r.clear_port();
            r.set_path_str(b"c:\\");
            r.clear_query();
            r.clear_ref();
            url.replace_components(&r)
        },
        "file:///C:/",
    )]);
    for (base, apply_replacements, expected) in replace_cases {
        let output = apply_replacements(&Gurl::new(base));
        assert_eq!(output.spec(), expected, "{base}");
        assert_eq!(output.scheme_is_file_system(), output.inner_url().is_some());
        if output.scheme_is_file_system() {
            // The inner URL's spec is the whole spec (crbug.com/619596).
            assert_eq!(output.inner_url().unwrap().spec(), expected);
        }
    }
    let replace_host_cases: &[(&str, &str, &str)] = &[
        ("git:/", "host", "git://host/"),
        ("git:/a", "host", "git://host/a"),
        ("git://", "host", "git://host"),
        ("git:///", "host", "git://host/"),
        ("git://h/a", "host", "git://host/a"),
        ("git://u:p@h:80/", "", "git:///"),
    ];
    for &(base, replacement_host, expected) in replace_host_cases {
        let mut replacements = Replacements::<u8>::default();
        replacements.set_host_str(replacement_host.as_bytes());
        assert_eq!(
            Gurl::new(base).replace_components(&replacements).spec(),
            expected,
            "{base}"
        );
    }
    let replace_path_cases: &[(&str, &str, &str)] = &[
        ("git:/", "a", "git:/a"),
        ("git:/", "", "git:/"),
        ("git:/", "//a", "git:/.//a"),
        ("git:/", "/.//a", "git:/.//a"),
        ("git://", "a", "git:///a"),
        ("git:///", "a", "git:///a"),
        ("git://host", "a", "git://host/a"),
        ("git://host/b", "a", "git://host/a"),
    ];
    for &(base, replacement_path, expected) in replace_path_cases {
        let mut replacements = Replacements::<u8>::default();
        replacements.set_path_str(replacement_path.as_bytes());
        assert_eq!(
            Gurl::new(base).replace_components(&replacements).spec(),
            expected,
            "{base}"
        );
    }
}

#[test]
fn clear_fragment_on_data_url() {
    // A data URL may keep trailing whitespace once its ref is cleared (crbug.com/291747).
    let url = Gurl::new(" data: one # two ");
    assert!(url.is_valid());
    assert_eq!("data: one #%20two", url.spec());
    let mut repl = Replacements::<u8>::default();
    repl.clear_ref();
    let url_no_ref = url.replace_components(&repl);
    assert!(url_no_ref.is_valid());
    assert_eq!("data: one ", url_no_ref.spec());
    let import_url = Gurl::from_canonical(
        url_no_ref.spec().to_string(),
        url_no_ref.parsed_for_possibly_invalid_spec(),
        url_no_ref.is_valid(),
    );
    assert!(import_url.is_valid());
    assert_eq!(url_no_ref, import_url);
    assert_eq!("data: one ", import_url.spec());
    assert_eq!(" one ", import_url.path());
    let reparsed_url = Gurl::new(url_no_ref.spec());
    assert!(reparsed_url.is_valid());
    assert_eq!("data: one", reparsed_url.spec());
}

#[test]
fn path_for_request() {
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("http://www.google.com", "/", None),
        ("http://www.google.com/", "/", None),
        (
            "http://www.google.com/foo/bar.html?baz=22",
            "/foo/bar.html?baz=22",
            None,
        ),
        (
            "http://www.google.com/foo/bar.html#ref",
            "/foo/bar.html",
            None,
        ),
        (
            "http://www.google.com/foo/bar.html?query#ref",
            "/foo/bar.html?query",
            None,
        ),
        (
            "filesystem:http://www.google.com/temporary/foo/bar.html?query#ref",
            "/foo/bar.html?query",
            Some("/temporary"),
        ),
        (
            "filesystem:http://www.google.com/temporary/foo/bar.html?query",
            "/foo/bar.html?query",
            Some("/temporary"),
        ),
    ];
    for &(input, expected, inner_expected) in cases {
        let url = Gurl::new(input);
        assert_eq!(expected, url.path_for_request(), "{input}");
        assert_eq!(
            inner_expected.is_none(),
            url.inner_url().is_none(),
            "{input}"
        );
        if let (Some(inner), Some(inner_expected)) = (url.inner_url(), inner_expected) {
            assert_eq!(inner_expected, inner.path_for_request(), "{input}");
        }
    }
}

#[test]
fn effective_int_port() {
    let port_tests: &[(&str, i32)] = &[
        ("http://www.google.com/", 80),
        ("http://www.google.com:80/", 80),
        ("http://www.google.com:443/", 443),
        ("https://www.google.com/", 443),
        ("https://www.google.com:443/", 443),
        ("https://www.google.com:80/", 80),
        ("ftp://www.google.com/", 21),
        ("ftp://www.google.com:21/", 21),
        ("ftp://www.google.com:80/", 80),
        ("file://www.google.com/", PORT_UNSPECIFIED),
        ("file://www.google.com:443/", PORT_UNSPECIFIED),
        ("data:www.google.com:90", PORT_UNSPECIFIED),
        ("data:www.google.com", PORT_UNSPECIFIED),
        (
            "filesystem:http://www.google.com:90/t/foo",
            PORT_UNSPECIFIED,
        ),
        ("filesystem:file:///t/foo", PORT_UNSPECIFIED),
    ];
    for &(spec, expected_int_port) in port_tests {
        assert_eq!(
            expected_int_port,
            Gurl::new(spec).effective_int_port(),
            "{spec}"
        );
    }
}

#[test]
fn ip_address() {
    let ip_tests: &[(&str, bool)] = &[
        ("http://www.google.com/", false),
        ("http://192.168.9.1/", true),
        ("http://192.168.9.1.2/", false),
        ("http://192.168.m.1/", false),
        ("http://2001:db8::1/", false),
        ("http://[2001:db8::1]/", true),
        ("", false),
        ("some random input!", false),
    ];
    for &(spec, expected_ip) in ip_tests {
        assert_eq!(expected_ip, Gurl::new(spec).host_is_ip_address(), "{spec}");
    }
}

#[test]
fn host_no_brackets() {
    let cases: &[(&str, &str, &str)] = &[
        ("http://www.google.com", "www.google.com", "www.google.com"),
        ("http://[2001:db8::1]/", "[2001:db8::1]", "2001:db8::1"),
        ("http://[::]/", "[::]", "::"),
        ("http://[]/", "[]", ""),
        ("http://[x]/", "[x]", "x"),
        ("http://[x/", "[x", "[x"),
        ("http://x]/", "x]", "x]"),
        ("http://[/", "[", "["),
        ("http://]/", "]", "]"),
        ("", "", ""),
    ];
    for &(input, expected_host, expected_plainhost) in cases {
        let url = Gurl::new(input);
        assert_eq!(expected_host, url.host(), "{input}");
        assert_eq!(expected_plainhost, url.host_no_brackets(), "{input}");
    }
}

#[test]
fn domain_is() {
    assert!(Gurl::new("http://google.com/foo").domain_is("google.com"));
    assert!(Gurl::new("http://www.google.com:99/foo").domain_is("google.com"));
    assert!(!Gurl::new("http://www.google.com.cn/foo").domain_is("google.com"));
    assert!(!Gurl::new("http://www.iamnotgoogle.com/foo").domain_is("google.com"));
    assert!(!Gurl::new("http://www.google.com/foo").domain_is("Google.com"));
    let invalid_url = Gurl::new("google.com");
    assert!(!invalid_url.is_valid());
    assert!(!invalid_url.domain_is("google.com"));
    let url_with_escape_chars = Gurl::new("https://www.,.test");
    assert!(url_with_escape_chars.is_valid());
    assert_eq!(url_with_escape_chars.host(), "www.,.test");
    assert!(url_with_escape_chars.domain_is(",.test"));
}

#[test]
fn domain_is_terminating_dot_behavior() {
    let url_with_dot = Gurl::new("http://www.google.com./foo");
    assert!(url_with_dot.domain_is("google.com"));
    assert!(url_with_dot.domain_is("google.com."));
    assert!(url_with_dot.domain_is(".com"));
    assert!(url_with_dot.domain_is(".com."));
    assert!(!Gurl::new("http://google.com/foo").domain_is("google.com."));
    assert!(!Gurl::new("http://www.google.com../foo").domain_is("google.com"));
}

#[test]
fn domain_is_with_filesystem_scheme() {
    assert!(Gurl::new("filesystem:http://www.google.com:99/foo/").domain_is("google.com"));
    assert!(!Gurl::new("filesystem:http://www.iamnotgoogle.com/foo/").domain_is("google.com"));
}

#[test]
fn newlines() {
    // Tabs and newlines are removed from anywhere in a URL; a `<` beside them marks dangling markup.
    let url_1 = Gurl::new(" \t ht\ntp://\twww.goo\rgle.com/as\ndf \n ");
    assert_eq!("http://www.google.com/asdf", url_1.spec());
    assert!(
        !url_1
            .parsed_for_possibly_invalid_spec()
            .potentially_dangling_markup
    );
    let url_2 = url_1.resolve(" \n /fo\to\r ");
    assert_eq!("http://www.google.com/foo", url_2.spec());
    assert!(
        !url_2
            .parsed_for_possibly_invalid_spec()
            .potentially_dangling_markup
    );
    let url_3 = Gurl::new(" \t ht\ntp://\twww.goo\rgle.com/as\ndf< \n ");
    assert_eq!("http://www.google.com/asdf%3C", url_3.spec());
    assert!(
        url_3
            .parsed_for_possibly_invalid_spec()
            .potentially_dangling_markup
    );
    let url_4 = url_1.resolve(" \n /fo\to<\r ");
    assert_eq!("http://www.google.com/foo%3C", url_4.spec());
    assert!(
        url_4
            .parsed_for_possibly_invalid_spec()
            .potentially_dangling_markup
    );
}

#[test]
fn is_standard() {
    assert!(Gurl::new("http:foo/bar").is_standard());
    assert!(!Gurl::new("foo:bar/baz").is_standard());
    assert!(!Gurl::new("foo://bar/baz").is_standard());
    assert!(!Gurl::new("cid:bar@baz").is_standard());
}

#[test]
fn scheme_is_ws_or_wss() {
    assert!(Gurl::new("WS://BAR/").scheme_is_ws_or_wss());
    assert!(Gurl::new("wss://bar/").scheme_is_ws_or_wss());
    assert!(!Gurl::new("http://bar/").scheme_is_ws_or_wss());
}

#[test]
fn scheme_is_cryptographic() {
    for spec in [
        "https://foo.bar.com/",
        "HTTPS://foo.bar.com/",
        "HtTpS://foo.bar.com/",
        "wss://foo.bar.com/",
        "WSS://foo.bar.com/",
        "WsS://foo.bar.com/",
    ] {
        assert!(Gurl::new(spec).scheme_is_cryptographic(), "{spec}");
    }
    assert!(!Gurl::new("http://foo.bar.com/").scheme_is_cryptographic());
    assert!(!Gurl::new("ws://foo.bar.com/").scheme_is_cryptographic());
}

#[test]
fn scheme_is_cryptographic_static() {
    assert!(Gurl::scheme_is_cryptographic_scheme("https"));
    assert!(Gurl::scheme_is_cryptographic_scheme("wss"));
    assert!(!Gurl::scheme_is_cryptographic_scheme("http"));
    assert!(!Gurl::scheme_is_cryptographic_scheme("ws"));
    assert!(!Gurl::scheme_is_cryptographic_scheme("ftp"));
}

#[test]
fn scheme_is_blob() {
    assert!(Gurl::new("BLOB://BAR/").scheme_is_blob());
    assert!(Gurl::new("blob://bar/").scheme_is_blob());
    assert!(!Gurl::new("http://bar/").scheme_is_blob());
}

#[test]
fn scheme_is_local() {
    for spec in [
        "BLOB://BAR/",
        "blob://bar/",
        "DATA:TEXT/HTML,BAR",
        "data:text/html,bar",
        "ABOUT:BAR",
        "about:bar",
        "FILESYSTEM:HTTP://FOO.EXAMPLE/BAR",
        "filesystem:http://foo.example/bar",
    ] {
        assert!(Gurl::new(spec).scheme_is_local(), "{spec}");
    }
    assert!(!Gurl::new("http://bar/").scheme_is_local());
    assert!(!Gurl::new("file:///bar").scheme_is_local());
}

#[test]
fn content_for_non_standard_urls() {
    let cases: &[(&str, &str)] = &[
        ("null", ""),
        (
            "not-a-standard-scheme:this is arbitrary content",
            "this is arbitrary content",
        ),
        (
            "view-source:http://example.com/path",
            "http://example.com/path",
        ),
        ("blob:http://example.com/GUID", "http://example.com/GUID"),
        (
            "blob:http://user:password@example.com/GUID",
            "http://user:password@example.com/GUID",
        ),
        ("http://www.example.com/GUID#ref", "www.example.com/GUID"),
        (
            "http://me:secret@example.com/GUID/#ref",
            "me:secret@example.com/GUID/",
        ),
        (
            "data:text/html,Question?<div style=\"color: #bad\">idea</div>",
            "text/html,Question?%3Cdiv%20style=%22color:%20",
        ),
        ("filesystem:http://example.com/path", "/"),
        ("javascript:#", "#"),
        ("javascript:alert('#');", "alert('#');"),
        ("blob://http://example.com/GUID", "http//example.com/GUID"),
        ("git://host/path#fragment", "host/path"),
    ];
    for &(url, expected) in cases {
        assert_eq!(expected, Gurl::new(url).get_content(), "{url}");
    }
}

#[test]
fn path_for_non_standard_urls() {
    let cases: &[(&str, &str)] = &[
        ("null", ""),
        (
            "not-a-standard-scheme:this is arbitrary content",
            "this is arbitrary content",
        ),
        (
            "view-source:http://example.com/path",
            "http://example.com/path",
        ),
        ("blob:http://example.com/GUID", "http://example.com/GUID"),
        (
            "blob:http://user:password@example.com/GUID",
            "http://user:password@example.com/GUID",
        ),
        ("http://www.example.com/GUID#ref", "/GUID"),
        ("http://me:secret@example.com/GUID/#ref", "/GUID/"),
        (
            "data:text/html,Question?<div style=\"color: #bad\">idea</div>",
            "text/html,Question",
        ),
        ("blob://http://example.com/GUID", "//example.com/GUID"),
        ("git://host/path#fragment", "/path"),
        ("filesystem:http://example.com/path", "/"),
    ];
    for &(url, expected) in cases {
        assert_eq!(expected, Gurl::new(url).path(), "{url}");
    }
}

#[test]
fn equals_ignoring_ref() {
    let test_cases: &[(&str, &str, bool)] = &[
        ("http://a.com", "http://a.com", true),
        ("http://a.com", "http://b.com", false),
        ("http://a.com#foo", "http://a.com#foo", true),
        ("http://a.com#foo", "http://b.com#foo", false),
        ("http://a.com#foo", "http://a.com#bar", true),
        ("http://a.com#foo", "http://b.com#bar", false),
        ("http://a.com#foo", "http://a.com", true),
        ("http://a.com#foo", "http://b.com", false),
        ("http://a.com#", "http://a.com#", true),
        ("http://a.com#", "http://a.com", true),
        ("http://aaa", "http://aab", false),
        ("http://aaa#foo", "http://aab#foo", false),
        ("http://123#a", "http://123456#a", false),
        ("blob:http://a.com#foo", "blob:http://a.com#foo", true),
        ("blob:http://a.com#foo", "blob:http://a.com#bar", true),
        ("blob:http://a.com#foo", "blob:http://b.com#bar", false),
        (
            "filesystem:http://a.com#foo",
            "filesystem:http://a.com#foo",
            true,
        ),
        (
            "filesystem:http://a.com#foo",
            "filesystem:http://a.com#bar",
            true,
        ),
        (
            "filesystem:http://a.com#foo",
            "filesystem:http://b.com#bar",
            false,
        ),
        ("data:text/html,a#foo", "data:text/html,a#bar", true),
        ("data:text/html,a#foo", "data:text/html,a#foo", true),
        ("data:text/html,a#foo", "data:text/html,b#foo", false),
    ];
    for &(url_a, url_b, are_equals) in test_cases {
        assert_eq!(
            are_equals,
            Gurl::new(url_a).equals_ignoring_ref(&Gurl::new(url_b)),
            "{url_a} {url_b}"
        );
        assert_eq!(
            are_equals,
            Gurl::new(url_b).equals_ignoring_ref(&Gurl::new(url_a)),
            "{url_b} {url_a}"
        );
    }
}

#[test]
fn invalid_host() {
    let url = Gurl::new("http://%T%Ae");
    assert!(!url.is_valid());
    assert!(url.scheme_is("http"));
    assert_eq!(url.host(), "%25t%EF%BF%BD");
}

/// GURLTest.PortZero's GURL and SchemeHostPort halves; its Origin half waits for url::Origin's port.
#[test]
fn port_zero() {
    let port_zero_url = Gurl::new("http://127.0.0.1:0/blah");
    assert!(port_zero_url.is_valid());
    assert_eq!("0", port_zero_url.port());
    assert_eq!("127.0.0.1", port_zero_url.host());
    assert_eq!("http", port_zero_url.scheme());

    // SchemeHostPort takes port 0 as valid.
    let scheme_host_port = crate::url::scheme_host_port::SchemeHostPort::from_url(&port_zero_url);
    assert!(scheme_host_port.is_valid());
    assert_eq!(port_zero_url.scheme(), scheme_host_port.scheme());
    assert_eq!(port_zero_url.host(), scheme_host_port.host());
    assert_eq!(port_zero_url.port(), scheme_host_port.port().to_string());
}

/// AbstractUrlTest.IsAboutBlankTest over GURL (gurl_abstract_tests.h).
#[test]
fn is_about_blank() {
    for input in [
        "about:blank",
        "about:blank?foo",
        "about:blank#foo",
        "about:blank/#foo",
        "about:blank?foo#foo",
    ] {
        assert!(Gurl::new(input).is_about_blank(), "{input}");
    }
    for input in [
        "",
        "about",
        "about:",
        "about:blanky",
        "about:blan",
        "about:about:blank:",
        "data:blank",
        "http:blank",
        "about://blank",
        "about:blank/foo",
        "about://:8000/blank",
        "about://foo:foo@/blank",
        "foo@about:blank",
        "foo:bar@about:blank",
        "about:blank:8000",
        "about:blANk",
    ] {
        assert!(!Gurl::new(input).is_about_blank(), "{input}");
    }
}

/// AbstractUrlTest.IsAboutSrcdocTest over GURL.
#[test]
fn is_about_srcdoc() {
    for input in [
        "about:srcdoc",
        "about:srcdoc/",
        "about:srcdoc?foo",
        "about:srcdoc/#foo",
        "about:srcdoc?foo#foo",
    ] {
        assert!(Gurl::new(input).is_about_srcdoc(), "{input}");
    }
    for input in [
        "",
        "about",
        "about:",
        "about:srcdocx",
        "about:srcdo",
        "about:about:srcdoc:",
        "data:srcdoc",
        "http:srcdoc",
        "about:srcdo",
        "about://srcdoc",
        "about://srcdoc\\",
        "about:srcdoc/foo",
        "about://:8000/srcdoc",
        "about://foo:foo@/srcdoc",
        "foo@about:srcdoc",
        "foo:bar@about:srcdoc",
        "about:srcdoc:8000",
        "about:srCDOc",
    ] {
        assert!(!Gurl::new(input).is_about_srcdoc(), "{input}");
    }
}
