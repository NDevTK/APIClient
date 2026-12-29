//! DOM §3 Aborting ongoing activities.

use crate::close_watcher;
use crate::coming;
use crate::event;
use crate::exception;
use crate::given::Given;
use crate::locks;
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::request::{self, Request};
use crate::streams::{self, Do, task};
use crate::target::{self, Listener, Listeners};
use crate::tasks;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop, promise};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step, operands};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};

record! {
    /// What an AbortSignal keeps.
    pub struct Signal = 46 {
        /// Whether it hangs on others: "dependent".
        depends: u16,
        /// Of a TaskSignal, the place of its priority in `scheduler::PRIORITIES`.
        pub priority: u32,
        /// "Abort reason", a hole while it is not aborted.
        reason: Value,
        /// "Abort algorithms": by turns the list a listener is taken out of, and the listener.
        removes: List<Value>,
        /// The same of streams, `Row`s of tasks for `streams::run`, promises that are rejected with the reason, requests of `fetch()` that
        /// are given up, those of `locks`, and each CloseWatcher that is destroyed.
        does: List<Value>,
        sources: List<Value>,
        dependents: List<Value>,
    }
}

pub fn of(mem: &Mem, r: Ref<Object>) -> Ref<Signal> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a signal has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Signal> {
    let this = call.this.as_object();
    of(
        call.mem,
        this.expect("`this` is checked before an algorithm runs"),
    )
}

/// Whether the value is a signal that is aborted.
pub fn is_aborted(mem: &Mem, signal: Value) -> bool {
    let signal = signal.as_object().map(|r| mem.get(of(mem, r)));
    signal.is_some_and(|signal| signal.reason != Value::HOLE)
}

/// Why the signal is aborted, if the value is one that is.
pub fn reason_of(mem: &Mem, signal: Value) -> Option<Value> {
    let reason = mem.get(of(mem, signal.as_object()?)).reason;
    (reason != Value::HOLE).then_some(reason)
}

/// Has the signal, if the value is one, take the listener out of the list when it is aborted.
pub fn removes(mem: &mut Mem, signal: Value, list: Ref<Listeners>, listener: Ref<Listener>) {
    if let Some(signal) = signal.as_object() {
        let signal = of(mem, signal);
        let pair = [
            Value::handle::<{ tag::STATE }, _>(list),
            Value::handle::<{ tag::STATE }, _>(listener),
        ];
        let removes = std::mem::take(&mut mem.edit(signal).removes).extend(mem, pair);
        mem.edit(signal).removes = removes;
    }
}

/// Has the signal do these tasks when it is aborted.
pub fn does_then(mem: &mut Mem, signal: Ref<Object>, tasks: Value) {
    let signal = of(mem, signal);
    let does = std::mem::take(&mut mem.edit(signal).does).push(mem, tasks);
    mem.edit(signal).does = does;
}

/// Has the abort of the signal, if the value is one, reject the promise.
pub fn rejects(mem: &mut Mem, signal: Value, promise: Value) {
    if let Some(signal) = signal.as_object() {
        does_then(mem, signal, promise);
    }
}

/// The promise is settled without it.
pub fn rejects_no_more(mem: &mut Mem, signal: Value, promise: Value) {
    if let Some(signal) = signal.as_object() {
        does_not(mem, signal, promise);
    }
}

/// Has the abort of the signal, if the value is one, give the request up and reject its promise: Fetch §5.6 "abort a fetch() call".
pub fn ends(mem: &mut Mem, signal: Value, r: Ref<Request>) {
    if let Some(signal) = signal.as_object() {
        does_then(mem, signal, request::value(r));
    }
}

/// The request has its answer without its signal, which ends nothing of it any more.
pub fn is_answered(mem: &mut Mem, r: Ref<Request>) {
    let signal = mem.get(r).signal;
    if let Some(of) = signal.as_object() {
        does_not(mem, of, request::value(r));
        lets_go(mem, signal);
    }
}

pub fn does_not(mem: &mut Mem, signal: Ref<Object>, tasks: Value) {
    let signal = of(mem, signal);
    let does = cells(mem, *mem.get(signal).does).into_iter();
    let does: Vec<Value> = does.filter(|of| *of != tasks).collect();
    let does = List::default().extend(mem, does);
    mem.edit(signal).does = does;
}

pub fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem, reason: Value) -> Ref<Object> {
    let (r, new) = mem.make::<Signal>(0);
    new.reason = reason;
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::AbortSignal, state)
}

