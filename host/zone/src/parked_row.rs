//! A parked sink search the engine stated (solver/solve.h's parked shape: an entry of a result or surface
//! document's `securitySinks` whose `search` is `parked`) read into one instance's search of the solver panel's
//! parked rows. It carries no identity, so it never enters the product's novelty. A member of another shape
//! refuses the entry.

use apiclient_view::surface::{ParkedSearch, Search};
use serde_json::{Map, Value};

use crate::finding_row::delivery;
use crate::row_json::{Read, count, str_of, text_if};

/// The search `o` names, read before the rest so that a refusal of the rest still names what it refused.
pub fn search(o: &Map<String, Value>) -> Read<Search> {
    Ok(Search {
        sink: str_of(o, "sink")?,
        source: str_of(o, "source")?,
    })
}

/// The parked search `o` states.
pub fn read(o: &Map<String, Value>) -> Read<ParkedSearch> {
    if str_of(o, "search")? != "parked" {
        return Err("`search` is not `parked`".to_owned());
    }
    Ok(ParkedSearch {
        tried: count(o, "tried")?,
        reached: count(o, "reached")?,
        no_breakout: text_if(o, "noBreakout")?,
        sender_demand: o.get("senderDemand").map(Value::to_string),
        delivery: delivery(o)?,
    })
}
