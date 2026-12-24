//! Paying what the engine is owed: each `qjs_pending` line is read as untrusted input, judged against the zone's
//! record of its asking documents, fetched through the zone (fetch.rs) and answered with `qjs_provide` when the
//! fetch ends (`paid`), or refused with `qjs_decline` in the zone's own words. Every fired request is printed to
//! stderr as one `@SEND` JSON line (fetch.rs writes them) and every answer as one `@PAID` line, so a run states
//! its own egress.

use std::time::Instant;

use url::Url;

use apiclient_engine::abi::RequestIdentity;
use apiclient_engine::process::{EngineFailure, EngineProcess, engine_text};
use apiclient_net::NetProcess;
use apiclient_zone::chrome_request::CacheMode;
use apiclient_zone::egress_policy::{
    Actor, Bytes, DocRecord, Driven, Marks, Pinned, Reach, Role, Stated, marks_contract,
};
use apiclient_zone::pending::{Content, PendingLine, forbidden_request_header};
use apiclient_zone::request_referrer::ReferrerPolicy;
use apiclient_zone::state_chain::Proposal;
use fetch_metadata::Mode;

use crate::fetch::{
    DocumentRecord, FetchId, FetchRequest, Outcome, UNASKED_REDIRECT, ZoneFetch, isomorphic,
};
use crate::navigation_controller::Source;
use crate::poc_page::ATTACKER_SITE;
use crate::random_key::PageSecret;
use crate::registry::{InstanceId, Registry};
use crate::requests::Owed;

/// The identity fields of `p`, which qjs_request and qjs_provide take.
pub fn identity(p: &PendingLine) -> RequestIdentity<'_> {
    RequestIdentity {
        method: p.method.as_bytes(),
        mode: p.mode.as_bytes(),
        referrer_policy: p.referrer_policy.as_bytes(),
        referrer: p.referrer.as_bytes(),
        headers: p.headers_key.as_bytes(),
        body: p.body_key.as_bytes(),
        occurrence: p.occurrence.as_bytes(),
        url: p.url.as_bytes(),
    }
}

/// The zone's record of a document a person named at `url`: observed, neither driven nor pinned.
pub fn observed_record(name: &str, url: &str) -> Result<DocumentRecord, String> {
    let u = Url::parse(url, None).ok_or_else(|| format!("{url:?} is no address"))?;
    Ok(DocumentRecord {
        name: name.to_owned(),
        url: u.to_string(),
        origin: crate::fetch::origin_of_url(&u),
        record: DocRecord {
            reach: Reach::Observed,
            driven: false,
            pinned: false,
        },
    })
}

/// A top-level document a load ended with (the seed's, or a route's): its record, the response's status,
/// computed MIME type, header list and header block (`name: value` lines) and its bytes.
pub struct SeedDocument {
    pub url: String,
    pub status: u16,
    pub computed_type: String,
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub header_block: Vec<u8>,
    pub body: Vec<u8>,
    pub record: DocumentRecord,
    /// The document's referrer (HTML §7.5.1), where a document led to it.
    pub referrer: Option<String>,
    /// The session history entry it stands at, as the person's traversable has it.
    pub history: Option<String>,
    /// It was asked for as an attack opens its address (`outside_request`).
    pub outside: bool,
    /// The run of a chain across pages it is loaded for (apiclient_zone::state_chain).
    pub chain: Option<Proposal>,
    /// What every random value of the page is drawn from, one for each load.
    pub secret: PageSecret,
}

/// The root document's name, `d1`, the first of the session's document names: the solving instance's.
pub const ROOT_NAME: &str = "d1";
/// The person's own instance's root document's name. Every document name derives from its creator's
/// (document_name.rs's name_parent), so the person's world and its re-execution never share a name.
pub const PERSON_ROOT_NAME: &str = "p1";

