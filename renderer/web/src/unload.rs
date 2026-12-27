//! HTML §7.5.9 Unloading documents: what a document's window hears before another document takes its place.

use crate::event::{self, flag};
use crate::frames;
use crate::member::web;
use crate::target::{OUTSIDE, OVERRIDES};
use crate::window;

use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::{Intrinsic, realm_value};

use renderer_js::text;

/// "Steps to fire beforeunload". Whether the page wants the person to be asked: whether they are, and that they are not before their
/// first act on the page, is for who shows it to say.
pub fn ask(s: &mut Step<'_, '_>) -> Next {
    const EVENT: usize = OWN;
    const GOT: usize = OWN + 1;
    let store = s.interpreter.store;
    if s.stage() == 0 {
        let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
        let home = Home::BeforeUnloadEvent;
        let event = event::create(
            s.interpreter,
            s.mem,
            home,
            "beforeunload",
            flag::CANCELABLE,
            &[],
        );

        s.set(EVENT, Value::object(event));
        let given = [
            Value::object(event),
            global,
            Value::int(OUTSIDE | OVERRIDES),
        ];
        return s.run(web(store).dispatch, given, GOT, 1);
    }
    let event = s.object(EVENT);
    let said = event::return_value(s.mem, event);
    let is_said = text::len(store, s.mem, said) > 0;
    s.return_boolean(is_said || s.at(GOT) != Value::TRUE)
}

/// "Unload a document and its descendants", as far as it is seen: Chrome 159 fires no `unload` any more. Those of its frames that another
/// renderer has hear of it there.
pub fn hide(s: &mut Step<'_, '_>) -> Next {
    /// A `Row` of the realms of the frames in it that did not hear it yet, the last first.
    const REST: usize = OWN + 1;
    let dispatch = web(s.interpreter.store).dispatch;
    match s.stage() {
        0 => {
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
            let window = window::window(s.interpreter, s.mem);
            s.mem.edit(window).is_hidden = 1;
            let (kind, flags) = ("visibilitychange", flag::BUBBLES);
            let event = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
            let document = Value::object(s.mem.get(window).document);
            let given = [Value::object(event), document, Value::int(OUTSIDE)];
            s.run(dispatch, given, OWN, 2)
        }
        2 => {
            let document = window::document(s.interpreter, s.mem);
            let inner = frames::below(s.interpreter, s.mem, document).into_iter();
            let inner = inner.filter_map(|frame| frames::realm_here(s.mem, frame));
            let mut inner = Vec::from_iter(inner.map(realm_value));
            inner.reverse();
            let inner = List::default().extend(s.mem, inner);
            let inner = Row::value(Row::of(s.mem, inner));
            s.set(REST, inner);
            s.to(3)
        }
        _ => {
            let rest = s.row(REST);
            let cells = s.mem.get(rest).cells;
            let Some(last) = cells.len().checked_sub(1) else {
                return Next::Return(Value::UNDEFINED);
            };
            let realm = cells.get(s.mem, last).expect("one of them");
            let cells = cells.cut(s.mem, last);
            s.mem.edit(rest).cells = cells;
            let hide = Value::int(web(s.interpreter.store).hide.number());
            s.run(Machine::InRealm, [realm, hide], OWN, 3)
        }
    }
}
