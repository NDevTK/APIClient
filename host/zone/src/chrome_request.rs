//! The header list the followed Chromium puts on the wire for one request, in its order: the user agent's own
//! fields (Fetch §4.1 Main fetch's `Accept` and `Accept-Language`, User-Agent Client Hints, `Upgrade-Insecure-
//! Requests`) around the fields the zone computed (Fetch Metadata, `Origin`, `Referer`,
//! `Cookie`) and the page's own, each name spelled as Chromium's request holds it (HTTP/2 lowercases them).
//! Measured from Chrome for Testing 155.0.8059.84 on Linux with every feature at its default
//! (--disable-field-trial-config): values and orders over HTTP/2 (testing/fetch_metadata_site.mjs through
//! testing/wire_capture.mjs --site), and spellings over cleartext HTTP/1.1 (testing/wire_h1_native.mjs's page).
//!
//! Named residual. Not covered: the position of a page's own fields among the client hints, which Chromium
//! takes from a hash map's iteration (`content-type` and `x-a` stood between `sec-ch-ua` and `sec-ch-ua-mobile`);
//! priorities other than each destination's measured default (an async script, an in-viewport image, a
//! beacon); a navigation with a body; a shared or service worker's list; `Origin` on a redirected request whose
//! destination is not empty. Next diff: those rows measured and stated here. Their absence shows as Chrome's
//! capture differing from the zone's composition on one of those requests.

use apiclient_net_stack::base::request_priority::RequestPriority;
use fetch_metadata::Destination;

use crate::followed_chromium;
use crate::request_referrer::url_potentially_trustworthy;

const ACCEPT_LANGUAGE: &str = "en-US,en;q=0.9";
/// The languages of it as `navigator.languages` has them.
///
/// Residual: they are one browser's and not the person's. The next diff reads the system's languages, as Chrome does at its first
/// start, and makes both of them. Absence shows as an English page on a machine that is set to another language.
pub const LANGUAGES: [&str; 2] = ["en-US", "en"];
/// The content codings the network process decodes.
pub const ACCEPT_ENCODING: &str = "gzip, deflate, br, zstd";
const ACCEPT_DOCUMENT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,\
                               image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7";

/// Fetch §4.1 Main fetch's `Accept` value for a destination: Chrome's where measured (document, frame, iframe,
/// image, style; `*/*` for script, font and the empty destination), the standard's switch otherwise.
fn accept(destination: Destination) -> &'static str {
    match destination {
        Destination::Document | Destination::Frame | Destination::IFrame => ACCEPT_DOCUMENT,
        Destination::Image => {
            "image/jxl,image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8"
        }
        Destination::Style => "text/css,*/*;q=0.1",
        Destination::Json => "application/json,*/*;q=0.5",
        Destination::Text => "text/plain,*/*;q=0.5",
        _ => "*/*",
    }
}

/// The net::RequestPriority and incremental flag Blink gives a request of `destination` at its default priority,
/// from which the network process derives the RFC 9218 `priority` field and the HTTP/2 stream weight; the
/// measured pairs are in the test below.
fn priority(destination: Destination) -> (RequestPriority, bool) {
    match destination {
        Destination::Document | Destination::Frame | Destination::IFrame => {
            (RequestPriority::Highest, true)
        }
        Destination::Style => (RequestPriority::Highest, false),
        Destination::Script | Destination::Font => (RequestPriority::Medium, false),
        Destination::Image => (RequestPriority::Low, true),
        Destination::Worker => (RequestPriority::Idle, true),
        Destination::Audio | Destination::Video => (RequestPriority::Lowest, true),
        _ => (RequestPriority::Medium, true),
    }
}

/// The `Accept` of a prefetch, which may name a document or a file: Chrome 159's for a link without and with `crossorigin`.
fn accept_of_prefetch(is_cors: bool) -> &'static str {
    if is_cors {
        "application/signed-exchange;v=b3;q=0.7,*/*;q=0.8"
    } else {
        ACCEPT_DOCUMENT
    }
}

/// `VeryLow` in Blink, and `u=4, i` on the wire.
const PREFETCH_PRIORITY: (RequestPriority, bool) = (RequestPriority::Idle, true);

