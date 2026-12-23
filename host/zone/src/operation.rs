//! The operations a request the page sent states, as solver/operation.h states them of a record: GraphQL over HTTP's
//! `operationName`, else the name of the one operation its `query` document defines, else
//! `extensions.persistedQuery.sha256Hash`; and JSON-RPC 2.0's `method`; for each request of a batch.

use apiclient_view::body::{Composed, LeafKind, Node, NodeValue};
use apiclient_view::endpoint::Operation;

fn members(n: &Node) -> usize {
    match n.value {
        NodeValue::Object(k)
        | NodeValue::Array(k)
        | NodeValue::Fields(k)
        | NodeValue::Message(k)
        | NodeValue::Frames(k) => k,
        NodeValue::Leaf(_) | NodeValue::Bytes(_) => 0,
    }
}

/// What the container at `at` holds, by their places.
fn items(nodes: &[Node], at: usize) -> Vec<usize> {
    let depth = nodes[at].depth + 1;
    let own = nodes[at + 1..].iter().take_while(|n| n.depth >= depth);
    let direct = own.enumerate().filter(|(_, n)| n.depth == depth);
    let v: Vec<usize> = direct.map(|(k, _)| at + 1 + k).collect();
    debug_assert_eq!(
        v.len(),
        members(&nodes[at]),
        "a container holds what it says"
    );
    v
}

/// The value of the member `name` of the object at `at`, the last one of it as a JSON parse takes it.
fn get(nodes: &[Node], at: usize, name: &str) -> Option<usize> {
    if matches!(nodes[at].value, NodeValue::Array(_)) {
        return None;
    }
    let named = |k: &usize| nodes[*k].name.as_ref().is_some_and(|m| m.text == name);
    items(nodes, at).into_iter().rfind(named)
}

fn text<'a>(nodes: &'a [Node], at: usize, name: &str) -> Option<&'a str> {
    match &nodes[get(nodes, at, name)?].value {
        NodeValue::Leaf(l) => match (l.kind, &l.spans[..]) {
            (LeafKind::String, [one]) => one.text.as_deref(),
            _ => None,
        },
        _ => None,
    }
    .filter(|s| !s.is_empty())
}

/// `s` past the string it begins with (GraphQL §2.9.4 String Value).
fn past_string(s: &str) -> &str {
    if let Some(block) = s.strip_prefix("\"\"\"") {
        let mut from = 0;
        while let Some(k) = block[from..].find("\"\"\"") {
            let end = from + k;
            if !block[..end].ends_with('\\') {
                return &block[end + 3..];
            }
            from = end + 3;
        }
        return "";
    }
    let mut escaped = false;
    for (k, c) in s.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' | '\n' => return &s[k + 1..],
            _ => {}
        }
    }
    ""
}

/// `s` past what GraphQL §2.1 ignores between tokens.
fn past_ignored(mut s: &str) -> &str {
    loop {
        let t = s.trim_start_matches([' ', '\t', '\r', '\n', ',', '\u{FEFF}']);
        match t.strip_prefix('#') {
            Some(c) => s = &c[c.find(['\r', '\n']).unwrap_or(c.len())..],
            None => return t,
        }
    }
}

/// The name of the one operation the document `s` defines (GraphQL §2.3 Operations), or None where it defines none,
/// several, or one with no name.
fn document_operation(mut s: &str) -> Option<&str> {
    let mut found: Option<&str> = None;
    let (mut operations, mut depth) = (0, 0i64);
    // Whether a fragment's definition is being read, whose selection set is no operation's.
    let mut fragment = false;
    loop {
        s = past_ignored(s);
        let Some(c) = s.chars().next() else { break };
        if c == '"' {
            s = past_string(s);
            continue;
        }
        if depth == 0 && c.is_ascii_alphabetic() {
            let end = s
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(s.len());
            let (word, rest) = s.split_at(end);
            s = rest;
            match word {
                _ if fragment => {}
                "query" | "mutation" | "subscription" => {
                    operations += 1;
                    s = past_ignored(s);
                    let end = s
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .unwrap_or(s.len());
                    found = Some(&s[..end]);
                    s = &s[end..];
                }
                "fragment" => fragment = true,
                _ => {}
            }
            continue;
        }
        match c {
            '{' | '(' => {
                if c == '{' && depth == 0 && operations == 0 && !fragment {
                    operations = 1;
                }
                depth += 1;
            }
            '}' | ')' => {
                depth -= 1;
                fragment &= !(c == '}' && depth == 0);
            }
            _ => {}
        }
        s = &s[c.len_utf8()..];
    }
    found.filter(|n| operations == 1 && !n.is_empty())
}

