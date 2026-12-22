//! A parked sink search the engine stated (solver/solve.h's parked shape: an entry of a result or surface
//! document's `securitySinks` whose `search` is `parked`) read into one instance's search of the solver panel's
//! parked rows. It carries no identity, so it never enters the product's novelty. A member of another shape
//! refuses the entry.

use apiclient_view::surface::{ParkedSearch, PolicyBlock, Search};
use serde_json::{Map, Value};

use crate::finding_row::delivery;
use crate::row_json::{Read, count, object, str_of, text_if};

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
        policy_blocks: policy_blocks(o)?,
        delivery: delivery(o)?,
    })
}

/// solve.h's `policyBlocks`: absent where no policy refused a breakout, and never an empty list.
fn policy_blocks(o: &Map<String, Value>) -> Read<Vec<PolicyBlock>> {
    let Some(v) = o.get("policyBlocks") else {
        return Ok(vec![]);
    };
    let rows = v
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "`policyBlocks` is no list of refusals".to_owned())?;
    rows.iter()
        .map(|r| {
            let r = object(r, "policyBlocks")?;
            Ok(PolicyBlock {
                directive: str_of(r, "directive")?,
                policy: str_of(r, "policy")?,
                poc: str_of(r, "poc")?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parked(blocks: Option<Value>) -> Map<String, Value> {
        let mut v = serde_json::json!({"sink": "location", "source": "location.hash", "search": "parked",
                                       "tried": 2, "reached": 1});
        if let Some(b) = blocks {
            v["policyBlocks"] = b;
        }
        v.as_object().expect("an object").clone()
    }

    /// Each refusal states its directive, its policy and the payload; an entry with no refusal states none, and a
    /// list that is empty or lacks a member refuses the entry.
    #[test]
    fn a_parked_search_states_the_policies_that_refused_it() {
        let row = serde_json::json!({"directive": "script-src-elem", "policy": "script-src 'self'",
                                     "poc": "javascript:x"});
        let p = read(&parked(Some(serde_json::json!([row.clone()])))).expect("a refused search");
        assert_eq!(p.policy_blocks.len(), 1);
        assert_eq!(p.policy_blocks[0].directive, "script-src-elem");
        assert_eq!(p.policy_blocks[0].policy, "script-src 'self'");
        assert_eq!(p.policy_blocks[0].poc, "javascript:x");
        assert_eq!(read(&parked(None)).expect("a search").policy_blocks, vec![]);
        assert!(read(&parked(Some(serde_json::json!([])))).is_err());
        let mut short = row;
        short.as_object_mut().expect("an object").remove("policy");
        assert!(read(&parked(Some(serde_json::json!([short])))).is_err());
    }
}
