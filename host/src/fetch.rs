//! The trusted zone's fetch: one request the engine is owed, or the seed a person named, judged by the egress
//! decision at every hop, sent through the network process with every header the zone computed, and answered
//! with the reply record the engine's delivery reads (engine/host/browser/core/fetch/fetch.c's
//! fetch_reply_new names its fields). Fetch §4.1 Main fetch's response tainting, §4.4 HTTP fetch's CORS check,
//! §4.5 HTTP-redirect fetch, §4.6 HTTP-network-or-cache fetch's credentials, cookies and HTTP cache
//! (host/modules/http_cache), and §4.7 HTTP-network fetch's storing of `Set-Cookie`, over HTTP(S) only.
//!
//! Each act of the observed world (the person's load and the page's unforced run) is fetched, so two identical
//! acts are two fetches as in a browser, the HTTP cache answering where it holds a response. A forced world's
//! request identical to one the observed world had answered is answered from that answer's record and never
//! sent. A replay never reaches the zone: the engine answers a re-executed park from its path's reply trail
//! (solver/engine.c's reply_trail_recorded).
//!
//! Named residual. Not covered: Fetch §4.8 CORS-preflight fetch, §4.3 Scheme fetch for a non-HTTP(S) scheme,
//! §2.10's opaque-response blocking beyond the MIME-type and nosniff checks, a request's cache mode other than
//! "default" (the pending line carries none), and the status message of an HTTP/1.x reply, which net::Reply does
//! not carry (an HTTP/2 reply has none). Next diff: the preflight, which the first swept page that sends a
//! non-safelisted `fetch()` reaches. Their absence shows as this file's dfail! sites in a run's record, as a
//! `fetch(u, {cache: "no-store"})` answered from the HTTP cache, and as `statusText` empty on an HTTP/1.1 reply.

use std::time::{SystemTime, UNIX_EPOCH};

use url::Url;

use apiclient_check::dfail;
use apiclient_net::{Header, NetProcess, Protocol, Reply, Request, SendError};
use apiclient_zone::chrome_request::{Composition, compose};
use apiclient_zone::cors::{cors_check, has_unsafe_request_header, safelisted_method};
use apiclient_zone::egress_policy::{
    Actor, Admission, Body, Bytes, DocRecord, Driven, Facts, Pinned, Reach, Zone, signal_name,
    signal_value_name,
};
use apiclient_zone::request_referrer::{ReferrerPolicy, request_origin_header, request_referrer};
use cookie_jar::{Host, Jar, Retrieval, Source, Uri};
use fetch_metadata::{Mode, Origin};
use http_cache::{Field, HttpCache, Key, Plan};

/// The zone's own record of a document it provisioned: its name, its URL, its origin and how it was reached.
#[derive(Clone, Debug)]
pub struct DocumentRecord {
    pub name: String,
    pub url: String,
    pub origin: Origin,
    pub record: DocRecord,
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
pub struct FetchRequest<'a> {
    pub method: String,
    pub url: String,
    pub destination: &'a str,
    pub mode: Mode,
    /// `omit`, `same-origin` or `include`.
    pub credentials: &'a str,
    /// Fetch §2.2.5: `no-referrer` or a URL.
    pub referrer: &'a str,
    pub referrer_policy: ReferrerPolicy,
    pub page_headers: Vec<(Vec<u8>, Vec<u8>, Bytes)>,
    pub body: Option<Vec<u8>>,
    pub body_class: Body,
    pub provenance: Reach,
    pub pinned: Pinned,
    pub driven: Driven,
    pub address: Bytes,
    pub actor: Actor,
    /// Fetch's unsafe-request flag: set by `fetch()` and XMLHttpRequest, which are the empty destination.
    pub unsafe_request: bool,
    pub client: Option<&'a DocumentRecord>,
}

