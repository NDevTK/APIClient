//! An endpoint record's `body` (solver/body_node.h) read into the panel's structure. It is input: a member of another
//! shape, or a list whose containers do not hold what they count, refuses the row with the reason.

use apiclient_view::body::{
    ByteSpan, Composed, Encoding, Leaf, LeafKind, Name, Node, NodeValue, Span, Unknown, Wire,
    WireKind,
};
use apiclient_view::surface::{Domain, Root};
use serde_json::{Map, Value};

use crate::api_row::domain;
use crate::row_json::{Read, array, bool_of, count, member, object, str_of, text_if, texts_if};

/// The unknown `o` names, or None for the page's own bytes.
fn unknown(o: &Map<String, Value>) -> Read<Option<Unknown>> {
    let root = match o.get("root") {
        None if !o.contains_key("attackerSource") && !o.contains_key("shape") => return Ok(None),
        None => return Err("a body span of the page's own states an unknown's members".to_owned()),
        Some(Value::Bool(false)) if !bool_of(o, "attackerSource")? => Root::Unsourced,
        Some(Value::String(r)) if bool_of(o, "attackerSource")? => Root::Attacker(r.clone()),
        Some(Value::String(r)) => Root::Other(r.clone()),
        Some(_) => return Err("a body span's `root` is not false or a string".to_owned()),
    };
    Ok(Some(Unknown {
        root,
        shape: str_of(o, "shape")?,
    }))
}

fn span(v: &Value) -> Read<Span> {
    let o = object(v, "spans")?;
    let s = Span {
        text: text_if(o, "text")?,
        unknown: unknown(o)?,
    };
    if s.text.is_none() && s.unknown.is_none() {
        return Err("a body span states neither a text nor an unknown".to_owned());
    }
    Ok(s)
}

fn spans(o: &Map<String, Value>, key: &str) -> Read<Vec<Span>> {
    array(member(o, key)?, key)?.iter().map(span).collect()
}

fn byte_span(v: &Value) -> Read<ByteSpan> {
    let o = object(v, "spans")?;
    let s = ByteSpan {
        length: count(o, "length")?,
        base64: text_if(o, "base64")?,
        unknown: unknown(o)?,
        domain: domain_of(o)?,
    };
    if s.base64.is_none() && s.unknown.is_none() {
        return Err("a body span states neither its bytes nor an unknown".to_owned());
    }
    Ok(s)
}

fn domain_of(o: &Map<String, Value>) -> Read<Domain> {
    o.get("domain")
        .map_or(Ok(Domain::default()), |d| domain(object(d, "domain")?))
}

fn leaf_kind(word: &str) -> Read<LeafKind> {
    Ok(match word {
        "string" => LeafKind::String,
        "number" => LeafKind::Number,
        "boolean" => LeafKind::Boolean,
        "null" => LeafKind::Null,
        "file" => LeafKind::File,
        "unknown" => LeafKind::Unknown,
        _ => {
            return Err(format!(
                "a body node's `type` `{word}` is none of its words"
            ));
        }
    })
}

fn wire(o: &Map<String, Value>) -> Read<Option<Wire>> {
    if o.contains_key("flags") {
        let flags = u8::try_from(count(o, "flags")?).map_err(|_| "`flags` passes a byte")?;
        return Ok(Some(Wire::Frame { flags }));
    }
    if !o.contains_key("field") {
        return Ok(None);
    }
    let number = u32::try_from(count(o, "field")?).map_err(|_| "`field` passes 32 bits")?;
    let kind = match str_of(o, "wire")?.as_str() {
        "varint" => WireKind::Varint,
        "i64" => WireKind::I64,
        "len" => WireKind::Len,
        "group" => WireKind::Group,
        "i32" => WireKind::I32,
        w => return Err(format!("a record's `wire` `{w}` is none of the five")),
    };
    Ok(Some(Wire::Field { number, kind }))
}

/// What a container's nodes are told apart by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Named,
    Items,
    Records,
    Frames,
}

fn held(n: &Node) -> Read<Held> {
    match (&n.name, &n.wire) {
        (Some(_), None) => Ok(Held::Named),
        (None, None) => Ok(Held::Items),
        (None, Some(Wire::Field { .. })) => Ok(Held::Records),
        (None, Some(Wire::Frame { .. })) => Ok(Held::Frames),
        (Some(_), Some(_)) => Err("a body's node has a name and a place on the wire".to_owned()),
    }
}

