//! What the person's typed address-bar text names, as the zone reads it before acting: the text is input the
//! chrome process relayed, so it is parsed here with rust-url (URL §4.4 the basic URL parser). Chrome's
//! omnibox classifies typed text as an address or a search; this host keeps the address half of that
//! classification and has no search provider, so text that names no address is refused.
//!
//! The rules, which are the zone's own minimal statement of the omnibox's (components/omnibox's
//! AutocompleteInput): surrounding whitespace is trimmed; an absolute http or https URL is that URL; any other
//! scheme is refused, since a typed navigation here loads only network documents; text without a scheme is a
//! host with an optional port and path when its host has a dot, is `localhost`, or is an IP literal, and it is
//! loaded over https, except loopback, which is loaded over http as Chrome's HTTPS-Upgrades exempt it.

use url::{Host, Url};

/// The zone's reading of one typed text.
#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    Navigate(Url),
    Refused(String),
}

/// The schemes a typed navigation may load.
fn network(u: &Url) -> bool {
    matches!(u.scheme(), "http" | "https")
}

/// Whether `text` names an address before any scheme is given to it: its host has a dot, is `localhost`, or
/// is an IP literal.
fn host_like(u: &Url) -> bool {
    match u.host() {
        Some(Host::Domain(d)) => d == "localhost" || (d.contains('.') && !d.ends_with('.')),
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => true,
        None => false,
    }
}

fn loopback(u: &Url) -> bool {
    match u.host() {
        Some(Host::Domain(d)) => d == "localhost",
        Some(Host::Ipv4(a)) => a.is_loopback(),
        Some(Host::Ipv6(a)) => a.is_loopback(),
        None => false,
    }
}

pub fn classify(text: &str) -> Typed {
    let t = text.trim_matches(|c: char| c.is_ascii_whitespace());
    if t.is_empty() {
        return Typed::Refused("nothing was typed".to_owned());
    }
    if t.chars().any(char::is_whitespace) {
        return Typed::Refused(
            "the text names no address, and this host has no search provider".to_owned(),
        );
    }
    // A scheme is the text's own only when it is followed by `//` or the URL it makes has no host to read
    // the text's start as instead (`localhost:8080` parses with the scheme `localhost`).
    if let Ok(u) = Url::parse(t) {
        let schemed = t[u.scheme().len()..].starts_with("://") || !t.contains('.');
        if network(&u) {
            return Typed::Navigate(u);
        }
        if schemed && !u.scheme().contains('.') && !after_colon_is_port(t, u.scheme()) {
            return Typed::Refused(format!(
                "a typed navigation loads only http and https addresses, not {}:",
                u.scheme()
            ));
        }
    }
    match Url::parse(&format!("https://{t}")) {
        Ok(mut u) if host_like(&u) => {
            if loopback(&u) {
                u.set_scheme("http")
                    .expect("http and https are both special schemes");
            }
            Typed::Navigate(u)
        }
        _ => Typed::Refused(
            "the text names no address, and this host has no search provider".to_owned(),
        ),
    }
}

/// Whether what follows `scheme:` at the start of `t` is a port (`localhost:3000/x`).
fn after_colon_is_port(t: &str, scheme: &str) -> bool {
    let rest = &t[scheme.len() + 1..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && matches!(rest.as_bytes().get(digits), None | Some(b'/' | b'?' | b'#'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nav(text: &str) -> String {
        match classify(text) {
            Typed::Navigate(u) => u.to_string(),
            Typed::Refused(why) => panic!("{text:?} was refused: {why}"),
        }
    }

    fn refused(text: &str) -> bool {
        matches!(classify(text), Typed::Refused(_))
    }

    #[test]
    fn addresses_are_read_as_the_omnibox_reads_them() {
        assert_eq!(
            nav("https://example.com/a?b#c"),
            "https://example.com/a?b#c"
        );
        assert_eq!(nav("  http://example.com  "), "http://example.com/");
        assert_eq!(nav("example.com"), "https://example.com/");
        assert_eq!(nav("example.com/path?q=1"), "https://example.com/path?q=1");
        assert_eq!(nav("example.com:8443/x"), "https://example.com:8443/x");
        assert_eq!(
            nav("localhost:8000/router.html"),
            "http://localhost:8000/router.html"
        );
        assert_eq!(nav("127.0.0.1:9"), "http://127.0.0.1:9/");
        assert_eq!(nav("[::1]"), "http://[::1]/");
        assert_eq!(nav("93.184.215.14"), "https://93.184.215.14/");
    }

    #[test]
    fn what_names_no_network_address_is_refused() {
        for t in [
            "",
            "   ",
            "javascript:alert(1)",
            "data:text/html,<p>",
            "file:///etc/passwd",
            "about:blank",
            "chrome://settings",
            "how to bake bread",
            "bread",
            "example.",
        ] {
            assert!(refused(t), "{t:?} was not refused");
        }
    }
}
