//! Answering what the engine asks the zone by rendezvous (qjs_host_requests): each `id<TAB>asker<TAB>clock<TAB>op` line is
//! read as untrusted input, judged against the zone's record of its asking document in the asking instance, and
//! answered with qjs_host_reply or refused with qjs_host_decline in the zone's own words. A line the zone
//! refuses is answered at once; one it fetches for is answered when the fetch ends (`answered`), written into
//! the instance before its next step, and the session does not judge it again while it is owed. A cross-agent
//! operation (`windowproxy.*`, `object.*`) is routed by the session to the instance holding its target
//! (session.rs's ask_operation) and never reaches this file.

use std::collections::BTreeMap;
use std::time::Instant;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fetch_metadata::Mode;
use url::Url;

use apiclient_engine::process::{EngineFailure, EngineProcess};
use apiclient_net::{Header, NetProcess};
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{
    Actor, Body, Bytes, Driven, Marks, Pinned, Reach, Role, Stated, marks_contract,
};
use apiclient_zone::pending::{PendingLine, clock_of, forbidden_request_header};
use apiclient_zone::request_referrer::ReferrerPolicy;
use apiclient_zone::xhr_send::XhrSend;

use crate::fetch::{
    FetchId, FetchRequest, Outcome, Paused, UNASKED_REDIRECT, ZoneFetch, isomorphic, origin_of_url,
};
use crate::pay::{reach_word, referrer_of};
use crate::permissions_policy::DeclaredPolicy;
use crate::registry::{InstanceId, Navigable, Registry, Seated, serialized_origin};

/// An answer the zone owes an instance, written before its next step: a rendezvous's reply, answer or refusal
/// (qjs_host_reply, qjs_host_answer, qjs_host_decline), or a pending request's reply or refusal (qjs_provide,
/// qjs_decline).
pub enum Owed {
    HostReply {
        req: u32,
        how: &'static str,
        /// The grants the reply's sends relied on (solver/recipe.h's grants text).
        grants: String,
        reach: &'static [u8],
        meta: String,
        body: Option<Vec<u8>>,
    },
    HostAnswer {
        req: u32,
        answer: String,
    },
    HostDecline {
        req: u32,
        reason: String,
    },
    Provide {
        line: Box<PendingLine>,
        how: &'static str,
        /// The grants the reply's sends relied on (solver/recipe.h's grants text).
        grants: String,
        reach: &'static [u8],
        record: String,
        body: Option<Vec<u8>>,
    },
    Decline {
        line: String,
        reason: String,
    },
}

impl Owed {
    /// Writes the answer into `inst`, whose step is not out. A refusal nobody holds is the asking flow having
    /// gone, which the engine allows.
    pub fn write(self, inst: &mut EngineProcess) -> Result<(), EngineFailure> {
        match self {
            Owed::HostReply {
                req,
                how,
                grants,
                reach,
                meta,
                body,
            } => inst.qjs_host_reply(
                req,
                how.as_bytes(),
                grants.as_bytes(),
                reach,
                meta.as_bytes(),
                body.as_deref(),
            ),
            Owed::HostAnswer { req, answer } => {
                inst.qjs_host_answer(req, answer.as_bytes(), 0, None)
            }
            Owed::HostDecline { req, reason } => {
                inst.qjs_host_decline(req, reason.as_bytes()).map(|_| ())
            }
            Owed::Provide {
                line,
                how,
                grants,
                reach,
                record,
                body,
            } => inst.qjs_provide(
                &crate::pay::identity(&line),
                how.as_bytes(),
                grants.as_bytes(),
                reach,
                record.as_bytes(),
                body.as_deref(),
            ),
            Owed::Decline { line, reason } => inst.qjs_decline(line.as_bytes(), reason.as_bytes()),
        }
    }
}

/// What judging one rendezvous came to: refused at once, or a fetch the zone began, which `answered` turns
/// into the rendezvous's answer.
pub enum Asked {
    Now(Owed),
    Fetching(FetchId, Rendezvous),
}

/// A rendezvous the zone is fetching for: its id, and what its answer is made of.
pub struct Rendezvous {
    req: u32,
    reach: &'static [u8],
    url: String,
    kind: Kind,
}

impl Rendezvous {
    pub fn req(&self) -> u32 {
        self.req
    }

    /// The Document a navigation's fetch is for, by the name the instance gave it.
    pub fn document(&self) -> Option<&str> {
        match &self.kind {
            Kind::Document(d) => Some(d),
            Kind::Xhr => None,
        }
    }
}

