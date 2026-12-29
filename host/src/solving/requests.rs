//! What a page in a solving renderer asks of outside, as the zone's own fetch, and what of the outcome its renderer is sent. The
//! renderer states what the page asked; who asks, from where and with what authority is the zone's record of the document.

use std::sync::Arc;
use std::time::Instant;

use apiclient_messages::caches::{Head, Header as Kept, Kind};
use apiclient_messages::own::Own;
use apiclient_messages::service_workers;
use apiclient_messages::streams::{Ends, Wants};
use apiclient_messages::timing::{Load, Routed};
use apiclient_messages::visit::NavigationType;
use apiclient_messages::{
    Cache, Client, Credentials, Destination, Filter, Mode, Policy, Redirect, Request, Str,
};
use apiclient_renderer::{Answer, Asked, Comes, Reply};
use apiclient_zone::chrome_request::{CacheMode, SUBPROTOCOLS};
use apiclient_zone::cors::{exposed_names, exposed_response_header};
use apiclient_zone::egress_policy::{Actor, Body, Bytes, Driven, Pinned, Reach, Role};
use apiclient_zone::request_referrer::ReferrerPolicy;
use csp::sandbox::Flags;
use fetch_metadata::Origin;
use request_headers::forbidden_request_header;

use url::Url;

use super::shapes;
use super::streams::{Begun, is_sniffed};
use crate::document_place::DocumentPlace;
use crate::fetch::{DocumentRecord, FetchRequest, Outcome, Response, origin_of_url, stated_policy};
use apiclient_net::Header;

/// Fetch §2.2.1 Methods and §2.2.2 Headers: whether bytes are an HTTP token, as a method and a header's name are.
fn is_token(bytes: &[u8]) -> bool {
    let is_one = |byte: &u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(byte);
    !bytes.is_empty() && bytes.iter().all(is_one)
}

/// Fetch §2.2.2: whether bytes are a header value, which neither begins nor ends with an "HTTP tab or space".
fn is_value(bytes: &[u8]) -> bool {
    let is_blank = |byte: Option<&u8>| matches!(byte, Some(b' ' | b'\t'));
    let is_bad = |byte: &u8| b"\0\r\n".contains(byte);
    !bytes.iter().any(is_bad) && !is_blank(bytes.first()) && !is_blank(bytes.last())
}

/// The most "inflight keepalive bytes": Fetch §4.6 HTTP-network-or-cache fetch.
///
/// Residual. Not covered: all that a document has under way together, of which each alone is measured here. The next diff builds: their sum, in the
/// record of the document. Absence shows as: many requests of 64 KiB that go on behind a page, where Chrome 159 has all but the first fail.
const KEPT: usize = 64 * 1024;

/// The fields by which a page has its request answered with less than the whole.
const CONDITIONAL: [&str; 5] = [
    "If-Modified-Since",
    "If-None-Match",
    "If-Unmodified-Since",
    "If-Match",
    "If-Range",
];

