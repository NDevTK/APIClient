//! Answering what the engine asks the zone by rendezvous (qjs_host_requests): each `id<TAB>asker<TAB>op` line is
//! read as untrusted input, judged against the zone's record of its asking document in the asking instance, and
//! answered with qjs_host_reply or refused with qjs_host_decline in the zone's own words. The line is answered in
//! the step it was listed in, so the next listing does not name it again.
//!
//! Named residual. Not covered: the `windowproxy.*` and `object.*` operations another instance performs. Next
//! diff routes them to the instance the registry holds for their target. Its absence shows as this file's
//! dfail! site in a run's record, naming the operation.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fetch_metadata::Mode;
use url::Url;

use apiclient_engine::process::{EngineFailure, EngineProcess};
use apiclient_net::NetProcess;
use apiclient_zone::egress_policy::{Actor, Body, Bytes, Driven, Pinned, Reach};
use apiclient_zone::pending::forbidden_request_header;
use apiclient_zone::request_referrer::ReferrerPolicy;
use apiclient_zone::xhr_send::XhrSend;

use crate::fetch::{FetchRequest, Outcome, ZoneFetch, isomorphic, origin_of_url};
use crate::pay::{reach_word, referrer_of};
use crate::registry::{InstanceId, Registry, Seated, serialized_origin};

/// A document response the zone fetched for one instance's §7.4.5 load and holds until that instance builds its
/// Document (`navigable.committed`) or a provisioning record names its token.
pub struct HeldResponse {
    pub instance: InstanceId,
    /// The address the load asked for.
    address: String,
    /// The response URL, the last of its URL list.
    pub url: String,
    /// The reply record's JSON (fetch.rs's record_json).
    pub record: String,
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

    /// Takes the response `token` names for instance `at`'s load of `address` (asked for, or the response URL);
    /// None when the zone holds no such response for that instance.
    pub fn take(&mut self, at: InstanceId, token: &str, address: &str) -> Option<HeldResponse> {
        let r = self.responses.get(token)?;
        if r.instance != at || (r.address != address && r.url != address) {
            return None;
        }
        self.responses.remove(token)
    }

    /// `navigable.committed`: instance `at` built the Document of the load `token` names in its own heap. A token
    /// it does not hold names nothing to release: one a provisioning record took, or one another instance holds.
    pub fn release(&mut self, at: InstanceId, token: &str) {
        if self.responses.get(token).is_some_and(|r| r.instance == at) {
            self.responses.remove(token);
        }
    }
}

