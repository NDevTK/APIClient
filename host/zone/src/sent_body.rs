//! The bytes of a request body the page sent, read into the structure a recorded body states (apiclient_view::body), so
//! one form and one copy serve both. Every reading keeps what it cannot restate: a body whose structure would lose bytes
//! is one text, and one that is no text is its bytes. The bytes are the page's, so nothing here recurses to a depth or
//! asserts on them.

use apiclient_net_stack::base::json::json_reader::ABSOLUTE_MAX_DEPTH;
use apiclient_view::body::{Composed, Encoding, Leaf, LeafKind, MOST_NODES, Name, Node, NodeValue};
use apiclient_view::surface::{Body, BodyContent, Domain};
use apiclient_view::unknown::Span;
use mime_sniff::MimeType;

/// What the page wrote as a leaf: no part of it is an unknown.
fn leaf(kind: LeafKind, text: String) -> NodeValue {
    NodeValue::Leaf(Box::new(Leaf {
        kind,
        example_kind: None,
        spans: vec![Span::own(text)],
        domain: Domain::default(),
        others: Vec::new(),
    }))
}

fn node(depth: usize, name: Option<String>, value: NodeValue) -> Node {
    Node {
        depth,
        name: name.map(|text| Name {
            text,
            spans: Vec::new(),
        }),
        wire: None,
        member: None,
        packed: Vec::new(),
        may_be_text: None,
        value,
        is_open: false,
        submitter: false,
        filename: None,
        content_type: None,
    }
}

/// A cursor over JSON text (RFC 8259 §2 JSON Grammar).
struct Json<'a> {
    s: &'a str,
    at: usize,
}