/// The request that the zone judges and sends for what a page asked, `document` being the zone's record of the page. An error says
/// which rule of Fetch the renderer broke that a page cannot break.
///
/// `namer`: what names what is asked for, by the zone's own record. Chrome 159 has a sheet or a script that it imports by the document's policy
/// where nothing states one, and a font or an image by the default one.
///
/// Residual. Not covered: a module worker of a `data:` address, for whose first imports Chrome 159 sends the page's origin and no cookies; here
/// they carry those of its page. The next diff builds: a client that has an origin and no site for cookies. Absence shows as: a `Cookie` on a
/// request with `Sec-Fetch-Dest: worker` that Chrome's lacks.
///
/// `is_visits`: whether the renderer that asks runs the visit, whose requests are the person's.
pub fn request(
    asked: &Asked,
    (document, namer): (&DocumentRecord, Option<&Namer>),
    is_visits: bool,
    not_before: Instant,
    opaque: u64,
) -> Result<FetchRequest, String> {
    let mut forbidden = ["CONNECT", "TRACE", "TRACK"].iter();
    if !is_token(asked.method.as_bytes())
        || forbidden.any(|of| asked.method.eq_ignore_ascii_case(of))
    {
        return Err(format!("the method {:?}", asked.method));
    }
    // Fetch §4.6 HTTP-network-or-cache fetch has such a one leave with "no-store", where Chrome 159 says `Cache-Control: max-age=0` with it
    // and freshens what it keeps by a 304.
    let is_conditional = asked.headers.iter().any(|(name, _)| {
        let mut all = CONDITIONAL.iter();
        all.any(|of| name.eq_ignore_ascii_case(of))
    });
    let is_socket = asked.destination == Destination::Socket;
    if is_socket && !is_handshake(asked) {
        return Err(format!(
            "the socket {:?} with {:?}",
            asked.address, asked.headers
        ));
    }
    // A renderer answers what has another scheme itself.
    let url = Url::parse(&asked.address, None).filter(|_| !is_socket);
    if url.is_some_and(|url| !matches!(url.scheme(), "http" | "https")) {
        return Err(format!("the address {:?}", asked.address));
    }
    let is_events = asked.destination == Destination::Events;
    let last_event_id = match is_events {
        true => Some(opens_events(asked).ok_or_else(|| {
            let (address, headers) = (&asked.address, &asked.headers);
            format!("the event stream {address:?} with {headers:?}")
        })?),
        false => None,
    };
    let fields = asked.headers.iter().filter(|_| !is_events);
    for (name, value) in fields.clone().filter(|_| !is_socket) {
        if !is_token(name.as_bytes()) || !is_value(value) {
            return Err(format!("the header {name:?}"));
        }
        if forbidden_request_header(name.as_bytes(), value) {
            return Err(format!("the header {name:?}, which the browser sets"));
        }
    }
    if asked.body.is_some() && matches!(&asked.method[..], "GET" | "HEAD") {
        return Err(format!("a body with the method {}", asked.method));
    }
    if let Some(why) = shapes::lie(asked, document.sandbox) {
        let (method, address, mode) = (&asked.method, &asked.address, &asked.mode);
        return Err(format!(
            "{why}: {method} {address:?} for {:?}, {mode:?}",
            asked.destination
        ));
    }
    let guards = asked.guards.iter();
    let guards: Arc<[_]> = guards
        .map(|(is_enforced, own, words)| (*is_enforced, csp::Guard::new(words, own)))
        .collect();
    if guards.iter().map(|(_, guard)| guard.count()).sum::<usize>() > Request::SOURCES {
        return Err("guards with more words than there may be".into());
    }
    // The visit's own act, by this browser, is the person's; what the solver's renderer asks is the tool's.
    let own = is_visits;
    if own && (asked.way.forced || asked.way.pinned) {
        return Err("a request of another path from the visit's renderer".into());
    }
    // Its referrer is its own address, and Referrer Policy §8.4 has none of one with a local scheme.
    let is_itself = asked.client == Client::Itself;
    let referrer = namer.map_or(document.url(), |namer| &namer.address);
    let is_own = |of: &&str| {
        let url = Url::parse(of, None);
        url.is_some_and(|url| origin_of_url(&url) == *document.origin())
    };
    let named = asked.referrer.as_deref().filter(is_own);
    let named = named.filter(|_| asked.client != Client::Data);
    let client = DocumentRecord {
        place: match asked.client {
            Client::Itself | Client::Blob | Client::Frame => document.place.clone(),
            Client::Data => {
                let alone = Origin::Opaque(opaque);
                DocumentPlace::new(document.url().to_owned(), alone)
            }
        },
        is_worker: document.is_worker || matches!(asked.client, Client::Blob | Client::Data),
        ..document.clone()
    };
    let role = if own { Role::Person } else { Role::Solving };
    // What a path computed from a text that is not the visit's holds an example.
    let bytes = if own { Bytes::Concrete } else { Bytes::Example };
    let page_headers = fields
        .map(|(name, value)| (name.clone().into_bytes(), value.clone(), bytes))
        .collect();
    Ok(FetchRequest {
        method: asked.method.clone(),
        url: asked.address.clone(),
        destination: destination(&asked.destination),
        mode: match asked.mode {
            Mode::SameOrigin => fetch_metadata::Mode::SameOrigin,
            Mode::NoCors => fetch_metadata::Mode::NoCors,
            Mode::Cors => fetch_metadata::Mode::Cors,
            Mode::Navigate if own => fetch_metadata::Mode::Navigate,
            // What it brings is this renderer's to read, so it goes to no other origin on its way: see `is_far`.
            Mode::Navigate => fetch_metadata::Mode::SameOrigin,
            Mode::WebSocket => fetch_metadata::Mode::Websocket,
        },
        credentials: asked.credentials.clone(),
        referrer: named.or(is_itself.then_some(referrer)).map(str::to_owned),
        referrer_policy: match (stated(asked), namer) {
            (Some(policy), None) => policy,
            (None, None) => document.referrer_policy,
            (own, Some(namer)) => namer.policy.or(own).unwrap_or(match asked.destination {
                Destination::Image | Destination::ImageSet | Destination::Font => {
                    ReferrerPolicy::default()
                }
                _ => document.referrer_policy,
            }),
        },
        page_headers,
        body: asked.body.clone(),
        body_class: match (&asked.body, own) {
            (None, _) => Body::None,
            (Some(_), true) => Body::Concrete,
            (Some(_), false) => Body::Example,
        },
        provenance: if asked.way.forced {
            Reach::Forced
        } else {
            Reach::Derived
        },
        pinned: if asked.way.pinned {
            Pinned::Pinned
        } else {
            Pinned::Unpinned
        },
        driven: Driven::Undriven,
        address: bytes,
        actor: Actor::Page,
        use_cors_preflight: false,
        integrity: asked.integrity.clone(),
        cache_mode: match asked.cache {
            Cache::Default if is_conditional => CacheMode::NoCache,
            // As for a page: see `visit::request`.
            Cache::Default if asked.mode == Mode::Navigate && asked.method == "POST" => {
                CacheMode::NoCache
            }
            Cache::Default => CacheMode::Default,
            Cache::NoStore => CacheMode::NoStore,
            Cache::Reload => CacheMode::Reload,
            Cache::NoCache => CacheMode::NoCache,
            Cache::ForceCache => CacheMode::ForceCache,
            Cache::OnlyIfCached => CacheMode::OnlyIfCached,
        },
        streams: asked.wants != Wants::Whole,
        last_event_id,
        not_before,
        is_behind: false,
        client: Some(client),
        user_activation: false,
        asker: role.into(),
        asks_redirects: asked.redirect != Redirect::Follow,
        is_prefetch: asked.is_prefetch,
        guards,
        way: Default::default(),
        travels: None,
        around: Arc::new([]),
        is_attack: false,
        keepalive: asked.keepalive
            && is_visits
            && asked.body.as_ref().is_none_or(|of| of.len() <= KEPT),
        asks_for_form: false,
        is_upgradeable: matches!(
            asked.destination,
            Destination::Image | Destination::Audio | Destination::Video
        ),
        how: match asked.cache {
            Cache::NoCache | Cache::Reload => NavigationType::Reloads,
            Cache::ForceCache | Cache::OnlyIfCached => NavigationType::Traverses,
            Cache::Default | Cache::NoStore => NavigationType::Navigates,
        },
        // The worker of a `data:` address is of an origin that no registration has.
        by_worker: (is_visits && !is_socket && asked.client != Client::Data).then(|| {
            match asked.mode {
                Mode::Navigate => Redirect::Manual,
                _ => asked.redirect.clone(),
            }
        }),
    })
}