/// The navigation to the address a person typed, reloaded or traversed to, under `cache_mode` (a reload's): a GET
/// whose destination is `document`, mode `navigate`, credentials `include`, from the initiator and with the referrer of
/// its history entry's `source`, which has neither for an address they typed; the egress decision's tool arm admits it.
pub fn seed_request(seed: &str, cache_mode: CacheMode, source: Source) -> FetchRequest {
    FetchRequest {
        method: "GET".to_owned(),
        url: seed.to_owned(),
        destination: "document".to_owned(),
        mode: Mode::Navigate,
        credentials: "include".to_owned(),
        // Referrer Policy left this one when it was first sent, so it goes as it is.
        referrer: match source.referrer {
            r if r.is_empty() => "no-referrer".to_owned(),
            r => r,
        },
        referrer_policy: ReferrerPolicy::UnsafeUrl,
        page_headers: Vec::new(),
        body: None,
        body_class: apiclient_zone::egress_policy::Body::None,
        provenance: Reach::Observed,
        pinned: Pinned::Unpinned,
        driven: Driven::Unstated,
        address: Bytes::Concrete,
        actor: Actor::Tool,
        unsafe_request: false,
        use_cors_preflight: false,
        integrity: String::new(),
        cache_mode,
        not_before: Instant::now(),
        again: source.initiator.is_some(),
        client: source.initiator,
        asker: Role::Person.into(),
        asks_redirects: false,
        keepalive: false,
    }
}

/// The attacker's page, as the client of the requests it makes.
const ATTACKER_PAGE: &str = "attacker page";

/// The request the attacker's page makes for `address`, opening it (`document`) or framing it (`iframe`), without a
/// referrer: cross-site, so no `SameSite=Strict` cookie goes with it. The tool's act.
pub fn outside_request(address: &str, destination: &str) -> FetchRequest {
    let page = Url::parse(&format!("https://{ATTACKER_SITE}/"), None)
        .expect("the attacker's page is a URL");
    FetchRequest {
        destination: destination.to_owned(),
        client: Some(DocumentRecord {
            name: ATTACKER_PAGE.to_owned(),
            url: page.to_string(),
            origin: crate::fetch::origin_of_url(&page),
            record: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
        }),
        provenance: Reach::Derived,
        driven: Driven::Driven,
        asker: Role::Solving.into(),
        ..seed_request(address, CacheMode::Default, Source::default())
    }
}

/// Whether `r` is the attacker's page's own (`outside_request`).
pub fn from_outside(r: &FetchRequest) -> bool {
    r.client.as_ref().is_some_and(|c| c.name == ATTACKER_PAGE)
}

/// What the server showed of how it tells a load from an attack's own open, as solver/attack.h's attack_set_seen takes it:
/// one `name<TAB>sent<TAB>opened<TAB>framed` line for each header, a field not sent empty.
pub fn seen_text(outside: &[crate::fetch::OutsideHeader]) -> String {
    let field = |v: &Option<String>| v.as_deref().unwrap_or_default().replace(['\t', '\n'], " ");
    outside
        .iter()
        .map(|h| {
            let (sent, opened, framed) = (field(&h.sent), field(&h.opened), field(&h.framed));
            format!("{}\t{sent}\t{opened}\t{framed}\n", h.name)
        })
        .collect()
}

/// The seed's document, from the outcome of its navigation (`seed_request`), which a document `led` to or the person
/// alone; Err says why there is none.
pub fn seed_document(seed: &str, led: bool, outcome: Outcome) -> Result<SeedDocument, String> {
    let observed = DocRecord {
        reach: Reach::Observed,
        driven: false,
        pinned: false,
    };
    let mut doc = loaded_document(seed, ROOT_NAME, observed, outcome)?;
    if !led {
        doc.referrer = None;
    }
    eprintln!(
        "[host] @SEED {}",
        serde_json::json!({"seed": seed, "url": doc.url, "status": doc.status, "computedType": doc.computed_type,
                           "bytes": doc.body.len()})
    );
    Ok(doc)
}