/// A reply the engine reads: the final response, its URL list, its filtered type and computed MIME type.
pub struct Response {
    pub status: u16,
    pub headers: Vec<Header>,
    pub url_list: Vec<String>,
    pub body: Vec<u8>,
    pub tainting: &'static str,
    pub computed_type: String,
    /// solver/reply_record.h's word for how the zone produced it: `sent`, or `answered-locally` from a record.
    pub how: &'static str,
}

/// How a fetch ended. `Declined` is the zone's own refusal, its token in solver/pending_index.h's
/// PEND_DECLINE_RULES vocabulary; `NetworkError` is Fetch's network error, with whether the request left.
pub enum Outcome {
    Declined(String),
    NetworkError { how: &'static str, why: String },
    Response(Response),
}

/// Isomorphic decode (Infra §4.6 Strings), the text form a header's bytes cross as.
pub fn isomorphic(b: &[u8]) -> String {
    b.iter().map(|&c| char::from(c)).collect()
}

/// Fetch §2.2.2 Headers: get a header — every value of `name` joined by `, `, or None.
fn get(headers: &[Header], name: &str) -> Option<Vec<u8>> {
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

/// Fetch §3.6 determine nosniff: the first value of `X-Content-Type-Options` (get, decode, and split) is
/// `nosniff`, ASCII case-insensitively.
fn nosniff(headers: &[Header]) -> bool {
    get(headers, "X-Content-Type-Options").is_some_and(|v| {
        let first = v.split(|&b| b == b',').next().unwrap_or(&[]);
        first.trim_ascii().eq_ignore_ascii_case(b"nosniff")
    })
}

/// Fetch §2.2.5: a destination is script-like.
fn script_like(destination: &str) -> bool {
    matches!(
        destination,
        "audioworklet" | "paintworklet" | "script" | "serviceworker" | "sharedworker" | "worker"
    )
}

/// The site a cookie's same-site question compares (HTML §7.1.1 Sites, schemeful): the scheme and the host's
/// registrable domain, or the host where it has none.
pub fn site_of_url(u: &Url) -> String {
    let host = u.host_str().unwrap_or("");
    let domain = public_suffix::registrable_domain(host).unwrap_or(host);
    format!("{}://{domain}", u.scheme())
}

pub fn origin_of_url(u: &Url) -> Origin {
    match u.origin() {
        url::Origin::Tuple(scheme, host, port) => Origin::Tuple {
            scheme,
            host: host.to_string(),
            port: (Some(port) != default_port(u.scheme())).then_some(port),
        },
        url::Origin::Opaque(_) => Origin::Opaque(0),
    }
}

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        _ => None,
    }
}

fn now() -> i64 {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the host's clock is after the epoch")
        .as_secs();
    i64::try_from(s).expect("seconds since the epoch fit i64")
}

fn jar_uri(u: &Url) -> Uri<'_> {
    let host = match u.host() {
        Some(url::Host::Domain(d)) => Host::Domain(d),
        _ => Host::Ip(u.host_str().unwrap_or("")),
    };
    Uri {
        host,
        path: u.path(),
        secure: matches!(u.scheme(), "https" | "wss"),
    }
}

/// What one hop is answered with: a reply from the network, the HTTP cache or an observed answer's record.
#[derive(Clone, Debug)]
struct Answer {
    status: u16,
    headers: Vec<Header>,
    body: Vec<u8>,
}

impl Answer {
    fn of(r: http_cache::Response) -> Answer {
        Answer {
            status: r.status,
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
            headers: r.headers.clone(),
            body: r.body.clone(),
        }
    }
}

/// HTTP-network fetch's send of `request` in `partition`, printed as one `@SEND` line, or the outcome its
/// failure answers.
fn send(
    net: &mut NetProcess,
    partition: &str,
    request: &Request,
    hop: usize,
) -> Result<Reply, Outcome> {
    let listed: Vec<String> = request
        .headers
        .iter()
        .map(|h| format!("{}: {}", isomorphic(&h.name), isomorphic(&h.value)))
        .collect();
    eprintln!(
        "[host] @SEND {}",
        serde_json::json!({"method": request.method, "url": request.url, "hop": hop,
                           "weight": request.priority_weight, "headers": listed})
    );
    net.send(partition, request).map_err(|e| match e {
        SendError::Refused(why) => Outcome::NetworkError {
            how: "answered-locally",
            why,
        },
        SendError::Network(why) => Outcome::NetworkError {
            how: "unknown",
            why,
        },
    })
}