/// HTML §9.2.2 The `EventSource` interface: the value of the `Last-Event-ID` header that a page opens an event stream with, empty for none,
/// where its request is one that an EventSource makes.
fn opens_events(asked: &Asked) -> Option<Vec<u8>> {
    let is_one = asked.method == "GET"
        && asked.body.is_none()
        && asked.mode == Mode::Cors
        && asked.cache == Cache::NoStore;
    match &asked.headers[..] {
        [] if is_one => Some(Vec::new()),
        [(name, value)] if is_one && name == "Last-Event-ID" => {
            let is_value = !value.iter().any(|byte| b"\0\r\n".contains(byte));
            is_value.then(|| value.clone())
        }
        _ => None,
    }
}

/// WebSockets Standard §3.1 "establish a WebSocket connection": whether it asks for what a page can ask for, by the address of a socket and
/// no field but the subprotocols.
fn is_handshake(asked: &Asked) -> bool {
    let is_list = |value: &[u8]| {
        let mut names = value.split(|byte| *byte == b',');
        names.all(|name| is_token(name.trim_ascii_start()))
    };
    let is_its = match &asked.headers[..] {
        [] => true,
        [(name, value)] => name == SUBPROTOCOLS && is_list(value),
        _ => false,
    };
    let url = Url::parse(&asked.address, None);
    let is_served = url.is_some_and(|url| matches!(url.scheme(), "ws" | "wss"));
    is_its && is_served && asked.method == "GET" && asked.body.is_none()
}

/// Whether a server is asked for what is at the address: Fetch §2.1 "HTTP(S) scheme".
pub fn is_served(address: &str) -> bool {
    let url = Url::parse(address, None);
    url.is_some_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// Whether it asks for the document of a frame that is none for the renderer of this page: it is of another origin, or of one that is no
/// one else's.
pub fn is_far(asked: &Asked, page: &DocumentRecord) -> bool {
    let Some(frame) = &asked.frame else {
        return false;
    };
    let is_alone = Flags::held(frame.sandbox).is_alone();
    let is_near = |url: Url| origin_of_url(&url) == *page.origin();
    is_alone || !Url::parse(&asked.address, None).is_some_and(is_near)
}

/// The referrer policy that the page states for the request itself.
pub fn stated(asked: &Asked) -> Option<ReferrerPolicy> {
    Some(match asked.policy {
        Policy::Unstated => return None,
        Policy::NoReferrer => ReferrerPolicy::NoReferrer,
        Policy::NoReferrerWhenDowngrade => ReferrerPolicy::NoReferrerWhenDowngrade,
        Policy::SameOrigin => ReferrerPolicy::SameOrigin,
        Policy::Origin => ReferrerPolicy::Origin,
        Policy::StrictOrigin => ReferrerPolicy::StrictOrigin,
        Policy::OriginWhenCrossOrigin => ReferrerPolicy::OriginWhenCrossOrigin,
        Policy::StrictOriginWhenCrossOrigin => ReferrerPolicy::StrictOriginWhenCrossOrigin,
        Policy::UnsafeUrl => ReferrerPolicy::UnsafeUrl,
    })
}

/// A style sheet or a script that a renderer was given, as the zone has it, for what it names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Namer {
    /// The last of its URL list, which a page does not learn of one of another origin.
    address: String,
    /// What its reply states, or for a script HTML §8.1.4.1 "script fetch options" has from that which names it.
    policy: Option<ReferrerPolicy>,
}