fn node(o: &Map<String, Value>, depth: usize) -> Read<Node> {
    let members = || {
        usize::try_from(count(o, "members")?).map_err(|_| "`members` passes an address".to_owned())
    };
    let value = match str_of(o, "type")?.as_str() {
        "object" => NodeValue::Object(members()?),
        "array" => NodeValue::Array(members()?),
        "fields" => NodeValue::Fields(members()?),
        "message" => NodeValue::Message(members()?),
        "frames" => NodeValue::Frames(members()?),
        "bytes" => NodeValue::Bytes(
            array(member(o, "spans")?, "spans")?
                .iter()
                .map(byte_span)
                .collect::<Read<_>>()?,
        ),
        word => NodeValue::Leaf(Box::new(Leaf {
            kind: leaf_kind(word)?,
            example_kind: text_if(o, "exampleType")?
                .map(|w| leaf_kind(&w))
                .transpose()?,
            spans: spans(o, "spans")?,
            domain: domain_of(o)?,
            others: texts_if(o, "others")?,
        })),
    };
    Ok(Node {
        depth,
        name: match text_if(o, "name")? {
            None => None,
            Some(text) => Some(Name {
                text,
                spans: if o.contains_key("nameSpans") {
                    spans(o, "nameSpans")?
                } else {
                    Vec::new()
                },
            }),
        },
        wire: wire(o)?,
        member: text_if(o, "member")?,
        packed: texts_if(o, "packed")?,
        may_be_text: text_if(o, "text")?,
        value,
        submitter: o.contains_key("submitter") && bool_of(o, "submitter")?,
        filename: text_if(o, "filename")?,
        content_type: text_if(o, "contentType")?,
    })
}

pub fn read(v: &Value) -> Read<Composed> {
    let o = object(v, "body")?;
    let encoding = match str_of(o, "encoding")?.as_str() {
        "json" => Encoding::Json,
        "form" => Encoding::Form,
        "multipart" => Encoding::Multipart,
        "text" => Encoding::Text,
        "bytes" => Encoding::Bytes,
        "protobuf" => Encoding::Protobuf,
        "grpc" => Encoding::Grpc,
        "grpc-text" => Encoding::GrpcText,
        w => return Err(format!("a body's `encoding` `{w}` is none of the eight")),
    };
    // Each container still open: how many nodes it still holds, and what they are told apart by.
    let mut open: Vec<(usize, Held)> = Vec::new();
    let mut nodes: Vec<Node> = Vec::new();
    for v in array(member(o, "nodes")?, "nodes")? {
        if !nodes.is_empty() && open.is_empty() {
            return Err("a body states a node past its last container's".to_owned());
        }
        let n = node(object(v, "nodes")?, open.len())?;
        let by = open.last_mut().map_or(Held::Items, |(left, by)| {
            *left -= 1;
            *by
        });
        if by != held(&n)? {
            return Err("a body's node is told apart as its container's are not".to_owned());
        }
        match n.value {
            NodeValue::Object(k) | NodeValue::Fields(k) => open.push((k, Held::Named)),
            NodeValue::Array(k) => open.push((k, Held::Items)),
            NodeValue::Message(k) => open.push((k, Held::Records)),
            NodeValue::Frames(k) => open.push((k, Held::Frames)),
            NodeValue::Leaf(_) | NodeValue::Bytes(_) => {}
        }
        while open.last().is_some_and(|(left, _)| *left == 0) {
            open.pop();
        }
        nodes.push(n);
    }
    if nodes.is_empty() || !open.is_empty() {
        return Err("a body's container holds fewer nodes than it counts".to_owned());
    }
    Ok(Composed { encoding, nodes })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Read<Composed> {
        read(&serde_json::from_str(s).expect("the test's text is JSON"))
    }

    #[test]
    fn nodes_stand_at_their_depth() {
        let b = parse(
            r#"{"encoding":"json","nodes":[{"type":"object","members":3},
                {"name":"tags","type":"array","members":2},{"type":"array","members":0},
                {"type":"string","spans":[{"text":"a"}]},
                {"name":"role","type":"unknown","exampleType":"string","domain":{"excludes":["x"]},
                 "spans":[{"text":"admin","root":"reply","attackerSource":false,"shape":"{r}.role"}],"others":["b"]},
                {"name":"n","type":"number","spans":[{"root":"location.hash","attackerSource":true,"shape":"{h}"}]}]}"#,
        )
        .expect("it reads");
        let depths: Vec<usize> = b.nodes.iter().map(|n| n.depth).collect();
        assert_eq!(depths, [0, 1, 2, 2, 1, 1]);
        let NodeValue::Leaf(role) = &b.nodes[4].value else {
            panic!("a leaf")
        };
        assert_eq!(role.domain.excludes, ["x"]);
        assert_eq!(role.example_kind, Some(LeafKind::String));
        assert_eq!(
            role.spans[0].unknown.as_ref().map(|u| &u.root),
            Some(&Root::Other("reply".to_owned()))
        );
    }

    #[test]
    fn a_list_that_is_no_tree_is_refused() {
        for nodes in [
            "",
            r#"{"type":"object","members":1}"#,
            r#"{"type":"null","spans":[]},{"type":"null","spans":[]}"#,
            r#"{"type":"object","members":1},{"type":"null","spans":[]}"#,
            r#"{"type":"array","members":1},{"name":"a","type":"null","spans":[]}"#,
            r#"{"type":"string","spans":[{}]}"#,
            r#"{"type":"string","spans":[{"text":"a","shape":"{x}"}]}"#,
        ] {
            assert!(
                parse(&format!(r#"{{"encoding":"json","nodes":[{nodes}]}}"#)).is_err(),
                "{nodes}"
            );
        }
    }
}
