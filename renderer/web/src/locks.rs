//! Web Locks API: the locks of the document's storage key. Who runs the page has the "lock request queues" of all pages of that key and says which request
//! has its lock (`does`); where a path is on its own, the page has them itself.

pub mod does;

use crate::abort;
use crate::exception;
use crate::given::Given;
use crate::member::{Built, steps, web};
use crate::request::{self, Request as Asked, Use};
use crate::{frames, member, platform, root, tasks};
use does::{Broken, Does, Done, How, Info};
use renderer_heap::{List, Mem, Record, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::promise::{self, Reaction};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;
use std::collections::HashMap;

record! {
    /// The requests of a storage key that are not over, in the order they were made, those that have their lock among them.
    pub struct Queue = 182 {
        /// Whether nobody but the path has them.
        is_apart: u16,
        /// The number of the last.
        last: u32,
        all: List<Value>,
    }
}

record! {
    /// §2.6.1 Lock Requests, and the lock that one has.
    pub struct Request = 183 {
        /// A `state`.
        state: u16,
        number: u32,
        /// A `How`.
        how: u32,
        is_exclusive: u32,
        name: Value,
        callback: Value,
        /// "Released promise".
        released: Value,
        /// An AbortSignal, or a hole.
        signal: Value,
        realm: Ref<Realm>,
    }
}

mod state {
    /// Who runs the page did not say yet what becomes of it.
    pub const ASKED: u16 = 0;
    pub const WAITS: u16 = 1;
    pub const HELD: u16 = 2;
}

fn value(r: Ref<Request>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// The request that a value names, if it is one.
pub fn of_value(mem: &Mem, v: Value) -> Option<Ref<Request>> {
    let r = v.as_handle::<{ tag::STATE }, Request>()?;
    (mem.kind_of(r) == Request::KIND).then_some(r)
}

fn known(mem: &Mem, v: Value) -> Ref<Request> {
    of_value(mem, v).expect("a request for a lock")
}

fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Queue> {
    let of = root::partition(interpreter, mem);
    if let Some(known) = mem.get(of).locks.some() {
        return known;
    }
    let (new, _) = mem.make::<Queue>(0);
    mem.edit(of).locks = new;
    new
}

fn all(mem: &Mem, queue: Ref<Queue>) -> Vec<Ref<Request>> {
    let all = mem.get(queue).all.iter(mem);
    all.map(|v| known(mem, v)).collect()
}

fn sets(mem: &mut Mem, queue: Ref<Queue>, all: Vec<Ref<Request>>) {
    let list = std::mem::take(&mut mem.edit(queue).all).cut(mem, 0);
    mem.edit(queue).all = list.extend(mem, all.into_iter().map(value));
}

/// Whether it was there.
fn take_out(mem: &mut Mem, queue: Ref<Queue>, r: Ref<Request>) -> bool {
    let mut left = all(mem, queue);
    let at = left.iter().position(|of| *of == r);
    if let Some(at) = at {
        left.remove(at);
        sets(mem, queue, left);
    }
    at.is_some()
}

fn name_of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Vec<u16> {
    text::units(interpreter.store, mem, mem.get(r).name)
}

/// It has its lock, or none where `is_held` is false: a task runs its callback.
fn grants(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, is_held: bool) {
    let of = mem.edit(r);
    of.state = state::HELD;
    let realm = of.realm;
    let granted = web(interpreter.store).lock_granted;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        tasks::queue(
            interpreter,
            mem,
            granted,
            [value(r), Value::boolean(is_held)],
        );
    });
}

/// §2.6.2 "process the lock request queue" of each name: those whose turn it is have their lock.
fn process(interpreter: &mut Interpreter<'_>, mem: &mut Mem, queue: Ref<Queue>) {
    // Of the requests of a name so far, whether one is exclusive.
    let mut before: HashMap<Vec<u16>, bool> = HashMap::new();
    for r in all(mem, queue) {
        let of = mem.get(r);
        let (state, is_exclusive) = (of.state, of.is_exclusive != 0);
        if state == state::ASKED {
            continue;
        }
        let name = name_of(interpreter, mem, r);
        let known = before.get(&name).copied();
        if state == state::WAITS
            && known.is_none_or(|has_exclusive| !has_exclusive && !is_exclusive)
        {
            grants(interpreter, mem, r, true);
        }
        before.insert(name, is_exclusive || known.unwrap_or(false));
    }
}

