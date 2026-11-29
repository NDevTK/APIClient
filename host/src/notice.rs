//! The engine's one-way notices (qjs_host_notices), judged. A provisioning notice (`navigable.navigate`,
//! `navigable.swap`: core/frame/navigable_notice.h's provision record) asks the zone to load a document for
//! another navigable; the zone asks the egress decision of that load as it asks it of every act, and a refusal
//! is the whole answer: the notice owes the engine nothing, so the refusal is recorded (`@DECLINED`) and nothing
//! is provisioned.
//!
//! A `navigable.create` (a child navigable whose document another agent cluster hosts), a `windowproxy.post`
//! (HTML §9.3.3 Posting messages across instances) and a `world.gone` are read here and handed to the session
//! (session.rs), which provisions, routes or broadcasts them.
//!
//! Named residual. Not covered: a top-level load the decision admits into another cluster (`navigable.navigate`,
//! `navigable.swap`, with or without a held response), an auxiliary navigable (`navigable.open`, a create with no
//! parent) and the performing instance's `remoteop.*` notices. Next diff: the provisioning of a top-level
//! document in its cluster's instance (trusted.mjs's navigable.navigate arm). Their absence shows as this file's
//! dfail! sites in a run's record.

use apiclient_zone::egress_policy::{
    Actor, Admission, Body, Bytes, Driven, Facts, Pinned, Reach, signal_name, signal_value_name,
};

use apiclient_engine::process::EngineFailure;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::fetch::ZoneFetch;
use crate::registry::{InstanceId, Registry, name_parent};
use crate::requests::Held;

/// navigable_notice.h's provision record: the split length and the fields this reads.
const PROVISION_PARTS: usize = 14;
const P_DOCUMENT: usize = 1;
const P_ADDRESS: usize = 2;
const P_PROVENANCE: usize = 4;
const P_DRIVEN: usize = 5;
const P_PINNED: usize = 6;
const P_ISSUER: usize = 7;
const P_HELD: usize = 9;
const P_METHOD: usize = 11;

/// navigable_notice.h's create record: the split length, and each field's position in it.
const CREATE_PARTS: usize = 28;
mod c {
    pub const CHILD: usize = 1;
    pub const CREATOR: usize = 2;
    pub const ADDRESS: usize = 3;
    pub const TOP_LEVEL_URL: usize = 5;
    pub const CSP_SELF_ORIGIN: usize = 6;
    pub const COEP: usize = 7;
    pub const COEP_ENDPOINT: usize = 8;
    pub const COEP_REPORT_ONLY: usize = 9;
    pub const COEP_REPORT_ONLY_ENDPOINT: usize = 10;
    pub const REFERRER_POLICY: usize = 11;
    pub const PARENT: usize = 12;
    pub const CONTAINER_POLICY: usize = 13;
    pub const ANCESTOR_ORIGINS: usize = 14;
    pub const FRAME_OWNER: usize = 15;
    pub const SANDBOX_FLAGS: usize = 16;
    pub const PROVENANCE: usize = 17;
    pub const GROUP: usize = 18;
    pub const DRIVEN: usize = 19;
    pub const PINNED: usize = 20;
    pub const OPENER: usize = 21;
    pub const CLOCK: usize = 22;
    pub const METHOD: usize = 23;
    pub const CONTENT_TYPE: usize = 24;
    pub const BODY: usize = 25;
    pub const POLICY: usize = 26;
    pub const POLICY_REPORT_ONLY: usize = 27;
}

