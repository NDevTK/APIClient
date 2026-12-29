//! What the JSON of a body says of its fields beside its own words: a list whose items are fields by their places, and a text that is JSON itself.
//!
//! Google's pages write a Protocol Buffers message as a list (`application/json+protobuf`): the item at `i` is the field `i + 1`, `null` is a field
//! that is not set, and an object at the end has further fields by their numbers. The same stands under other types, in a form's entry and in texts
//! within such lists, so the value decides and not the type alone.
//!
//! A list is read by its places where one of its items is `null` or two are of different kinds, and as many of one field where they are alike: a
//! heuristic, with evidence of 2026-12-29. In the JSON of 5 answers of airbnb.com and 3 of google.com 59 of 641 lists with two items or more were so,
//! and in each the place said what the item is. Against it: 11 of 452 lists in the documents of four published APIs (two of Airflow, crates.io,
//! Directus) take items of two kinds. In a message each list that stands in a list of like ones is a message too, since no field of one is many lists
//! (protobuf.dev, "Specifying Field Cardinality"). Two requests of one endpoint that disagree are both read by their places (`RecordStore`).
//!
//! Residual. Not covered: a text of JSON that `JSON.stringify()` writes otherwise, as one with spaces or with `\u003d`, and one with a part of which
//! no text is known. The next diff builds: the page's own spelling between the values. Absence shows as: a field with `[[` at its beginning.

use std::collections::BTreeSet;

use apiclient_view::body::{Composed, Encoding, LeafKind, MOST_NODES, Node, NodeValue, Wire};
use apiclient_view::surface::{Body, BodyContent};

use crate::sent_body::json_of;

/// The names that lead to a node, each a `step`.
pub type Way = Vec<String>;

/// What a node adds to the way of what holds it: a field its number, a member its name, and any item of a list the same. None for one that is what
/// the holder is.
pub fn step(node: &Node) -> Option<String> {
    match (node.wire, &node.name) {
        (Some(Wire::Within), _) => None,
        (Some(Wire::Place { number } | Wire::Field { number, .. }), _) => Some(number.to_string()),
        (_, Some(name)) => Some(name.text.clone()),
        _ => Some("[]".to_owned()),
    }
}

/// The way of each node, in their order.
pub fn ways(nodes: &[Node]) -> impl Iterator<Item = Way> {
    let mut around: Vec<Way> = Vec::new();
    nodes.iter().map(move |node| {
        around.truncate(node.depth);
        // The body itself has none.
        let own = around.last().and_then(|_| step(node));
        let before = around.last().into_iter().flatten().cloned();
        let way: Way = before.chain(own).collect();
        around.push(way.clone());
        way
    })
}

/// Whether nothing stands in this field of a message.
pub fn is_unset(node: &Node) -> bool {
    let is_null = |of: &NodeValue| matches!(of, NodeValue::Leaf(leaf) if leaf.kind == LeafKind::Null && leaf.spans.iter().all(|of| of.unknown.is_none()));
    matches!(node.wire, Some(Wire::Place { .. })) && is_null(&node.value)
}

/// The lists that are read by their places.
pub fn laid(nodes: &[Node]) -> BTreeSet<Way> {
    let mut all = BTreeSet::new();
    for (at, way) in ways(nodes).enumerate().skip(1) {
        let is_first = matches!(nodes[at - 1].value, NodeValue::Array(_));
        if is_first && matches!(nodes[at].wire, Some(Wire::Place { .. })) {
            all.insert(way[..way.len() - 1].to_vec());
        }
    }
    all
}

/// Opens the texts of the body that are JSON, and reads its lists.
pub fn read(body: &mut Body) {
    let is_message = body.mime.as_ref().is_some_and(|of| {
        let of = of.split(';').next().unwrap_or_default().trim();
        of.eq_ignore_ascii_case("application/json+protobuf")
    });
    let BodyContent::Composed(of) = &mut body.content else {
        return;
    };
    if matches!(
        of.encoding,
        Encoding::Json | Encoding::Form | Encoding::Multipart
    ) {
        opens(&mut of.nodes);
        let mut known = BTreeSet::new();
        if is_message && matches!(of.nodes[0].value, NodeValue::Array(_)) {
            known.insert(Way::new());
        }
        lays(of, &known);
    }
}