/// Another request took its lock away.
fn breaks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, queue: Ref<Queue>, r: Ref<Request>) {
    take_out(mem, queue, r);
    let (realm, released) = (mem.get(r).realm, mem.get(r).released);
    let settles = web(interpreter.store).lock_settles;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let why = "Lock broken by another request with the 'steal' option.";
        let error = exception::object(interpreter, mem, "AbortError", why);
        let broken = [released, Value::object(error), Value::TRUE];
        tasks::queue(interpreter, mem, settles, broken);
    });
}

/// §3.2.1 "request a lock", where the page has the queues itself.
fn comes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, queue: Ref<Queue>, r: Ref<Request>) {
    let how = mem.get(r).how;
    let name = name_of(interpreter, mem, r);
    let others = all(mem, queue).into_iter();
    let others = others.filter(|of| *of != r && mem.get(*of).state != state::ASKED);
    let others: Vec<_> = others
        .filter(|of| name_of(interpreter, mem, *of) == name)
        .collect();
    if how == How::Steals as u32 {
        for of in &others {
            if mem.get(*of).state == state::HELD {
                breaks(interpreter, mem, queue, *of);
            }
        }
        // It goes before all that wait.
        take_out(mem, queue, r);
        let rest = all(mem, queue);
        sets(mem, queue, std::iter::once(r).chain(rest).collect());
    }
    if how == How::IfFree as u32 {
        let is_shared = |of: &Ref<Request>| mem.get(*of).is_exclusive == 0;
        if !(others.is_empty() || is_shared(&r) && others.iter().all(is_shared)) {
            take_out(mem, queue, r);
            return grants(interpreter, mem, r, false);
        }
    }
    mem.edit(r).state = state::WAITS;
    process(interpreter, mem, queue);
}

/// The kinds of `Does`, by the first cell of the `Row` that `Asked::module` has. The second is the request, its number or a promise.
const ASKS: i32 = 0;
const ENDS: i32 = 1;
const LISTS: i32 = 2;

fn asks(interpreter: &Interpreter<'_>, mem: &mut Mem, act: i32, what: Value) {
    let cells = [Value::int(act), what];
    request::asks_own(interpreter, mem, Use::Locks, "about:locks", cells);
}

/// It has no lock from here on and waits for none.
fn is_over(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let queue = queue(interpreter, mem);
    if !take_out(mem, queue, r) {
        return;
    }
    if mem.get(queue).is_apart != 0 {
        return process(interpreter, mem, queue);
    }
    let number = Value::number(mem.get(r).number.into());
    asks(interpreter, mem, ENDS, number);
}

