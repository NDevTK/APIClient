//! HTML §7.5.9 Unloading documents: what a document's window hears before another document takes its place.

use crate::event::{self, flag};
use crate::frames;
use crate::member::web;
use crate::reporting;
use crate::target::{OUTSIDE, OVERRIDES};
use crate::visibility;
use crate::visit::{self, Happened};
use crate::window;

use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::{Intrinsic, realm_value};

use renderer_js::text;

/// "Steps to fire beforeunload", of the document and those of its frames that are here. Whether one of them wants the person to be asked, who did
/// something with it before: it is told to who runs the page where `A` is the frame of the outermost.
pub fn ask(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const EVENT: usize = OWN + 1;
    /// See `inner`.
    const REST: usize = OWN + 2;
    const IS_ASKED: usize = OWN + 3;
    let store = s.interpreter.store;
    match s.stage() {
        0 => {
            begins(s);
            s.set(IS_ASKED, Value::FALSE);
            let home = Home::BeforeUnloadEvent;
            let flags = flag::CANCELABLE;
            let event = event::create(s.interpreter, s.mem, home, "beforeunload", flags, &[]);
            s.set(EVENT, Value::object(event));
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            let how = Value::int(OUTSIDE | OVERRIDES);
            let given = [Value::object(event), global, how];
            return s.run(web(store).dispatch, given, GOT, 1);
        }
        1 => {
            let said = event::return_value(s.mem, s.object(EVENT));
            let is_asked = text::len(store, s.mem, said) > 0 || s.at(GOT) != Value::TRUE;
            let may = frames::flags(s.interpreter, s.mem).may_show_dialogs();
            let is_asked = is_asked && may && window::is_touched(s.interpreter, s.mem);
            s.set(IS_ASKED, Value::boolean(is_asked));
            let rest = inner(s);
            s.set(REST, rest);
        }
        _ if s.at(GOT) == Value::TRUE => s.set(IS_ASKED, Value::TRUE),
        _ => {}
    }
    if let Some(realm) = next(s, REST) {
        let ask = Value::int(web(store).ask_to_leave.number());
        return s.run(Machine::InRealm, [realm, ask], GOT, 2);
    }
    ends(s);
    let is_asked = s.at(IS_ASKED);
    if !matches!(s.at(A), Value::HOLE | Value::UNDEFINED) {
        visit::happened(s.interpreter, s.mem, || {
            Happened::MayLeave(is_asked == Value::TRUE)
        });
    }
    Next::Return(is_asked)
}

/// From here on no document of the agent shows a dialog: §8.9.1 "cannot show simple dialogs", by its "termination nesting level" and what is left by.
fn begins(s: &mut Step<'_, '_>) {
    let site = window::site(s.interpreter, s.mem);
    s.mem.edit(site).leaving += 1;
}

fn ends(s: &mut Step<'_, '_>) {
    let site = window::site(s.interpreter, s.mem);
    s.mem.edit(site).leaving -= 1;
}

/// A `Row` of the realms of the frames that stand in the document here, the last first.
fn inner(s: &mut Step<'_, '_>) -> Value {
    let document = window::document(s.interpreter, s.mem);
    let inner = frames::below(s.interpreter, s.mem, document).into_iter();
    let inner = inner.filter_map(|frame| frames::realm_here(s.mem, frame));
    let mut inner = Vec::from_iter(inner.map(realm_value));
    inner.reverse();
    let inner = List::default().extend(s.mem, inner);
    Row::value(Row::of(s.mem, inner))
}

/// Takes the next of them.
fn next(s: &mut Step<'_, '_>, rest: usize) -> Option<Value> {
    let rest = s.row(rest);
    let cells = *s.mem.get(rest).cells;
    let last = cells.len().checked_sub(1)?;
    let realm = cells.get(s.mem, last).expect("one of them");
    let cells = std::mem::take(&mut s.mem.edit(rest).cells).cut(s.mem, last);
    s.mem.edit(rest).cells = cells;
    Some(realm)
}

/// "Unload a document and its descendants", as far as it is seen: Chrome 159 fires no `unload` any more. Those of its frames that another
/// renderer has hear of it there.
pub fn hide(s: &mut Step<'_, '_>) -> Next {
    /// See `inner`.
    const REST: usize = OWN + 1;
    let dispatch = web(s.interpreter.store).dispatch;
    match s.stage() {
        0 => {
            begins(s);
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            let flags = flag::BUBBLES | flag::CANCELABLE;
            let (home, given) = (Home::PageTransitionEvent, [("persisted", Value::FALSE)]);
            let event = event::create(s.interpreter, s.mem, home, "pagehide", flags, &given);
            let given = [
                Value::object(event),
                global,
                Value::int(OUTSIDE | OVERRIDES),
            ];
            s.run(dispatch, given, OWN, 1)
        }
        1 => {
            if visibility::is_hidden(s.interpreter, s.mem) {
                return s.to(2);
            }
            let window = window::window(s.interpreter, s.mem);
            s.mem.edit(window).is_hidden = 1;
            visibility::tells(s, 2)
        }
        2 => {
            let inner = inner(s);
            s.set(REST, inner);
            s.to(3)
        }
        _ => {
            let Some(realm) = next(s, REST) else {
                reporting::leaves(s.interpreter, s.mem);
                ends(s);
                return Next::Return(Value::UNDEFINED);
            };
            let hide = Value::int(web(s.interpreter.store).hide.number());
            s.run(Machine::InRealm, [realm, hide], OWN, 3)
        }
    }
}