/// HTML §7.1.5 Sandboxing's flags in core/frame/sandboxing.h's order, as a creation sandboxing flag set names
/// them (extension/lib/navigable-notice.js's `sandbox`); `none` is the empty set.
pub const SANDBOX_FLAGS: [&str; 16] = [
    "sandboxed navigation browsing context flag",
    "sandboxed auxiliary navigation browsing context flag",
    "sandboxed top-level navigation without user activation browsing context flag",
    "sandboxed top-level navigation with user activation browsing context flag",
    "sandboxed origin browsing context flag",
    "sandboxed forms browsing context flag",
    "sandboxed pointer lock browsing context flag",
    "sandboxed scripts browsing context flag",
    "sandboxed automatic features browsing context flag",
    "sandboxed document.domain browsing context flag",
    "sandbox propagates to auxiliary browsing contexts flag",
    "sandboxed modals flag",
    "sandboxed orientation lock browsing context flag",
    "sandboxed presentation browsing context flag",
    "sandboxed downloads browsing context flag",
    "sandboxed custom protocols navigation browsing context flag",
];

/// A flag set's word (§7.1.5's names joined by commas, or `none`) as a mask over SANDBOX_FLAGS; None for a name
/// outside the list.
pub fn sandbox_mask(word: &str) -> Option<u16> {
    if word == "none" {
        return Some(0);
    }
    word.split(',').try_fold(0u16, |m, n| {
        SANDBOX_FLAGS
            .iter()
            .position(|f| *f == n)
            .map(|i| m | (1 << i))
    })
}

/// A mask's word, the inverse of sandbox_mask.
pub fn sandbox_word(mask: u16) -> String {
    if mask == 0 {
        return "none".to_owned();
    }
    let names: Vec<&str> = (0..SANDBOX_FLAGS.len())
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| SANDBOX_FLAGS[i])
        .collect();
    names.join(",")
}

/// A `navigable.create` notice: the child the creating document's agent cannot host, and every fact of HTML
/// §7.1.7's container and §7.3.1.3's create the hosting instance cannot derive.
pub struct Create {
    pub child: String,
    pub creator: String,
    pub address: String,
    pub top_level_url: String,
    pub csp: Vec<u8>,
    pub csp_report_only: Vec<u8>,
    pub csp_self_origin: String,
    pub coep: [String; 4],
    pub referrer_policy: String,
    pub parent: String,
    pub opener: String,
    pub container_policy: String,
    pub ancestor_origins: String,
    pub frame_owner: String,
    /// The engine's statement of the child's creation sandboxing flag set, as a mask.
    pub sandbox: u16,
    pub provenance: Reach,
    pub driven: Driven,
    pub pinned: Pinned,
    /// The creating flow's reply clock (solver/engine.h's engine_notice_clock).
    pub clock: u64,
    /// HTML §7.4.5 step 6: None for a GET, else the POST resource's request content-type and body.
    pub post: Option<(String, Vec<u8>)>,
}

/// What a notice asks of the session beyond this instance.
pub enum Effect {
    None,
    Create(Box<Create>),
    /// `windowproxy.post`: the routed record (the notice up to its clock), the target document, the sending
    /// timeline's marks, the sending document named by the record's world, and the posting flow's clock.
    Post {
        record: String,
        target: String,
        marks: String,
        sender: String,
        clock: u64,
    },
    /// `world.gone`: a world of this instance every peer may release.
    WorldGone(String),
    /// `world.parked`: a foreign world a park of this instance carried to its residue, by its vector.
    WorldParked(String),
    /// `remoteop.answer`: a completion one of this instance's timelines produced for the operation the zone
    /// handed it under `token`, with that timeline's world and marks, the completion relayed unread.
    RemoteAnswer {
        token: String,
        world: String,
        marks: String,
        completion: String,
    },
    /// `remoteop.exhausted`: no timeline of this instance will answer the operation under `token` again.
    RemoteExhausted(String),
    /// `remoteop.retracted`: this instance hands the operation under `token` back unanswered.
    RemoteRetracted(String),
}

fn reach_of(w: &str) -> Option<Reach> {
    Some(match w {
        "observed" => Reach::Observed,
        "derived" => Reach::Derived,
        "forced" => Reach::Forced,
        _ => return None,
    })
}

fn driven_of(w: &str) -> Option<Driven> {
    Some(match w {
        "driven" => Driven::Driven,
        "undriven" => Driven::Undriven,
        _ => return None,
    })
}