enum Kind {
    /// HTML §7.4.5's document fetch for the Document the instance named; its response is held for the instance
    /// that builds that Document.
    Document(String),
    /// XHR §3.5.6 The send() method's fetch.
    Xhr,
}

/// A document response the zone fetched for one instance's §7.4.5 load. Every arm forked after the one send
/// shares its answer and so names its token, and each arm that builds its Document elsewhere (a peer, or
/// §7.1.3.2's swap) is seated from this one record, as the shared send answers each asker; it is kept until the
/// instance ends.
/// Named residual. Not covered: relocating a held response to the host's disk store under RAM pressure, as the
/// cold tail is. Next diff keeps held responses in that store by content digest. Its absence shows as the host's
/// resident size growing with the document loads a long-lived instance made.
pub struct HeldResponse {
    pub instance: InstanceId,
    /// The address the load asked for.
    address: String,
    /// The response URL, the last of its URL list.
    pub url: String,
    /// The reply record's JSON (fetch.rs's record_json).
    pub record: String,
    /// The response's header list, which a provisioning record seats the document with.
    pub headers: Vec<Header>,
    pub body: Vec<u8>,
    pub how: &'static str,
    /// The referrer of the Document it creates (fetch.rs's `Response::referrer`).
    pub referrer: String,
}

/// The responses the zone holds, by token.
#[derive(Default)]
pub struct Held {
    serial: u64,
    responses: BTreeMap<String, HeldResponse>,
    /// The document fetches that stopped at a redirect, by the token its answer states.
    redirects: BTreeMap<String, HeldRedirect>,
}

/// What a token of `redirects` names. It grants the redirect's own state and nothing else: the hop count and the hops
/// before it, which the next request's `Sec-Fetch-Site`, `Origin` and SameSite cookies are computed from. Each request
/// that goes on from it is judged as a new one, under the marks of the path that asks. The arms that share the answer
/// each go on from it, so an arm of the tool's does not use it up, and the page's own act goes on from it once.
///
/// It ends with its instance. The Document it names is no end: one timeline replaces a Document that another still
/// loads, and the zone holds no timeline. It keeps no body.
///
/// Tokens are one session's: a parked path can state one an earlier session minted, which names nothing here, or
/// another load's redirect.
struct HeldRedirect {
    instance: InstanceId,
    /// The Document the load's request named.
    document: String,
    reach: &'static [u8],
    fetch: Paused,
    /// The page's own act has gone on from it.
    followed: bool,
}

impl Held {
    fn hold(&mut self, r: HeldResponse) -> String {
        self.serial += 1;
        let token = format!("h{}", self.serial);
        self.responses.insert(token.clone(), r);
        token
    }

    /// The response `token` names for instance `at`'s load of `address` (asked for, or the response URL); None
    /// when the zone holds no such response for that instance.
    pub fn get(&self, at: InstanceId, token: &str, address: &str) -> Option<&HeldResponse> {
        self.responses
            .get(token)
            .filter(|r| r.instance == at && (r.address == address || r.url == address))
    }

    fn hold_redirect(&mut self, r: HeldRedirect) -> String {
        self.serial += 1;
        let token = format!("r{}", self.serial);
        self.redirects.insert(token.clone(), r);
        token
    }

    /// The fetch that the request `d` of instance `at` goes on with, under the marks `d` states. None where its token
    /// names no redirect of that instance, for that Document and to exactly that address, or where the page's own act
    /// has used it: `d` is then a request of its own and gets nothing from the token. An act of the tool's does not use
    /// it up, since the arms that share one answer each go on from it and the page's own act may be the last.
    /// Named residual. Not covered: following a hop while the page's thread is busy, as Chrome's browser process does,
    /// since the engine asks for each hop on that thread. Next diff builds: the frame-src, form-action and mixed content
    /// checks of a hop in the zone, over the policies the load's first request states. Absence shows as: a redirect chain
    /// whose later requests leave only after the page's long task ends.
    fn follow_redirect(
        &mut self,
        at: InstanceId,
        d: &DocumentFetch<'_>,
        not_before: Instant,
    ) -> Option<(&'static [u8], Paused)> {
        let r = self.redirects.get_mut(d.redirect?).filter(|r| {
            r.instance == at
                && r.document == d.document
                && r.fetch.resumable
                && r.fetch.target == d.url
        })?;
        if d.provenance != Reach::Forced
            && d.driven == Driven::Undriven
            && d.pinned == Pinned::Unpinned
            && std::mem::replace(&mut r.followed, true)
        {
            return None;
        }
        let marks = (d.provenance, d.driven, d.pinned);
        Some((r.reach, r.fetch.asked_by(marks, not_before)))
    }