/// What one request's list is composed from. Every field the zone computed is already its final value;
/// `page_headers` are the page's own, none of them a forbidden request-header.
pub struct Composition<'a> {
    pub url: &'a str,
    pub destination: Destination,
    /// Its initiator is "prefetch" (Fetch §2.2.5 Requests).
    pub is_prefetch: bool,
    /// Its mode is "navigate" and its destination empty: HTML §4.6.6 "download the hyperlink", within an origin.
    pub is_file: bool,
    /// The navigation that a service worker was asked for and asks for itself: its `Accept` is among the page's headers.
    pub is_passed: bool,
    /// Of a worker other than the script that it begins with: Chrome 159.0.8154.112 has no client hints on it.
    pub is_workers: bool,
    /// A navigation request (Fetch §2.2.5 Requests: its destination is document, embed, frame, iframe or
    /// object).
    pub navigation: bool,
    pub page_headers: &'a [(Vec<u8>, Vec<u8>)],
    pub body_length: Option<usize>,
    pub origin: Option<&'a str>,
    /// Whether this request follows a redirect (Fetch §4.4 HTTP-redirect fetch's recursive main fetch), whose
    /// `Origin` Chrome sets anew after the Fetch Metadata fields where the destination is empty.
    pub redirected: bool,
    /// Fetch Metadata's fields by their names, as fetch_metadata::metadata_fields answers them.
    pub fetch_metadata: &'a [(&'static str, String)],
    pub referer: Option<&'a str>,
    pub cookie: Option<&'a [u8]>,
    /// The HTTP cache's validators (`If-None-Match`, `If-Modified-Since`), which net::HttpCache::Transaction
    /// appends to the request's fields after `Cookie`.
    pub validators: &'a [(Vec<u8>, Vec<u8>)],
    pub cache_mode: CacheMode,
    /// Of an EventSource alone: HTML §9.2.4 The `Last-Event-ID` header, whose value is empty where there is none.
    pub last_event_id: Option<&'a [u8]>,
}

/// Fetch §2.2.5's cache mode. The followed Chromium's reload validates ("no-cache"), and its reload bypassing the cache, which a Shift- or
/// Control-click on the reload button asks, does not read it ("reload").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheMode {
    Default,
    NoStore,
    Reload,
    NoCache,
    ForceCache,
    OnlyIfCached,
}

impl CacheMode {
    /// Fetch §4.6 HTTP-network-or-cache fetch's fields of the mode, which Chrome 159.0.8154.112 sends ahead of all but the body's length, a
    /// preflight's too.
    fn fields(self) -> &'static [(&'static str, &'static [u8])] {
        match self {
            CacheMode::Default | CacheMode::ForceCache | CacheMode::OnlyIfCached => &[],
            CacheMode::NoCache => &[("Cache-Control", b"max-age=0")],
            CacheMode::NoStore | CacheMode::Reload => {
                &[("Pragma", b"no-cache"), ("Cache-Control", b"no-cache")]
            }
        }
    }
}

pub struct Composed {
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub priority: RequestPriority,
    pub priority_incremental: bool,
}

/// What Chrome sends reports as (Reporting API §3.5.2 "Attempt to deliver reports to endpoint"), which a browser makes no other request of.
const REPORTS: &[u8] = b"application/reports+json";

/// The list of a request of net::ReportingUploader, which the network stack makes and not Blink: no hints, no `Accept` and no Fetch Metadata.
/// Measured, Chrome 159.0.8154.112 (testing/wire_reports_native.mjs); the priority is that of its source.
fn compose_reports(own: &[(&str, &[u8])], cookie: Option<&[u8]>) -> Composed {
    let agent = &followed_chromium::this_os().user_agent;
    let behind = [
        ("User-Agent", agent.as_bytes()),
        ("Accept-Encoding", ACCEPT_ENCODING.as_bytes()),
        ("Accept-Language", ACCEPT_LANGUAGE.as_bytes()),
    ];
    let cookie = cookie.map(|cookie| ("Cookie", cookie));
    let all = own.iter().copied().chain(behind).chain(cookie);
    let (priority, priority_incremental) = (RequestPriority::Idle, true);
    Composed {
        headers: all.map(|(n, v)| (n.into(), v.into())).collect(),
        priority,
        priority_incremental,
    }
}

