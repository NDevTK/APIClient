//! A request body as the structure the page composed it from (solver/body_node.h's `body`). The nodes stand in one list,
//! a container before what it holds, since the page decides how deep they nest.

use crate::surface::{Domain, Root};

/// How the body's text writes the structure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    Json,
    /// `application/x-www-form-urlencoded`.
    Form,
    Multipart,
    /// The body is one text.
    Text,
    /// The body is the bytes of a buffer.
    Bytes,
    /// A Protocol Buffers message (solver/body_wire.h).
    Protobuf,
    /// gRPC's length-prefixed messages, as gRPC-Web and Connect's streaming calls send them.
    Grpc,
    /// The same in base64.
    GrpcText,
}

/// An unknown a value holds: the source its bytes entered through, never `Root::Literal`, and the engine's spelling of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unknown {
    pub root: Root,
    pub shape: String,
}

/// Part of a text: the page's own, or an unknown's, whose text is its example and None where it has none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Span {
    pub text: Option<String>,
    pub unknown: Option<Unknown>,
}

/// Part of a buffer, its bytes in base64: None where they are an unknown's that nobody wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ByteSpan {
    pub length: u64,
    pub base64: Option<String>,
    pub unknown: Option<Unknown>,
    pub domain: Domain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeafKind {
    String,
    Number,
    Boolean,
    Null,
    File,
    /// An unknown the page's path proved no one type of.
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Leaf {
    pub kind: LeafKind,
    /// The type of an unknown's example, where `kind` is Unknown and it has one.
    pub example_kind: Option<LeafKind>,
    pub spans: Vec<Span>,
    pub domain: Domain,
    /// The texts other sightings sent here.
    pub others: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NodeValue {
    /// A container, with how many nodes it holds.
    Object(usize),
    Array(usize),
    Fields(usize),
    /// A Protocol Buffers message, which holds its records.
    Message(usize),
    /// Length-prefixed messages.
    Frames(usize),
    Leaf(Box<Leaf>),
    Bytes(Vec<ByteSpan>),
}

/// A member's or a form entry's name, with its spans where it is no one determined string.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Name {
    pub text: String,
    pub spans: Vec<Span>,
}

/// A Protocol Buffers record's wire type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireKind {
    Varint,
    I64,
    Len,
    Group,
    I32,
}

/// What a wire format states of a node where another has its name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wire {
    /// A message's record.
    Field { number: u32, kind: WireKind },
    /// A length-prefixed message.
    Frame { flags: u8 },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    /// How many containers hold it.
    pub depth: usize,
    pub name: Option<Name>,
    pub wire: Option<Wire>,
    /// The name of the member the page read the value of a node with no name from: a label, and nothing that is sent.
    pub member: Option<String>,
    /// The numbers a node of bytes holds should it be a packed list of them, and the text should it be one, which its
    /// bytes cannot say.
    pub packed: Vec<String>,
    pub may_be_text: Option<String>,
    pub value: NodeValue,
    /// Whether it is the entry of the control that submitted its form.
    pub submitter: bool,
    pub filename: Option<String>,
    pub content_type: Option<String>,
}

/// A structure: `nodes` starts with the body's own node, and every container is followed by exactly what it holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Composed {
    pub encoding: Encoding,
    pub nodes: Vec<Node>,
}