impl Namer {
    /// The one that the outcome of a request brings, which was itself named by `by`.
    pub fn of(asked: &Asked, outcome: &Outcome, by: Option<&Namer>) -> Option<Namer> {
        let Outcome::Response(response) = outcome else {
            return None;
        };
        let above = match asked.destination {
            Destination::Style => None,
            Destination::Script
            | Destination::Worker
            | Destination::SharedWorker
            | Destination::ServiceWorker => by.and_then(|by| by.policy).or(stated(asked)),
            _ => return None,
        };
        // Chrome 159 has a classic script name others by its element's policy alone.
        let is_classic =
            asked.destination == Destination::Script && matches!(asked.mode, Mode::NoCors);
        let own = stated_policy(&response.headers).filter(|_| !is_classic);
        Some(Namer {
            address: response.url_list.last().cloned().expect("it has one"),
            policy: own.or(above),
        })
    }
}

/// The headers of the document that this is.
pub fn headers_of(reply: &Reply) -> Vec<Header> {
    let header = |(name, value): &(String, Vec<u8>)| Header {
        name: name.clone().into_bytes(),
        value: value.clone(),
    };
    reply.headers.iter().map(header).collect()
}

/// The destinations that a page's own requests have, among the standard's.
pub fn destination(of: &Destination) -> fetch_metadata::Destination {
    use fetch_metadata::Destination as To;
    match of {
        Destination::None => To::None,
        Destination::Script => To::Script,
        Destination::Image | Destination::ImageSet => To::Image,
        Destination::Style => To::Style,
        Destination::Json => To::Json,
        Destination::Text => To::Text,
        Destination::Font => To::Font,
        Destination::Track => To::Track,
        Destination::Frame => To::IFrame,
        Destination::Worker => To::Worker,
        Destination::SharedWorker => To::SharedWorker,
        Destination::Report => To::Report,
        Destination::Audio => To::Audio,
        Destination::Video => To::Video,
        Destination::ServiceWorker => To::ServiceWorker,
        Destination::Socket | Destination::Events | Destination::Own => To::None,
    }
}

/// What the renderer is sent of the outcome of the fetch for `asked`: what a script or the element that asked may use, and nothing
/// that the page could not have.
pub fn answer(asked: &Asked, outcome: Outcome) -> Answer {
    match outcome {
        Outcome::Declined(_) => Answer::Unsent,
        Outcome::NetworkError { .. }
        | Outcome::Lost { .. }
        | Outcome::Walled(_)
        | Outcome::Form(_)
        | Outcome::Mixed => Answer::Failed,
        Outcome::Forbidden(violates) => Answer::Forbidden(violates),
        Outcome::Redirect(paused) => {
            redirected(asked, &paused.response).map_or(Answer::Failed, Answer::Reply)
        }
        Outcome::Response(response) if stops_at(asked, &response) => {
            redirected(asked, &response).map_or(Answer::Failed, Answer::Reply)
        }
        Outcome::Response(response) => Answer::Reply(filtered(asked, response)),
    }
}

/// Whether the request goes no further than this redirect, though it names no address: Fetch §4.4 has a network error too where none may
/// come, and Chrome 159 the response itself.
///
/// Residual. Not covered: its body, which no script may read and a document shows that a service worker answers with it. The next diff builds: that body
/// beside those of opaque replies. Absence shows as: nothing in a frame whose worker passed on a redirect of the server that names no address.
fn stops_at(asked: &Asked, response: &Response) -> bool {
    asked.redirect == Redirect::Manual && matches!(response.status, 301 | 302 | 303 | 307 | 308)
}

/// What Fetch §4.4 HTTP fetch has of a redirect with the redirect mode "manual", and none for a network error, with "error".
fn redirected(asked: &Asked, response: &Response) -> Option<Reply> {
    match asked.redirect {
        Redirect::Manual => Some(Reply {
            address: response.url_list[0].clone(),
            filter: Filter::OpaqueRedirect,
            ..nothing()
        }),
        Redirect::Error => None,
        Redirect::Follow => unreachable!("{}", crate::fetch::UNASKED_REDIRECT),
    }
}

/// The same of an answer that is wanted as it comes: all that comes.
fn ends_at(asked: &Asked, response: &Response) -> (Comes, Option<u64>, Vec<u8>) {
    let first = redirected(asked, response);
    let first = first.map_or(Comes::Ends(Ends::Refused, 0), Comes::Head);
    (first, response.stream, Vec::new())
}