/// §2.3 The TaskSignal interface of Prioritized Task Scheduling: a signal with a priority.
pub fn make_of_task(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    priority: u32,
) -> Ref<Object> {
    let (r, new) = mem.make::<Signal>(0);
    (new.reason, new.priority) = (Value::HOLE, priority);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::TaskSignal, state)
}

/// The reason that is given, or that of who gives none.
fn reason(interpreter: &mut Interpreter<'_>, mem: &mut Mem, given: Value) -> Value {
    match given {
        Value::UNDEFINED | Value::HOLE => {
            let why = "signal is aborted without reason";
            Value::object(exception::object(interpreter, mem, "AbortError", why))
        }
        given => given,
    }
}

pub const CONTROLLER: &[Built] = &[
    does(NEW, |call| {
        let signal = Value::object(make(call.interpreter, call.mem, Value::HOLE));
        let r = platform::make(call.interpreter, call.mem, Home::AbortController, signal);
        platform::made(call, r)
    }),
    does("signal", |call| Ok(signal_of(call))),
    does("abort", |call| {
        let given = operands([signal_of(call), call.given(0)]);
        Err(Stop::Run(web(call.interpreter.store).abort, given))
    }),
];

fn signal_of(call: &Call<'_, '_>) -> Value {
    let this = call.this.as_object();
    platform::state(
        call.mem,
        this.expect("`this` is checked before an algorithm runs"),
    )
}

pub const SIGNAL: &[Built] = &[
    does("abort", |call| {
        let reason = reason(call.interpreter, call.mem, call.given(0));
        Ok(Value::object(make(call.interpreter, call.mem, reason)))
    }),
    does("timeout", |call| {
        let time = call.given(0).as_number().expect("a number was made of it");
        let signal = Value::object(make(call.interpreter, call.mem, Value::HOLE));
        let abort = web(call.interpreter.store).time_out;
        tasks::queue_later(call.interpreter, call.mem, abort, [signal], time);
        Ok(signal)
    }),
    does("any", any),
    does("aborted", |call| {
        Ok(Value::boolean(
            call.mem.get(this(call)).reason != Value::HOLE,
        ))
    }),
    does("reason", |call| match call.mem.get(this(call)).reason {
        Value::HOLE => Ok(Value::UNDEFINED),
        reason => Ok(reason),
    }),
    steps("throwIfAborted", 0, |s| {
        let this = s.object(B);
        match s.mem.get(of(s.mem, this)).reason {
            Value::HOLE => Next::Return(Value::UNDEFINED),
            reason => Next::Throw(reason),
        }
    }),
];

/// The task of a signal that a time ends.
pub fn time_out(s: &mut Step<'_, '_>) -> Next {
    let why = exception::object(s.interpreter, s.mem, "TimeoutError", "signal timed out");
    let given = [s.at(A), Value::object(why)];
    s.run_last(web(s.interpreter.store).abort, given)
}

fn cells(mem: &Mem, list: Cells<Value>) -> Vec<Value> {
    (0..list.len()).filter_map(|i| list.get(mem, i)).collect()
}

fn any(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = *call.mem.get(Row::at(call.given(0))).cells;
    let signals = cells(call.mem, given);
    Ok(dependent(call.interpreter, call.mem, &signals))
}

fn state(mem: &Mem, signal: Value) -> Ref<Signal> {
    of(mem, signal.as_object().expect("it was converted"))
}

/// "Create a dependent abort signal" of these signals.
pub fn dependent(interpreter: &mut Interpreter<'_>, mem: &mut Mem, signals: &[Value]) -> Value {
    if let Some(reason) = signals.iter().find_map(|signal| reason_of(mem, *signal)) {
        return Value::object(make(interpreter, mem, reason));
    }
    let new = Value::object(make(interpreter, mem, Value::HOLE));
    let mut sources = Vec::new();
    for signal in signals {
        let of = mem.get(state(mem, *signal));
        if of.depends == 0 {
            sources.push(*signal);
        } else {
            sources.extend(cells(mem, *of.sources));
        }
    }
    for (i, source) in sources.iter().enumerate() {
        if sources[..i].contains(source) {
            continue;
        }
        let r = state(mem, *source);
        let dependents = std::mem::take(&mut mem.edit(r).dependents).push(mem, new);
        mem.edit(r).dependents = dependents;
    }
    let sources = List::default().extend(mem, sources);
    let r = state(mem, new);
    let of = mem.edit(r);
    (of.depends, of.sources) = (1, sources);
    new
}