pub fn compose(c: &Composition<'_>) -> Composed {
    if c.destination == Destination::Report
        && let [(name, value)] = c.page_headers
        && name.eq_ignore_ascii_case(b"content-type")
        && value == REPORTS
    {
        let length = c.body_length.expect("a report has a body").to_string();
        let origin = c.origin.expect("reports go by CORS");
        let own: [(&str, &[u8]); 3] = [
            ("Content-Length", length.as_bytes()),
            ("Content-Type", REPORTS),
            ("Origin", origin.as_bytes()),
        ];
        return compose_reports(&own, c.cookie);
    }
    let id = followed_chromium::this_os();
    let mut out: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut put = |n: &str, v: &[u8]| out.push((n.as_bytes().to_vec(), v.to_vec()));
    let page_has = |n: &str| {
        c.page_headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case(n.as_bytes()))
    };
    let metadata = |n: &str| {
        c.fetch_metadata
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(n))
            .map(|(_, v)| v.as_bytes())
    };
    // A redirected fetch's `Origin` follows its Fetch Metadata fields.
    let origin_after_metadata =
        !(c.navigation || c.is_passed) && (c.destination == Destination::None) && c.redirected;
    // User-Agent Client Hints are sent over a secure transport only.
    let is_workers = c.is_workers || c.destination == Destination::Worker;
    let hints = url_potentially_trustworthy(c.url) && !is_workers;
    let (accept, (priority, priority_incremental)) = if c.is_prefetch {
        (accept_of_prefetch(c.origin.is_some()), PREFETCH_PRIORITY)
    } else {
        (accept(c.destination), priority(c.destination))
    };
    let modes = c.cache_mode.fields();
    let is_modes = |n: &[u8]| {
        modes
            .iter()
            .any(|(of, _)| n.eq_ignore_ascii_case(of.as_bytes()))
    };
    // A field of the mode that the page has set has the page's value.
    let mode = |put: &mut dyn FnMut(&str, &[u8])| {
        for (n, v) in modes {
            let mut own = c.page_headers.iter();
            let own = own.find(|(of, _)| of.eq_ignore_ascii_case(n.as_bytes()));
            put(n, own.map_or(*v, |(_, v)| v));
        }
    };
    let page = |put: &mut dyn FnMut(&str, &[u8])| {
        for (n, v) in c.page_headers.iter().filter(|(n, _)| !is_modes(n)) {
            put(&String::from_utf8_lossy(n), v);
        }
    };
    if c.navigation {
        mode(&mut put);
        if hints {
            put("sec-ch-ua", id.sec_ch_ua.as_bytes());
            put("sec-ch-ua-mobile", id.sec_ch_ua_mobile.as_bytes());
            put("sec-ch-ua-platform", id.sec_ch_ua_platform.as_bytes());
        }
        put("Upgrade-Insecure-Requests", b"1");
        put("User-Agent", id.user_agent.as_bytes());
        if let Some(o) = c.origin {
            put("Origin", o.as_bytes());
        }
        page(&mut put);
        if !page_has("accept") {
            put("Accept", accept.as_bytes());
        }
    } else if c.is_passed {
        if let Some(n) = c.body_length {
            put("Content-Length", n.to_string().as_bytes());
        }
        mode(&mut put);
        if let Some(o) = c.origin {
            put("Origin", o.as_bytes());
        }
        if hints {
            put("sec-ch-ua-platform", id.sec_ch_ua_platform.as_bytes());
        }
        // Chrome 159.0.8154.112 has them as they lie in its table, which has another size behind so many.
        let own = [
            ("User-Agent", Some(id.user_agent.as_bytes())),
            ("Accept", None),
            ("Content-Type", None),
        ];
        let hinted = [
            ("sec-ch-ua", hints.then_some(id.sec_ch_ua.as_bytes())),
            ("Upgrade-Insecure-Requests", None),
            (
                "sec-ch-ua-mobile",
                hints.then_some(id.sec_ch_ua_mobile.as_bytes()),
            ),
        ];
        let all = match c.body_length.is_none() {
            true => own.into_iter().chain(hinted),
            false => hinted.into_iter().chain(own),
        };
        for (n, v) in all {
            let mut its = c.page_headers.iter();
            let its = its.find(|(of, _)| of.eq_ignore_ascii_case(n.as_bytes()));
            if let Some(v) = v.or(its.map(|(_, v)| &v[..])) {
                put(n, v);
            }
        }
        let is_rest = |of: &[u8]| {
            let named = ["accept", "content-type", "upgrade-insecure-requests"];
            !named.iter().any(|n| of.eq_ignore_ascii_case(n.as_bytes())) && !is_modes(of)
        };
        for (n, v) in c.page_headers.iter().filter(|(n, _)| is_rest(n)) {
            put(&String::from_utf8_lossy(n), v);
        }
    } else if c.is_file {
        // Measured, Chrome 159.0.8154.112: no hints, no `Accept`, and the user agent behind the Referer.
        page(&mut put);
    } else if c.destination == Destination::Worker && c.origin.is_none() {
        // The script that a dedicated worker begins with, whose mode is "same-origin": its user agent follows its Referer.
        page(&mut put);
        if !page_has("accept") {
            put("Accept", accept.as_bytes());
        }
    } else {
        if let Some(n) = c.body_length {
            put("Content-Length", n.to_string().as_bytes());
        }
        mode(&mut put);
        let fetch = (c.destination == Destination::None) && !c.is_prefetch;
        if let (Some(o), false) = (c.origin, fetch || is_workers) {
            put("Origin", o.as_bytes());
        }
        if hints {
            put("sec-ch-ua-platform", id.sec_ch_ua_platform.as_bytes());
        }
        put("User-Agent", id.user_agent.as_bytes());
        if let (Some(o), true, false) = (c.origin, is_workers, fetch) {
            put("Origin", o.as_bytes());
        }
        if c.last_event_id.is_some() {
            put("Accept", b"text/event-stream");
        }
        if hints {
            put("sec-ch-ua", id.sec_ch_ua.as_bytes());
        }
        if c.is_prefetch {
            put("Sec-Purpose", b"prefetch");
        }
        page(&mut put);
        if hints {
            put("sec-ch-ua-mobile", id.sec_ch_ua_mobile.as_bytes());
        }
        if let Some(last_event_id) = c.last_event_id {
            if !last_event_id.is_empty() {
                put("Last-Event-ID", last_event_id);
            }
        } else if !page_has("accept") {
            put("Accept", accept.as_bytes());
        }
        if let (Some(o), true) = (c.origin, fetch && !origin_after_metadata) {
            put("Origin", o.as_bytes());
        }
    }
    for n in [
        "Sec-Fetch-Site",
        "Sec-Fetch-Mode",
        "Sec-Fetch-User",
        "Sec-Fetch-Dest",
        "Sec-Fetch-Storage-Access",
    ] {
        if let Some(v) = metadata(n) {
            put(n, v);
        }
    }
    if let (Some(o), true) = (c.origin, origin_after_metadata) {
        put("Origin", o.as_bytes());
    }
    if let Some(r) = c.referer {
        put("Referer", r.as_bytes());
    }
    if c.destination == Destination::Worker || c.is_file {
        put("User-Agent", id.user_agent.as_bytes());
    }
    // net::URLRequestHttpJob::Start adds `Referer`, then AddExtraHeaders adds `Accept-Encoding` and the
    // `Accept-Language` a request does not already carry, then AddCookieHeaderAndStart adds `Cookie`.
    // HTML §4.8.11.5's resource fetch algorithm asks for a file from its first byte on, which a coding would hide.
    let is_media = matches!(c.destination, Destination::Audio | Destination::Video);
    let coding = if is_media {
        "identity"
    } else {
        ACCEPT_ENCODING
    };
    put("Accept-Encoding", coding.as_bytes());
    if !page_has("accept-language") {
        put("Accept-Language", ACCEPT_LANGUAGE.as_bytes());
    }
    if let Some(k) = c.cookie {
        put("Cookie", k);
    }
    if is_media {
        put("Range", b"bytes=0-");
    }
    for (n, v) in c.validators {
        put(&String::from_utf8_lossy(n), v);
    }
    Composed {
        headers: out,
        priority,
        priority_incremental,
    }
}