/// The same where the page wants the answer as it comes, or none where the request did not leave. Of an answer that no script may
/// read, its body is nobody's.
pub fn begins(asked: &Asked, outcome: Outcome) -> Option<Begun> {
    let (first, stream, body) = match outcome {
        Outcome::Declined(_) => return None,
        Outcome::NetworkError { .. } | Outcome::Walled(_) | Outcome::Form(_) | Outcome::Mixed => {
            (Comes::Ends(Ends::Refused, 0), None, Vec::new())
        }
        Outcome::Lost { .. } => (Comes::Ends(Ends::Failed, 0), None, Vec::new()),
        Outcome::Forbidden(violates) => (Comes::Forbidden(violates), None, Vec::new()),
        Outcome::Redirect(paused) => ends_at(asked, &paused.response),
        Outcome::Response(response) if stops_at(asked, &response) => ends_at(asked, &response),
        Outcome::Response(mut response) => {
            let (stream, body) = (response.stream, std::mem::take(&mut response.body));
            let waits = asked.wants == Wants::Sniffed && is_sniffed(&response.headers);
            let head = Comes::head(filtered(asked, response));
            return Some(Begun {
                is_opaque: matches!(&head, Comes::Head(of) if of.filter == Filter::Opaque),
                first: head,
                stream,
                body,
                waits,
            });
        }
    };
    Some(Begun {
        is_opaque: matches!(&first, Comes::Head(_)),
        first,
        stream,
        body,
        waits: false,
    })
}

/// The answer for a frame that keeps the document that it has, whatever led there. `load`: see `frames::Came::Stays`.
pub fn stays(asked: &Asked, load: Option<Box<Load>>) -> Answer {
    Answer::Reply(Reply {
        load: load.unwrap_or_else(|| Box::new(Load::none())),
        address: asked.address.clone(),
        filter: Filter::Basic,
        status: 204,
        ..nothing()
    })
}

/// The head of a reply that a script is to have, as a cache keeps it: of an opaque one what the network had, of which no page is told. None of what
/// another request brought, or where no message holds it.
pub fn kept_head(asked: &Asked, outcome: &Outcome) -> Option<Head> {
    let (response, kind) = match outcome {
        Outcome::Redirect(paused) => (&paused.response, Kind::OpaqueRedirect),
        Outcome::Response(of) if stops_at(asked, of) => (of, Kind::OpaqueRedirect),
        Outcome::Response(of) if of.tainting == "opaque" => (of, Kind::Opaque),
        Outcome::Response(of) if of.tainting == "cors" => (of, Kind::Cors),
        Outcome::Response(of) => (of, Kind::Basic),
        _ => return None,
    };
    let is_ahead = matches!(
        asked.own,
        Some(Own::Workers {
            does: service_workers::Does::Ahead { .. }
        })
    );
    if asked.destination != Destination::None && !is_ahead {
        return None;
    }
    let headers = match kind {
        Kind::Basic | Kind::Cors => shown_headers(asked, response),
        _ => every_header(response),
    };
    let header = |(name, value): (String, Vec<u8>)| {
        Some(Kept {
            name: Str::new(name)?,
            value: apiclient_messages::Bytes::new(value)?,
        })
    };
    let headers: Option<Vec<Kept>> = headers.into_iter().map(header).collect();
    Some(Head {
        kind,
        address: Str::new(&response.url_list.last()?[..])?,
        redirected: response.url_list.len() > 1,
        status: response.status.into(),
        status_text: apiclient_messages::Bytes::new(&response.status_text[..])?,
        headers: apiclient_messages::List::new(headers?)?,
    })
}

fn every_header(response: &Response) -> Vec<(String, Vec<u8>)> {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let all = response.headers.iter();
    all.map(|of| (text(&of.name), of.value.clone())).collect()
}

/// Those that a script may read of a response that is not opaque.
fn shown_headers(asked: &Asked, response: &Response) -> Vec<(String, Vec<u8>)> {
    let mut all = every_header(response);
    if response.tainting == "cors" && !response.is_by_worker {
        let is_list = |name: &str| name.eq_ignore_ascii_case("access-control-expose-headers");
        let listed = all.iter().filter(|(name, _)| is_list(name));
        let listed = exposed_names(listed.map(|(_, value)| &value[..]));
        let includes = asked.credentials == Credentials::Include;
        all.retain(|(name, _)| exposed_response_header(name.as_bytes(), &listed, includes));
    }
    all
}

fn nothing() -> Reply {
    Reply {
        address: String::new(),
        redirected: false,
        filter: Filter::Opaque,
        status: 0,
        status_text: Vec::new(),
        headers: Vec::new(),
        body: Vec::new(),
        violates: Vec::new(),
        referrer: String::new(),
        load: Box::new(Load::none()),
        served: None,
    }
}

