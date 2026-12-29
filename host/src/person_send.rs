//! The person's send from the solver panel: one request the zone composes from a form's fields and the document it is to
//! speak as, which is the zone's own record of a document the record was seen in. Nothing an engine stated decides whom it
//! speaks as: an instance's row names no document, and a header only the user agent sets is refused in a field.

use apiclient_messages::Credentials;
use apiclient_messages::visit::NavigationType;
use std::sync::Arc;
use std::time::Instant;

use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{Actor, Asker, Body, Bytes, Driven, Pinned, Reach};
use fetch_metadata::{Destination, Mode};

use crate::fetch::{DocumentRecord, FetchRequest, ZoneFetch, serialized_origin};
use crate::send_form::Filled;
use crate::site::Site;
use request_headers::forbidden_request_header;

/// A document a send can speak as: the zone's record of it, and its top-level traversable's site, which keys the cookies'
/// and the connections' partition.
#[derive(Clone, Debug)]
pub struct Speaker {
    pub record: DocumentRecord,
    pub top_level_site: Site,
    /// Which navigable's it is, in the reader's words.
    pub place: String,
}

/// `url` without its fragment, which no request states (Referrer Policy §8.4 Strip url for use as a referrer).
pub fn stripped(url: &str) -> &str {
    url.split('#').next().unwrap_or_default()
}

impl Speaker {
    /// Whether two documents make one request the same and read the same.
    pub fn same(&self, other: &Speaker) -> bool {
        stripped(self.record.url()) == stripped(other.record.url())
            && self.place == other.place
            && self.record.origin() == other.record.origin()
            && self.top_level_site == other.top_level_site
    }
}

/// What the browser has beside what the page states in a request of a document, as the zone would send it for the person now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adds {
    /// The document's address and its origin.
    pub page: String,
    pub page_origin: String,
    /// The headers by these names, where the request has one.
    pub origin: Option<String>,
    pub referer: Option<String>,
    /// Whether it goes with cookies, and the names of those that there are for it.
    pub is_credentialed: bool,
    pub cookies: Vec<String>,
}

/// See `Adds`. None where nobody could send such a request.
pub fn adds(
    zone: &mut ZoneFetch,
    s: &Speaker,
    (method, address): (&str, &str),
    is_credentialed: bool,
) -> Option<Adds> {
    let stated = Filled {
        method: method.to_owned(),
        address: address.to_owned(),
        headers: Vec::new(),
        body: None,
    };
    let request = request(&stated, s, is_credentialed).ok()?;
    let sent = zone.preview(request, s.top_level_site.clone()).ok()?;
    let mut headers = sent.headers();
    let mut take = |of: &str| {
        let at = headers
            .iter()
            .position(|(name, _)| name.eq_ignore_ascii_case(of))?;
        Some(headers.swap_remove(at).1)
    };
    Some(Adds {
        page: stripped(s.record.url()).to_owned(),
        page_origin: serialized_origin(s.record.origin()),
        origin: take("origin"),
        referer: take("referer"),
        is_credentialed,
        cookies: sent.cookies,
    })
}

