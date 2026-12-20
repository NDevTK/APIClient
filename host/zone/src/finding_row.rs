//! A fire-verified finding the engine stated (solver/solve.h's solve_json_array keys, one line of
//! qjs_record_take) read into the solver panel's Findings row. A member of another shape refuses the row.

use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{FindingDelivery, FindingRow, RecordClass};
use serde_json::{Map, Value};

use crate::row_json::{Read, count, member, str_of, text_if, texts};

/// solve.c's SINKS name of the request class: a request an attacker source sends to an origin it chooses.
const REQUEST_SINK: &str = "request";

/// The source's declared delivery `o` states (solve.c's emit_delivery keys), which a finding and a parked search
/// write alike.
pub fn delivery(o: &Map<String, Value>) -> Read<FindingDelivery> {
    let json_if = |key: &str| o.get(key).map(Value::to_string);
    Ok(FindingDelivery {
        kind: text_if(o, "delivery")?,
        prefix: text_if(o, "deliveryPrefix")?,
        key: text_if(o, "deliveryKey")?,
        source_encodes: text_if(o, "sourceEncodes")?,
        source_delivers: text_if(o, "sourceDelivers")?,
        message_routes: o
            .get("messageRoutes")
            .map(|v| texts(v, "messageRoutes"))
            .transpose()?,
        attacker_policy: text_if(o, "attackerPolicy")?,
        precondition: text_if(o, "precondition")?,
        principal_demand: text_if(o, "principalDemand")?,
        principal_pins: json_if("principalPins"),
        origin_candidates: json_if("originCandidates"),
    })
}

/// The class a fire of a search into `sink` files.
pub fn class_of(sink: &str) -> RecordClass {
    if sink == REQUEST_SINK {
        RecordClass::RequestFinding
    } else {
        RecordClass::SinkFinding
    }
}

/// The row `o` stated, in `partition`; its identity is a finding's.
pub fn read(partition: &str, identity: Identity, o: &Map<String, Value>) -> Read<FindingRow> {
    if identity.kind != Kind::Finding {
        return Err("a Findings row whose identity is not a finding's".to_owned());
    }
    let sink = str_of(o, "sink")?;
    let json_if = |key: &str| o.get(key).map(Value::to_string);
    Ok(FindingRow {
        partition: partition.to_owned(),
        identity,
        class: class_of(&sink),
        sink,
        source: str_of(o, "source")?,
        poc: str_of(o, "poc")?,
        fires_on: str_of(o, "firesOn")?,
        csp_blocks: text_if(o, "cspBlocks")?,
        trusted_types: text_if(o, "trustedTypes")?,
        searched: count(o, "searched")?,
        delivery_probed: o
            .contains_key("deliveryProbed")
            .then(|| count(o, "deliveryProbed"))
            .transpose()?,
        delivery: delivery(o)?,
        pinned_sources: json_if("pinnedSources"),
        acts: json_if("acts"),
        attack: member(o, "attack")?.to_string(),
        recipe_digest: str_of(o, "recipeDigest")?,
        recipe: str_of(o, "recipe")?,
    })
}