impl Json<'_> {
    fn peek(&mut self) -> Option<u8> {
        let b = self.s.as_bytes();
        while matches!(b.get(self.at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
        b.get(self.at).copied()
    }

    fn take(&mut self, c: u8) -> Option<()> {
        (self.peek()? == c).then(|| self.at += 1)
    }

    fn hex4(&mut self) -> Option<u32> {
        let d = self.s.get(self.at..self.at + 4)?;
        if !d.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(d, 16).ok()
    }

    /// RFC 8259 §7 Strings. None also for an escaped lone surrogate, which no text states.
    fn string(&mut self) -> Option<String> {
        self.take(b'"')?;
        let mut out = String::new();
        loop {
            let c = self.s[self.at..].chars().next()?;
            self.at += c.len_utf8();
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = *self.s.as_bytes().get(self.at)?;
                    self.at += 1;
                    out.push(match e {
                        b'"' | b'\\' | b'/' => char::from(e),
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) {
                                self.s[self.at..].starts_with("\\u").then_some(())?;
                                self.at += 2;
                                let low = self.hex4()?;
                                (0xDC00..0xE000).contains(&low).then_some(())?;
                                u = 0x10000 + ((u - 0xD800) << 10) + (low - 0xDC00);
                            }
                            char::from_u32(u)?
                        }
                        _ => return None,
                    });
                }
                c if c < ' ' => return None,
                c => out.push(c),
            }
        }
    }

    fn digits(&mut self) -> Option<()> {
        let from = self.at;
        while self
            .s
            .as_bytes()
            .get(self.at)
            .is_some_and(u8::is_ascii_digit)
        {
            self.at += 1;
        }
        (self.at > from).then_some(())
    }

    /// RFC 8259 §6 Numbers, as it is spelled.
    fn number(&mut self) -> Option<String> {
        let from = self.at;
        let next = |j: &Self| j.s.as_bytes().get(j.at).copied();
        if next(self) == Some(b'-') {
            self.at += 1;
        }
        if next(self) == Some(b'0') {
            self.at += 1;
        } else {
            self.digits()?;
        }
        if next(self) == Some(b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(next(self), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(next(self), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        Some(self.s[from..self.at].to_owned())
    }

    fn scalar(&mut self) -> Option<NodeValue> {
        for (word, kind) in [
            ("true", LeafKind::Boolean),
            ("false", LeafKind::Boolean),
            ("null", LeafKind::Null),
        ] {
            if self.s[self.at..].starts_with(word) {
                self.at += word.len();
                return Some(leaf(kind, word.to_owned()));
            }
        }
        match self.peek()? {
            b'"' => self.string().map(|s| leaf(LeafKind::String, s)),
            _ => self.number().map(|s| leaf(LeafKind::Number, s)),
        }
    }
}

/// `s` as a JSON object or array, or None where it is neither, no text states what it holds, or it is more than is read into nodes.
fn json(s: &str) -> Option<Vec<Node>> {
    let mut j = Json { s, at: 0 };
    let mut nodes: Vec<Node> = Vec::new();
    // Each container that is open: its node, and whether it is an object.
    let mut open: Vec<(usize, bool)> = Vec::new();
    if !matches!(j.peek()?, b'{' | b'[') {
        return None;
    }
    loop {
        let name = match open.last() {
            Some((_, true)) => {
                j.peek()?;
                let n = j.string()?;
                j.take(b':')?;
                Some(n)
            }
            _ => None,
        };
        let depth = open.len();
        if depth > ABSOLUTE_MAX_DEPTH || nodes.len() == MOST_NODES {
            return None;
        }
        let c = j.peek()?;
        if let b'{' | b'[' = c {
            j.at += 1;
            let object = c == b'{';
            open.push((nodes.len(), object));
            let value = if object {
                NodeValue::Object(0)
            } else {
                NodeValue::Array(0)
            };
            nodes.push(node(depth, name, value));
            if !matches!(j.peek()?, b'}' | b']') {
                continue;
            }
        } else {
            let value = j.scalar()?;
            nodes.push(node(depth, name, value));
            count(&mut nodes, open.last());
        }
        // Every container that ends here, then the next member or the end of the text.
        loop {
            let Some(&(_, object)) = open.last() else {
                return j.peek().is_none().then_some(nodes);
            };
            let c = j.peek()?;
            j.at += 1;
            match c {
                b',' => break,
                b'}' if object => {}
                b']' if !object => {}
                _ => return None,
            }
            open.pop();
            count(&mut nodes, open.last());
        }
    }
}

/// One more node in the container that is open.
fn count(nodes: &mut [Node], open: Option<&(usize, bool)>) {
    let Some(&(k, _)) = open else { return };
    let (NodeValue::Object(n) | NodeValue::Array(n)) = &mut nodes[k].value else {
        unreachable!("only a container is open")
    };
    *n += 1;
}

/// `s` percent-decoded with `+` a space, or None where the bytes are no text.
fn form_decoded(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut k = 0;
    while k < b.len() {
        let hex = |c: u8| char::from(c).to_digit(16);
        let escape = (b[k] == b'%')
            .then(|| Some(hex(*b.get(k + 1)?)? * 16 + hex(*b.get(k + 2)?)?))
            .flatten();
        match (b[k], escape) {
            (_, Some(v)) => {
                out.push(u8::try_from(v).expect("two hex digits are a byte"));
                k += 2;
            }
            (b'+', None) => out.push(b' '),
            (c, None) => out.push(c),
        }
        k += 1;
    }
    String::from_utf8(out).ok()
}

/// `s` as a form's entries (URL §5.1 application/x-www-form-urlencoded parsing), or None where an entry's bytes are no
/// text, an entry has no `=`, which the serializer would add, or they are more than are read into nodes.
fn form(s: &str) -> Option<Vec<Node>> {
    let mut nodes = vec![node(0, None, NodeValue::Fields(0))];
    for entry in s.split('&') {
        if nodes.len() == MOST_NODES {
            return None;
        }
        let (name, value) = entry.split_once('=')?;
        let value = leaf(LeafKind::String, form_decoded(value)?);
        nodes.push(node(1, Some(form_decoded(name)?), value));
    }
    nodes[0].value = NodeValue::Fields(nodes.len() - 1);
    Some(nodes)
}

/// The body `bytes` sent under the `Content-Type` value `mime`: a form's entries under a form's type, a JSON object or
/// array whatever the type says, since a page that avoids a CORS preflight sends JSON as `text/plain`, else one text
/// where the bytes are UTF-8 with no control character but white space, else the bytes.
pub fn read(mime: Option<&str>, bytes: &[u8]) -> Body {
    let essence = mime
        .and_then(MimeType::parse)
        .map(|m| m.essence())
        .unwrap_or_default();
    let text = std::str::from_utf8(bytes)
        .ok()
        .filter(|s| !s.chars().any(|c| c.is_control() && !c.is_whitespace()));
    let structure = text.map(|s| {
        let entries = (essence == "application/x-www-form-urlencoded")
            .then(|| form(s))
            .flatten();
        let (encoding, nodes) = match entries {
            Some(n) => (Encoding::Form, n),
            None => match json(s) {
                Some(n) => (Encoding::Json, n),
                None => {
                    let one = leaf(LeafKind::String, s.to_owned());
                    (Encoding::Text, vec![node(0, None, one)])
                }
            },
        };
        BodyContent::Composed(Composed { encoding, nodes })
    });
    Body {
        mime: mime.map(str::to_owned),
        content: structure.unwrap_or_else(|| BodyContent::Sent(bytes.to_vec())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composed(mime: &str, s: &[u8]) -> Composed {
        match read(Some(mime), s).content {
            BodyContent::Composed(c) => c,
            BodyContent::Sent(b) => panic!("{b:?}"),
        }
    }

    /// Each node as `depth name=value`.
    fn spelled(c: &Composed) -> Vec<String> {
        c.nodes
            .iter()
            .map(|n| {
                let v = match &n.value {
                    NodeValue::Object(k) => format!("{{{k}}}"),
                    NodeValue::Array(k) => format!("[{k}]"),
                    NodeValue::Fields(k) => format!("({k})"),
                    NodeValue::Leaf(l) => {
                        format!("{:?} {}", l.kind, l.spans[0].text.as_deref().expect("text"))
                    }
                    other => unreachable!("a sent body is read as no {other:?}"),
                };
                let name = n.name.as_ref().map_or("", |m| m.text.as_str());
                format!("{} {name}={v}", n.depth)
            })
            .collect()
    }

    #[test]
    fn json_is_read_whatever_its_type_says() {
        let s = br#" [{"operationName":"A\n\u00e9\ud83d\ude00","v":{},"n":-1.50e+3,"id":12345678901234567890,"id":true},[],null] "#;
        let c = composed("text/plain;charset=UTF-8", s);
        assert_eq!(c.encoding, Encoding::Json);
        assert_eq!(
            spelled(&c),
            [
                "0 =[3]",
                "1 ={5}",
                "2 operationName=String A\n\u{e9}\u{1F600}",
                "2 v={0}",
                "2 n=Number -1.50e+3",
                "2 id=Number 12345678901234567890",
                "2 id=Boolean true",
                "1 =[0]",
                "1 =Null null",
            ]
        );
    }

    /// What is no JSON object or array, or holds what no text states, stays the text it is.
    #[test]
    fn other_text_is_one_text() {
        for s in [
            "",
            "12",
            "{",
            "[1,]",
            "{\"a\":1,}",
            "{\"a\" 1}",
            "[1}",
            "[1] 2",
            "[01]",
            "[1.]",
            "[-]",
            "[tru]",
            "[\"\\ud800\"]",
            "[\"\\x\"]",
            "[\"a\nb\"]",
            "{1:2}",
        ] {
            let c = composed("application/json", s.as_bytes());
            assert_eq!(c.encoding, Encoding::Text, "{s}");
            assert_eq!(spelled(&c), [format!("0 =String {s}")]);
        }
    }

    #[test]
    fn a_body_of_too_many_nodes_is_one_text() {
        let nested = |n: usize| "[".repeat(n) + &"]".repeat(n);
        let listed = |n: usize| format!("[1{}]", ",1".repeat(n - 2));
        let form = |n: usize| format!("a={}", "&a=".repeat(n - 2));
        let sent = "application/x-www-form-urlencoded";
        for (mime, of, most) in [
            (
                "",
                &nested as &dyn Fn(usize) -> String,
                ABSOLUTE_MAX_DEPTH + 1,
            ),
            ("", &listed, MOST_NODES),
            (sent, &form, MOST_NODES),
        ] {
            assert_eq!(composed(mime, of(most).as_bytes()).nodes.len(), most);
            assert_eq!(composed(mime, of(most + 1).as_bytes()).nodes.len(), 1);
        }
        assert_eq!(composed("", nested(200_000).as_bytes()).nodes.len(), 1);
    }

    #[test]
    fn a_form_states_its_entries() {
        let mime = "application/x-www-form-urlencoded; charset=utf-8";
        let c = composed(mime, b"data=a%2Bb+c&data=&%C3%A9=50%");
        assert_eq!(c.encoding, Encoding::Form);
        assert_eq!(
            spelled(&c),
            [
                "0 =(3)",
                "1 data=String a+b c",
                "1 data=String ",
                "1 \u{e9}=String 50%"
            ]
        );
        for s in [&b"a=%FF"[..], b"a", b"a=1&"] {
            assert_eq!(composed(mime, s).encoding, Encoding::Text);
        }
    }

    #[test]
    fn bytes_that_are_no_text_stay_bytes() {
        for s in [&b"\x00\x01"[..], b"\xff"] {
            assert!(matches!(read(None, s).content, BodyContent::Sent(_)));
        }
    }
}