fn pinned_of(w: &str) -> Option<Pinned> {
    Some(match w {
        "pinned" => Pinned::Pinned,
        "unpinned" => Pinned::Unpinned,
        _ => return None,
    })
}

/// solver/engine.h's engine_notice_clock: a decimal count with no leading zero.
fn clock_of(w: &str) -> Option<u64> {
    (!w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()) && (w == "0" || !w.starts_with('0')))
        .then(|| w.parse().ok())
        .flatten()
}

/// solver/engine.c's peer_marks_word_ok: `<derived|forced>,<driven|undriven>,<pinned|unpinned>`.
pub fn marks_ok(w: &str) -> bool {
    let m: Vec<&str> = w.split(',').collect();
    m.len() == 3
        && matches!(m[0], "derived" | "forced")
        && matches!(m[1], "driven" | "undriven")
        && matches!(m[2], "pinned" | "unpinned")
}

fn parse_create(f: &[&str], line: &str) -> Result<Create, EngineFailure> {
    let bad =
        |what: &str| EngineFailure(format!("a navigable.create notice states {what}: {line:?}"));
    if f.len() != CREATE_PARTS {
        return Err(bad(&format!(
            "{} fields where the record has {CREATE_PARTS}",
            f.len()
        )));
    }
    let b64 = |i: usize, what: &str| {
        STANDARD
            .decode(f[i])
            .map_err(|e| bad(&format!("a {what} that is not base64 ({e})")))
    };
    let post = match (f[c::METHOD], f[c::CONTENT_TYPE], f[c::BODY]) {
        ("GET", "", "-") => None,
        ("POST", ctype, body) if !ctype.is_empty() && body != "-" => {
            Some((ctype.to_owned(), b64(c::BODY, "POST body")?))
        }
        _ => return Err(bad("a method and body that are no §7.4.5 step 6 request")),
    };
    if f[c::CHILD].is_empty() || f[c::CREATOR].is_empty() || f[c::ADDRESS].is_empty() {
        return Err(bad("an empty child, creator or address"));
    }
    if !matches!(f[c::GROUP], "creator" | "new") {
        return Err(bad(
            "a browsing context group that is neither `creator` nor `new`",
        ));
    }
    Ok(Create {
        child: f[c::CHILD].to_owned(),
        creator: f[c::CREATOR].to_owned(),
        address: f[c::ADDRESS].to_owned(),
        top_level_url: f[c::TOP_LEVEL_URL].to_owned(),
        csp: b64(c::POLICY, "CSP list")?,
        csp_report_only: b64(c::POLICY_REPORT_ONLY, "report-only CSP list")?,
        csp_self_origin: f[c::CSP_SELF_ORIGIN].to_owned(),
        coep: [
            f[c::COEP].to_owned(),
            f[c::COEP_ENDPOINT].to_owned(),
            f[c::COEP_REPORT_ONLY].to_owned(),
            f[c::COEP_REPORT_ONLY_ENDPOINT].to_owned(),
        ],
        referrer_policy: f[c::REFERRER_POLICY].to_owned(),
        parent: f[c::PARENT].to_owned(),
        opener: f[c::OPENER].to_owned(),
        container_policy: f[c::CONTAINER_POLICY].to_owned(),
        ancestor_origins: f[c::ANCESTOR_ORIGINS].to_owned(),
        frame_owner: f[c::FRAME_OWNER].to_owned(),
        sandbox: sandbox_mask(f[c::SANDBOX_FLAGS])
            .ok_or_else(|| bad("a creation sandboxing flag set outside §7.1.5's flags"))?,
        provenance: reach_of(f[c::PROVENANCE]).ok_or_else(|| bad("an unknown provenance"))?,
        driven: driven_of(f[c::DRIVEN]).ok_or_else(|| bad("an unknown drive mark"))?,
        pinned: pinned_of(f[c::PINNED]).ok_or_else(|| bad("an unknown witness mark"))?,
        clock: clock_of(f[c::CLOCK]).ok_or_else(|| bad("a clock that is not a count"))?,
        post,
    })
}

