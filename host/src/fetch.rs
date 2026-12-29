//! The trusted zone's fetch: one request of a page, or the document of an address the person named, judged by the egress decision
//! at every hop, sent through the network process, and answered with what the asker may have of the reply. The zone's own records
//! (the document's origin and URL, the cookie store, the HTTP cache) compose the request; the asker states what the page asked.
//! Who answers is the egress decision's answerer: the visit's own acts are fetched, and the tool's act that is identical to one
//! already sent is answered from that one's record.
//!
//! Residual. Not covered: Fetch §4.3 Scheme fetch for other schemes than HTTP(S), the use-CORS-preflight flag of an XMLHttpRequest whose upload has
//! listeners, and the use-URL-credentials flag. The next diff builds: the first flag as a part of `ToHost::Ask`. Absence shows as: no `OPTIONS`
//! before such a request, where Chrome 159 sends one.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use url::Url;

use apiclient_check::dfail;
use apiclient_messages::service_workers::Registration;
use apiclient_messages::visit::NavigationType;
use apiclient_messages::{Credentials, Redirect, Str};
use apiclient_net::server_auth::{Challenged, ServerAuth};
use apiclient_net::stream::FromStream;
use apiclient_net::web_socket::{FromSocket, Open as OpenSocket};
use apiclient_net::{
    CredentialState, Header, NetProcess, PrivacyMode, Protocol, Reply, Request, SendError,
    request_priority_to_string,
};
use apiclient_net_stack::base::auth::{AuthChallengeInfo, AuthCredentials};
use apiclient_net_stack::base::request_priority::RequestPriority;
use apiclient_net_stack::json_object;
use apiclient_sandbox::platform;
use apiclient_view::endpoint::{Answerer as By, Outcome as ObservedOutcome};
use apiclient_zone::chrome_request::{
    CacheMode, Composed, Composition, PreflightComposition, SUBPROTOCOLS, WebSocketComposition,
    compose, compose_preflight, compose_websocket,
};
use apiclient_zone::clear_site_data;
use apiclient_zone::cors::cors_check;
use apiclient_zone::cors_preflight::{self, Asked, Matched, PreflightCache};
use apiclient_zone::egress_policy::{
    ALL_SIGNALS, Actor, Admission, Answerer, Asker, Body, Bytes, Decision, DocRecord, Driven,
    Facts, Pinned, Reach, Role, Signal, Table, Vector, Zone, method_is_safe, signal_name,
    signal_usable, signal_value_name,
};
use apiclient_zone::egress_url::{NoAddress, origin_serialization, widenable};
use apiclient_zone::observed;
use apiclient_zone::orb;
use apiclient_zone::strict_transport::StrictTransport;
use apiclient_zone::subresource_integrity::Integrity;

use crate::answer_record::AnswerRecord;
use crate::document_place::DocumentPlace;
use crate::embedder_policy;
use crate::fetch_timing::FetchTiming;
use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::Standing;

use crate::grant_store::GrantStore;
use crate::history_store;
use crate::isolation::{Isolation, Stopped, Travels, Way};
use crate::opener_policy::{self, SentOn};
use crate::protected_sites::ProtectedSites;
use crate::site::{self, Site};
use apiclient_cookies::{Carried, CookieStore};
use apiclient_messages::cookies::{Partition, Place, Sent, Source};
use apiclient_zone::request_referrer::{ReferrerPolicy, request_origin_header, request_referrer};
use csp::mixed_content::{self, Mixed};
use csp::permissions::Policy as Permissions;
use csp::sandbox::Flags;
use fetch_metadata::{Destination, Mode, Origin, potentially_trustworthy};
use http_cache::{Field, HttpCache, Key, Plan, Stale, Transaction};
use request_headers::{has_unsafe_request_header, safelisted_method, unsafe_request_header_names};

mod workers;

pub use workers::{
    BROWSERS, Brought, Navigation, News as WorkerNews, Reply as WorkerReply, headers_of, is_workers,
};

/// The zone's own record of a document it provisioned: its name, its URL, its origin and how it was reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentRecord {
    pub name: String,
    pub place: DocumentPlace,
    /// Its policy container's.
    pub referrer_policy: ReferrerPolicy,
    pub record: DocRecord,
    /// Whether it is a worker.
    pub is_worker: bool,
    /// Whether it, or a document around it, is of another site than the page: RFC 6265bis-22 §5.2.1 has it no "site for cookies" then.
    pub is_cross_site: bool,
    /// Whether what it asks for has no cookie but those with `SameSite=None`: a SharedWorker that was made with `sameSiteCookies: "none"`.
    pub is_without_same_site: bool,
    /// HTML §7.1.5 Sandboxing: its "active sandboxing flag set".
    pub sandbox: Flags,
    /// Its policy container's.
    pub embedder: embedder_policy::Policy,
    /// HTML §8.1.3.6 "secure context": its origin and those of all documents around it are potentially trustworthy.
    pub is_secure: bool,
    /// Mixed Content §4.3 "Does settings prohibit mixed security contexts?": it came by `https:`, or a document around it did.
    pub prohibits_mixed: bool,
    pub permissions: Arc<Permissions>,
}

impl DocumentRecord {
    pub fn url(&self) -> &str {
        self.place.url()
    }

    pub fn origin(&self) -> &Origin {
        self.place.origin()
    }
}

/// HTML §7.1.1's serialization of an origin; an opaque origin by the zone's id for it.
pub fn serialized_origin(origin: &Origin) -> String {
    match origin {
        Origin::Tuple { scheme, host, port } => match port {
            Some(p) => format!("{scheme}://{host}:{p}"),
            None => format!("{scheme}://{host}"),
        },
        Origin::Opaque(id) => format!("opaque:{id}"),
    }
}

/// The same as an address, or none for one that is no one else's.
pub fn address_of(origin: &Origin) -> Option<Url> {
    match origin {
        Origin::Opaque(_) => None,
        origin => Url::parse(&serialized_origin(origin), None),
    }
}

/// Fetch §2.2.5 Requests' response tainting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tainting {
    Basic,
    Cors,
    Opaque,
}

impl Tainting {
    fn word(self) -> &'static str {
        match self {
            Tainting::Basic => "basic",
            Tainting::Cors => "cors",
            Tainting::Opaque => "opaque",
        }
    }
}

/// One request, every fact the zone judges and composes it from. `client` is the zone's record of the
/// document it is made from, None for a navigation a person typed.
#[derive(Clone)]
pub struct FetchRequest {
    pub method: String,
    pub url: String,
    pub destination: Destination,
    pub mode: Mode,
    pub credentials: Credentials,
    /// Fetch §2.2.5: the referrer's URL, or none for "no-referrer".
    pub referrer: Option<String>,
    pub referrer_policy: ReferrerPolicy,
    pub page_headers: Vec<(Vec<u8>, Vec<u8>, Bytes)>,
    pub body: Option<Vec<u8>>,
    pub body_class: Body,
    pub provenance: Reach,
    pub pinned: Pinned,
    pub driven: Driven,
    pub address: Bytes,
    pub actor: Actor,
    /// Fetch §2.2.5's use-CORS-preflight flag: XHR §3.5.6 step 6 sets it when the upload listener is true.
    pub use_cors_preflight: bool,
    /// Fetch §2.2.5's integrity metadata, empty for none.
    pub integrity: String,
    pub cache_mode: CacheMode,
    /// The body of the response is wanted as it comes: `Response::stream`.
    pub streams: bool,
    /// Of an EventSource alone: HTML §9.2.4 The `Last-Event-ID` header, whose value is empty where there is none.
    pub last_event_id: Option<Vec<u8>>,
    /// When real time reaches the moment that the page's clock stood at as it asked: it leaves no sooner.
    pub not_before: Instant,
    /// Whether its page did something before it that the session has not done yet, as setting a cookie is: it leaves behind that.
    pub is_behind: bool,
    pub client: Option<DocumentRecord>,
    /// The way by which it came to its first address before: of a history entry. Empty where that is the client's alone.
    pub way: Way,
    /// Of a navigation of a tab.
    pub travels: Option<Travels>,
    /// Of the document of a frame: the origins of those around it.
    pub around: Arc<[Origin]>,
    /// It shows the person an attack, and goes where the attacker's page has it go: `isolation` does not stop it.
    pub is_attack: bool,
    /// Fetch §2.2.5's "user-activation" of a navigation.
    pub user_activation: bool,
    /// Who asks: the person, whose visit a page's own act and a typed navigation are, the tool, or the person's send.
    pub asker: Asker,
    /// Whether a redirect ends the fetch with `Outcome::Redirect`, for its asker to judge the target before it is requested.
    pub asks_redirects: bool,
    /// Fetch §2.2.5's initiator is "prefetch": a link asks for what another page may use, and this one reads nothing of it.
    pub is_prefetch: bool,
    /// Content Security Policy Level 3 §4.1.2: what its client's policies have to say of the addresses that redirects lead to, each with
    /// whether it is enforced.
    pub guards: Arc<[(bool, csp::Guard)]>,
    /// Fetch §2.2.5's keepalive: the person's world's request goes on after its fetch group ended.
    pub keepalive: bool,
    /// Mixed Content §4.1: a picture, a sound or a video, but one of a source set.
    pub is_upgradeable: bool,
    /// It sends a form, and the person is asked before that goes out in the clear from a page that came by `https:`.
    pub asks_for_form: bool,
    /// Fetch §2.2.5's "service-workers mode" is "all": one may answer it, which hears this redirect mode.
    pub by_worker: Option<Redirect>,
    /// Of a navigation, how it came to be.
    pub how: NavigationType,
}

/// A reply: the final response, its URL list, its filtered type and computed MIME type.
#[derive(Clone)]
pub struct Response {
    pub status: u16,
    pub status_text: Vec<u8>,
    pub headers: Vec<Header>,
    pub url_list: Box<[String]>,
    pub body: Vec<u8>,
    /// The send whose reply it is, where the request says that it `streams`: the body comes as NetProcess::take_stream_events tells it, and
    /// `body` is empty.
    pub stream: Option<u64>,
    pub tainting: &'static str,
    pub computed_type: String,
    /// The `Referer` of the last request of its URL list.
    pub referrer: Option<String>,
    /// Those of the request's guards that an address behind a redirect did not match.
    pub violates: Box<[u32]>,
    /// Those of the URL list before the last, each with what its response stated for a navigation.
    pub sent_on: Box<[SentOn]>,
    /// Which of the URL list brought its tab back into a site that is isolated: `Isolation::comes_back`.
    pub came_back: Option<u8>,
    /// The request that it answers had a body, which a redirect may have taken from it.
    pub is_posted: bool,
    /// Whether the request had what one of another site's page has not and the server may have answered by: a cookie of SameSite=Strict, or
    /// where the response varies by `Sec-Fetch-Site`, another value of that.
    pub is_for_own_site: bool,
    pub timing: Box<FetchTiming>,
    /// The registration whose service worker serves the document or the worker that it brings, and the fetch that it came of: what the session adds.
    pub served: Option<Box<Registration>>,
    pub fetch: Option<FetchId>,
    /// Whether a service worker answered. What it had of another origin has no header that the page may not read.
    pub is_by_worker: bool,
    /// Fetch §2.2.6 "request-includes-credentials".
    pub is_credentialed: bool,
    /// How long the body was before its codings, or 0 of one that streams.
    ///
    /// Residual. Not covered: one that the HTTP cache had, of which this is the length behind them. The next diff builds: the length in
    /// the cache's entry. Absence shows as: a cached script whose `encodedBodySize` is its `decodedBodySize`.
    pub length: u64,
}

/// How a fetch ended. `Declined` is the zone's own refusal, by the signal and its value; `NetworkError` is Fetch's network error, and
/// `Lost` the one that the connection has the blame of and none of Fetch's rules.
// One is there for a moment, so its size is nobody's room.
#[allow(clippy::large_enum_variant)]
pub enum Outcome {
    Declined(String),
    NetworkError {
        why: String,
    },
    Lost {
        why: String,
    },
    /// A navigation that another site begins, to one that the person isolated: nothing was sent there.
    /// Of a tab.
    Form(Box<Held>),
    Walled(Box<Stopped>),
    /// The document of a frame that `mixed_content` blocks: Chrome 159 leaves the one there that was, as if there were no navigation.
    Mixed,
    /// A network error, since an address behind a redirect did not match these of the request's guards, of which one is enforced.
    Forbidden(Vec<u32>),
    Response(Response),
    /// A redirect whose target has not been requested, for a request that asks its redirects.
    Redirect(Box<Paused>),
}

/// The invariant of a consumer that never asks for redirects.
pub const UNASKED_REDIRECT: &str = "a fetch that does not ask its redirects ended at one";

/// A fetch at a redirect: `ZoneFetch::resume` requests its target.
#[derive(Clone)]
pub struct Paused {
    f: Fetch,
    /// The target, serialized. One Fetch §4.5 HTTP-redirect fetch refuses (a scheme but http or https) is stated too,
    /// and cannot be resumed.
    pub target: String,
    pub resumable: bool,
    /// The redirect's own response, whose body is not kept.
    pub response: Response,
}

/// A form that waits for the person's word: see `FetchRequest::asks_for_form`.
pub struct Held(Fetch);

impl Held {
    /// Where it would go.
    pub fn address(&self) -> &Url {
        self.0.url_list.last().expect("a URL list is never empty")
    }
}

/// How a hop ends its fetch before a response: the zone's refusal, or Fetch's network error with whether the
/// request left (Outcome's two arms, without a response's size).
#[derive(Clone, Debug)]
pub enum Stop {
    Declined(String),
    NetworkError {
        why: String,
    },
    Lost {
        why: String,
    },
    Walled(Box<Stopped>),
    /// Of a frame.
    Mixed,
}

impl Stop {
    fn outcome(self) -> Outcome {
        match self {
            Stop::Declined(t) => Outcome::Declined(t),
            Stop::NetworkError { why } => Outcome::NetworkError { why },
            Stop::Lost { why } => Outcome::Lost { why },
            Stop::Walled(of) => Outcome::Walled(of),
            Stop::Mixed => Outcome::Mixed,
        }
    }
}

/// Mixed Content §4.4: what becomes of a hop to this address. The person's own send goes where they saw that it does, and so does a tab.
fn mixed(r: &FetchRequest, current: &Url) -> Mixed {
    let is_prohibited = r.client.as_ref().is_some_and(|of| of.prohibits_mixed);
    match is_prohibited && r.destination != Destination::Document && r.asker != Asker::PersonSend {
        true => mixed_content::becomes(current, r.is_upgradeable),
        false => Mixed::Goes,
    }
}

/// Storage Access Headers, the `Sec-Fetch-Storage-Access` header: whether the hop of `f` to `current` would carry the cookies of a third
/// party (CookieSettingsBase::GetStorageAccessStatus). Chrome 159's default settings give it all of them: "active".
fn is_third_party(f: &Fetch, current: &Url) -> bool {
    f.r.credentials == Credentials::Include && is_within_another(f, current)
}

/// Whether the hop of `f` to `current` is no top-level navigation, and a document around who asks, or whom it is for, is of another site than the page.
fn is_within_another(f: &Fetch, current: &Url) -> bool {
    let (Some(client), Some(top_level)) = (&f.r.client, &f.top_level) else {
        return false;
    };
    let is_other = |site: Site| site != *top_level;
    // The document that has a frame go somewhere need not be one that the frame is in: testing/wire_frame_goes_native.mjs.
    let is_frames = f.brings.is_navigation();
    f.brings != Destination::Document
        && (client.is_cross_site
            || is_other(Site::of_url(current))
            || !is_frames && is_other(Site::of_origin(client.origin())))
}

/// Isomorphic decode (Infra §4.6 Strings), the text form a header's bytes cross as.
pub fn isomorphic(b: &[u8]) -> String {
    b.iter().map(|&c| char::from(c)).collect()
}

/// Fetch §2.2.2 Headers: get a header — every value of `name` joined by `, `, or None.
pub fn get(headers: &[Header], name: &str) -> Option<Vec<u8>> {
    let mut out: Option<Vec<u8>> = None;
    for h in headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case(name.as_bytes()))
    {
        match &mut out {
            None => out = Some(h.value.clone()),
            Some(v) => {
                v.extend_from_slice(b", ");
                v.extend_from_slice(&h.value);
            }
        }
    }
    out
}

/// Referrer Policy §8.1 Parse a referrer policy from a Referrer-Policy header: the last token that names one.
pub fn stated_policy(headers: &[Header]) -> Option<ReferrerPolicy> {
    let value = isomorphic(&get(headers, "Referrer-Policy")?);
    let mut tokens = value.split(',').rev();
    tokens.find_map(|token| ReferrerPolicy::named(token.trim()))
}

/// RFC 6266 §4.2 Disposition Type: any but `inline` is an attachment, as RFC 2183 §2.8 has it of one that is not known.
pub fn is_attachment(headers: &[Header]) -> bool {
    get(headers, "Content-Disposition").is_some_and(|value| {
        let kind = value.split(|&b| b == b';').next().unwrap_or_default();
        let kind = kind.trim_ascii();
        !kind.is_empty() && !kind.contains(&b'=') && !kind.eq_ignore_ascii_case(b"inline")
    })
}

/// Fetch §3.6 determine nosniff: the first value of `X-Content-Type-Options` (get, decode, and split) is
/// `nosniff`, ASCII case-insensitively.
fn nosniff(headers: &[Header]) -> bool {
    get(headers, "X-Content-Type-Options").is_some_and(|v| {
        let first = v.split(|&b| b == b',').next().unwrap_or(&[]);
        first.trim_ascii().eq_ignore_ascii_case(b"nosniff")
    })
}

pub fn origin_of_url(u: &Url) -> Origin {
    match u.origin() {
        url::Origin::Tuple { scheme, host, port } => Origin::Tuple { scheme, host, port },
        url::Origin::File | url::Origin::Opaque => Origin::Opaque(0),
    }
}

/// The address by which a document reads and writes cookies: HTML §3.1.4 "cookie-averse Document object" has none, nor has one whose origin is no
/// one else's. One that no server brought has those of its origin.
fn cookie_url(document: &DocumentRecord) -> Option<Url> {
    let own = address_of(document.origin())?;
    let url = Url::parse(document.url(), None).expect("the zone's record has a URL");
    let is_brought = matches!(url.scheme(), "http" | "https");
    Some(if is_brought { url } else { own })
}

/// CHIPS §2.2: where the cookies are that are kept by the page too, of a document or for a request. `is_within_another`: one around it is of another
/// site than the page.
fn cookie_partition(top_level: &Site, is_within_another: bool) -> Partition {
    Partition {
        site: Str::cut(&top_level.key()),
        is_within_another,
    }
}

/// Where the cookies of an address are. None for one that is longer than any that is sent.
fn cookie_place(u: &Url, partition: &Partition) -> Option<Place> {
    // Chrome 159 has a cookie that is `Secure` from and for this machine by plain HTTP too.
    let is_secure = matches!(u.scheme(), "https" | "wss")
        || fetch_metadata::potentially_trustworthy(&origin_of_url(u));
    Some(Place {
        is_secure,
        is_address: !matches!(u.host(), Some(url::Host::Domain(_))),
        host: Str::new(u.host_str().unwrap_or_default())?,
        path: Str::new(u.path())?,
        partition: partition.clone(),
    })
}

/// What one hop is answered with: a reply from the network, the HTTP cache or an earlier answer's record.
#[derive(Clone, Debug)]
pub struct Answer {
    status: u16,
    status_text: Vec<u8>,
    headers: Vec<Header>,
    body: Vec<u8>,
}

/// Whether it is a validation or a redirect to somewhere, whose body nobody reads. One that names no address is a response as any.
fn leads_on(reply: &Reply) -> bool {
    match reply.status {
        304 => true,
        301 | 302 | 303 | 307 | 308 => get(&reply.headers, "location").is_some(),
        _ => false,
    }
}

