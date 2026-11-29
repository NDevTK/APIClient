//! The engine's one-way notices (qjs_host_notices), judged. A provisioning notice (`navigable.navigate`,
//! `navigable.swap`: core/frame/navigable_notice.h's provision record) asks the zone to load a document for
//! another navigable; the zone asks the egress decision of that load as it asks it of every act, and a refusal
//! is the whole answer: the notice owes the engine nothing, so the refusal is recorded (`@DECLINED`) and nothing
//! is provisioned.
//!
//! Named residual. Not covered: a load the decision admits, which needs the instance registry holding one engine
//! instance per agent cluster, and every other notice verb (`navigable.create`, `navigable.open`, routed posts).
//! Next diff: the registry. Its absence shows as this file's dfail! sites in a run's record.

use apiclient_zone::egress_policy::{
    Actor, Admission, Body, Bytes, Driven, Facts, Pinned, Reach, signal_name, signal_value_name,
};

use apiclient_engine::process::EngineFailure;

use crate::fetch::ZoneFetch;
use crate::registry::{InstanceId, Registry};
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

fn declined(notice: &str, token: &str) {
    eprintln!(
        "[host] @DECLINED {}",
        serde_json::json!({"notice": notice, "reason": token})
    );
}

/// One notice line of instance `at`, judged; an Err is a notice outside the engine's grammar.
pub fn judge(
    zone: &ZoneFetch,
    reg: &Registry,
    held: &mut Held,
    at: InstanceId,
    line: &str,
) -> Result<(), EngineFailure> {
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
        return Ok(());
    }
    if verb != "navigable.navigate" && verb != "navigable.swap" {
        apiclient_check::dfail!(&format!(
            "the engine posted a `{verb}` notice, which needs the instance registry this host does not have; build \
             the registry that holds one instance per agent cluster"
        ));
        return Ok(());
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
        return Ok(());
    };
    // A held token names a response the zone fetched for this instance's own §7.4.5 load and judged then
    // (requests.rs), so the record's load is that response and its decision is not asked again.
    if f[P_HELD] != "-" {
        let Some(response) = held.take(at, f[P_HELD], f[P_ADDRESS]) else {
            declined(&what, "blocked-asker:held-response-unknown");
            return Ok(());
        };
        apiclient_check::dfail!(&format!(
            "the zone holds the response {} for {what}, whose document belongs to another instance; build the \
             provisioning that seats it in its agent cluster's instance",
            response.url
        ));
        return Ok(());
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
    Ok(())
}
