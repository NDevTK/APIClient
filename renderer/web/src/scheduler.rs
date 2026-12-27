//! Prioritized Task Scheduling §2: the Scheduler, and the controllers and signals that have a priority.
//!
//! Residual. Not covered: setPriority() of a signal whose tasks wait already. The next diff builds: tasks that a signal knows and
//! gives another place in the loop. Absence shows as: such a task keeps the turn it had when it was posted.

use crate::abort;
use crate::event;
use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::tasks::{self, Turn};
use renderer_heap::{Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, promise};
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;

const PRIORITIES: [&str; 3] = ["user-visible", "user-blocking", "background"];
const TURNS: [Turn; 3] = [Turn::Visible, Turn::Blocking, Turn::Background];

fn priority(store: &Store, mem: &Mem, v: Value) -> u32 {
    let word = text::whole(store, mem, v).to_string();
    let place = PRIORITIES.iter().position(|of| *of == word);
    place.expect("a value of the enumeration") as u32
}

fn word(call: &Call<'_, '_>, priority: u32) -> Value {
    Value::name(call.interpreter.store.name(PRIORITIES[priority as usize]).0)
}

pub const WINDOW: &[Built] = &[does("scheduler", |call| {
    platform::same(call, "scheduler", Home::Scheduler)
})];

pub const SCHEDULER: &[Built] = &[
    // §2.2 postTask ( callback, options ).
    steps("postTask", 0, |s| {
        let (callback, delay) = (s.given(0), s.given_field(1, 0));
        let (given, signal) = (s.given_field(1, 1), s.given_field(1, 2));
        if let Some(reason) = abort::reason_of(s.mem, signal) {
            return Next::Throw(reason);
        }
        let store = s.interpreter.store;
        let of_signal = signal
            .as_object()
            .filter(|r| platform::implements(store, s.mem, *r, Home::TaskSignal));
        let place = match (given, of_signal) {
            (Value::HOLE, Some(signal)) => s.mem.get(abort::of(s.mem, signal)).priority,
            (Value::HOLE, None) => 0,
            (given, _) => priority(store, s.mem, given),
        };
        let promise = s.interpreter.new_promise(s.mem);
        abort::rejects(s.mem, signal, promise);
        let delay = delay.as_number().expect("a time of milliseconds");
        let (posted, turn) = (web(store).posted, TURNS[place as usize]);
        tasks::queue_by(
            s.interpreter,
            s.mem,
            posted,
            [callback, promise, signal],
            delay,
            turn,
        );
        Next::Return(promise)
    }),
    does("yield", |call| {
        let promise = call.interpreter.new_promise(call.mem);
        let given = [promise, Value::UNDEFINED, Value::FALSE];
        let (interpreter, mem) = (&*call.interpreter, &mut *call.mem);
        tasks::queue_by(interpreter, mem, Machine::Settle, given, 0.0, Turn::Yields);
        Ok(promise)
    }),
];

/// The task of a callback in `A`: its result is the promise's in `B`, unless the signal in `C` is aborted before.
pub fn posted(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const RETURNED: i32 = 1;
    const THREW: i32 = 2;
    let (promise, signal) = (s.at(B), s.at(C));
    if !promise::is_pending(s.mem, promise) {
        return Next::Return(Value::UNDEFINED);
    }
    if s.stage() == 0 {
        s.catch_at(THREW);
        return s.call(s.at(A), Value::UNDEFINED, &[], GOT, RETURNED);
    }
    abort::rejects_no_more(s.mem, signal, promise);
    let (result, threw) = match s.stage() {
        THREW => (s.caught(), Value::TRUE),
        _ => (s.at(GOT), Value::FALSE),
    };
    s.run_last(Machine::Settle, [promise, result, threw])
}

/// §2.5 The TaskController interface.
pub const CONTROLLER: &[Built] = &[
    does(NEW, |call| {
        let place = priority(call.interpreter.store, call.mem, call.given_field(0, 0));
        let signal = abort::make_of_task(call.interpreter, call.mem, place);
        let home = Home::TaskController;
        let r = platform::make(call.interpreter, call.mem, home, Value::object(signal));
        platform::made(call, r)
    }),
    steps("setPriority", 1, |s| {
        if s.stage() != 0 {
            return Next::Return(Value::UNDEFINED);
        }
        let new = priority(s.interpreter.store, s.mem, s.given(0));
        let signal = platform::state(s.mem, s.this_node());
        let r = abort::of(s.mem, signal.as_object().expect("a controller's signal"));
        let old = std::mem::replace(&mut s.mem.edit(r).priority, new);
        if old == new {
            return Next::Return(Value::UNDEFINED);
        }
        let old = Value::name(s.interpreter.store.name(PRIORITIES[old as usize]).0);
        let (home, given) = (Home::TaskPriorityChangeEvent, [("previousPriority", old)]);
        let event = event::create(s.interpreter, s.mem, home, "prioritychange", 0, &given);
        let given = [Value::object(event), signal, Value::int(0)];
        s.run(web(s.interpreter.store).dispatch, given, OWN, 1)
    }),
];

pub const SIGNAL: &[Built] = &[does("priority", |call| {
    let r = abort::of(call.mem, call.this_node());
    Ok(word(call, call.mem.get(r).priority))
})];
