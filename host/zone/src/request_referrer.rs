//! The Origin and Referer of a request the zone sends as a document, derived from its record of that document
//! (its URL, its serialized origin and its referrer policy): Fetch §3.2 `Origin` header, Referrer Policy §8.3
//! Determine request's Referrer and §8.4 Strip url for use as a referrer, over Secure Contexts §3.2 Is url
//! potentially trustworthy?.

use url::Url;

use crate::egress_url::EgressUrl;

/// Referrer Policy §3 Referrer Policies; the empty string is the policy container's, substituted before §8.3, and its default is
/// the "default referrer policy".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ReferrerPolicy {
    NoReferrer,
    NoReferrerWhenDowngrade,
    SameOrigin,
    Origin,
    StrictOrigin,
    OriginWhenCrossOrigin,
    #[default]
    StrictOriginWhenCrossOrigin,
    UnsafeUrl,
}

const POLICIES: [(&str, ReferrerPolicy); 8] = [
    ("no-referrer", ReferrerPolicy::NoReferrer),
    (
        "no-referrer-when-downgrade",
        ReferrerPolicy::NoReferrerWhenDowngrade,
    ),
    ("same-origin", ReferrerPolicy::SameOrigin),
    ("origin", ReferrerPolicy::Origin),
    ("strict-origin", ReferrerPolicy::StrictOrigin),
    (
        "origin-when-cross-origin",
        ReferrerPolicy::OriginWhenCrossOrigin,
    ),
    (
        "strict-origin-when-cross-origin",
        ReferrerPolicy::StrictOriginWhenCrossOrigin,
    ),
    ("unsafe-url", ReferrerPolicy::UnsafeUrl),
];

impl ReferrerPolicy {
    /// The policy a token names, or None for none.
    pub fn named(token: &str) -> Option<ReferrerPolicy> {
        POLICIES.iter().find(|(t, _)| *t == token).map(|&(_, p)| p)
    }
}

/// §8.4: a local scheme (about, blob, data) has no referrer; otherwise URL §4.5's serialization without
/// credentials and fragment, and with `origin_only` also without path and query.
fn strip_for_referrer(href: &str, origin_only: bool) -> Option<String> {
    let u = Url::parse(href, None).unwrap_or_else(|| {
        panic!("a referrer source is not a URL; the zone's document record holds parsed URLs")
    });
    if matches!(u.scheme(), "about" | "blob" | "data") {
        return None;
    }
    let mut s = format!("{}:", u.scheme());
    if let Some(host) = u.host_str() {
        s.push_str("//");
        s.push_str(host);
        if let Some(port) = u.port() {
            s.push_str(&format!(":{port}"));
        }
    }
    if origin_only && !u.has_opaque_path() {
        s.push('/');
    } else {
        s.push_str(u.path());
        if let (false, Some(q)) = (origin_only, u.query()) {
            s.push('?');
            s.push_str(q);
        }
    }
    Some(s)
}

fn origin_of(href: &str) -> String {
    EgressUrl::read(href)
        .unwrap_or_else(|e| {
            panic!("a referrer computation was handed something that is not a URL ({e})")
        })
        .origin
}

/// Whether a serialized host is 127.d.d.d, the IPv4 loopback block, as dotted decimal.
fn loopback_v4(h: &str) -> bool {
    let Some(rest) = h.strip_prefix("127.") else {
        return false;
    };
    let groups: Vec<&str> = rest.split('.').collect();
    groups.len() == 3
        && groups
            .iter()
            .all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit()))
}

/// Secure Contexts §3.2, with §3.1 over the URL's origin; `chrome-extension:` is not a scheme this host loads.
pub fn url_potentially_trustworthy(url: &str) -> bool {
    if url == "about:blank" || url == "about:srcdoc" || url.starts_with("data:") {
        return true;
    }
    let u = EgressUrl::read(url).unwrap_or_else(|e| {
        panic!("a trustworthiness question was asked of something that is not a URL ({e})")
    });
    if u.origin == "null" {
        return false;
    }
    if url.starts_with("https:") || url.starts_with("wss:") || url.starts_with("file:") {
        return true;
    }
    let h = u.hostname.as_str();
    loopback_v4(h)
        || h == "[::1]"
        || h == "localhost"
        || h == "localhost."
        || (h.len() > 10 && h.ends_with(".localhost"))
        || (h.len() > 11 && h.ends_with(".localhost."))
}

/// §8.3 for a request whose client is a Window: `referrer` is "client" or an absolute URL, `client_url` the
/// document's URL, `current_url` the request's. Answers the Referer value, or None for no referrer.
pub fn request_referrer(
    referrer: &str,
    policy: ReferrerPolicy,
    client_url: &str,
    current_url: &str,
) -> Option<String> {
    let source = if referrer == "client" {
        if origin_of(client_url) == "null" {
            return None;
        }
        client_url
    } else {
        referrer
    };
    let mut url = strip_for_referrer(source, false)?;
    let origin = strip_for_referrer(source, true)
        .expect("a URL with a referrer has an origin-only referrer");
    if url.len() > 4096 {
        url = origin.clone();
    }
    let (ro, co) = (origin_of(&url), origin_of(current_url));
    let same_origin = ro == co && ro != "null";
    let downgrade = url_potentially_trustworthy(&url) && !url_potentially_trustworthy(current_url);
    use ReferrerPolicy::*;
    match policy {
        NoReferrer => None,
        Origin => Some(origin),
        UnsafeUrl => Some(url),
        StrictOrigin => (!downgrade).then_some(origin),
        StrictOriginWhenCrossOrigin => {
            if same_origin {
                Some(url)
            } else {
                (!downgrade).then_some(origin)
            }
        }
        SameOrigin => same_origin.then_some(url),
        OriginWhenCrossOrigin => Some(if same_origin { url } else { origin }),
        NoReferrerWhenDowngrade => (!downgrade).then_some(url),
    }
}

