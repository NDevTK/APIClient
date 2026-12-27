//! Indexed Database API 3.0 §5.1 Opening a database connection, §5.2 Closing a database connection, §5.3 Deleting a database and §5.7
//! Upgrading a database.

use super::operations::{Change, Op, note};
use super::transaction::{self, start};
use super::{
    Connection, Database, Mode, ObjectStore, Request, State, Transaction, error, factory, fire,
    fire_versions, flag, is_same, names_of_stores, of_value, threw, value_of, without,
};
use crate::event::flag as event_flag;
use crate::member::web;
use crate::{platform, tasks};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};

/// How far a request to open or to delete a database is, its `phase`.
const NEW: u32 = 0;
/// The other connections were told, and it waits until they are closed.
const WAITS: u32 = 1;
/// It waits for the end of its upgrade transaction.
const UPGRADES: u32 = 2;

/// The database by this name, which may not exist yet: see `Database`.
pub fn database(interpreter: &Interpreter<'_>, mem: &mut Mem, name: Value) -> Ref<Database> {
    let all = factory(interpreter, mem);
    let list = *mem.get(all).databases;
    let is_it = |r: &Ref<Database>| is_same(interpreter.store, mem, mem.get(*r).name, name);
    if let Some(known) = list.iter(mem).map(of_value).find(is_it) {
        return known;
    }
    let (new, of) = mem.make::<Database>(0);
    of.name = name;
    let list = std::mem::take(&mut mem.edit(all).databases).push(mem, value_of(new));
    mem.edit(all).databases = list;
    new
}

/// Has the task wait that sees to the first request in the database's queue.
pub fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    if !mem.get(of).queue.is_empty() {
        let proceed = web(interpreter.store).proceed;
        tasks::queue(interpreter, mem, proceed, [value_of(of)]);
    }
}

/// §2.8.2 Connection queues: puts a new request behind those for the same name.
pub fn ask(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    name: Value,
    op: Op,
    version: Value,
) -> Value {
    let database = database(interpreter, mem, name);
    let given = List::default().extend(mem, [value_of(database), version]);
    let given = Row::value(Row::of(mem, given));
    let (r, of) = mem.make::<Request>(0);
    (of.op, of.given, of.source) = (op as u16, given, Value::NULL);
    (of.result, of.error) = (Value::UNDEFINED, Value::NULL);
    let object = platform::make(interpreter, mem, Home::IDBOpenDBRequest, value_of(r));
    mem.edit(r).object = Value::object(object);
    let is_first = mem.get(database).queue.is_empty();
    let list = std::mem::take(&mut mem.edit(database).queue).push(mem, value_of(r));
    mem.edit(database).queue = list;
    if is_first {
        queue(interpreter, mem, database);
    }
    Value::object(object)
}

/// §5.2 "close a database connection".
pub fn close(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Connection>) {
    let of = mem.get(r);
    if of.is_closing != 0 {
        return;
    }
    let stores = *mem.get(of.database).stores;
    let names = names_of_stores(interpreter.store, mem, stores);
    let of = mem.edit(r);
    (of.is_closing, of.names) = (1, names);
    leaves(interpreter, mem, r);
}

/// Takes the connection out of those of its database once it is closed: when its "close pending flag" is set and no transaction of it
/// goes on.
pub fn leaves(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Connection>) {
    let (is_closing, database) = (mem.get(r).is_closing != 0, mem.get(r).database);
    let live = *mem.get(database).live;
    let is_mine = |of: Value| mem.get(of_value::<Transaction>(of)).connection == r;
    if !is_closing || live.iter(mem).any(is_mine) {
        return;
    }
    let all = std::mem::take(&mut mem.edit(database).connections);
    let rest = without(mem, all, value_of(r));
    mem.edit(database).connections = rest;
    queue(interpreter, mem, database);
}

