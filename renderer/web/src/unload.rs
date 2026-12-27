//! HTML §7.5.9 Unloading documents: what a document's window hears before another document takes its place.

use crate::event::{self, flag};
use crate::member::web;
use crate::target::{OUTSIDE, OVERRIDES};
use crate::window;

use renderer_heap::Value;
use renderer_idl::Home;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;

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

/// "Unload" the document, as far as it is seen: Chrome 159 fires no `unload` any more.
pub fn hide(s: &mut Step<'_, '_>) -> Next {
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
        _ => Next::Return(Value::UNDEFINED),
    }
}