/// §2.6.4 "signal to abort the request": who has a lock keeps it, and lets it go before its callback runs. Its promise.
///
/// Chrome 159 has those behind one that waited wait until another lock is free, where "abort the request" lets them go on.
pub fn withdraws(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Value {
    let of = mem.get(r);
    let (is_held, number) = (of.state == state::HELD, Value::number(of.number.into()));
    let (released, realm) = (of.released, of.realm);
    let queue = frames::within(interpreter, mem, realm, |interpreter, mem| {
        queue(interpreter, mem)
    });
    if !is_held && take_out(mem, queue, r) && mem.get(queue).is_apart == 0 {
        asks(interpreter, mem, ENDS, number);
    }
    released
}

/// The document or the worker of this realm is no more, and nor are its locks.
pub fn is_left(interpreter: &mut Interpreter<'_>, mem: &mut Mem, realm: Ref<Realm>) {
    let of = frames::within(interpreter, mem, realm, |interpreter, mem| {
        root::partition(interpreter, mem)
    });
    let Some(queue) = mem.get(of).locks.some() else {
        return;
    };
    let (own, rest): (Vec<_>, Vec<_>) = all(mem, queue)
        .into_iter()
        .partition(|r| mem.get(*r).realm == realm);
    if own.is_empty() {
        return;
    }
    sets(mem, queue, rest);
    if mem.get(queue).is_apart != 0 {
        return process(interpreter, mem, queue);
    }
    for r in own {
        let number = Value::number(mem.get(r).number.into());
        asks(interpreter, mem, ENDS, number);
    }
}

/// What this request asks for.
pub fn of_request(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Asked>) -> Option<Does> {
    if mem.get(r).purpose() != Use::Locks {
        return None;
    }
    let cells = *mem.get(Row::at(mem.get(r).module)).cells;
    let cell = |i| cells.get(mem, i).expect("each cell of an act");
    Some(match cell(0).as_int().expect("which act it is") {
        ASKS => {
            let r = known(mem, cell(1));
            let of = mem.get(r);
            let how = [How::Waits, How::IfFree, How::Steals];
            Does::Asks {
                number: of.number,
                name: name_of(interpreter, mem, r),
                is_exclusive: of.is_exclusive != 0,
                how: how[of.how as usize],
            }
        }
        ENDS => Does::Ends(cell(1).as_number().expect("its number") as u32),
        LISTS => Does::Lists,
        act => unreachable!("{act} is no act"),
    })
}

/// This came of what the request asked.
pub fn did(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Asked>, done: &Done) {
    let cells = std::mem::replace(&mut mem.edit(r).module, Value::HOLE);
    let cells = *mem.get(Row::at(cells)).cells;
    let [act, what] = [0, 1].map(|i| cells.get(mem, i).expect("each cell of an act"));
    let act = act.as_int().expect("which act it is");
    let queue = queue(interpreter, mem);
    if *done == Done::Apart && mem.get(queue).is_apart == 0 {
        mem.edit(queue).is_apart = 1;
        for r in all(mem, queue) {
            if mem.get(r).state == state::ASKED {
                comes(interpreter, mem, queue, r);
            }
        }
    }
    match act {
        ASKS => {
            let r = known(mem, what);
            // One that nobody wants any more was given up behind this.
            let waits = mem.get(r).state == state::ASKED && all(mem, queue).contains(&r);
            match done {
                Done::Has if waits => grants(interpreter, mem, r, true),
                Done::Not if waits => {
                    take_out(mem, queue, r);
                    grants(interpreter, mem, r, false);
                }
                _ => {}
            }
        }
        LISTS => {
            let lists = match done {
                Done::Lists(lists) => lists.clone(),
                _ => own_lists(interpreter, mem, queue),
            };
            tells(interpreter, mem, what, &lists);
        }
        _ => {}
    }
}

/// Another page took a lock of the document whose realm runs.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, Broken(number): Broken) {
    let queue = queue(interpreter, mem);
    let mut all = all(mem, queue).into_iter();
    if let Some(r) = all.find(|r| mem.get(*r).number == number) {
        breaks(interpreter, mem, queue, r);
    }
}

pub const NAVIGATOR: &[Built] = &[member::does("locks", |call| {
    platform::same(call, "locks", Home::LockManager)
})];

pub const LOCK: &[Built] = &[
    member::does("name", |call| {
        let of = platform::state(call.mem, call.this_node());
        Ok(call.mem.get(known(call.mem, of)).name)
    }),
    member::does("mode", |call| {
        let of = platform::state(call.mem, call.this_node());
        let is_exclusive = call.mem.get(known(call.mem, of)).is_exclusive != 0;
        Ok(mode(call.interpreter.store, is_exclusive))
    }),
];

fn mode(store: &Store, is_exclusive: bool) -> Value {
    let mode = if is_exclusive { "exclusive" } else { "shared" };
    Value::name(store.name(mode).0)
}

