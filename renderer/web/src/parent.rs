//! DOM §4.2.4 to §4.2.8: the mixins of nodes with children, of children, and what finds an element by its ID.

use crate::collection::{self, Filter};
use crate::given::Given;
use crate::member::{Built, does, steps};
use crate::tree::{self, Mode, PIECE, gather, or_null};
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::machine::{B, C, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::operate;
use renderer_js::text;

/// §4.2.6 Mixin ParentNode.
pub const PARENT: &[Built] = &[
    does("children", |call| {
        collection::kept(call, "children", Filter::ChildElements)
    }),
    does("firstElementChild", |call| {
        let mut children = node::children(call.mem, call.this_node());
        let found = children.find(|child| call.mem.get(*child).is_a(Kind::Element));
        Ok(or_null(found.unwrap_or(Ref::NONE)))
    }),
    does("lastElementChild", |call| {
        let last = call.mem.get(call.this_node()).last();
        Ok(or_null(element_from(call.mem, last, |node| {
            node.previous()
        })))
    }),
    does("childElementCount", |call| {
        let children = node::children(call.mem, call.this_node());
        let count = children
            .filter(|child| call.mem.get(*child).is_a(Kind::Element))
            .count();
        Ok(Value::int(count as i32))
    }),
    steps("prepend", 3, |s| {
        if s.stage() < 3 {
            return gather(s, OWN);
        }
        let parent = s.object(B);
        let first = s.mem.get(parent).first();
        insert(s, parent, first)
    }),
    steps("append", 3, |s| {
        if s.stage() < 3 {
            return gather(s, OWN);
        }
        let parent = s.object(B);
        insert(s, parent, Ref::NONE)
    }),
    steps("moveBefore", 0, |s| {
        let (new, parent, before) = (s.given_node(0), s.object(B), s.given_node(1));
        tree::insert_last(s, new, parent, before, Value::UNDEFINED, Mode::Move)
    }),
    steps("replaceChildren", 3, |s| {
        if s.stage() < 3 {
            return gather(s, OWN);
        }
        let (new, parent) = (s.object(OWN), s.object(B));
        tree::insert_last(
            s,
            new,
            parent,
            Ref::NONE,
            Value::UNDEFINED,
            Mode::ReplaceAll,
        )
    }),
];

/// §4.2.7 Mixin NonDocumentTypeChildNode.
pub const BETWEEN_ELEMENTS: &[Built] = &[
    does("previousElementSibling", |call| {
        let from = call.mem.get(call.this_node()).previous();
        Ok(or_null(element_from(call.mem, from, |node| {
            node.previous()
        })))
    }),
    does("nextElementSibling", |call| {
        let from = call.mem.get(call.this_node()).next();
        Ok(or_null(element_from(call.mem, from, |node| node.next())))
    }),
];

/// §4.2.8 Mixin ChildNode.
pub const CHILD: &[Built] = &[
    steps("before", 5, |s| beside(s, Side::Before)),
    steps("after", 5, |s| beside(s, Side::After)),
    steps("replaceWith", 5, |s| beside(s, Side::Replaces)),
    does("remove", |call| {
        let this = call.this_node();
        if call.mem.get(this).parent().is_none() {
            return Ok(Value::UNDEFINED);
        }
        tree::remove_for(call, this, Value::UNDEFINED)
    }),
];

/// §4.2.4 Mixin NonElementParentNode.
pub const BY_ID: &[Built] = &[steps("getElementById", 1, |s| {
    let (this, id) = (s.object(B), s.given(0));
    if s.stage() == 0 {
        let (store, document) = (s.interpreter.store, s.mem.get(this).owner());
        let id = store.intern(text::whole(store, s.mem, id));
        if !node::has_name(store, s.mem, document, id) {
            return Next::Return(Value::NULL);
        }
        return s.give(OWN, Value::object(this), 1);
    }
    let (store, mut at) = (s.interpreter.store, s.object(OWN));
    let name = QName::plain(store.name("id"));
    for _ in 0..PIECE {
        let Some((next, _)) = node::after(s.mem, this, at) else {
            return Next::Return(Value::NULL);
        };
        at = next;
        if !s.mem.get(at).is_a(Kind::Element) {
            continue;
        }
        let of = Attributes::find(s.mem, node::attributes(s.mem, at), name);
        let is_it = |of: Value| {
            of != Value::name(Name::EMPTY.0) && operate::strictly_equal(store, s.mem, of, id)
        };
        if of.is_some_and(is_it) {
            return Next::Return(Value::object(at));
        }
    }
    s.work.charge(PIECE as u64);
    s.give(OWN, Value::object(at), 1)
})];

fn element_from(mem: &Mem, from: Ref<Node>, step: impl Fn(&Node) -> Ref<Node>) -> Ref<Node> {
    let mut at = from;
    while let Some(r) = at.some() {
        let node = mem.get(r);
        if node.is_a(Kind::Element) {
            break;
        }
        at = step(node);
    }
    at
}

/// Pre-inserts what was gathered.
fn insert(s: &mut Step<'_, '_>, parent: Ref<Node>, before: Ref<Node>) -> Next {
    let new = s.object(OWN);
    tree::insert_last(s, new, parent, before, Value::UNDEFINED, Mode::Insert)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Before,
    After,
    Replaces,
}

/// before(), after() and replaceWith(): the sibling that is not among the nodes given says where they go.
fn beside(s: &mut Step<'_, '_>, side: Side) -> Next {
    const PARENT: usize = OWN + 3;
    const SIBLING: usize = OWN + 4;
    let this = s.object(B);
    if s.stage() == 0 {
        let parent = s.mem.get(this).parent();
        if parent.is_none() {
            return Next::Return(Value::UNDEFINED);
        }
        let given = s.mem.get(Row::at(s.at(C))).cells;
        let is_given =
            |r: Ref<Node>| (0..given.len()).any(|i| given.get(s.mem, i) == Some(Value::object(r)));
        let step = |r: Ref<Node>| match side {
            Side::Before => s.mem.get(r).previous(),
            _ => s.mem.get(r).next(),
        };
        let mut sibling = step(this);
        while sibling.some().is_some_and(&is_given) {
            sibling = step(sibling);
        }
        s.set(PARENT, Value::object(parent));
        s.set(SIBLING, node::value(sibling));
    }
    if s.stage() < 3 {
        return gather(s, OWN);
    }
    let (new, parent) = (s.object(OWN), s.object(PARENT));
    let sibling = node::of_value(s.at(SIBLING));
    match side {
        Side::Before => {
            let before = match sibling.some() {
                Some(sibling) => s.mem.get(sibling).next(),
                None => s.mem.get(parent).first(),
            };
            insert(s, parent, before)
        }
        Side::Replaces if s.mem.get(this).parent() == parent => {
            tree::insert_last(s, new, parent, this, Value::UNDEFINED, Mode::Replace)
        }
        _ => insert(s, parent, sibling),
    }
}