impl Answer {
    fn of(r: http_cache::Response) -> Answer {
        Answer {
            status: r.status,
            status_text: r.status_text,
            headers: r
                .headers
                .into_iter()
                .map(|(name, value)| Header { name, value })
                .collect(),
            body: r.body,
        }
    }

    fn of_reply(r: &Reply) -> Answer {
        Answer {
            status: r.status,
            status_text: r.status_text.clone(),
            headers: r.headers.clone(),
            body: r.body.clone(),
        }
    }
}

/// URLRequestHttpJob::DeterminePrivacyMode (url_request_http_job.cc at 159.0.8154.112) for a send whose
/// credentials are `include_credentials`. Without credentials the request still sends client certificates
/// (services/network's ShouldSendClientCertificates while kOmitCorsClientCert is disabled, its default), so its
/// mode is PRIVACY_MODE_ENABLED. With them, the cookie settings answer (CookieSettings::IsPrivacyModeEnabled):
/// the zone's one store blocks no site's cookies, so state is allowed and the mode is PRIVACY_MODE_DISABLED.
fn privacy_mode(include_credentials: bool) -> PrivacyMode {
    if include_credentials {
        PrivacyMode::Disabled
    } else {
        PrivacyMode::Enabled
    }
}

/// One act: a hop's request as composed from the page's request and the zone's record of its document, before
/// Fetch §4.6 HTTP-network-or-cache fetch appends what the zone's own state answers when the request is sent (the
/// `Cookie` header from the one store, the HTTP cache's validators), and whether credentials are included, the
/// credential-state signal. It is the zone's one request identity: an act equal in every field to one already
/// sent is answered from that answer's record and never sent again; a re-execution composes the same act
/// whatever the store holds when it asks.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Act {
    request: Request,
    credentialed: bool,
}

/// A person's send before it leaves: its act, and the names of the cookies the store answers it now,
/// an empty one a cookie with no name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    act: Act,
    pub cookies: Vec<String>,
}

impl Preview {
    pub fn method(&self) -> &str {
        &self.act.request.method
    }

    pub fn url(&self) -> &str {
        &self.act.request.url
    }

    /// The header fields in the order sent, `Cookie` aside.
    pub fn headers(&self) -> Vec<(String, String)> {
        let fields = self.act.request.headers.iter();
        fields
            .map(|h| (isomorphic(&h.name), isomorphic(&h.value)))
            .collect()
    }

    pub fn body(&self) -> Option<&[u8]> {
        self.act.request.body.as_deref()
    }
}

/// One exchange of a hop: its act, who answers it (the egress decision's answerer), the decision's refusal or the
/// grant it admitted the act by, the HTTP cache key and the network partition it is sent in.
#[derive(Clone)]
struct Exchange {
    act: Act,
    /// Whether its page asks for it with credentials, which a script of a solving path goes without: `ZoneFetch::hop_facts`.
    asks_credentials: bool,
    answerer: Answerer,
    refusal: Option<Refusal>,
    key: Option<Key>,
    partition: String,
    hop: usize,
    /// The names of the cookies the store answered the request that left, an empty one a cookie with no name.
    cookies: Vec<String>,
}

impl Exchange {
    /// Whether the answer to `act` is one to this: the same request, with the credentials that it has or that its page asks for.
    fn is_answered_by(&self, act: &Act) -> bool {
        let is_so = act.credentialed == self.act.credentialed;
        (is_so || act.credentialed == self.asks_credentials) && act.request == self.act.request
    }

    /// The same act as the visit would make it.
    fn as_the_visit(&self) -> Act {
        Act {
            credentialed: self.asks_credentials,
            ..self.act.clone()
        }
    }
}

/// Which request of a hop an exchange carries: Fetch §4.8's CORS-preflight request, or the actual request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Leg {
    /// Neither yet: whether a service worker answers the hop.
    Worker,
    Preflight,
    Actual,
}

/// The HTTP cache key of a request from `r` for `wire` in `partition` (net::HttpCache::GenerateCacheKey's
/// inputs), or None where Fetch §2.7 makes its network partition key transient: an opaque request origin or a page that
/// has one, which Chromium keys no cache entry by.
fn cache_key(
    r: &FetchRequest,
    request_origin: &Origin,
    wire: &Url,
    partition: &Site,
) -> Option<Key> {
    if partition.is_alone() || r.client.is_some() && matches!(request_origin, Origin::Opaque(_)) {
        return None;
    }
    let mut u = wire.clone();
    // HttpUtil::SpecForRequest: no credentials in the key's URL.
    u.set_username("");
    u.set_password("");
    let subframe = matches!(r.destination, Destination::IFrame | Destination::Frame);
    // The client's site is its origin's: an initial about:blank document has the creator's origin and no host.
    let client_site = r.client.as_ref().map(|c| Site::of_origin(c.origin()));
    let frame_site = match &client_site {
        Some(s) if !subframe => s.clone(),
        _ => Site::of_url(wire),
    };
    let cross_site_navigation = r.destination == Destination::Document
        && client_site.is_some_and(|s| s != Site::of_url(wire));
    Some(Key::new(
        &partition.key(),
        &frame_site.key(),
        subframe,
        cross_site_navigation,
        u.as_str(),
    ))
}

/// Each value's bytes, borrowed.
fn slices(v: &[Vec<u8>]) -> Vec<&[u8]> {
    v.iter().map(Vec::as_slice).collect()
}

/// The host's clock in microseconds since the epoch, the HTTP cache's unit.
fn now_micros() -> i64 {
    let us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the host's clock is after the epoch")
        .as_micros();
    i64::try_from(us).expect("microseconds since the epoch fit i64")
}

/// The egress decision's refusal of a hop's act: the refusing signal and its value, as the registry names them,
/// whether the hop is a redirect's, and the facts and signal vector it was judged on, which a proposed grant is
/// judged on again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub signal: &'static str,
    pub value: &'static str,
    pub redirect: bool,
    facts: RecordedFacts,
    vector: Vector,
}

/// An owned copy of the facts one request was judged on (egress_policy's Facts).
#[derive(Clone, Debug, PartialEq, Eq)]
struct RecordedFacts {
    asker: Asker,
    url: String,
    destination: Destination,
    provenance: Reach,
    doc: DocRecord,
    pinned: Pinned,
    actor: Actor,
    driven: Driven,
    address: Bytes,
    body: Body,
    method: String,
    credentialed: bool,
    headers: Option<Vec<Bytes>>,
}

impl RecordedFacts {
    fn of(f: &Facts<'_>) -> RecordedFacts {
        RecordedFacts {
            asker: f.asker,
            url: f.url.to_owned(),
            destination: f.destination,
            provenance: f.provenance,
            doc: f.doc,
            pinned: f.pinned,
            actor: f.actor,
            driven: f.driven,
            address: f.address,
            body: f.body,
            method: f.method.to_owned(),
            credentialed: f.credentialed,
            headers: f.headers.map(<[Bytes]>::to_vec),
        }
    }

    fn facts(&self) -> Facts<'_> {
        Facts {
            asker: self.asker,
            url: &self.url,
            destination: self.destination,
            provenance: self.provenance,
            doc: self.doc,
            pinned: self.pinned,
            actor: self.actor,
            driven: self.driven,
            address: self.address,
            body: self.body,
            method: &self.method,
            credentialed: self.credentialed,
            headers: self.headers.as_deref(),
        }
    }
}

/// The grant that releases the requests one signal value refused at one origin: the gating values every
/// releasable witness of them still lacks there, and each refused request the policy with those values added
/// would let leave, by the zone's order, with the indices of its witnesses that would leave. A request leaves by
/// a widening only once every gating value of it is permitted (egress_policy.rs's decide), so a grant of the
/// refusing value alone releases nothing while another value is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grant {
    /// No grant releases them: the refusing value, or a value each witness also lacks, is one no grant may name.
    None(String),
    Releases {
        permits: Vec<(&'static str, &'static str)>,
        released: Vec<(u64, Vec<usize>)>,
    },
}

impl Refusal {
    /// The refusal in words: the signal and its value.
    fn token(&self) -> String {
        format!(
            "blocked-signal{}:{}={}",
            if self.redirect { "-redirect" } else { "" },
            self.signal,
            self.value
        )
    }
}

/// The egress decision `d` on `facts`' refusal of hop `hop`'s act, if it refused it.
fn refusal_of(d: &Decision, hop: usize, facts: &Facts<'_>) -> Option<Refusal> {
    match d.admitted {
        Admission::Refused(s) => Some(Refusal {
            signal: signal_name(s),
            value: signal_value_name(s, d.vector[s as usize]),
            redirect: hop > 0,
            facts: RecordedFacts::of(facts),
            vector: d.vector,
        }),
        Admission::Default(..) | Admission::Widened(_) => None,
    }
}

/// A document that made a request of the person's world, as the zone recorded it when it asked.
#[derive(Clone, Debug)]
pub struct SentBy {
    pub record: DocumentRecord,
    /// Its top-level traversable's site; None for a request that loads one, which is keyed by its own.
    pub top_level_site: Option<Site>,
}

/// One request of the person's world and its answer: Passive discovery, shown beside the solver's rows and never merged
/// into them.
#[derive(Clone, Debug)]
pub struct PassiveSend {
    pub exchange: observed::Exchange,
    /// None for a navigation the person typed.
    pub sender: Option<SentBy>,
}

/// The requests of solving worlds to one address, by one method, that one signal value had the egress decision refuse: recorded and not sent. What
/// their queries and bodies have the solver's records say (`Record`), so one more adds a sighting, and a witness only where it was judged on a
/// signal vector, leg or hop no earlier sighting was. The decision reads only the URL's origin and host, which the address fixes, and the
/// vector, so the witnesses are bounded by the registry's value spaces and never grow with repeats.
pub struct RefusedRequest {
    pub method: String,
    /// The first of them, whole.
    pub url: String,
    /// The URL's origin in the URL serializer's ASCII form (an IDN as punycode).
    pub origin: String,
    pub signal: &'static str,
    pub value: &'static str,
    pub sightings: u64,
    pub witnesses: Vec<RefusalWitness>,
    /// The revision of its last change.
    changed: u64,
}

/// One distinct way a refused request was judged, as the first sighting judged that way stated it.
pub struct RefusalWitness {
    pub fetch: FetchId,
    pub leg: &'static str,
    pub redirect: bool,
    pub destination: Destination,
    /// The zone's record of the requesting document; None for a request no document made.
    pub requester: Option<DocumentRecord>,
    facts: RecordedFacts,
    vector: Vector,
}