/// Each text that is an object or a list with something in it is what it says.
fn opens(nodes: &mut Vec<Node>) {
    let mut rest: Vec<Node> = std::mem::take(nodes);
    rest.reverse();
    while let Some(node) = rest.pop() {
        let NodeValue::Leaf(leaf) = &node.value else {
            nodes.push(node);
            continue;
        };
        let room = MOST_NODES.saturating_sub(nodes.len() + rest.len() + 1);
        let is_text = leaf.kind == LeafKind::String && leaf.others.is_empty();
        let own = is_text.then(|| json_of(&leaf.spans)).flatten();
        let own = own.filter(|own| (2..=room).contains(&own.len()));
        let Some(mut own) = own else {
            nodes.push(node);
            continue;
        };
        let depth = node.depth + 1;
        own.iter_mut().for_each(|of| of.depth += depth);
        own[0].wire = Some(Wire::Within);
        nodes.push(Node {
            value: NodeValue::Quoted,
            ..node
        });
        rest.extend(own.into_iter().rev());
    }
}

/// What the items of a list are, one bit for each kind.
fn kind(of: &Node) -> u8 {
    let of = match &of.value {
        NodeValue::Leaf(leaf) => match leaf.kind {
            LeafKind::Unknown => leaf.example_kind.unwrap_or(LeafKind::Unknown),
            kind => kind,
        },
        NodeValue::Quoted | NodeValue::Bytes(_) => LeafKind::String,
        NodeValue::Array(_) | NodeValue::Frames(_) => return 1,
        NodeValue::Object(_) | NodeValue::Fields(_) | NodeValue::Message(_) => return 2,
    };
    match of {
        LeafKind::Null => 4,
        LeafKind::Number => 8,
        LeafKind::Boolean => 16,
        LeafKind::String | LeafKind::File => 32,
        // It may be of any.
        LeafKind::Json | LeafKind::Unknown => 0,
    }
}

/// The numbers of the fields that an object at the end of a message holds.
fn numbers(names: &[Option<&str>]) -> Option<Vec<u32>> {
    let number = |name: &Option<&str>| {
        let name = name.filter(|name| !name.starts_with('0'))?;
        let is_one = name.bytes().all(|of| of.is_ascii_digit());
        is_one.then(|| name.parse().ok()).flatten()
    };
    let all: Option<Vec<u32>> = names.iter().map(number).collect();
    all.filter(|all| !all.is_empty())
}