/// Sees to the first request in the queue of the database in `A`, as far as it can go on.
pub fn proceed(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const EVENT: usize = OWN + 1;
    /// A `Row` of the connections that are to hear of the new version, and how many did.
    const TOLD: usize = OWN + 2;
    const DONE: usize = OWN + 3;

    const TELLS: i32 = 1;
    const BLOCKED: i32 = 2;
    const UPGRADED: i32 = 3;
    const STOPPED: i32 = 4;
    const ENDED: i32 = 5;

    let database = of_value::<Database>(s.at(A));
    let Some(first) = s.mem.get(database).queue.get(s.mem, 0) else {
        return Next::Return(Value::UNDEFINED);
    };
    let r = of_value::<Request>(first);
    let of = s.mem.get(r);
    let (is_open, phase, given) = (
        of.op == Op::Open as u16,
        of.phase,
        *s.mem.get(Row::at(of.given)).cells,
    );
    let old = s.mem.get(database).version;
    let wanted = given.get(s.mem, 1).expect("the version that is asked for");
    let wanted = match wanted.as_number() {
        Some(version) => version as u64,
        None => old.max(1),
    };
    let versions = [
        Value::number(old as f64),
        if is_open {
            Value::number(wanted as f64)
        } else {
            Value::NULL
        },
    ];
    let end = |s: &mut Step<'_, '_>, result: Result<Value, Value>| {
        let queue = std::mem::take(&mut s.mem.edit(database).queue);
        let rest = without(s.mem, queue, first);
        s.mem.edit(database).queue = rest;
        let of = s.mem.edit(r);
        of.is_done = 1;
        (of.result, of.error) = match result {
            Ok(result) => (result, Value::NULL),
            Err(error) => (Value::UNDEFINED, error),
        };
        let object = of.object;
        match result {
            Err(_) => {
                let flags = event_flag::BUBBLES | event_flag::CANCELABLE;
                fire(s, object, "error", flags, EVENT, (GOT, ENDED))
            }
            Ok(_) if is_open => fire(s, object, "success", 0, EVENT, (GOT, ENDED)),
            Ok(_) => fire_versions(s, object, "success", versions, EVENT, (GOT, ENDED)),
        }
    };
    match s.stage() {
        0 if phase == NEW => {
            if is_open && old > wanted {
                let why = format!(
                    "The requested version ({wanted}) is less than the existing version ({old})."
                );
                let error = error(s, "VersionError", &why);
                return end(s, Err(error));
            }
            if is_open && old == wanted {
                let connection = connect(s, database, wanted);
                return end(s, Ok(connection));
            }
            let others = *s.mem.get(database).connections;
            let others: Vec<Value> = others.iter(s.mem).collect();
            let others = List::default().extend(s.mem, others);
            let others = Row::value(Row::of(s.mem, others));
            s.set(TOLD, others);
            s.give(DONE, Value::int(0), TELLS)
        }
        TELLS => {
            let others = *s.mem.get(s.row(TOLD)).cells;
            let done = s.at(DONE).as_int().expect("a count") as u32;
            if let Some(next) = others.get(s.mem, done) {
                s.set(DONE, Value::int(done as i32 + 1));
                let next = s.mem.get(of_value::<Connection>(next));
                if next.is_closing != 0 {
                    return s.to(TELLS);
                }
                let object = next.object;
                return fire_versions(s, object, "versionchange", versions, EVENT, (GOT, TELLS));
            }
            s.mem.edit(r).phase = WAITS;
            if s.mem.get(database).connections.is_empty() {
                return s.to(0);
            }
            let object = s.mem.get(r).object;
            fire_versions(s, object, "blocked", versions, EVENT, (GOT, BLOCKED))
        }
        BLOCKED => s.to(0),
        0 if phase == WAITS => {
            if !s.mem.get(database).connections.is_empty() {
                return Next::Return(Value::UNDEFINED);
            }
            if is_open {
                let object = upgrade(s, database, r, wanted);
                return fire_versions(s, object, "upgradeneeded", versions, EVENT, (GOT, UPGRADED));
            }
            let of = s.mem.edit(database);
            (of.version, of.told) = (0, 0);
            let stores = std::mem::take(&mut of.stores);
            for store in stores.iter(s.mem).collect::<Vec<_>>() {
                s.mem.edit(of_value::<ObjectStore>(store)).flags |= flag::GONE;
            }
            end(s, Ok(Value::UNDEFINED))
        }
        UPGRADED => {
            let of = s.mem.get(r).transaction;
            if s.mem.get(of).state() != State::Active {
                return Next::Return(Value::UNDEFINED);
            }
            s.mem.edit(of).state = State::Inactive as u32;
            if threw(s, EVENT) {
                let why = "Uncaught exception in event handler.";
                let given = [value_of(of), error(s, "AbortError", why)];
                return s.run(
                    web(s.interpreter.store).abort_transaction,
                    given,
                    GOT,
                    STOPPED,
                );
            }
            transaction::rest(s.interpreter, s.mem, of);
            Next::Return(Value::UNDEFINED)
        }
        0 => {
            debug_assert!(phase == UPGRADES, "the phases of a request that waits");
            // Until its transaction told how it ended.
            if !s.mem.get(r).transaction.is_none() {
                return Next::Return(Value::UNDEFINED);
            }
            let by = given.get(s.mem, 2).expect("its upgrade transaction");
            let by = s.mem.get(of_value::<Transaction>(by));
            let connection = by.connection;
            if by.state() == State::Aborted {
                let why = "Version change transaction was aborted in upgradeneeded event handler.";
                let error = error(s, "AbortError", why);
                return end(s, Err(error));
            }
            if s.mem.get(connection).is_closing != 0 {
                let error = error(s, "AbortError", "The connection was closed.");
                return end(s, Err(error));
            }
            let object = s.mem.get(connection).object;
            end(s, Ok(object))
        }
        ENDED => {
            queue(s.interpreter, s.mem, database);
            Next::Return(Value::UNDEFINED)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// A new connection to the database.
fn connect(s: &mut Step<'_, '_>, database: Ref<Database>, version: u64) -> Value {
    let (r, of) = s.mem.make::<Connection>(0);
    (of.database, of.version) = (database, version);
    let object = platform::make(s.interpreter, s.mem, Home::IDBDatabase, value_of(r));
    s.mem.edit(r).object = Value::object(object);
    let all = std::mem::take(&mut s.mem.edit(database).connections).push(s.mem, value_of(r));
    s.mem.edit(database).connections = all;
    Value::object(object)
}

/// §5.7 "upgrade a database" as far as its event. Returns the request's object.
fn upgrade(s: &mut Step<'_, '_>, database: Ref<Database>, r: Ref<Request>, version: u64) -> Value {
    let connection = connect(s, database, version);
    let object = connection.as_object().expect("the object of a connection");
    let of = super::state::<Connection>(s.mem, object);
    let durability = Value::name(s.interpreter.store.name("default").0);
    let scope = List::default();
    let by = transaction::make(s.interpreter, s.mem, of, Mode::Upgrade, scope, durability);
    let old = Value::number(s.mem.get(database).version as f64);
    note(s.mem, by, Change::Version, [value_of(database), old]);
    let to = s.mem.edit(database);
    (to.version, to.upgrade) = (version, by);
    let given = s.mem.get(r).given;
    Row::push(s.mem, Row::at(given), value_of(by));
    let request = s.mem.edit(r);
    (request.phase, request.is_done) = (UPGRADES, 1);
    (request.result, request.transaction) = (connection, by);
    let object = request.object;
    let of = s.mem.edit(by);
    (of.opens, of.state) = (r, State::Active as u32);
    start(s.interpreter, s.mem, database);
    object
}
