//! HTML §4.11.4 The dialog element. The orders of the events, and what follows where `open` is written as an attribute, are Chrome 159's.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, attribute, steps, web};
use crate::state::States;
use crate::toggling;
use crate::tree::is_connected;
use crate::{element, popover, rendering, window};
use renderer_dom::focus as kept;
use renderer_dom::node::Node;
use renderer_dom::raised::{self, DIALOG, flag};
use renderer_dom::shadow;
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Name;

pub const DIALOG_ELEMENT: &[Built] = &[
    steps("show", 0, |s| opens(s, false)),
    steps("showModal", 0, |s| opens(s, true)),
    steps("close", 0, |s| {
        let given = [s.at(B), s.given(0), Value::NULL];
        s.run_last(web(s.interpreter.store).raised.close_dialog, given)
    }),
    steps("requestClose", 0, |s| {
        let given = [s.at(B), s.given(0), Value::NULL];
        s.run_last(web(s.interpreter.store).raised.request_close, given)
    }),
    attribute(
        "returnValue",
        |call| {
            let of = raised::of(call.mem, call.this_node());
            let result = of.map_or(Value::HOLE, |of| of.result);
            let empty = Value::name(Name::EMPTY.0);
            Ok(if result == Value::HOLE { empty } else { result })
        },
        |call| {
            let (r, result) = (call.this_node(), call.given(0));
            raised::edit(call.mem, r).result = result;
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "closedBy",
        |call| {
            let states = States {
                store: call.interpreter.store,
                mem: call.mem,
            };
            let word = states.closed_by(call.this_node());
            Ok(Value::name(call.store().name(word).0))
        },
        |call| {
            let (r, value) = (call.this_node(), call.given(0));
            let name = QName::plain(call.store().name("closedby"));
            element::change(call, r, name, Some(value));
            Ok(Value::UNDEFINED)
        },
    ),
];

fn opens(s: &mut Step<'_, '_>, is_modal: bool) -> Next {
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    let given = [
        s.at(B),
        Value::boolean(is_modal),
        Value::NULL,
        Value::int(context),
    ];
    s.run_last(web(store).raised.open_dialog, given)
}

pub fn is_dialog(mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).is_a(Kind::Element) && mem.get(r).name() == QName::html(Name::DIALOG)
}

fn open_name(interpreter: &Interpreter<'_>) -> QName {
    QName::plain(interpreter.store.name("open"))
}

pub fn is_open(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    is_dialog(mem, r) && attributes::get(mem, r, open_name(interpreter)).is_some()
}

impl States<'_> {
    /// "Computed closed-by state".
    pub fn closed_by(self, r: Ref<Node>) -> &'static str {
        match &self.keyword(r, "closedby")[..] {
            "any" => "any",
            "closerequest" => "closerequest",
            "none" => "none",
            _ if raised::has(self.mem, r, flag::MODAL) => "closerequest",
            _ => "none",
        }
    }
}

/// The "attribute change steps". `was_open`: it had `open` before.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    was_open: bool,
) {
    if name != open_name(interpreter) || !is_dialog(mem, r) {
        return;
    }
    if was_open && !is_open(interpreter, mem, r) {
        raised::ends_dialog(mem, r);
    } else if !was_open {
        entered(interpreter, mem, r);
    }
}

/// The "insertion steps", and what follows where `open` comes: the "dialog setup steps".
pub fn entered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if !is_open(interpreter, mem, r) {
        return;
    }
    let page = window::document(interpreter, mem);
    let is_there = mem.get(r).owner() == page && is_connected(mem, r);
    if is_there && !raised::dialogs(mem, page).contains(&r) {
        raised::begins_dialog(mem, r);
    }
}

/// show() and "show a modal dialog" of the dialog in `A`, modal where `B` says so. `C`: the source, an element or null. `D`: for whom it
/// throws, as `Web::context_of` has it, or a hole where who calls has asked before.
pub fn open(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const TOLD: i32 = 1;
    const HIDDEN: i32 = 2;
    let (r, is_modal) = (s.object(A), s.at(B) == Value::TRUE);
    let document = s.mem.get(r).owner();
    match s.stage() {
        0 => {
            let is_other = raised::has(s.mem, r, flag::MODAL) != is_modal;
            let is_page = document == window::document(s.interpreter, s.mem);
            let why = if is_open(s.interpreter, s.mem, r) {
                if !is_other {
                    return Next::Return(Value::UNDEFINED);
                }
                match is_modal {
                    true => {
                        "The dialog is already open as a non-modal dialog, and therefore cannot be opened as a modal dialog."
                    }
                    false => {
                        "The dialog is already open as a modal dialog, and therefore cannot be opened as a non-modal dialog."
                    }
                }
            } else if !is_modal {
                ""
            } else if !is_connected(s.mem, r) {
                "The element is not in a Document."
            } else if !is_page {
                "Invalid for dialogs within documents that are not fully active."
            } else if raised::has(s.mem, r, flag::SHOWS) {
                "The dialog is already open as a Popover, and therefore cannot be opened as a modal dialog."
            } else {
                ""
            };
            if !why.is_empty() {
                return match s.at(D).as_int() {
                    Some(context) => exception::next_of(s, context, "InvalidStateError", why),
                    None => Next::Return(Value::UNDEFINED),
                };
            }
            let source = s.at(C);
            toggling::fires(s, r, true, source, GOT, TOLD)
        }
        TOLD => {
            let cannot = is_modal
                && (!is_connected(s.mem, r)
                    || s.mem.get(r).owner() != window::document(s.interpreter, s.mem)
                    || raised::has(s.mem, r, flag::SHOWS));
            if s.at(GOT) == Value::FALSE || is_open(s.interpreter, s.mem, r) || cannot {
                return Next::Return(Value::UNDEFINED);
            }
            let source = s.at(C);
            toggling::queue(s.interpreter, s.mem, r, DIALOG, true, source);
            let (name, empty) = (open_name(s.interpreter), Value::name(Name::EMPTY.0));
            element::change_of(s.interpreter, s.mem, r, name, Some(empty));
            if is_modal {
                raised::set(s.mem, r, flag::MODAL, true);
                if !raised::is_on_top(s.mem, r) {
                    raised::add(s.mem, r);
                }
            }
            let before = kept::focused(s.mem, document).unwrap_or(Ref::NONE);
            raised::edit(s.mem, r).before[DIALOG] = before;
            let until = popover::ancestor(s.interpreter.store, s.mem, r, None);
            let given = [
                until.map_or(Value::HOLE, Value::object),
                Value::int(popover::FIRES),
                Value::object(document),
            ];
            s.run(
                web(s.interpreter.store).raised.hide_until,
                given,
                GOT,
                HIDDEN,
            )
        }
        _ => {
            let given = [s.at(A), Value::TRUE];
            s.run_last(web(s.interpreter.store).raised.focuses, given)
        }
    }
}

