//! An unfired sink search the engine stated (solver/solve.h's unfired shape: an entry of a result or surface
//! document's `securitySinks` whose `search` is `parked`, or `over` once every payload it built was tried) read into one instance's search of the solver panel's
//! parked rows. It carries no identity, so it never enters the product's novelty. A member of another shape
//! refuses the entry.

use apiclient_view::surface::{
    Assumption, AttackerRoute, Missing, ParkedSearch, PolicyBlock, Search, SenderPin,
};
use serde_json::{Map, Value};

use crate::finding_row::delivery;
use crate::row_json::{Read, array, bool_of, count, object, str_of, text_if, texts};

/// The search `o` names, read before the rest so that a refusal of the rest still names what it refused.
pub fn search(o: &Map<String, Value>) -> Read<Search> {
    Ok(Search {
        sink: str_of(o, "sink")?,
        source: str_of(o, "source")?,
    })
}

/// The parked search `o` states.
pub fn read(o: &Map<String, Value>) -> Read<ParkedSearch> {
    let over = match str_of(o, "search")?.as_str() {
        "parked" => false,
        "over" => true,
        _ => return Err("`search` is neither `parked` nor `over`".to_owned()),
    };
    let route = match str_of(o, "attackerRoute")?.as_str() {
        "tried" => AttackerRoute::Tried,
        "none" => AttackerRoute::None,
        "open" => AttackerRoute::Open,
        w => return Err(format!("`attackerRoute` `{w}` is no state of a route")),
    };
    if over && route == AttackerRoute::Open {
        return Err("`search` is `over` while a route an attacker reaches is open".to_owned());
    }
    Ok(ParkedSearch {
        route,
        over,
        tried: count(o, "tried")?,
        reached: count(o, "reached")?,
        why: text_if(o, "why")?,
        missing: missing(o)?,
        sender_demand: sender_demand(o)?,
        policy_blocks: policy_blocks(o)?,
        delivery: delivery(o)?,
    })
}

/// The kinds of a `missing` entry (solver/attack.h's attack_missing).
const KINDS: [&str; 12] = [
    "state",
    "typed",
    "caller",
    "peer",
    "address",
    "input-arm",
    "absent-arm",
    "environment-arm",
    "held-arm",
    "unread-arm",
    "request-failed",
    "request-answered",
];

/// solve.h's `missing`: what the least demanding fire rested on, absent where nothing fired and never empty.
fn missing(o: &Map<String, Value>) -> Read<Vec<Missing>> {
    let Some(v) = o.get("missing") else {
        return Ok(vec![]);
    };
    let list = array(v, "missing")?;
    if list.is_empty() {
        return Err(
            "`missing` is an empty list: a fire resting on nothing is a finding".to_owned(),
        );
    }
    list.iter()
        .map(|m| {
            let m = object(m, "missing")?;
            let kind = str_of(m, "kind")?;
            if !KINDS.contains(&kind.as_str()) {
                return Err(format!(
                    "`missing.kind` `{kind}` is nothing a fire rests on"
                ));
            }
            let by = m.get("by").map_or(Ok(vec![]), |b| texts(b, "missing.by"))?;
            if kind != "state" && !by.is_empty() {
                return Err(format!("`missing.by` states who sets a `{kind}`"));
            }
            Ok(Missing {
                of: Assumption {
                    kind,
                    name: str_of(m, "name")?,
                },
                by,
            })
        })
        .collect()
}

/// solve.h's `senderDemand`: absent where no path pinned a sender, and neither it nor a list in it empty.
fn sender_demand(o: &Map<String, Value>) -> Read<Vec<Vec<SenderPin>>> {
    let Some(v) = o.get("senderDemand") else {
        return Ok(vec![]);
    };
    let filled = |v| {
        let list = array(v, "senderDemand")?;
        if list.is_empty() {
            return Err("`senderDemand` holds an empty list".to_owned());
        }
        Ok(list)
    };
    filled(v)?
        .iter()
        .map(|together| filled(together)?.iter().map(sender_pin).collect())
        .collect()
}

