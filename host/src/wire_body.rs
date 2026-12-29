//! A Protocol Buffers message, or gRPC's length-prefixed messages, written as bytes from the structure an endpoint record
//! states of one: what a person's edit of a field is sent as, and what a copied request carries.

use apiclient_view::body::{ByteSpan, Composed, Node, NodeValue, Wire, WireKind};

/// What a node adds to the name of what holds it: a field of a message its number, with the member the page read its value from, and any other its own
/// name. None for one that has none.
pub fn label(n: &Node) -> Option<String> {
    match (n.wire, &n.member) {
        (Some(Wire::Field { number, .. } | Wire::Place { number }), Some(m)) => {
            Some(format!("{FIELD}{number} {m}"))
        }
        (Some(Wire::Field { number, .. } | Wire::Place { number }), None) => {
            Some(format!("{FIELD}{number}"))
        }
        (Some(Wire::Within), _) => None,
        _ => n.name.as_ref().map(|name| name.text.clone()),
    }
}

/// Before the number of a field, which nothing else would say that it is.
const FIELD: &str = "field ";

/// The labels on the way to a field as one name: `user.name`, `field 6.1`, `f.req field 2.1`.
pub fn joined<'l>(labels: impl Iterator<Item = &'l str>) -> String {
    let mut out = String::new();
    let mut is_field = false;
    for label in labels.filter(|label| !label.is_empty()) {
        let number = label.strip_prefix(FIELD);
        match (out.is_empty(), number) {
            (true, _) => out.push_str(label),
            (false, Some(number)) if is_field => out.extend([".", number]),
            (false, Some(_)) => out.extend([" ", label]),
            (false, None) => out.extend([".", label]),
        }
        is_field = number.is_some();
    }
    out
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v > 0x7f {
        out.push(u8::try_from(v & 0x7f).expect("seven bits are a byte") | 0x80);
        v >>= 7;
    }
    out.push(u8::try_from(v).expect("seven bits are a byte"));
}

/// A node of bytes with the numbers that they are should they be a packed list of them (protobuf.dev, "Packed Repeated Fields"), or with the one
/// that those of a fixed length are.
pub fn with_readings(node: Node) -> Node {
    let (NodeValue::Bytes(spans), Some(Wire::Field { kind, .. })) = (&node.value, node.wire) else {
        return node;
    };
    let bytes = bytes_of(spans).unwrap_or_default();
    // A number that a float spells in a few digits is one, and any other bytes an integer.
    let packed = match kind {
        WireKind::I32 => bytes.first_chunk().map(|of| {
            let float = f32::from_le_bytes(*of);
            let is_float = float == 0.0 || (1e-6..1e9).contains(&float.abs());
            vec![if is_float {
                float.to_string()
            } else {
                i32::from_le_bytes(*of).to_string()
            }]
        }),
        WireKind::I64 => bytes.first_chunk().map(|of| {
            let float = f64::from_le_bytes(*of);
            let is_float = float == 0.0 || (1e-9..1e15).contains(&float.abs());
            vec![if is_float {
                float.to_string()
            } else {
                i64::from_le_bytes(*of).to_string()
            }]
        }),
        _ => varints(&bytes),
    };
    Node {
        packed: packed.unwrap_or_default(),
        ..node
    }
}

/// The numbers that the bytes are, all of them, one behind the other.
fn varints(bytes: &[u8]) -> Option<Vec<String>> {
    let is_last = |byte: &u8| *byte < 0x80;
    let number = |of: &[u8]| {
        let mut all: u128 = 0;
        for (i, byte) in of.iter().enumerate().take(10) {
            all |= u128::from(byte & 0x7F) << (7 * i);
        }
        let is_one = of.len() <= 10 && is_last(of.last()?);
        let value = u64::try_from(all).ok().filter(|_| is_one)?;
        Some(value.cast_signed().to_string())
    };
    bytes.split_inclusive(is_last).map(number).collect()
}

/// The number a VARINT record is written as: an unsigned one, a negative one in two's complement as an `int64` writes it,
/// or a boolean. None for any other text.
pub fn number(text: &str) -> Option<u64> {
    match text.trim() {
        "true" => Some(1),
        "false" => Some(0),
        t => t
            .parse::<u64>()
            .ok()
            .or_else(|| t.parse::<i64>().ok().map(i64::cast_unsigned)),
    }
}

/// The bytes of a buffer, None where nobody wrote a part of it.
pub fn bytes_of(spans: &[ByteSpan]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for s in spans {
        out.extend(s.bytes.as_deref()?);
    }
    Some(out)
}

fn text_of(n: &Node) -> Option<String> {
    let NodeValue::Leaf(leaf) = &n.value else {
        return None;
    };
    leaf.spans.iter().map(|s| s.text.as_deref()).collect()
}

