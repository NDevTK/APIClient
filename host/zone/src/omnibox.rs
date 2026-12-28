//! What a text that the person typed in the address bar names: an address, or words that are looked for, as AutocompleteInput::Parse
//! (components/omnibox) tells them apart. Where each text of the tests leads was asked of Chrome 159.0.8154.112. The text is input that the
//! window relayed, so the zone reads it itself.
//!
//! What differs is so on purpose. This browser loads `http` and `https` alone, and an address without a scheme by `https`, but for loopback,
//! which Chrome's HTTPS-Upgrades exempt too. A path of a file and a name under `.invalid` are refused, where Chrome opens the one and looks for
//! the other: see `classify`.

use std::net::IpAddr;

use public_suffix::PrivateRegistryFilter::ExcludePrivateRegistries;
use public_suffix::UnknownRegistryFilter::ExcludeUnknownRegistries;
use public_suffix::get_canonical_host_registry;
use url::{Url, form};

/// The zone's reading of one typed text.
#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    Navigate(Url),
    /// Words that are looked for, by the search engine that the person chose.
    Search(String),
    Refused(String),
}

/// Where words are looked for: a name, and an address with `%s` where the words go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    pub name: String,
    address: String,
}

/// Those that the person can choose by a name: of Chrome's prepopulated engines, without what tells them of the browser.
const ENGINES: [(&str, &str); 3] = [
    ("Google", "https://www.google.com/search?q=%s"),
    ("Bing", "https://www.bing.com/search?q=%s"),
    ("DuckDuckGo", "https://duckduckgo.com/?q=%s"),
];

impl Engine {
    pub fn all() -> impl Iterator<Item = Engine> {
        ENGINES.into_iter().map(|(name, address)| Engine {
            name: name.to_owned(),
            address: address.to_owned(),
        })
    }