/// The top-level document named `name` that a load of `address` ended with, its zone record `record` at the
/// response URL; Err says why there is none.
pub fn loaded_document(
    address: &str,
    name: &str,
    record: DocRecord,
    outcome: Outcome,
) -> Result<SeedDocument, String> {
    let r = match outcome {
        Outcome::Response(r) => r,
        Outcome::Declined(why) => return Err(format!("the zone refused {address}: {why}")),
        Outcome::NetworkError { why, .. } => {
            return Err(format!("{address} is a network error: {why}"));
        }
        Outcome::Redirect(_) => unreachable!("{UNASKED_REDIRECT}"),
    };
    let url = r
        .url_list
        .last()
        .expect("a response's URL list is never empty")
        .clone();
    let header_block = crate::fetch::header_block(&r.headers);
    let mut doc_record = observed_record(name, &url)?;
    doc_record.record = record;
    Ok(SeedDocument {
        url,
        headers: r
            .headers
            .iter()
            .map(|h| (h.name.clone(), h.value.clone()))
            .collect(),
        header_block,
        status: r.status,
        computed_type: r.computed_type,
        body: r.body,
        referrer: Some(r.referrer),
        history: None,
        record: doc_record,
        outside: false,
        chain: None,
        secret: PageSecret::draw(),
    })
}

/// The referrer a request from `doc` is sent with, where `stated` is the untrusted engine's statement. Fetch
/// §5.4 Request class makes a referrer that is not same-origin with the document `client`, so the zone's own
/// record of the document is the source then.
pub fn referrer_of(stated: &str, doc: &DocumentRecord) -> String {
    if stated == "no-referrer"
        || Url::parse(stated, None).is_some_and(|u| crate::fetch::origin_of_url(&u) == doc.origin)
    {
        stated.to_owned()
    } else {
        doc.url.clone()
    }
}

fn mode_of(word: &str) -> Option<Mode> {
    Some(match word {
        "same-origin" => Mode::SameOrigin,
        "no-cors" => Mode::NoCors,
        "cors" => Mode::Cors,
        "navigate" => Mode::Navigate,
        "websocket" => Mode::Websocket,
        _ => return None,
    })
}

pub fn reach_word(r: Reach) -> &'static [u8] {
    match r {
        Reach::Observed => b"observed",
        Reach::Derived => b"derived",
        Reach::Forced => b"forced",
    }
}

/// What judging one `qjs_pending` line came to: answered at once, or a fetch the zone began, which `paid` turns
/// into the line's answer.
pub enum Paying {
    Now(Owed),
    Fetching(FetchId, Payment),
}

/// A pending line the zone is fetching for, and the grade its answer carries.
pub struct Payment {
    line: Box<PendingLine>,
    reach: &'static [u8],
}

impl Payment {
    /// Whether the send may outlive the documents that asked for it (Fetch §2.4 Fetch groups).
    pub fn keepalive(&self) -> bool {
        self.line.keepalive
    }
}

fn say(p: &PendingLine, verdict: &str, detail: &str) {
    eprintln!(
        "[host] @PAID {}",
        serde_json::json!({"method": p.method, "url": p.url, "destination": p.destination,
                           "provenance": String::from_utf8_lossy(reach_word(p.provenance)),
                           "verdict": verdict, "detail": detail})
    );
}