/// `value` written where `wire` puts it, a group's closed. None where it cannot stand there.
fn placed(out: &mut Vec<u8>, wire: Wire, value: &[u8]) -> Option<()> {
    let (number, kind) = match wire {
        Wire::Frame { flags } => {
            out.push(flags);
            out.extend(u32::try_from(value.len()).ok()?.to_be_bytes());
            out.extend(value);
            return Some(());
        }
        Wire::Field { number, kind } => (u64::from(number) << 3, kind),
        // JSON has them, and no bytes.
        Wire::Place { .. } | Wire::Within => return None,
    };
    let code = match kind {
        WireKind::Varint => 0,
        WireKind::I64 => 1,
        WireKind::Len => 2,
        WireKind::Group => 3,
        WireKind::I32 => 5,
    };
    varint(out, number | code);
    match kind {
        WireKind::I64 if value.len() != 8 => return None,
        WireKind::I32 if value.len() != 4 => return None,
        WireKind::Len => varint(out, value.len() as u64),
        _ => {}
    }
    out.extend(value);
    if kind == WireKind::Group {
        varint(out, number | 4);
    }
    Some(())
}

/// The bytes of `body`, whose root is a message or a list of frames. None where a value is not known, or is one its place
/// cannot hold.
pub fn encode(body: &Composed) -> Option<Vec<u8>> {
    // Each container still open: how many nodes it still holds, where it stands, and its bytes so far.
    let mut open: Vec<(usize, Option<Wire>, Vec<u8>)> = Vec::new();
    for n in &body.nodes {
        if let Some((left, _, _)) = open.last_mut() {
            *left -= 1;
        }
        match &n.value {
            NodeValue::Message(k) | NodeValue::Frames(k) => open.push((*k, n.wire, Vec::new())),
            value => {
                let own = match (value, n.wire?) {
                    (NodeValue::Bytes(spans), _) => bytes_of(spans)?,
                    (
                        NodeValue::Leaf(_),
                        Wire::Field {
                            kind: WireKind::Varint,
                            ..
                        },
                    ) => {
                        let mut v = Vec::new();
                        varint(&mut v, number(&text_of(n)?)?);
                        v
                    }
                    (NodeValue::Leaf(_), _) => text_of(n)?.into_bytes(),
                    _ => return None,
                };
                placed(&mut open.last_mut()?.2, n.wire?, &own)?;
            }
        }
        while open.last().is_some_and(|(left, _, _)| *left == 0) {
            let (_, wire, own) = open.pop().expect("one is open");
            match open.last_mut() {
                None => return Some(own),
                Some((_, _, out)) => placed(out, wire?, &own)?,
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::body::{Encoding, Leaf, LeafKind};
    use apiclient_view::surface::Domain;
    use apiclient_view::unknown::Span;

    fn node(depth: usize, wire: Option<Wire>, value: NodeValue) -> Node {
        Node {
            depth,
            name: None,
            wire,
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

    fn leaf(kind: LeafKind, text: &str) -> NodeValue {
        NodeValue::Leaf(Box::new(Leaf {
            kind,
            example_kind: None,
            spans: vec![Span::own(text)],
            domain: Domain::default(),
            others: Vec::new(),
        }))
    }

    fn field(number: u32, kind: WireKind) -> Option<Wire> {
        Some(Wire::Field { number, kind })
    }

    /// The Protocol Buffers "Encoding" page's own examples, a nested message, a group and a frame.
    #[test]
    fn a_message_is_written_as_its_encoder_writes_it() {
        let body = |id: &str| Composed {
            encoding: Encoding::Grpc,
            nodes: vec![
                node(0, None, NodeValue::Frames(1)),
                node(1, Some(Wire::Frame { flags: 0 }), NodeValue::Message(4)),
                node(2, field(1, WireKind::Varint), leaf(LeafKind::Number, id)),
                node(2, field(3, WireKind::Len), NodeValue::Message(1)),
                node(
                    3,
                    field(2, WireKind::Len),
                    leaf(LeafKind::String, "testing"),
                ),
                node(2, field(4, WireKind::Group), NodeValue::Message(0)),
                node(2, field(5, WireKind::Len), NodeValue::Message(0)),
            ],
        };
        assert_eq!(
            encode(&body("150")).expect("every value is known"),
            [
                &[0, 0, 0, 0, 18, 0x08, 0x96, 0x01, 0x1a, 9, 0x12, 7][..],
                b"testing",
                &[0x23, 0x24, 0x2a, 0],
            ]
            .concat()
        );
        let negative = encode(&body("-2")).expect("a negative number is known");
        assert_eq!(
            negative[5..16],
            [
                0x08, 0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01
            ]
        );
        assert_eq!(encode(&body("ten")), None);
    }
}
