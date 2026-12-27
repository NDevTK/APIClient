//! HTML §7.4.6.4 Scrolling to a fragment: a document's "target element", and with it §6.6.5's "sequential focus navigation starting point".

use crate::node::{self, Changes, Node, Tree};
use renderer_heap::{Mem, Ref};

/// An element that left the document is not it, and is again once it is back, as in Chrome 159.
fn is_there(mem: &Mem, document: Ref<Node>, r: Ref<Node>) -> Option<Ref<Node>> {
    let is_its = |r: &Ref<Node>| mem.get(*r).owner() == document && node::is_connected(mem, *r);
    r.some().filter(is_its)
}

/// What `:target` matches.
pub fn of(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    is_there(mem, document, node::target(mem, document))
}

pub fn set(mem: &mut Mem, document: Ref<Node>, new: Option<Ref<Node>>) {
    let old = node::target(mem, document);
    let new = new.unwrap_or(Ref::NONE);
    if old == new {
        return;
    }
    node::set_target(mem, document, new);
    for r in [old, new] {
        if is_there(mem, document, r).is_some() {
            Changes::note(mem, r);
        }
    }
}

/// Where Tab goes on from while no element has the focus.
///
/// Residual. Not covered: the place that an element was at which left the document. The next diff has a removal move the point to what is
/// before it. Absence shows as: Tab that begins at the top once what had the focus is gone.
pub fn start(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    is_there(mem, document, node::start(mem, document))
}

pub fn set_start(mem: &mut Mem, document: Ref<Node>, new: Ref<Node>) {
    if node::start(mem, document) != new {
        node::set_start(mem, document, new);
    }
}
