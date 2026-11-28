//! Paying what the engine is owed: each `qjs_pending` line is read as untrusted input, judged against the zone's
//! record of its asking documents, fetched through the zone (fetch.rs) and answered with `qjs_provide`, or refused
//! with `qjs_decline` in the zone's own words. Every fired request is printed to stderr as one `@SEND` JSON line
//! (fetch.rs writes them) and every answer as one `@PAID` line, so a run states its own egress.

use url::Url;

use apiclient_engine::abi::RequestIdentity;
use apiclient_engine::process::{EngineFailure, EngineProcess};
use apiclient_net::NetProcess;
use apiclient_zone::egress_policy::{Actor, Bytes, DocRecord, Driven, Pinned, Reach};
use apiclient_zone::pending::{Content, PendingLine, forbidden_request_header};
use apiclient_zone::request_referrer::ReferrerPolicy;
use fetch_metadata::Mode;

use crate::fetch::{DocumentRecord, FetchRequest, Outcome, ZoneFetch, isomorphic};

/// The zone's record of a document a person named at `url`: observed, neither driven nor pinned.
pub fn observed_record(name: &str, url: &str) -> Result<DocumentRecord, String> {
    let u = Url::parse(url).map_err(|e| format!("{url:?}: {e}"))?;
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

/// The seed's document: its record, the response's header block (`name: value` lines) and its bytes.
pub struct SeedDocument {
    pub name: String,
    pub url: String,
    pub header_block: Vec<u8>,
    pub body: Vec<u8>,
    pub record: DocumentRecord,
}

/// The root document's name, as engine/trusted.mjs names it.
const ROOT_NAME: &str = "d1";

/// The navigation to the address a person typed: a GET whose destination is `document`, mode `navigate`,
/// credentials `include`, with no initiator; the egress decision's tool arm admits it.
pub fn navigate_seed(
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    seed: &str,
) -> Result<SeedDocument, String> {
    let outcome = zone.fetch(
        net,
        FetchRequest {
            method: "GET".to_owned(),
            url: seed.to_owned(),
            destination: "document",
            mode: Mode::Navigate,
            credentials: "include",
            referrer: "no-referrer",
            referrer_policy: ReferrerPolicy::StrictOriginWhenCrossOrigin,
            page_headers: Vec::new(),
            body: None,
            body_class: apiclient_zone::egress_policy::Body::None,
            provenance: Reach::Observed,
            pinned: Pinned::Unpinned,
            driven: Driven::Unstated,
            address: Bytes::Concrete,
            actor: Actor::Tool,
            unsafe_request: false,
            client: None,
        },
        None,
    );
    let r = match outcome {
        Outcome::Response(r) => r,
        Outcome::Declined(why) => return Err(format!("the zone refused the seed {seed}: {why}")),
        Outcome::NetworkError { why, .. } => {
            return Err(format!("the seed {seed} is a network error: {why}"));
        }
    };
    let url = r
        .url_list
        .last()
        .expect("a response's URL list is never empty")
        .clone();
    let mut header_block = Vec::new();
    for (i, h) in r.headers.iter().enumerate() {
        if i > 0 {
            header_block.push(b'\n');
        }
        header_block.extend_from_slice(&h.name);
        header_block.extend_from_slice(b": ");
        header_block.extend_from_slice(&h.value);
    }
    eprintln!(
        "[host] @SEED {}",
        serde_json::json!({"seed": seed, "url": url, "status": r.status, "computedType": r.computed_type,
                           "bytes": r.body.len()})
    );
    let record = observed_record(ROOT_NAME, &url)?;
    Ok(SeedDocument {
        name: ROOT_NAME.to_owned(),
        url,
        header_block,
        body: r.body,
        record,
    })
}

/// The name of the document `name` was minted from (solver/world.c's world_mint_doc names a document
/// `<creator>.<ordinal>-<sixteen hex digits>`), or None for a name with no creator component.
fn name_parent(name: &str) -> Option<&str> {
    let (parent, tail) = name.rsplit_once('.')?;
    let (ordinal, history) = tail.split_once('-')?;
    let ok = !parent.is_empty()
        && !ordinal.is_empty()
        && ordinal.bytes().all(|b| b.is_ascii_digit())
        && history.len() == 16
        && history
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    ok.then_some(parent)
}

/// The zone's record an asking document is judged by: the provisioned document it is, or the nearest one it was
/// minted from. This host provisions one document, so any other name is unprovisioned.
pub(crate) fn asker_record<'a>(root: &'a DocumentRecord, name: &str) -> Option<&'a DocumentRecord> {
    let mut n = name;
    loop {
        if n == root.name {
            return Some(root);
        }
        n = name_parent(n)?;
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

fn reach_word(r: Reach) -> &'static [u8] {
    match r {
        Reach::Observed => b"observed",
        Reach::Derived => b"derived",
        Reach::Forced => b"forced",
    }
}

