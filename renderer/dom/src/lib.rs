//! The DOM (dom.spec.whatwg.org) on the renderer's heap: nodes are records, and a change to a tree is a write of records.
#![forbid(unsafe_code)]

pub mod attributes;
pub mod name;
pub mod node;

pub use attributes::Attributes;
pub use name::{QName, Space};
pub use node::{Changes, Kind, Node, flag};

/// The records of this crate.
pub const KINDS: &[renderer_heap::Kind] = &[
    renderer_heap::Kind::of::<Node>(),
    renderer_heap::Kind::of::<Attributes>(),
    renderer_heap::Kind::of::<node::Extra>(),
    renderer_heap::Kind::of::<Changes>(),
];