/// The host's clock in microseconds since the epoch, the HTTP cache's unit.
fn now_micros() -> i64 {
    let us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the host's clock is after the epoch")
        .as_micros();
    i64::try_from(us).expect("microseconds since the epoch fit i64")
}

/// The zone's state one top-level session holds: the egress table, the cookie store, the HTTP cache and the
/// network partition.
pub struct ZoneFetch {
    pub policy: Zone,
    pub jar: Jar,
    cache: HttpCache,
    /// Every request the observed world made, as composed, with the answer it was given.
    observed: Vec<(Request, Answer)>,
}

impl ZoneFetch {
    pub fn new() -> ZoneFetch {
        let mut policy = Zone::new();
        // A command line widens nothing, so the table this host states is the empty one.
        policy.stated();
        ZoneFetch {
            policy,
            jar: Jar::new(),
            cache: HttpCache::new(),
            observed: Vec::new(),
        }
    }

    /// The [URL, set-cookie-string] pairs (JSON) of what a top-level document at `url` may see of the store
    /// (cookie_jar's document_view), which main.c's qjs_receive_cookies takes.
    ///
    /// Named residual. Not covered: cookies a reply stores after the document was seated, and a document's own
    /// `document.cookie` writes reaching this store. Next diff: the engine's jar replaced by this store, the
    /// engine handed the view at each read and a forced world's writes kept in its delta (cookie_jar.h's
    /// cookie_jar_receive_http_pairs). Its absence shows as a cookie a `fetch()` reply set missing from the
    /// page's `document.cookie`.
    pub fn document_view_pairs(&mut self, url: &str) -> String {
        let u = Url::parse(url).expect("the zone's record holds a parsed URL");
        let view = self.jar.document_view(jar_uri(&u), true, now());
        let pairs: Vec<serde_json::Value> = view
            .iter()
            .map(|c| serde_json::json!([url, isomorphic(c)]))
            .collect();
        serde_json::Value::Array(pairs).to_string()
    }