fn of_request(nodes: &[Node], at: usize) -> Option<Operation> {
    let named = |member: &str, value: &str| Operation {
        member: member.to_owned(),
        value: value.to_owned(),
    };
    if let Some(n) = text(nodes, at, "operationName") {
        return Some(named("operationName", n));
    }
    if let Some(n) = text(nodes, at, "query").and_then(document_operation) {
        return Some(named("query", n));
    }
    let persisted = get(nodes, at, "extensions").and_then(|x| get(nodes, x, "persistedQuery"));
    if let Some(n) = persisted.and_then(|p| text(nodes, p, "sha256Hash")) {
        return Some(named("sha256Hash", n));
    }
    text(nodes, at, "jsonrpc")
        .filter(|v| *v == "2.0")
        .and_then(|_| text(nodes, at, "method"))
        .map(|m| named("method", m))
}

/// An operation a request states, and the requests of its batch that state it, by their places among the body's nodes;
/// none where the request is no batch.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stated {
    pub operation: Operation,
    pub items: Vec<usize>,
}

/// The operations of a request whose body is `body` and whose query's params are `query`, each once, by value and then
/// member.
pub fn of(body: Option<&Composed>, query: &[(&str, &str)]) -> Vec<Stated> {
    let mut found: Vec<Stated> = Vec::new();
    let mut state = |operation: Operation, item: Option<usize>| match found
        .iter_mut()
        .find(|s| s.operation == operation)
    {
        Some(s) => s.items.extend(item),
        None => found.push(Stated {
            operation,
            items: item.into_iter().collect(),
        }),
    };
    if let Some(nodes) = body.map(|b| b.nodes.as_slice()) {
        if matches!(nodes[0].value, NodeValue::Array(_)) {
            for k in items(nodes, 0) {
                if let Some(o) = of_request(nodes, k) {
                    state(o, Some(k));
                }
            }
        } else if let Some(o) = of_request(nodes, 0) {
            state(o, None);
        }
    }
    for (n, v) in query {
        if *n == "operationName" && !v.is_empty() {
            let (member, value) = ((*n).to_owned(), (*v).to_owned());
            state(Operation { member, value }, None);
        }
    }
    let by = |s: &Stated| (s.operation.value.clone(), s.operation.member.clone());
    found.sort_by_key(by);
    found
}

/// The batch `body` with `keep` alone of its requests, and how many it held beside them.
pub fn alone(body: &Composed, keep: &[usize]) -> (Composed, usize) {
    let all = items(&body.nodes, 0);
    let mut nodes = vec![Node {
        value: NodeValue::Array(keep.len()),
        ..body.nodes[0].clone()
    }];
    for &k in keep {
        nodes.push(body.nodes[k].clone());
        let held = body.nodes[k + 1..].iter();
        nodes.extend(held.take_while(|n| n.depth > body.nodes[k].depth).cloned());
    }
    let encoding = body.encoding;
    (Composed { encoding, nodes }, all.len() - keep.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sent_body;
    use apiclient_view::surface::BodyContent;

    #[test]
    fn a_document_names_its_one_operation() {
        for (document, name) in [
            (
                "query Foo($query: String = \"}\", $m: X = {a:1}) { a(b:\"{\") { c } }",
                Some("Foo"),
            ),
            (
                "# c\nfragment F on T { a { b } } mutation Bar @d(x:1) { c }",
                Some("Bar"),
            ),
            ("subscription S{a} fragment Z on Q{b}", Some("S")),
            ("query A{a} query B{b}", None),
            ("{ a }", None),
            ("query { a }", None),
            ("shoes", None),
            ("mutation", None),
            ("", None),
        ] {
            assert_eq!(document_operation(document), name, "{document}");
        }
    }

    #[test]
    fn a_body_states_its_operations() {
        let of_body = |s: &str| -> Vec<(String, String)> {
            let BodyContent::Composed(c) = sent_body::read(None, s.as_bytes()).content else {
                panic!("a text")
            };
            let ops = of(Some(&c), &[]);
            let of = |s: Stated| (s.operation.member, s.operation.value);
            ops.into_iter().map(of).collect()
        };
        let one = |m: &str, v: &str| (m.to_owned(), v.to_owned());
        assert_eq!(
            of_body(
                r#"[{"operationName":"B","variables":{"operationName":"no"}},{"extensions":{"persistedQuery":{"version":1,"sha256Hash":"aa"}}},{"operationName":"B"}]"#
            ),
            [one("operationName", "B"), one("sha256Hash", "aa")]
        );
        assert_eq!(
            of_body(r#"{"operationName":"","query":"query Q{a}"}"#),
            [one("query", "Q")]
        );
        assert_eq!(
            of_body(r#"{"jsonrpc":"2.0","method":"eth_call","params":[]}"#),
            [one("method", "eth_call")]
        );
        for none in [r#"{"method":"GET"}"#, r#"{"query":"shoes"}"#, "[]", "a"] {
            assert!(of_body(none).is_empty(), "{none}");
        }
        assert_eq!(of(None, &[("operationName", "Z")])[0].operation.value, "Z");
    }
}