/// What a WebSocket's opening handshake (WebSockets Standard §3.1 "establish a WebSocket connection") is composed from.
pub struct WebSocketComposition<'a> {
    pub origin: &'a str,
    pub cookie: Option<&'a [u8]>,
    /// The page's `Sec-WebSocket-Protocol`.
    pub protocols: Option<&'a [u8]>,
}

/// The handshake's list in the order that Chrome 159.0.8154.112 sends it over HTTP/1.1, but for the fields that are of the connection:
/// `Host` and `Connection` before them, and the key and the extensions around the subprotocols behind them.
pub fn compose_websocket(c: &WebSocketComposition<'_>) -> Vec<(Vec<u8>, Vec<u8>)> {
    let id = followed_chromium::this_os();
    let fields: [(&str, &[u8]); 8] = [
        ("Pragma", b"no-cache"),
        ("Cache-Control", b"no-cache"),
        ("User-Agent", id.user_agent.as_bytes()),
        ("Upgrade", b"websocket"),
        ("Origin", c.origin.as_bytes()),
        ("Sec-WebSocket-Version", b"13"),
        ("Accept-Encoding", ACCEPT_ENCODING.as_bytes()),
        ("Accept-Language", ACCEPT_LANGUAGE.as_bytes()),
    ];
    let behind = [("Cookie", c.cookie), (SUBPROTOCOLS, c.protocols)];
    let behind = behind
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)));
    let all = fields.into_iter().chain(behind);
    all.map(|(name, value)| (name.into(), value.into()))
        .collect()
}

/// RFC 6455 §4.1: the field with the subprotocols that a page asks for.
pub const SUBPROTOCOLS: &str = "Sec-WebSocket-Protocol";

/// What a CORS-preflight request's list is composed from (Fetch §4.8 CORS-preflight fetch steps 1 to 5): the
/// actual request's destination, method and CORS-unsafe request-header names, and the fields the zone computed
/// for the preflight itself.
pub struct PreflightComposition<'a> {
    pub destination: Destination,
    pub method: &'a str,
    /// The CORS-unsafe request-header names, a sorted-lowercase set.
    pub unsafe_names: &'a [Vec<u8>],
    pub origin: &'a str,
    pub fetch_metadata: &'a [(&'static str, String)],
    pub referer: Option<&'a str>,
    /// The actual request's.
    pub cache_mode: CacheMode,
}