    /// Instance `at` ended, so no arm of it names its responses again.
    pub fn end(&mut self, at: InstanceId) {
        self.responses.retain(|_, r| r.instance != at);
        self.redirects.retain(|_, r| r.instance != at);
    }
}

/// `document.fetch`'s twelve fields after the verb, address last (core/frame/navigable.c's §7.4 step 14 request).
struct DocumentFetch<'a> {
    /// The name of the Document the navigation creates if its response is the instance's.
    document: &'a str,
    provenance: Reach,
    driven: Driven,
    pinned: Pinned,
    destination: &'a str,
    referrer_policy: ReferrerPolicy,
    /// `no-referrer`, or the engine's statement of its document's referrer source (pay::referrer_of).
    referrer: &'a str,
    /// HTML §7.4.5 step 6: None for a GET, else the POST resource's request content-type and body.
    post: Option<(&'a str, Vec<u8>)>,
    /// The token of the redirect whose target the address is; None for a load's first request.
    redirect: Option<&'a str>,
    url: &'a str,
}

/// Fetch §2.2.5's destinations a navigation request carries (`navigable.c`'s nav_request_destination).
const NAVIGATION_DESTINATIONS: &[&str] = &["document", "iframe", "frame", "embed", "object"];

fn parse_document_fetch(args: &str) -> Result<DocumentFetch<'_>, String> {
    let (document, args) = args
        .split_once('\t')
        .ok_or("no field after the document's name")?;
    if document.is_empty() {
        return Err("no document name".to_owned());
    }
    let f: Vec<&str> = args.splitn(11, '\t').collect();
    if f.len() != 11 {
        return Err(format!(
            "{} fields where the record has twelve",
            f.len() + 1
        ));
    }
    let provenance = match f[0] {
        "observed" => Reach::Observed,
        "derived" => Reach::Derived,
        "forced" => Reach::Forced,
        v => return Err(format!("the provenance `{v}`")),
    };
    let driven = match f[1] {
        "driven" => Driven::Driven,
        "undriven" => Driven::Undriven,
        v => return Err(format!("the drive mark `{v}`")),
    };
    let pinned = match f[2] {
        "pinned" => Pinned::Pinned,
        "unpinned" => Pinned::Unpinned,
        v => return Err(format!("the witness mark `{v}`")),
    };
    if !NAVIGATION_DESTINATIONS.contains(&f[3]) {
        return Err(format!("the destination `{}`", f[3]));
    }
    // An empty policy is Referrer Policy §3's default referrer policy, as Fetch §4.1 Main fetch leaves it.
    let referrer_policy = if f[4].is_empty() {
        ReferrerPolicy::StrictOriginWhenCrossOrigin
    } else {
        ReferrerPolicy::named(f[4]).ok_or_else(|| format!("the referrer policy `{}`", f[4]))?
    };
    let post = match (f[6], f[7], f[8]) {
        ("GET", "", "-") => None,
        ("POST", ctype, b64) if !ctype.is_empty() && b64 != "-" => Some((
            ctype,
            STANDARD
                .decode(b64)
                .map_err(|e| format!("a POST resource's body that is not base64: {e}"))?,
        )),
        (m, c, _) => {
            return Err(format!(
                "the method `{m}` and content-type `{c}`, which are no §7.4.5 step 6 request"
            ));
        }
    };
    if f[5] != "no-referrer" && Url::parse(f[5], None).is_none() {
        return Err(format!("the referrer `{}`", f[5]));
    }
    if f[9].is_empty() {
        return Err("an empty redirect token".to_owned());
    }
    if f[10].is_empty() {
        return Err("no address".to_owned());
    }
    Ok(DocumentFetch {
        document,
        provenance,
        driven,
        pinned,
        destination: f[3],
        referrer_policy,
        post,
        referrer: f[5],
        redirect: Some(f[9]).filter(|t| *t != "-"),
        url: f[10],
    })
}

fn say(req: u32, op: &str, url: &str, verdict: &str, detail: &str) {
    eprintln!(
        "[host] @ANSWERED {}",
        serde_json::json!({"req": req, "op": op, "url": url, "verdict": verdict, "detail": detail})
    );
}

fn decline(req: u32, reason: &str) -> Owed {
    Owed::HostDecline {
        req,
        reason: reason.to_owned(),
    }
}