/// What a page may know of how the response came: Resource Timing §4.3.
pub fn load(response: &Response, is_navigation: bool) -> Load {
    let is_kept = response.timing.is_kept();
    // No status and no type of an opaque response is told, though its server allows its times.
    let is_opaque = response.tainting == "opaque";
    let kinds = response.headers.iter();
    let kinds = kinds.filter(|of| of.name.eq_ignore_ascii_case(b"content-type"));
    let kinds: Vec<&[u8]> = kinds.map(|of| &of.value[..]).collect();
    let kind = mime_sniff::supplied(&kinds)
        .0
        .filter(|_| !is_opaque)
        .map(|kind| kind.minimized());
    Load {
        timing: (!is_kept).then(|| {
            let timing = &response.timing;
            timing.told(&response.url_list, &response.headers, is_navigation)
        }),
        worker: if is_kept {
            response.timing.worker(is_navigation)
        } else {
            0
        },
        routed: if is_kept {
            response.timing.routed()
        } else {
            Routed::NONE
        },
        kind: Str::cut(&kind.unwrap_or_default()),
        status: if is_opaque { 0 } else { response.status.into() },
        length: if response.timing.is_far() {
            0
        } else {
            response.length
        },
    }
}

/// Fetch §2.2.6 Responses, "filtered response".
fn filtered(asked: &Asked, response: Response) -> Reply {
    let address = response.url_list.last();
    let address = address.expect("a response's URL list is never empty");
    let headers = match response.tainting {
        "opaque" => Vec::new(),
        _ => shown_headers(asked, &response),
    };
    let whole = Reply {
        load: Box::new(load(&response, asked.destination == Destination::Frame)),
        address: address.clone(),
        redirected: response.url_list.len() > 1,
        filter: Filter::Basic,
        status: response.status,
        status_text: response.status_text,
        headers,
        body: response.body,
        violates: response.violates.into(),
        referrer: response.referrer.unwrap_or_default(),
        served: response.served,
    };
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let all = response.headers.iter();
    match response.tainting {
        "basic" => whole,
        "cors" => Reply {
            filter: Filter::Cors,
            ..whole
        },
        "opaque" if asked.destination == Destination::None => Reply {
            violates: whole.violates,
            // A link that asked for the next page hears whether it came.
            status: match asked.is_prefetch && (200..300).contains(&whole.status) {
                true => 200,
                false => 0,
            },
            // Its own worker the page may know of.
            load: Box::new(Load {
                worker: response.timing.worker(false),
                routed: response.timing.routed(),
                ..Load::none()
            }),
            ..nothing()
        },
        "opaque" => Reply {
            // What a style sheet names is relative to where it came from, which no script is told.
            address: match asked.destination {
                Destination::Style => whole.address.clone(),
                _ => String::new(),
            },
            redirected: false,
            filter: Filter::Opaque,
            // Whether a text is a script or a style sheet, and in what encoding, and whether an image is a drawing, and one that another
            // document may have without asking.
            headers: match asked.destination {
                Destination::Script | Destination::Style | Destination::Image => all
                    .filter(|of| {
                        let is_image = asked.destination == Destination::Image;
                        of.name.eq_ignore_ascii_case(b"content-type")
                            || is_image && of.name.eq_ignore_ascii_case(b"cache-control")
                    })
                    .map(|of| (text(&of.name), of.value.clone()))
                    .collect(),
                _ => Vec::new(),
            },
            // What is only asked for ahead is there or not, and a report has no answer.
            body: match shapes::uses_opaque(&asked.destination) {
                true => whole.body,
                false => Vec::new(),
            },
            ..whole
        },
        tainting => unreachable!("no response is {tainting}"),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use apiclient_messages::{Cache, Document, FrameOf, Request, Str, Way};
    use apiclient_net::Header;
    use apiclient_zone::egress_policy::DocRecord;

    #[test]
    fn a_server_has_what_is_at_an_address_of_its_scheme() {
        let is = [
            "http://a.test/",
            "https://a.test/",
            "http+x:text/html,a",
            "data:,",
        ];
        assert_eq!(is.map(is_served), [true, true, false, false]);
    }

    pub fn document() -> DocumentRecord {
        let address = "https://a.test/p";
        DocumentRecord {
            name: "d1".to_owned(),
            place: DocumentPlace::new(
                address.to_owned(),
                crate::fetch::origin_of_url(&url::Url::parse(address, None).expect("an address")),
            ),
            referrer_policy: apiclient_zone::request_referrer::ReferrerPolicy::default(),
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
            prohibits_mixed: true,
            permissions: Arc::default(),
        }
    }

    pub fn asked() -> Asked {
        Asked {
            document: Document(1),
            client: Client::Itself,
            request: Request(1),
            at: 0,
            way: Way {
                forced: false,
                pinned: false,
            },
            method: "POST".to_owned(),
            address: "https://api.test/x".to_owned(),
            mode: Mode::Cors,
            credentials: Credentials::Include,
            cache: Cache::Default,
            redirect: Redirect::Follow,
            destination: Destination::None,
            by: None,
            referrer: None,
            policy: Policy::Unstated,
            is_prefetch: false,
            keepalive: false,
            frame: None,
            integrity: String::new(),
            guards: Vec::new(),
            headers: vec![("X-A".to_owned(), b"1".to_vec())],
            body: Some(b"{}".to_vec()),
            own: None,
            wants: Wants::Whole,
        }
    }

    fn response(tainting: &'static str) -> Response {
        let header = |name: &str, value: &str| Header {
            name: name.as_bytes().to_vec(),
            value: value.as_bytes().to_vec(),
        };
        Response {
            status: 200,
            status_text: b"OK".to_vec(),
            headers: vec![
                header("Content-Type", "text/plain"),
                header("X-Token", "t"),
                header("Access-Control-Expose-Headers", "x-other"),
            ],
            url_list: [
                "https://api.test/x".to_owned(),
                "https://api.test/y".to_owned(),
            ]
            .into(),
            body: b"body".to_vec(),
            stream: None,
            tainting,
            computed_type: String::new(),
            referrer: None,
            violates: Box::default(),
            sent_on: Box::default(),
            came_back: None,
            is_posted: false,
            is_for_own_site: false,
            served: None,
            fetch: None,
            is_by_worker: false,
            is_credentialed: false,
            timing: crate::fetch_timing::FetchTiming::now(),
            length: 0,
        }
    }

    /// Whose request it is, and how its path came to be, is what the egress decision reads.
    #[test]
    fn a_request_is_judged_by_its_way() {
        let now = Instant::now();
        let own = request(&asked(), (&document(), None), true, now, 7).expect("a request");
        assert_eq!(
            (own.provenance, own.pinned),
            (Reach::Derived, Pinned::Unpinned)
        );
        assert_eq!(
            (own.address, own.body_class),
            (Bytes::Concrete, Body::Concrete)
        );
        assert_eq!(own.asker, Role::Person.into());
        assert_eq!(own.client.expect("its document").url(), document().url());
        let way = Way {
            forced: true,
            pinned: true,
        };
        let other = request(
            &Asked { way, ..asked() },
            (&document(), None),
            false,
            now,
            7,
        )
        .expect("a request");
        assert_eq!(
            (other.provenance, other.pinned),
            (Reach::Forced, Pinned::Pinned)
        );
        assert_eq!(other.asker, Role::Solving.into());
        let left = request(&asked(), (&document(), None), false, now, 7).expect("a request");
        assert_eq!(left.asker, Role::Solving.into());
        assert_eq!(
            (other.address, other.body_class),
            (Bytes::Example, Body::Example)
        );
    }

    /// What a style sheet names says that sheet as where it comes from, by the zone's record of it.
    #[test]
    fn a_sheet_is_where_what_it_names_comes_from() {
        let now = Instant::now();
        let of = |destination, policy| {
            let sheet = Namer {
                address: "https://cdn.test/a.css".to_owned(),
                policy,
            };
            let named = Asked {
                destination,
                body: None,
                headers: Vec::new(),
                method: "GET".to_owned(),
                ..asked()
            };
            let page = DocumentRecord {
                referrer_policy: ReferrerPolicy::Origin,
                ..document()
            };
            let own = request(&named, (&page, Some(&sheet)), true, now, 7).expect("a request");
            assert_eq!(own.referrer.as_deref(), Some(&sheet.address[..]));
            own.referrer_policy
        };
        assert_eq!(of(Destination::Style, None), ReferrerPolicy::Origin);
        assert_eq!(of(Destination::Font, None), ReferrerPolicy::default());
        let said = Some(ReferrerPolicy::NoReferrer);
        assert_eq!(of(Destination::Style, said), ReferrerPolicy::NoReferrer);
        assert_eq!(of(Destination::Font, said), ReferrerPolicy::NoReferrer);
    }

    /// A script has the policy for what it imports from its own reply, or from what imported it.
    #[test]
    fn a_script_hands_its_policy_down() {
        let of = |policy: &Policy, stated: Option<&str>, by: Option<&Namer>| {
            let asked = Asked {
                destination: Destination::Script,
                policy: policy.clone(),
                ..asked()
            };
            let headers = stated.map(|value| Header {
                name: b"Referrer-Policy".to_vec(),
                value: value.as_bytes().to_vec(),
            });
            let mut brought = response("basic");
            brought.headers = headers.into_iter().collect();
            Namer::of(&asked, &Outcome::Response(brought), by).expect("a script names others")
        };
        let none = Policy::Unstated;
        assert_eq!(of(&none, None, None).policy, None);
        let root = of(&Policy::NoReferrer, None, None);
        assert_eq!(root.policy, Some(ReferrerPolicy::NoReferrer));
        assert_eq!(of(&none, None, Some(&root)).policy, root.policy);
        let own = of(&Policy::NoReferrer, Some("unsafe-url"), Some(&root));
        assert_eq!(own.policy, Some(ReferrerPolicy::UnsafeUrl));
    }

    /// A worker that is no document of its own has less than the document that made it, whatever its renderer says.
    #[test]
    fn a_worker_without_an_address_has_no_more_than_its_page() {
        let of = |client| {
            let asked = Asked { client, ..asked() };
            let own = request(&asked, (&document(), None), true, Instant::now(), 7);
            let own = own.expect("a request");
            let client = own.client.expect("its document");
            (
                own.referrer.is_some(),
                client.origin().clone(),
                client.is_worker,
            )
        };
        let origin = document().origin().clone();
        assert_eq!(of(Client::Itself), (true, origin.clone(), false));
        assert_eq!(of(Client::Blob), (false, origin.clone(), true));
        assert_eq!(of(Client::Frame), (false, origin, false));
        assert_eq!(of(Client::Data), (false, Origin::Opaque(7), true));
    }

    /// A redirect that names no address is opaque for who follows none, and for who takes none it is a response as any.
    #[test]
    fn a_redirect_to_nowhere() {
        let of = |redirect| {
            let asked = Asked {
                redirect,
                wants: Wants::Pieces,
                ..asked()
            };
            let moved = || Response {
                status: 302,
                ..response("basic")
            };
            let begun = begins(&asked, Outcome::Response(moved())).expect("it left");
            let whole = answer(&asked, Outcome::Response(moved()));
            (begun.first, begun.is_opaque, whole)
        };
        let opaque = Reply {
            address: "https://api.test/x".to_owned(),
            filter: Filter::OpaqueRedirect,
            ..nothing()
        };
        let (first, is_opaque, whole) = of(Redirect::Manual);
        assert_eq!((first, is_opaque), (Comes::Head(opaque.clone()), true));
        assert_eq!(whole, Answer::Reply(opaque));
        let (first, is_opaque, whole) = of(Redirect::Error);
        assert!(matches!(&first, Comes::Head(of) if of.status == 302));
        assert!(!is_opaque && matches!(&whole, Answer::Reply(of) if of.status == 302));
    }

    /// A renderer that asks for what no page can is none of ours any more.
    #[test]
    fn what_no_page_can_ask_is_refused() {
        let with = |name: &str, value: &[u8]| Asked {
            headers: vec![(name.to_owned(), value.to_vec())],
            ..asked()
        };
        let method = |method: &str| Asked {
            method: method.to_owned(),
            ..asked()
        };
        for wrong in [
            with("Origin", b"https://bank.test"),
            with("cookie", b"a=b"),
            with("Sec-Fetch-Site", b"none"),
            with("a b", b"1"),
            with("X-A", b"1\r\nCookie: a=b"),
            method("trace"),
            method("GET / HTTP/1.1\r\n"),
            method(""),
            method("GET"),
        ] {
            assert!(
                request(&wrong, (&document(), None), true, Instant::now(), 7).is_err(),
                "{wrong:?}"
            );
        }
    }

    /// The document of a frame comes to the renderer that asks at its own origin alone.
    #[test]
    fn a_far_document_is_none_for_this_renderer() {
        let goes = |address: &str, sandbox: Option<&str>| {
            let asked = Asked {
                address: address.to_owned(),
                destination: Destination::Frame,
                mode: Mode::Navigate,
                frame: Some(FrameOf {
                    window: apiclient_messages::windows::Navigable(1),
                    name: Str::new("").expect("it is short"),
                    sandbox: Flags::of(sandbox).into(),
                    allow: Str::new("").expect("it is short"),
                    allows_full_screen: false,
                    declared: Str::new("").expect("it is short"),
                    replaces: true,
                    goes: 0,
                }),
                ..asked()
            };
            is_far(&asked, &document())
        };
        assert!(!goes("https://a.test/x", None));
        assert!(!goes(
            "https://a.test/x",
            Some("allow-scripts ALLOW-same-origin")
        ));
        assert!(goes("https://a.test/x", Some("allow-scripts")));
        assert!(goes("https://b.test/x", None) && goes("http://a.test/x", None));
        assert!(goes("about:srcdoc", Some("")) && goes("data:text/html,a", None));
    }

    #[test]
    fn a_renderer_is_sent_what_the_page_may_have() {
        let sent =
            |asked: &Asked, tainting| match answer(asked, Outcome::Response(response(tainting))) {
                Answer::Reply(reply) => reply,
                other => panic!("{other:?}"),
            };
        let names = |reply: &Reply| {
            let names = reply.headers.iter().map(|of| of.0.clone());
            names.collect::<Vec<_>>()
        };
        let basic = sent(&asked(), "basic");
        assert_eq!((names(&basic).len(), basic.redirected), (3, true));
        assert_eq!(basic.address, "https://api.test/y");
        let cors = sent(&asked(), "cors");
        assert_eq!(names(&cors), ["Content-Type"]);
        assert_eq!(cors.body, b"body");
        assert_eq!(sent(&asked(), "opaque"), nothing());
        let ahead = Asked {
            is_prefetch: true,
            ..asked()
        };
        let came = Reply {
            status: 200,
            ..nothing()
        };
        assert_eq!(sent(&ahead, "opaque"), came);
        let script = Asked {
            destination: Destination::Script,
            ..asked()
        };
        let script = sent(&script, "opaque");
        assert_eq!((script.status, names(&script)), (200, names(&cors)));
        assert_eq!((&script.address[..], &script.body[..]), ("", &b"body"[..]));
        let declined = answer(&asked(), Outcome::Declined("provenance=forced".to_owned()));
        assert_eq!(declined, Answer::Unsent);
    }
}