/// The preflight's list in the order Chrome for Testing 155.0.8059.84 sent it over HTTP/2 (testing/
/// fetch_metadata_site.mjs's cross-site `fetch()` PUT with `X-A`, lane host6's capture, 2026-11-28): `accept`,
/// the two Access-Control-Request fields, `origin`, `user-agent`, Fetch Metadata, `referer`, `accept-encoding`,
/// `accept-language`, with the actual request's priority; no client hints and no cookie.
pub fn compose_preflight(c: &PreflightComposition<'_>) -> Composed {
    if c.destination == Destination::Report {
        let names = c.unsafe_names.join(b",".as_slice());
        let own: [(&str, &[u8]); 3] = [
            ("Origin", c.origin.as_bytes()),
            ("Access-Control-Request-Method", c.method.as_bytes()),
            ("Access-Control-Request-Headers", &names),
        ];
        return compose_reports(&own, None);
    }
    let id = followed_chromium::this_os();
    let mut out: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut put = |n: &str, v: &[u8]| out.push((n.as_bytes().to_vec(), v.to_vec()));
    c.cache_mode.fields().iter().for_each(|(n, v)| put(n, v));
    put("Accept", b"*/*");
    put("Access-Control-Request-Method", c.method.as_bytes());
    if !c.unsafe_names.is_empty() {
        put(
            "Access-Control-Request-Headers",
            &c.unsafe_names.join(b",".as_slice()),
        );
    }
    put("Origin", c.origin.as_bytes());
    put("User-Agent", id.user_agent.as_bytes());
    for n in ["Sec-Fetch-Mode", "Sec-Fetch-Site", "Sec-Fetch-Dest"] {
        if let Some((_, v)) = c
            .fetch_metadata
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(n))
        {
            put(n, v.as_bytes());
        }
    }
    if let Some(r) = c.referer {
        put("Referer", r.as_bytes());
    }
    put("Accept-Encoding", ACCEPT_ENCODING.as_bytes());
    put("Accept-Language", ACCEPT_LANGUAGE.as_bytes());
    let (priority, priority_incremental) = priority(c.destination);
    Composed {
        headers: out,
        priority,
        priority_incremental,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(c: &Composed) -> Vec<String> {
        c.headers
            .iter()
            .map(|(n, _)| String::from_utf8_lossy(n).into_owned())
            .collect()
    }

    /// The typed navigation and the parser-inserted script of the capture, field for field in order.
    #[test]
    fn measured_orders() {
        let md = [
            ("Sec-Fetch-Dest", "document".to_owned()),
            ("Sec-Fetch-Mode", "navigate".to_owned()),
            ("Sec-Fetch-Site", "none".to_owned()),
            ("Sec-Fetch-User", "?1".to_owned()),
        ];
        let nav = compose(&Composition {
            url: "https://wire.test:48491/",
            destination: Destination::Document,
            is_prefetch: false,
            is_file: false,
            is_passed: false,
            is_workers: false,
            navigation: true,
            page_headers: &[],
            body_length: None,
            origin: None,
            redirected: false,
            fetch_metadata: &md,
            referer: None,
            cookie: None,
            validators: &[],
            cache_mode: CacheMode::Default,
            last_event_id: None,
        });
        assert_eq!(
            names(&nav).join(","),
            "sec-ch-ua,sec-ch-ua-mobile,sec-ch-ua-platform,Upgrade-Insecure-Requests,User-Agent,Accept,\
             Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-User,Sec-Fetch-Dest,Accept-Encoding,Accept-Language"
        );
        assert_eq!(
            (nav.priority, nav.priority_incremental),
            (RequestPriority::Highest, true)
        );
        let md = [
            ("Sec-Fetch-Dest", "script".to_owned()),
            ("Sec-Fetch-Mode", "no-cors".to_owned()),
            ("Sec-Fetch-Site", "same-origin".to_owned()),
        ];
        let script = compose(&Composition {
            url: "https://wire.test:48491/a.js",
            destination: Destination::Script,
            is_prefetch: false,
            is_file: false,
            is_passed: false,
            is_workers: false,
            navigation: false,
            page_headers: &[],
            body_length: None,
            origin: None,
            redirected: false,
            fetch_metadata: &md,
            referer: Some("https://wire.test:48491/"),
            cookie: None,
            validators: &[],
            cache_mode: CacheMode::Default,
            last_event_id: None,
        });
        assert_eq!(
            names(&script).join(","),
            "sec-ch-ua-platform,User-Agent,sec-ch-ua,sec-ch-ua-mobile,Accept,Sec-Fetch-Site,Sec-Fetch-Mode,\
             Sec-Fetch-Dest,Referer,Accept-Encoding,Accept-Language"
        );
        assert_eq!(
            (script.priority, script.priority_incremental),
            (RequestPriority::Medium, false)
        );
        // Of Chrome 159.0.8154.112, over HTTP/2.
        let video = compose(&Composition {
            url: "https://wire.test:48491/v.webm",
            destination: Destination::Video,
            is_prefetch: false,
            is_file: false,
            is_passed: false,
            is_workers: false,
            navigation: false,
            page_headers: &[],
            body_length: None,
            origin: None,
            redirected: false,
            fetch_metadata: &md,
            referer: Some("https://wire.test:48491/"),
            cookie: None,
            validators: &[],
            cache_mode: CacheMode::Default,
            last_event_id: None,
        });
        let last = &video.headers[video.headers.len() - 3..];
        let last = last.iter().map(|(name, value)| [&name[..], value].concat());
        assert_eq!(
            last.collect::<Vec<_>>(),
            [
                &b"Accept-Encodingidentity"[..],
                b"Accept-Languageen-US,en;q=0.9",
                b"Rangebytes=0-"
            ]
        );
    }

    /// A reload of a document the cache holds with `Last-Modified`, as Chrome 155.0.8059.84 sent it over
    /// cleartext HTTP/1.1 after `Host` and `Connection` (CDP Page.reload), with `Accept-Language` where
    /// URLRequestHttpJob::AddExtraHeaders puts it, before the HTTP cache's validators.
    #[test]
    fn measured_reload_order() {
        let md = [
            ("Sec-Fetch-Dest", "document".to_owned()),
            ("Sec-Fetch-Mode", "navigate".to_owned()),
            ("Sec-Fetch-Site", "none".to_owned()),
            ("Sec-Fetch-User", "?1".to_owned()),
        ];
        let validators = [(
            b"If-Modified-Since".to_vec(),
            b"Mon, 01 Dec 2025 00:00:00 GMT".to_vec(),
        )];
        let reload = compose(&Composition {
            url: "http://127.0.0.1:8796/probe.html",
            destination: Destination::Document,
            is_prefetch: false,
            is_file: false,
            is_passed: false,
            is_workers: false,
            navigation: true,
            page_headers: &[],
            body_length: None,
            origin: None,
            redirected: false,
            fetch_metadata: &md,
            referer: None,
            cookie: None,
            validators: &validators,
            cache_mode: CacheMode::NoCache,
            last_event_id: None,
        });
        assert_eq!(
            names(&reload).join(","),
            "Cache-Control,sec-ch-ua,sec-ch-ua-mobile,sec-ch-ua-platform,Upgrade-Insecure-Requests,User-Agent,\
             Accept,Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-User,Sec-Fetch-Dest,Accept-Encoding,Accept-Language,\
             If-Modified-Since"
        );
        assert_eq!(reload.headers[0].1, b"max-age=0");
        // The reload bypassing the cache, which the HTTP cache sends with no validator.
        let hard = compose(&Composition {
            url: "http://127.0.0.1:8796/probe.html",
            destination: Destination::Document,
            is_prefetch: false,
            is_file: false,
            is_passed: false,
            is_workers: false,
            navigation: true,
            page_headers: &[],
            body_length: None,
            origin: None,
            redirected: false,
            fetch_metadata: &md,
            referer: None,
            cookie: None,
            validators: &[],
            cache_mode: CacheMode::Reload,
            last_event_id: None,
        });
        assert_eq!(
            names(&hard).join(","),
            "Pragma,Cache-Control,sec-ch-ua,sec-ch-ua-mobile,sec-ch-ua-platform,Upgrade-Insecure-Requests,\
             User-Agent,Accept,Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-User,Sec-Fetch-Dest,Accept-Encoding,\
             Accept-Language"
        );
        assert_eq!(hard.headers[1].1, b"no-cache");
    }

    /// A link's prefetch as Chrome 159.0.8154.112 sends it over HTTP/2, without and with `crossorigin`.
    #[test]
    fn measured_prefetch() {
        let md = [
            ("Sec-Fetch-Dest", "empty".to_owned()),
            ("Sec-Fetch-Mode", "no-cors".to_owned()),
            ("Sec-Fetch-Site", "same-origin".to_owned()),
        ];
        let of = |origin| {
            compose(&Composition {
                url: "https://wire.test:48491/a.js",
                destination: Destination::None,
                is_prefetch: true,
                is_file: false,
                is_passed: false,
                is_workers: false,
                navigation: false,
                page_headers: &[],
                body_length: None,
                origin,
                redirected: false,
                fetch_metadata: &md,
                referer: Some("https://wire.test:48491/"),
                cookie: None,
                validators: &[],
                cache_mode: CacheMode::Default,
                last_event_id: None,
            })
        };
        let rest = "sec-ch-ua-platform,User-Agent,sec-ch-ua,Sec-Purpose,sec-ch-ua-mobile,Accept,Sec-Fetch-Site,Sec-Fetch-Mode,\
                    Sec-Fetch-Dest,Referer,Accept-Encoding,Accept-Language";
        let (plain, cors) = (of(None), of(Some("https://wire.test:48491")));
        assert_eq!(names(&plain).join(","), rest);
        assert_eq!(names(&cors).join(","), format!("Origin,{rest}"));
        let accept = |of: &Composed| {
            let is_accept = |at: &&(Vec<u8>, Vec<u8>)| at.0 == b"Accept";
            of.headers.iter().find(is_accept).expect("one").1.clone()
        };
        assert_eq!(accept(&plain), ACCEPT_DOCUMENT.as_bytes());
        assert_eq!(
            accept(&cors),
            b"application/signed-exchange;v=b3;q=0.7,*/*;q=0.8"
        );
        assert_eq!(
            (plain.priority, plain.priority_incremental),
            (RequestPriority::Idle, true)
        );
    }

    /// The capture's cross-origin and fetch rows, field for field: a cross-site font, a cross-site `fetch()`, a
    /// same-origin POST with its `Content-Type`, the cross-site hop of a redirected `fetch()`, and a dedicated
    /// worker's script.
    #[test]
    fn measured_cors_fetch_and_worker_orders() {
        let row = |destination: Destination,
                   mode: &str,
                   site: &str,
                   page: &[(Vec<u8>, Vec<u8>)],
                   body: Option<usize>,
                   origin: Option<&str>,
                   redirected: bool| {
            let md = [
                (
                    "Sec-Fetch-Dest",
                    match destination {
                        Destination::None => "empty",
                        destination => destination.name(),
                    }
                    .to_owned(),
                ),
                ("Sec-Fetch-Mode", mode.to_owned()),
                ("Sec-Fetch-Site", site.to_owned()),
            ];
            names(&compose(&Composition {
                url: "https://other.test:48460/x",
                destination,
                is_prefetch: false,
                is_file: false,
                is_passed: false,
                is_workers: false,
                navigation: false,
                page_headers: page,
                body_length: body,
                origin,
                redirected,
                fetch_metadata: &md,
                referer: Some("https://wire.test:48460/"),
                cookie: None,
                validators: &[],
                cache_mode: CacheMode::Default,
                last_event_id: None,
            }))
            .join(",")
        };
        let o = Some("https://wire.test:48460");
        let tail =
            "Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-Dest,Referer,Accept-Encoding,Accept-Language";
        assert_eq!(
            row(Destination::Font, "cors", "cross-site", &[], None, o, false),
            format!(
                "Origin,sec-ch-ua-platform,User-Agent,sec-ch-ua,sec-ch-ua-mobile,Accept,{tail}"
            )
        );
        assert_eq!(
            row(Destination::None, "cors", "cross-site", &[], None, o, false),
            format!(
                "sec-ch-ua-platform,User-Agent,sec-ch-ua,sec-ch-ua-mobile,Accept,Origin,{tail}"
            )
        );
        let ct = [(
            b"content-type".to_vec(),
            b"text/plain;charset=UTF-8".to_vec(),
        )];
        assert_eq!(
            row(
                Destination::None,
                "cors",
                "same-origin",
                &ct,
                Some(1),
                o,
                false
            ),
            format!(
                "Content-Length,sec-ch-ua-platform,User-Agent,sec-ch-ua,content-type,sec-ch-ua-mobile,Accept,\
                 Origin,{tail}"
            )
        );
        assert_eq!(
            row(
                Destination::None,
                "cors",
                "cross-site",
                &[],
                None,
                Some("null"),
                true
            ),
            "sec-ch-ua-platform,User-Agent,sec-ch-ua,sec-ch-ua-mobile,Accept,Sec-Fetch-Site,Sec-Fetch-Mode,\
             Sec-Fetch-Dest,Origin,Referer,Accept-Encoding,Accept-Language"
        );
        assert_eq!(
            row(
                Destination::Worker,
                "same-origin",
                "same-origin",
                &[],
                None,
                None,
                false
            ),
            "Accept,Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-Dest,Referer,User-Agent,Accept-Encoding,\
             Accept-Language"
        );
    }

    /// Each destination's priority as the measured `priority` field and HEADERS weight, derived as the network
    /// process derives them (spdy_http_utils' CreateSpdyHeadersFromHttpRequest, SpdySession::CreateHeaders).
    #[test]
    fn measured_priorities() {
        use apiclient_net_stack::quic::quic_http_utils::convert_request_priority_to_quic_priority;
        use apiclient_net_stack::quiche::http2::core::spdy_protocol::spdy3_priority_to_http2_weight;
        use apiclient_net_stack::quiche::quic::core::quic_stream_priority::{
            HttpStreamPriority, serialize_priority_field_value,
        };
        use apiclient_net_stack::spdy::spdy_http_utils::convert_request_priority_to_spdy_priority;
        let wire = |destination: Destination| {
            let (p, incremental) = priority(destination);
            (
                serialize_priority_field_value(HttpStreamPriority {
                    urgency: i32::from(convert_request_priority_to_quic_priority(p)),
                    incremental,
                }),
                spdy3_priority_to_http2_weight(convert_request_priority_to_spdy_priority(p)),
            )
        };
        for (destination, field, weight) in [
            (Destination::Document, "u=0, i", 256),
            (Destination::IFrame, "u=0, i", 256),
            (Destination::Style, "u=0", 256),
            (Destination::Script, "u=1", 220),
            (Destination::Font, "u=1", 220),
            (Destination::Image, "u=2, i", 183),
            (Destination::Video, "i", 147),
            (Destination::Worker, "u=4, i", 110),
            (Destination::None, "u=1, i", 220),
        ] {
            assert_eq!(
                wire(destination),
                (field.to_owned(), weight),
                "{destination:?}"
            );
        }
    }

    /// The capture's preflight: a cross-site `fetch()` PUT with `X-A`.
    #[test]
    fn measured_preflight_order() {
        let md = [
            ("Sec-Fetch-Dest", "empty".to_owned()),
            ("Sec-Fetch-Mode", "cors".to_owned()),
            ("Sec-Fetch-Site", "cross-site".to_owned()),
        ];
        let p = compose_preflight(&PreflightComposition {
            destination: Destination::None,
            method: "PUT",
            unsafe_names: &[b"x-a".to_vec()],
            origin: "https://wire.test:48491",
            fetch_metadata: &md,
            referer: Some("https://wire.test:48491/"),
            cache_mode: CacheMode::Default,
        });
        assert_eq!(
            names(&p).join(","),
            "Accept,Access-Control-Request-Method,Access-Control-Request-Headers,Origin,User-Agent,Sec-Fetch-Mode,\
             Sec-Fetch-Site,Sec-Fetch-Dest,Referer,Accept-Encoding,Accept-Language"
        );
        assert_eq!(
            (p.priority, p.priority_incremental),
            (RequestPriority::Medium, true)
        );
    }

    /// What `fetch()` with a cache mode and an EventSource that is opened again send in Chrome 159.0.8154.112.
    #[test]
    fn the_fields_of_a_cache_mode_are_ahead() {
        let md = [
            ("Sec-Fetch-Site", "same-origin".to_owned()),
            ("Sec-Fetch-Mode", "cors".to_owned()),
            ("Sec-Fetch-Dest", "empty".to_owned()),
        ];
        let of = |cache_mode, page: &[(&str, &str)], body_length, last_event_id| {
            let page = page
                .iter()
                .map(|(n, v)| (n.as_bytes().to_vec(), v.as_bytes().to_vec()));
            compose(&Composition {
                url: "http://localhost:8000/a",
                destination: Destination::None,
                is_prefetch: false,
                is_file: false,
                is_passed: false,
                is_workers: false,
                navigation: false,
                page_headers: &page.collect::<Vec<_>>(),
                body_length,
                origin: None,
                redirected: false,
                fetch_metadata: &md,
                referer: Some("http://localhost:8000/"),
                cookie: None,
                validators: &[],
                cache_mode,
                last_event_id,
            })
        };
        let rest =
            "Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-Dest,Referer,Accept-Encoding,Accept-Language";
        let posts = of(CacheMode::NoStore, &[], Some(1), None);
        let own = [("pragma", "y"), ("cache-control", "x")];
        let has = of(CacheMode::NoCache, &own, None, None);
        let ahead = "sec-ch-ua-platform,User-Agent";
        assert_eq!(
            names(&posts).join(","),
            format!(
                "Content-Length,Pragma,Cache-Control,{ahead},sec-ch-ua,sec-ch-ua-mobile,Accept,{rest}"
            )
        );
        assert_eq!(
            names(&has).join(","),
            format!("Cache-Control,{ahead},sec-ch-ua,pragma,sec-ch-ua-mobile,Accept,{rest}")
        );
        assert_eq!(has.headers[0].1, b"x");
        let stream = of(CacheMode::NoStore, &[], None, Some(&b"7"[..]));
        assert_eq!(
            names(&stream).join(","),
            format!(
                "Pragma,Cache-Control,{ahead},Accept,sec-ch-ua,sec-ch-ua-mobile,Last-Event-ID,{rest}"
            )
        );
    }
}