/// A qjs_host_requests line, `id<TAB>asker<TAB>clock<TAB>op`: its rendezvous id, the asking document, the asking flow's
/// reply clock and what is asked.
#[derive(Clone, Copy)]
pub struct HostRequest<'a> {
    pub req: u32,
    pub asker: &'a str,
    pub clock: u64,
    pub op: &'a str,
}

/// `line` split; an Err is a line outside the engine's grammar.
pub fn split_line(line: &str) -> Result<HostRequest<'_>, EngineFailure> {
    let mut f = line.splitn(4, '\t');
    let (Some(id), Some(asker), Some(clock), Some(op)) =
        (f.next(), f.next(), f.next().and_then(clock_of), f.next())
    else {
        return Err(EngineFailure(format!(
            "a host request line is not `id<TAB>asker<TAB>clock<TAB>op`: {line:?}"
        )));
    };
    let req: u32 = id
        .parse()
        .ok()
        .filter(|&r| r != 0)
        .ok_or_else(|| EngineFailure(format!("a host request names the id `{id}`")))?;
    Ok(HostRequest {
        req,
        asker,
        clock,
        op,
    })
}

/// Rendezvous `req` of instance `at`'s document `asker`, `op` its request, judged, which leaves no sooner than
/// `not_before`; an Err is a record outside the engine's grammar.
pub fn answer(
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    reg: &Registry,
    held: &mut Held,
    at: InstanceId,
    HostRequest { req, asker, op, .. }: HostRequest<'_>,
    not_before: Instant,
) -> Result<Asked, EngineFailure> {
    let verb = op.split('\t').next().unwrap_or(op);
    // A rendezvous speaks as its asking document, which must be one this zone seated in the asking instance or
    // one minted from it.
    let Some(seated) = reg.asker(at, asker) else {
        let token = "blocked-asker:asker-unprovisioned";
        say(req, verb, "", "declined", token);
        return Ok(Asked::Now(decline(req, token)));
    };
    let role = reg.role(at);
    // A rendezvous's marks answer to the role the zone stamps and to its record of the asking document.
    let contract = |provenance, driven, pinned| {
        let m = Marks {
            provenance,
            driven,
            pinned,
        };
        marks_contract(role, Stated::Act, m, &[seated.record.record])
            .map_err(|why| EngineFailure(format!("{why}: {op:?}")))
    };
    if let Some(record) = op.strip_prefix("xhr.send\t") {
        let x = XhrSend::parse(record).map_err(|e| EngineFailure(format!("{e}: {op:?}")))?;
        contract(x.provenance, x.driven, x.pinned)?;
        return answer_xhr_send(net, zone, seated, req, x, role, not_before);
    }
    let Some(args) = op.strip_prefix("document.fetch\t") else {
        apiclient_check::dfail!(&format!(
            "the engine asked the zone `{verb}` by rendezvous, which this host does not answer; build its arm"
        ));
        let token = format!("`{verb}` is an operation this zone does not carry");
        say(req, verb, "", "declined", &token);
        return Ok(Asked::Now(decline(req, &token)));
    };
    let d = parse_document_fetch(args)
        .map_err(|e| EngineFailure(format!("a document.fetch request states {e}: {op:?}")))?;
    contract(d.provenance, d.driven, d.pinned)?;
    // The response is recorded under the name the instance states for the Document it creates, which must be
    // minted below one of its documents and not be one the zone seated.
    let top_level_navigable = match navigation_judged(reg, at, d.document, d.destination) {
        Ok(t) => t,
        Err(token) => {
            say(req, verb, d.url, "declined", token);
            return Ok(Asked::Now(decline(req, token)));
        }
    };
    let doc = &seated.record;
    let reach = reach_word(doc.record.reach);
    // A load going on past a redirect the zone stopped at, whose target the instance's policies admitted.
    if let Some((reach, fetch)) = held.follow_redirect(at, &d, not_before) {
        return Ok(Asked::Fetching(
            zone.resume(net, fetch),
            Rendezvous {
                req,
                reach,
                url: d.url.to_owned(),
                kind: Kind::Document(d.document.to_owned()),
            },
        ));
    }
    // HTML §7.4.2.2 Beginning navigation's request: mode `navigate`, credentials `include`, its referrer the
    // issuing document (Fetch §2.2.5's `client`), its policy the record's. A top-level navigation's partition is
    // the destination's own site, a child navigable's its top-level traversable's.
    let (page_headers, body, body_class, method) = match d.post {
        None => (Vec::new(), None, Body::None, "GET"),
        Some((ctype, bytes)) => (
            vec![(
                b"Content-Type".to_vec(),
                ctype.as_bytes().to_vec(),
                Bytes::Concrete,
            )],
            Some(bytes),
            Body::Concrete,
            "POST",
        ),
    };
    let top_level = (!top_level_navigable).then(|| seated.top_level_site.clone());
    // The attacker's page of a chain opens the next page: the person's own request for it is made again, so its record answers
    // and nothing is sent. What the attack's request has otherwise is stated beside the act (`notAsked`).
    let opened = role == Role::Solving
        && reg.opens(at, d.url)
        && top_level_navigable
        && method == "GET"
        && d.driven == Driven::Driven
        // solver/concolic.h's REFERRER_ATTACKER_POLICY
        && d.referrer_policy == ReferrerPolicy::UnsafeUrl;
    if let Some(person) = opened
        .then(|| zone.navigation(d.url).and_then(|n| n.person.clone()))
        .flatten()
    {
        let id = zone.begin(
            net,
            FetchRequest {
                provenance: d.provenance,
                pinned: d.pinned,
                driven: d.driven,
                actor: Actor::Tool,
                asker: role.into(),
                asks_redirects: true,
                keepalive: false,
                not_before,
                ..person
            },
            None,
        );
        return Ok(Asked::Fetching(
            id,
            Rendezvous {
                req,
                reach,
                url: d.url.to_owned(),
                kind: Kind::Document(d.document.to_owned()),
            },
        ));
    }
    let id = zone.begin(
        net,
        FetchRequest {
            method: method.to_owned(),
            url: d.url.to_owned(),
            destination: d.destination.to_owned(),
            mode: Mode::Navigate,
            credentials: "include".to_owned(),
            referrer: referrer_of(d.referrer, doc),
            referrer_policy: d.referrer_policy,
            page_headers,
            body,
            body_class,
            provenance: d.provenance,
            pinned: d.pinned,
            driven: d.driven,
            address: Bytes::Unstated,
            actor: Actor::Page,
            unsafe_request: false,
            use_cors_preflight: false,
            integrity: String::new(),
            cache_mode: CacheMode::Default,
            not_before,
            client: Some(doc.clone()),
            again: false,
            asker: role.into(),
            asks_redirects: true,
            keepalive: false,
        },
        top_level,
    );
    Ok(Asked::Fetching(
        id,
        Rendezvous {
            req,
            reach,
            url: d.url.to_owned(),
            kind: Kind::Document(d.document.to_owned()),
        },
    ))
}

