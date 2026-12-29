//! Web Locks API: the locks of the document's storage key, of which each path has its own and this window is the only one to ask.

use crate::abort;
use crate::exception;
use crate::given::Given;
use crate::member::{Built, does, steps, web};
use crate::{platform, root, tasks};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::promise::{self, Reaction};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;

/// The cells of a request: its name, whether it is exclusive, the callback, the "released promise", the signal or null, and whether it
/// is held.
const NAME: u32 = 0;
const EXCLUSIVE: u32 = 1;
const CALLBACK: u32 = 2;
const RELEASED: u32 = 3;
const SIGNAL: u32 = 4;
const HELD: u32 = 5;

fn cell(mem: &Mem, request: Value, i: u32) -> Value {
    let cells = *mem.get(Row::at(request)).cells;
    cells.get(mem, i).expect("each part of a request")
}

/// The requests that are not over, those that are held among them, in the order they were made.
fn all(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Row> {
    let of = root::partition(interpreter, mem);
    if let Some(known) = mem.get(of).locks.some() {
        return known;
    }
    let new = Row::of(mem, List::default());
    mem.edit(of).locks = new;
    new
}

fn take_out(interpreter: &Interpreter<'_>, mem: &mut Mem, request: Value) {
    let row = all(interpreter, mem);
    let list = *mem.get(row).cells;
    let rest: Vec<Value> = list.iter(mem).filter(|v| *v != request).collect();
    let list = std::mem::take(&mut mem.edit(row).cells).cut(mem, 0);
    mem.edit(row).cells = list.extend(mem, rest);
}

fn is_same(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    a == b || text::whole(store, mem, a) == text::whole(store, mem, b)
}

/// §4.3 "grantable": nothing before it with its name is in the way.
fn is_free(store: &Store, mem: &Mem, before: &[Value], request: Value) -> bool {
    let name = cell(mem, request, NAME);
    let is_shared = cell(mem, request, EXCLUSIVE) != Value::TRUE;
    before.iter().all(|other| {
        !is_same(store, mem, cell(mem, *other, NAME), name)
            || is_shared && cell(mem, *other, EXCLUSIVE) != Value::TRUE
    })
}

/// §4.2 "process a lock request queue": those whose turn it is are held from here on, and their callbacks run as tasks.
fn process(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let row = all(interpreter, mem);
    let list: Vec<Value> = mem.get(row).cells.iter(mem).collect();
    for (i, request) in list.iter().enumerate() {
        let is_held = cell(mem, *request, HELD) == Value::TRUE;
        if !is_held && is_free(interpreter.store, mem, &list[..i], *request) {
            mem.get(Row::at(*request)).cells.set(mem, HELD, Value::TRUE);
            let granted = web(interpreter.store).lock_granted;
            tasks::queue(interpreter, mem, granted, [*request, Value::TRUE]);
        }
    }
}

pub const NAVIGATOR: &[Built] = &[does("locks", |call| {
    platform::same(call, "locks", Home::LockManager)
})];

pub const LOCK: &[Built] = &[
    does("name", |call| {
        Ok(cell(
            call.mem,
            platform::state(call.mem, call.this_node()),
            NAME,
        ))
    }),
    does("mode", |call| {
        let request = platform::state(call.mem, call.this_node());
        Ok(mode(call.interpreter, call.mem, request))
    }),
];

fn mode(interpreter: &Interpreter<'_>, mem: &Mem, request: Value) -> Value {
    let is_exclusive = cell(mem, request, EXCLUSIVE) == Value::TRUE;
    let mode = if is_exclusive { "exclusive" } else { "shared" };
    Value::name(interpreter.store.name(mode).0)
}

pub const MANAGER: &[Built] = &[
    // §3.2.1 request ( name, options, callback ).
    steps("request", 0, |s| {
        let store = s.interpreter.store;
        let (name, has_options) = (s.given(0), s.given(2) != Value::HOLE);
        let callback = if has_options { s.given(2) } else { s.given(1) };
        // The members of the options in the order of their names.
        let field = |i| {
            if has_options {
                s.given_field(1, i)
            } else {
                Value::HOLE
            }
        };
        let (if_free, mode) = (field(0) == Value::TRUE, field(1));
        let (signal, steals) = (field(2), field(3) == Value::TRUE);
        let is_shared =
            mode != Value::HOLE && text::whole(store, s.mem, mode).to_string() == "shared";
        let not_supported =
            |s: &mut Step<'_, '_>, why| exception::next(s, "NotSupportedError", why);
        if text::whole(store, s.mem, name).to_string().starts_with('-') {
            return not_supported(s, "Names cannot start with '-'.");
        }
        if steals && if_free {
            let why = "The 'steal' and 'ifAvailable' options cannot be used together.";
            return not_supported(s, why);
        }
        if steals && is_shared {
            let why = "The 'steal' option may only be used with 'exclusive' locks.";
            return not_supported(s, why);
        }
        if signal != Value::HOLE && (steals || if_free) {
            let which = if steals { "steal" } else { "ifAvailable" };
            let why = format!("The 'signal' and '{which}' options cannot be used together.");
            return not_supported(s, &why);
        }
        if let Some(reason) = abort::reason_of(s.mem, signal) {
            return Next::Throw(reason);
        }
        let released = s.interpreter.new_promise(s.mem);
        let cells = [
            name,
            Value::boolean(!is_shared),
            callback,
            released,
            signal,
            Value::FALSE,
        ];
        let cells = List::default().extend(s.mem, cells);
        let request = Row::value(Row::of(s.mem, cells));
        let row = all(s.interpreter, s.mem);
        if steals {
            for other in s.mem.get(row).cells.iter(s.mem).collect::<Vec<_>>() {
                let is_held = cell(s.mem, other, HELD) == Value::TRUE;
                if is_held && is_same(store, s.mem, cell(s.mem, other, NAME), name) {
                    take_out(s.interpreter, s.mem, other);
                    let why = "Lock broken by another request with the 'steal' option.";
                    let error = exception::object(s.interpreter, s.mem, "AbortError", why);
                    let broken = [
                        cell(s.mem, other, RELEASED),
                        Value::object(error),
                        Value::TRUE,
                    ];
                    tasks::queue(s.interpreter, s.mem, web(store).lock_settles, broken);
                }
            }
            // It goes before all that wait.
            let list: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
            let list = std::iter::once(request).chain(list);
            let list = List::default().extend(s.mem, list);
            s.mem.edit(row).cells = list;
        } else {
            let before: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
            if if_free && !is_free(store, s.mem, &before, request) {
                let granted = web(store).lock_granted;
                tasks::queue(s.interpreter, s.mem, granted, [request, Value::FALSE]);
                return Next::Return(released);
            }
            Row::push(s.mem, row, request);
            abort::rejects(s.mem, signal, released);
        }
        process(s.interpreter, s.mem);
        Next::Return(released)
    }),
    // §3.2.2 query ( ).
    does("query", |call| {
        let row = all(call.interpreter, call.mem);
        let list: Vec<Value> = call.mem.get(row).cells.iter(call.mem).collect();
        let client = Value::name(call.interpreter.store.name(CLIENT).0);
        let mut found = [List::default(), List::default()];
        for request in list {
            let parts = [
                ("clientId", client),
                ("mode", mode(call.interpreter, call.mem, request)),
                ("name", cell(call.mem, request, NAME)),
            ];
            let info = plain(call.interpreter, call.mem, &parts);
            let which = usize::from(cell(call.mem, request, HELD) != Value::TRUE);
            found[which] = std::mem::take(&mut found[which]).push(call.mem, info);
        }
        let [held, pending] = found.map(|list| call.interpreter.array(call.mem, list));
        let parts = [("held", held), ("pending", pending)];
        let snapshot = plain(call.interpreter, call.mem, &parts);
        let promise = call.interpreter.new_promise(call.mem);
        let given = [promise, snapshot, Value::FALSE];
        tasks::queue(call.interpreter, call.mem, Machine::Settle, given);
        Ok(promise)
    }),
];

/// What a snapshot calls the window. Chrome has 32 random digits for it.
const CLIENT: &str = "A3F1C2D4E5B60718293A4B5C6D7E8F90";

fn plain(interpreter: &mut Interpreter<'_>, mem: &mut Mem, parts: &[(&str, Value)]) -> Value {
    let above = interpreter.intrinsic(mem, Intrinsic::ObjectPrototype);
    let r = interpreter.object_of(mem, Class::Ordinary, above, &[]);
    for (name, value) in parts {
        let key = Key::Name(interpreter.store.name(name));
        interpreter.define_own(mem, r, key, *value, PLAIN);
    }
    Value::object(r)
}

/// The task of the request in `A` that got its lock, or did not where `B` is false: its callback runs, and what that returns is waited
/// for.
pub fn granted(s: &mut Step<'_, '_>) -> Next {
    /// What the callback returned, a promise of it, and whether that was thrown.
    const GOT: usize = OWN;
    const WAITING: usize = OWN + 1;
    const RETURNED: i32 = 1;
    const THREW: i32 = 2;
    const SETTLED: i32 = 3;
    let request = s.at(A);
    let released = cell(s.mem, request, RELEASED);
    match s.stage() {
        0 => {
            let is_held = s.at(B) == Value::TRUE;
            if !promise::is_pending(s.mem, released) {
                take_out(s.interpreter, s.mem, request);
                process(s.interpreter, s.mem);
                return Next::Return(Value::UNDEFINED);
            }
            let signal = cell(s.mem, request, SIGNAL);
            abort::rejects_no_more(s.mem, signal, released);
            let lock = match is_held {
                true => Value::object(platform::make(s.interpreter, s.mem, Home::Lock, request)),
                false => Value::NULL,
            };
            let waiting = s.interpreter.new_promise(s.mem);
            s.set(WAITING, waiting);
            s.catch_at(THREW);
            let callback = cell(s.mem, request, CALLBACK);
            s.call(callback, Value::UNDEFINED, &[lock], GOT, RETURNED)
        }
        RETURNED => {
            s.catch_no_more();
            let given = [s.at(WAITING), s.at(GOT), Value::FALSE];
            s.run(Machine::Settle, given, GOT, SETTLED)
        }
        THREW => {
            let error = s.caught();
            s.catch_no_more();
            let given = [s.at(WAITING), error, Value::TRUE];
            s.run(Machine::Settle, given, GOT, SETTLED)
        }
        _ => {
            let kind = Value::int(Reaction::Runs as i32);
            let machine = Value::int(web(s.interpreter.store).lock_released.number());
            let reaction = [kind, machine, request, Value::HOLE];
            s.interpreter.react(s.mem, s.at(WAITING), &reaction);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// What the callback of the request in `A` returned is settled: the lock is free, and `B`, or where `C` is true what was thrown, is
/// what request() gives.
pub fn released(s: &mut Step<'_, '_>) -> Next {
    let request = s.at(A);
    take_out(s.interpreter, s.mem, request);
    process(s.interpreter, s.mem);
    let promise = cell(s.mem, request, RELEASED);
    let given = [promise, s.at(B), s.at(renderer_js::machine::C)];
    s.run_last(web(s.interpreter.store).lock_settles, given)
}

/// Settles a promise that may be settled already.
pub fn settles(s: &mut Step<'_, '_>) -> Next {
    let promise = s.at(A);
    if !promise::is_pending(s.mem, promise) {
        return Next::Return(Value::UNDEFINED);
    }
    let given = [promise, s.at(B), s.at(renderer_js::machine::C)];
    s.run_last(Machine::Settle, given)
}