/// One `qjs_pending` line of instance `at`, parsed, judged and fetched for; it leaves no sooner than `not_before`. An answer the engine is owed is
/// always given (a reply, a network error or a refusal); an Err is a statement outside the engine's grammar,
/// which ends the session.
pub fn pay_line(
    inst: &mut EngineProcess,
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    reg: &Registry,
    at: InstanceId,
    not_before: Instant,
    p: PendingLine,
) -> Result<Paying, EngineFailure> {
    let line = p.line.clone();
    let content = if p.has_content() {
        let json = inst.qjs_request(&identity(&p))?;
        let json = engine_text(&json, &format!("the content of the request {line:?}"))?;
        Content::parse(json, &p).map_err(|e| EngineFailure(format!("{e}: {line:?}")))?
    } else {
        Content::NONE
    };
    if let Some(h) = content
        .headers
        .iter()
        .find(|h| forbidden_request_header(&h.0, &h.1))
    {
        return Err(EngineFailure(format!(
            "a request carries the forbidden request-header `{}`, which only the user agent sets: {line:?}",
            isomorphic(&h.0)
        )));
    }
    // A request speaks as its asking documents: every one must be a document this zone seated in the asking
    // instance or one minted from it, and their records meet.
    let Some(doc) = p
        .askers
        .iter()
        .map(|a| reg.asker(at, a))
        .collect::<Option<Vec<_>>>()
    else {
        let token = "blocked-asker:asker-unprovisioned";
        say(&p, "declined", token);
        return Ok(Paying::Now(Owed::Decline {
            line,
            reason: token.to_owned(),
        }));
    };
    // The line's marks fold over its askers (engine.c's engine_pending_fetches), so they answer to the zone's
    // records of every one of them and to the role the zone stamps on the instance.
    let role = reg.role(at);
    let records: Vec<DocRecord> = doc.iter().map(|s| s.record.record).collect();
    let marks = Marks {
        provenance: p.provenance,
        driven: p.driven,
        pinned: p.pinned,
    };
    marks_contract(role, Stated::Act, marks, &records)
        .map_err(|why| EngineFailure(format!("{why}: {line:?}")))?;
    let seated = doc[0];
    let doc = &seated.record;
    // An empty policy left after Fetch §4.1 Main fetch gave the request its policy container's is Referrer
    // Policy §3's default referrer policy.
    let policy = if p.referrer_policy.is_empty() {
        ReferrerPolicy::StrictOriginWhenCrossOrigin
    } else {
        ReferrerPolicy::named(&p.referrer_policy)
            .expect("PendingLine::parse admits only referrer policies")
    };
    let referrer = referrer_of(&p.referrer, doc);
    let reach = reach_word(doc.record.reach);
    let Some(mode) = mode_of(&p.mode) else {
        apiclient_check::dfail!(&format!(
            "a `{}` request reached the zone, which builds no such fetch",
            p.mode
        ));
        say(&p, "network-error", "unbuilt mode");
        return Ok(Paying::Now(Owed::Provide {
            line: Box::new(p),
            how: "answered-locally",
            grants: String::new(),
            reach,
            record: "null".to_owned(),
            body: None,
        }));
    };
    let id = zone.begin(
        net,
        FetchRequest {
            method: p.method.clone(),
            url: p.url.clone(),
            destination: p.destination.clone(),
            mode,
            credentials: p.credentials.clone(),
            referrer,
            referrer_policy: policy,
            page_headers: content.headers.clone(),
            body: content.body.clone(),
            body_class: content.body_class,
            provenance: p.provenance,
            pinned: p.pinned,
            driven: p.driven,
            address: p.address,
            actor: Actor::Page,
            unsafe_request: p.destination.is_empty() && mode != Mode::Websocket,
            use_cors_preflight: false,
            integrity: content.integrity.clone(),
            cache_mode: CacheMode::Default,
            not_before,
            client: Some(doc.clone()),
            again: false,
            asker: role.into(),
            asks_redirects: false,
            keepalive: p.keepalive,
        },
        Some(seated.top_level_site.clone()),
    );
    Ok(Paying::Fetching(
        id,
        Payment {
            line: Box::new(p),
            reach,
        },
    ))
}

/// The answer the fetch for the pending line `m` ended with.
pub fn paid(m: Payment, outcome: Outcome) -> Owed {
    let Payment { line: p, reach } = m;
    match outcome {
        Outcome::Declined(token) => {
            say(&p, "declined", &token);
            Owed::Decline {
                line: p.line,
                reason: token,
            }
        }
        Outcome::NetworkError { how, why, grants } => {
            say(&p, "network-error", &why);
            Owed::Provide {
                line: p,
                how,
                grants,
                reach,
                record: "null".to_owned(),
                body: None,
            }
        }
        Outcome::Redirect(_) => unreachable!("{UNASKED_REDIRECT}"),
        Outcome::Response(r) => {
            say(
                &p,
                "response",
                &format!(
                    "{} {} {}B {}",
                    r.status,
                    r.computed_type,
                    r.body.len(),
                    r.how
                ),
            );
            Owed::Provide {
                line: p,
                how: r.how,
                reach,
                record: r.record_json(),
                grants: r.grants,
                body: Some(r.body),
            }
        }
    }
}
