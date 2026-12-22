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

use crate::fetch::{FetchId, FetchRequest, Outcome, ZoneFetch, isomorphic, origin_of_url};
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
}

/// The responses the zone holds, by token.
#[derive(Default)]
pub struct Held {
    serial: u64,
    responses: BTreeMap<String, HeldResponse>,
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

    /// Instance `at` ended, so no arm of it names its responses again.
    pub fn end(&mut self, at: InstanceId) {
        self.responses.retain(|_, r| r.instance != at);
    }
}

/// `document.fetch`'s ten fields after the verb, address last (core/frame/navigable.c's §7.4 step 14 request).
struct DocumentFetch<'a> {
    /// The name of the Document the navigation creates if its response is the instance's.
    document: &'a str,
    provenance: Reach,
    driven: Driven,
    pinned: Pinned,
    destination: &'a str,
    referrer_policy: ReferrerPolicy,
    /// HTML §7.4.5 step 6: None for a GET, else the POST resource's request content-type and body.
    post: Option<(&'a str, Vec<u8>)>,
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
    let f: Vec<&str> = args.splitn(9, '\t').collect();
    if f.len() != 9 {
        return Err(format!("{} fields where the record has ten", f.len() + 1));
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
    let post = match (f[5], f[6], f[7]) {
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
    if f[8].is_empty() {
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
        url: f[8],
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
    let id = zone.begin(
        net,
        FetchRequest {
            method: method.to_owned(),
            url: d.url.to_owned(),
            destination: d.destination.to_owned(),
            mode: Mode::Navigate,
            credentials: "include".to_owned(),
            referrer: doc.url.clone(),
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
            cache_mode: CacheMode::Default,
            not_before,
            client: Some(doc.clone()),
            role,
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
    };
    // HTML §7.4.5 determines the Document's origin over the response URL. A response of another origin never
    // reaches the asking instance, which is origin-keyed (navigable.c's child_in_this_agent): it learns the
    // destination's origin and the token of the response the zone holds for the peer that builds it.
    let dest = origin_of_url(&Url::parse(&response.url).unwrap_or_else(|e| {
        panic!(
            "the zone's response URL {:?} is not a URL: {e}",
            response.url
        )
    }));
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
    let url = match Url::parse(&doc.url).and_then(|base| base.join(&x.url)) {
        Ok(u) => u.to_string(),
        Err(e) => {
            return Err(EngineFailure(format!(
                "an xhr.send record's URL {:?} does not parse: {e}",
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
            cache_mode: CacheMode::Default,
            not_before,
            client: Some(doc.clone()),
            role,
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
            "d1.1-0123456789abcdef\tderived\tdriven\tunpinned\tdocument\tunsafe-url\tGET\t\t-\thttps://a.test/",
        )
        .unwrap();
        assert_eq!(d.document, "d1.1-0123456789abcdef");
        assert_eq!(d.url, "https://a.test/");
        assert!(d.post.is_none());
        let p = parse_document_fetch(
            "d\tobserved\tundriven\tpinned\tiframe\t\tPOST\ttext/plain\tYQ==\thttps://a.test/x\ty",
        )
        .unwrap();
        assert_eq!(p.post.unwrap().1, b"a");
        assert_eq!(p.url, "https://a.test/x\ty");
        assert!(
            parse_document_fetch("d\tderived\tdriven\tunpinned\tdocument\t\tGET\t\t-").is_err()
        );
        // The pre-name grammar: its provenance read as the name leaves nine fields.
        assert!(
            parse_document_fetch(
                "derived\tdriven\tunpinned\tdocument\t\tGET\t\t-\thttps://a.test/"
            )
            .is_err()
        );
        assert!(
            parse_document_fetch(
                "d\tderived\tdriven\tunpinned\tscript\t\tGET\t\t-\thttps://a.test/"
            )
            .is_err()
        );
        assert!(
            parse_document_fetch(
                "d\tderived\tdriven\tunpinned\tdocument\t\tGET\tx\t-\thttps://a.test/"
            )
            .is_err()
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
        let u = Url::parse("https://a.test/").unwrap();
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