/// The request `f` states, spoken by `s`, with the cookies the store answers it where `cookies`. Err says which part no
/// send can carry.
pub fn request(f: &Filled, s: &Speaker, cookies: bool) -> Result<FetchRequest, String> {
    let token = |n: &str| {
        !n.is_empty()
            && n.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
    };
    // Fetch §2.2.1 Methods: a method is a token, and CONNECT, TRACE and TRACK are forbidden.
    if !token(&f.method)
        || ["CONNECT", "TRACE", "TRACK"]
            .iter()
            .any(|m| f.method.eq_ignore_ascii_case(m))
    {
        return Err(format!("`{}` is no method a page can send", f.method));
    }
    let mut page_headers = Vec::new();
    for (name, value) in &f.headers {
        let value = value.trim_matches([' ', '\t', '\r', '\n']);
        if !token(name) || value.contains(['\0', '\r', '\n']) {
            return Err(format!("`{name}` and its value are no header"));
        }
        if forbidden_request_header(name.as_bytes(), value.as_bytes()) {
            return Err(format!("the browser sets `{name}`, not the page"));
        }
        // Fetch §2.2.2: a value is bytes, each code point of the text one of them.
        let bytes: Option<Vec<u8>> = value.chars().map(|c| u8::try_from(c).ok()).collect();
        let bytes =
            bytes.ok_or_else(|| format!("`{name}` holds a character a header cannot carry"))?;
        page_headers.push((name.clone().into_bytes(), bytes, Bytes::Concrete));
    }
    if f.body.is_some() && matches!(f.method.as_str(), "GET" | "HEAD") {
        return Err(format!("a {} request has no body", f.method));
    }
    Ok(FetchRequest {
        is_upgradeable: false,
        asks_for_form: false,
        method: f.method.clone(),
        url: f.address.clone(),
        destination: Destination::None,
        mode: Mode::Cors,
        credentials: if cookies {
            Credentials::Include
        } else {
            Credentials::Omit
        },
        referrer: Some(s.record.url().to_owned()),
        referrer_policy: s.record.referrer_policy,
        page_headers,
        body_class: if f.body.is_some() {
            Body::Concrete
        } else {
            Body::None
        },
        body: f.body.clone(),
        provenance: Reach::Derived,
        pinned: Pinned::Unpinned,
        driven: Driven::Undriven,
        address: Bytes::Concrete,
        actor: Actor::Tool,
        use_cors_preflight: false,
        integrity: String::new(),
        cache_mode: CacheMode::Default,
        streams: false,
        last_event_id: None,
        not_before: Instant::now(),
        is_behind: false,
        client: Some(s.record.clone()),
        user_activation: false,
        asker: Asker::PersonSend,
        // A redirect's target is another request, which the person has not been shown.
        asks_redirects: true,
        is_prefetch: false,
        guards: Arc::new([]),
        way: Default::default(),
        travels: None,
        around: Arc::new([]),
        is_attack: false,
        keepalive: false,
        by_worker: None,
        how: NavigationType::Navigates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_place::DocumentPlace;
    use apiclient_zone::egress_policy::DocRecord;
    use apiclient_zone::request_referrer::ReferrerPolicy;
    use csp::sandbox::Flags;

    pub fn speaker(url: &str, site: &str) -> Speaker {
        let u = url::Url::parse(url, None).expect("a URL");
        Speaker {
            record: DocumentRecord {
                name: "d1".to_owned(),
                place: DocumentPlace::new(url.to_owned(), crate::fetch::origin_of_url(&u)),
                referrer_policy: ReferrerPolicy::default(),
                record: DocRecord {
                    reach: Reach::Observed,
                    driven: false,
                    pinned: false,
                },
                is_worker: false,
                is_cross_site: false,
                is_without_same_site: false,
                sandbox: Flags::NONE,
                embedder: crate::embedder_policy::Policy::UnsafeNone,
                is_secure: true,
                prohibits_mixed: false,
                permissions: Arc::default(),
            },
            top_level_site: Site::of_url(&url::Url::parse(site, None).expect("a URL")),
            place: "the page".to_owned(),
        }
    }

    fn filled(headers: &[(&str, &str)]) -> Filled {
        Filled {
            method: "POST".to_owned(),
            address: "https://api.test/x".to_owned(),
            headers: headers
                .iter()
                .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
                .collect(),
            body: Some(b"{}".to_vec()),
        }
    }

    /// Whom a send speaks as is the zone's record alone: a field that states an origin, a referrer, a cookie or Fetch
    /// Metadata, which a page chose the text of, is refused and changes nothing.
    #[test]
    fn a_field_speaks_as_nobody() {
        let s = speaker("https://app.test/a", "https://app.test");
        for (name, value) in [
            ("Origin", "https://bank.test"),
            ("referer", "https://bank.test/"),
            ("COOKIE", "session=1"),
            ("Sec-Fetch-Site", "same-origin"),
            ("Host", "bank.test"),
            ("X-A", "1\r\nOrigin: https://bank.test"),
            ("X-A\r\nOrigin", "https://bank.test"),
        ] {
            assert!(
                request(&filled(&[(name, value)]), &s, true).is_err(),
                "{name}"
            );
        }
        let r = request(&filled(&[("X-Key", "k")]), &s, false).expect("a request");
        assert_eq!(r.credentials, Credentials::Omit);
        assert_eq!(r.referrer.as_deref(), Some("https://app.test/a"));
        assert_eq!(r.asker, Asker::PersonSend);
        assert!(r.asks_redirects, "one send is one request");
        assert_eq!(
            *r.client.expect("a document").origin(),
            crate::fetch::origin_of_url(
                &url::Url::parse("https://app.test/", None).expect("a URL")
            )
        );
    }
}
