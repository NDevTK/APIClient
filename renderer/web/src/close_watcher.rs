//! HTML §6.10 Close requests and close watchers: who hears of the key Escape, and the interface with which a script does. What there is of
//! them is in `renderer_dom::raised`.

use crate::abort;
use crate::event;
use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::popover;
use crate::state::States;
use crate::window;
use renderer_dom::Tree;
use renderer_dom::raised::{self, Watcher, flag};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Store;

/// §6.10.3 The CloseWatcher interface.
pub const CLOSE_WATCHER: &[Built] = &[
    does(NEW, |call| {
        let r = platform::make(call.interpreter, call.mem, Home::CloseWatcher, Value::HOLE);
        let document = window::document(call.interpreter, call.mem);
        let watcher = raised::watch(call.mem, document, Value::object(r), false);
        let state = raised::watcher_value(watcher);
        platform::set(call.mem, r, Home::CloseWatcher, state);
        let signal = call.given_field(0, 0);
        if abort::is_aborted(call.mem, signal) {
            raised::unwatch(call.mem, document, watcher);
        } else if let Some(signal) = signal.as_object() {
            abort::does_then(call.mem, signal, Value::object(r));
        }
        platform::made(call, r)
    }),
    steps("requestClose", 1, |s| {
        if s.stage() != 0 {
            return Next::Return(Value::UNDEFINED);
        }
        let given = [platform::state(s.mem, s.this_node()), Value::FALSE];
        let machine = web(s.interpreter.store).raised.asks_watcher;
        s.run(machine, given, OWN, 1)
    }),
    steps("close", 1, |s| {
        if s.stage() != 0 {
            return Next::Return(Value::UNDEFINED);
        }
        let given = [platform::state(s.mem, s.this_node())];
        s.run(
            web(s.interpreter.store).raised.closes_watcher,
            given,
            OWN,
            1,
        )
    }),
    does("destroy", |call| {
        destroy(call);
        Ok(Value::UNDEFINED)
    }),
];

fn destroy(call: &mut Call<'_, '_>) {
    let this = call.this.as_object().expect("checked by who calls");
    destroys(call.interpreter, call.mem, this);
}

/// "Destroy", which the abort of its signal does too.
pub fn destroys(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let document = window::document(interpreter, mem);
    raised::unwatch(mem, document, raised::watcher_of(platform::state(mem, r)));
}

/// Its "get enabled state".
fn is_enabled(store: &Store, mem: &Mem, watcher: Ref<Watcher>) -> bool {
    let of = mem.get(watcher);
    let element = of.of.as_object().filter(|r| mem.get(*r).is_node());
    let Some(r) = element.filter(|_| of.is_popover != Value::TRUE) else {
        return true;
    };
    let states = States { store, mem };
    raised::has(mem, r, flag::FORCED) || states.closed_by(r) != "none"
}

/// "Request to close" the close watcher in `A`. `B`: "requireHistoryActionActivation". Whether the request went on, so that it is
/// closed or was before.
pub fn asks(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const CAN: usize = OWN + 1;
    const ASKED: i32 = 1;
    const CLOSES: i32 = 2;
    let watcher = raised::watcher_of(s.at(A));
    let document = window::document(s.interpreter, s.mem);
    let store: &Store = s.interpreter.store;
    match s.stage() {
        0 => {
            let is_one = raised::is_active(s.mem, document, watcher)
                && is_enabled(store, s.mem, watcher)
                && s.mem.get(watcher).is_asking == 0;
            if !is_one {
                return Next::Return(Value::TRUE);
            }
            if s.mem.get(watcher).is_popover == Value::TRUE {
                return s.to(CLOSES);
            }
            let can = s.at(B) != Value::TRUE
                || raised::may_group(s.mem, document) && window::may_hold(s.interpreter, s.mem);
            s.set(CAN, Value::boolean(can));
            s.mem.edit(watcher).is_asking = 1;
            let flags = if can { event::flag::CANCELABLE } else { 0 };
            let new = event::create(s.interpreter, s.mem, Home::Event, "cancel", flags, &[]);
            let at = s.mem.get(watcher).of;
            let given = [Value::object(new), at, Value::int(0)];
            s.run(web(store).dispatch, given, GOT, ASKED)
        }
        ASKED => {
            s.mem.edit(watcher).is_asking = 0;
            if s.at(GOT) != Value::FALSE {
                return s.to(CLOSES);
            }
            debug_assert!(
                s.at(CAN) == Value::TRUE,
                "an event that is not cancelable is not canceled"
            );
            window::holds(s.interpreter, s.mem);
            Next::Return(Value::FALSE)
        }
        CLOSES => {
            let given = [s.at(A)];
            s.run(web(store).raised.closes_watcher, given, GOT, 3)
        }
        _ => Next::Return(Value::TRUE),
    }
}

/// "Close" the close watcher in `A`, with its close action.
pub fn closes(s: &mut Step<'_, '_>) -> Next {
    let watcher = raised::watcher_of(s.at(A));
    let document = window::document(s.interpreter, s.mem);
    let store: &Store = s.interpreter.store;
    if !raised::is_active(s.mem, document, watcher) || !is_enabled(store, s.mem, watcher) {
        return Next::Return(Value::UNDEFINED);
    }
    raised::unwatch(s.mem, document, watcher);
    let of = s.mem.get(watcher);
    let (of, is_popover) = (of.of, of.is_popover == Value::TRUE);
    let r = of.as_object().expect("a CloseWatcher or an element");
    if is_popover {
        let how = Value::int(popover::FOCUSES | popover::FIRES);
        let given = [of, how, Value::NULL, Value::NULL];
        return s.run_last(web(store).raised.hide_popover, given);
    }
    if s.mem.get(r).is_node() {
        let raised = raised::edit(s.mem, r);
        let source = match raised.asker {
            Value::HOLE => Value::NULL,
            source => source,
        };
        let given = [of, raised.asked, source];
        return s.run_last(web(store).raised.close_dialog, given);
    }
    let new = event::create(s.interpreter, s.mem, Home::Event, "close", 0, &[]);
    let given = [Value::object(new), of, Value::int(0)];
    s.run_last(web(store).dispatch, given)
}

/// "Process close watchers", for a close request of the person's: whether there was one that heard of it.
pub fn escapes(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// The last group, a `Row`, and how many of it were asked.
    const GROUP: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    const HEARD: usize = OWN + 3;
    let document = window::document(s.interpreter, s.mem);
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let all = raised::last_group(s.mem, document);
        let all = all.into_iter().map(raised::watcher_value);
        let all = List::default().extend(s.mem, all.collect::<Vec<_>>());
        let all = Row::value(Row::of(s.mem, all));
        s.set(GROUP, all);
        s.set_number(DONE, 0.0);
        s.set(GOT, Value::TRUE);
        s.set(HEARD, Value::FALSE);
    }
    let done = s.number(DONE);
    let next = s.mem.get(s.row(GROUP)).cells.get(s.mem, done as u32);
    let Some(next) = next.filter(|_| s.at(GOT) != Value::FALSE) else {
        if raised::layers(s.mem, document).is_some_and(|of| of.allowed > 0) {
            raised::edit_layers(s.mem, document).allowed -= 1;
        }
        return Next::Return(s.at(HEARD));
    };
    s.set_number(DONE, done + 1.0);
    if is_enabled(store, s.mem, raised::watcher_of(next)) {
        s.set(HEARD, Value::TRUE);
    }
    let given = [next, Value::TRUE];
    s.run(web(store).raised.asks_watcher, given, GOT, 1)
}