/// Reads those lists by their places that say they are messages, and those that `known` has: whether that changed the body.
pub fn lays(body: &mut Composed, known: &BTreeSet<Way>) -> bool {
    let nodes = &mut body.nodes;
    // The nodes that each one holds, and the way as it is with what was read by then.
    let mut held: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut around: Vec<usize> = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        around.truncate(node.depth);
        if let Some(holder) = around.last() {
            held[*holder].push(at);
        }
        around.push(at);
    }
    let mut ways: Vec<Way> = Vec::new();
    let mut around: Vec<usize> = Vec::new();
    // Whether each stands in a message.
    let mut is_within = vec![false; nodes.len()];
    let mut is_changed = false;
    for at in 0..nodes.len() {
        around.truncate(nodes[at].depth);
        let own = around.last().and_then(|_| step(&nodes[at]));
        let before = around.last().map(|holder| ways[*holder].clone());
        ways.push(before.into_iter().flatten().chain(own).collect());
        let is_item = |holder: &usize| {
            let is_many = matches!(nodes[*holder].value, NodeValue::Array(_));
            is_within[*holder] && is_many && nodes[at].wire.is_none()
        };
        // No field of a message has lists many times: each of these is a message.
        let is_message = around.last().is_some_and(is_item);
        is_within[at] = around.last().is_some_and(|holder| is_within[*holder]);
        around.push(at);
        let items = &held[at];
        let is_laid = items
            .first()
            .is_some_and(|first| matches!(nodes[*first].wire, Some(Wire::Place { .. })));
        is_within[at] |= is_laid;
        if !matches!(nodes[at].value, NodeValue::Array(_)) || is_laid || items.is_empty() {
            continue;
        }
        let kinds = items.iter().fold(0, |all, item| all | kind(&nodes[*item]));
        let is_one = is_message || kinds & 4 != 0 || kinds.count_ones() > 1;
        if !is_one && !known.contains(&ways[at]) {
            continue;
        }
        (is_changed, is_within[at]) = (true, true);
        for (number, item) in (1..).zip(items) {
            nodes[*item].wire = Some(Wire::Place { number });
        }
        let last = *items.last().expect("it has some");
        if items.len() < 2 || !matches!(nodes[last].value, NodeValue::Object(_)) {
            continue;
        }
        let names = held[last]
            .iter()
            .map(|of| nodes[*of].name.as_ref().map(|of| &of.text[..]));
        if let Some(numbers) = numbers(&names.collect::<Vec<_>>()) {
            nodes[last].wire = Some(Wire::Within);
            for (number, member) in numbers.into_iter().zip(&held[last]) {
                nodes[*member].wire = Some(Wire::Place { number });
            }
        }
    }
    is_changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sent_body;

    /// Each field of a body with what stands there, a text in quotes.
    fn fields(mime: &str, text: &str) -> Vec<String> {
        let body = sent_body::read(Some(mime), text.as_bytes());
        let BodyContent::Composed(body) = body.content else {
            panic!("it is a text")
        };
        let all = body.nodes.iter().zip(ways(&body.nodes));
        let all = all.filter(|(node, _)| !is_unset(node));
        let said = all.filter_map(|(node, way)| match &node.value {
            NodeValue::Leaf(leaf) => {
                let text = leaf.spans[0].text.as_deref()?;
                let quote = if leaf.kind == LeafKind::String {
                    "\""
                } else {
                    ""
                };
                Some(format!("{}={quote}{text}{quote}", way.join(".")))
            }
            _ => None,
        });
        said.collect()
    }

    #[test]
    fn a_message_is_read_by_its_places() {
        let sent =
            r#"[538,"https://a.test/",null,"en",[null,[1,2],["x",true]],{"30":"last","101":[7]}]"#;
        let wanted = [
            "1=538",
            "2=\"https://a.test/\"",
            "4=\"en\"",
            "5.2.[]=1",
            "5.2.[]=2",
            "5.3.1=\"x\"",
            "5.3.2=true",
            "30=\"last\"",
            "101.[]=7",
        ];
        for mime in [
            "application/json+protobuf",
            "application/x-www-form-urlencoded",
            "text/plain",
        ] {
            assert_eq!(fields(mime, sent), wanted, "{mime}");
        }
        // A list of lists in a message is many messages.
        let sent = r#"[null,[["k","1"],["l","2"]]]"#;
        let wanted = [
            r#"2.[].1="k""#,
            r#"2.[].2="1""#,
            r#"2.[].1="l""#,
            r#"2.[].2="2""#,
        ];
        assert_eq!(fields("", sent), wanted);
        // The type says it where the value does not.
        assert_eq!(fields("application/json+protobuf", "[1,2]"), ["1=1", "2=2"]);
    }

    #[test]
    fn what_is_many_of_one_stays_one_field() {
        for (sent, wanted) in [
            ("[1,2]", &["[]=1", "[]=2"][..]),
            (r#"{"ids":["a","b"]}"#, &["ids.[]=\"a\"", "ids.[]=\"b\""]),
            (r#"[{"5":1},{"5":2}]"#, &["[].5=1", "[].5=2"]),
            ("[[1,2],[3]]", &["[].[]=1", "[].[]=2", "[].[]=3"]),
            (
                r#"{"in":[["k",1],["l",2]]}"#,
                &["in.[].1=\"k\"", "in.[].2=1", "in.[].1=\"l\"", "in.[].2=2"],
            ),
        ] {
            assert_eq!(fields("application/json", sent), wanted, "{sent}");
        }
    }

    /// As Google's `batchexecute` has it, and only where it is written back as it was.
    #[test]
    fn a_text_that_is_json_is_opened() {
        let form = |text: &str| {
            let body = format!("f.req={}&at=x", url::form::encoded(text));
            fields("application/x-www-form-urlencoded", &body)
        };
        assert_eq!(
            form(r#"[[["name","[\"a\\\"b\",[5]]",null,"generic"]]]"#),
            [
                "f.req.[].[].1=\"name\"",
                "f.req.[].[].2.1=\"a\"b\"",
                "f.req.[].[].2.2.[]=5",
                "f.req.[].[].4=\"generic\"",
                "at=\"x\"",
            ]
        );
        for text in ["[1, 2]", r#"["\u003d"]"#, "[]", "{}", "[1"] {
            assert_eq!(
                form(text),
                [format!("f.req=\"{text}\""), "at=\"x\"".to_owned()]
            );
        }
    }

    /// The part of an unknown stays one within the text, and one in which nothing stands is there too.
    #[test]
    fn a_text_of_json_says_what_each_part_was_read_from() {
        use apiclient_view::unknown::{Span, Unknown};
        let read = |text: &str| Span {
            text: Some(text.to_owned()),
            unknown: Some(Unknown::default()),
            ..Span::default()
        };
        let spans = [
            Span::own(r#"["a-"#),
            read(r#"x\"y"#),
            Span::own(r#"-b",""#),
            read(""),
            Span::own("\","),
            read("12"),
            Span::own("]"),
        ];
        let nodes = json_of(&spans).expect("it is JSON");
        let parts = nodes[1..].iter().map(|node| match &node.value {
            NodeValue::Leaf(leaf) => leaf.spans.clone(),
            other => panic!("{other:?}"),
        });
        let wanted = [
            vec![Span::own("a-"), read("x\"y"), Span::own("-b")],
            vec![read("")],
            vec![read("12")],
        ];
        assert_eq!(parts.collect::<Vec<_>>(), wanted);
    }
}