impl RefusalWitness {
    /// The signal vector it was judged on, as `signal=value` words in the registry's order.
    pub fn signals(&self) -> String {
        ALL_SIGNALS
            .iter()
            .map(|&s| {
                format!(
                    "{}={}",
                    signal_name(s),
                    signal_value_name(s, self.vector[s as usize])
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn same_judgement(&self, other: &RefusalWitness) -> bool {
        self.vector == other.vector && self.leg == other.leg && self.redirect == other.redirect
    }
}

/// One fetch the zone is making, named by the id `ZoneFetch::begin` answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FetchId(u64);

impl FetchId {
    #[cfg(test)]
    pub fn for_test(number: u64) -> FetchId {
        FetchId(number)
    }

    /// The fetch's number, in the order the zone began them.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// One hop's facts, computed at its start (Fetch §4.1 Main fetch's steps, which §4.5 HTTP-redirect fetch's
/// recursive main fetch asks again) and held while its preflight or its actual request is out.
#[derive(Clone)]
struct Hop {
    index: usize,
    current: Url,
    /// The URL sent: the current URL without its fragment.
    wire: Url,
    /// Its site's `Site::key`.
    partition: String,
    cookie_partition: Partition,
    pairs: Vec<(Vec<u8>, Vec<u8>)>,
    include_credentials: bool,
    /// See `Exchange::asks_credentials`.
    asks_credentials: bool,
    serialized_origin: String,
    origin_header: Option<String>,
    referer: Option<String>,
    fetch_metadata: Vec<(&'static str, String)>,
    same_site: bool,
    safe_method: bool,
    top_level_navigation: bool,
    body_length: Option<usize>,
    answerer: Answerer,
    refusal: Option<Refusal>,
    /// The grant the egress decision admitted the actual request by, where a widening admitted it.
    key: Option<Key>,
    /// The preflight's answerer, where §4.4 asks one.
    preflight_answerer: Option<Answerer>,
}

impl Hop {
    /// Whether these headers of its response say that it is another for the same request of another site's page.
    fn varies_by_site(&self, headers: &[Header]) -> bool {
        const NAME: &str = "Sec-Fetch-Site";
        let varies = isomorphic(&get(headers, "Vary").unwrap_or_default());
        let mut varies = varies.split(',');
        let mut metadata = self.fetch_metadata.iter();
        varies.any(|name| name.trim().eq_ignore_ascii_case(NAME))
            && !metadata.any(|(name, value)| *name == NAME && value == "cross-site")
    }

    /// Where the cookie store has this hop's cookies.
    fn place(&self) -> Option<Place> {
        cookie_place(&self.current, &self.cookie_partition)
    }

    /// How it is asked for them: RFC 6265bis-22 §5.8.3 Retrieval Algorithm.
    fn sent(&self) -> Sent {
        Sent {
            is_same_site: self.same_site,
            is_safe_method: self.safe_method,
            is_top_level_navigation: self.top_level_navigation,
        }
    }
}

/// A fetch being made: Fetch §2 Infrastructure's fetch params for one request, its request's state as the algorithm
/// mutates it across hops, and the hop that is out.
#[derive(Clone)]
struct Fetch {
    r: FetchRequest,
    top_level: Option<Site>,
    request_origin: Origin,
    doc: DocRecord,
    navigation: bool,
    url_list: Vec<Url>,
    /// Which of these the browser went to by itself from the one before, as `strict` has it. Nobody led there.
    secured: Vec<usize>,
    method: String,
    body: Option<Vec<u8>>,
    body_class: Body,
    page: Vec<(Vec<u8>, Vec<u8>, Bytes)>,
    policy: ReferrerPolicy,
    /// "Request's referrer": of the hop before, whose own is what this one's is made of, so what a redirect cut stays cut.
    referrer: Option<String>,
    tainting: Tainting,
    /// `sent` once a hop of it left for another party, `answered-locally` while every hop was answered from
    /// the HTTP cache or an observed answer's record.
    /// The grant lines (Decision::relied_grant) of every send it issued and of the send that produced every
    /// record it was answered from.
    hop: Option<Hop>,
    /// The send that is out for its actual request, where the body of the reply comes behind its head.
    stream: Option<u64>,
    /// See `Response::violates`.
    violates: Vec<u32>,
    /// See `Response::sent_on`.
    sent_on: Vec<SentOn>,
    /// See `Response::came_back`.
    came_back: Option<u8>,
    /// A request of it had a cookie that one of another site's page has not.
    has_strict_cookies: bool,
    timing: Box<FetchTiming>,
    /// What it brings: its own destination, or that of the navigation which a worker asks for as its own.
    brings: Destination,
    /// How many addresses of its list are of the navigation that it is of, before it began: no response of its own has those.
    before: usize,
    /// Whether its next hop asks for a service worker, where it may have one, whether one redirected it there, and the preflight that is behind that.
    asks_worker: bool,
    is_led_by_worker: bool,
    behind_worker: Option<Box<Exchange>>,
}

impl Fetch {
    fn is_of_site(&self, host: &str) -> bool {
        let is_its = |site: &Site| site.host() == Some(host);
        self.top_level.as_ref().is_some_and(is_its)
            || self.url_list.last().and_then(site::host) == Some(host)
    }

    /// Whether an exchange of it may start under `leaves`.
    fn leaves(&self, leaves: Leaves) -> bool {
        match leaves {
            Leaves::Every => true,
            Leaves::Keepalive => {
                self.r.keepalive
                    && self
                        .hop
                        .as_ref()
                        .is_some_and(|h| h.answerer == Answerer::Person)
            }
            Leaves::Nothing => false,
        }
    }

    /// Notes the guards that the address does not match which the last redirect led to, each once. Whether one of them is enforced.
    fn is_forbidden(&mut self) -> bool {
        let url = self.url_list.last().expect("a redirect led there");
        let redirects = self.url_list.len() as u32 - 1;
        let mut is_forbidden = false;
        for (place, (is_enforced, guard)) in self.r.guards.iter().enumerate() {
            let place = place as u32;
            if guard.allows(url, redirects) || self.violates.contains(&place) {
                continue;
            }
            self.violates.push(place);
            is_forbidden |= is_enforced;
        }
        is_forbidden
    }

    /// Fetch §4.1 Main fetch: the use-CORS-preflight flag, or a method that is not CORS-safelisted or a CORS-unsafe request-header name. The unsafe-request
    /// flag, which has the standard look at these, is one that only what asks with neither lacks: `solving::shapes`. The person's send is the one
    /// request they were shown, so it asks no permission first.
    fn is_unsafe(&self) -> bool {
        let pairs = self.page.iter().map(|h| (h.0.clone(), h.1.clone()));
        self.r.asker != Asker::PersonSend
            && (self.r.use_cors_preflight
                || !safelisted_method(&self.method)
                || has_unsafe_request_header(&pairs.collect::<Vec<_>>()))
    }

    /// Whether the person is to be asked before the next hop: security_interstitials::InsecureFormNavigationThrottle of Chrome 159. Behind a redirect
    /// that is where what was written into the form goes along, in the body or in the query.
    fn asks_for_form(&self) -> bool {
        let is_secure = self.r.client.as_ref();
        let is_secure = is_secure.is_some_and(
            |of| matches!(of.origin(), Origin::Tuple { scheme, .. } if scheme == "https"),
        );
        let current = self.url_list.last().expect("a URL list is never empty");
        let first = &self.url_list[0];
        let has_query = |url: &Url| url.query().is_some_and(|of| !of.is_empty());
        let is_told = self.url_list.len() == 1
            || self.method == "POST"
            || self.r.method == "GET" && has_query(first) && has_query(current);
        self.r.asks_for_form
            && is_secure
            && is_told
            && !potentially_trustworthy(&origin_of_url(current))
    }

    /// The addresses that somebody led to, each in the place of the one that `strict` has it go to.
    fn led(&self) -> Vec<Url> {
        let all = self.url_list.iter().enumerate();
        let all = all.filter(|(place, _)| !self.secured.contains(&(place + 1)));
        all.map(|(_, url)| url.clone()).collect()
    }

    fn own_list(&self) -> Vec<String> {
        let own = self.url_list.iter().skip(self.before);
        own.map(Url::to_string).collect()
    }

    /// `r`, whose URL is `first`, before its first hop.
    fn new(r: FetchRequest, top_level: Option<Site>, first: Url) -> Fetch {
        let navigation = r.destination.is_navigation();
        let request_origin = r
            .client
            .as_ref()
            .map_or(Origin::Opaque(0), |c| c.origin().clone());
        let doc = r.client.as_ref().map_or(
            DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
            |c| c.record,
        );
        Fetch {
            brings: r.destination,
            before: 0,
            is_led_by_worker: false,
            top_level,
            request_origin,
            doc,
            navigation,
            url_list: vec![first],
            secured: Vec::new(),
            method: r.method.clone(),
            body: r.body.clone(),
            body_class: r.body_class,
            page: r.page_headers.clone(),
            policy: r.referrer_policy,
            referrer: r.referrer.clone(),
            tainting: Tainting::Basic,
            hop: None,
            stream: None,
            violates: Vec::new(),
            sent_on: Vec::new(),
            came_back: None,
            has_strict_cookies: false,
            timing: FetchTiming::now(),
            asks_worker: true,
            behind_worker: None,
            r,
        }
    }

    fn is_websocket(&self) -> bool {
        self.r.mode == Mode::Websocket
    }

    /// The handshake of a WebSocket, whose subprotocols are the one field that is the page's.
    fn handshake(&self, cookie: Option<&[u8]>) -> Composed {
        let h = self.hop();
        let origin = h.origin_header.as_deref();
        let headers = compose_websocket(&WebSocketComposition {
            origin: origin.expect("a document opens a WebSocket"),
            cookie,
            protocols: h.pairs.first().map(|(_, value)| &value[..]),
        });
        Composed {
            headers,
            // Chrome's of a WebSocket, which no frame of HTTP/2 states.
            priority: RequestPriority::Lowest,
            priority_incremental: false,
        }
    }

    /// The act of the hop's actual request.
    fn act(&self) -> Act {
        let composed = self.composed(None, &[]);
        let h = self.hop();
        Act {
            request: Request {
                method: self.method.clone(),
                url: h.wire.to_string(),
                headers: composed
                    .headers
                    .into_iter()
                    .map(|(name, value)| Header { name, value })
                    .collect(),
                body: self.body.clone(),
                priority: composed.priority,
                priority_incremental: composed.priority_incremental,
            },
            credentialed: h.include_credentials,
        }
    }

    fn hop(&self) -> &Hop {
        self.hop
            .as_ref()
            .expect("a fetch whose exchange is out holds its hop")
    }

    /// The actual request's fields (Fetch §4.6 HTTP-network-or-cache fetch over Chrome's composition), with the
    /// `cookie` the store answers at the send and the HTTP cache's `validators` where its transaction adds them;
    /// the act is composed with neither.
    fn actual_fields(&self, cookie: Option<&[u8]>, validators: &[Field]) -> Vec<Header> {
        self.composed(cookie, validators)
            .headers
            .into_iter()
            .map(|(name, value)| Header { name, value })
            .collect()
    }

    /// Fetch §4.6 HTTP-network-or-cache fetch: "If includeCredentials is true, then: Append a request `Cookie` header", as the store has it now. Nothing
    /// where credentials are not included. `is_sent`: the request leaves.
    fn cookies(&self, store: &mut CookieStore, is_sent: bool) -> Result<Carried, String> {
        let h = self.hop();
        if !h.include_credentials {
            return Ok(Carried::default());
        }
        let place = h.place().ok_or("the address is too long")?;
        let asker = self.asker();
        store.carries(place, (h.sent(), asker.as_deref()), is_sent)
    }

    /// The site of the page that asks, or none where the person does. One that is no one else's has that of its tab in its name.
    fn asker(&self) -> Option<String> {
        let site = Site::of_origin(self.r.client.as_ref()?.origin());
        Some(match &self.top_level {
            Some(tab) if site.is_alone() => format!("a page of no address in {}", tab.key()),
            _ => site.key(),
        })
    }

    fn composed(&self, cookie: Option<&[u8]>, validators: &[Field]) -> Composed {
        if self.is_websocket() {
            return self.handshake(cookie);
        }
        let h = self.hop();
        let is_no_ones = self.r.mode == Mode::Navigate && self.r.destination == Destination::None;
        // The script of such a one Chrome asks for as the worker does the rest.
        let is_script = matches!(
            self.r.destination,
            Destination::ServiceWorker | Destination::SharedWorker
        );
        compose(&Composition {
            url: h.current.as_str(),
            destination: self.r.destination,
            is_prefetch: self.r.is_prefetch,
            is_file: is_no_ones && !self.brings.is_navigation(),
            is_passed: is_no_ones && self.brings.is_navigation(),
            is_workers: self.r.client.as_ref().is_some_and(|of| of.is_worker) || is_script,
            navigation: self.navigation,
            page_headers: &h.pairs,
            body_length: h.body_length,
            origin: h.origin_header.as_deref(),
            redirected: h.index > 0,
            fetch_metadata: &h.fetch_metadata,
            referer: h.referer.as_deref(),
            cookie,
            validators,
            cache_mode: self.r.cache_mode,
            last_event_id: self.r.last_event_id.as_deref(),
        })
    }
}

/// An observed send's HTTP cache transaction, with the fields it planned over and when it was sent.
struct Cached {
    tx: Transaction,
    fields: Vec<Field>,
    request_time: i64,
}

/// One send the network process has out, and the exchange it answers.
struct Out {
    fetch: FetchId,
    leg: Leg,
    x: Exchange,
    cached: Option<Cached>,
}

/// A reply whose body comes in pieces, which the HTTP cache and the record of answers have once it is whole.
struct Writing {
    x: Exchange,
    cached: Option<Cached>,
    /// Its body as far as it came.
    reply: Reply,
}

/// How much of the body is held of a response that asks for credentials, while the person thinks of them.
const HELD: usize = 1 << 20;

/// The most bytes of such a body that are held for them. A longer one is kept by neither.
///
/// A placeholder: Chrome's cache of the disk has an eighth of its size for one entry, and this one is in memory.
const MOST_KEPT: usize = 32 << 20;

/// An exchange waiting to start: on a key another observed send is writing (the HTTP cache's lock), or on an
/// identical act that is ahead (ZoneFetch::identical_ahead), whose answer it is to be answered from.
struct Parked {
    fetch: FetchId,
    leg: Leg,
    x: Exchange,
}

/// Which exchanges may start.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaves {
    Every,
    /// The pages' fetch groups ended (Fetch §2.4 Fetch groups): the person's world's keepalive requests alone.
    Keepalive,
    Nothing,
}

/// The zone's state one top-level session holds: the egress table, the cookie store, the HTTP cache, the
/// CORS-preflight cache, and every fetch being made, each a machine its sends' answers advance, so no reply
/// holds another fetch, a page or the person.
pub struct ZoneFetch {
    pub policy: Zone,
    /// How many origins that are no one else's were given a number.
    opaque: u64,
    /// Where the policy's table persists in the profile.
    grants: GrantStore,
    pub cookies: CookieStore,
    pub isolation: Isolation,
    /// The hosts that are asked by `https:` alone.
    pub strict: StrictTransport,
    pub protected: ProtectedSites,
    cache: HttpCache,
    /// Fetch §4.9 CORS-preflight cache, the observed world's.
    preflights: PreflightCache,
    /// Every act that was sent, or answered from the HTTP cache, with its answer.
    /// See `take_cleared`.
    cleared: Vec<String>,
    pub record: AnswerRecord,
    /// Every exchange of the observed world, answered or not, in the order it ended.
    passive: Vec<PassiveSend>,
    /// The requests solving worlds asked that the egress decision refused, in the order each was first refused.
    refused: Vec<RefusedRequest>,
    /// Those of each method and address in `refused`, one per refusing signal value.
    refused_at: HashMap<(String, String), Vec<usize>>,
    /// Each refused request by the revision of its last change, and the last revision.
    refused_order: BTreeMap<u64, usize>,
    refused_revision: u64,
    next: u64,
    fetches: BTreeMap<FetchId, Fetch>,
    /// Those that stand before a service worker, of which the session was not told yet, and how many bodies came of workers.
    at_workers: Vec<FetchId>,
    worker_streams: u64,
    /// What became of these bodies that their workers are to hear.
    worker_news: VecDeque<(u64, workers::News)>,
    /// The sends out, by the network process's id.
    sends: HashMap<u64, Out>,
    /// The replies whose bodies come, by the same ids.
    writing: HashMap<u64, Writing>,
    /// Exchanges waiting on a key another observed send is writing.
    by_key: HashMap<Key, Vec<Parked>>,
    /// The tool's exchanges waiting on an identical act that is ahead (`identical_ahead`).
    behind_send: Vec<Parked>,
    /// Exchanges whose request real time has not reached the asking moment of, by when it does and the order they came.
    early: BTreeMap<(Instant, u64), Parked>,
    early_next: u64,
    leaves: Leaves,
    /// Fetches that ended that `next_finished` has yet to say.
    finished: VecDeque<(FetchId, Outcome)>,
    /// The WebSockets that were asked for and not answered, by the network process's id, and those not told by `take_sockets` yet.
    handshakes: HashMap<u64, (Fetch, Vec<String>)>,
    sockets: Vec<(FetchId, u64)>,
    server_auth: ServerAuth,
    /// Whether a person is there to be asked for credentials.
    asks_person: bool,
    /// The fetches whose server asks for some, each as it was before the answer, what it comes to where the person gives none, and
    /// those that nobody was told of yet.
    challenges: BTreeMap<FetchId, (Fetch, Outcome)>,
    challenged: Vec<(FetchId, AuthChallengeInfo)>,
}

impl ZoneFetch {
    /// The zone over the profile's grant store `grants`, whose table it states before any question reads it.
    pub fn new(mut grants: GrantStore, cookies: CookieStore) -> ZoneFetch {
        let mut policy = Zone::new();
        grants.state(&mut policy);
        ZoneFetch {
            policy,
            grants,
            cookies,
            isolation: Isolation::none(),
            strict: StrictTransport::none(),
            protected: ProtectedSites::none(),
            opaque: 0,
            cache: HttpCache::new(platform::machine_memory()),
            preflights: PreflightCache::new(),
            cleared: Vec::new(),
            record: AnswerRecord::default(),
            passive: Vec::new(),
            refused: Vec::new(),
            refused_at: HashMap::new(),
            refused_order: BTreeMap::new(),
            refused_revision: 0,
            next: 1,
            fetches: BTreeMap::new(),
            sends: HashMap::new(),
            writing: HashMap::new(),
            by_key: HashMap::new(),
            behind_send: Vec::new(),
            at_workers: Vec::new(),
            worker_streams: 0,
            worker_news: VecDeque::new(),
            early: BTreeMap::new(),
            early_next: 0,
            leaves: Leaves::Every,
            finished: VecDeque::new(),
            handshakes: HashMap::new(),
            sockets: Vec::new(),
            server_auth: ServerAuth::default(),
            asks_person: false,
            challenges: BTreeMap::new(),
            challenged: Vec::new(),
        }
    }

    /// From here on a person is there who is asked for the credentials that a server wants: see `take_challenges`.
    pub fn asks_person(&mut self) {
        self.asks_person = true;
    }

    /// The fetches whose server asks for credentials since the last call, for each of which `signs_in` is owed, or `cancel`.
    pub fn take_challenges(&mut self) -> Vec<(FetchId, AuthChallengeInfo)> {
        std::mem::take(&mut self.challenged)
    }

    pub fn is_challenged(&self, id: FetchId) -> bool {
        self.challenges.contains_key(&id)
    }

    /// The fetch that a send of the network process is for.
    pub fn fetch_of(&self, send: u64) -> Option<FetchId> {
        self.sends.get(&send).map(|out| out.fetch)
    }

    /// This came of the body of a response that waits for whether the person gives credentials: it is there if they give none, as far as it is
    /// held. Whether the send is such a one.
    pub fn holds(&mut self, net: &mut NetProcess, send: u64, event: &FromStream) -> bool {
        let mut all = self.challenges.values_mut();
        let held = all.find_map(|(_, outcome)| match outcome {
            Outcome::Response(response) if response.stream == Some(send) => Some(response),
            _ => None,
        });
        let Some(response) = held else {
            return false;
        };
        match event {
            FromStream::Bytes(bytes) if response.body.len() < HELD => {
                response.body.extend_from_slice(bytes);
                net.stream_taken(send, bytes.len());
            }
            FromStream::Bytes(_) => {
                response.stream = None;
                self.drop_stream(net, send);
            }
            FromStream::Ended(length) => {
                (response.stream, response.length) = (None, length.clone().unwrap_or_default());
            }
        }
        true
    }

    /// The person gave these for the challenge of a fetch, which asks again with them, or none, and what its server sent is its response.
    pub fn signs_in(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        credentials: Option<&AuthCredentials>,
    ) {
        let challenge = self.challenges.remove(&id);
        let (f, outcome) = challenge.expect("a fetch that is challenged is answered once");
        let Some(credentials) = credentials else {
            return self.finished.push_back((id, outcome));
        };
        if let Outcome::Response(Response {
            stream: Some(send), ..
        }) = outcome
        {
            self.drop_stream(net, send);
        }
        self.server_auth.answer(id.0, credentials);
        self.fetches.insert(id, f);
        self.actual(net, id);
    }

    /// Fetch §4 Fetching: begins fetching `r` in the network partition of the top-level site `top_level` (None
    /// while a typed navigation has not settled one, when each hop's own site is its top-level site) and
    /// answers its id at once; its outcome is one of `next_finished`'s, after this call or after the answer
    /// (`on_answer`) of a send it waits on.
    pub fn begin(
        &mut self,
        net: &mut NetProcess,
        r: FetchRequest,
        top_level: Option<Site>,
    ) -> FetchId {
        let id = FetchId(self.next);
        self.next += 1;
        let Some(first) = Url::parse(&r.url, None) else {
            let why = format!("the request URL {:?} does not parse", r.url);
            self.finished.push_back((id, Outcome::NetworkError { why }));
            return id;
        };
        let is_served = match r.mode {
            Mode::Websocket => matches!(first.scheme(), "ws" | "wss"),
            _ => matches!(first.scheme(), "http" | "https"),
        };
        if !is_served {
            dfail!(&format!(
                "a request to a `{}:` URL reached the zone, which has no Fetch §4.3 scheme fetch for it; build that \
                 scheme's fetch",
                first.scheme()
            ));
            let why = format!("no scheme fetch for {}:", first.scheme());
            self.finished.push_back((id, Outcome::NetworkError { why }));
            return id;
        }
        let f = Fetch::new(r, top_level, first);
        self.fetches.insert(id, f);
        self.hop(net, id);
        id
    }

    /// One that has all its facts, but for a hop.
    fn begins(&mut self, net: &mut NetProcess, f: Fetch) -> FetchId {
        let id = FetchId(self.next);
        self.next += 1;
        self.fetches.insert(id, f);
        self.hop(net, id);
        id
    }

    /// What `begin` would send first for the person's send `r`, with nothing sent: Err says why nothing would leave.
    pub fn preview(&mut self, r: FetchRequest, top_level: Site) -> Result<Preview, String> {
        assert!(
            r.asker == Asker::PersonSend,
            "a request nobody is shown was previewed"
        );
        let first = Url::parse(&r.url, None).ok_or_else(|| format!("{} is no address", r.url))?;
        if !matches!(first.scheme(), "http" | "https") {
            return Err(format!("nothing is sent to a {}: address", first.scheme()));
        }
        self.previewed(Fetch::new(r, Some(top_level), first))
    }

    /// What `resume` would send for the person's send that stopped at the redirect `p`, as `preview` says it.
    pub fn preview_next(&mut self, p: &Paused) -> Result<Preview, String> {
        assert!(
            p.f.r.asker == Asker::PersonSend,
            "a request nobody is shown was previewed"
        );
        if !p.resumable {
            return Err(format!("no browser follows a redirect to {}", p.target));
        }
        self.previewed(p.f.clone())
    }

    fn previewed(&mut self, mut f: Fetch) -> Result<Preview, String> {
        let outcome = self.secures(&mut f);
        debug_assert!(outcome.is_none(), "the person's send goes on by itself");
        let (hop, preflight) = self.hop_facts(&mut f).map_err(|s| match s {
            Stop::Declined(t) => t,
            Stop::NetworkError { why } | Stop::Lost { why } => why,
            Stop::Walled(_) | Stop::Mixed => {
                unreachable!("the person's send is no navigation")
            }
        })?;
        debug_assert!(preflight.is_none(), "the person's send asks a preflight");
        if let Some(refusal) = &hop.refusal {
            return Err(refusal.token());
        }
        f.hop = Some(hop);
        let cookies = f.cookies(&mut self.cookies, false)?.names;
        let cookies = cookies.iter().map(|n| isomorphic(n)).collect();
        Ok(Preview {
            act: f.act(),
            cookies,
        })
    }

    /// Requests the target of the redirect `p` stopped at, as a fetch of its own; its outcome is one of
    /// `next_finished`'s, as `begin`'s is. The hop is judged by the egress decision as every hop is.
    pub fn resume(&mut self, net: &mut NetProcess, p: Paused) -> FetchId {
        assert!(p.resumable, "a redirect to {} was resumed", p.target);
        self.begins(net, p.f)
    }

    /// The person has a form go where they were asked about. It is a fetch of its own, as a redirect's target is.
    pub fn sends(&mut self, net: &mut NetProcess, held: Held) -> FetchId {
        let Held(mut f) = held;
        f.r.asks_for_form = false;
        self.begins(net, f)
    }

    /// A fetch that ended, with its outcome, in the order they ended: one, as what comes of it may have others given up.
    pub fn next_finished(&mut self) -> Option<(FetchId, Outcome)> {
        let (id, outcome) = self.finished.pop_front()?;
        self.server_auth.ends(id.0);
        Some((id, outcome))
    }

    pub fn has_finished(&self) -> bool {
        !self.finished.is_empty()
    }

    /// The WebSockets whose handshakes left since the last call, each with the network process's id, which stand for the outcomes of
    /// their fetches. `on_socket` is told of each what comes of it.
    pub fn take_sockets(&mut self) -> Vec<(FetchId, u64)> {
        std::mem::take(&mut self.sockets)
    }

    /// This came of a WebSocket: the answer to its handshake is recorded as any other, with the cookies that it sets.
    pub fn on_socket(&mut self, id: u64, event: &FromSocket) {
        let Some((f, cookies)) = self.handshakes.remove(&id) else {
            return;
        };
        let outcome = match event {
            FromSocket::Opened { cookies: set, .. } => {
                for cookie in set {
                    self.receive_cookie(f.hop(), cookie);
                }
                ObservedOutcome::Answered {
                    status: 101,
                    by: By::Server,
                    mime: String::new(),
                }
            }
            FromSocket::Failed { message } => ObservedOutcome::NetworkError(message.clone()),
            event => unreachable!("{event:?} of a WebSocket that did not open"),
        };
        self.passive.push(passive_send(&f, cookies, outcome));
    }

    /// The page is gone, or wants the WebSocket no more.
    pub fn drop_socket(&mut self, net: &mut NetProcess, id: u64) {
        if let Some((f, cookies)) = self.handshakes.remove(&id) {
            let why = ObservedOutcome::NetworkError("the page gave it up".to_owned());
            self.passive.push(passive_send(&f, cookies, why));
        }
        net.drop_socket(id);
    }

    /// Fetch §4.7 HTTP-network fetch: a `Set-Cookie` of the reply to a request that included credentials.
    fn receive_cookie(&mut self, h: &Hop, cookie: &[u8]) {
        let source = Source::Http {
            is_same_site: h.same_site,
            is_top_level_navigation: h.top_level_navigation,
        };
        if let Some(place) = h.place() {
            self.cookies.sets(place, source, cookie);
        }
    }

    /// Clear Site Data §4.2 "Clear data for response", for one to the visit that a secure origin gives and that might set cookies. Whether they went.
    fn clears(&mut self, h: &Hop, headers: &[Header]) -> bool {
        let its = headers.iter();
        let its = its.filter(|of| of.name.eq_ignore_ascii_case(b"clear-site-data"));
        let all = clear_site_data::cleared(its.map(|of| &of.value[..]));
        let origin = origin_of_url(&h.current);
        let is_let = h.answerer == Answerer::Person
            && h.include_credentials
            && potentially_trustworthy(&origin);
        if !is_let {
            return false;
        }
        let within = &h.cookie_partition;
        let site = site::host(&h.current).and_then(Str::new);
        if let Some(site) = site.filter(|_| all.cookies) {
            self.cookies.clears(site, within.clone());
        }
        let origin = serialized_origin(&origin);
        if all.cache {
            self.cache.clears(&h.partition, &origin);
        }
        if all.storage {
            // Chrome 159 has it go by the page alone, whoever is between that and who asks.
            let key = match Site::of_url(&h.current).key() == h.partition {
                true => origin,
                false => format!("{origin}^{}", h.partition),
            };
            self.cleared.push(key);
        }
        all.cookies
    }

    /// The storage keys whose servers had all go that they keep, since the last call. That is to be gone before anybody has a reply.
    pub fn take_cleared(&mut self) -> Vec<String> {
        std::mem::take(&mut self.cleared)
    }

    /// The observed world's exchanges after the first `n` it recorded, in the order they ended.
    pub fn take_passive(&mut self) -> Vec<PassiveSend> {
        std::mem::take(&mut self.passive)
    }

    /// The grant that releases the requests `signal`=`value` refused at `origin`, computed on the facts each
    /// witness was refused on; what it releases is tried on a copy of the policy, which is unchanged.
    pub fn grant(&self, origin: &str, signal: &str, value: &str) -> Grant {
        if let Some(why) = widenable(origin) {
            return Grant::None(format!("{origin}: {why}"));
        }
        if let Some(why) = signal_usable(signal, value) {
            return Grant::None(format!("{signal}={value}: {why}"));
        }
        let mut permits = BTreeSet::new();
        let mut blocked = None;
        let mut witnesses = 0;
        for r in self
            .refused
            .iter()
            .filter(|r| r.origin == origin && r.signal == signal && r.value == value)
        {
            for w in &r.witnesses {
                witnesses += 1;
                let lacks = self
                    .policy
                    .unpermitted(&w.facts.facts())
                    .expect("a refused request's URL parsed when it was refused");
                let word = |&(s, v): &(Signal, usize)| (signal_name(s), signal_value_name(s, v));
                match lacks
                    .iter()
                    .map(word)
                    .find_map(|(s, v)| signal_usable(s, v).map(|why| format!("{s}={v}: {why}")))
                {
                    Some(why) => {
                        blocked.get_or_insert(why);
                    }
                    None => permits.extend(lacks.into_iter().map(|(s, v)| (s as usize, v))),
                }
            }
        }
        if permits.is_empty() {
            return Grant::None(blocked.unwrap_or_else(|| {
                if witnesses == 0 {
                    "no request is refused there".to_owned()
                } else {
                    "every value they hold is permitted there now, so they leave when asked again"
                        .to_owned()
                }
            }));
        }
        let permits: Vec<(&'static str, &'static str)> = permits
            .into_iter()
            .map(|(s, v)| {
                let s = ALL_SIGNALS[s];
                (signal_name(s), signal_value_name(s, v))
            })
            .collect();
        let mut trial = self.policy.clone();
        for &(s, v) in &permits {
            trial.permit(origin, s, v, true);
        }
        let released = self
            .refused
            .iter()
            .enumerate()
            .filter_map(|(seq, r)| {
                let leave: Vec<usize> = r
                    .witnesses
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| {
                        trial
                            .decide(&w.facts.facts())
                            .expect("a refused request's URL parsed when it was refused")
                            .may_leave()
                    })
                    .map(|(i, _)| i)
                    .collect();
                (!leave.is_empty()).then_some((seq as u64, leave))
            })
            .collect();
        Grant::Releases { permits, released }
    }

    /// The person confirmed permitting `permits` at `origin` on the zone's own surface: each is added to the
    /// live policy, and the table is written to the profile before another question reads it.
    pub fn confirmed(&mut self, origin: &str, permits: &[(&'static str, &'static str)]) {
        for &(s, v) in permits {
            self.policy.permit(origin, s, v, true);
        }
        self.grants.save(&self.policy);
    }

    /// The person takes back what they permitted at this origin.
    pub fn revokes(&mut self, origin: &str) {
        self.policy.revokes(Some(origin));
        self.grants.save(&self.policy);
    }

    /// The same at all, with what the file has that did not open.
    pub fn revokes_all(&mut self, keys: &Result<Keys, NoKey>) {
        self.policy.revokes(None);
        self.grants.clears(keys);
    }

    /// The table of what is permitted, and how it is kept.
    pub fn granted(&self) -> (Table, Standing) {
        (self.policy.table(), self.grants.standing())
    }

    /// The refused request the zone numbered `seq`.
    pub fn refused(&self, seq: u64) -> &RefusedRequest {
        &self.refused[usize::try_from(seq).expect("a refusal's number indexes the zone's list")]
    }

    /// Whether this fetch goes on and asks the site of this host, or is of a page there.
    pub fn is_of_site(&self, id: FetchId, host: &str) -> bool {
        self.fetches.get(&id).is_some_and(|f| f.is_of_site(host))
    }

    /// Ends every such fetch, and answers which they were. One that waited for another of them does not leave behind that.
    pub fn ends_fetches_of(&mut self, net: &mut NetProcess, host: &str) -> BTreeSet<FetchId> {
        let its = self.fetches.iter().filter(|(_, f)| f.is_of_site(host));
        let gone: BTreeSet<FetchId> = its.map(|(id, _)| *id).collect();
        self.drops(net, &gone);
        for id in &gone {
            self.cancel(net, *id);
        }
        gone
    }

    /// Nothing stays here of what the site of this host was asked and answered, by its own pages or by others.
    ///
    /// Residual. Not covered: a request of another site's page that was refused, whose words name an address of this one. The next diff builds: rows
    /// that lie by whose page asked. Absence shows as: an address of a locked site in the list of what the solver did not send.
    pub fn forgets_site(&mut self, host: &str) {
        let is_at = |address: &str| site::is_at(address, host);
        self.cache.forgets(is_at);
        self.record.forgets(|act| is_at(&act.request.url));
        self.preflights = PreflightCache::new();
        self.server_auth.forgets(is_at);
        let is_its = |(_, of): &(usize, &RefusedRequest)| is_at(&of.url);
        let its: BTreeSet<usize> = { self.refused.iter().enumerate() }
            .filter(is_its)
            .map(|(at, _)| at)
            .collect();
        self.refused_at.retain(|(_, address), _| !is_at(address));
        self.refused_order.retain(|_, at| !its.contains(at));
        for at in its {
            let of = &mut self.refused[at];
            of.url = format!("{}/", of.origin);
            of.witnesses.clear();
        }
    }

    /// The refused requests changed after `revision`, oldest change first, each by the zone's order of its first
    /// refusal; `refused_revision` is the revision they bring a reader to.
    pub fn refused_since(&self, revision: u64) -> impl Iterator<Item = (u64, &RefusedRequest)> {
        self.refused_order
            .range(revision + 1..)
            .map(|(_, &i)| (i as u64, &self.refused[i]))
    }

    pub fn refused_revision(&self) -> u64 {
        self.refused_revision
    }

    /// Exchange `x` of fetch `id`, the tool's act, recorded as refused by `refusal`: a request recorded with
    /// what the zone computed about it, and not sent.
    fn record_refused(&mut self, id: FetchId, leg: Leg, x: &Exchange, refusal: Refusal) {
        debug_assert!(
            x.answerer == Answerer::Tool,
            "a refused request is the tool's act: the person's refusal is a passive record, and a record's act is \
             answered from its record, never decided again"
        );
        let f = self
            .fetches
            .get(&id)
            .expect("an exchange is answered while its fetch is being made");
        let witness = RefusalWitness {
            fetch: id,
            leg: match leg {
                Leg::Preflight => "preflight",
                Leg::Actual | Leg::Worker => "actual",
            },
            redirect: refusal.redirect,
            destination: f.r.destination,
            requester: f.r.client.clone(),
            facts: refusal.facts,
            vector: refusal.vector,
        };
        // A preflight that is not sent keeps its request from being sent, which is what the page wanted.
        let method = f.method.clone();
        self.file_refusal(
            (method, &x.act.request.url),
            (refusal.signal, refusal.value),
            witness,
        );
    }

    /// A request of this method to this address, refused by a signal's value and judged as `w` states, is seen once more: filed with those to its
    /// address.
    fn file_refusal(
        &mut self,
        (method, url): (String, &str),
        (signal, value): (&'static str, &'static str),
        w: RefusalWitness,
    ) {
        self.refused_revision += 1;
        let revision = self.refused_revision;
        let address = url.split(['?', '#']).next();
        let address = address.expect("a first part").to_owned();
        let at = (method, address);
        let known = self.refused_at.get(&at).and_then(|ids| {
            ids.iter()
                .copied()
                .find(|&i| self.refused[i].signal == signal && self.refused[i].value == value)
        });
        let i = match known {
            Some(i) => {
                let r = &mut self.refused[i];
                r.sightings += 1;
                if !r.witnesses.iter().any(|k| k.same_judgement(&w)) {
                    r.witnesses.push(w);
                }
                let moved = self.refused_order.remove(&r.changed);
                debug_assert_eq!(moved, Some(i), "a refused request's revision indexes it");
                r.changed = revision;
                i
            }
            None => {
                let i = self.refused.len();
                let origin =
                    Url::parse(url, None).expect("the egress decision parsed the URL it refused");
                let origin = origin_serialization(&origin);
                self.refused.push(RefusedRequest {
                    method: at.0.clone(),
                    url: url.to_owned(),
                    origin,
                    signal,
                    value,
                    sightings: 1,
                    witnesses: vec![w],
                    changed: revision,
                });
                self.refused_at.entry(at).or_default().push(i);
                i
            }
        };
        self.refused_order.insert(revision, i);
    }

    /// The request that fetch `id`'s exchange `x`, the person's world's, is of, recorded as answered by `outcome`. A
    /// CORS-preflight request is the browser's own: one that passes is no record, and one that fails is its request's
    /// failure.
    fn record_passive(&mut self, id: FetchId, leg: Leg, x: &Exchange, outcome: ObservedOutcome) {
        debug_assert!(
            x.answerer == Answerer::Person,
            "a passive record of an exchange the visit did not make"
        );
        let f = self
            .fetches
            .get(&id)
            .expect("an exchange is answered while its fetch is being made");
        let send = match (leg, outcome) {
            (Leg::Actual | Leg::Worker, outcome) => passive_send(f, x.cookies.clone(), outcome),
            (Leg::Preflight, ObservedOutcome::Answered { .. }) => return,
            (Leg::Preflight, ObservedOutcome::NetworkError(why)) => passive_send(
                f,
                Vec::new(),
                ObservedOutcome::NetworkError(preflight_failed(&why)),
            ),
            (Leg::Preflight, declined @ ObservedOutcome::Declined(_)) => {
                passive_send(f, Vec::new(), declined)
            }
        };
        self.passive.push(send);
    }

    /// The network process's answer to its send `send` (apiclient_net's `take`), which advances the fetch that
    /// sent it and every exchange waiting on it.
    pub fn on_answer(&mut self, net: &mut NetProcess, send: u64, answer: apiclient_net::Answer) {
        let out = self
            .sends
            .remove(&send)
            .expect("the network process answers only a send this zone has out");
        match answer {
            // Nobody has an event stream again.
            Ok(reply)
                if self.fetches[&out.fetch].stream == Some(send)
                    && !leads_on(&reply)
                    && self.fetches[&out.fetch].r.last_event_id.is_none() =>
            {
                let a = Answer::of_reply(&reply);
                if out.x.answerer == Answerer::Person {
                    let answered = ObservedOutcome::Answered {
                        status: a.status,
                        by: By::Server,
                        mime: computed_type(&a.headers, &[]),
                    };
                    self.record_passive(out.fetch, out.leg, &out.x, answered);
                }
                let writing = Writing {
                    x: out.x,
                    cached: out.cached,
                    reply: reply.clone(),
                };
                self.writing.insert(send, writing);
                self.answered(net, out.fetch, out.leg, Ok((a, Some(reply))));
            }
            Ok(reply) => {
                let is_validated = reply.status == 304;
                let a = self.complete(net, &out.x, out.cached, &reply);
                if self.fetches[&out.fetch].stream != Some(send) {
                    self.keep_answer(&out.x, &a);
                } else if is_validated && a.status != 304 {
                    // The body is the stored one.
                    self.fetches
                        .get_mut(&out.fetch)
                        .expect("it is being made")
                        .stream = None;
                    net.drop_stream(send);
                    self.keep_answer(&out.x, &a);
                }
                if out.x.answerer == Answerer::Person {
                    let answered = ObservedOutcome::Answered {
                        status: a.status,
                        by: By::Server,
                        mime: computed_type(&a.headers, &a.body),
                    };
                    self.record_passive(out.fetch, out.leg, &out.x, answered);
                }
                self.release_behind(net, &out.x.act);
                self.answered(net, out.fetch, out.leg, Ok((a, Some(reply))));
            }
            Err(e) => self.failed(net, out.fetch, out.leg, out.x, out.cached, e),
        }
    }

    /// What the exchange is answered with: `reply`, once the HTTP cache had its part in it.
    fn complete(
        &mut self,
        net: &mut NetProcess,
        x: &Exchange,
        cached: Option<Cached>,
        reply: &Reply,
    ) -> Answer {
        let Some(c) = cached else {
            return Answer::of_reply(reply);
        };
        let key = c.tx.writes().cloned();
        let headers = reply.headers.iter();
        let response = self.cache.complete(
            c.tx,
            &x.act.request.method,
            &c.fields,
            c.request_time,
            now_micros(),
            http_cache::Response {
                status: reply.status,
                status_text: reply.status_text.clone(),
                http_1_1_or_later: matches!(reply.protocol, Protocol::Http11 | Protocol::H2),
                headers: headers.map(|h| (h.name.clone(), h.value.clone())).collect(),
                body: reply.body.clone(),
            },
        );
        self.release(net, key);
        Answer::of(response)
    }

    /// This came of the body of a reply that comes in pieces.
    pub fn on_stream(&mut self, net: &mut NetProcess, send: u64, event: &FromStream) {
        let Some(writing) = self.writing.get_mut(&send) else {
            return;
        };
        match event {
            FromStream::Bytes(bytes) => {
                writing.reply.body.extend_from_slice(bytes);
                if writing.reply.body.len() > MOST_KEPT {
                    self.forgets(net, send);
                }
            }
            FromStream::Ended(Ok(_)) => {
                let Writing { x, cached, reply } = self.writing.remove(&send).expect("just seen");
                let a = self.complete(net, &x, cached, &reply);
                self.keep_answer(&x, &a);
                self.release_behind(net, &x.act);
            }
            FromStream::Ended(Err(_)) => self.forgets(net, send),
        }
    }

    /// Nobody wants the rest of the body of this send's reply.
    pub fn drop_stream(&mut self, net: &mut NetProcess, send: u64) {
        if is_workers(send) {
            self.worker_news.push_back((send, workers::News::Dropped));
            return;
        }
        self.forgets(net, send);
        net.drop_stream(send);
    }

    /// Neither the HTTP cache nor the record has the reply whose body comes.
    fn forgets(&mut self, net: &mut NetProcess, send: u64) {
        let Some(writing) = self.writing.remove(&send) else {
            return;
        };
        if let Some(c) = writing.cached {
            let key = c.tx.writes().cloned();
            self.cache.abandon(c.tx);
            self.release(net, key);
        }
        self.release_behind(net, &writing.x.act);
    }

    /// A send that produced no reply: its cache transaction abandoned, the exchanges waiting on it started
    /// again, and its fetch ended with Fetch's network error.
    fn failed(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        leg: Leg,
        x: Exchange,
        cached: Option<Cached>,
        e: SendError,
    ) {
        if let Some(c) = cached {
            let key = c.tx.writes().cloned();
            self.cache.abandon(c.tx);
            self.release(net, key);
        }
        if x.answerer == Answerer::Person {
            let why = match &e {
                SendError::Refused(why) | SendError::Network(why) => why.clone(),
            };
            self.record_passive(id, leg, &x, ObservedOutcome::NetworkError(why));
        }
        let stop = match e {
            SendError::Refused(why) => Stop::NetworkError { why },
            SendError::Network(why) => Stop::Lost { why },
        };
        self.release_behind(net, &x.act);
        self.answered(net, id, leg, Err(stop));
    }

    /// The exchanges waiting on the cache key `key`, started again now its writer ended.
    fn release(&mut self, net: &mut NetProcess, key: Option<Key>) {
        let Some(waiting) = key.and_then(|k| self.by_key.remove(&k)) else {
            return;
        };
        for p in waiting {
            self.start(net, p.fetch, p.leg, p.x);
        }
    }

    /// `a`, the answer to exchange `x`, kept as `x`'s act's record
    fn keep_answer(&mut self, x: &Exchange, a: &Answer) {
        self.record.keep_reply(&x.act, x.answerer, a);
    }

    /// The tool's exchanges of `act`, started again now its send was answered or failed.
    fn release_behind(&mut self, net: &mut NetProcess, act: &Act) {
        let (these, later) = std::mem::take(&mut self.behind_send)
            .into_iter()
            .partition(|p| p.x.is_answered_by(act));
        self.behind_send = later;
        let these: Vec<Parked> = these;
        for p in these {
            self.start(net, p.fetch, p.leg, p.x);
        }
    }

    /// Starts each exchange whose asking moment real time reached by `now`, the earliest first, and answers when the
    /// next one's is.
    pub fn start_due(&mut self, net: &mut NetProcess, now: Instant) {
        while let Some(e) = self.early.first_entry().filter(|e| e.key().0 <= now) {
            let p = e.remove();
            self.start(net, p.fetch, p.leg, p.x);
        }
    }

    /// When the next one leaves, or a time that is past where one ended that nobody has taken.
    pub fn next_due(&self) -> Option<Instant> {
        let is_done =
            self.finished.is_empty() && self.at_workers.is_empty() && self.worker_news.is_empty();
        match is_done {
            true => self.early.first_key_value().map(|(at, _)| at.0),
            false => Some(Instant::now()),
        }
    }

    /// HTML §3.1.4 `document.cookie` as the document reads it: a set-cookie-string for each cookie that it may see. None of one whose origin
    /// is no one else's.
    /// `site`: that of the page that it is in.
    pub fn document_cookies(&mut self, (document, site): (&DocumentRecord, &Site)) -> Vec<String> {
        let Some(url) = cookie_url(document) else {
            return Vec::new();
        };
        let partition = cookie_partition(site, document.is_cross_site);
        let Some(place) = cookie_place(&url, &partition) else {
            return Vec::new();
        };
        let view = self.cookies.views(place, !document.is_cross_site);
        view.iter()
            .map(|cookie| String::from_utf8_lossy(cookie).into_owned())
            .collect()
    }

    /// Another number where a cookie was set.
    pub fn cookies_taken(&self) -> u64 {
        self.cookies.set()
    }

    /// The document sets a cookie by this set-cookie-string.
    pub fn document_sets_cookie(
        &mut self,
        (document, site): (&DocumentRecord, &Site),
        cookie: &str,
    ) {
        let Some(url) = cookie_url(document) else {
            return;
        };
        let source = Source::Document {
            is_same_site: !document.is_cross_site,
        };
        let partition = cookie_partition(site, document.is_cross_site);
        if let Some(place) = cookie_place(&url, &partition) {
            self.cookies.sets(place, source, cookie.as_bytes());
        }
    }

    /// The number of one more origin that is no one else's. None is so small, which `origin_of_url` has for each address that no server has.
    pub fn opaque(&mut self) -> u64 {
        self.opaque += 1;
        (1 << 32) + self.opaque
    }

    /// Whether this fetch goes on and has a request to send that the network process has not written to its connection yet, wherever it waits.
    /// `is_written`: `NetProcess::written`.
    pub fn is_unwritten(&self, is_written: impl Fn(u64) -> bool, id: FetchId) -> bool {
        let mut sends = self.sends.iter().filter(|(_, of)| of.fetch == id);
        self.fetches.contains_key(&id) && sends.all(|(&send, _)| !is_written(send))
    }

    /// Refuses those of these fetches that are the visit's and have not left, as the page is gone that would have sent them. The others stay
    /// in the set.
    pub fn withdraw(&mut self, net: &mut NetProcess, fetches: &mut BTreeSet<FetchId>) {
        let is_gone = |p: &Parked| p.x.answerer == Answerer::Person && fetches.contains(&p.fetch);
        let gone: Vec<_> = self.early.extract_if(.., |_, p| is_gone(p)).collect();
        for (_, p) in gone {
            self.release_behind(net, &p.x.act);
            let why = "its page was left before its moment came".to_owned();
            fetches.remove(&p.fetch);
            self.answered(net, p.fetch, p.leg, Err(Stop::Declined(why)));
        }
    }

    /// The session ends: every fetch being made is dropped unanswered, one on the wire given up, and none starts any more;
    /// where `keepalive`, the person's world's keepalive requests still start and go on. Answers the fetches dropped, whose
    /// askers are told nothing, so each reads its request as not answered.
    pub fn end_fetches(&mut self, net: &mut NetProcess, keepalive: bool) -> BTreeSet<FetchId> {
        self.leaves = if keepalive {
            Leaves::Keepalive
        } else {
            Leaves::Nothing
        };
        let ends = self.fetches.iter().filter(|(_, f)| !f.leaves(self.leaves));
        let gone: BTreeSet<FetchId> = ends.map(|(id, _)| *id).collect();
        self.drops(net, &gone);
        gone
    }

    /// Fetch §4 "terminate" of a fetch controller: whoever asked for this wants no answer any more, and is given none. What is on the
    /// wire is given up.
    pub fn cancel(&mut self, net: &mut NetProcess, id: FetchId) {
        let ended = self.finished.iter().position(|(of, _)| *of == id);
        let ended = ended.and_then(|at| self.finished.remove(at));
        let stream = |(_, outcome): (_, Outcome)| match outcome {
            Outcome::Response(response) => response.stream,
            _ => None,
        };
        let challenged = self
            .challenges
            .remove(&id)
            .map(|(_, outcome)| (id, outcome));
        self.challenged.retain(|(of, _)| *of != id);
        self.server_auth.ends(id.0);
        let streams: Vec<u64> = ended
            .into_iter()
            .chain(challenged)
            .filter_map(stream)
            .collect();
        for send in streams {
            self.drop_stream(net, send);
        }
        self.drops(net, &BTreeSet::from([id]));
    }

    /// Lets go of these fetches as they stand.
    fn drops(&mut self, net: &mut NetProcess, gone: &BTreeSet<FetchId>) {
        let stays = |p: &Parked| !gone.contains(&p.fetch);
        self.early.retain(|_, p| stays(p));
        self.behind_send.retain(stays);
        for waiting in self.by_key.values_mut() {
            waiting.retain(stays);
        }
        let sends: Vec<u64> = self
            .sends
            .iter()
            .filter(|(_, o)| gone.contains(&o.fetch))
            .map(|(&send, _)| send)
            .collect();
        for send in sends {
            let out = self.sends.remove(&send).expect("listed above");
            net.cancel(send);
            if out.x.answerer == Answerer::Person {
                let why = ObservedOutcome::NetworkError("the page gave it up".to_owned());
                self.record_passive(out.fetch, out.leg, &out.x, why);
            }
            if let Some(c) = out.cached {
                let key = c.tx.writes().cloned();
                self.cache.abandon(c.tx);
                self.release(net, key);
            }
            self.release_behind(net, &out.x.act);
        }
        self.fetches.retain(|id, _| !gone.contains(id));
    }

    /// Whether an act identical to `x`, the tool's, is out, or is the visit's and waits for its moment, which the tool's does not
    /// overtake: the visit's leaves whatever the tool sent, so the server would see it twice.
    fn identical_ahead(&self, x: &Exchange) -> bool {
        let is_it = |of: &Exchange| x.is_answered_by(&of.act);
        let waits = |p: &Parked| p.x.answerer == Answerer::Person && is_it(&p.x);
        self.sends.values().any(|o| is_it(&o.x))
            || self.writing.values().any(|of| is_it(&of.x))
            || self.early.values().any(waits)
    }

    /// One exchange started, as its answerer says. The visit's own act goes by Fetch §4.6 HTTP-network-or-cache fetch, its fields
    /// composed with the HTTP cache's validators, and is recorded. The tool's is answered from the record of an identical act, or
    /// once one that is ahead has its answer; otherwise, where it is admitted, it goes by the network alone, as the person's send
    /// does at each click. An admitted act waits here until real time reaches the moment that its page's clock asked at, so no
    /// server receives a page's requests faster than a browser would send them; an identical one answered meanwhile answers it.
    fn start(&mut self, net: &mut NetProcess, id: FetchId, leg: Leg, mut x: Exchange) {
        // One asked once the session ends stays unsent until `end_fetches` drops it.
        if !self.fetches[&id].leaves(self.leaves) {
            return;
        }
        if x.answerer == Answerer::Tool {
            let of_visit = self.record.reply_for(&x.as_the_visit());
            if let Some(a) = of_visit.or_else(|| self.record.reply_for(&x.act)) {
                return self.answered(net, id, leg, Ok((a, None)));
            }
            if self.identical_ahead(&x) {
                self.behind_send.push(Parked { fetch: id, leg, x });
                return;
            }
        }
        if leg == Leg::Worker {
            debug_assert!(x.refusal.is_none(), "it is judged behind the worker");
        }
        if let Some(refusal) = x.refusal.clone() {
            let token = refusal.token();
            match x.answerer {
                Answerer::Person => {
                    self.record_passive(id, leg, &x, ObservedOutcome::Declined(token.clone()));
                    self.release_behind(net, &x.act);
                }
                Answerer::Tool => self.record_refused(id, leg, &x, refusal),
                // The panel that asked shows the person why.
                Answerer::Send => {}
            }
            return self.answered(net, id, leg, Err(Stop::Declined(token)));
        }
        let asked = self.fetches.get_mut(&id);
        let asked = &mut asked.expect("an exchange starts on a fetch being made").r;
        let at = asked.not_before;
        if std::mem::take(&mut asked.is_behind) || at > Instant::now() {
            self.early
                .insert((at, self.early_next), Parked { fetch: id, leg, x });
            self.early_next += 1;
            return;
        }
        if leg == Leg::Worker {
            self.at_workers.push(id);
            return;
        }
        // A preflight's act is its request, since it includes none.
        let mut carried = Carried::default();
        if leg == Leg::Actual {
            carried = match self.fetches[&id].cookies(&mut self.cookies, true) {
                Ok(carried) => carried,
                Err(why) => {
                    return self.failed(net, id, leg, x, None, SendError::Network(why));
                }
            };
        }
        let cookie = carried.header.as_deref();
        if (x.answerer, leg) == (Answerer::Person, Leg::Actual) {
            let of = self.fetches.get_mut(&id).expect("just seen");
            of.has_strict_cookies |= carried.has_strict;
            x.cookies = carried.names.iter().map(|n| isomorphic(n)).collect();
        }
        if self.fetches[&id].is_websocket() {
            return self.open_socket(net, id, leg, x, cookie);
        }
        // Fetch §4.6 HTTP-network-or-cache fetch: "If includeCredentials is true", an authentication entry goes along. What the solver
        // asks has none, and is answered by what the visit was, where that asked the same.
        let is_persons = x.answerer == Answerer::Person && leg == Leg::Actual && x.act.credentialed;
        let authorization = is_persons.then(|| {
            let url = &self.fetches[&id].hop().current;
            self.server_auth.field(id.0, url, &x.partition)
        });
        let authorization = authorization.flatten();
        // The request that leaves: the act with the `Cookie` that the store answered.
        let wire = |zone: &mut ZoneFetch, validators: &[Field]| -> Request {
            if leg == Leg::Preflight {
                return x.act.request.clone();
            }
            let f = zone
                .fetches
                .get(&id)
                .expect("an exchange starts on a fetch being made");
            let mut headers = f.actual_fields(cookie, validators);
            // HttpNetworkTransaction::BuildRequestHeaders puts it first, and one of the page's own takes its place.
            let is_own = |of: &Header| of.name.eq_ignore_ascii_case(b"authorization");
            if let Some(value) = authorization
                .clone()
                .filter(|_| !headers.iter().any(is_own))
            {
                let name = b"Authorization".to_vec();
                headers.insert(0, Header { name, value });
            }
            Request {
                headers,
                ..x.act.request.clone()
            }
        };
        if x.answerer != Answerer::Person {
            let sent = wire(self, &[]);
            return self.issue(net, id, leg, x, sent, None);
        }
        let unconditional = wire(self, &[]);
        let fields: Vec<Field> = unconditional
            .headers
            .iter()
            .map(|h| (h.name.clone(), h.value.clone()))
            .collect();
        let stale = match self.fetches[&id].r.cache_mode {
            CacheMode::ForceCache => Stale::Used,
            CacheMode::OnlyIfCached => Stale::Only,
            CacheMode::Default | CacheMode::NoStore | CacheMode::Reload | CacheMode::NoCache => {
                Stale::Validated
            }
        };
        let (key, method) = (x.key.clone(), &x.act.request.method);
        match self
            .cache
            .plan_as(stale, key, method, &fields, now_micros())
        {
            Plan::Miss => {
                let why = "nothing is stored for a request that asks for no more".to_owned();
                let missed = ObservedOutcome::NetworkError(why.clone());
                self.record_passive(id, leg, &x, missed);
                self.release_behind(net, &x.act);
                self.answered(net, id, leg, Err(Stop::NetworkError { why }));
            }
            Plan::Stored(stored) => {
                let a = Answer::of(stored);
                self.keep_answer(&x, &a);
                let answered = ObservedOutcome::Answered {
                    status: a.status,
                    by: By::Cache,
                    mime: computed_type(&a.headers, &a.body),
                };
                self.record_passive(id, leg, &x, answered);
                self.release_behind(net, &x.act);
                self.answered(net, id, leg, Ok((a, None)));
            }
            Plan::Busy(key) => {
                self.by_key
                    .entry(key)
                    .or_default()
                    .push(Parked { fetch: id, leg, x })
            }
            Plan::Send(tx) => {
                let sent = if tx.validators.is_empty() {
                    unconditional
                } else {
                    // An OPTIONS request passes through the HTTP cache, which adds no validators to it.
                    debug_assert!(
                        leg == Leg::Actual,
                        "the HTTP cache conditionalized a CORS-preflight request"
                    );
                    wire(self, &tx.validators)
                };
                let cached = Cached {
                    tx,
                    fields,
                    request_time: now_micros(),
                };
                self.issue(net, id, leg, x, sent, Some(cached));
            }
        }
    }

    /// WebSockets Standard §3.1 "establish a WebSocket connection": the handshake leaves, and its fetch is over.
    fn open_socket(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        leg: Leg,
        x: Exchange,
        cookie: Option<&[u8]>,
    ) {
        assert!(
            x.answerer == Answerer::Person,
            "no setting permits a WebSocket's origin (egress_url.rs's widenable), so the visit alone opens one"
        );
        let f = &self.fetches[&id];
        let fields = f.actual_fields(cookie, &[]);
        let is_protocols = |h: &Header| h.name.eq_ignore_ascii_case(SUBPROTOCOLS.as_bytes());
        let (protocols, headers): (Vec<_>, Vec<_>) = fields.into_iter().partition(is_protocols);
        let text = |h: &Header| format!("{}: {}", isomorphic(&h.name), isomorphic(&h.value));
        let listed: Vec<String> = headers.iter().chain(&protocols).map(text).collect();
        let privacy_mode = privacy_mode(x.act.credentialed);
        let url = x.act.request.url.clone();
        eprintln!(
            "[host] @SOCKET {}",
            json_object!("url": &url, "privacy_mode": format!("{privacy_mode:?}"), "headers": listed)
        );
        let protocols = protocols.iter().flat_map(|h| {
            let all = isomorphic(&h.value);
            all.split(", ").map(str::to_owned).collect::<Vec<_>>()
        });
        let open = OpenSocket {
            partition: x.partition.clone(),
            privacy_mode,
            url,
            headers,
            protocols: protocols.collect(),
            proxy: None,
        };
        match net.open_socket(open, CredentialState::Credentialed) {
            Ok(socket) => {
                let f = self.fetches.remove(&id).expect("just seen");
                self.handshakes.insert(socket, (f, x.cookies));
                self.sockets.push((id, socket));
            }
            Err(why) => self.failed(net, id, leg, x, None, SendError::Network(why)),
        }
    }

    /// Fetch §4.7 HTTP-network fetch's send of `sent` in the exchange's partition, printed as one `@SEND`
    /// line; it is out until the network process answers it.
    fn issue(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        leg: Leg,
        x: Exchange,
        sent: Request,
        cached: Option<Cached>,
    ) {
        let listed: Vec<String> = sent
            .headers
            .iter()
            .map(|h| match h.name.eq_ignore_ascii_case(b"authorization") {
                // It is the person's, and stands in no log.
                true => "Authorization: ...".to_owned(),
                false => format!("{}: {}", isomorphic(&h.name), isomorphic(&h.value)),
            })
            .collect();
        let privacy_mode = privacy_mode(x.act.credentialed);
        eprintln!(
            "[host] @SEND {}",
            json_object!("method": &sent.method, "url": &sent.url, "hop": x.hop,
                               "privacy_mode": format!("{privacy_mode:?}"),
                               "priority": request_priority_to_string(sent.priority),
                               "incremental": sent.priority_incremental, "headers": listed)
        );
        // Fetch §4.6 HTTP-network-or-cache fetch uses a proxy-authentication entry whatever the request's
        // credentials mode, so the page's own act carries the person's proxy credentials; the tool's act only
        // where the egress decision admitted it credentialed (docs/net-stack-design.md §3).
        let credentials = match x.answerer {
            Answerer::Person => CredentialState::Credentialed,
            Answerer::Tool | Answerer::Send if x.act.credentialed => CredentialState::Credentialed,
            Answerer::Tool | Answerer::Send => CredentialState::Uncredentialed,
        };
        // A preflight has no body that anybody reads.
        let streams = self.fetches[&id].r.streams && leg == Leg::Actual;
        let issued = match streams {
            true => net.issue_streaming(&x.partition, privacy_mode, &sent, credentials),
            false => net.issue(&x.partition, privacy_mode, &sent, credentials),
        };
        match issued {
            Ok(send) => {
                let f = self.fetches.get_mut(&id).expect("just seen");
                f.timing.leaves();
                if streams {
                    f.stream = Some(send);
                }
                self.sends.insert(
                    send,
                    Out {
                        fetch: id,
                        leg,
                        x,
                        cached,
                    },
                );
            }
            Err(e) => self.failed(net, id, leg, x, cached, e),
        }
    }

    /// An exchange of fetch `id` answered (with the network's reply where one was sent), or stopped: the hop
    /// goes on to its actual request after a passing preflight, or to the next hop or the fetch's outcome.
    fn answered(
        &mut self,
        net: &mut NetProcess,
        id: FetchId,
        leg: Leg,
        result: Result<(Answer, Option<Reply>), Stop>,
    ) {
        let (answer, network) = match result {
            Ok(a) => a,
            Err(s) => return self.end(id, s),
        };
        let mut f = self
            .fetches
            .remove(&id)
            .expect("an exchange answers a fetch being made");
        if let Some(reply) = &network {
            f.timing.answers(reply.timing, reply.protocol);
        }
        match leg {
            Leg::Worker => unreachable!("nothing left that has an answer"),
            Leg::Preflight => match self.after_preflight(&mut f, &answer) {
                Ok(()) => {
                    self.fetches.insert(id, f);
                    self.actual(net, id);
                }
                Err(s) => {
                    if let (Answerer::Person, Stop::NetworkError { why } | Stop::Lost { why }) =
                        (f.hop().answerer, &s)
                    {
                        let failed = ObservedOutcome::NetworkError(preflight_failed(why));
                        self.passive.push(passive_send(&f, Vec::new(), failed));
                    }
                    let outcome = s.outcome();
                    self.finished.push_back((id, outcome));
                }
            },
            Leg::Actual => {
                let challenged = self.challenged(id, &f, &answer, network.is_some());
                if challenged == Challenged::Again {
                    if let Some(send) = f.stream.take() {
                        self.drop_stream(net, send);
                    }
                    self.fetches.insert(id, f);
                    return self.actual(net, id);
                }
                let before = matches!(challenged, Challenged::Asks(_)).then(|| {
                    let mut f = f.clone();
                    f.stream = None;
                    f
                });
                match self.after_actual(&mut f, answer, network) {
                    None => {
                        if let Some(send) = f.stream.take() {
                            self.drop_stream(net, send);
                        }
                        self.fetches.insert(id, f);
                        self.hop(net, id);
                    }
                    Some(mut outcome) => {
                        match (&mut outcome, f.stream) {
                            (Outcome::Response(response), stream) => response.stream = stream,
                            (_, Some(send)) => self.drop_stream(net, send),
                            (_, None) => {}
                        }
                        match (challenged, before) {
                            (Challenged::Asks(info), Some(before)) => {
                                self.challenges.insert(id, (before, outcome));
                                self.challenged.push((id, info));
                            }
                            _ => self.finished.push_back((id, outcome)),
                        }
                    }
                }
            }
        }
    }

    /// Fetch §4.6 HTTP-network-or-cache fetch: "If response's status is 401, httpRequest's response tainting is not "cors",
    /// includeCredentials is true". The person is asked where the document speaks to its own origin or goes there: Chrome 159 shows no question for what
    /// a page takes in of another origin.
    fn challenged(
        &mut self,
        id: FetchId,
        f: &Fetch,
        answer: &Answer,
        is_network: bool,
    ) -> Challenged {
        let h = f.hop();
        let is_one = answer.status == 401
            && is_network
            && h.include_credentials
            && h.answerer == Answerer::Person
            && f.tainting != Tainting::Cors
            && !f.is_websocket();
        if !is_one {
            return Challenged::Response;
        }
        let mut head = b"HTTP/1.1 401 \0".to_vec();
        for of in &answer.headers {
            if of.name.eq_ignore_ascii_case(b"www-authenticate") {
                head.extend([&of.name[..], b": ", &of.value, b"\0"].concat());
            }
        }
        head.push(0);
        match self.server_auth.challenged(id.0, &head) {
            Challenged::Asks(_) if !self.asks_person || f.tainting != Tainting::Basic => {
                Challenged::Response
            }
            challenged => challenged,
        }
    }

    /// Fetch `id` stopped by `s` before its response.
    fn end(&mut self, id: FetchId, s: Stop) {
        let f = self.fetches.remove(&id);
        assert!(f.is_some(), "a fetch ends while it is being made");
        self.finished.push_back((id, s.outcome()));
    }

    /// One hop of fetch `id` begun: its facts computed, then its CORS-preflight fetch where §4.4 HTTP fetch asks
    /// one, else its actual request.
    fn hop(&mut self, net: &mut NetProcess, id: FetchId) {
        let mut f = self
            .fetches
            .remove(&id)
            .expect("a hop begins on a fetch being made");
        // A worker is asked for the address that the page named.
        if !f.may_have_worker()
            && let Some(outcome) = self.secures(&mut f)
        {
            self.finished.push_back((id, outcome));
            return;
        }
        if !f.may_have_worker() && f.asks_for_form() {
            let held = Outcome::Form(Box::new(Held(f)));
            self.finished.push_back((id, held));
            return;
        }
        match self.hop_facts(&mut f) {
            Err(s) => {
                let outcome = s.outcome();
                self.finished.push_back((id, outcome));
            }
            Ok((hop, preflight)) => {
                f.hop = Some(hop);
                self.fetches.insert(id, f);
                let Some(preflight) = self.stops_at_worker(net, id, preflight) else {
                    return;
                };
                match preflight {
                    Some(x) => self.start(net, id, Leg::Preflight, x),
                    None => self.actual(net, id),
                }
            }
        }
    }

    /// RFC 6797 §8.3 "URI Loading and Port Mapping", by a redirect of the browser's own before anything is asked, as net::URLRequestHttpJob::Create has
    /// it: the page sees one that no server sent. What `mixed_content` blocks or has go by `https:` is no such. An outcome is that of who follows none.
    fn secures(&mut self, f: &mut Fetch) -> Option<Outcome> {
        let current = f.url_list.last().expect("it is never empty");
        if mixed(&f.r, current) != Mixed::Goes {
            return None;
        }
        let to = self.strict.secures(current, history_store::now())?;
        // Fetch §4.7 "CORS-preflight fetch" goes to no other address.
        if f.r.mode == Mode::Cors && origin_of_url(current) != f.request_origin && f.is_unsafe() {
            return Some(Outcome::NetworkError {
                why: format!("the question whether {current} may be asked would be led elsewhere"),
            });
        }
        let is_asked = f.r.asks_redirects && !f.is_websocket() && f.r.asker != Asker::PersonSend;
        let response = is_asked.then(|| {
            let header = |name: &str, value: &str| Header {
                name: name.as_bytes().to_vec(),
                value: value.as_bytes().to_vec(),
            };
            Response {
                status: 307,
                status_text: b"Internal Redirect".to_vec(),
                headers: vec![
                    header("Location", to.as_str()),
                    header("Non-Authoritative-Reason", "HSTS"),
                ],
                is_posted: false,
                is_for_own_site: false,
                url_list: f.own_list().into(),
                is_by_worker: false,
                sent_on: Box::default(),
                came_back: None,
                body: Vec::new(),
                stream: None,
                tainting: f.tainting.word(),
                computed_type: String::new(),
                referrer: None,
                violates: Box::default(),
                timing: f.timing.clone(),
                served: None,
                fetch: None,
                is_credentialed: f.r.credentials == Credentials::Include,
                length: 0,
            }
        });
        let target = to.to_string();
        f.secured.push(f.url_list.len());
        f.url_list.push(to);
        f.timing.redirects();
        if let Some(response) = response {
            return Some(Outcome::Redirect(Box::new(Paused {
                f: f.clone(),
                target,
                resumable: true,
                response,
            })));
        }
        f.is_forbidden()
            .then(|| Outcome::Forbidden(std::mem::take(&mut f.violates)))
    }

    /// Fetch §4.6 HTTP-network-or-cache fetch of the hop's actual request.
    fn actual(&mut self, net: &mut NetProcess, id: FetchId) {
        let f = self
            .fetches
            .get(&id)
            .expect("an actual request is made for a fetch being made");
        let h = f.hop();
        let x = Exchange {
            act: f.act(),
            asks_credentials: h.asks_credentials,
            answerer: h.answerer,
            refusal: h.refusal.clone(),
            key: h.key.clone(),
            partition: h.partition.clone(),
            hop: h.index,
            cookies: Vec::new(),
        };
        self.start(net, id, Leg::Actual, x);
    }

    /// What `isolation` says of the hop of `f` to `current`, where that is not to be. Who began it is the client, and behind a redirect the server that
    /// sent it on, whoever began it before; a frame has those around it answer for it too, and what the person begins has neither. One that comes back
    /// there from where the site itself led may be.
    fn walls(&mut self, f: &mut Fetch, current: &Url) -> Option<Stopped> {
        let r = &f.r;
        let led = f.led();
        if let Some(of) = r.travels.as_ref().filter(|_| led.len() > 1) {
            self.isolation.is_sent_on(of, &led);
        }
        let is_isolated =
            site::host(current).is_some() && self.isolation.has(&Site::of_url(current));
        if r.is_attack || !is_isolated {
            return None;
        }
        let client = || {
            r.client
                .iter()
                .map(|of| Site::of_origin(of.origin()))
                .collect()
        };
        let way = match led.len() {
            0 | 1 if r.asker == Asker::PersonSend => Way::default(),
            0 | 1 if r.way.is_empty() => client(),
            0 | 1 => r.way.clone(),
            count => [Site::of_url(&led[count - 2])].into(),
        };
        let stopped = self.isolation.stops(&way, current);
        let around = r.around.iter().map(Site::of_origin);
        let stopped =
            stopped.or_else(|| { around }.find_map(|by| self.isolation.stops(&[by], current)))?;
        let index = led.len() - 1;
        let place = Some(u8::try_from(index).expect("no request is sent on so often"));
        if f.came_back == place {
            return None;
        }
        let travels = r.travels.as_ref().filter(|of| of.is_its || index > 0);
        if let Some(of) = travels
            && self.isolation.comes_back(of, &Site::of_url(current))
        {
            f.came_back = place;
            return None;
        }
        Some(stopped)
    }

    /// One hop's facts (Fetch §4.1 Main fetch, asked again on every hop as §4.5's recursive main fetch asks
    /// it): the response tainting, the egress decision, the request's `Origin`, `Referer`, Fetch Metadata and
    /// whether it includes credentials, and §4.4 HTTP fetch's CORS-preflight fetch where the CORS-preflight cache does not already
    /// permit the request, judged by the egress decision as every act is. Err is the network error that ends
    /// the fetch before anything is asked.
    fn hop_facts(&mut self, f: &mut Fetch) -> Result<(Hop, Option<Exchange>), Stop> {
        let index = f.url_list.len() - 1;
        let current = f
            .url_list
            .last()
            .expect("a request's URL list is never empty")
            .clone();
        let current = match mixed(&f.r, &current) {
            Mixed::Goes => current,
            Mixed::Upgraded => {
                let to = f.url_list.last_mut().expect("just seen");
                to.set_protocol("https");
                to.clone()
            }
            Mixed::Blocked if f.r.destination.is_navigation() => return Err(Stop::Mixed),
            Mixed::Blocked => {
                return Err(Stop::NetworkError {
                    why: format!("{current} is mixed content"),
                });
            }
        };
        if let Some(of) = self.walls(f, &current) {
            let (by, to) = (of.by.key(), of.to.as_str());
            let destination = f.r.destination;
            let kind = destination.name();
            eprintln!(
                "[host] @ISOLATED {}",
                json_object!("by": by, "to": to, "for": kind)
            );
            return Err(match destination {
                Destination::Document => Stop::Walled(Box::new(of)),
                _ => Stop::NetworkError {
                    why: "another site asks, and the person isolated this one".to_owned(),
                },
            });
        }
        if site::host(&current).is_some_and(|host| self.protected.is_locked(host)) {
            eprintln!(
                "[host] @LOCKED {}",
                json_object!("for": f.r.destination.name())
            );
            return Err(match f.r.destination {
                Destination::Document => Stop::Walled(Box::new(Stopped {
                    by: Site::NOBODY,
                    to: current,
                    is_locked: true,
                })),
                _ => Stop::NetworkError {
                    why: "the site is behind the person's password, and nobody opened it"
                        .to_owned(),
                },
            });
        }
        let r = &f.r;
        let classes: Vec<Bytes> = f.page.iter().map(|h| h.2).collect();
        let current_origin = origin_of_url(&current);
        let pairs: Vec<(Vec<u8>, Vec<u8>)> =
            f.page.iter().map(|h| (h.0.clone(), h.1.clone())).collect();
        let mut preflight = false;
        f.tainting = if (current_origin == f.request_origin && f.tainting == Tainting::Basic)
            || matches!(r.mode, Mode::Navigate | Mode::Websocket)
        {
            Tainting::Basic
        } else if r.mode == Mode::SameOrigin {
            return Err(Stop::NetworkError {
                why: "a same-origin request to another origin".to_owned(),
            });
        } else if r.mode == Mode::NoCors && r.asks_redirects && r.asker != Asker::PersonSend {
            return Err(Stop::NetworkError {
                why: "a no-cors request to another origin that follows no redirect".to_owned(),
            });
        } else if r.mode == Mode::NoCors {
            Tainting::Opaque
        } else {
            preflight = f.is_unsafe();
            Tainting::Cors
        };
        // Fetch §3.7: "cross-origin-embedder-policy allows credentials".
        let is_credentialless = f.tainting == Tainting::Opaque
            && r.client
                .as_ref()
                .is_some_and(|of| of.embedder == embedder_policy::Policy::Credentialless);
        let asks_credentials = !is_credentialless
            && (r.credentials == Credentials::Include
                || (r.credentials == Credentials::SameOrigin && f.tainting == Tainting::Basic));
        // The tool reads the scripts that its paths load with nothing of the person's, whatever the page asks for.
        let is_read = r.asker == Asker::Page(Role::Solving) && r.destination.is_script_like();
        let include_credentials = asks_credentials && !is_read;
        let headers = if classes.is_empty() {
            None
        } else {
            Some(classes.as_slice())
        };
        let facts = Facts {
            asker: r.asker,
            url: current.as_str(),
            destination: r.destination,
            provenance: r.provenance,
            doc: f.doc,
            pinned: r.pinned,
            actor: r.actor,
            driven: r.driven,
            address: r.address,
            body: f.body_class,
            method: &f.method,
            credentialed: include_credentials,
            headers,
        };
        let refused_url = |e: NoAddress| Stop::NetworkError {
            why: format!("the zone's URL parser refuses {current}: {e}"),
        };
        let decision = self.policy.decide(&facts).map_err(refused_url)?;
        let refusal = refusal_of(&decision, index, &facts);
        let answerer = decision.answerer;
        let site_fn = |h: &str| public_suffix::registrable_domain(h).map(str::to_owned);
        let url_origins: Vec<Origin> = f.url_list.iter().map(origin_of_url).collect();
        // The document of a frame at the page's origin is asked for in the mode that keeps it there, and says what every navigation says.
        let said = if r.destination.is_navigation() {
            Mode::Navigate
        } else {
            r.mode
        };
        let md_request = fetch_metadata::Request {
            url_list: &url_origins,
            origin: &f.request_origin,
            mode: said,
            destination: r.destination,
            user_activation: r.user_activation,
            user_initiated: r.client.is_none(),
        };
        let serialized_origin = fetch_metadata::serialize_request_origin(&md_request, &site_fn);
        let origin_header = if r.client.is_none() {
            None
        } else if r.mode == Mode::Websocket {
            Some(serialized_origin.clone())
        } else {
            request_origin_header(
                &serialized_origin,
                &f.method,
                mode_word(said),
                current.as_str(),
                f.policy,
                f.brings == Destination::None && !r.is_prefetch,
            )
        };
        let referer = match &r.client {
            // Referrer Policy §8.3: "If document's origin is an opaque origin, return no referrer."
            Some(client) if matches!(client.origin(), Origin::Opaque(_)) => None,
            Some(_) => f
                .referrer
                .as_ref()
                .and_then(|from| request_referrer(from, f.policy, current.as_str())),
            None => None,
        };
        let mut fetch_metadata =
            fetch_metadata::metadata_fields(&md_request, &site_fn).unwrap_or_default();
        if !fetch_metadata.is_empty() && is_third_party(f, &current) {
            fetch_metadata.push(("Sec-Fetch-Storage-Access", "active".to_owned()));
        }
        // RFC 6265bis-22 §5.2 "Same-site" and "cross-site" Requests: a typed navigation has no initiator; a
        // page's request is same-site when every URL of its chain is same-site with the site it compares against.
        let top_level_navigation = f.brings == Destination::Document;
        let same_site = match (&r.client, &f.top_level) {
            (None, _) => true,
            // The "site for cookies" of a worker whose origin is no one else's is null in Chrome 159.0.8154.112: it has no site.
            (Some(c), _) if c.is_worker && matches!(c.origin(), Origin::Opaque(_)) => false,
            (Some(c), _)
                if (c.is_cross_site || c.is_without_same_site) && !top_level_navigation =>
            {
                false
            }
            (Some(c), t) => {
                let reference = match t {
                    Some(t) if !top_level_navigation => t.clone(),
                    _ => Site::of_origin(c.origin()),
                };
                Site::of_origin(c.origin()) == reference
                    && f.url_list.iter().all(|u| Site::of_url(u) == reference)
            }
        };
        let safe_method = method_is_safe(&f.method);
        let mut wire = current.clone();
        wire.set_fragment(None);
        let top_level = f.top_level.clone();
        let top_level = top_level.unwrap_or_else(|| Site::of_url(&current));
        // No cache answers a WebSocket, nor a request that says so.
        let key = match r.mode {
            Mode::Websocket => None,
            _ if r.cache_mode == CacheMode::NoStore => None,
            _ => cache_key(r, &f.request_origin, &wire, &top_level),
        };
        let partition = top_level.key();
        let cookie_partition = cookie_partition(&top_level, is_within_another(f, &current));
        // Fetch §4.4 HTTP fetch: a preflight unless the CORS-preflight cache already permits the method (a
        // CORS-safelisted one needs no entry unless the use-CORS-preflight flag is set) and every CORS-unsafe
        // request-header name.
        let mut preflight_answerer = None;
        let mut preflight_exchange = None;
        if preflight {
            let matched = Matched {
                key: &partition,
                origin: &serialized_origin,
                url: wire.as_str(),
                credentials_include: r.credentials == Credentials::Include,
            };
            let names = unsafe_request_header_names(&pairs);
            let now = now_micros();
            let permitted = ((safelisted_method(&f.method) && !r.use_cors_preflight)
                || self.preflights.method_match(&matched, &f.method, now))
                && names
                    .iter()
                    .all(|n| self.preflights.header_match(&matched, n, now));
            if !permitted {
                let preflight_facts = Facts {
                    body: Body::None,
                    method: "OPTIONS",
                    credentialed: false,
                    ..facts
                };
                let d = self
                    .policy
                    .decide(&preflight_facts)
                    .map_err(|e| Stop::NetworkError {
                        why: format!("the zone's URL parser refuses {wire}: {e}"),
                    })?;
                let composed = compose_preflight(&PreflightComposition {
                    destination: r.destination,
                    method: &f.method,
                    unsafe_names: &names,
                    origin: &serialized_origin,
                    fetch_metadata: &fetch_metadata,
                    referer: referer.as_deref(),
                    cache_mode: r.cache_mode,
                });
                preflight_answerer = Some(d.answerer);
                preflight_exchange = Some(Exchange {
                    act: Act {
                        request: Request {
                            method: "OPTIONS".to_owned(),
                            url: wire.to_string(),
                            headers: composed
                                .headers
                                .into_iter()
                                .map(|(name, value)| Header { name, value })
                                .collect(),
                            body: None,
                            priority: composed.priority,
                            priority_incremental: composed.priority_incremental,
                        },
                        // Fetch §4.8 CORS-preflight fetch's request has credentials mode "same-origin" and
                        // response tainting "cors", so it includes none.
                        credentialed: false,
                    },
                    asks_credentials: false,
                    answerer: d.answerer,
                    refusal: refusal_of(&d, index, &preflight_facts),
                    key: key.clone(),
                    partition: partition.clone(),
                    hop: index,
                    cookies: Vec::new(),
                });
            }
        }
        // Fetch §4.6 HTTP-network-or-cache fetch: `Content-Length` is the body's length, or `0` for a null body
        // when the method is `POST` or `PUT`.
        let body_length = match &f.body {
            Some(b) => Some(b.len()),
            None if f.method == "POST" || f.method == "PUT" => Some(0),
            None => None,
        };
        f.referrer.clone_from(&referer);
        Ok((
            Hop {
                index,
                current,
                wire,
                partition,
                cookie_partition,
                pairs,
                include_credentials,
                asks_credentials,
                serialized_origin,
                origin_header,
                referer,
                fetch_metadata,
                same_site,
                safe_method,
                top_level_navigation,
                body_length,
                answerer,
                refusal,
                key,
                preflight_answerer,
            },
            preflight_exchange,
        ))
    }

    /// Fetch §4.8 CORS-preflight fetch's steps after its response: the CORS check done for the actual request's
    /// credentials mode, the ok status, and the method and header names it grants, written to §4.9's cache where
    /// the observed world made it. Err is the network error that ends the actual request.
    fn after_preflight(&mut self, f: &mut Fetch, answer: &Answer) -> Result<(), Stop> {
        let h = f.hop();
        let credentials_include = f.r.credentials == Credentials::Include;
        let matched = Matched {
            key: &h.partition,
            origin: &h.serialized_origin,
            url: h.wire.as_str(),
            credentials_include,
        };
        // Step 7: the CORS check is done on the actual request, for its credentials mode, and the status is ok.
        if !cors_check(
            get(&answer.headers, "Access-Control-Allow-Origin").as_deref(),
            get(&answer.headers, "Access-Control-Allow-Credentials").as_deref(),
            credentials_include,
            matched.origin,
        ) || !(200..=299).contains(&answer.status)
        {
            return Err(Stop::NetworkError {
                why: format!(
                    "the CORS-preflight fetch of {} failed its CORS check or status",
                    h.wire
                ),
            });
        }
        let values = |n: &str| -> Vec<Vec<u8>> {
            answer
                .headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case(n.as_bytes()))
                .map(|h| h.value.clone())
                .collect()
        };
        let (acam, acah, max_age) = (
            values("Access-Control-Allow-Methods"),
            values("Access-Control-Allow-Headers"),
            values("Access-Control-Max-Age"),
        );
        let asked = Asked {
            method: &f.method,
            headers: &h.pairs,
            credentials_include,
            use_cors_preflight: f.r.use_cors_preflight,
        };
        let granted =
            cors_preflight::judge(&slices(&acam), &slices(&acah), &slices(&max_age), &asked)
                .map_err(|why| Stop::NetworkError { why })?;
        if h.preflight_answerer == Some(Answerer::Person) {
            self.preflights.store(&matched, &granted, now_micros());
        }
        Ok(())
    }

    /// The hop's actual request answered: Fetch §4.7's storing of the reply's cookies, §4.4's CORS check,
    /// §4.5 HTTP-redirect fetch's next hop, for which there is None, or the response, filtered by §2.10 and §3.6.1's MIME-type checks.
    fn after_actual(
        &mut self,
        f: &mut Fetch,
        reply: Answer,
        network: Option<Reply>,
    ) -> Option<Outcome> {
        let h = f.hop.take().expect("an answered hop is the fetch's hop");
        // The bytes of one that was validated are the HTTP cache's.
        let sent = network.as_ref().filter(|sent| sent.status == reply.status);
        let length = sent.map_or(reply.body.len() as u64, |sent| sent.encoded_length);
        let sent = network.iter().flat_map(|sent| &sent.headers);
        let mut stated =
            sent.filter(|of| of.name.eq_ignore_ascii_case(b"strict-transport-security"));
        // What the tool is told of it is nothing that the visit goes by.
        if let Some(stated) = stated.next().filter(|_| h.answerer != Answerer::Tool) {
            let now = history_store::now();
            self.strict.states(&h.current, &stated.value, now);
        }
        let is_cleared = self.clears(&h, &reply.headers);
        // Fetch §4.7 HTTP-network fetch: a request that included credentials stores the reply's cookies, but for a reply that has them go.
        if let (true, false, Some(reply)) = (h.include_credentials, is_cleared, &network) {
            for c in reply
                .headers
                .iter()
                .filter(|c| c.name.eq_ignore_ascii_case(b"set-cookie"))
            {
                self.receive_cookie(&h, &c.value);
            }
        }
        let is_basic = f.tainting == Tainting::Basic;
        f.timing
            .judges(is_basic, &h.serialized_origin, &reply.headers);
        let current = &h.current;
        // Fetch §4.4 HTTP fetch: a CORS-tainted request's response passes the CORS check, a redirect's too. The reply to
        // the person's send is read by the person and no page.
        if f.tainting == Tainting::Cors
            && f.r.asker != Asker::PersonSend
            && !cors_check(
                get(&reply.headers, "Access-Control-Allow-Origin").as_deref(),
                get(&reply.headers, "Access-Control-Allow-Credentials").as_deref(),
                f.r.credentials == Credentials::Include,
                &h.serialized_origin,
            )
        {
            return Some(Outcome::NetworkError {
                why: format!("{current} failed the CORS check"),
            });
        }
        let from = origin_of_url(current);
        let embedder =
            f.r.client
                .as_ref()
                .map_or_else(Default::default, |of| of.embedder);
        let own = embedder_policy::Response {
            headers: &reply.headers,
            origin: &from,
            is_credentialed: h.include_credentials,
        };
        if f.tainting == Tainting::Opaque
            && !embedder_policy::may_have((&f.request_origin, embedder), &own, false)
        {
            return Some(Outcome::NetworkError {
                why: format!(
                    "{current} is not for other origins, by its Cross-Origin-Resource-Policy"
                ),
            });
        }
        if matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
            let locations: Vec<&Header> = reply
                .headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case(b"location"))
                .collect();
            if let [only] = locations.as_slice() {
                // Fetch §2.2.6 Responses' location URL, then §4.5 HTTP-redirect fetch.
                let Some(mut next) = Url::parse(&isomorphic(&only.value), Some(current)) else {
                    return Some(Outcome::NetworkError {
                        why: "a redirect's Location is not a URL".to_owned(),
                    });
                };
                if next.fragment().is_none() {
                    next.set_fragment(current.fragment());
                }
                let credentials_in_url = !next.username().is_empty() || !next.password().is_empty();
                let is_far = origin_of_url(&next) != origin_of_url(current);
                let is_refused = credentials_in_url
                    && (f.r.mode == Mode::Cors && is_far || f.tainting == Tainting::Cors);
                let resumable = matches!(next.scheme(), "http" | "https") && !is_refused;
                let paused = (f.r.asks_redirects && f.url_list.len() <= 20).then(|| Response {
                    status: reply.status,
                    status_text: reply.status_text.clone(),
                    headers: reply
                        .headers
                        .iter()
                        .filter(|h| {
                            !h.name.eq_ignore_ascii_case(b"set-cookie")
                                && !h.name.eq_ignore_ascii_case(b"set-cookie2")
                        })
                        .cloned()
                        .collect(),
                    is_posted: false,
                    is_for_own_site: false,
                    url_list: f.own_list().into(),
                    body: Vec::new(),
                    stream: None,
                    tainting: f.tainting.word(),
                    computed_type: String::new(),
                    referrer: None,
                    violates: Box::default(),
                    sent_on: Box::default(),
                    came_back: None,
                    timing: f.timing.clone(),
                    served: None,
                    fetch: None,
                    is_by_worker: false,
                    is_credentialed: h.include_credentials,
                    length: 0,
                });
                if let (false, Some(response)) = (resumable, &paused) {
                    return Some(Outcome::Redirect(Box::new(Paused {
                        f: f.clone(),
                        target: next.to_string(),
                        resumable,
                        response: response.clone(),
                    })));
                }
                if !resumable || f.url_list.len() > 20 {
                    return Some(Outcome::NetworkError {
                        why: format!("a redirect to {next} that HTTP-redirect fetch refuses"),
                    });
                }
                if ((reply.status == 301 || reply.status == 302) && f.method == "POST")
                    || (reply.status == 303 && f.method != "GET" && f.method != "HEAD")
                {
                    f.method = "GET".to_owned();
                    f.body = None;
                    f.body_class = Body::None;
                    f.page.retain(|h| {
                        ![
                            b"content-encoding".as_slice(),
                            b"content-language",
                            b"content-location",
                            b"content-type",
                        ]
                        .iter()
                        .any(|n| h.0.eq_ignore_ascii_case(n))
                    });
                }
                if origin_of_url(&next) != origin_of_url(current) {
                    f.page
                        .retain(|h| !h.0.eq_ignore_ascii_case(b"authorization"));
                }
                // Referrer Policy §8.2 Set request's referrer policy on redirect.
                if let Some(policy) = stated_policy(&reply.headers) {
                    f.policy = policy;
                }
                let origin = origin_of_url(current);
                f.sent_on.push(SentOn {
                    policy: match f.r.destination {
                        Destination::Document => opener_policy::stated(&reply.headers, &origin),
                        _ => opener_policy::Policy::UnsafeNone,
                    },
                    origin,
                });
                let target = next.to_string();
                f.url_list.push(next);
                f.asks_worker = true;
                f.timing.redirects();
                if let Some(response) = paused {
                    return Some(Outcome::Redirect(Box::new(Paused {
                        f: f.clone(),
                        target,
                        resumable,
                        response,
                    })));
                }
                return match f.is_forbidden() {
                    true => Some(Outcome::Forbidden(std::mem::take(&mut f.violates))),
                    false => None,
                };
            }
            if locations.len() > 1 {
                return Some(Outcome::NetworkError {
                    why: "a redirect with more than one Location".to_owned(),
                });
            }
        }
        Some(self.judged(f, h, reply, length, false))
    }

    /// Fetch §4.1 Main fetch, from what blocks a response by its type on. `is_by_worker`: no server was asked, so nothing that the network's part of
    /// the browser looks at was there.
    fn judged(
        &mut self,
        f: &mut Fetch,
        h: Hop,
        reply: Answer,
        length: u64,
        is_by_worker: bool,
    ) -> Outcome {
        let current = &h.current;
        let from = origin_of_url(current);
        let embedder =
            f.r.client
                .as_ref()
                .map_or_else(Default::default, |of| of.embedder);
        let headers: Vec<Header> = reply
            .headers
            .into_iter()
            .filter(|h| {
                !h.name.eq_ignore_ascii_case(b"set-cookie")
                    && !h.name.eq_ignore_ascii_case(b"set-cookie2")
            })
            .collect();
        let content_types: Vec<&[u8]> = headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case(b"content-type"))
            .map(|h| h.value.as_slice())
            .collect();
        let (supplied, _) = mime_sniff::supplied(&content_types);
        let nosniff = nosniff(&headers);
        // Fetch §2.10 Should response to request be blocked due to its MIME type? and §3.6.1 … due to
        // nosniff?, over the MIME type §3.5 extracts (approximated by the supplied type).
        let essence = supplied.as_ref().map(mime_sniff::MimeType::essence);
        let essence = essence.as_deref();
        let destination = f.r.destination;
        let mime_blocked = destination.is_script_like()
            && essence.is_some_and(|e| {
                e.starts_with("audio/")
                    || e.starts_with("image/")
                    || e.starts_with("video/")
                    || e == "text/csv"
            });
        let nosniff_blocked = nosniff
            && ((destination.is_script_like()
                && !essence.is_some_and(mime_sniff::javascript_essence))
                || (destination == Destination::Style && essence != Some("text/css")));
        if mime_blocked || nosniff_blocked {
            return Outcome::NetworkError {
                why: format!("{current} is blocked by its MIME type {essence:?}"),
            };
        }
        // A `fetch()` hears no less of one that is blocked, and what a worker answers with one has nothing of its body: `solving::opaque_bodies`.
        let is_far = |client: &DocumentRecord| *client.origin() != from;
        if f.tainting == Tainting::Opaque
            && !is_by_worker
            && destination != Destination::None
            && f.r.client.as_ref().is_some_and(is_far)
            && let Some(why) = blocked_as_opaque(reply.status, &headers, &reply.body)
        {
            return Outcome::NetworkError {
                why: format!("{current} is blocked as an opaque response: {why}"),
            };
        }
        // HTML §7.1.4.2 "check a global object's embedder policy", which asks nothing of the other kinds of worker: each has its script's own, and that
        // alone.
        if f.r.destination == Destination::Worker
            && embedder.isolates()
            && !embedder_policy::stated(&headers, potentially_trustworthy(&from)).isolates()
        {
            return Outcome::NetworkError {
                why: format!("{current} is a worker without the embedder policy of its owner"),
            };
        }
        // Fetch §4.1 Main fetch's last steps, as Chrome 159.0.8154.112 takes them: the null body of a 204 or of a HEAD is an empty
        // one, and an opaque response fails a fetch() by any metadata and an element by what names a digest.
        let integrity = Integrity::parse(&f.r.integrity);
        let opaque_fails = f.tainting == Tainting::Opaque
            && (integrity.asks()
                || (f.r.destination == Destination::None && !f.r.integrity.is_empty()));
        if opaque_fails || !integrity.matches(&reply.body) {
            return Outcome::NetworkError {
                why: format!("{current} is not what the request's integrity metadata names"),
            };
        }
        let computed_type = computed_type(&headers, &reply.body);
        Outcome::Response(Response {
            status: reply.status,
            status_text: reply.status_text,
            is_posted: f.body.is_some(),
            is_for_own_site: f.has_strict_cookies || h.varies_by_site(&headers),
            headers,
            url_list: f.own_list().into(),
            body: reply.body,
            stream: None,
            tainting: f.tainting.word(),
            computed_type,
            referrer: h.referer,
            violates: std::mem::take(&mut f.violates).into(),
            sent_on: std::mem::take(&mut f.sent_on).into(),
            came_back: f.came_back,
            timing: f.timing.clone(),
            served: None,
            fetch: None,
            is_by_worker,
            is_credentialed: h.include_credentials,
            length,
        })
    }
}

