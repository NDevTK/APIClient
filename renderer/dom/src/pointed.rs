//! What of a document the person's pointer is on, and what its button went down on: Pointer Events §4.2 and selectors-4 §9 "User Action
//! Pseudo-classes".

use crate::node::{self, Changes, Node, Tree};
use crate::shadow;
use renderer_heap::{Mem, Ref, record};
use renderer_js::store::Store;

record! {
    /// What a document has once the pointer was over it.
    pub struct Pointed = 97 {
        /// Whether the page canceled the `pointerdown` of the press that is on, which then has no events of a mouse.
        pub is_quiet: u16,
        /// 1 once `was` is somewhere.
        has_moved: u32,
        /// Which part of the control that is under the pointer that is, and of the one that the button went down on: `fields::Part::number`.
        over_part: u32,
        active_part: u32,
        /// What is under the pointer, or none.
        over: Ref<Node>,
        /// What the button went down on that is down: what is `:active`.
        active: Ref<Node>,
        /// The target of the last `mousedown`, which a click needs as well.
        pub pressed: Ref<Node>,
        /// Where the pointer was on the screen as the document heard of it last, of one whose container is none of this renderer.
        was: [f64; 2],
    }
}

/// The pointer is over the document no more: see `moved`.
pub fn is_left(mem: &mut Mem, document: Ref<Node>) {
    if of(mem, document).is_some() {
        edit(mem, document).has_moved = 0;
    }
}

/// How far the pointer came since the document heard of it last, which hears now that it is there on the screen: nothing as it
/// comes.
pub fn moved(mem: &mut Mem, document: Ref<Node>, to: [f64; 2]) -> [f64; 2] {
    let of = edit(mem, document);
    let was = if of.has_moved == 0 { to } else { of.was };
    (of.has_moved, of.was) = (1, to);
    [0, 1].map(|axis: usize| to[axis] - was[axis])
}

pub fn of(mem: &Mem, document: Ref<Node>) -> Option<&Pointed> {
    node::pointed(mem, document).some().map(|r| mem.get(r))
}

pub fn edit(mem: &mut Mem, document: Ref<Node>) -> &mut Pointed {
    let r = node::pointed(mem, document).some().unwrap_or_else(|| {
        let r = mem.make::<Pointed>(0).0;
        node::set_pointed(mem, document, r);
        r
    });
    mem.edit(r)
}

/// The node with what is around it in the flat tree, itself first.
pub fn around(store: &Store, mem: &Mem, r: Option<Ref<Node>>) -> Vec<Ref<Node>> {
    let path = std::iter::successors(r, |r| shadow::flat_parent(store, mem, *r));
    path.filter(|r| mem.get(*r).is_a(node::Kind::Element))
        .collect()
}

fn is_there(mem: &Mem, document: Ref<Node>, r: Ref<Node>) -> Option<Ref<Node>> {
    let is_its = |r: &Ref<Node>| mem.get(*r).owner() == document && node::is_connected(mem, *r);
    r.some().filter(is_its)
}

/// What is under the pointer. An element that left the document since is under it no more.
pub fn over(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    is_there(mem, document, of(mem, document)?.over)
}

pub fn active(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    is_there(mem, document, of(mem, document)?.active)
}

/// The styles of those that are under the pointer now or were may be others by it.
fn tell(store: &Store, mem: &mut Mem, old: Option<Ref<Node>>, new: Option<Ref<Node>>) {
    let [old, new] = [old, new].map(|r| around(store, mem, r));
    let differ = |a: &[Ref<Node>], b: &[Ref<Node>]| {
        let only = a.iter().filter(|r| !b.contains(r));
        only.copied().collect::<Vec<_>>()
    };
    for r in [differ(&old, &new), differ(&new, &old)].concat() {
        Changes::note(mem, r);
    }
}

pub fn set_over(store: &Store, mem: &mut Mem, document: Ref<Node>, new: Option<Ref<Node>>) {
    let old = over(mem, document);
    edit(mem, document).over = new.unwrap_or(Ref::NONE);
    tell(store, mem, old, new);
}

/// The pointer is on this part of what it is over.
pub fn set_over_part(mem: &mut Mem, document: Ref<Node>, part: u32) {
    let over = over(mem, document);
    let of = edit(mem, document);
    if std::mem::replace(&mut of.over_part, part) != part
        && let Some(over) = over
    {
        Changes::note(mem, over);
    }
}

/// The part of this element that the pointer is over, and the one that the button went down on.
pub fn parts(mem: &Mem, r: Ref<Node>) -> [Option<u32>; 2] {
    let Some(of) = of(mem, mem.get(r).owner()) else {
        return [None; 2];
    };
    [(of.over, of.over_part), (of.active, of.active_part)]
        .map(|(on, part)| (on == r).then_some(part))
}

pub fn set_active(store: &Store, mem: &mut Mem, document: Ref<Node>, new: Option<Ref<Node>>) {
    let old = active(mem, document);
    let of = edit(mem, document);
    of.active = new.unwrap_or(Ref::NONE);
    of.active_part = of.over_part;
    tell(store, mem, old, new);
}

/// What `:hover` and `:active` ask: whether the found node is this element or in it, in the flat tree.
pub fn is_around(store: &Store, mem: &Mem, r: Ref<Node>, found: Option<Ref<Node>>) -> bool {
    let mut path = std::iter::successors(found, |r| shadow::flat_parent(store, mem, *r));
    path.any(|of| of == r)
}
