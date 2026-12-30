//! Which requests a page can make: Fetch §5.4 "Request class", XMLHttpRequest, Beacon, and what the elements, the sheets and the scripts of HTML ask
//! for. An honest renderer makes no other, and the zone takes one for that of a renderer that lies: what a server hears from a browser without a
//! question of its own rests on these rules, and only the page's own process ran them.

use apiclient_messages::{Cache, Destination, Mode};
use apiclient_renderer::Asked;
use csp::sandbox::Flags;
use request_headers::{no_cors_safelisted, safelisted, safelisted_method};
use std::collections::BTreeMap;

/// The type of what `report-uri` sends: Content Security Policy Level 3 §5.5.
const REPORT: &[u8] = b"application/csp-report";
/// The type of what an endpoint is sent: Reporting API §3.5.2, whose request asks an endpoint of another origin first.
const REPORTS: &[u8] = b"application/reports+json";

/// What of a request no page can say, if anything. A socket and an event stream have rules of their own: `is_handshake`, `opens_events`.
/// `sandbox`: what one forbids the document that asks, by the zone's record.
pub fn lie(asked: &Asked, sandbox: Flags) -> Option<&'static str> {
    let method = &asked.method[..];
    let has_none = method == "GET" && asked.headers.is_empty() && asked.body.is_none();
    // The zone itself has a frame go back so: `Going::cache`.
    let is_led = asked.frame.as_ref().is_some_and(|of| of.goes != 0);
    if asked.cache == Cache::OnlyIfCached && asked.mode != Mode::SameOrigin && !is_led {
        return Some("what is kept of another origin");
    }
    if asked.is_prefetch && !(has_none && asked.destination == Destination::None) {
        return Some("a prefetch that is more than a GET");
    }
    let brings = matches!(
        asked.destination,
        Destination::Frame | Destination::Document
    );
    if brings && posts_in_sandbox(method, sandbox) {
        return Some("a form that the sandbox forbids");
    }
    if asked.target.is_some() && asked.destination != Destination::None {
        return Some("an address space for what no script asks itself");
    }
    let is_named = match asked.destination {
        Destination::Script
        | Destination::Image
        | Destination::ImageSet
        | Destination::Style
        | Destination::Font
        | Destination::Json
        | Destination::Text
        | Destination::Worker
        | Destination::SharedWorker
        | Destination::ServiceWorker => true,
        Destination::None
        | Destination::Track
        | Destination::Frame
        | Destination::Document
        | Destination::Audio
        | Destination::Video
        | Destination::Socket
        | Destination::Events
        | Destination::Own
        | Destination::Report => false,
    };
    if asked.by.is_some() && !is_named {
        return Some("what no sheet and no script names");
    }
    let is_one = match asked.destination {
        Destination::Socket | Destination::Events => true,
        Destination::None => asked.mode != Mode::NoCors || is_simple(method, &asked.headers),
        Destination::Frame | Destination::Document => {
            is_form(method, &asked.headers, asked.body.is_some())
        }
        // It never leaves.
        Destination::Own => asked.own.is_some(),
        Destination::Report => {
            let is_its = |(name, value): &(String, Vec<u8>)| {
                let kind = match asked.mode {
                    Mode::Cors => REPORTS,
                    _ => REPORT,
                };
                name.eq_ignore_ascii_case("content-type") && value == kind
            };
            method == "POST" && matches!(&asked.headers[..], [of] if is_its(of))
        }
        Destination::Json
        | Destination::Text
        | Destination::Worker
        | Destination::SharedWorker
        | Destination::ServiceWorker => has_none && asked.mode != Mode::NoCors,
        Destination::Script
        | Destination::Image
        | Destination::ImageSet
        | Destination::Style
        | Destination::Font
        | Destination::Track
        | Destination::Audio
        | Destination::Video => has_none,
    };
    (!is_one).then_some("a method, a header or a mode that nothing asks with")
}

/// HTML §7.1.5 "sandboxed forms browsing context flag": a navigation with another method than GET is one of a form. Of a form with GET, which looks as
/// a link does, only the renderer knows.
pub fn posts_in_sandbox(method: &str, sandbox: Flags) -> bool {
    method != "GET" && !sandbox.may_submit()
}

/// Fetch §5.4 "new Request(input, init)" and the guard "request-no-cors": what goes to another origin with nobody asked.
fn is_simple(method: &str, headers: &[(String, Vec<u8>)]) -> bool {
    let mut together: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (name, value) in headers {
        let all = together.entry(name.to_ascii_lowercase()).or_default();
        if !all.is_empty() {
            all.extend(b", ");
        }
        all.extend(value);
    }
    let mut all = together.iter();
    safelisted_method(method) && all.all(|(name, value)| no_cors_safelisted(name.as_bytes(), value))
}

/// HTML §4.10.22.3 "Form submission algorithm" and §7.4.2.2 "navigate": whether a navigation can be so. A form states the type of its body alone,
/// which is one of three.
pub fn is_form(
    method: &str,
    headers: &[(impl AsRef<str>, impl AsRef<[u8]>)],
    has_body: bool,
) -> bool {
    match (method, headers) {
        ("GET", []) => !has_body,
        ("POST", []) => true,
        ("POST", [(name, value)]) => {
            let name = name.as_ref();
            name.eq_ignore_ascii_case("content-type") && safelisted(name.as_bytes(), value.as_ref())
        }
        _ => false,
    }
}

/// Whether the answer to a request without CORS is anybody's but nobody's: an element or a sheet that shows, plays or runs it. No other has more
/// than that one came.
pub fn uses_opaque(destination: &Destination) -> bool {
    matches!(
        destination,
        Destination::Script
            | Destination::Image
            | Destination::ImageSet
            | Destination::Style
            | Destination::Audio
            | Destination::Video
    )
}
