//! The DOM (dom.spec.whatwg.org) on the renderer's heap: nodes are objects of script, and a change to a tree is a write of their cells.
#![forbid(unsafe_code)]

pub mod attributes;
pub mod control;
pub mod custom;
pub mod focus;
pub mod fragment;
pub mod ids;
pub mod interface;
pub mod iterators;
pub mod keyed;
pub mod name;
pub mod node;
pub mod observe;
pub mod pointed;
pub mod raised;
pub mod ranges;
pub mod shadow;

pub use attributes::Attributes;
pub use ids::Ids;
pub use interface::element_interface;
pub use name::{QName, Space};
pub use node::{Changes, Kind, Node, Tree, flag};
pub use renderer_idl::Home;

/// The records of this crate.
pub const KINDS: &[renderer_heap::Kind] = &[
    renderer_heap::Kind::of::<Attributes>(),
    renderer_heap::Kind::of::<node::Extra>(),
    renderer_heap::Kind::of::<control::Control>(),
    renderer_heap::Kind::of::<control::Edit>(),
    renderer_heap::Kind::of::<node::State>(),
    renderer_heap::Kind::of::<custom::Registry>(),
    renderer_heap::Kind::of::<custom::Agent>(),
    renderer_heap::Kind::of::<custom::Definition>(),
    renderer_heap::Kind::of::<custom::Custom>(),
    renderer_heap::Kind::of::<focus::Focus>(),
    renderer_heap::Kind::of::<pointed::Pointed>(),
    renderer_heap::Kind::of::<pointed::Slides>(),
    renderer_heap::Kind::of::<raised::Raised>(),
    renderer_heap::Kind::of::<raised::Layers>(),
    renderer_heap::Kind::of::<raised::Watcher>(),
    renderer_heap::Kind::of::<shadow::Root>(),
    renderer_heap::Kind::of::<shadow::Slot>(),
    renderer_heap::Kind::of::<Changes>(),
    renderer_heap::Kind::of::<keyed::Keyed>(),
    renderer_heap::Kind::of::<observe::Watch>(),
    renderer_heap::Kind::of::<observe::Observer>(),
    renderer_heap::Kind::of::<observe::Registered>(),
];