/// Whether the document has a storage key, and else what request() and query() give.
fn denied(s: &mut Step<'_, '_>) -> Option<Next> {
    if root::has_origin(s.interpreter, s.mem) {
        return None;
    }
    let why = "Access to the Locks API is denied in this context.";
    Some(exception::next(s, "SecurityError", why))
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
        if let Some(denied) = denied(s) {
            return denied;
        }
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
        let queue = queue(s.interpreter, s.mem);
        let of = s.mem.edit(queue);
        of.last += 1;
        let (number, is_apart) = (of.last, of.is_apart != 0);
        let (r, of) = s.mem.make::<Request>(0);
        (of.number, of.is_exclusive) = (number, (!is_shared).into());
        of.how = match (if_free, steals) {
            (true, _) => How::IfFree,
            (_, true) => How::Steals,
            _ => How::Waits,
        } as u32;
        (of.name, of.callback) = (name, callback);
        (of.released, of.signal) = (released, signal);
        of.realm = s.interpreter.realm;
        let list = std::mem::take(&mut s.mem.edit(queue).all).push(s.mem, value(r));
        s.mem.edit(queue).all = list;
        if let Some(signal) = signal.as_object() {
            abort::does_then(s.mem, signal, value(r));
        }
        match is_apart {
            true => comes(s.interpreter, s.mem, queue, r),
            false => asks(s.interpreter, s.mem, ASKS, value(r)),
        }
        Next::Return(released)
    }),
    // §3.2.2 query ( ).
    steps("query", 0, |s| {
        if let Some(denied) = denied(s) {
            return denied;
        }
        let promise = s.interpreter.new_promise(s.mem);
        let queue = queue(s.interpreter, s.mem);
        match s.mem.get(queue).is_apart != 0 {
            true => {
                let lists = own_lists(s.interpreter, s.mem, queue);
                tells(s.interpreter, s.mem, promise, &lists);
            }
            false => asks(s.interpreter, s.mem, LISTS, promise),
        }
        Next::Return(promise)
    }),
];

/// What the snapshot of a path calls its documents. Chrome has 32 random digits for each.
const CLIENT: &str = "A3F1C2D4E5B60718293A4B5C6D7E8F90";

/// §3.2.2 "snapshot the lock state", where the page has the queues itself.
fn own_lists(interpreter: &Interpreter<'_>, mem: &Mem, queue: Ref<Queue>) -> [Vec<Info>; 2] {
    let of_state = |is_held| {
        let all = all(mem, queue).into_iter();
        let all = all.filter(|r| (mem.get(*r).state == state::HELD) == is_held);
        let info = |r| Info {
            name: name_of(interpreter, mem, r),
            is_exclusive: mem.get(r).is_exclusive != 0,
            client: CLIENT.to_owned(),
        };
        all.map(info).collect()
    };
    [of_state(true), of_state(false)]
}

/// A task has the promise be fulfilled with a LockManagerSnapshot of these.
fn tells(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value, lists: &[Vec<Info>; 2]) {
    let [held, pending] = lists.each_ref().map(|list| {
        let mut infos = List::default();
        for of in list {
            let parts = [
                (
                    "clientId",
                    Value::name(interpreter.store.name(&of.client).0),
                ),
                ("mode", mode(interpreter.store, of.is_exclusive)),
                ("name", text::of_units(mem, &of.name)),
            ];
            let info = plain(interpreter, mem, &parts);
            infos = infos.push(mem, info);
        }
        interpreter.array(mem, infos)
    });
    let snapshot = plain(interpreter, mem, &[("held", held), ("pending", pending)]);
    let given = [promise, snapshot, Value::FALSE];
    tasks::queue(interpreter, mem, Machine::Settle, given);
}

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
    let r = known(s.mem, request);
    let released = s.mem.get(r).released;
    match s.stage() {
        0 => {
            let is_held = s.at(B) == Value::TRUE;
            if !promise::is_pending(s.mem, released) {
                is_over(s.interpreter, s.mem, r);
                return Next::Return(Value::UNDEFINED);
            }
            if let Some(signal) = s.mem.get(r).signal.as_object() {
                abort::does_not(s.mem, signal, request);
            }
            let lock = match is_held {
                true => Value::object(platform::make(s.interpreter, s.mem, Home::Lock, request)),
                false => Value::NULL,
            };
            let waiting = s.interpreter.new_promise(s.mem);
            s.set(WAITING, waiting);
            s.catch_at(THREW);
            let callback = s.mem.get(r).callback;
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
    let r = known(s.mem, s.at(A));
    is_over(s.interpreter, s.mem, r);
    let promise = s.mem.get(r).released;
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