/// Whether instance `at`'s `document.fetch` naming the incoming Document `document` is a top-level traversable's
/// navigation, or the refusal token. The response is recorded under that name, which must be minted below one of
/// the instance's documents and not be one the zone seated. HTML §7.4.5's request destination is `document`
/// exactly for a top-level traversable's navigation (Fetch §2.2.5), and it keys the cookie partition, so the
/// zone's record of the navigable the superseded document belongs to decides it, never the instance's word.
fn navigation_judged(
    reg: &Registry,
    at: InstanceId,
    document: &str,
    destination: &str,
) -> Result<bool, &'static str> {
    if !reg.mintable(at, document) {
        return Err("blocked-asker:document-not-minted");
    }
    let top_level = matches!(reg.navigable_of(at, document), Some(Navigable::TopLevel(_)));
    if (destination == "document") != top_level {
        return Err("blocked-asker:destination-not-the-navigable's");
    }
    Ok(top_level)
}

/// The answer the fetch for rendezvous `r` of instance `at` ended with.
pub fn answered(
    r: Rendezvous,
    outcome: Outcome,
    reg: &mut Registry,
    held: &mut Held,
    at: InstanceId,
) -> Owed {
    let verb = match r.kind {
        Kind::Document(_) => "document.fetch",
        Kind::Xhr => "xhr.send",
    };
    let (req, reach, url) = (r.req, r.reach, r.url.as_str());
    let response = match outcome {
        Outcome::Declined(token) => {
            say(req, verb, url, "declined", &token);
            return decline(req, &token);
        }
        // A record with no body is the network error, which the engine delivers as §7.4.5's `null` (or XHR
        // §3.5.6's handle errors) and which leaves no response to hold.
        Outcome::NetworkError { how, why, grants } => {
            say(req, verb, url, "network-error", &why);
            let meta =
                serde_json::json!({"status": 0, "statusText": "", "headers": [], "urlList": [url]});
            return Owed::HostReply {
                req,
                how,
                grants,
                reach,
                meta: meta.to_string(),
                body: None,
            };
        }
        Outcome::Response(r) => r,
        Outcome::Redirect(p) => {
            let Kind::Document(document) = r.kind else {
                unreachable!("{UNASKED_REDIRECT}");
            };
            say(req, verb, url, "redirect", &p.target);
            let mut meta: serde_json::Value =
                serde_json::from_str(&p.response.record_json()).expect("record_json writes JSON");
            let (how, grants) = (p.response.how, p.response.grants.clone());
            meta["redirect"] = serde_json::Value::String(p.target.clone());
            meta["count"] = serde_json::json!(p.count);
            let token = held.hold_redirect(HeldRedirect {
                instance: at,
                document,
                reach,
                fetch: *p,
                followed: false,
            });
            meta["token"] = serde_json::Value::String(token);
            return Owed::HostReply {
                req,
                how,
                grants,
                reach,
                meta: meta.to_string(),
                body: Some(Vec::new()),
            };
        }
    };
    say(
        req,
        verb,
        url,
        "response",
        &format!(
            "{} {} {}B {}",
            response.status,
            response.computed_type,
            response.body.len(),
            response.how
        ),
    );
    let Kind::Document(document) = r.kind else {
        return Owed::HostReply {
            req,
            how: response.how,
            reach,
            meta: response.record_json(),
            grants: response.grants,
            body: Some(response.body),
        };
    };
    let grants = response.grants.clone();
    let response = HeldResponse {
        instance: at,
        address: url.to_owned(),
        url: response
            .url_list
            .last()
            .expect("a response's URL list is never empty")
            .clone(),
        record: response.record_json(),
        how: response.how,
        headers: response.headers,
        body: response.body,
        referrer: response.referrer,
    };
    // HTML §7.4.5 determines the Document's origin over the response URL. A response of another origin never
    // reaches the asking instance, which is origin-keyed (navigable.c's child_in_this_agent): it learns the
    // destination's origin and the token of the response the zone holds for the peer that builds it.
    let dest = origin_of_url(
        &Url::parse(&response.url, None)
            .unwrap_or_else(|| panic!("the zone's response URL {:?} is not a URL", response.url)),
    );
    let in_agent = reg.origin(at).is_some_and(|o| *o == dest);
    if in_agent {
        // Permissions Policy §9.1 over the response, recorded under the name of the Document it creates here.
        let headers = response.headers.iter().map(|h| (&h.name[..], &h.value[..]));
        reg.record_minted(
            at,
            &document,
            dest.clone(),
            DeclaredPolicy::from_response(headers, &dest),
        );
    }
    let how = response.how;
    let (record, body) = (response.record.clone(), response.body.clone());
    let referrer = response.referrer.clone();
    let token = held.hold(response);
    if !in_agent {
        // An answer and not a reply: it is no response, so the engine records nothing under the request.
        let answer =
            serde_json::json!({"peer": serialized_origin(&dest), "held": token}).to_string();
        return Owed::HostAnswer { req, answer };
    }
    // The response record with the bytes beside it, `held` naming the zone's copy. Fetch §4.7 stored the
    // response's Set-Cookie fields in the zone's own store, which the engine's jar does not read yet (fetch.rs's
    // document_view_pairs residual), so the list it is handed is empty.
    let mut meta: serde_json::Value =
        serde_json::from_str(&record).expect("record_json writes JSON");
    meta["setCookies"] = serde_json::json!([]);
    meta["referrer"] = serde_json::Value::String(referrer);
    meta["held"] = serde_json::Value::String(token);
    Owed::HostReply {
        req,
        how,
        grants,
        reach,
        meta: meta.to_string(),
        body: Some(body),
    }
}

