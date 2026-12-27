//! HTML §6.6 Focus: which element of a document has the focus. What may have it and what moves it is told by who has styles and
//! events; here is what the tree says of it.

use crate::attributes;
use crate::fragment;
use crate::name::QName;
use crate::node::{self, Changes, Kind, Node, Tree};
use crate::shadow;
use renderer_content::store::Name;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_js::object::{Class, ObjectValue};
use renderer_js::store::Store;

record! {
    /// What a document has once an element of it had the focus or asked for it.
    pub struct Focus = 96 {
        flags: u16,
        /// How many changes the document had when a frame last looked whether the element can still have it.
        seen: u32,
        /// The DOM anchor of the document's "focused area", or none for its viewport.
        node: Ref<Node>,
        /// What is about to leave the document: nothing in it gets the focus.
        going: Ref<Node>,
        /// §6.6.7 "autofocus candidates".
        candidates: List<Value>,
        /// The value that a field had when the person first typed into it since it has the focus, or a hole.
        pub before: Value,
    }
}

mod flag {
    /// The element matches `:focus-visible`.
    pub const VISIBLE: u16 = 1;
    /// §6.6.7 "autofocus processed flag".
    pub const PROCESSED: u16 = 2;
    /// See `is_pointed`.
    pub const POINTED: u16 = 4;
}

fn of(mem: &Mem, document: Ref<Node>) -> Option<&Focus> {
    node::focus(mem, document).some().map(|r| mem.get(r))
}

fn edit(mem: &mut Mem, document: Ref<Node>) -> &mut Focus {
    let r = node::focus(mem, document).some().unwrap_or_else(|| {
        let (r, new) = mem.make::<Focus>(0);
        new.before = Value::HOLE;
        node::set_focus(mem, document, r);
        r
    });
    mem.edit(r)
}

/// What a field had before the person typed into it, which it is forgotten for with `None`.
pub fn note_before(mem: &mut Mem, document: Ref<Node>, before: Option<Value>) {
    let is_known = of(mem, document).is_some_and(|of| of.before != Value::HOLE);
    match before {
        Some(_) if is_known => {}
        None if !is_known => {}
        _ => edit(mem, document).before = before.unwrap_or(Value::HOLE),
    }
}

/// The value that the field that has the focus had before, if the person typed into it.
pub fn before(mem: &Mem, document: Ref<Node>) -> Option<Value> {
    let before = of(mem, document)?.before;
    (before != Value::HOLE).then_some(before)
}

/// The element that has the focus. One that a parser took from its place without a word has it no more.
pub fn focused(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    let found = of(mem, document)?.node.some()?;
    let is_there = mem.get(found).owner() == document && node::is_connected(mem, found);
    is_there.then_some(found)
}

/// Designates the focused area of the document. The styles of both elements and of what is around them may change by it.
pub fn set(mem: &mut Mem, document: Ref<Node>, new: Ref<Node>, is_visible: bool) {
    let old = std::mem::replace(&mut edit(mem, document).node, new);
    if !new.is_none() {
        fragment::set_start(mem, document, new);
    }
    let of = edit(mem, document);
    of.flags = of.flags & !flag::VISIBLE | if is_visible { flag::VISIBLE } else { 0 };
    for r in [old, new] {
        if r.some().is_some_and(|r| mem.get(r).owner() == document) {
            Changes::note(mem, r);
        }
    }
}

/// Whether the element or the document's viewport has the focus so that a person is to see it.
pub fn is_visible(mem: &Mem, document: Ref<Node>) -> bool {
    of(mem, document).is_some_and(|of| of.flags & flag::VISIBLE != 0)
}

/// Whether the person last gave the focus with the pointer, and pressed no key since. What a script then gives it to does not show it.
pub fn is_pointed(mem: &Mem, document: Ref<Node>) -> bool {
    of(mem, document).is_some_and(|of| of.flags & flag::POINTED != 0)
}

pub fn set_pointed(mem: &mut Mem, document: Ref<Node>, is_pointed: bool) {
    if self::is_pointed(mem, document) != is_pointed {
        edit(mem, document).flags ^= flag::POINTED;
    }
}

