//! The facts the egress decision reads off a request's address: its origin's serialization, its host, and
//! whether authority rides in it.

use url::{Origin, Url, form};

pub struct EgressUrl {
    /// HTML §7.1.1 Origins' serialization of URL §4.7 Origin's origin; "null" when opaque.
    pub origin: String,
    /// URL §3.6 host serializing of the host; "" when the host is null.
    pub hostname: String,
    /// The authority marker found, if any.
    pub authority: Option<&'static str>,
}

/// A text that is no address: the parser has no kinds of failure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoAddress;

impl std::fmt::Display for NoAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("it is no address")
    }
}

/// URL §4.7 Origin, serialized per HTML §7.1.1 Origins. The "blob" arm has no blob URL entry here, since this zone holds no blob URL
/// store, so it is the origin of the URL its path serializes to when that is http(s), and opaque otherwise. A file's origin, which
/// the standard leaves open, is opaque here too.
pub fn origin_serialization(u: &Url) -> String {
    let origin = u.origin();
    match &origin {
        Origin::Tuple { scheme, .. }
            if u.scheme() != "blob" || matches!(&scheme[..], "http" | "https") =>
        {
            origin.to_string()
        }
        _ => "null".to_owned(),
    }
}

/// URL-carried authority, matched in the deny direction only: a hit is a fact and a miss reads `unknown`. The
/// names are what authorize a stranger without a session (presigned object-store signatures, reset and invite
/// tokens, signed webhooks); `key` and `api_key` are the application's authority, not the person's.
const AUTHORITY_PARAMS: [&str; 11] = [
    "x-amz-signature",
    "x-goog-signature",
    "x-ms-signature",
    "sig",
    "signature",
    "hmac",
    "token",
    "access_token",
    "auth_token",
    "reset_token",
    "invite_token",
];

fn authority_marker(u: &Url) -> Option<&'static str> {
    let query = u.query().filter(|q| !q.is_empty());
    if query.is_some() {
        // URL §5.1 application/x-www-form-urlencoded parsing, as URLSearchParams runs it over the query; a name
        // is lowercased as ECMAScript's String.prototype.toLowerCase does (Unicode default case conversion).
        for (name, _) in query.into_iter().flat_map(form::parsed) {
            let lower = name.to_lowercase();
            if let Some(&hit) = AUTHORITY_PARAMS.iter().find(|&&p| p == lower) {
                return Some(hit);
            }
        }
    }
    // A JWS compact serialization in the path or query (RFC 7515 §3.1): its first component is base64url of a
    // JSON object whose first member name begins with a letter, which encodes as `eyJ`.
    let jws = u.path().contains("eyJ") || query.is_some_and(|q| q.contains("eyJ"));
    jws.then_some("jws")
}

impl EgressUrl {
    /// Parses `href` as an absolute URL.
    pub fn read(href: &str) -> Result<EgressUrl, NoAddress> {
        let u = Url::parse(href, None).ok_or(NoAddress)?;
        Ok(EgressUrl {
            origin: origin_serialization(&u),
            hostname: u.host_str().unwrap_or("").to_owned(),
            authority: authority_marker(&u),
        })
    }
}

/// Whether `origin` is the serialization of an http(s) origin, answering the reason it is not or None:
/// "not-an-origin" where it does not re-serialize to itself, "not-http" for another scheme.
pub fn widenable(origin: &str) -> Option<&'static str> {
    if !origin.contains("://") {
        return Some("not-an-origin");
    }
    match EgressUrl::read(origin) {
        Ok(u) if u.origin == origin => {}
        _ => return Some("not-an-origin"),
    }
    if origin.starts_with("http://") || origin.starts_with("https://") {
        None
    } else {
        Some("not-http")
    }
}