/// XHR §3.5.6 The send() method's fetch of step 6's request `x`, made from `seated`'s document: the
/// unsafe-request flag set, destination the empty string, its client the asking document, and the zone's reply
/// record answered as a `reply` the engine records under the request (main.c's qjs_host_reply). A network
/// error is a reply whose record has no body, so the page's object runs §3.5.6's handle errors. A synchronous
/// send is the same rendezvous, and only the asking flow waits on its answer (solver/engine.h's
/// engine_host_request).
fn answer_xhr_send(
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    seated: &Seated,
    req: u32,
    x: XhrSend,
    role: Role,
    not_before: Instant,
) -> Result<Asked, EngineFailure> {
    if let Some(h) = x
        .content
        .headers
        .iter()
        .find(|h| forbidden_request_header(&h.0, &h.1))
    {
        return Err(EngineFailure(format!(
            "an xhr.send record carries the forbidden request-header `{}`, which XHR §3.5.2 \
             setRequestHeader() refuses to set",
            isomorphic(&h.0)
        )));
    }
    let doc = &seated.record;
    let reach = reach_word(doc.record.reach);
    // XHR §3.5.1 The open() method parsed the URL against the relevant settings object's API base URL.
    let base = Url::parse(&doc.url, None);
    let url = match base.and_then(|base| Url::parse(&x.url, Some(&base))) {
        Some(u) => u.to_string(),
        None => {
            return Err(EngineFailure(format!(
                "an xhr.send record's URL {:?} does not parse",
                x.url
            )));
        }
    };
    let policy = if x.referrer_policy.is_empty() {
        ReferrerPolicy::StrictOriginWhenCrossOrigin
    } else {
        ReferrerPolicy::named(&x.referrer_policy)
            .expect("XhrSend::parse admits only referrer policies")
    };
    let referrer = referrer_of(&x.referrer, doc);
    let id = zone.begin(
        net,
        FetchRequest {
            method: x.method.clone(),
            url: url.clone(),
            destination: String::new(),
            mode: Mode::Cors,
            credentials: x.credentials.to_owned(),
            referrer,
            referrer_policy: policy,
            page_headers: x.content.headers,
            body: x.content.body,
            body_class: x.content.body_class,
            provenance: x.provenance,
            pinned: x.pinned,
            driven: x.driven,
            address: x.address,
            actor: Actor::Page,
            unsafe_request: true,
            use_cors_preflight: x.use_cors_preflight,
            integrity: String::new(),
            cache_mode: CacheMode::Default,
            not_before,
            client: Some(doc.clone()),
            again: false,
            asker: role.into(),
            asks_redirects: false,
            keepalive: false,
        },
        Some(seated.top_level_site.clone()),
    );
    Ok(Asked::Fetching(
        id,
        Rendezvous {
            req,
            reach,
            url,
            kind: Kind::Xhr,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_fetch_grammar() {
        let d = parse_document_fetch(
            "d1.1-0123456789abcdef\tderived\tdriven\tunpinned\tdocument\tunsafe-url\thttps://a.test/p\tGET\t\t-\t-\thttps://a.test/",
        )
        .unwrap();
        assert_eq!(d.document, "d1.1-0123456789abcdef");
        assert_eq!(d.url, "https://a.test/");
        assert!(d.post.is_none());
        let p = parse_document_fetch(
            "d\tobserved\tundriven\tpinned\tiframe\t\thttps://a.test/p\tPOST\ttext/plain\tYQ==\tr7\thttps://a.test/x\ty",
        )
        .unwrap();
        assert_eq!(p.post.unwrap().1, b"a");
        assert_eq!(p.url, "https://a.test/x\ty");
        assert_eq!((d.redirect, p.redirect), (None, Some("r7")));
        assert!(
            parse_document_fetch(
                "d\tderived\tdriven\tunpinned\tdocument\t\thttps://a.test/p\tGET\t\t-\t-"
            )
            .is_err()
        );
        // The pre-name grammar: its provenance read as the name leaves eleven fields.
        assert!(
            parse_document_fetch(
                "derived\tdriven\tunpinned\tdocument\t\thttps://a.test/p\tGET\t\t-\t-\thttps://a.test/"
            )
            .is_err()
        );
        assert!(
            parse_document_fetch(
                "d\tderived\tdriven\tunpinned\tscript\t\thttps://a.test/p\tGET\t\t-\t-\thttps://a.test/"
            )
            .is_err()
        );
        assert!(
            parse_document_fetch(
                "d\tderived\tdriven\tunpinned\tdocument\t\thttps://a.test/p\tGET\tx\t-\t-\thttps://a.test/"
            )
            .is_err()
        );
    }

    /// A redirect's token gives its fetch to the instance, the Document and the exact address it was answered with, to
    /// the page's own act once, and to nothing else.
    #[test]
    fn a_redirect_token_names_one_continuation() {
        let to = "https://b.test/x";
        let (at, other) = (InstanceId(1), InstanceId(2));
        let hold = |held: &mut Held| {
            held.hold_redirect(HeldRedirect {
                instance: at,
                document: "d".to_owned(),
                reach: b"observed",
                fetch: crate::fetch::tests::paused_at(to),
                followed: false,
            })
        };
        let mut held = Held::default();
        let token = hold(&mut held);
        let line = |doc: &str, marks: &str, token: &str, url: &str| {
            format!("{doc}\t{marks}\tiframe\t\thttps://a.test/p\tGET\t\t-\t{token}\t{url}")
        };
        let mut follows = |at, l: String| {
            held.follow_redirect(at, &parse_document_fetch(&l).unwrap(), Instant::now())
                .is_some()
        };
        let (page, tool) = ("derived\tundriven\tunpinned", "forced\tdriven\tpinned");
        assert!(!follows(other, line("d", page, &token, to)));
        assert!(!follows(at, line("e", page, &token, to)));
        assert!(!follows(at, line("d", page, &token, "https://b.test/y")));
        assert!(!follows(at, line("d", page, "r99", to)));
        assert!(!follows(at, line("d", page, "-", to)));
        assert!(follows(at, line("d", tool, &token, to)));
        assert!(follows(at, line("d", page, &token, to)));
        assert!(!follows(at, line("d", page, &token, to)));
        let token = hold(&mut held);
        held.end(at);
        let l = line("d", page, &token, to);
        assert!(
            held.follow_redirect(at, &parse_document_fetch(&l).unwrap(), Instant::now())
                .is_none()
        );
    }

    /// An instance stating destination `document` for a navigation of a child navigable it holds, to be sent
    /// first-party cookies, is refused, as is a child destination for its top-level traversable's navigation.
    #[test]
    fn dishonest_destination() {
        use crate::pay::observed_record;
        use crate::permissions_policy::{DeclaredPolicy, InheritedPolicy};
        use crate::registry::Navigable;
        use apiclient_zone::egress_policy::Role;
        let u = Url::parse("https://a.test/", None).unwrap();
        let mut r = Registry::new();
        let g = r.new_group(Role::Solving);
        let k = r.agent_cluster_key(g, &u, true);
        let at = InstanceId(1);
        r.add_instance(at, g, k, crate::fetch::origin_of_url(&u));
        let seat = |r: &mut Registry, name: &str, navigable| {
            r.seat(
                at,
                Seated {
                    record: observed_record(name, "https://a.test/").unwrap(),
                    top_level_site: "https://a.test".to_owned(),
                    sandbox: 0,
                    navigable,
                    declared: DeclaredPolicy::default(),
                },
            )
        };
        seat(&mut r, "d1", Navigable::TopLevel(None));
        let frame = "d1.1-0123456789abcdef";
        seat(
            &mut r,
            frame,
            Navigable::Child {
                container: "d1".to_owned(),
                inherited: InheritedPolicy::TOP_LEVEL,
            },
        );
        let in_frame = format!("{frame}.1-0123456789abcdef");
        let deeper = format!("{in_frame}.2-0123456789abcdef");
        let in_top = "d1.2-0123456789abcdef";
        assert_eq!(navigation_judged(&r, at, &in_frame, "iframe"), Ok(false));
        assert_eq!(navigation_judged(&r, at, &deeper, "iframe"), Ok(false));
        assert_eq!(navigation_judged(&r, at, in_top, "document"), Ok(true));
        let refused = Err("blocked-asker:destination-not-the-navigable's");
        assert_eq!(navigation_judged(&r, at, &in_frame, "document"), refused);
        assert_eq!(navigation_judged(&r, at, &deeper, "document"), refused);
        assert_eq!(navigation_judged(&r, at, in_top, "iframe"), refused);
        assert_eq!(
            navigation_judged(&r, at, frame, "iframe"),
            Err("blocked-asker:document-not-minted")
        );
    }

    #[test]
    fn held_responses() {
        let mut h = Held::default();
        let r = |i| HeldResponse {
            instance: InstanceId(i),
            address: "https://a.test/".to_owned(),
            url: "https://b.test/".to_owned(),
            record: "{}".to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
            how: "unknown",
            referrer: String::new(),
        };
        let t = h.hold(r(1));
        assert!(h.get(InstanceId(2), &t, "https://a.test/").is_none());
        assert!(h.get(InstanceId(1), &t, "https://c.test/").is_none());
        // Each arm that names the token is answered from the one record.
        assert!(h.get(InstanceId(1), &t, "https://b.test/").is_some());
        assert!(h.get(InstanceId(1), &t, "https://a.test/").is_some());
        let u = h.hold(r(2));
        h.end(InstanceId(1));
        assert!(h.get(InstanceId(1), &t, "https://a.test/").is_none());
        assert!(h.get(InstanceId(2), &u, "https://a.test/").is_some());
    }
}