    /// Fetches `r` in the network partition of the top-level site `top_level` (None while a typed navigation
    /// has not settled one, when each hop's own site is its top-level site).
    pub fn fetch(
        &mut self,
        net: &mut NetProcess,
        r: FetchRequest<'_>,
        top_level: Option<&str>,
    ) -> Outcome {
        let Ok(first) = Url::parse(&r.url) else {
            return Outcome::NetworkError {
                how: "answered-locally",
                why: format!("the request URL {:?} does not parse", r.url),
            };
        };
        if !matches!(first.scheme(), "http" | "https") {
            dfail!(&format!(
                "a request to a `{}:` URL reached the zone, which has no Fetch §4.3 scheme fetch for it; build that \
                 scheme's fetch",
                first.scheme()
            ));
            return Outcome::NetworkError {
                how: "answered-locally",
                why: format!("no scheme fetch for {}:", first.scheme()),
            };
        }
        let navigation = matches!(
            r.destination,
            "document" | "embed" | "frame" | "iframe" | "object"
        );
        let request_origin = r.client.map_or(Origin::Opaque(0), |c| c.origin.clone());
        let doc = r.client.map_or(
            DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
            |c| c.record,
        );
        let mut url_list = vec![first];
        let mut method = r.method.clone();
        let mut body = r.body.clone();
        let mut body_class = r.body_class;
        let mut page: Vec<(Vec<u8>, Vec<u8>, Bytes)> = r.page_headers.clone();
        let mut policy = r.referrer_policy;
        let mut tainting = Tainting::Basic;
        // A response is `sent` once a hop of it left for another party, and `answered-locally` while every hop
        // was answered from the HTTP cache or an observed answer's record.
        let mut how = "answered-locally";
        let site_fn = |h: &str| public_suffix::registrable_domain(h).map(str::to_owned);
        loop {
            let hop = url_list.len() - 1;
            let current = url_list
                .last()
                .expect("a request's URL list is never empty")
                .clone();
            let classes: Vec<Bytes> = page.iter().map(|h| h.2).collect();
            // Fetch §4.1 Main fetch step 12, asked again on every hop as §4.5's recursive main fetch asks it.
            let current_origin = origin_of_url(&current);
            tainting = if (current_origin == request_origin && tainting == Tainting::Basic)
                || matches!(r.mode, Mode::Navigate | Mode::Websocket)
            {
                Tainting::Basic
            } else if r.mode == Mode::SameOrigin {
                return Outcome::NetworkError {
                    how: "answered-locally",
                    why: "a same-origin request to another origin".to_owned(),
                };
            } else if r.mode == Mode::NoCors {
                Tainting::Opaque
            } else {
                let pairs: Vec<(Vec<u8>, Vec<u8>)> =
                    page.iter().map(|h| (h.0.clone(), h.1.clone())).collect();
                if r.unsafe_request
                    && (!safelisted_method(&method) || has_unsafe_request_header(&pairs))
                {
                    dfail!(&format!(
                        "{method} {current} needs a Fetch §4.8 CORS-preflight fetch, which the zone does not build"
                    ));
                    return Outcome::NetworkError {
                        how: "answered-locally",
                        why: "no CORS-preflight fetch".to_owned(),
                    };
                }
                Tainting::Cors
            };
            let include_credentials = r.credentials == "include"
                || (r.credentials == "same-origin" && tainting == Tainting::Basic);
            let decision = match self.policy.decide(&Facts {
                url: current.as_str(),
                destination: r.destination,
                provenance: r.provenance,
                doc,
                pinned: r.pinned,
                actor: r.actor,
                driven: r.driven,
                address: r.address,
                body: body_class,
                method: &method,
                credentialed: include_credentials,
                headers: if classes.is_empty() {
                    None
                } else {
                    Some(&classes)
                },
            }) {
                Ok(d) => d,
                Err(e) => {
                    return Outcome::NetworkError {
                        how: "answered-locally",
                        why: format!("the zone's URL parser refuses {current}: {e}"),
                    };
                }
            };
            let refusal = match decision.admitted {
                Admission::Refused(s) => Some(format!(
                    "blocked-signal{}:{}={}",
                    if hop > 0 { "-redirect" } else { "" },
                    signal_name(s),
                    signal_value_name(s, decision.vector[s as usize])
                )),
                Admission::Default(..) | Admission::Widened(_) => None,
            };
            let url_origins: Vec<Origin> = url_list.iter().map(origin_of_url).collect();
            let md_request = fetch_metadata::Request {
                url_list: &url_origins,
                origin: &request_origin,
                mode: r.mode,
                destination: r.destination,
                user_activation: r.client.is_none(),
                user_initiated: r.client.is_none(),
            };
            let serialized_origin = fetch_metadata::serialize_request_origin(&md_request, &site_fn);
            let origin_header = if r.client.is_none() {
                None
            } else {
                request_origin_header(
                    &serialized_origin,
                    &method,
                    mode_word(r.mode),
                    current.as_str(),
                    policy,
                )
            };
            let referer = match r.client {
                Some(c) if r.referrer != "no-referrer" => {
                    request_referrer(r.referrer, policy, &c.url, current.as_str())
                }
                _ => None,
            };
            let fetch_metadata =
                fetch_metadata::metadata_fields(&md_request, &site_fn).unwrap_or_default();
            // RFC 6265bis-22 §5.2 "Same-site" and "cross-site" Requests: a typed navigation has no initiator;
            // a page's request is same-site when every URL of its chain is same-site with the site it compares
            // against.
            let top_level_navigation = r.destination == "document";
            let same_site = match (r.client, top_level) {
                (None, _) => true,
                (Some(c), t) => {
                    let reference = match t {
                        Some(t) if !top_level_navigation => t.to_owned(),
                        _ => site_of_url(
                            &Url::parse(&c.url).expect("the zone's record holds a parsed URL"),
                        ),
                    };
                    url_list.iter().all(|u| site_of_url(u) == reference)
                }
            };
            let safe_method = matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS" | "TRACE");
            let cookie = include_credentials
                .then(|| {
                    self.jar.cookie_string(
                        jar_uri(&current),
                        Retrieval::Http {
                            same_site,
                            safe_method,
                            top_level_navigation,
                        },
                        now(),
                    )
                })
                .filter(|c| !c.is_empty());
            let page_pairs: Vec<(Vec<u8>, Vec<u8>)> =
                page.iter().map(|h| (h.0.clone(), h.1.clone())).collect();
            let composition = |validators: &[(Vec<u8>, Vec<u8>)]| {
                compose(&Composition {
                    url: current.as_str(),
                    destination: r.destination,
                    navigation,
                    page_headers: &page_pairs,
                    body_length: body.as_ref().map(Vec::len),
                    origin: origin_header.as_deref(),
                    fetch_metadata: &fetch_metadata,
                    referer: referer.as_deref(),
                    cookie: cookie.as_deref(),
                    validators,
                })
            };
            let composed = composition(&[]);
            let mut wire = current.clone();
            wire.set_fragment(None);
            let partition = top_level.map_or_else(|| site_of_url(&current), str::to_owned);
            // The act's identity: its fields as composed, before the HTTP cache adds validators.
            let request = Request {
                method: method.clone(),
                url: wire.to_string(),
                headers: composed
                    .headers
                    .into_iter()
                    .map(|(name, value)| Header { name, value })
                    .collect(),
                body: body.clone(),
                priority_weight: composed.priority_weight,
            };
            let observed = self.policy.observed_world(&decision.vector);
            // A forced world's request identical to one the observed world had answered is served from that
            // answer's record, the newest where the observed world asked it more than once; the observed world's
            // own acts are each fetched, as a browser fetches each.
            let recorded = if observed {
                None
            } else {
                self.observed
                    .iter()
                    .rev()
                    .find(|(key, _)| *key == request)
                    .map(|(_, a)| a.clone())
            };
            let (answer, network) = match (observed, recorded, refusal) {
                (_, Some(a), _) => (a, None),
                (_, None, Some(token)) => return Outcome::Declined(token),
                (true, None, None) => {
                    let fields: Vec<Field> = request
                        .headers
                        .iter()
                        .map(|h| (h.name.clone(), h.value.clone()))
                        .collect();
                    // Fetch §2.7: an opaque origin's partition key is transient, and Chromium keys no cache entry by it.
                    let key = (r.client.is_none() || !matches!(request_origin, Origin::Opaque(_)))
                        .then(|| {
                            let mut u = wire.clone();
                            // HttpUtil::SpecForRequest: no credentials in the key's URL.
                            let _ = u.set_username("");
                            let _ = u.set_password(None);
                            let subframe = matches!(r.destination, "iframe" | "frame");
                            let frame_site = match r.client {
                                Some(c) if !subframe => site_of_url(
                                    &Url::parse(&c.url)
                                        .expect("the zone's record holds a parsed URL"),
                                ),
                                _ => site_of_url(&current),
                            };
                            let cross_site_navigation = top_level_navigation
                                && r.client.is_some_and(|c| {
                                    site_of_url(
                                        &Url::parse(&c.url)
                                            .expect("the zone's record holds a parsed URL"),
                                    ) != site_of_url(&current)
                                });
                            Key::new(
                                &partition,
                                &frame_site,
                                subframe,
                                cross_site_navigation,
                                u.as_str(),
                            )
                        });
                    let answer = match self.cache.plan(key, &method, &fields, now_micros()) {
                        Plan::Stored(stored) => (Answer::of(stored), None),
                        Plan::Send(tx) => {
                            let sent = if tx.validators.is_empty() {
                                request.clone()
                            } else {
                                Request {
                                    headers: composition(&tx.validators)
                                        .headers
                                        .into_iter()
                                        .map(|(name, value)| Header { name, value })
                                        .collect(),
                                    ..request.clone()
                                }
                            };
                            let request_time = now_micros();
                            let reply = match send(net, &partition, &sent, hop) {
                                Ok(reply) => reply,
                                Err(e) => return e,
                            };
                            let response = self.cache.complete(
                                tx,
                                &method,
                                &fields,
                                request_time,
                                now_micros(),
                                http_cache::Response {
                                    status: reply.status,
                                    http_1_1_or_later: reply.protocol != Protocol::Http10,
                                    headers: reply
                                        .headers
                                        .iter()
                                        .map(|h| (h.name.clone(), h.value.clone()))
                                        .collect(),
                                    body: reply.body.clone(),
                                },
                            );
                            (Answer::of(response), Some(reply))
                        }
                    };
                    self.observed.push((request, answer.0.clone()));
                    answer
                }
                // A forced world's send where the person widened its origin, or the attacker site's: the
                // observed world's cache is neither read nor written by it.
                (false, None, None) => match send(net, &partition, &request, hop) {
                    Ok(reply) => (Answer::of_reply(&reply), Some(reply)),
                    Err(e) => return e,
                },
            };
            if network.is_some() {
                how = "sent";
            }
            // Fetch §4.7 HTTP-network fetch: a request that included credentials stores the reply's cookies.
            if let (true, Some(reply)) = (include_credentials, &network) {
                for h in reply
                    .headers
                    .iter()
                    .filter(|h| h.name.eq_ignore_ascii_case(b"set-cookie"))
                {
                    // A cookie §5.6 or §5.7 ignores is the standard's own answer, not a failure.
                    let _ignored = self.jar.receive(
                        jar_uri(&current),
                        &h.value,
                        Source::Http {
                            same_site,
                            top_level_navigation,
                        },
                        now(),
                    );
                }
            }
            let reply = answer;
            // Fetch §4.4 HTTP fetch: a CORS-tainted request's response passes the CORS check, a redirect's too.
            if tainting == Tainting::Cors
                && !cors_check(
                    get(&reply.headers, "Access-Control-Allow-Origin").as_deref(),
                    get(&reply.headers, "Access-Control-Allow-Credentials").as_deref(),
                    r.credentials == "include",
                    &serialized_origin,
                )
            {
                return Outcome::NetworkError {
                    how,
                    why: format!("{current} failed the CORS check"),
                };
            }
            if matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
                let locations: Vec<&Header> = reply
                    .headers
                    .iter()
                    .filter(|h| h.name.eq_ignore_ascii_case(b"location"))
                    .collect();
                if let [only] = locations.as_slice() {
                    // Fetch §2.2.6 Responses' location URL, then §4.5 HTTP-redirect fetch.
                    let Ok(mut next) = current.join(&isomorphic(&only.value)) else {
                        return Outcome::NetworkError {
                            how,
                            why: "a redirect's Location is not a URL".to_owned(),
                        };
                    };
                    if next.fragment().is_none() {
                        next.set_fragment(current.fragment());
                    }
                    if !matches!(next.scheme(), "http" | "https") || url_list.len() > 20 {
                        return Outcome::NetworkError {
                            how,
                            why: format!("a redirect to {next} that HTTP-redirect fetch refuses"),
                        };
                    }
                    let credentials_in_url =
                        !next.username().is_empty() || next.password().is_some();
                    if credentials_in_url
                        && ((r.mode == Mode::Cors
                            && origin_of_url(&next) != origin_of_url(&current))
                            || tainting == Tainting::Cors)
                    {
                        return Outcome::NetworkError {
                            how,
                            why: "a CORS redirect to a URL with credentials".to_owned(),
                        };
                    }
                    if ((reply.status == 301 || reply.status == 302) && method == "POST")
                        || (reply.status == 303 && method != "GET" && method != "HEAD")
                    {
                        method = "GET".to_owned();
                        body = None;
                        body_class = Body::None;
                        page.retain(|h| {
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
                    if origin_of_url(&next) != origin_of_url(&current) {
                        page.retain(|h| !h.0.eq_ignore_ascii_case(b"authorization"));
                    }
                    // Referrer Policy §8.2 Set request's referrer policy on redirect.
                    if let Some(p) = get(&reply.headers, "Referrer-Policy").and_then(|v| {
                        isomorphic(&v)
                            .split(',')
                            .rev()
                            .find_map(|t| ReferrerPolicy::named(t.trim()))
                    }) {
                        policy = p;
                    }
                    url_list.push(next);
                    continue;
                }
                if locations.len() > 1 {
                    return Outcome::NetworkError {
                        how,
                        why: "a redirect with more than one Location".to_owned(),
                    };
                }
            }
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
            let (supplied, apache) = mime_sniff::supplied(&content_types);
            let nosniff = nosniff(&headers);
            // Fetch §2.10 Should response to request be blocked due to its MIME type? and §3.6.1 … due to
            // nosniff?, over the MIME type §3.5 extracts (approximated by the supplied type).
            let essence = supplied.as_ref().map(mime_sniff::MimeType::essence);
            let essence = essence.as_deref();
            let mime_blocked = script_like(r.destination)
                && essence.is_some_and(|e| {
                    e.starts_with("audio/")
                        || e.starts_with("image/")
                        || e.starts_with("video/")
                        || e == "text/csv"
                });
            let nosniff_blocked = nosniff
                && ((script_like(r.destination) && !essence.is_some_and(javascript_essence))
                    || (r.destination == "style" && essence != Some("text/css")));
            if mime_blocked || nosniff_blocked {
                return Outcome::NetworkError {
                    how,
                    why: format!("{current} is blocked by its MIME type {essence:?}"),
                };
            }
            let computed_type =
                mime_sniff::computed(supplied.as_ref(), apache, nosniff, &reply.body);
            return Outcome::Response(Response {
                status: reply.status,
                headers,
                url_list: url_list.iter().map(Url::to_string).collect(),
                body: reply.body,
                tainting: tainting.word(),
                computed_type,
                how,
            });
        }
    }
}

/// MIME Sniffing §4.6: a JavaScript MIME type's essence.
fn javascript_essence(e: &str) -> bool {
    matches!(
        e,
        "application/ecmascript"
            | "application/javascript"
            | "application/x-ecmascript"
            | "application/x-javascript"
            | "text/ecmascript"
            | "text/javascript"
            | "text/javascript1.0"
            | "text/javascript1.1"
            | "text/javascript1.2"
            | "text/javascript1.3"
            | "text/javascript1.4"
            | "text/javascript1.5"
            | "text/jscript"
            | "text/livescript"
            | "text/x-ecmascript"
            | "text/x-javascript"
    )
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

impl Response {
    /// The reply record main.c's qjs_provide parses: `{status, statusText, headers: [[name, value], …], urlList,
    /// computedType, type}`, header bytes crossing as their isomorphic decoding.
    pub fn record_json(&self) -> String {
        let headers: Vec<serde_json::Value> = self
            .headers
            .iter()
            .map(|h| serde_json::json!([isomorphic(&h.name), isomorphic(&h.value)]))
            .collect();
        serde_json::json!({
            "status": self.status,
            "statusText": "",
            "headers": headers,
            "urlList": self.url_list,
            "computedType": self.computed_type,
            "type": self.tainting,
        })
        .to_string()
    }
}
