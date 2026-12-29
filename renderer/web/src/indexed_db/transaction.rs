//! Indexed Database API 3.0 §2.7.1 Transaction lifecycle and §2.7.2 Transaction scheduling, and of §5 Algorithms those about a
//! transaction and its requests.

use super::keeping::{self, Known};
use super::operations;
use super::{
    Connection, Database, Mode, Request, State, StoreHandle, Transaction, error, fire, flag,
    names_of_indexes, names_of_stores, of_value, open, queue_in, realm_of, threw, value_of,
    without,
};
use crate::event::flag as event_flag;
use crate::member::web;
use crate::tasks;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;

/// How far a transaction is with who runs the page, of a database that others may have open.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Lock {
    /// Nothing is said of it: it did not come to its turn here, or upgrades, or is over.
    None,
    /// It waits for the transactions of other pages.
    Asked,
    Held,
    /// What it changed is on its way, and then it is kept.
    Commits,
    Kept,
}

impl Transaction {
    fn is_at(&self, lock: Lock) -> bool {
        self.lock == lock as u32
    }
}

/// Has the task that sees to the next request of a transaction wait, if there is one and none waits yet.
fn queue(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    let of = mem.edit(r);
    if of.is_started != 0 && of.is_queued == 0 && of.has_work() && !of.is_over() {
        of.is_queued = 1;
        let perform = web(interpreter.store).perform;
        queue_in(interpreter, mem, realm_of(mem, r), perform, value_of(r));
    }
}

/// §5.6 "asynchronously execute a request": it is put behind the others of its transaction.
pub fn ask(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let of = mem.get(r).transaction;
    let requests = std::mem::take(&mut mem.edit(of).requests).push(mem, value_of(r));
    mem.edit(of).requests = requests;
    queue(interpreter, mem, of);
}

/// §2.7.2 Transaction scheduling: starts those that no other keeps waiting, which one that was made before it does if a store is in the
/// scope of both and either writes.
pub fn start(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    let live: Vec<Ref<Transaction>> = mem.get(of).live.iter(mem).map(of_value).collect();
    let mut ready = Vec::new();
    for (i, r) in live.iter().enumerate() {
        let one = mem.get(*r);
        let waits_for = |other: &Ref<Transaction>| {
            let other = mem.get(*other);
            let writes = !one.is(Mode::Read) || !other.is(Mode::Read);
            let scope = *other.scope;
            writes
                && one
                    .scope
                    .iter(mem)
                    .any(|store| scope.iter(mem).any(|of| of == store))
        };
        if one.is_started == 0 && !live[..i].iter().any(waits_for) {
            ready.push(*r);
        }
    }
    for r in ready {
        // While one upgrades no other page has a connection.
        if keeping::is_shared(mem, of) && !mem.get(r).is(Mode::Upgrade) {
            if mem.get(r).is_at(Lock::None) {
                keeping::locks(interpreter, mem, r);
            }
        } else {
            begins(interpreter, mem, r);
        }
    }
}

/// No other transaction keeps this one waiting.
pub fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    mem.edit(r).is_started = 1;
    queue(interpreter, mem, r);
    rest(interpreter, mem, r);
}

/// §2.7.1 "a transaction can no longer become active": one that rests and has nothing to do is committed, and one that is committed
/// and has nothing to do ends.
pub fn rest(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    let of = mem.edit(r);
    if of.is_started == 0 || of.has_work() {
        return;
    }
    if of.state() == State::Inactive {
        of.state = State::Committing as u32;
    }
    if of.state() == State::Committing && of.is_queued == 0 {
        // Nothing else is queued for it any more.
        of.is_queued = 1;
        let finish = web(interpreter.store).finish_transaction;
        queue_in(interpreter, mem, realm_of(mem, r), finish, value_of(r));
    }
}

