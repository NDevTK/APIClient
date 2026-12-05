//! A JavaScript entry point the engine stated (solver/entry_point.h's row, one line of qjs_record_take) read into
//! the solver panel's Entry points row. A member of another shape refuses the row.

use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{
    EntryRow, EntrySource, EntryValue, InputClass, Performer, RecordClass,
};
use serde_json::{Map, Value};

use crate::row_json::{Read, array, member, object, str_of, text, texts};

fn text_if(o: &Map<String, Value>, key: &str) -> Read<Option<String>> {
    o.get(key).map(|v| text(v, key)).transpose()
}

fn source(v: &Value) -> Read<EntrySource> {
    let o = object(v, "sources")?;
    let value = match str_of(o, "value")?.as_str() {
        "js" => EntryValue::Js(texts(member(o, "types")?, "types")?),
        "bytes" if !o.contains_key("types") => EntryValue::Bytes,
        "bytes" => return Err("a byte source states language types".to_owned()),
        other => return Err(format!("`value` is {other:?}, neither js nor bytes")),
    };
    Ok(EntrySource {
        name: str_of(o, "name")?,
        value,
    })
}

/// The row `o` stated, in `partition`; its identity is an entry point's.
pub fn read(partition: &str, identity: Identity, o: &Map<String, Value>) -> Read<EntryRow> {
    if identity.kind != Kind::Entry {
        return Err("an Entry points row whose identity is not an entry point's".to_owned());
    }
    let act = object(member(o, "act")?, "act")?;
    let kind = str_of(act, "kind")?;
    let by = match str_of(o, "by")?.as_str() {
        "attacker" => Performer::Attacker,
        "victim" => Performer::Victim,
        other => return Err(format!("`by` is {other:?}, neither attacker nor victim")),
    };
    if (by == Performer::Attacker) != (kind == "message") {
        return Err(format!("a {kind} act performed by the {by:?}"));
    }
    let route = text_if(act, "route")?;
    if route.is_some() != (kind == "message") {
        return Err(
            "a route stated on an act that is not a message, or none on a message".to_owned(),
        );
    }
    let route_refused = text_if(act, "routeRefused")?;
    if route_refused.is_some() != (route.as_deref() == Some("none")) {
        return Err(
            "a route refusal beside a route other than none, or none without one".to_owned(),
        );
    }
    let sources = array(member(o, "sources")?, "sources")?
        .iter()
        .map(source)
        .collect::<Read<Vec<_>>>()?;
    let paths = array(member(o, "paths")?, "paths")?
        .iter()
        .map(|p| {
            let p = array(p, "paths")?;
            if p.len() != sources.len() {
                return Err("a path states a class count other than the sources'".to_owned());
            }
            p.iter()
                .map(|c| {
                    let c = text(c, "paths")?;
                    InputClass::from_token(&c)
                        .ok_or_else(|| format!("a path's class `{c}` is none of the four"))
                })
                .collect()
        })
        .collect::<Read<Vec<_>>>()?;
    let listener = str_of(o, "listener")?;
    if listener.len() != 16
        || !listener
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err("`listener` is not 16 lower-case hex digits".to_owned());
    }
    Ok(EntryRow {
        partition: partition.to_owned(),
        identity,
        class: if sources.is_empty() {
            RecordClass::PlainApi
        } else {
            RecordClass::SecurityApi
        },
        act: kind,
        event_type: str_of(act, "type")?,
        target: str_of(act, "target")?,
        handler: text_if(act, "handler")?,
        listener,
        origin: str_of(o, "origin")?,
        by,
        route,
        route_refused,
        sources,
        paths,
    })
}