/// Whether the focused element is this one, or is in its shadow tree: what `:focus` asks.
pub fn is(mem: &Mem, r: Ref<Node>) -> bool {
    let Some(found) = focused(mem, mem.get(r).owner()) else {
        return false;
    };
    let shadow = node::shadow(mem, r).some();
    found == r || shadow.is_some_and(|root| shadow::includes(mem, root, found))
}

/// Whether the focused element is in the element in the flat tree: what `:focus-within` asks.
pub fn is_within(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let found = focused(mem, mem.get(r).owner());
    let mut path = std::iter::successors(found, |r| shadow::flat_parent(store, mem, *r));
    path.any(|of| of == r)
}

/// §6.6.6 activeElement, as a document or a shadow root has it: none where another tree has the focus.
pub fn active(mem: &Mem, scope: Ref<Node>) -> Option<Ref<Node>> {
    let found = focused(mem, mem.get(scope).owner())?;
    let found = shadow::retarget(mem, found, Some(scope));
    (shadow::root_of(mem, found) == scope).then_some(found)
}

/// Whether the element that has the focus would leave the document with this node.
pub fn leaves_with(mem: &Mem, r: Ref<Node>) -> bool {
    let Some(of) = of(mem, mem.get(r).owner()) else {
        return false;
    };
    !of.node.is_none()
        && focused(mem, mem.get(r).owner()).is_some_and(|found| shadow::includes(mem, r, found))
}

/// Notes what is about to leave, or that nothing is.
pub fn set_going(mem: &mut Mem, document: Ref<Node>, going: Ref<Node>) {
    edit(mem, document).going = going;
}

pub fn is_going(mem: &Mem, r: Ref<Node>) -> bool {
    let of = of(mem, mem.get(r).owner());
    let going = of.and_then(|of| of.going.some());
    going.is_some_and(|going| shadow::includes(mem, going, r))
}

/// §6.6.7 "register an autofocus candidate" for an element that came into a document, if it is one.
pub fn register(mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    if !mem.get(r).is_a(Kind::Element)
        || of(mem, document).is_some_and(|of| of.flags & flag::PROCESSED != 0)
    {
        return;
    }
    let name = QName::plain(Name::AUTOFOCUS);
    if attributes::get(mem, r, name).is_none() || !node::is_connected(mem, r) {
        return;
    }
    let all = of(mem, document).map_or(Cells::default(), |of| *of.candidates);
    let all: Vec<Value> = (0..all.len())
        .filter_map(|i| all.get(mem, i))
        .filter(|of| *of != Value::object(r))
        .chain([Value::object(r)])
        .collect();
    let all = List::default().extend(mem, all);
    edit(mem, document).candidates = all;
}

/// The first of the "autofocus candidates".
pub fn candidate(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    let first = of(mem, document)?.candidates.get(mem, 0)?;
    first.as_object()
}

pub fn has_candidates(mem: &Mem, document: Ref<Node>) -> bool {
    of(mem, document).is_some_and(|of| !of.candidates.is_empty())
}

/// Takes the first of the candidates away.
pub fn pass(mem: &mut Mem, document: Ref<Node>) {
    let all = of(mem, document).map_or(Cells::default(), |of| *of.candidates);
    let rest: Vec<Value> = (1..all.len()).filter_map(|i| all.get(mem, i)).collect();
    let rest = List::default().extend(mem, rest);
    edit(mem, document).candidates = rest;
}

/// No element of the document gets the focus by its attribute any more.
pub fn end_candidates(mem: &mut Mem, document: Ref<Node>) {
    let of = edit(mem, document);
    of.candidates = List::default();
    of.flags |= flag::PROCESSED;
}

/// Whether the document changed since a frame looked at the element that has the focus.
pub fn is_unseen(mem: &Mem, document: Ref<Node>) -> bool {
    let of = of(mem, document).filter(|of| !of.node.is_none());
    of.is_some_and(|of| of.seen != Changes::count(mem, document))
}

pub fn see(mem: &mut Mem, document: Ref<Node>) {
    let count = Changes::count(mem, document);
    edit(mem, document).seen = count;
}

/// The shadow root of a host that gives the focus on: DOM §4.8 "delegates focus".
pub fn delegates(mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    let root = node::shadow(mem, r).some()?;
    debug_assert!(mem.get(root).is(Class::ShadowRoot), "a host's root is one");
    shadow::has(mem, root, shadow::flag::DELEGATES_FOCUS).then_some(root)
}