/// `document.fetch`'s nine fields after the verb, address last (core/frame/navigable.c's §7.4 step 14 request).
struct DocumentFetch<'a> {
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
    let f: Vec<&str> = args.splitn(9, '\t').collect();
    if f.len() != 9 {
        return Err(format!("{} fields where the record has nine", f.len()));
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

/// Refuses rendezvous `req`; a refusal nobody holds is the asking flow having gone, which the engine allows.
fn decline(inst: &mut EngineProcess, req: u32, reason: &str) -> Result<(), EngineFailure> {
    inst.qjs_host_decline(req, reason.as_bytes()).map(|_| ())
}

/// One qjs_host_requests line of instance `at`, answered; an Err is a line outside the engine's grammar.
pub fn answer(
    inst: &mut EngineProcess,
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    reg: &Registry,
    held: &mut Held,
    at: InstanceId,
    line: &str,
) -> Result<(), EngineFailure> {
    let mut f = line.splitn(3, '\t');
    let (Some(id), Some(asker), Some(op)) = (f.next(), f.next(), f.next()) else {
        return Err(EngineFailure(format!(
            "a host request line is not `id<TAB>asker<TAB>op`: {line:?}"
        )));
    };
    let req: u32 = id
        .parse()
        .ok()
        .filter(|&r| r != 0)
        .ok_or_else(|| EngineFailure(format!("a host request names the id `{id}`")))?;
    let verb = op.split('\t').next().unwrap_or(op);
    // A rendezvous speaks as its asking document, which must be one this zone seated in the asking instance or
    // one minted from it.
    let Some(seated) = reg.asker(at, asker) else {
        let token = "blocked-asker:asker-unprovisioned";
        say(req, verb, "", "declined", token);
        return decline(inst, req, token);
    };
    if let Some(record) = op.strip_prefix("xhr.send\t") {
        let x = XhrSend::parse(record).map_err(|e| EngineFailure(format!("{e}: {line:?}")))?;
        return answer_xhr_send(inst, net, zone, seated, req, x);
    }
    let Some(args) = op.strip_prefix("document.fetch\t") else {
        apiclient_check::dfail!(&format!(
            "the engine asked the zone `{verb}` by rendezvous, which this host does not answer; build the \
             cross-instance operations through the registry's instance for their target"
        ));
        let token = format!("`{verb}` is an operation this zone does not carry");
        say(req, verb, "", "declined", &token);
        return decline(inst, req, &token);
    };
    let d = parse_document_fetch(args)
        .map_err(|e| EngineFailure(format!("a document.fetch request states {e}: {line:?}")))?;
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
    let top_level = (d.destination != "document").then(|| seated.top_level_site.clone());
    let outcome = zone.fetch(
        net,
        FetchRequest {
            method: method.to_owned(),
            url: d.url.to_owned(),
            destination: d.destination,
            mode: Mode::Navigate,
            credentials: "include",
            referrer: &doc.url,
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
            client: Some(doc),
        },
        top_level.as_deref(),
    );
    let response = match outcome {
        Outcome::Declined(token) => {
            say(req, verb, d.url, "declined", &token);
            return decline(inst, req, &token);
        }
        // A record with no body is the network error, which the engine delivers as §7.4.5's `null` and which
        // leaves no response to hold.
        Outcome::NetworkError { how, why } => {
            say(req, verb, d.url, "network-error", &why);
            let meta = serde_json::json!({"status": 0, "statusText": "", "headers": [], "urlList": [d.url]});
            return inst.qjs_host_reply(
                req,
                how.as_bytes(),
                reach,
                meta.to_string().as_bytes(),
                None,
            );
        }
        Outcome::Response(r) => {
            say(
                req,
                verb,
                d.url,
                "response",
                &format!(
                    "{} {} {}B {}",
                    r.status,
                    r.computed_type,
                    r.body.len(),
                    r.how
                ),
            );
            HeldResponse {
                instance: at,
                address: d.url.to_owned(),
                url: r
                    .url_list
                    .last()
                    .expect("a response's URL list is never empty")
                    .clone(),
                record: r.record_json(),
                how: r.how,
                body: r.body,
            }
        }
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
    let how = response.how;
    let (record, body) = (response.record.clone(), response.body.clone());
    let token = held.hold(response);
    if !in_agent {
        // An answer and not a reply: it is no response, so the engine records nothing under the request.
        let answer =
            serde_json::json!({"peer": serialized_origin(&dest), "held": token}).to_string();
        return inst.qjs_host_answer(req, answer.as_bytes(), 0, None);
    }
    // The response record with the bytes beside it, `held` naming the zone's copy. Fetch §4.7 stored the
    // response's Set-Cookie fields in the zone's own store, which the engine's jar does not read yet (fetch.rs's
    // document_view_pairs residual), so the list it is handed is empty.
    let mut meta: serde_json::Value =
        serde_json::from_str(&record).expect("record_json writes JSON");
    meta["setCookies"] = serde_json::json!([]);
    meta["held"] = serde_json::Value::String(token);
    inst.qjs_host_reply(
        req,
        how.as_bytes(),
        reach,
        meta.to_string().as_bytes(),
        Some(&body),
    )
}

/// XHR §3.5.6 The send() method's fetch of step 6's request `x`, made from `seated`'s document: the
/// unsafe-request flag set, destination the empty string, its client the asking document, and the zone's reply
/// record answered as a `reply` the engine records under the request (main.c's qjs_host_reply). A network
/// error is a reply whose record has no body, so the page's object runs §3.5.6's handle errors. A synchronous
/// send is the same rendezvous, and only the asking flow waits on its answer (solver/engine.h's
/// engine_host_request).
fn answer_xhr_send(
    inst: &mut EngineProcess,
    net: &mut NetProcess,
    zone: &mut ZoneFetch,
    seated: &Seated,
    req: u32,
    x: XhrSend,
) -> Result<(), EngineFailure> {
    const VERB: &str = "xhr.send";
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
    let outcome = zone.fetch(
        net,
        FetchRequest {
            method: x.method.clone(),
            url: url.clone(),
            destination: "",
            mode: Mode::Cors,
            credentials: x.credentials,
            referrer: &referrer,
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
            client: Some(doc),
        },
        Some(&seated.top_level_site),
    );
    match outcome {
        Outcome::Declined(token) => {
            say(req, VERB, &url, "declined", &token);
            decline(inst, req, &token)
        }
        Outcome::NetworkError { how, why } => {
            say(req, VERB, &url, "network-error", &why);
            let meta =
                serde_json::json!({"status": 0, "statusText": "", "headers": [], "urlList": [url]});
            inst.qjs_host_reply(
                req,
                how.as_bytes(),
                reach,
                meta.to_string().as_bytes(),
                None,
            )
        }
        Outcome::Response(r) => {
            say(
                req,
                VERB,
                &url,
                "response",
                &format!(
                    "{} {} {}B {}",
                    r.status,
                    r.computed_type,
                    r.body.len(),
                    r.how
                ),
            );
            inst.qjs_host_reply(
                req,
                r.how.as_bytes(),
                reach,
                r.record_json().as_bytes(),
                Some(&r.body),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_fetch_grammar() {
        let d = parse_document_fetch(
            "derived\tdriven\tunpinned\tdocument\tunsafe-url\tGET\t\t-\thttps://a.test/",
        )
        .unwrap();
        assert_eq!(d.url, "https://a.test/");
        assert!(d.post.is_none());
        let p = parse_document_fetch(
            "observed\tundriven\tpinned\tiframe\t\tPOST\ttext/plain\tYQ==\thttps://a.test/x\ty",
        )
        .unwrap();
        assert_eq!(p.post.unwrap().1, b"a");
        assert_eq!(p.url, "https://a.test/x\ty");
        assert!(parse_document_fetch("derived\tdriven\tunpinned\tdocument\t\tGET\t\t-").is_err());
        assert!(
            parse_document_fetch("derived\tdriven\tunpinned\tscript\t\tGET\t\t-\thttps://a.test/")
                .is_err()
        );
        assert!(
            parse_document_fetch(
                "derived\tdriven\tunpinned\tdocument\t\tGET\tx\t-\thttps://a.test/"
            )
            .is_err()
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
            body: Vec::new(),
            how: "unknown",
        };
        let t = h.hold(r(1));
        assert!(h.take(InstanceId(2), &t, "https://a.test/").is_none());
        assert!(h.take(InstanceId(1), &t, "https://c.test/").is_none());
        assert!(h.take(InstanceId(1), &t, "https://b.test/").is_some());
        assert!(h.take(InstanceId(1), &t, "https://b.test/").is_none());
        let t = h.hold(r(1));
        h.release(InstanceId(2), &t);
        assert!(h.take(InstanceId(1), &t, "https://a.test/").is_some());
    }
}