/// Opaque-response blocking: why nobody gets the answer of another origin with these headers, where that is so.
pub fn blocked_as_opaque(status: u16, headers: &[Header], body: &[u8]) -> Option<&'static str> {
    let supplied = supplied_type(headers).0;
    let essence = supplied.as_ref().map(mime_sniff::MimeType::essence);
    let mut ranges = headers.iter();
    let range = ranges.find(|of| of.name.eq_ignore_ascii_case(b"content-range"));
    let opaque = orb::Opaque {
        status,
        essence: essence.as_deref(),
        is_nosniff: nosniff(headers),
        content_range: range.map(|of| &of.value[..]),
        body,
    };
    opaque.is_blocked()
}

/// MIME Sniffing §7 Determining the computed MIME type of a resource, of a reply with `headers` and `body`.
pub fn computed_type(headers: &[Header], body: &[u8]) -> String {
    let (supplied, apache) = supplied_type(headers);
    mime_sniff::computed(supplied.as_ref(), apache, nosniff(headers), body)
}

/// Whether that is not known before as much of the body is there as `mime_sniff::HEADER` says.
pub fn type_is_inside(headers: &[Header]) -> bool {
    let (supplied, apache) = supplied_type(headers);
    mime_sniff::looks_inside(supplied.as_ref(), apache, nosniff(headers))
}

