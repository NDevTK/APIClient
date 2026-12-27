use super::Front;
use super::{Encoding, Origin, Url};
use crate::parser::Parser;

fn href(input: &str, base: Option<&str>) -> Option<String> {
    let base = base.map(|base| Url::parse(base, None).expect("a base"));
    Url::parse(input, base.as_ref()).map(|url| url.to_string())
}

/// The whole of the web platform tests' addresses is ../wpt.mjs's.
#[test]
fn an_address_is_parsed_as_chrome_does() {
    let base = Some("http://a/b/c/d;p?q#f");
    for (input, base, expected) in [
        (
            "  HTTP://User:Pa ss@EXAMPLE.com:80/%7Efoo/../bar|baz?a b'c#d`e  ",
            None,
            Some("http://User:Pa%20ss@example.com/bar%7Cbaz?a%20b%27c#d%60e"),
        ),
        ("//x\\y", base, Some("http://x/y")),
        ("g;x=1/../y", base, Some("http://a/b/c/y")),
        ("../../../g", base, Some("http://a/g")),
        ("?y", base, Some("http://a/b/c/d;p?y")),
        ("#s", base, Some("http://a/b/c/d;p?q#s")),
        ("", base, Some("http://a/b/c/d;p?q")),
        ("http:g", base, Some("http://a/b/c/g")),
        ("https:g", base, Some("https://g/")),
        ("/a/%2e%2E/./b/.", base, Some("http://a/b/")),
        ("ht\ntp://a\t/", None, Some("http://a/")),
        (
            "http://b\u{FC}cher.de",
            None,
            Some("http://xn--bcher-kva.de/"),
        ),
        ("http://\u{5D0}a", None, None),
        ("http://0x7f.1", None, Some("http://127.0.0.1/")),
        ("http://256.256.256.256", None, None),
        ("http://[1:0:0:2::]", None, Some("http://[1:0:0:2::]/")),
        (
            "http://[::ffff:1.2.3.4]:443",
            None,
            Some("http://[::ffff:102:304]:443/"),
        ),
        ("https://a:443/", None, Some("https://a/")),
        ("http://a:65536/", None, None),
        ("web+x:/.//not", None, Some("web+x:/.//not")),
        ("data:text/html,<p> x", None, Some("data:text/html,<p> x")),
        ("javascript:alert('1')", None, Some("javascript:alert('1')")),
        ("mailto:a", base, Some("mailto:a")),
        ("x", None, None),
        ("x", Some("data:y"), None),
        ("#x", Some("data:y"), Some("data:y#x")),
    ] {
        assert_eq!(href(input, base).as_deref(), expected, "{input}");
    }
}

#[test]
fn a_parser_rests_and_goes_on() {
    let text = "https://u:p@example.com:81/a/b/../c?d=\u{E9}#e f";
    let mut parser = Parser::new(text, None);
    let mut rests = 0;
    while parser.run(1).is_none() {
        rests += 1;
    }
    assert!(rests > 30, "{rests}");
    assert_eq!(
        Url::of(&parser.url()).as_str(),
        "https://u:p@example.com:81/a/c?d=%C3%A9#e%20f"
    );
}

#[test]
fn an_address_is_whole_again_of_its_parts() {
    for text in [
        "https://u:p%40@example.com:81/a//b/?c=d#e",
        "https://u@[::1]/",
        "https://:p@1.2.3.4/",
        "file:///C:/",
        "web+x:/.//not",
        "web+x://",
        "web+x:/a/",
        "mailto:a?b",
        "data:",
        "https://x/?#",
    ] {
        let url = Url::parse(text, None).expect("an address");
        let (query, fragment) = (url.query(), url.fragment());
        let of = Url::of_parts(
            url.front(),
            url.path(),
            url.has_opaque_path(),
            query,
            fragment,
        );
        assert_eq!((url.as_str(), of.as_str()), (text, text));
        assert_eq!(
            (of.front(), of.path(), of.query()),
            (url.front(), url.path(), query)
        );
        assert_eq!(Front::of(url.front().text), url.front());
        // Its record is the one it was made of.
        assert_eq!(Url::of(&url.record()).as_str(), text);
    }
    let url = Url::parse("https://u:p@h:1/", None).expect("an address");
    let parts = [
        url.username(),
        url.password(),
        url.host_str().expect("a host"),
    ];
    assert_eq!((parts, url.port()), (["u", "p", "h"], Some(1)));
}

#[test]
fn what_is_no_front_has_its_places_in_it() {
    for text in [
        "", "null", "a:", "a:/", "a://", "://", "a://@", "a://:@:", "]:[@",
    ] {
        let of = Front::of(text);
        let parts = [of.protocol(), of.username(), of.password(), of.host_name()];
        assert!(parts.iter().all(|part| text.contains(part)), "{text:?}");
        assert!(text.contains(of.port()));
        let whole = Url::of_parts(of, "/p", false, None, None);
        assert!(whole.as_str().ends_with("/p") && text.starts_with(whole.scheme()));
    }
}

#[test]
fn an_origin_is_that_of_chrome() {
    for (text, expected) in [
        ("https://a.b:443/c", "https://a.b"),
        ("http://a:81", "http://a:81"),
        ("blob:https://a:1/x", "https://a:1"),
        ("blob:blob:https://a", "null"),
        ("file://x/y", "file://"),
        ("data:,", "null"),
    ] {
        let origin = Url::parse(text, None).expect("an address").origin();
        assert_eq!(origin.to_string(), expected);
        assert_eq!(
            matches!(origin, Origin::Tuple { .. }),
            expected.contains("a"),
            "{text}"
        );
    }
}

/// What `href` is for the link of a page in windows-1251.
#[test]
fn a_query_is_written_in_the_encoding_of_the_document() {
    let encoding = Encoding::of_label("windows-1251").expect("a label");
    for (text, expected) in [
        (
            "http://h/а?a=а&b=中'\"<#а",
            "http://h/%D0%B0?a=%E0&b=%26%2320013%3B%27%22%3C#%D0%B0",
        ),
        ("foo://h/?q=а", "foo://h/?q=%E0"),
        ("wss://h/?а", "wss://h/?%E0"),
        ("file:///a?а", "file:///a?%E0"),
        ("mailto:a?q=а", "mailto:a?q=%D0%B0"),
        ("blob:http://h/?а", "blob:http://h/?%D0%B0"),
    ] {
        let url = Url::parse_in(text, None, encoding).expect("an address");
        assert_eq!(url.as_str(), expected);
        assert!(!crate::places(text, &url, encoding).is_empty());
    }
    let japanese = Encoding::of_label("iso-2022-jp").expect("a label");
    let url = Url::parse_in("http://h/?日a#本", None, japanese).expect("an address");
    assert_eq!(url.as_str(), "http://h/?%1B$BF|%1B(Ba#%E6%9C%AC");
}
