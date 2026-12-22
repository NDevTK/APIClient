//! url/url_parse_unittest.cc at 159.0.8154.112, case for case.

use super::url_parse::*;
use crate::url::url_parse_file::parse_file_url;

/// URLParseCase: input, scheme, username, password, host, port, path, query, ref.
type UrlParseCase = (
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    i32,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

/// ComponentMatches: the component is not there when `reference` is None, else spells it.
fn component_matches(input: &str, reference: Option<&str>, component: Component) -> bool {
    // -1 is the only allowed negative length, and begin is never negative.
    assert!(component.is_valid() || component.len == -1, "{component:?}");
    assert!(component.begin >= 0, "{component:?}");
    match reference {
        None => component.len == -1,
        Some(reference) => {
            component.is_valid()
                && reference.len() == component.len as usize
                && reference.as_bytes() == component.as_view_on(input.as_bytes())
        }
    }
}

fn expect_invalid_component(component: Component) {
    assert_eq!(component, Component::default());
}

fn url_parse_case_matches(expected: &UrlParseCase, parsed: &Parsed) {
    let url = expected.0;
    let ctx = format!("url: {url:?}, parsed: {parsed:?}");
    let port = parse_port(url.as_bytes(), parsed.port);
    assert!(
        component_matches(url, expected.1, parsed.scheme),
        "scheme, {ctx}"
    );
    assert!(
        component_matches(url, expected.2, parsed.username),
        "username, {ctx}"
    );
    assert!(
        component_matches(url, expected.3, parsed.password),
        "password, {ctx}"
    );
    assert!(
        component_matches(url, expected.4, parsed.host),
        "host, {ctx}"
    );
    assert_eq!(expected.5, port, "port, {ctx}");
    assert!(
        component_matches(url, expected.6, parsed.path),
        "path, {ctx}"
    );
    assert!(
        component_matches(url, expected.7, parsed.query),
        "query, {ctx}"
    );
    assert!(
        component_matches(url, expected.8, parsed.r#ref),
        "ref, {ctx}"
    );
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn component_predicates() {
    let invalid = Component::default();
    assert!(!invalid.is_valid());
    assert!(invalid.is_empty());
    assert!(!invalid.is_nonempty());
    let empty = Component::new(3, 0);
    assert!(empty.is_valid());
    assert!(empty.is_empty());
    assert!(!empty.is_nonempty());
    let nonempty = Component::new(3, 1);
    assert!(nonempty.is_valid());
    assert!(!nonempty.is_empty());
    assert!(nonempty.is_nonempty());
}

#[test]
fn username_only_user_info_utf16() {
    let url = utf16("http://a@c:29/d");
    let parsed = parse_standard_url(&url);
    assert_eq!(Component::new(7, 1), parsed.username);
    expect_invalid_component(parsed.password);
    assert_eq!(Component::new(9, 1), parsed.host);
    assert_eq!(29, parse_port(&url, parsed.port));
    assert_eq!(Component::new(13, 2), parsed.path);
}

#[test]
fn empty_username_user_info_utf16() {
    let url = utf16("http://@c:29/d");
    let parsed = parse_standard_url(&url);
    assert_eq!(Component::new(7, 0), parsed.username);
    expect_invalid_component(parsed.password);
    assert_eq!(Component::new(8, 1), parsed.host);
    assert_eq!(29, parse_port(&url, parsed.port));
    assert_eq!(Component::new(12, 2), parsed.path);
}

#[test]
fn parse_authority_does_not_inspect_before_component() {
    let spec = b"@host:29";
    let mut username = Component::default();
    let mut password = Component::default();
    let mut hostname = Component::default();
    let mut port_num = Component::default();
    parse_authority(
        spec.as_slice(),
        Component::new(1, 7),
        ParserMode::SpecialUrl,
        &mut username,
        &mut password,
        &mut hostname,
        &mut port_num,
    );
    expect_invalid_component(username);
    expect_invalid_component(password);
    assert_eq!(Component::new(1, 4), hostname);
    assert_eq!(Component::new(6, 2), port_num);
    assert_eq!(29, parse_port(spec.as_slice(), port_num));
}

#[test]
fn length() {
    let length_cases = [
        "http://user:pass@host:99/foo?bar#baz",
        "",
        "http://user:pass@host:99/foo?bar#",
        "http://user:pass@host:99/foo?bar",
        "http://user:pass@host:99/foo?",
        "http://user:pass@host:99/foo",
        "http://user:pass@host:99/",
        "http://user:pass@host:99",
        "http://user:pass@host:",
        "http://user:pass@host",
        "http://host",
        "http://user@",
        "http:",
    ];
    for length_case in length_cases {
        let parsed = parse_standard_url(length_case.as_bytes());
        assert_eq!(length_case.len() as i32, parsed.length(), "{length_case}");
    }
}

#[test]
fn count_characters_before() {
    let count_cases: &[(&str, ComponentType, bool, i32)] = &[
        ("http://u:p@h:8/p?q#r", ComponentType::Scheme, true, 0),
        ("http://u:p@h:8/p?q#r", ComponentType::Scheme, false, 0),
        ("http://u:p@h:8/p?q#r", ComponentType::Username, true, 7),
        ("http://u:p@h:8/p?q#r", ComponentType::Username, false, 7),
        ("http://u:p@h:8/p?q#r", ComponentType::Password, true, 9),
        ("http://u:p@h:8/p?q#r", ComponentType::Password, false, 9),
        ("http://u:p@h:8/p?q#r", ComponentType::Host, true, 11),
        ("http://u:p@h:8/p?q#r", ComponentType::Host, false, 11),
        ("http://u:p@h:8/p?q#r", ComponentType::Port, true, 12),
        ("http://u:p@h:8/p?q#r", ComponentType::Port, false, 13),
        ("http://u:p@h:8/p?q#r", ComponentType::Path, false, 14),
        ("http://u:p@h:8/p?q#r", ComponentType::Path, true, 14),
        ("http://u:p@h:8/p?q#r", ComponentType::Query, true, 16),
        ("http://u:p@h:8/p?q#r", ComponentType::Query, false, 17),
        ("http://u:p@h:8/p?q#r", ComponentType::Ref, true, 18),
        ("http://u:p@h:8/p?q#r", ComponentType::Ref, false, 19),
        ("http://u:p@h:8/p?", ComponentType::Ref, true, 17),
        ("http://u:p@h:8/p?q", ComponentType::Ref, true, 18),
        ("http://u:p@h:8/p#r", ComponentType::Query, true, 16),
        ("http://u:p@h:8#r", ComponentType::Path, true, 14),
        ("http://u:p@h/", ComponentType::Port, true, 12),
        ("http://u:p@/", ComponentType::Host, true, 11),
        ("http://u@h/", ComponentType::Password, true, 9),
        ("http://h/", ComponentType::Username, true, 7),
        ("http:", ComponentType::Username, true, 5),
        ("", ComponentType::Scheme, true, 0),
        ("", ComponentType::Ref, true, 0),
        ("file:///c:/foo", ComponentType::Username, true, 7),
        ("file:///c:/foo", ComponentType::Password, true, 7),
        ("file:///c:/foo", ComponentType::Host, true, 7),
        ("file:///c:/foo", ComponentType::Path, true, 7),
    ];
    for &(url, component, include_delimiter, expected_count) in count_cases {
        // A file URL is told from a standard one by its first letter.
        let parsed = if url.starts_with('f') {
            parse_file_url(url.as_bytes())
        } else {
            parse_standard_url(url.as_bytes())
        };
        assert_eq!(
            expected_count,
            parsed.count_characters_before(component, include_delimiter),
            "{url} {component:?}"
        );
    }
}

const CASES: &[UrlParseCase] = &[
    (
        "http://user:pass@foo:21/bar;par?b#c",
        Some("http"),
        Some("user"),
        Some("pass"),
        Some("foo"),
        21,
        Some("/bar;par"),
        Some("b"),
        Some("c"),
    ),
    (
        "http:foo.com",
        Some("http"),
        None,
        None,
        Some("foo.com"),
        -1,
        None,
        None,
        None,
    ),
    (
        "\u{9}   :foo.com   \u{a}",
        Some(""),
        None,
        None,
        Some("foo.com"),
        -1,
        None,
        None,
        None,
    ),
    (
        " foo.com  ",
        None,
        None,
        None,
        Some("foo.com"),
        -1,
        None,
        None,
        None,
    ),
    (
        "a:\u{9} foo.com",
        Some("a"),
        None,
        None,
        Some("\u{9} foo.com"),
        -1,
        None,
        None,
        None,
    ),
    (
        "http://f:21/ b ? d # e ",
        Some("http"),
        None,
        None,
        Some("f"),
        21,
        Some("/ b "),
        Some(" d "),
        Some(" e"),
    ),
    (
        "http://f:/c",
        Some("http"),
        None,
        None,
        Some("f"),
        -1,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:0/c",
        Some("http"),
        None,
        None,
        Some("f"),
        0,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:00000000000000/c",
        Some("http"),
        None,
        None,
        Some("f"),
        0,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:00000000000000000000080/c",
        Some("http"),
        None,
        None,
        Some("f"),
        80,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:b/c",
        Some("http"),
        None,
        None,
        Some("f"),
        -2,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f: /c",
        Some("http"),
        None,
        None,
        Some("f"),
        -2,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:\u{a}/c",
        Some("http"),
        None,
        None,
        Some("f"),
        -2,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:fifty-two/c",
        Some("http"),
        None,
        None,
        Some("f"),
        -2,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f:999999/c",
        Some("http"),
        None,
        None,
        Some("f"),
        -2,
        Some("/c"),
        None,
        None,
    ),
    (
        "http://f: 21 / b ? d # e ",
        Some("http"),
        None,
        None,
        Some("f"),
        -2,
        Some("/ b "),
        Some(" d "),
        Some(" e"),
    ),
    ("", None, None, None, None, -1, None, None, None),
    ("  \u{9}", None, None, None, None, -1, None, None, None),
    (
        ":foo.com/",
        Some(""),
        None,
        None,
        Some("foo.com"),
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        ":foo.com\\",
        Some(""),
        None,
        None,
        Some("foo.com"),
        -1,
        Some("\\"),
        None,
        None,
    ),
    (":", Some(""), None, None, None, -1, None, None, None),
    (":a", Some(""), None, None, Some("a"), -1, None, None, None),
    (":/", Some(""), None, None, None, -1, None, None, None),
    (":\\", Some(""), None, None, None, -1, None, None, None),
    (":#", Some(""), None, None, None, -1, None, None, Some("")),
    ("#", None, None, None, None, -1, None, None, Some("")),
    ("#/", None, None, None, None, -1, None, None, Some("/")),
    ("#\\", None, None, None, None, -1, None, None, Some("\\")),
    ("#;?", None, None, None, None, -1, None, None, Some(";?")),
    ("?", None, None, None, None, -1, None, Some(""), None),
    ("/", None, None, None, None, -1, None, None, None),
    (
        ":23",
        Some(""),
        None,
        None,
        Some("23"),
        -1,
        None,
        None,
        None,
    ),
    (
        "/:23",
        Some("/"),
        None,
        None,
        Some("23"),
        -1,
        None,
        None,
        None,
    ),
    ("//", None, None, None, None, -1, None, None, None),
    ("::", Some(""), None, None, None, -1, None, None, None),
    ("::23", Some(""), None, None, None, 23, None, None, None),
    (
        "foo://",
        Some("foo"),
        None,
        None,
        None,
        -1,
        None,
        None,
        None,
    ),
    (
        "http://a:b@c:29/d",
        Some("http"),
        Some("a"),
        Some("b"),
        Some("c"),
        29,
        Some("/d"),
        None,
        None,
    ),
    (
        "http://a@c:29/d",
        Some("http"),
        Some("a"),
        None,
        Some("c"),
        29,
        Some("/d"),
        None,
        None,
    ),
    (
        "http://@c:29/d",
        Some("http"),
        Some(""),
        None,
        Some("c"),
        29,
        Some("/d"),
        None,
        None,
    ),
    (
        "http::@c:29",
        Some("http"),
        Some(""),
        Some(""),
        Some("c"),
        29,
        None,
        None,
        None,
    ),
    (
        "http://&a:foo(b]c@d:2/",
        Some("http"),
        Some("&a"),
        Some("foo(b]c"),
        Some("d"),
        2,
        Some("/"),
        None,
        None,
    ),
    (
        "http://::@c@d:2",
        Some("http"),
        Some(""),
        Some(":@c"),
        Some("d"),
        2,
        None,
        None,
        None,
    ),
    (
        "http://foo.com:b@d/",
        Some("http"),
        Some("foo.com"),
        Some("b"),
        Some("d"),
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "http://foo.com/\\@",
        Some("http"),
        None,
        None,
        Some("foo.com"),
        -1,
        Some("/\\@"),
        None,
        None,
    ),
    (
        "http:\\\\foo.com\\",
        Some("http"),
        None,
        None,
        Some("foo.com"),
        -1,
        Some("\\"),
        None,
        None,
    ),
    (
        "http:\\\\a\\b:c\\d@foo.com\\",
        Some("http"),
        None,
        None,
        Some("a"),
        -1,
        Some("\\b:c\\d@foo.com\\"),
        None,
        None,
    ),
    ("foo:/", Some("foo"), None, None, None, -1, None, None, None),
    (
        "foo:/bar.com/",
        Some("foo"),
        None,
        None,
        Some("bar.com"),
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "foo://///////",
        Some("foo"),
        None,
        None,
        None,
        -1,
        None,
        None,
        None,
    ),
    (
        "foo://///////bar.com/",
        Some("foo"),
        None,
        None,
        Some("bar.com"),
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "foo:////://///",
        Some("foo"),
        None,
        None,
        None,
        -1,
        Some("/////"),
        None,
        None,
    ),
    (
        "c:/foo",
        Some("c"),
        None,
        None,
        Some("foo"),
        -1,
        None,
        None,
        None,
    ),
    (
        "//foo/bar",
        None,
        None,
        None,
        Some("foo"),
        -1,
        Some("/bar"),
        None,
        None,
    ),
    (
        "http://foo/path;a??e#f#g",
        Some("http"),
        None,
        None,
        Some("foo"),
        -1,
        Some("/path;a"),
        Some("?e"),
        Some("f#g"),
    ),
    (
        "http://foo/abcd?efgh?ijkl",
        Some("http"),
        None,
        None,
        Some("foo"),
        -1,
        Some("/abcd"),
        Some("efgh?ijkl"),
        None,
    ),
    (
        "http://foo/abcd#foo?bar",
        Some("http"),
        None,
        None,
        Some("foo"),
        -1,
        Some("/abcd"),
        None,
        Some("foo?bar"),
    ),
    (
        "[61:24:74]:98",
        Some("[61"),
        None,
        None,
        Some("24:74]"),
        98,
        None,
        None,
        None,
    ),
    (
        "http://[61:27]:98",
        Some("http"),
        None,
        None,
        Some("[61:27]"),
        98,
        None,
        None,
        None,
    ),
    (
        "http:[61:27]/:foo",
        Some("http"),
        None,
        None,
        Some("[61:27]"),
        -1,
        Some("/:foo"),
        None,
        None,
    ),
    (
        "http://[1::2]:3:4",
        Some("http"),
        None,
        None,
        Some("[1::2]:3"),
        4,
        None,
        None,
        None,
    ),
    (
        "http://2001::1",
        Some("http"),
        None,
        None,
        Some("2001:"),
        1,
        None,
        None,
        None,
    ),
    (
        "http://[2001::1",
        Some("http"),
        None,
        None,
        Some("[2001::1"),
        -1,
        None,
        None,
        None,
    ),
    (
        "http://2001::1]",
        Some("http"),
        None,
        None,
        Some("2001::1]"),
        -1,
        None,
        None,
        None,
    ),
    (
        "http://2001::1]:80",
        Some("http"),
        None,
        None,
        Some("2001::1]"),
        80,
        None,
        None,
        None,
    ),
    (
        "http://[2001::1]",
        Some("http"),
        None,
        None,
        Some("[2001::1]"),
        -1,
        None,
        None,
        None,
    ),
    (
        "http://[2001::1]:80",
        Some("http"),
        None,
        None,
        Some("[2001::1]"),
        80,
        None,
        None,
        None,
    ),
    (
        "http://[[::]]",
        Some("http"),
        None,
        None,
        Some("[[::]]"),
        -1,
        None,
        None,
        None,
    ),
];

#[test]
fn standard() {
    for case in CASES {
        url_parse_case_matches(case, &parse_standard_url(case.0.as_bytes()));
    }
}

#[test]
fn path_url() {
    let path_cases: &[(&str, Option<&str>, Option<&str>)] = &[
        ("", None, None),
        (":", Some(""), None),
        (":/", Some(""), Some("/")),
        ("/", None, Some("/")),
        (
            " This is \\interesting// \u{9}",
            None,
            Some("This is \\interesting// \u{9}"),
        ),
        ("about:", Some("about"), None),
        ("about:blank", Some("about"), Some("blank")),
        ("  about: blank ", Some("about"), Some(" blank ")),
        (
            "javascript :alert(\"He:/l\\l#o?foo\"); ",
            Some("javascript "),
            Some("alert(\"He:/l\\l#o?foo\"); "),
        ),
    ];
    for (i, &(url, scheme, path)) in path_cases.iter().enumerate() {
        let parsed = parse_path_url(url.as_bytes(), false);
        assert!(component_matches(url, scheme, parsed.scheme), "{i}");
        assert!(component_matches(url, path, parsed.get_content()), "{i}");
        // The remaining components are never used for path URLs.
        expect_invalid_component(parsed.username);
        expect_invalid_component(parsed.password);
        expect_invalid_component(parsed.host);
        expect_invalid_component(parsed.port);
    }
}

#[cfg(windows)]
const FILE_CASES: &[UrlParseCase] = &[
    (
        "file:server",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        None,
        None,
        None,
    ),
    (
        "  file: server  \u{9}",
        Some("file"),
        None,
        None,
        Some(" server"),
        -1,
        None,
        None,
        None,
    ),
    (
        "FiLe:c|",
        Some("FiLe"),
        None,
        None,
        None,
        -1,
        Some("c|"),
        None,
        None,
    ),
    (
        "FILE:/\\\\/server/file",
        Some("FILE"),
        None,
        None,
        Some("server"),
        -1,
        Some("/file"),
        None,
        None,
    ),
    (
        "file://server/",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "file://localhost/c:/",
        Some("file"),
        None,
        None,
        Some("localhost"),
        -1,
        Some("/c:/"),
        None,
        None,
    ),
    (
        "file://127.0.0.1/c|\\",
        Some("file"),
        None,
        None,
        Some("127.0.0.1"),
        -1,
        Some("/c|\\"),
        None,
        None,
    ),
    (
        "file:/",
        Some("file"),
        None,
        None,
        None,
        -1,
        None,
        None,
        None,
    ),
    (
        "file:",
        Some("file"),
        None,
        None,
        None,
        -1,
        None,
        None,
        None,
    ),
    (
        "file:c:\\fo\\b",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("c:\\fo\\b"),
        None,
        None,
    ),
    (
        "file:/c:\\foo/bar",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/c:\\foo/bar"),
        None,
        None,
    ),
    (
        "file://c:/f\\b",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/c:/f\\b"),
        None,
        None,
    ),
    (
        "file:///C:/foo",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/C:/foo"),
        None,
        None,
    ),
    (
        "file://///\\/\\/c:\\f\\b",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/c:\\f\\b"),
        None,
        None,
    ),
    (
        "file:server/file",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/file"),
        None,
        None,
    ),
    (
        "file:/server/file",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/file"),
        None,
        None,
    ),
    (
        "file://server/file",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/file"),
        None,
        None,
    ),
    (
        "file:///server/file",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/server/file"),
        None,
        None,
    ),
    (
        "file://\\server/file",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("\\server/file"),
        None,
        None,
    ),
    (
        "file:////server/file",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/file"),
        None,
        None,
    ),
    (
        "file:///C:/foo.html?#",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/C:/foo.html"),
        Some(""),
        Some(""),
    ),
    (
        "file:///C:/foo.html?query=yes#ref",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/C:/foo.html"),
        Some("query=yes"),
        Some("ref"),
    ),
];

#[cfg(not(windows))]
const FILE_CASES: &[UrlParseCase] = &[
    (
        "file:",
        Some("file"),
        None,
        None,
        None,
        -1,
        None,
        None,
        None,
    ),
    (
        "file:path",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("path"),
        None,
        None,
    ),
    (
        "file:path/",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("path/"),
        None,
        None,
    ),
    (
        "file:path/f.txt",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("path/f.txt"),
        None,
        None,
    ),
    (
        "file:/",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "file:/path",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path"),
        None,
        None,
    ),
    (
        "file:/path/",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path/"),
        None,
        None,
    ),
    (
        "file:/path/f.txt",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path/f.txt"),
        None,
        None,
    ),
    (
        "file://",
        Some("file"),
        None,
        None,
        None,
        -1,
        None,
        None,
        None,
    ),
    (
        "file://server",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        None,
        None,
        None,
    ),
    (
        "file://server/",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "file://server/f.txt",
        Some("file"),
        None,
        None,
        Some("server"),
        -1,
        Some("/f.txt"),
        None,
        None,
    ),
    (
        "file:///",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "file:///path",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path"),
        None,
        None,
    ),
    (
        "file:///path/",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path/"),
        None,
        None,
    ),
    (
        "file:///path/f.txt",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path/f.txt"),
        None,
        None,
    ),
    (
        "file:////",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/"),
        None,
        None,
    ),
    (
        "file:////path",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path"),
        None,
        None,
    ),
    (
        "file:////path/",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path/"),
        None,
        None,
    ),
    (
        "file:////path/f.txt",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/path/f.txt"),
        None,
        None,
    ),
    (
        "path/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("path/f.txt"),
        None,
        None,
    ),
    (
        "path:80/f.txt",
        Some("path"),
        None,
        None,
        None,
        -1,
        Some("80/f.txt"),
        None,
        None,
    ),
    (
        "path/f.txt:80",
        Some("path/f.txt"),
        None,
        None,
        None,
        -1,
        Some("80"),
        None,
        None,
    ),
    (
        "/path/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("/path/f.txt"),
        None,
        None,
    ),
    (
        "/path:80/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("/path:80/f.txt"),
        None,
        None,
    ),
    (
        "/path/f.txt:80",
        None,
        None,
        None,
        None,
        -1,
        Some("/path/f.txt:80"),
        None,
        None,
    ),
    (
        "//server/f.txt",
        None,
        None,
        None,
        Some("server"),
        -1,
        Some("/f.txt"),
        None,
        None,
    ),
    (
        "//server:80/f.txt",
        None,
        None,
        None,
        Some("server:80"),
        -1,
        Some("/f.txt"),
        None,
        None,
    ),
    (
        "//server/f.txt:80",
        None,
        None,
        None,
        Some("server"),
        -1,
        Some("/f.txt:80"),
        None,
        None,
    ),
    (
        "///path/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("/path/f.txt"),
        None,
        None,
    ),
    (
        "///path:80/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("/path:80/f.txt"),
        None,
        None,
    ),
    (
        "///path/f.txt:80",
        None,
        None,
        None,
        None,
        -1,
        Some("/path/f.txt:80"),
        None,
        None,
    ),
    (
        "////path/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("/path/f.txt"),
        None,
        None,
    ),
    (
        "////path:80/f.txt",
        None,
        None,
        None,
        None,
        -1,
        Some("/path:80/f.txt"),
        None,
        None,
    ),
    (
        "////path/f.txt:80",
        None,
        None,
        None,
        None,
        -1,
        Some("/path/f.txt:80"),
        None,
        None,
    ),
    (
        "file:///foo.html?#",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/foo.html"),
        Some(""),
        Some(""),
    ),
    (
        "file:///foo.html?q=y#ref",
        Some("file"),
        None,
        None,
        None,
        -1,
        Some("/foo.html"),
        Some("q=y"),
        Some("ref"),
    ),
];

#[test]
fn parse_file_url_cases() {
    for case in FILE_CASES {
        let parsed = parse_file_url(case.0.as_bytes());
        url_parse_case_matches(case, &parsed);
        assert!(!parsed.has_opaque_path);
    }
}

#[test]
fn extract_file_name_cases() {
    let extract_cases: &[(&str, Option<&str>)] = &[
        ("http://www.google.com", None),
        ("http://www.google.com/", Some("")),
        ("http://www.google.com/search", Some("search")),
        ("http://www.google.com/search/", Some("")),
        (
            "http://www.google.com/foo/bar.html?baz=22",
            Some("bar.html"),
        ),
        ("http://www.google.com/foo/bar.html#ref", Some("bar.html")),
        ("http://www.google.com/search/;param", Some("")),
        (
            "http://www.google.com/foo/bar.html;param#ref",
            Some("bar.html"),
        ),
        (
            "http://www.google.com/foo/bar.html;foo;param#ref",
            Some("bar.html"),
        ),
        (
            "http://www.google.com/foo/bar.html?query#ref",
            Some("bar.html"),
        ),
        ("http://www.google.com/foo;/bar.html", Some("bar.html")),
        ("http://www.google.com/foo;/", Some("")),
        ("http://www.google.com/foo;", Some("foo")),
        ("http://www.google.com/;", Some("")),
        ("http://www.google.com/foo;bar;html", Some("foo")),
    ];
    for &(url, expected) in extract_cases {
        let parsed = parse_standard_url(url.as_bytes());
        let mut file_name = Component::default();
        extract_file_name(url.as_bytes(), parsed.path, &mut file_name);
        assert!(component_matches(url, expected, file_name), "{url}");
    }
}

/// NthParameterIs: whether the 1-based `parameter`th pair of the query is `expected`, None meaning there is no
/// such pair.
fn nth_parameter_is(url: &str, parameter: i32, expected: Option<(&str, &str)>) -> bool {
    let url = url.as_bytes();
    let parsed = parse_standard_url(url);
    let mut query = parsed.query;
    for i in 1..=parameter {
        let mut key = Component::default();
        let mut value = Component::default();
        if !extract_query_key_value(url, &mut query, &mut key, &mut value) {
            return parameter >= i && expected.is_none();
        }
        if i == parameter {
            let Some((expected_key, expected_value)) = expected else {
                return false;
            };
            return key.as_view_on(url) == expected_key.as_bytes()
                && value.as_view_on(url) == expected_value.as_bytes();
        }
    }
    expected.is_none()
}

#[test]
fn extract_query_key_value_cases() {
    assert!(nth_parameter_is("http://www.google.com", 1, None));
    let a = "http://www.google.com?arg1=1&arg2=2&bar";
    assert!(nth_parameter_is(a, 1, Some(("arg1", "1"))));
    assert!(nth_parameter_is(a, 2, Some(("arg2", "2"))));
    assert!(nth_parameter_is(a, 3, Some(("bar", ""))));
    assert!(nth_parameter_is(a, 4, None));
    let b = "http://www.google.com?foo=bar&";
    assert!(nth_parameter_is(b, 1, Some(("foo", "bar"))));
    assert!(nth_parameter_is(b, 2, None));
    let c = "http://www.google.com?&foo=bar";
    assert!(nth_parameter_is(c, 1, Some(("", ""))));
    assert!(nth_parameter_is(c, 2, Some(("foo", "bar"))));
    assert!(nth_parameter_is(c, 3, None));
    let d = "http://www.google.com?=foo";
    assert!(nth_parameter_is(d, 1, Some(("", "foo"))));
    assert!(nth_parameter_is(d, 2, None));
    let e = "http://www.google.com?foo=";
    assert!(nth_parameter_is(e, 1, Some(("foo", ""))));
    assert!(nth_parameter_is(e, 2, None));
    let f = "http://www.google.com?&&==&=";
    assert!(nth_parameter_is(f, 1, Some(("", ""))));
    assert!(nth_parameter_is(f, 2, Some(("", ""))));
    assert!(nth_parameter_is(f, 3, Some(("", "="))));
    assert!(nth_parameter_is(f, 4, Some(("", ""))));
    assert!(nth_parameter_is(f, 5, None));
}

/// MailtoURLParseCase: the input, then the scheme, path and query it parses to.
type MailtoUrlParseCase<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<&'a str>);

#[test]
fn mailto_url() {
    let mailto_cases: &[MailtoUrlParseCase] = &[
        (
            "mailto:foo@gmail.com",
            Some("mailto"),
            Some("foo@gmail.com"),
            None,
        ),
        ("  mailto: to  \u{9}", Some("mailto"), Some(" to"), None),
        (
            "mailto:addr1%2C%20addr2 ",
            Some("mailto"),
            Some("addr1%2C%20addr2"),
            None,
        ),
        (
            "Mailto:addr1, addr2 ",
            Some("Mailto"),
            Some("addr1, addr2"),
            None,
        ),
        (
            "mailto:addr1:addr2 ",
            Some("mailto"),
            Some("addr1:addr2"),
            None,
        ),
        (
            "mailto:?to=addr1,addr2",
            Some("mailto"),
            None,
            Some("to=addr1,addr2"),
        ),
        (
            "mailto:?to=addr1%2C%20addr2",
            Some("mailto"),
            None,
            Some("to=addr1%2C%20addr2"),
        ),
        (
            "mailto:addr1?to=addr2",
            Some("mailto"),
            Some("addr1"),
            Some("to=addr2"),
        ),
        (
            "mailto:?body=#foobar#",
            Some("mailto"),
            None,
            Some("body=#foobar#"),
        ),
        (
            "mailto:#?body=#foobar#",
            Some("mailto"),
            Some("#"),
            Some("body=#foobar#"),
        ),
    ];
    for &(url, scheme, path, query) in mailto_cases {
        let parsed = parse_mailto_url(url.as_bytes());
        let port = parse_port(url.as_bytes(), parsed.port);
        assert!(component_matches(url, scheme, parsed.scheme), "{url}");
        assert!(component_matches(url, path, parsed.path), "{url}");
        assert!(component_matches(url, query, parsed.query), "{url}");
        assert_eq!(PORT_UNSPECIFIED, port);
        assert!(!parsed.has_opaque_path);
        // The remaining components are never used for mailto URLs.
        expect_invalid_component(parsed.username);
        expect_invalid_component(parsed.password);
        expect_invalid_component(parsed.port);
        expect_invalid_component(parsed.r#ref);
    }
}

/// FileSystemURLParseCase: input, inner scheme, username, password, host, port, inner path, path, query, ref.
type FileSystemUrlParseCase = (
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    i32,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

#[test]
fn file_system_url() {
    let filesystem_cases: &[FileSystemUrlParseCase] = &[
        (
            "filesystem:http://user:pass@foo:21/temporary/bar;par?b#c",
            Some("http"),
            Some("user"),
            Some("pass"),
            Some("foo"),
            21,
            Some("/temporary"),
            Some("/bar;par"),
            Some("b"),
            Some("c"),
        ),
        (
            "filesystem:https://foo/persistent/bar;par/",
            Some("https"),
            None,
            None,
            Some("foo"),
            -1,
            Some("/persistent"),
            Some("/bar;par/"),
            None,
            None,
        ),
        (
            "filesystem:file:///persistent/bar;par/",
            Some("file"),
            None,
            None,
            None,
            -1,
            Some("/persistent"),
            Some("/bar;par/"),
            None,
            None,
        ),
        (
            "filesystem:file:///persistent/bar;par/?query#ref",
            Some("file"),
            None,
            None,
            None,
            -1,
            Some("/persistent"),
            Some("/bar;par/"),
            Some("query"),
            Some("ref"),
        ),
        (
            "filesystem:file:///persistent",
            Some("file"),
            None,
            None,
            None,
            -1,
            Some("/persistent"),
            Some(""),
            None,
            None,
        ),
        (
            "filesystem:",
            None,
            None,
            None,
            None,
            -1,
            None,
            None,
            None,
            None,
        ),
    ];
    for case in filesystem_cases {
        let url = case.0;
        let parsed = parse_file_system_url(url.as_bytes());
        assert!(
            component_matches(url, Some("filesystem"), parsed.scheme),
            "{url}"
        );
        assert_eq!(case.1.is_none(), parsed.inner_parsed().is_none(), "{url}");
        if let Some(inner) = parsed.inner_parsed() {
            assert!(component_matches(url, case.1, inner.scheme), "{url}");
            assert!(component_matches(url, case.2, inner.username), "{url}");
            assert!(component_matches(url, case.3, inner.password), "{url}");
            assert!(component_matches(url, case.4, inner.host), "{url}");
            assert_eq!(case.5, parse_port(url.as_bytes(), inner.port), "{url}");
            // The remaining components are never used for filesystem URLs.
            expect_invalid_component(inner.query);
            expect_invalid_component(inner.r#ref);
        }
        assert!(component_matches(url, case.7, parsed.path), "{url}");
        assert!(component_matches(url, case.8, parsed.query), "{url}");
        assert!(component_matches(url, case.9, parsed.r#ref), "{url}");
        assert!(!parsed.has_opaque_path);
        // The remaining components are never used for filesystem URLs.
        expect_invalid_component(parsed.username);
        expect_invalid_component(parsed.password);
        expect_invalid_component(parsed.host);
        expect_invalid_component(parsed.port);
    }
}

#[test]
fn non_special() {
    let non_special_cases: &[UrlParseCase] = &[
        (
            "git://user:pass@foo:21/bar;par?b#c",
            Some("git"),
            Some("user"),
            Some("pass"),
            Some("foo"),
            21,
            Some("/bar;par"),
            Some("b"),
            Some("c"),
        ),
        (
            "git://host",
            Some("git"),
            None,
            None,
            Some("host"),
            -1,
            None,
            None,
            None,
        ),
        (
            "git://host/a/../b",
            Some("git"),
            None,
            None,
            Some("host"),
            -1,
            Some("/a/../b"),
            None,
            None,
        ),
        (
            "git://host/a b",
            Some("git"),
            None,
            None,
            Some("host"),
            -1,
            Some("/a b"),
            None,
            None,
        ),
        (
            "git://ho\\st/",
            Some("git"),
            None,
            None,
            Some("ho\\st"),
            -1,
            Some("/"),
            None,
            None,
        ),
        (
            "git://@host",
            Some("git"),
            Some(""),
            None,
            Some("host"),
            -1,
            None,
            None,
            None,
        ),
        (
            "git://@",
            Some("git"),
            Some(""),
            None,
            None,
            -1,
            None,
            None,
            None,
        ),
        (
            "git://:80",
            Some("git"),
            None,
            None,
            None,
            80,
            None,
            None,
            None,
        ),
        (
            "git://",
            Some("git"),
            None,
            None,
            Some(""),
            -1,
            None,
            None,
            None,
        ),
        (
            "git:///",
            Some("git"),
            None,
            None,
            Some(""),
            -1,
            Some("/"),
            None,
            None,
        ),
        (
            "git:////",
            Some("git"),
            None,
            None,
            Some(""),
            -1,
            Some("//"),
            None,
            None,
        ),
        (
            "git:/",
            Some("git"),
            None,
            None,
            None,
            -1,
            Some("/"),
            None,
            None,
        ),
        (
            "git:/trailing-space ",
            Some("git"),
            None,
            None,
            None,
            -1,
            Some("/trailing-space"),
            None,
            None,
        ),
    ];
    for case in non_special_cases {
        let parsed = parse_non_special_url(case.0.as_bytes());
        url_parse_case_matches(case, &parsed);
        assert!(!parsed.has_opaque_path, "url: {}", case.0);
    }
}

#[test]
fn non_special_opaque_path() {
    let non_special_opaque_path_cases: &[UrlParseCase] = &[
        ("git:", Some("git"), None, None, None, -1, None, None, None),
        (
            "git:opaque",
            Some("git"),
            None,
            None,
            None,
            -1,
            Some("opaque"),
            None,
            None,
        ),
        (
            "git:opaque?a=b#c",
            Some("git"),
            None,
            None,
            None,
            -1,
            Some("opaque"),
            Some("a=b"),
            Some("c"),
        ),
        (
            "git: o p a q u e ",
            Some("git"),
            None,
            None,
            None,
            -1,
            Some(" o p a q u e"),
            None,
            None,
        ),
        (
            "git:opa\\que",
            Some("git"),
            None,
            None,
            None,
            -1,
            Some("opa\\que"),
            None,
            None,
        ),
    ];
    for case in non_special_opaque_path_cases {
        let parsed = parse_non_special_url(case.0.as_bytes());
        url_parse_case_matches(case, &parsed);
        assert!(parsed.has_opaque_path, "url: {}", case.0);
    }
}