    /// The one at an address that the person has with `%s` in it, whose name is its host. What they look for goes over `https` alone, but to
    /// this machine.
    pub fn at(address: &str) -> Option<Engine> {
        let address = address.trim();
        let (front, _) = address.split_once("%s")?;
        let whole = Url::parse(&address.replace("%s", "x"), None)?;
        let may = whole.scheme() == "https" || whole.scheme() == "http" && is_loopback(&whole);
        // The words go to that host whatever they are.
        let is_behind = Url::parse(front, None).is_some_and(|url| url.host() == whole.host());
        let is_plain = !address.contains(char::is_control);
        (may && !is_own(&whole) && is_behind && is_plain).then(|| Engine {
            name: whole.host_str().unwrap_or_default().to_owned(),
            address: address.to_owned(),
        })
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// Where it looks for words.
    pub fn looks_for(&self, words: &str) -> String {
        self.address.replace("%s", &form::encoded(words))
    }
}

/// Names under which no public registry is, whose hosts are a person's own: RFC 6761 and what AutocompleteInput has beside.
const OWN: [&str; 5] = ["example", "internal", "local", "localhost", "test"];

/// Schemes that name something, which no typed navigation here loads.
const OTHERS: [&str; 12] = [
    "about",
    "blob",
    "chrome",
    "data",
    "file",
    "ftp",
    "javascript",
    "mailto",
    "tel",
    "view-source",
    "ws",
    "wss",
];

fn ip(url: &Url) -> Option<IpAddr> {
    url.host().and_then(|host| host.ip())
}

fn is_loopback(url: &Url) -> bool {
    let is_name = |host: &str| host == "localhost" || host.ends_with(".localhost");
    url.host_str().is_some_and(is_name) || ip(url).is_some_and(|ip| ip.is_loopback())
}

/// RFC 6761 §6.4: no server has a name under `invalid.`, and the browser's own pages have.
fn is_own(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_end_matches('.');
    host == "invalid" || host.ends_with(".invalid")
}

/// Whether a text is an address of the browser's own, as it stands or without its scheme.
fn names_own(text: &str) -> bool {
    let all = [text.to_owned(), format!("https://{text}")];
    let mut all = all.iter().filter_map(|text| Url::parse(text, None));
    all.any(|url| is_own(&url))
}

/// Reads all of a text as words. No address of the browser's own is told to a search engine.
pub fn search(words: &str) -> Typed {
    let words = words.trim();
    match () {
        () if words.is_empty() => Typed::Refused("nothing was typed".to_owned()),
        () if names_own(words) => Typed::Refused("no server has this name".to_owned()),
        () => Typed::Search(words.to_owned()),
    }
}

pub fn classify(text: &str) -> Typed {
    let text = text.trim();
    if text.is_empty() {
        return Typed::Refused("nothing was typed".to_owned());
    }
    if let Some(words) = text.strip_prefix('?') {
        return search(words);
    }
    // On purpose other than Chrome, which looks for it.
    if names_own(text) {
        return Typed::Refused("no server has this name".to_owned());
    }
    // The same: Chrome opens the file. Its name says something of the person's machine, which no search engine is told.
    let is_drive = text.as_bytes()[0].is_ascii_alphabetic() && text[1..].starts_with(":\\");
    if text.starts_with(['/', '\\']) || is_drive {
        return Typed::Refused("this browser opens no files".to_owned());
    }
    let scheme = text.split_once(':').map(|(scheme, _)| scheme);
    let scheme = scheme.map(str::to_ascii_lowercase).unwrap_or_default();
    if let "http" | "https" = &scheme[..]
        && let Some(url) = Url::parse(text, None)
    {
        return Typed::Navigate(url);
    }
    if OTHERS.contains(&&scheme[..]) {
        return Typed::Refused(format!("this browser opens no {scheme}: address"));
    }
    match Url::parse(&format!("https://{text}"), None) {
        Some(mut url) if is_address(text, &url) => {
            if is_loopback(&url) {
                url.set_protocol("http");
            }
            Typed::Navigate(url)
        }
        _ => search(text),
    }
}

/// Whether a text without a scheme is an address, and not words: `url` is what it would be.
fn is_address(text: &str, url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    // A port or a password is in no words, and neither is a slash at the end.
    let front = text.split(['/', '?', '#']).next().unwrap_or_default();
    let (user, place) = front.rsplit_once('@').unwrap_or(("", front));
    let port = place.rsplit_once(':').map_or("", |(_, port)| port);
    let has_port = !port.is_empty() && port.bytes().all(|of| of.is_ascii_digit());
    if has_port || user.contains(':') || text.ends_with('/') {
        return true;
    }
    if !user.is_empty() {
        return false;
    }
    if ip(url).is_some() {
        // `1.2` is a number, though it is an address too.
        return place.starts_with('[') || place.split('.').count() == 4;
    }
    let last = host.trim_end_matches('.').rsplit('.').next();
    let is_own = last.is_some_and(|last| OWN.contains(&last)) && !host.ends_with('.');
    let registry =
        get_canonical_host_registry(host, ExcludeUnknownRegistries, ExcludePrivateRegistries);
    is_own || registry.is_some_and(|registry| !registry.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_told_from_words_as_in_chrome() {
        let addresses = [
            ("https://example.com/a?b#c", "https://example.com/a?b#c"),
            ("  http://example.com  ", "http://example.com/"),
            ("http:foo", "http://foo/"),
            ("example.com", "https://example.com/"),
            ("example.com.", "https://example.com./"),
            ("a.co.uk", "https://a.co.uk/"),
            ("github.io", "https://github.io/"),
            ("a_b.com", "https://a_b.com/"),
            ("foo.com?q", "https://foo.com/?q"),
            ("a.com/b c", "https://a.com/b%20c"),
            ("example.com:8443/x", "https://example.com:8443/x"),
            ("foo.test", "https://foo.test/"),
            ("foo.internal", "https://foo.internal/"),
            ("foo.zzz:8000", "https://foo.zzz:8000/"),
            ("foo.zzz/", "https://foo.zzz/"),
            ("foo:8000", "https://foo:8000/"),
            ("foo/", "https://foo/"),
            ("bread/butter/", "https://bread/butter/"),
            ("user@foo.com/", "https://user@foo.com/"),
            ("user:pw@foo.com", "https://user:pw@foo.com/"),
            (
                "localhost:8000/router.html",
                "http://localhost:8000/router.html",
            ),
            ("localhost", "http://localhost/"),
            ("127.0.0.1:9", "http://127.0.0.1:9/"),
            ("[::1]", "http://[::1]/"),
            ("1.2.3.4", "https://1.2.3.4/"),
            ("1.2/", "https://1.0.0.2/"),
        ];
        for (text, address) in addresses {
            match classify(text) {
                Typed::Navigate(url) => assert_eq!(url.as_str(), address, "{text:?}"),
                other => panic!("{text:?} is {other:?}"),
            }
        }
        let words = [
            ("bread", "bread"),
            ("how to  bake", "how+to++bake"),
            ("node.js", "node.js"),
            ("foo.zzz/a", "foo.zzz%2Fa"),
            ("foo.zzz?a", "foo.zzz%3Fa"),
            ("a.com b", "a.com+b"),
            ("user@foo.com", "user%40foo.com"),
            ("example.", "example."),
            ("co.uk", "co.uk"),
            ("com", "com"),
            ("1.2", "1.2"),
            ("3/4", "3%2F4"),
            ("c++ & d=%", "c%2B%2B+%26+d%3D%25"),
            ("?foo.com", "foo.com"),
            ("site:foo.com x", "site%3Afoo.com+x"),
        ];
        for (text, query) in words {
            match classify(text) {
                Typed::Search(words) => {
                    let there = Engine::all().next().expect("the first").looks_for(&words);
                    let wanted = format!("https://www.google.com/search?q={query}");
                    assert_eq!(there, wanted, "{text:?}");
                }
                other => panic!("{text:?} is {other:?}"),
            }
        }
    }

    #[test]
    fn what_this_browser_does_not_open_is_no_search() {
        for text in [
            "",
            "   ",
            "?",
            "javascript:alert(1)",
            "data:text/html,<p>",
            "file:///etc/passwd",
            "/etc/passwd",
            "C:\\Users",
            "about:blank",
            "mailto:a@b.test",
            "https://panel.invalid/#1-row2",
            "panel.invalid",
            "?history.invalid/x",
        ] {
            let typed = classify(text);
            assert!(matches!(typed, Typed::Refused(_)), "{text:?} is {typed:?}");
        }
    }

    #[test]
    fn a_person_names_an_engine_by_its_address() {
        let of = |address: &str| Engine::at(address).map(|of| (of.looks_for("a b&c"), of.name));
        let there = of(" https://find.test/x?a=1&q=%s ").expect("an engine");
        assert_eq!(there.0, "https://find.test/x?a=1&q=a+b%26c");
        assert_eq!(there.1, "find.test");
        assert!(of("http://localhost:8000/%s").is_some());
        for address in [
            "https://find.test/",
            "http://find.test/%s",
            "https://%s.test/",
            "https://find%s/",
            "https://a.invalid/%s",
            "file:///%s",
            "javascript:%s",
            "%s",
        ] {
            assert_eq!(of(address), None, "{address:?}");
        }
    }
}