/// The task of a request: performs the first one that the transaction in `A` has, and fires its event.
pub fn perform(s: &mut Step<'_, '_>) -> Next {
    const REQUEST: usize = OWN;
    const GOT: usize = OWN + 1;
    const EVENT: usize = OWN + 2;
    /// How many changes the transaction had before.
    const MARK: usize = OWN + 3;
    const DID: i32 = 1;
    const THREW: i32 = 2;
    const TOLD: i32 = 3;
    const ENDED: i32 = 4;
    let r = of_value::<Transaction>(s.at(A));
    match s.stage() {
        0 => {
            let of = s.mem.edit(r);
            of.is_queued = 0;
            if of.is_over() || !of.has_work() {
                return s.to(ENDED);
            }
            let (list, next, mark) = (*of.requests, of.next, of.undo.len());
            of.next += 1;
            let request = list.get(s.mem, next).expect("a request that waits");
            s.set(REQUEST, request);
            s.set(MARK, Value::int(mark as i32));
            s.catch_at(THREW);
            s.run(web(s.interpreter.store).operate, [request], GOT, DID)
        }
        DID | THREW => {
            let is_error = s.stage() == THREW;
            if is_error {
                let error = s.caught();
                s.set(GOT, error);
                let mark = s.at(MARK).as_int().expect("a count") as u32;
                while s.mem.get(r).undo.len() > mark {
                    operations::undo(s.interpreter.store, s.mem, r);
                }
            }
            s.catch_no_more();
            let request = of_value::<Request>(s.at(REQUEST));
            let (is_committing, got) = (s.mem.get(r).state() == State::Committing, s.at(GOT));
            let is_quiet = s.mem.get(request).object == Value::HOLE;
            if is_error && is_quiet {
                let given = [value_of(r), got];
                return s.run(
                    web(s.interpreter.store).abort_transaction,
                    given,
                    GOT,
                    ENDED,
                );
            }
            if is_quiet {
                return s.to(ENDED);
            }
            let of = s.mem.edit(request);
            of.is_done = 1;
            (of.result, of.error) = match is_error {
                true => (Value::UNDEFINED, got),
                false => (got, Value::NULL),
            };
            let object = of.object;
            if !is_committing {
                s.mem.edit(r).state = State::Active as u32;
            }
            let (kind, flags) = match is_error {
                true => ("error", event_flag::BUBBLES | event_flag::CANCELABLE),
                false => ("success", 0),
            };
            fire(s, object, kind, flags, EVENT, (GOT, TOLD))
        }
        // §5.9 "fire a success event" and §5.10 "fire an error event", behind the dispatch.
        TOLD => {
            let request = of_value::<Request>(s.at(REQUEST));
            let failed = s.mem.get(request).error;
            let why = match s.mem.get(r).state() {
                State::Active => {
                    s.mem.edit(r).state = State::Inactive as u32;
                    if threw(s, EVENT) {
                        error(s, "AbortError", "Uncaught exception in event handler.")
                    } else if s.at(GOT) == Value::TRUE {
                        failed
                    } else {
                        Value::NULL
                    }
                }
                // Chrome 159 has the request hear of the error of a transaction that commits, and aborts then.
                State::Committing => failed,
                _ => Value::NULL,
            };
            if why == Value::NULL {
                return s.to(ENDED);
            }
            let abort = web(s.interpreter.store).abort_transaction;
            s.run(abort, [value_of(r), why], GOT, ENDED)
        }
        _ => {
            if !s.mem.get(r).has_work() {
                let of = s.mem.edit(r);
                let requests = std::mem::take(&mut of.requests);
                of.next = 0;
                let requests = requests.cut(s.mem, 0);
                s.mem.edit(r).requests = requests;
            }
            queue(s.interpreter, s.mem, r);
            rest(s.interpreter, s.mem, r);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// What a script still finds of a transaction's handles once it is over: their names as the transaction left them, whatever becomes of
/// the stores later.
fn freeze(store: &Store, mem: &mut Mem, r: Ref<Transaction>) {
    let handles: Vec<Ref<StoreHandle>> = mem.get(r).handles.iter(mem).map(of_value).collect();
    for handle in handles {
        let of = mem.get(handle).store;
        if mem.get(of).flags & flag::GONE == 0 {
            let name = mem.get(of).name;
            mem.edit(handle).name = name;
        }
        let names = names_of_indexes(store, mem, of);
        mem.edit(handle).names = names;
        let indexes: Vec<Ref<StoreHandle>> =
            mem.get(handle).indexes.iter(mem).map(of_value).collect();
        for handle in indexes {
            let of = mem.get(handle).index;
            if mem.get(of).flags & flag::GONE == 0 {
                let name = mem.get(of).name;
                mem.edit(handle).name = name;
            }
        }
    }
}

/// A transaction is over: what waited for it goes on.
fn leave(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    let names = names(interpreter.store, mem, r);
    mem.edit(r).names = names;
    freeze(interpreter.store, mem, r);
    let connection = mem.get(r).connection;
    let database = mem.get(connection).database;
    let live = std::mem::take(&mut mem.edit(database).live);
    let live = without(mem, live, value_of(r));
    mem.edit(database).live = live;
    mem.edit(r).undo = List::default();
    if keeping::is_shared(mem, database)
        && (mem.get(r).is_at(Lock::Asked) || mem.get(r).is_at(Lock::Held))
    {
        keeping::unlocks(interpreter, mem, r);
    }
    open::leaves(interpreter, mem, connection);
    start(interpreter, mem, database);
}

/// Whether who runs the page is to keep what the transaction did before it is told to have ended.
fn is_to_be_kept(mem: &Mem, r: Ref<Transaction>) -> bool {
    let of = mem.get(r);
    let database = mem.get(of.connection).database;
    let has_changes = of.is(Mode::Upgrade) || !of.undo.is_empty();
    mem.get(database).known == Known::Is as u32 && has_changes && !of.is_at(Lock::Kept)
}

/// §5.4 "commit a transaction", what is done once nothing of the one in `A` waits.
pub fn finish(s: &mut Step<'_, '_>) -> Next {
    const EVENT: usize = OWN;
    const GOT: usize = OWN + 1;
    const TOLD: i32 = 1;
    let r = of_value::<Transaction>(s.at(A));
    if s.stage() == 0 {
        if s.mem.get(r).is_over() || s.mem.get(r).is_at(Lock::Commits) {
            return Next::Return(Value::UNDEFINED);
        }
        if is_to_be_kept(s.mem, r) {
            // This has its turn once more as that is done.
            s.mem.edit(r).lock = Lock::Commits as u32;
            return s.run_last(web(s.interpreter.store).keeps_commit, [value_of(r)]);
        }
        s.mem.edit(r).state = State::Finished as u32;
        if s.mem.get(r).is(Mode::Upgrade) {
            let of = s.mem.get(s.mem.get(r).connection);
            let (database, version) = (of.database, of.version);
            s.mem.edit(database).told = version;
        }
        ends_upgrade(s.mem, r);
        leave(s.interpreter, s.mem, r);
        let object = s.mem.get(r).object;
        return fire(s, object, "complete", 0, EVENT, (GOT, TOLD));
    }
    leaves_open(s.interpreter, s.mem, r);
    Next::Return(Value::UNDEFINED)
}

/// "Set transaction's connection's associated database's upgrade transaction to null."
fn ends_upgrade(mem: &mut Mem, r: Ref<Transaction>) {
    if mem.get(r).is(Mode::Upgrade) {
        let database = mem.get(mem.get(r).connection).database;
        mem.edit(database).upgrade = Ref::NONE;
    }
}

/// The request that opens the database goes on without its transaction.
fn leaves_open(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    if let Some(request) = mem.get(r).opens.some() {
        mem.edit(request).transaction = Ref::NONE;
        let database = mem.get(mem.get(r).connection).database;
        open::queue(interpreter, mem, database);
    }
}

/// The realm of the transaction is no more. What it has asked to be kept is; else nothing of it holds, and nobody hears of that.
pub fn is_left(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    let is_kept = mem.get(r).is_at(Lock::Commits) || mem.get(r).is_at(Lock::Kept);
    while !is_kept && operations::undo(interpreter.store, mem, r) {}
    let of = mem.edit(r);
    of.state = if is_kept {
        State::Finished
    } else {
        State::Aborted
    } as u32;
    (of.requests, of.next) = (List::default(), 0);
    ends_upgrade(mem, r);
    leave(interpreter, mem, r);
}

/// Changes that one step takes back.
const PIECE: u32 = 64;

/// §5.5 "abort a transaction", the one in `A`, with the error in `B`, which is null where a script asked for it.
pub fn abort(s: &mut Step<'_, '_>) -> Next {
    let r = of_value::<Transaction>(s.at(A));
    if s.mem.get(r).is_over() {
        return Next::Return(Value::UNDEFINED);
    }
    for _ in 0..PIECE {
        s.work.charge(8);
        if !operations::undo(s.interpreter.store, s.mem, r) {
            let error = s.at(B);
            let of = s.mem.edit(r);
            (of.state, of.error) = (State::Aborted as u32, error);
            let (requests, next) = (std::mem::take(&mut of.requests), of.next);
            of.next = 0;
            let store = s.interpreter.store;
            for request in requests.iter(s.mem).skip(next as usize).collect::<Vec<_>>() {
                tasks::queue(s.interpreter, s.mem, web(store).fail_request, [request]);
            }
            tasks::queue(s.interpreter, s.mem, web(store).tell_abort, [value_of(r)]);
            if s.mem.get(r).is(Mode::Upgrade) {
                let connection = s.mem.get(r).connection;
                let database = s.mem.get(s.mem.get(connection).database);
                let (version, stores) = (database.version, *database.stores);
                let names = names_of_stores(store, s.mem, stores);
                let of = s.mem.edit(connection);
                (of.version, of.names, of.is_closing) = (version, names, 1);
            }
            leave(s.interpreter, s.mem, r);
            return Next::Return(Value::UNDEFINED);
        }
    }
    Next::More
}

/// The task of a request in `A` whose transaction was aborted before its turn came.
pub fn fail(s: &mut Step<'_, '_>) -> Next {
    const EVENT: usize = OWN;
    const GOT: usize = OWN + 1;
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let r = of_value::<Request>(s.at(A));
    let object = s.mem.get(r).object;
    if object == Value::HOLE {
        return Next::Return(Value::UNDEFINED);
    }
    let why = "The transaction was aborted, so the request cannot be fulfilled.";
    let error = error(s, "AbortError", why);
    let of = s.mem.edit(r);
    (of.is_done, of.result, of.error) = (1, Value::UNDEFINED, error);
    let flags = event_flag::BUBBLES | event_flag::CANCELABLE;
    fire(s, object, "error", flags, EVENT, (GOT, 1))
}

/// The task that tells of the abort of the transaction in `A`.
pub fn tell_abort(s: &mut Step<'_, '_>) -> Next {
    const EVENT: usize = OWN;
    const GOT: usize = OWN + 1;
    let r = of_value::<Transaction>(s.at(A));
    if s.stage() == 0 {
        ends_upgrade(s.mem, r);
        let object = s.mem.get(r).object;
        return fire(s, object, "abort", event_flag::BUBBLES, EVENT, (GOT, 1));
    }
    if let Some(request) = s.mem.get(r).opens.some() {
        let of = s.mem.edit(request);
        (of.is_done, of.result) = (0, Value::UNDEFINED);
    }
    leaves_open(s.interpreter, s.mem, r);
    Next::Return(Value::UNDEFINED)
}

/// A new transaction of a connection with these stores in its scope.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    connection: Ref<Connection>,
    mode: Mode,
    scope: List<Value>,
    durability: Value,
) -> Ref<Transaction> {
    let all = super::factory(interpreter, mem);
    let number = mem.edit(all);
    number.last += 1;
    let number = number.last;
    let (r, of) = mem.make::<Transaction>(0);
    (of.mode, of.connection, of.scope) = (mode as u16, connection, scope);
    of.number = number;
    (of.durability, of.error) = (durability, Value::NULL);
    let home = renderer_idl::Home::IDBTransaction;
    let object = crate::platform::make(interpreter, mem, home, value_of(r));
    mem.edit(r).object = Value::object(object);
    let database = mem.get(connection).database;
    let live = std::mem::take(&mut mem.edit(database).live).push(mem, value_of(r));
    mem.edit(database).live = live;
    r
}

/// The names of the stores in its scope, as a `Row`.
pub fn names(store: &Store, mem: &mut Mem, r: Ref<Transaction>) -> Value {
    let of = mem.get(r);
    if of.names != Value::HOLE {
        return of.names;
    }
    let stores = match of.is(Mode::Upgrade) {
        true => *mem.get(mem.get(of.connection).database).stores,
        false => *of.scope,
    };
    names_of_stores(store, mem, stores)
}
