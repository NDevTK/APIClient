//! What the person does to a page: which of its elements take a click, and the click itself, as UI Events §3.4.5 "Mouse Event Order" and
//! Pointer Events §4.2 have it.
//!
//! Residual: the pointer does not move onto the element first, and the element does not take the focus. The diff that has the person type and
//! move brings both; it shows as a menu that opens on `mouseover` or on `focus` and stays closed.

use crate::activation;
use crate::event;
use crate::member::web;
use crate::state::{self, States};
use crate::target::{self, OUTSIDE};
use crate::window;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The events of a click in their order, and the interface of each.
const CLICK: [(&str, Home); 5] = [
    ("pointerdown", Home::PointerEvent),
    ("mousedown", Home::MouseEvent),
    ("pointerup", Home::PointerEvent),
    ("mouseup", Home::MouseEvent),
    ("click", Home::PointerEvent),
];

/// The person clicks the element in `A`.
pub fn click(s: &mut Step<'_, '_>) -> Next {
    let Some((kind, home)) = CLICK.get(s.stage() as usize) else {
        return Next::Return(Value::UNDEFINED);
    };
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let view = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let mut given = vec![("view", view), ("detail", Value::int(1))];
    if *home == Home::PointerEvent {
        let mouse = Value::name(s.interpreter.store.name("mouse").0);
        given.extend([
            ("pointerId", Value::int(1)),
            ("pointerType", mouse),
            ("isPrimary", Value::TRUE),
        ]);
    }
    let event = event::create(s.interpreter, s.mem, *home, kind, flags, &given);
    let given = [Value::object(event), s.at(A), Value::int(OUTSIDE)];
    let then = s.stage() + 1;
    s.run(web(s.interpreter.store).dispatch, given, OWN, then)
}

fn listens(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    CLICK.iter().any(|(kind, _)| {
        let kind = interpreter.store.name(kind);
        target::has(interpreter, mem, r, kind)
    })
}

/// The elements of the document that something happens at when the person clicks them, in the order of the tree: one that has a listener
/// for it, one that can be used below another that has one, and a link or a button that sends what is from outside or a form.
pub fn takes_clicks(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Vec<Ref<Node>> {
    let store: &Store = interpreter.store;
    let document = window::document(interpreter, mem);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let everywhere = listens(interpreter, mem, global) || listens(interpreter, mem, document);
    let mut all = Vec::new();
    // The element and whether one above it listens, for each that the walk stands in.
    let mut above: Vec<(Ref<Node>, bool)> = Vec::new();
    let mut at = document;
    while let Some((next, _)) = node::after(mem, document, at) {
        at = next;
        if !mem.get(at).is_a(Kind::Element) {
            continue;
        }
        let parent = mem.get(at).parent();
        while above
            .last()
            .is_some_and(|(of, _)| Some(*of) != parent.some())
        {
            above.pop();
        }
        let is_heard = above.last().map_or(everywhere, |of| of.1);
        let own = listens(interpreter, mem, at);
        above.push((at, is_heard || own));
        let does = activation::use_of(interpreter, mem, at);
        let is_one = own || does.sends || does.is_used && is_heard;
        if is_one && !state::is_disabled_control(store, mem, at) {
            all.push(at);
        }
    }
    all
}

/// Where a node stands below the document: its number among the children of each that it stands in.
pub fn place(mem: &Mem, r: Ref<Node>) -> Vec<u32> {
    let mut place = Vec::new();
    let mut at = r;
    while let Some(parent) = mem.get(at).parent().some() {
        let before = node::children(mem, parent).take_while(|child| *child != at);
        place.push(before.count() as u32);
        at = parent;
    }
    place.reverse();
    place
}

/// The element there, if one is.
pub fn at_place(mem: &Mem, document: Ref<Node>, place: &[u32]) -> Option<Ref<Node>> {
    let found = place.iter().try_fold(document, |at, number| {
        node::children(mem, at).nth(*number as usize)
    });
    found.filter(|r| mem.get(*r).is_a(Kind::Element))
}

/// A selector that the element alone matches: by the `id` of the nearest one above it that has one of its own, and from there by the
/// numbers among their kind.
pub fn selector(store: &Store, mem: &Mem, r: Ref<Node>) -> String {
    let states = States { store, mem };
    let mut parts = Vec::new();
    let mut at = Some(r);
    while let Some(of) = at {
        let id = states
            .value(of, "id")
            .map(|id| text::whole(store, mem, id).to_string());
        let is_plain = |id: &String| {
            let mut units = id.chars();
            units.next().is_some_and(|c| c.is_ascii_alphabetic())
                && units.all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        };
        if let Some(id) = id.filter(is_plain) {
            parts.push(format!("#{id}"));
            break;
        }
        let name = mem.get(of).name();
        let local: Name = name.local();
        let parent = mem.get(of).parent().some();
        let same = parent.map_or(1, |parent| {
            let before = node::children(mem, parent).take_while(|child| *child != of);
            let same = before.filter(|child| {
                mem.get(*child).is_a(Kind::Element) && mem.get(*child).name() == name
            });
            same.count() + 1
        });
        let local = store.text(local).to_string();
        parts.push(match &local[..] {
            "html" | "body" => local,
            _ => format!("{local}:nth-of-type({same})"),
        });
        at = states.parent(of);
    }
    parts.reverse();
    parts.join(" > ")
}
