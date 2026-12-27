//! HTML §4.11.1 The details element: what follows from its attributes `open` and `name`.

use crate::element;
use crate::event;
use crate::member::web;
use crate::state::States;
use crate::tasks;
use renderer_dom::attributes;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Name;

fn is_details(mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).name() == QName::html(Name::DETAILS)
}

fn open(interpreter: &Interpreter<'_>) -> QName {
    QName::plain(interpreter.store.name("open"))
}

/// Whether it is a details element that is open.
pub fn is_open(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    is_details(mem, r) && attributes::get(mem, r, open(interpreter)).is_some()
}

/// Opens it or closes it.
pub fn set_open(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, to: bool) {
    let value = to.then_some(Value::name(Name::EMPTY.0));
    let name = open(interpreter);
    element::change_of(interpreter, mem, r, name, value);
}

/// The "attribute change steps". `was_open`: it had `open` before.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    was_open: bool,
) {
    if !is_details(mem, r) {
        return;
    }
    let is_open = is_open(interpreter, mem, r);
    if name == QName::plain(Name::NAME) {
        inserted(interpreter, mem, r);
    } else if name == open(interpreter) && is_open != was_open {
        notify(interpreter, mem, r, was_open);
        if is_open {
            let group = group(interpreter, mem, r);
            for other in group {
                set_open(interpreter, mem, other, false);
            }
        }
    }
}

/// What an element does for the attributes that it was made with.
pub fn made(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if is_open(interpreter, mem, r) {
        notify(interpreter, mem, r, false);
        // Those behind it in the tree were made later.
        let states = States {
            store: interpreter.store,
            mem,
        };
        let before = states.tree(states.root(r)).take_while(|of| *of != r);
        let group = group(interpreter, mem, r);
        let is_second = before.into_iter().any(|of| group.contains(&of));
        if is_second {
            set_open(interpreter, mem, r, false);
        }
    }
}

/// "Ensure details exclusivity by closing the given element if needed", which the "insertion steps" do too.
pub fn inserted(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let is_one = mem.get(r).is_a(Kind::Element) && is_details(mem, r);
    if is_one && is_open(interpreter, mem, r) && !group(interpreter, mem, r).is_empty() {
        set_open(interpreter, mem, r, false);
    }
}

/// The other elements of its "details name group" that are open.
fn group(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> Vec<Ref<Node>> {
    let states = States {
        store: interpreter.store,
        mem,
    };
    let name_of = |r| states.text(r, "name").filter(|name| !name.is_empty());
    let Some(name) = name_of(r) else {
        return Vec::new();
    };
    let is_other = |of: &Ref<Node>| {
        *of != r
            && mem.get(*of).is_a(Kind::Element)
            && is_details(mem, *of)
            && states.has(*of, "open")
            && name_of(*of).as_ref() == Some(&name)
    };
    states.tree(states.root(r)).filter(is_other).collect()
}

/// "Queue a details toggle event task", in the place of one that did not run yet, whose old state it then has.
fn notify(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, was_open: bool) {
    let waiting = node::control(mem, r).map_or(Value::HOLE, |held| held.value);
    let before = tasks::cancel(mem, waiting, 1);
    let before = before.unwrap_or(Value::boolean(was_open));
    let machine = web(interpreter.store).toggle;
    let task = tasks::queue(interpreter, mem, machine, [Value::object(r), before]);
    node::control_mut(mem, r).value = task;
}

/// The task: `toggle` at the element in `A`, which was open or not as `B` says when the first of its changes came.
pub fn toggle(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    node::control_mut(s.mem, r).value = Value::HOLE;
    let store = s.interpreter.store;
    let state = |is_open| text_of(store, if is_open { "open" } else { "closed" });
    let given = [
        ("oldState", state(s.at(B) == Value::TRUE)),
        ("newState", state(is_open(s.interpreter, s.mem, r))),
    ];
    let home = Home::ToggleEvent;
    let event = event::create(s.interpreter, s.mem, home, "toggle", 0, &given);
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [Value::object(event), Value::object(r), outside];
    s.run_last(web(store).dispatch, given)
}

fn text_of(store: &renderer_js::store::Store, text: &str) -> Value {
    Value::name(store.name(text).0)
}