fn sender_pin(v: &Value) -> Read<SenderPin> {
    let o = object(v, "senderDemand")?;
    Ok(SenderPin {
        principal: str_of(o, "principal")?,
        equals: str_of(o, "equals")?,
        kind: str_of(o, "kind")?,
        loose: bool_of(o, "loose")?,
        subject: text_if(o, "subject")?,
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
        let mut v = serde_json::json!({"sink": "location", "source": "location.hash", "search": "parked", "attackerRoute": "tried",
                                       "tried": 2, "reached": 1});
        if let Some(b) = blocks {
            v["policyBlocks"] = b;
        }
        v.as_object().expect("an object").clone()
    }

    /// A path's senders stay together and paths stay apart; an empty list, a flat one or a pin without a member refuses
    /// the entry.
    #[test]
    fn a_parked_search_states_the_senders_each_path_needs_together() {
        let pin = |equals: &str| {
            serde_json::json!({"principal": "origin", "equals": equals, "kind": "string", "loose": false,
                               "subject": "origin"})
        };
        let of = |demand: Value| {
            let mut o = parked(None);
            o.insert("senderDemand".to_owned(), demand);
            read(&o).map(|p| {
                p.sender_demand
                    .iter()
                    .map(|t| t.iter().map(|p| p.equals.clone()).collect())
                    .collect::<Vec<Vec<String>>>()
            })
        };
        assert_eq!(
            of(serde_json::json!([[pin("a"), pin("b")], [pin("c")]])).expect("a demand"),
            [vec!["a", "b"], vec!["c"]]
        );
        assert!(
            read(&parked(None))
                .expect("a search")
                .sender_demand
                .is_empty()
        );
        let mut short = pin("a");
        short.as_object_mut().expect("an object").remove("equals");
        for bad in [
            serde_json::json!([]),
            serde_json::json!([[]]),
            serde_json::json!([pin("a")]),
            serde_json::json!([[short]]),
        ] {
            assert!(of(bad).is_err());
        }
    }

    /// A search with nothing left to try says so and why; another word in `search` refuses the entry.
    #[test]
    fn a_search_that_is_over_states_what_stopped_it() {
        let mut o = parked(None);
        assert!(!read(&o).expect("a search").over);
        o.insert("search".to_owned(), "over".into());
        o.insert("why".to_owned(), "source-encodes".into());
        let p = read(&o).expect("a search");
        assert_eq!((p.over, p.why.as_deref()), (true, Some("source-encodes")));
        o.insert("attackerRoute".to_owned(), "open".into());
        assert!(read(&o).is_err(), "nothing is over while a route is to try");
        o.insert("search".to_owned(), "parked".into());
        assert_eq!(read(&o).expect("a search").route, AttackerRoute::Open);
        o.insert("search".to_owned(), "done".into());
        assert!(read(&o).is_err());
    }

    /// A search whose payload ran on a path no attacker takes lists what that rested on; an empty list or a kind the
    /// engine never spells refuses the entry.
    #[test]
    fn a_search_states_what_its_fire_was_missing() {
        let of = |missing: Value| {
            let mut o = parked(None);
            o.insert("missing".to_owned(), missing);
            read(&o).map(|p| p.missing)
        };
        let state = serde_json::json!({"kind": "state", "name": "localStorage[\"k\"]"});
        let told = of(serde_json::json!([state])).expect("a list");
        assert_eq!(
            (told[0].of.kind.as_str(), told[0].of.name.as_str()),
            ("state", "localStorage[\"k\"]")
        );
        assert!(read(&parked(None)).expect("a search").missing.is_empty());
        let cookie =
            serde_json::json!([{"kind": "state", "name": "document.cookie", "by": ["plain-http"]}]);
        assert_eq!(of(cookie).expect("a list")[0].by, ["plain-http"]);
        for bad in [
            serde_json::json!([]),
            serde_json::json!([{"kind": "guess", "name": "x"}]),
            serde_json::json!([{"kind": "caller", "name": "x", "by": ["plain-http"]}]),
        ] {
            assert!(of(bad).is_err());
        }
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