fn supplied_type(headers: &[Header]) -> (Option<mime_sniff::MimeType>, bool) {
    let content_types: Vec<&[u8]> = headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case(b"content-type"))
        .map(|h| h.value.as_slice())
        .collect();
    mime_sniff::supplied(&content_types)
}

/// The actual request of fetch `f`'s hop, answered by `outcome` with the cookies named `cookies`.
fn passive_send(f: &Fetch, cookies: Vec<String>, outcome: ObservedOutcome) -> PassiveSend {
    let h = f.hop();
    let exchange = observed::Exchange {
        method: f.method.clone(),
        url: h.wire.to_string(),
        destination: f.r.destination,
        is_prefetch: f.r.is_prefetch,
        redirected: h.index > 0,
        requester: f
            .r
            .client
            .as_ref()
            .map(|c| (c.url().to_owned(), serialized_origin(c.origin()))),
        headers: f
            .page
            .iter()
            .map(|(n, v, _)| (isomorphic(n), isomorphic(v)))
            .collect(),
        body: f.body.clone(),
        credentialed: h.include_credentials,
        cookies,
        outcome,
    };
    PassiveSend {
        exchange,
        sender: f.r.client.clone().map(|record| SentBy {
            record,
            top_level_site: f.top_level.clone(),
        }),
    }
}