/// "Close the dialog" in `A` with the result in `B`, or a hole for none. `C`: the source, an element or null.
///
/// Chrome 159 differs from §4.11.4: the next frame fires `close`, and where nothing had the focus before, nothing has it now.
pub fn close(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// Who had the focus before, if it gets it back.
    const BEFORE: usize = OWN + 1;
    const TOLD: i32 = 1;
    const GIVES: i32 = 2;
    const LAST: i32 = 3;
    let r = s.object(A);
    match s.stage() {
        0 | TOLD if !is_open(s.interpreter, s.mem, r) => {}
        0 => {
            let source = s.at(C);
            return toggling::fires(s, r, false, source, GOT, TOLD);
        }
        TOLD => {
            let (result, source) = (s.at(B), s.at(C));
            rendering::closes(s.interpreter, s.mem, r);
            toggling::queue(s.interpreter, s.mem, r, DIALOG, false, source);
            let name = open_name(s.interpreter);
            element::change_of(s.interpreter, s.mem, r, name, None);
            let was_modal = raised::has(s.mem, r, flag::MODAL);
            if was_modal {
                raised::remove(s.mem, r);
                raised::set(s.mem, r, flag::MODAL, false);
            }
            let of = raised::edit(s.mem, r);
            if result != Value::HOLE {
                of.result = result;
            }
            (of.asked, of.asker) = (Value::HOLE, Value::HOLE);
            let before = std::mem::replace(&mut of.before[DIALOG], Ref::NONE);
            let document = s.mem.get(r).owner();
            let is_in = |of| shadow::includes(s.mem, r, of);
            let has = kept::focused(s.mem, document).is_some_and(is_in);
            let goes = was_modal || has;
            if has && before.is_none() {
                let given = [Value::HOLE, Value::int(0)];
                return s.run_last(web(s.interpreter.store).refocus, given);
            }
            if goes && !before.is_none() {
                return s.give(BEFORE, Value::object(before), GIVES);
            }
        }
        GIVES => {
            let before = s.object(BEFORE);
            return toggling::gives_back(s, before, GOT, LAST);
        }
        _ => {}
    }
    Next::Return(Value::UNDEFINED)
}

/// "Request to close" the dialog in `A` with the result in `B`, or a hole for none. `C`: the source, an element or null.
pub fn request_close(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    if s.stage() != 0 {
        raised::set(s.mem, r, flag::FORCED, false);
        return Next::Return(Value::UNDEFINED);
    }
    if !is_open(s.interpreter, s.mem, r) || !is_connected(s.mem, r) {
        return Next::Return(Value::UNDEFINED);
    }
    let (result, source) = (s.at(B), s.at(C));
    let Some(watcher) = raised::edit(s.mem, r).watchers[DIALOG].some() else {
        // Of a document that no window shows.
        return Next::Return(Value::UNDEFINED);
    };
    let of = raised::edit(s.mem, r);
    (of.asked, of.asker) = (result, source);
    raised::set(s.mem, r, flag::FORCED, true);
    let given = [raised::watcher_value(watcher), Value::FALSE];
    s.run(web(s.interpreter.store).raised.asks_watcher, given, OWN, 1)
}

/// The dialog that a submit with `method=dialog` closes: the nearest around the form, where it is open.
pub fn around(interpreter: &Interpreter<'_>, mem: &Mem, form: Ref<Node>) -> Option<Ref<Node>> {
    let states = States {
        store: interpreter.store,
        mem,
    };
    let found = states.ancestors(form).find(|r| is_dialog(mem, *r))?;
    is_open(interpreter, mem, found).then_some(found)
}

/// "Light dismiss open dialogs", its "nearest clicked dialog" for a press or a release at the node. `is_outside`: it was not within the
/// box of the dialog that the node is, so it hit its backdrop.
pub fn clicked(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    at: Ref<Node>,
    is_outside: bool,
) -> Option<Ref<Node>> {
    if is_outside && is_open(interpreter, mem, at) && raised::has(mem, at, flag::MODAL) {
        return None;
    }
    let above = |r: &Ref<Node>| shadow::flat_parent(interpreter.store, mem, *r);
    let mut path = std::iter::successors(Some(at), above);
    path.find(|r| is_open(interpreter, mem, *r))
}
