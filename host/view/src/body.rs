//! A request body as the structure the page composed it from. The nodes stand in one list,
//! a container before what it holds, since the page decides how deep they nest.

use crate::surface::Domain;
use crate::unknown::{Span, Unknown};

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
    /// A Protocol Buffers message.
    Protobuf,
    /// gRPC's length-prefixed messages, as gRPC-Web and Connect's streaming calls send them.
    Grpc,
    /// The same in base64.
    GrpcText,
}

/// Part of a buffer, its bytes None where they are an unknown's that nobody wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ByteSpan {
    pub length: u64,
    pub bytes: Option<Vec<u8>>,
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
    /// A list or an object that stands for an unknown: its text is JSON.
    Json,
    /// An unknown the page's path proved no one type of.
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Leaf {
    pub kind: LeafKind,
    /// The type of an unknown's example, or of what stands for it, where `kind` is Unknown and it has one.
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
    /// A text that spells the JSON of the one node that it holds.
    Quoted,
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
    /// The field of this number of a message that is written as JSON: an item of its list, or a member of the object at the end of that.
    Place { number: u32 },
    /// No part of what holds it but what that is: the value that a text spells, and the object at the end of such a list.
    Within,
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
    /// Of an object, whether it has members of which not even the names are known: whoever calls the function makes it. One without that has no
    /// others than those that stand here.
    pub is_open: bool,
    /// Whether it is the entry of the control that submitted its form.
    pub submitter: bool,
    pub filename: Option<String>,
    pub content_type: Option<String>,
}

/// The most nodes that a body is read into, whoever wrote it. A placeholder that no measurement stands behind.
pub const MOST_NODES: usize = 16 * 1024;

/// A structure: `nodes` starts with the body's own node, and every container is followed by exactly what it holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Composed {
    pub encoding: Encoding,
    pub nodes: Vec<Node>,
}