/// Why a request whose CORS-preflight fetch failed was not sent.
fn preflight_failed(why: &str) -> String {
    format!("its CORS preflight failed: {why}")
}

pub fn mode_word(m: Mode) -> &'static str {
    match m {
        Mode::SameOrigin => "same-origin",
        Mode::NoCors => "no-cors",
        Mode::Cors => "cors",
        Mode::Navigate => "navigate",
        Mode::Websocket => "websocket",
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn typed(address: &str) -> FetchRequest {
        crate::visit::request(crate::visit::To {
            address,
            cache_mode: CacheMode::Default,
            by: None,
            way: Way::default(),
            travels: None,
            is_attack: false,
            whose: crate::page_leave::Whose::Person,
            form: None,
        })
    }

    /// Where the cookies of this address are for a page of its own site.
    fn page_place(at: &Url) -> Place {
        cookie_place(at, &cookie_partition(&Site::of_url(at), false)).expect("it is short")
    }

    /// A zone that keeps nothing.
    pub(crate) fn zone_fetch() -> ZoneFetch {
        ZoneFetch::new(GrantStore::none(), CookieStore::in_memory())
    }

    /// A grant no registry row lets name is answered with the registry's reason, and there is none for a value
    /// that refused nothing.
    #[test]
    fn a_trial_grant() {
        let z = zone_fetch();
        assert_eq!(
            z.grant("https://a.test", "role", "solving"),
            Grant::None("role=solving: does-not-gate".to_owned())
        );
        assert_eq!(
            z.grant("https://a.test", "destination", "value"),
            Grant::None("no request is refused there".to_owned())
        );
    }

    /// A navigation of the page's own act stopped at a redirect to `target`.
    pub(crate) fn paused_at(target: &str) -> Paused {
        let mut r = typed("https://a.test/");
        r.asks_redirects = true;
        let f = Fetch {
            top_level: None,
            request_origin: Origin::Opaque(0),
            doc: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
            navigation: true,
            url_list: vec![
                Url::parse(&r.url, None).unwrap(),
                Url::parse(target, None).unwrap(),
            ],
            secured: Vec::new(),
            method: r.method.clone(),
            body: None,
            body_class: Body::None,
            page: Vec::new(),
            policy: r.referrer_policy,
            referrer: r.referrer.clone(),
            tainting: Tainting::Basic,
            hop: None,
            has_strict_cookies: false,
            stream: None,
            violates: Vec::new(),
            sent_on: Vec::new(),
            came_back: None,
            timing: FetchTiming::now(),
            r,
            brings: Destination::Document,
            before: 0,
            is_led_by_worker: false,
            asks_worker: true,
            behind_worker: None,
        };
        Paused {
            f,
            target: target.to_owned(),
            resumable: true,
            response: Response {
                status: 302,
                status_text: Vec::new(),
                headers: Vec::new(),
                is_posted: false,
                is_for_own_site: false,
                url_list: ["https://a.test/".to_owned()].into(),
                body: Vec::new(),
                stream: None,
                tainting: "basic",
                computed_type: String::new(),
                referrer: None,
                violates: Box::default(),
                sent_on: Box::default(),
                came_back: None,
                timing: FetchTiming::now(),
                length: 0,
                served: None,
                fetch: None,
                is_by_worker: false,
                is_credentialed: false,
            },
        }
    }

    /// The request after a redirect of the person's send is shown as it leaves: without the credentials its first target
    /// was given, and with the cookies the store answers the new one.
    #[test]
    fn a_redirect_of_a_send_is_shown_before_it_is_followed() {
        let mut z = zone_fetch();
        let at = Url::parse("https://b.test/x", None).expect("a URL");
        let place = page_place(&at);
        let from = Source::Http {
            is_same_site: true,
            is_top_level_navigation: true,
        };
        let cookie = b"b=1; SameSite=None; Secure";
        z.cookies.sets(place.clone(), from, cookie);
        let mut p = paused_at("https://b.test/x");
        let seen = "https://a.test/";
        let mut r = typed(seen);
        r.asker = Asker::PersonSend;
        r.destination = Destination::None;
        r.credentials = Credentials::Include;
        r.mode = Mode::Cors;
        r.client = Some(DocumentRecord {
            name: "d1".to_owned(),
            place: DocumentPlace::new(
                seen.to_owned(),
                origin_of_url(&Url::parse(seen, None).expect("a URL")),
            ),
            referrer_policy: ReferrerPolicy::default(),
            record: p.f.doc,
            is_worker: false,
            is_cross_site: false,
            is_without_same_site: false,
            sandbox: Flags::NONE,
            embedder: embedder_policy::Policy::UnsafeNone,
            is_secure: true,
            prohibits_mixed: true,
            permissions: Arc::default(),
        });
        p.f = Fetch::new(r, Some(site("https://a.test")), p.f.url_list[0].clone());
        p.f.url_list.push(at.clone());
        let shown = z.preview_next(&p).expect("it would leave");
        assert_eq!((shown.method(), shown.url()), ("GET", "https://b.test/x"));
        assert_eq!(shown.cookies, ["b"]);
        p.resumable = false;
        assert!(z.preview_next(&p).is_err());
    }

    fn site(of: &str) -> Site {
        Site::of_url(&Url::parse(of, None).expect("a URL"))
    }

    /// Two pages whose origins are null have nothing of the network's together, and nothing that they load is kept.
    #[test]
    fn a_page_with_a_null_origin_has_a_partition_of_its_own() {
        let mut z = zone_fetch();
        let at = Url::parse("https://a.test/x", None).expect("a URL");
        let mut asked = |top_level: Site| {
            let mut f = Fetch::new(typed(at.as_str()), Some(top_level), at.clone());
            let (hop, _) = z.hop_facts(&mut f).expect("it leaves");
            (hop.partition, hop.key.is_some())
        };
        let alone = |number| Site::of_origin(&Origin::Opaque(number));
        let (one, other) = (asked(alone(1)), asked(alone(2)));
        assert!(one.0 != other.0 && !one.1 && !other.1);
        assert_eq!(
            asked(site("https://b.test")),
            ("https://b.test".into(), true)
        );
    }

    /// Who opens a finding sends what the person of the attack sends, who follows a link of another site's page: that is no typed address.
    #[test]
    fn a_finding_is_opened_from_another_site() {
        let mut z = zone_fetch();
        let at = Url::parse("https://a.test/x", None).expect("a URL");
        let place = page_place(&at);
        let from = Source::Http {
            is_same_site: true,
            is_top_level_navigation: true,
        };
        for cookie in [&b"strict=1; SameSite=Strict"[..], b"lax=1; SameSite=Lax"] {
            z.cookies.sets(place.clone(), from, cookie);
        }
        let vary = [Header {
            name: b"Vary".to_vec(),
            value: b"Accept, sec-fetch-site".to_vec(),
        }];
        let mut asked = |by: Option<&DocumentRecord>| {
            let r = crate::visit::request(crate::visit::To {
                address: at.as_str(),
                cache_mode: CacheMode::Default,
                by,
                way: Way::default(),
                travels: None,
                is_attack: false,
                whose: crate::page_leave::Whose::Person,
                form: None,
            });
            let mut f = Fetch::new(r, None, at.clone());
            let (hop, _) = z.hop_facts(&mut f).expect("it leaves");
            let site = hop
                .fetch_metadata
                .iter()
                .find(|of| of.0 == "Sec-Fetch-Site");
            let of = (
                site.map(|of| of.1.clone()).unwrap_or_default(),
                hop.referer.clone(),
                hop.varies_by_site(&vary),
                hop.varies_by_site(&[]),
            );
            f.hop = Some(hop);
            let carried = f.cookies(&mut z.cookies, true).expect("the store answers");
            (of, carried.names.len(), carried.has_strict)
        };
        let typed = ("none".to_owned(), None, true, false);
        assert_eq!(asked(None), (typed, 2, true));
        let link = ("cross-site".to_owned(), None, false, false);
        let page = crate::visit::attackers_page();
        assert_eq!(asked(Some(&page)), (link, 1, false));
    }

    /// The document of a frame is asked for in the mode "same-origin", so a redirect to another origin ends before that one is asked:
    /// the process of the page around it gets nothing of what is there.
    #[test]
    fn the_document_of_a_frame_does_not_leave_its_origin() {
        let mut z = zone_fetch();
        let seen = Url::parse("https://a.test/", None).expect("a URL");
        let mut hop = |target| {
            let mut f = paused_at(target).f;
            f.r.destination = Destination::IFrame;
            f.r.mode = Mode::SameOrigin;
            f.r.client = Some(DocumentRecord {
                name: "d1".to_owned(),
                place: DocumentPlace::new(seen.to_string(), origin_of_url(&seen)),
                referrer_policy: ReferrerPolicy::default(),
                record: f.doc,
                is_worker: false,
                is_cross_site: false,
                is_without_same_site: false,
                sandbox: Flags::NONE,
                embedder: embedder_policy::Policy::UnsafeNone,
                is_secure: true,
                prohibits_mixed: true,
                permissions: Arc::default(),
            });
            f.request_origin = origin_of_url(&seen);
            z.hop_facts(&mut f).map(|_| ())
        };
        assert!(hop("https://a.test/frame").is_ok());
        let Err(Stop::NetworkError { why }) = hop("https://bank.test/") else {
            panic!("another origin was asked for a frame's document");
        };
        assert_eq!(why, "a same-origin request to another origin");
    }

    /// The page's request is recorded as it was composed, once: its headers and body, whether it included credentials and
    /// what its reply's bytes are. A preflight is no request of the page's, and one that fails is its request's failure.
    #[test]
    fn what_the_page_sent_is_recorded() {
        let mut z = zone_fetch();
        let mut f = paused_at("https://b.test/x?q=1").f;
        f.r.asker = Role::Person.into();
        f.r.destination = Destination::None;
        f.r.credentials = Credentials::Include;
        f.r.mode = Mode::Cors;
        let seen = Url::parse("https://a.test/", None).expect("a URL");
        f.r.client = Some(DocumentRecord {
            name: "d1".to_owned(),
            place: DocumentPlace::new(seen.to_string(), origin_of_url(&seen)),
            referrer_policy: ReferrerPolicy::default(),
            record: f.doc,
            is_worker: false,
            is_cross_site: false,
            is_without_same_site: false,
            sandbox: Flags::NONE,
            embedder: embedder_policy::Policy::UnsafeNone,
            is_secure: true,
            prohibits_mixed: true,
            permissions: Arc::default(),
        });
        f.request_origin = origin_of_url(&seen);
        f.method = "POST".to_owned();
        f.body = Some(b"[1]".to_vec());
        f.page = vec![(b"X-Id".to_vec(), b"7".to_vec(), Bytes::Concrete)];
        let Ok((h, _)) = z.hop_facts(&mut f) else {
            panic!("the page's own act was stopped");
        };
        let mut x = exchange(h.answerer);
        x.cookies = vec!["b".to_owned()];
        f.hop = Some(h);
        z.fetches.insert(FetchId(9), f);
        let json = vec![Header {
            name: b"Content-Type".to_vec(),
            value: b"application/json".to_vec(),
        }];
        let answered = || ObservedOutcome::Answered {
            status: 200,
            by: By::Server,
            mime: computed_type(&json, b"{}"),
        };
        z.record_passive(FetchId(9), Leg::Preflight, &x, answered());
        assert!(z.take_passive().is_empty());
        z.record_passive(FetchId(9), Leg::Actual, &x, answered());
        let failed = ObservedOutcome::NetworkError("no route".to_owned());
        z.record_passive(FetchId(9), Leg::Preflight, &x, failed);
        let [sent, unsent] = &z.take_passive()[..] else {
            panic!("two requests of the page")
        };
        let sender = sent.sender.as_ref().expect("the document that asked");
        assert_eq!(sender.record.name, "d1");
        let (sent, unsent) = (&sent.exchange, &unsent.exchange);
        assert_eq!(
            (sent.method.as_str(), sent.url.as_str()),
            ("POST", "https://b.test/x?q=1")
        );
        assert_eq!(sent.headers, [("X-Id".to_owned(), "7".to_owned())]);
        assert_eq!(sent.body.as_deref(), Some(&b"[1]"[..]));
        assert!(sent.credentialed && sent.cookies == ["b"]);
        assert_eq!(
            sent.requester,
            Some(("https://a.test/".to_owned(), "https://a.test".to_owned()))
        );
        assert_eq!(sent.outcome, answered());
        assert_eq!(unsent.url, sent.url);
        assert!(unsent.cookies.is_empty());
        assert!(
            matches!(&unsent.outcome, ObservedOutcome::NetworkError(w) if w.contains("preflight"))
        );
        assert!(z.take_passive().is_empty());
    }

    /// A redirect to an origin that the person has not widened: the visit's own act goes on to it, and the tool's request to it is
    /// recorded and not sent.
    #[test]
    fn a_followed_redirect_is_judged_by_whose_it_is() {
        let mut z = zone_fetch();
        let mut page = paused_at("https://b.test/x").f;
        page.r.asker = Role::Person.into();
        let Ok((h, _)) = z.hop_facts(&mut page) else {
            panic!("the page's own act was stopped at the redirect's target");
        };
        assert!(h.refusal.is_none() && h.answerer == Answerer::Person);

        let mut forced = forced_at("https://b.test/x");
        let Ok((h, _)) = z.hop_facts(&mut forced) else {
            panic!("a forced path's request was not recorded");
        };
        assert!(h.answerer == Answerer::Tool);
        // `start` declines an exchange with a refusal before anything is issued.
        let refusal = h
            .refusal
            .clone()
            .expect("a forced path's request to an origin nobody widened was admitted");
        let mut x = exchange(h.answerer);
        x.act.request.url = h.wire.to_string();
        forced.hop = Some(h);
        z.fetches.insert(FetchId(9), forced);
        z.record_refused(FetchId(9), Leg::Actual, &x, refusal);
        let filed: Vec<&str> = z.refused_since(0).map(|(_, r)| r.url.as_str()).collect();
        assert_eq!(filed, ["https://b.test/x"]);
        assert!(z.sends.is_empty());
    }

    /// Content Security Policy: a redirect ends at an address that an enforced guard does not match, before that is asked for, and one that is
    /// only monitored is noted once. What is told of either is its place alone.
    #[test]
    fn a_guard_judges_where_a_redirect_leads() {
        let own = "https://a.test";
        let guard = |is_enforced, words| (is_enforced, csp::Guard::new(words, own));
        let mut f = paused_at("https://b.test/x").f;
        f.r.guards = [
            guard(false, "'self'"),
            guard(true, "'self' b.test/only"),
            guard(false, "'none'"),
        ]
        .into();
        assert!(!f.is_forbidden());
        assert_eq!(f.violates, [0, 2]);
        f.url_list
            .push(Url::parse("https://c.test/", None).unwrap());
        assert!(f.is_forbidden());
        assert_eq!(f.violates, [0, 2, 1]);
    }

    /// The person's send of a request a solving world was refused goes as the zone composes it from the document it
    /// speaks as, its own request and no preflight before it; the solving world's stays refused.
    #[test]
    fn a_persons_send_leaves_where_a_solving_worlds_request_does_not() {
        let mut z = zone_fetch();
        let mut f = forced_at("https://b.test/x");
        f.r.mode = Mode::Cors;
        f.method = "DELETE".to_owned();
        let Ok((h, preflight)) = z.hop_facts(&mut f) else {
            panic!("a solving world's request was not judged");
        };
        assert!(h.refusal.is_some() && h.answerer == Answerer::Tool);
        assert!(preflight.is_some_and(|x| x.refusal.is_some()));
        f.r.asker = Asker::PersonSend;
        let Ok((h, preflight)) = z.hop_facts(&mut f) else {
            panic!("the person's send was not judged");
        };
        assert!(h.refusal.is_none() && h.answerer == Answerer::Send);
        assert!(preflight.is_none());
    }

    /// What a send shows is what it would send: the origin, the referrer and the cookies are the speaking document's and
    /// the store's, and the names of the cookies stand without their values.
    #[test]
    fn a_send_is_shown_as_it_leaves() {
        let mut z = zone_fetch();
        let at = Url::parse("https://api.app.test/x", None).expect("a URL");
        let store = |z: &mut ZoneFetch, c: &[u8]| {
            let from = Source::Http {
                is_same_site: true,
                is_top_level_navigation: true,
            };
            let place = page_place(&at);
            z.cookies.sets(place.clone(), from, c);
        };
        store(&mut z, b"strict=s1; SameSite=Strict; Secure");
        store(&mut z, b"open=o1; SameSite=None; Secure");
        store(&mut z, b"nameless; SameSite=Lax; Secure");
        let mut r = typed(at.as_str());
        r.destination = Destination::None;
        r.mode = Mode::Cors;
        r.method = "DELETE".to_owned();
        r.asker = Asker::PersonSend;
        let mut sent_by = |url: &str, credentials: Credentials, of: &str| {
            let u = Url::parse(url, None).expect("a URL");
            let mut r = r.clone();
            r.credentials = credentials;
            r.referrer = Some(url.to_owned());
            r.client = Some(DocumentRecord {
                name: "d1".to_owned(),
                place: DocumentPlace::new(url.to_owned(), origin_of_url(&u)),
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
                embedder: embedder_policy::Policy::UnsafeNone,
                is_secure: true,
                prohibits_mixed: true,
                permissions: Arc::default(),
            });
            z.preview(r, site(of)).expect("it would leave")
        };
        let own = sent_by(
            "https://app.test/a",
            Credentials::Include,
            "https://app.test",
        );
        assert_eq!(own.cookies, ["strict", "open", ""]);
        let has = |p: &Preview, n: &str, v: &str| {
            p.headers()
                .iter()
                .any(|(k, x)| k.eq_ignore_ascii_case(n) && x == v)
        };
        assert!(has(&own, "Origin", "https://app.test"));
        assert!(
            own.headers()
                .iter()
                .all(|(n, _)| !n.eq_ignore_ascii_case("cookie"))
        );
        let other = sent_by(
            "https://evil.test/",
            Credentials::Include,
            "https://evil.test",
        );
        assert_eq!(other.cookies, ["open"]);
        assert!(has(&other, "Origin", "https://evil.test"));
        assert!(has(&other, "Sec-Fetch-Site", "cross-site"));
        assert!(
            sent_by("https://app.test/a", Credentials::Omit, "https://app.test")
                .cookies
                .is_empty()
        );
    }

    /// The refusal of a solving world's GET with `provenance` and `doc` as `z`'s policy decides it.
    fn refusal_of_get(z: &ZoneFetch, provenance: Reach, doc: Reach) -> Refusal {
        let f = Facts {
            asker: Role::Solving.into(),
            url: "https://a.test/x",
            destination: Destination::Document,
            provenance,
            doc: DocRecord {
                reach: doc,
                driven: false,
                pinned: false,
            },
            pinned: Pinned::Unpinned,
            actor: Actor::Page,
            driven: Driven::Undriven,
            address: Bytes::Concrete,
            body: Body::None,
            method: "GET",
            credentialed: true,
            headers: None,
        };
        let d = z.policy.decide(&f).unwrap();
        refusal_of(&d, 0, &f).expect("the empty table refuses a forced request")
    }

    fn witness_of(r: &Refusal, n: u64) -> RefusalWitness {
        RefusalWitness {
            fetch: FetchId(n),
            leg: "actual",
            redirect: r.redirect,
            destination: Destination::Document,
            requester: None,
            facts: r.facts.clone(),
            vector: r.vector,
        }
    }

    /// The tool's fetch of a forced path, stopped at a redirect.
    fn forced_at(target: &str) -> Fetch {
        let mut f = paused_at(target).f;
        f.r.provenance = Reach::Forced;
        f.r.driven = Driven::Driven;
        f.r.asker = Role::Solving.into();
        f
    }

    fn exchange(answerer: Answerer) -> Exchange {
        Exchange {
            act: Act {
                request: request(&[]),
                credentialed: true,
            },
            asks_credentials: true,
            answerer,
            refusal: None,
            key: None,
            partition: String::new(),
            hop: 0,
            cookies: Vec::new(),
        }
    }

    fn answer(status: u16) -> Answer {
        Answer {
            status,
            status_text: Vec::new(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// The tool's act that was answered already is answered from that record, in which the visit's answer replaces the tool's and
    /// is never replaced by it.
    #[test]
    fn an_answered_act_is_never_sent_again() {
        let mut z = zone_fetch();
        let (tool, person) = (exchange(Answerer::Tool), exchange(Answerer::Person));
        let served = |z: &ZoneFetch| z.record.reply_for(&tool.act).map(|a| a.status);
        assert_eq!(served(&z), None);
        z.keep_answer(&tool, &answer(201));
        assert_eq!(served(&z), Some(201));
        z.keep_answer(&person, &answer(200));
        z.keep_answer(&tool, &answer(202));
        assert_eq!(served(&z), Some(200));
    }

    /// The tool's act waits behind an identical act of the person's that waits for its moment, and behind no other world's.
    #[test]
    fn the_tool_does_not_overtake_the_persons_act() {
        let mut z = zone_fetch();
        let waits = |answerer| Parked {
            fetch: FetchId(9),
            leg: Leg::Actual,
            x: exchange(answerer),
        };
        let tool = exchange(Answerer::Tool);
        z.early.insert((Instant::now(), 0), waits(Answerer::Tool));
        assert!(!z.identical_ahead(&tool));
        z.early.insert((Instant::now(), 1), waits(Answerer::Person));
        assert!(z.identical_ahead(&tool));
        let mut other = exchange(Answerer::Tool);
        other.act.credentialed = false;
        // A script goes without what its page asks for with it, and has the visit's answer all the same.
        assert!(z.identical_ahead(&other));
        other.asks_credentials = false;
        assert!(!z.identical_ahead(&other));
    }

    /// What a page asked for as it went is given up once it was written: until then it is on its way, at whatever place it waits.
    #[test]
    fn a_fetch_is_unwritten_wherever_it_waits() {
        let mut z = zone_fetch();
        let at = Url::parse("https://a.test/", None).expect("a URL");
        let fetch = || {
            Fetch::new(
                typed("https://a.test/"),
                Some(site("https://a.test")),
                at.clone(),
            )
        };
        let parked = |id| Parked {
            fetch: FetchId(id),
            leg: Leg::Actual,
            x: exchange(Answerer::Person),
        };
        let out = |id| Out {
            fetch: FetchId(id),
            leg: Leg::Actual,
            x: exchange(Answerer::Person),
            cached: None,
        };
        let key = Key::new(
            "https://a.test",
            "https://a.test",
            false,
            false,
            "https://a.test/",
        );
        let outcome = || Outcome::NetworkError { why: String::new() };
        // Each field that has a fetch in it: whoever adds one says here which answer it has.
        #[rustfmt::skip]
        let ZoneFetch {
            fetches, at_workers, early, by_key, behind_send, sends, finished, challenges,
            policy: _, opaque: _, grants: _, cookies: _, isolation: _, strict: _, protected: _, cache: _, preflights: _, cleared: _, record: _, passive: _,
            refused: _, refused_at: _, refused_order: _, refused_revision: _, next: _, worker_streams: _, worker_news: _, writing: _,
            early_next: _, leaves: _, handshakes: _, sockets: _, server_auth: _, asks_person: _, challenged: _,
        } = &mut z;
        fetches.extend((1..=7).map(|id| (FetchId(id), fetch())));
        // The first is with its worker.
        at_workers.push(FetchId(2));
        early.insert((Instant::now(), 0), parked(3));
        by_key.insert(key, vec![parked(4)]);
        behind_send.push(parked(5));
        sends.extend([(60, out(6)), (70, out(7))]);
        finished.push_back((FetchId(8), outcome()));
        challenges.insert(FetchId(9), (fetch(), outcome()));
        let unwritten = (1..=9).filter(|id| z.is_unwritten(|send| send == 70, FetchId(*id)));
        assert_eq!(unwritten.collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6]);
    }

    /// A refused request is kept once per act and refusing value: a repeat is a sighting, a new judgement a
    /// witness, and only the changed request is handed to a reader of the revision before it.
    #[test]
    fn refusals_are_kept_by_identity() {
        let mut z = zone_fetch();
        let act = Act {
            request: request(&[("Accept", "*/*")]),
            credentialed: true,
        };
        let forced = refusal_of_get(&z, Reach::Forced, Reach::Observed);
        let in_forced_doc = refusal_of_get(&z, Reach::Forced, Reach::Forced);
        assert_eq!((forced.signal, forced.value), ("provenance", "forced"));
        assert_eq!(
            (in_forced_doc.signal, in_forced_doc.value),
            ("provenance", "forced")
        );
        assert_ne!(forced.vector, in_forced_doc.vector);
        fn at(act: &Act) -> (String, &str) {
            (act.request.method.clone(), &act.request.url)
        }
        for n in 0..1000 {
            z.file_refusal(
                at(&act),
                (forced.signal, forced.value),
                witness_of(&forced, n),
            );
        }
        let seen = z.refused_revision();
        z.file_refusal(
            at(&act),
            (in_forced_doc.signal, in_forced_doc.value),
            witness_of(&in_forced_doc, 1000),
        );
        let mut other = act.clone();
        other.request.url.push('y');
        z.file_refusal(
            at(&other),
            (forced.signal, forced.value),
            witness_of(&forced, 1001),
        );
        let all: Vec<(u64, u64, usize)> = z
            .refused_since(0)
            .map(|(seq, r)| (seq, r.sightings, r.witnesses.len()))
            .collect();
        assert_eq!(all, [(0, 1001, 2), (1, 1, 1)]);
        let changed: Vec<u64> = z.refused_since(seen).map(|(seq, _)| seq).collect();
        assert_eq!(changed, [0, 1]);
        // From the empty table the grant is every gating value either witness lacks, and it frees both.
        let Grant::Releases { permits, released } =
            z.grant("https://a.test", "provenance", "forced")
        else {
            panic!("a GET's witnesses lack only values a grant may name")
        };
        assert_eq!(
            permits,
            [
                ("destination", "value"),
                ("actor", "page"),
                ("provenance", "forced"),
                ("doc-reach", "observed"),
                ("doc-reach", "forced"),
                ("cookies", "yes"),
                ("header-authority", "none"),
                ("witness", "unpinned"),
                ("bytes", "concrete"),
                ("url-authority", "unknown"),
                ("lineage", "unknown"),
                ("reaches", "another-party"),
                ("method", "GET"),
            ]
        );
        assert_eq!(released, [(0, vec![0, 1]), (1, vec![0])]);
        // The trial left the policy as it was; with the first witness's other values permitted, the grant is
        // what is still missing.
        for (s, v) in permits {
            if s != "provenance" && v != "forced" {
                z.policy.permit("https://a.test", s, v, true);
            }
        }
        assert_eq!(
            z.grant("https://a.test", "provenance", "forced"),
            Grant::Releases {
                permits: vec![("provenance", "forced"), ("doc-reach", "forced")],
                released: vec![(0, vec![0, 1]), (1, vec![0])],
            }
        );
        assert_eq!(
            z.grant("https://b.test", "provenance", "forced"),
            Grant::None("no request is refused there".to_owned())
        );
        z.confirmed(
            "https://a.test",
            &[("provenance", "forced"), ("doc-reach", "forced")],
        );
        assert_eq!(
            z.grant("https://a.test", "provenance", "forced"),
            Grant::None(
                "every value they hold is permitted there now, so they leave when asked again"
                    .to_owned()
            )
        );
    }

    fn request(headers: &[(&str, &str)]) -> Request {
        Request {
            method: "GET".to_owned(),
            url: "https://a.test/x".to_owned(),
            headers: headers
                .iter()
                .map(|(n, v)| Header {
                    name: n.as_bytes().to_vec(),
                    value: v.as_bytes().to_vec(),
                })
                .collect(),
            body: None,
            priority: apiclient_net::RequestPriority::Medium,
            priority_incremental: true,
        }
    }

    #[test]
    fn an_act_is_every_field_and_the_credential_state() {
        let act = |headers: &[(&str, &str)], credentialed: bool| Act {
            request: request(headers),
            credentialed,
        };
        let before = act(&[("Accept", "*/*")], true);
        assert_eq!(before, act(&[("Accept", "*/*")], true));
        // Whether credentials are included is the act's credential state.
        assert_ne!(before, act(&[("Accept", "*/*")], false));
        assert_ne!(before, act(&[("Accept", "text/css")], true));
        let mut other_url = before.clone();
        other_url.request.url.push('y');
        assert_ne!(before, other_url);
        let mut posted = before.clone();
        posted.request.body = Some(b"a".to_vec());
        assert_ne!(before, posted);
    }
}