/// Fetch §3.2 for a request whose serialized origin is `origin` (already "null" for a tainted redirect): the
/// Origin value, or None where Fetch appends none. `mode` is the request's mode. `is_scripted`: `fetch()` or an XMLHttpRequest asks,
/// whose GET of the page's own origin has none; the standard says so of every request, and Chrome 159 sends it with what an element,
/// an import or a link asks in CORS mode.
pub fn request_origin_header(
    origin: &str,
    method: &str,
    mode: &str,
    url: &str,
    policy: ReferrerPolicy,
    is_scripted: bool,
) -> Option<String> {
    let same_origin = origin_of(url) == origin;
    if mode == "cors" && !(same_origin && is_scripted) {
        return Some(origin.to_owned());
    }
    if method == "GET" || method == "HEAD" {
        return None;
    }
    if mode == "cors" {
        return Some(origin.to_owned());
    }
    // Outside cors mode, the referrer policy decides whether the origin is sent as "null".
    use ReferrerPolicy::*;
    let null = match policy {
        NoReferrer => true,
        NoReferrerWhenDowngrade | StrictOrigin | StrictOriginWhenCrossOrigin => {
            origin.starts_with("https:") && !url.starts_with("https:")
        }
        SameOrigin => !same_origin,
        Origin | OriginWhenCrossOrigin | UnsafeUrl => false,
    };
    Some(if null {
        String::from("null")
    } else {
        origin.to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReferrerPolicy::*;

    const DOC: &str = "https://u:p@a.test/p/q?x=1#frag";

    /// Referrer Policy §8.3 Determine request's Referrer over §8.4 Strip url for use as a referrer: credentials
    /// and the fragment never cross, the origin-only form is the origin with an empty path, and each policy's
    /// same-origin, cross-origin and downgrade answers.
    #[test]
    fn referrer_by_policy() {
        let r = |p, to: &str| request_referrer("client", p, DOC, to);
        let full = Some("https://a.test/p/q?x=1".to_owned());
        let origin = Some("https://a.test/".to_owned());
        assert_eq!(r(UnsafeUrl, "http://b.test/"), full);
        assert_eq!(r(NoReferrer, "https://a.test/"), None);
        assert_eq!(r(Origin, "https://a.test/"), origin);
        assert_eq!(r(StrictOriginWhenCrossOrigin, "https://a.test/z"), full);
        assert_eq!(r(StrictOriginWhenCrossOrigin, "https://b.test/"), origin);
        assert_eq!(r(StrictOriginWhenCrossOrigin, "http://b.test/"), None);
        assert_eq!(r(StrictOrigin, "https://a.test/"), origin);
        assert_eq!(r(StrictOrigin, "http://a.test/"), None);
        assert_eq!(r(SameOrigin, "https://a.test/"), full);
        assert_eq!(r(SameOrigin, "https://b.test/"), None);
        assert_eq!(r(OriginWhenCrossOrigin, "http://b.test/"), origin);
        assert_eq!(r(NoReferrerWhenDowngrade, "https://b.test/"), full);
        assert_eq!(r(NoReferrerWhenDowngrade, "http://b.test/"), None);
        // A client whose origin is opaque sends no referrer.
        assert_eq!(
            request_referrer("client", UnsafeUrl, "data:text/html,x", "https://a.test/"),
            None
        );
        // A loopback address is potentially trustworthy, so it is no downgrade.
        assert_eq!(r(StrictOrigin, "http://127.0.0.1/"), origin);
    }

    /// Fetch §3.2 Origin header: a cross-origin cors request and any cors non-GET send the origin; a GET or HEAD
    /// otherwise sends none; outside cors the policy decides whether it is "null".
    #[test]
    fn origin_header() {
        let o = |m, mode, url, p| request_origin_header("https://a.test", m, mode, url, p, true);
        let a = Some("https://a.test".to_owned());
        let null = Some("null".to_owned());
        assert_eq!(o("GET", "cors", "https://b.test/", NoReferrer), a);
        assert_eq!(o("GET", "cors", "https://a.test/", NoReferrer), None);
        assert_eq!(o("GET", "no-cors", "https://b.test/", UnsafeUrl), None);
        // What an element asks of the page's own origin: `<script crossorigin>`, a module, a font, and a script without the attribute.
        let element = |mode| {
            let to = "https://a.test/";
            request_origin_header("https://a.test", "GET", mode, to, NoReferrer, false)
        };
        assert_eq!((element("cors"), element("no-cors")), (a.clone(), None));
        assert_eq!(o("POST", "cors", "https://a.test/", NoReferrer), a);
        assert_eq!(o("POST", "no-cors", "https://b.test/", NoReferrer), null);
        assert_eq!(
            o(
                "POST",
                "no-cors",
                "http://b.test/",
                StrictOriginWhenCrossOrigin
            ),
            null
        );
        assert_eq!(
            o(
                "POST",
                "no-cors",
                "https://b.test/",
                StrictOriginWhenCrossOrigin
            ),
            a
        );
        assert_eq!(o("POST", "navigate", "https://b.test/", SameOrigin), null);
        assert_eq!(o("POST", "navigate", "https://a.test/", SameOrigin), a);
    }
}