/// Has the dependent signal, if the value is one, hang on nothing any more: nobody would hear of its abort.
pub fn lets_go(mem: &mut Mem, signal: Value) {
    let Some(r) = signal.as_object().map(|r| of(mem, r)) else {
        return;
    };
    for source in cells(mem, *mem.get(r).sources) {
        let source = state(mem, source);
        let left = cells(mem, *mem.get(source).dependents).into_iter();
        let left: Vec<Value> = left.filter(|of| *of != signal).collect();
        let left = List::default().extend(mem, left);
        mem.edit(source).dependents = left;
    }
    mem.edit(r).sources = List::default();
}

/// "Signal abort" on the signal in `A` with the reason in `B`, or none.
pub fn abort(s: &mut Step<'_, '_>) -> Next {
    /// A `Row` of the signals that are aborted, and how many of them had their event.
    const ALL: usize = OWN;
    const DONE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    if s.stage() == 0 {
        let signal = of(s.mem, s.object(A));
        if s.mem.get(signal).reason != Value::HOLE {
            return Next::Return(Value::UNDEFINED);
        }
        let given = s.at(B);
        let reason = reason(s.interpreter, s.mem, given);
        s.mem.edit(signal).reason = reason;
        let mut all = vec![s.at(A)];
        for dependent in cells(s.mem, *s.mem.get(signal).dependents) {
            let r = of(s.mem, dependent.as_object().expect("a signal"));
            if s.mem.get(r).reason == Value::HOLE {
                s.mem.edit(r).reason = reason;
                all.push(dependent);
            }
        }
        let all = List::default().extend(s.mem, all);
        let all = Row::value(Row::of(s.mem, all));
        s.set(ALL, all);
        s.set_number(DONE, 0.0);
    }
    // "Run the abort steps" of the next.
    let (all, done) = (*s.mem.get(s.row(ALL)).cells, s.number(DONE));
    let Some(object) = all.get(s.mem, done as u32) else {
        return Next::Return(Value::UNDEFINED);
    };
    let signal = of(s.mem, object.as_object().expect("a signal"));
    let does = *s.mem.get(signal).does;
    if let Some(tasks) = does.get(s.mem, 0) {
        does_not(s.mem, object.as_object().expect("a signal"), tasks);
        if let Some(r) = tasks
            .as_object()
            .filter(|r| s.mem.get(*r).is(Class::Platform))
        {
            close_watcher::destroys(s.interpreter, s.mem, r);
            return s.to(1);
        }
        let mut promise = match locks::of_value(s.mem, tasks) {
            Some(r) => locks::withdraws(s.interpreter, s.mem, r),
            None => tasks,
        };
        if let Some(r) = request::of_value(s.mem, tasks) {
            request::cancel(s.interpreter, s.mem, r);
            promise = s.mem.get(r).promise;
            if let Some(body) = s.mem.get(r).coming.some() {
                let reason = s.mem.get(signal).reason;
                let mut all = vec![task(Do::Reject, [promise, reason])];
                all.extend(coming::aborts(s.mem, body, reason));
                let (machine, given) = streams::doing(s.interpreter.store, s.mem, &all);
                return s.run(machine, given, GOT, 1);
            }
        }
        if promise.as_object().is_some() {
            if !promise::is_pending(s.mem, promise) {
                return s.to(1);
            }
            let reason = s.mem.get(signal).reason;
            return s.run(Machine::Settle, [promise, reason, Value::TRUE], GOT, 1);
        }
        let streams = web(s.interpreter.store).streams;
        return s.run(streams, [tasks, Value::UNDEFINED, Value::FALSE], GOT, 1);
    }
    s.set_number(DONE, done + 1.0);
    let removes = cells(s.mem, *s.mem.get(signal).removes);
    s.mem.edit(signal).removes = List::default();
    for pair in removes.as_chunks::<2>().0 {
        let list = pair[0].as_handle::<{ tag::STATE }, _>();
        let listener = pair[1].as_handle::<{ tag::STATE }, _>();
        let (list, listener) = (list.expect("a list"), listener.expect("a listener"));
        target::remove(s.mem, list, listener);
    }
    let new = event::create(s.interpreter, s.mem, Home::Event, "abort", 0, &[]);
    let given = [Value::object(new), object, Value::int(0)];
    let dispatch: Machine = web(s.interpreter.store).dispatch;
    s.run(dispatch, given, GOT, 1)
}