/// One `qjs_pending` line, paid. An answer the engine is owed is always given (a reply, a network error or a
/// refusal); an Err is a statement outside the engine's grammar, which ends the session.
pub fn pay_line(
    inst: &mut EngineProcess,
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    root: &DocumentRecord,
    line: &str,
) -> Result<(), EngineFailure> {
    let p = PendingLine::parse(line).map_err(|e| EngineFailure(format!("{e}: {line:?}")))?;
    let id = RequestIdentity {
        method: p.method.as_bytes(),
        mode: p.mode.as_bytes(),
        referrer_policy: p.referrer_policy.as_bytes(),
        referrer: p.referrer.as_bytes(),
        headers: p.headers_key.as_bytes(),
        body: p.body_key.as_bytes(),
        occurrence: p.occurrence.as_bytes(),
        url: p.url.as_bytes(),
    };
    let content = if p.has_content() {
        let json = String::from_utf8(inst.qjs_request(&id)?)
            .map_err(|_| EngineFailure(format!("a request's content is not UTF-8: {line:?}")))?;
        Content::parse(&json, &p).map_err(|e| EngineFailure(format!("{e}: {line:?}")))?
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
    let say = |verdict: &str, detail: &str| {
        eprintln!(
            "[host] @PAID {}",
            serde_json::json!({"method": p.method, "url": p.url, "destination": p.destination,
                               "provenance": String::from_utf8_lossy(reach_word(p.provenance)),
                               "verdict": verdict, "detail": detail})
        );
    };
    // A request speaks as its asking documents: every one must be a document this zone provisioned or one
    // minted from it, and their records meet. This host holds one.
    let Some(doc) = p
        .askers
        .iter()
        .map(|a| asker_record(root, a))
        .collect::<Option<Vec<_>>>()
    else {
        let token = "blocked-asker:asker-unprovisioned";
        say("declined", token);
        inst.qjs_decline(line.as_bytes(), token.as_bytes())?;
        return Ok(());
    };
    let doc = doc[0];
    // An empty policy left after Fetch §4.1 Main fetch gave the request its policy container's is Referrer
    // Policy §3's default referrer policy.
    let policy = if p.referrer_policy.is_empty() {
        ReferrerPolicy::StrictOriginWhenCrossOrigin
    } else {
        ReferrerPolicy::named(&p.referrer_policy)
            .expect("PendingLine::parse admits only referrer policies")
    };
    // The referrer is the untrusted engine's statement. Fetch §5.4 Request class makes a referrer that is not
    // same-origin with the document `client`, so the zone's own record of the document is the source then.
    let referrer = if p.referrer == "no-referrer"
        || Url::parse(&p.referrer).is_ok_and(|u| crate::fetch::origin_of_url(&u) == doc.origin)
    {
        p.referrer.clone()
    } else {
        doc.url.clone()
    };
    let Some(mode) = mode_of(&p.mode) else {
        apiclient_check::dfail!(&format!(
            "a `{}` request reached the zone, which builds no such fetch",
            p.mode
        ));
        say("network-error", "unbuilt mode");
        inst.qjs_provide(
            &id,
            b"answered-locally",
            reach_word(doc.record.reach),
            b"null",
            None,
        )?;
        return Ok(());
    };
    let top_level = Url::parse(&root.url)
        .map(|u| crate::fetch::site_of_url(&u))
        .ok();
    let outcome = zone.fetch(
        net,
        FetchRequest {
            method: p.method.clone(),
            url: p.url.clone(),
            destination: &p.destination,
            mode,
            credentials: &p.credentials,
            referrer: &referrer,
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
            client: Some(doc),
        },
        top_level.as_deref(),
    );
    let reach = reach_word(doc.record.reach);
    match outcome {
        Outcome::Declined(token) => {
            say("declined", &token);
            inst.qjs_decline(line.as_bytes(), token.as_bytes())?;
        }
        Outcome::NetworkError { how, why } => {
            say("network-error", &why);
            inst.qjs_provide(&id, how.as_bytes(), reach, b"null", None)?;
        }
        Outcome::Response(r) => {
            say(
                "response",
                &format!(
                    "{} {} {}B {}",
                    r.status,
                    r.computed_type,
                    r.body.len(),
                    r.how
                ),
            );
            inst.qjs_provide(
                &id,
                r.how.as_bytes(),
                reach,
                r.record_json().as_bytes(),
                Some(&r.body),
            )?;
        }
    }
    Ok(())
}