/// The document a world vector's head names (world.c's world_serialize begins `<doc>:<session>:<serial>`), as
/// document-record.js's docRecordWorldDocument reads it; None for a head outside that grammar.
fn world_document(world: &str) -> Option<&str> {
    let head = world.split(',').next()?;
    let (rest, serial) = head.rsplit_once(':')?;
    let (doc, session) = rest.rsplit_once(':')?;
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    (!doc.is_empty() && digits(session) && digits(serial)).then_some(doc)
}

pub fn declined(notice: &str, token: &str) {
    eprintln!(
        "[host] @DECLINED {}",
        serde_json::json!({"notice": notice, "reason": token})
    );
}

/// One notice line of instance `at`, judged, and what it asks of the session; an Err is a notice outside the
/// engine's grammar.
pub fn judge(
    zone: &ZoneFetch,
    reg: &Registry,
    held: &mut Held,
    at: InstanceId,
    line: &str,
) -> Result<Effect, EngineFailure> {
    let f: Vec<&str> = line.split('\t').collect();
    let verb = f[0];
    // `navigable.committed <held>`: the instance built the Document of the load the zone holds `held` for in
    // its own heap (navigable.c), so nothing names the token again.
    if verb == "navigable.committed" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a navigable.committed notice does not name one token: {line:?}"
            )));
        }
        held.release(at, f[1]);
        return Ok(Effect::None);
    }
    if verb == "navigable.create" {
        let create = parse_create(&f, line)?;
        // The creator is a document of this instance and the child's name is minted from it (solver/world.c's
        // world_mint_doc), whatever the engine states.
        if reg.asker(at, &create.creator).is_none() {
            declined(
                &format!("{verb} {}", create.child),
                "blocked-asker:creator-unprovisioned",
            );
            return Ok(Effect::None);
        }
        if name_parent(&create.child) != Some(create.creator.as_str()) {
            declined(
                &format!("{verb} {}", create.child),
                "blocked-asker:child-not-minted",
            );
            return Ok(Effect::None);
        }
        return Ok(Effect::Create(Box::new(create)));
    }
    if verb == "windowproxy.post" {
        // `windowproxy.post <target doc> <world> <marks> <target origin> <base64> <clock>`.
        let (record, clock) = line.rsplit_once('\t').expect("a split line holds a TAB");
        let (Some(clock), true, true) = (
            clock_of(clock),
            f.len() == 7,
            marks_ok(f.get(3).unwrap_or(&"")),
        ) else {
            return Err(EngineFailure(format!(
                "a windowproxy.post notice is not its seven fields ending in a clock: {line:?}"
            )));
        };
        let Some(sender) = world_document(f[2]) else {
            return Err(EngineFailure(format!(
                "a windowproxy.post notice's world names no document: {line:?}"
            )));
        };
        return Ok(Effect::Post {
            record: record.to_owned(),
            target: f[1].to_owned(),
            marks: f[3].to_owned(),
            sender: sender.to_owned(),
            clock,
        });
    }
    if verb == "world.gone" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a world.gone notice does not name one world: {line:?}"
            )));
        }
        return Ok(Effect::WorldGone(f[1].to_owned()));
    }
    if verb == "world.parked" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a world.parked notice does not name one world vector: {line:?}"
            )));
        }
        return Ok(Effect::WorldParked(f[1].to_owned()));
    }
    if verb == "remoteop.answer" {
        // `remoteop.answer <token> <world> <marks> <completion>`: the completion is the remainder, since only the
        // world has a boundary (remote_object.c's grammar may hold a TAB).
        let p: Vec<&str> = line.splitn(5, '\t').collect();
        if p.len() != 5 || p[1..].iter().any(|x| x.is_empty()) || !marks_ok(p[3]) {
            return Err(EngineFailure(format!(
                "a remoteop.answer notice is not a token, a world, marks and a completion: {line:?}"
            )));
        }
        return Ok(Effect::RemoteAnswer {
            token: p[1].to_owned(),
            world: p[2].to_owned(),
            marks: p[3].to_owned(),
            completion: p[4].to_owned(),
        });
    }
    if verb == "remoteop.exhausted" || verb == "remoteop.retracted" {
        if f.len() != 2 || f[1].is_empty() {
            return Err(EngineFailure(format!(
                "a {verb} notice does not name one token: {line:?}"
            )));
        }
        return Ok(if verb == "remoteop.exhausted" {
            Effect::RemoteExhausted(f[1].to_owned())
        } else {
            Effect::RemoteRetracted(f[1].to_owned())
        });
    }
    if verb != "navigable.navigate" && verb != "navigable.swap" {
        apiclient_check::dfail!(&format!(
            "the engine posted a `{verb}` notice, which this host does not route; build its arm (an auxiliary \
             navigable's opener record)"
        ));
        return Ok(Effect::None);
    }
    if f.len() != PROVISION_PARTS {
        return Err(EngineFailure(format!(
            "a {verb} notice carries {} fields where the record has {PROVISION_PARTS}: {line:?}",
            f.len()
        )));
    }
    let what = format!("{verb} {} {}", f[P_DOCUMENT], f[P_ADDRESS]);
    let Some(issuer) = reg.asker(at, f[P_ISSUER]).map(|s| &s.record) else {
        declined(&what, "blocked-asker:issuer-unprovisioned");
        return Ok(Effect::None);
    };
    // A held token names a response the zone fetched for this instance's own §7.4.5 load and judged then
    // (requests.rs), so the record's load is that response and its decision is not asked again.
    if f[P_HELD] != "-" {
        let Some(response) = held.take(at, f[P_HELD], f[P_ADDRESS]) else {
            declined(&what, "blocked-asker:held-response-unknown");
            return Ok(Effect::None);
        };
        apiclient_check::dfail!(&format!(
            "the zone holds the response {} for {what}, whose document belongs to another instance; build the \
             provisioning that seats it in its agent cluster's instance",
            response.url
        ));
        return Ok(Effect::None);
    }
    let provenance = match f[P_PROVENANCE] {
        "observed" => Reach::Observed,
        "derived" => Reach::Derived,
        "forced" => Reach::Forced,
        v => {
            return Err(EngineFailure(format!(
                "a {verb} notice states the provenance `{v}`"
            )));
        }
    };
    let driven = match f[P_DRIVEN] {
        "driven" => Driven::Driven,
        "undriven" => Driven::Undriven,
        v => {
            return Err(EngineFailure(format!(
                "a {verb} notice states the drive mark `{v}`"
            )));
        }
    };
    let pinned = match f[P_PINNED] {
        "pinned" => Pinned::Pinned,
        "unpinned" => Pinned::Unpinned,
        v => {
            return Err(EngineFailure(format!(
                "a {verb} notice states the witness mark `{v}`"
            )));
        }
    };
    let method = f[P_METHOD];
    // HTML §7.4.5's document request: credentials mode `include`, a body only for a POST resource.
    let decision = zone.policy.decide(&Facts {
        url: f[P_ADDRESS],
        destination: "document",
        provenance,
        doc: issuer.record,
        pinned,
        actor: Actor::Page,
        driven,
        address: Bytes::Unstated,
        body: if method == "POST" {
            Body::Concrete
        } else {
            Body::None
        },
        method: if method == "-" { "GET" } else { method },
        credentialed: true,
        headers: None,
    });
    match decision {
        Err(e) => declined(
            &what,
            &format!("the zone's URL parser refuses the address: {e}"),
        ),
        Ok(d) => match d.admitted {
            Admission::Refused(s) => declined(
                &what,
                &format!(
                    "blocked-signal:{}={}",
                    signal_name(s),
                    signal_value_name(s, d.vector[s as usize])
                ),
            ),
            Admission::Default(..) | Admission::Widened(_) => {
                apiclient_check::dfail!(&format!(
                    "the zone admits {what}, whose document belongs to another agent cluster; build the instance \
                     registry that provisions it"
                ));
            }
        },
    }
    Ok(Effect::None)
}
