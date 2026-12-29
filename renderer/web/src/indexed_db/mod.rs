//! Indexed Database API 3.0: databases of a path's own, in its heap with everything else it has, so that each world has its own.
//!
//! What a transaction asks for is done by tasks, one for each request, in which its event is fired too: between the operation and the
//! event nothing could tell them apart. What a transaction changed it notes (`operations`), and takes back where it is aborted.
//!
//! Who runs the page keeps the databases of a visit, and has the pages that have one open take turns with it: see `does` and `keeping`. A path that is forced,
//! and one of a document that keeps nothing, has them in its own world alone.
//!
//! Residual. Not covered: a database is in the heap whole while a page has it open. The next diff builds: its records asked for in pieces as an operation
//! comes to them. Absence shows as: a page whose database is larger than the memory that its renderer may have ends as it opens it.

pub mod does;
pub mod keeping;
pub mod key;
pub mod members;
pub mod open;
pub mod operations;
pub mod records;
pub mod transaction;

use crate::event::{self, flag as event_flag};
use crate::given::Given;
use crate::member::web;
use crate::{exception, platform, root, target, tasks, window};
use records::Records;
use renderer_heap::{Cells, List, Mem, Record, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::Realm;
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// The databases of the document's storage key.
    pub struct Factory = 111 {
        gap: u16,
        /// The number that a transaction was given last.
        last: u32,
        databases: List<Value>,
        /// The transactions that were made since the microtasks ran last.
        fresh: List<Value>,
    }
}

record! {
    /// §2.1 Database. One of version 0 does not exist: its name is kept for the requests that wait.
    pub struct Database = 112 {
        gap: u16,
        /// A `keeping::Known`.
        known: u32,
        name: Value,
        version: u64,
        /// The version that the last upgrade left it with, which databases() tells of.
        told: u64,
        stores: List<Value>,
        connections: List<Value>,
        /// §2.8.2 "connection queue": the open requests, of which the first is seen to.
        queue: List<Value>,
        /// The transactions that are not finished, in the order they were made.
        live: List<Value>,
        /// "Upgrade transaction".
        upgrade: Ref<Transaction>,
        /// The number that who runs the page gave the turn of the first request, or 0 while that has none.
        turn: u32,
        /// 1 once no other page has a connection open, for a request that waits for that.
        is_alone: u32,
        /// The number that a store or an index was given last.
        last: u32,
        /// 1 while who runs the page was asked for a turn, which the first request then has.
        is_asked: u32,
    }
}

record! {
    /// §2.2 Object store.
    pub struct ObjectStore = 113 {
        /// Bits of `flag`.
        flags: u16,
        /// No other store or index of the database ever had it.
        number: u32,
        name: Value,
        /// Null, a text, or a `Row` of texts.
        path: Value,
        /// §2.11 "current number" of its key generator.
        next: f64,
        records: Ref<Records>,
        /// Those a script finds, and those its records are in: the making and the deletion of an index have their turn among the
        /// requests, behind which it is among these or no longer.
        indexes: List<Value>,
        filled: List<Value>,
        database: Ref<Database>,
    }
}

record! {
    /// §2.6 Index.
    pub struct Index = 114 {
        flags: u16,
        number: u32,
        name: Value,
        path: Value,
        records: Ref<Records>,
        store: Ref<ObjectStore>,
    }
}

/// What an object store and an index are.
pub mod flag {
    /// It "uses a key generator".
    pub const COUNTS: u16 = 1;
    /// It was deleted, or never came to be.
    pub const GONE: u16 = 1 << 1;
    pub const UNIQUE: u16 = 1 << 2;
    pub const MULTI: u16 = 1 << 3;
    /// An index that is among those its store's records are in.
    pub const FILLED: u16 = 1 << 4;
}

record! {
    /// §2.1.1 Database connection.
    pub struct Connection = 115 {
        /// 1 once its "close pending flag" is set.
        is_closing: u16,
        gap: u32,
        object: Value,
        database: Ref<Database>,
        version: u64,
        /// The names of its stores since it was closed, or a hole.
        names: Value,
        /// Of its object, in which each task about it runs.
        realm: Ref<Realm>,
    }
}

record! {
    /// §2.7 Transactions.
    pub struct Transaction = 116 {
        /// A `Mode`.
        mode: u16,
        /// A `State`.
        state: u32,
        object: Value,
        connection: Ref<Connection>,
        /// "Scope"; one that upgrades has all stores in it, and this says none.
        scope: List<Value>,
        /// The names of the stores in it once it is over, or a hole.
        names: Value,
        /// "Request list", and how many of them had their turn.
        requests: List<Value>,
        /// What it changed: see `operations`.
        undo: List<Value>,
        /// The `StoreHandle`s that scripts asked for.
        handles: List<Value>,
        /// Null, or why it was aborted.
        error: Value,
        durability: Value,
        /// Of one that upgrades: the request that opens the database.
        opens: Ref<Request>,
        next: u32,
        is_started: u32,
        /// 1 while the task that sees to its next request waits.
        is_queued: u32,
        /// By which who runs the page knows it.
        number: u32,
        /// A `transaction::Lock`.
        lock: u32,
        gap: u32,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Mode {
    Read,
    Write,
    Upgrade,
}

/// §2.7.1 Transaction lifecycle.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum State {
    Active,
    Inactive,
    Committing,
    Finished,
    /// Finished, and nothing of it holds.
    Aborted,
}

impl Transaction {
    pub fn state(&self) -> State {
        use State::*;
        [Active, Inactive, Committing, Finished, Aborted][self.state as usize]
    }

    pub fn is_over(&self) -> bool {
        matches!(self.state(), State::Finished | State::Aborted)
    }

    pub fn is(&self, mode: Mode) -> bool {
        self.mode == mode as u16
    }

    /// Whether a request of it waits for its turn.
    pub fn has_work(&self) -> bool {
        self.next < self.requests.len()
    }
}

record! {
    /// §2.8 Requests.
    pub struct Request = 117 {
        /// An `operations::Op`.
        op: u16,
        /// "Done flag".
        is_done: u32,
        /// The IDBRequest, or a hole for the making of an index.
        object: Value,
        /// The object of its source, or null.
        source: Value,
        transaction: Ref<Transaction>,
        result: Value,
        error: Value,
        /// A `Row` of what the operation is given.
        given: Value,
        /// Of an open request, how far `open` is with it, and the realm of its object.
        phase: u32,
        gap: u32,
        realm: Ref<Realm>,
    }
}

record! {
    /// §2.10 Cursor.
    pub struct Cursor = 118 {
        /// A `Direction`.
        direction: u16,
        /// 1 while its "got value flag" is set.
        got: u32,
        object: Value,
        request: Ref<Request>,
        source: Ref<StoreHandle>,
        /// As `key::Range::value`.
        range: Value,
        /// "Position" and "object store position": keys, or holes.
        position: Value,
        primary: Value,
        /// What its members give: the values of both keys, and that of the record, which is a hole for one of keys alone.
        key: Value,
        primary_key: Value,
        value: Value,
        has_value: u32,
        gap: u32,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Direction {
    Next,
    NextUnique,
    Previous,
    PreviousUnique,
}

pub const DIRECTIONS: [&str; 4] = ["next", "nextunique", "prev", "prevunique"];

impl Direction {
    pub fn of(number: u16) -> Direction {
        use Direction::*;
        [Next, NextUnique, Previous, PreviousUnique][usize::from(number)]
    }

    pub fn is_back(self) -> bool {
        matches!(self, Direction::Previous | Direction::PreviousUnique)
    }

    pub fn is_unique(self) -> bool {
        matches!(self, Direction::NextUnique | Direction::PreviousUnique)
    }
}

record! {
    /// §2.2.1 Object store handle and §2.6.1 Index handle.
    pub struct StoreHandle = 119 {
        gap: u16,
        gap2: u32,
        object: Value,
        name: Value,
        store: Ref<ObjectStore>,
        /// None for that of a store.
        index: Ref<Index>,
        transaction: Ref<Transaction>,
        /// Of an index: that of its store.
        above: Ref<StoreHandle>,
        /// The handles of its indexes.
        indexes: List<Value>,
        /// The names of the indexes once the transaction is over, or a hole.
        names: Value,
        /// The key path as a script has it, or a hole before one asked.
        path: Value,
    }
}

/// A value that names a record of this module.
pub fn value_of<T: Record>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// The record that such a value names.
pub fn of_value<T: Record>(v: Value) -> Ref<T> {
    let r = v.as_handle::<{ tag::STATE }, T>();
    r.expect("a value that names a record")
}

/// The record that an object of the web stands for.
pub fn state<T: Record>(mem: &Mem, r: Ref<Object>) -> Ref<T> {
    of_value(platform::state(mem, r))
}

/// The list without this value.
pub fn without(mem: &mut Mem, list: List<Value>, value: Value) -> List<Value> {
    let rest: Vec<Value> = list.iter(mem).filter(|of| *of != value).collect();
    let list = list.cut(mem, 0);
    list.extend(mem, rest)
}

pub fn is_same(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    a == b || text::whole(store, mem, a) == text::whole(store, mem, b)
}

/// The store of the database by this name.
pub fn store_named(
    store: &Store,
    mem: &Mem,
    of: Ref<Database>,
    name: Value,
) -> Option<Ref<ObjectStore>> {
    let stores = mem.get(of).stores.iter(mem).map(of_value::<ObjectStore>);
    stores
        .into_iter()
        .find(|r| is_same(store, mem, mem.get(*r).name, name))
}

/// The index of the store by this name.
pub fn index_named(
    store: &Store,
    mem: &Mem,
    of: Ref<ObjectStore>,
    name: Value,
) -> Option<Ref<Index>> {
    let indexes = mem.get(of).indexes.iter(mem).map(of_value::<Index>);
    indexes
        .into_iter()
        .find(|r| is_same(store, mem, mem.get(*r).name, name))
}

/// "Creating a sorted name list", as a `Row`.
fn sorted(store: &Store, mem: &mut Mem, names: Vec<Value>) -> Value {
    let mut names: Vec<(Vec<u16>, Value)> = names
        .into_iter()
        .map(|name| (text::units(store, mem, name), name))
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    let names = names.into_iter().map(|(_, name)| name);
    let names = List::default().extend(mem, names);
    Row::value(Row::of(mem, names))
}

/// The names of these stores.
pub fn names_of_stores(store: &Store, mem: &mut Mem, stores: Cells<Value>) -> Value {
    let name = |v| mem.get(of_value::<ObjectStore>(v)).name;
    let names = stores.iter(mem).map(name).collect();
    sorted(store, mem, names)
}

/// The names of the indexes of a store: none of one that is gone.
pub fn names_of_indexes(store: &Store, mem: &mut Mem, of: Ref<ObjectStore>) -> Value {
    let is_gone = mem.get(of).flags & flag::GONE != 0;
    let name = |v| mem.get(of_value::<Index>(v)).name;
    let names = mem.get(of).indexes.iter(mem).filter(|_| !is_gone).map(name);
    let names = names.collect();
    sorted(store, mem, names)
}

/// Has the machine run on the record as a task of this realm, which may not be the one that runs.
fn queue_in(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    realm: Ref<Realm>,
    machine: Machine,
    of: Value,
) {
    if realm == interpreter.realm {
        tasks::queue(interpreter, mem, machine, [of]);
    } else {
        tasks::later(interpreter, mem, realm, (machine, of), 0.0);
    }
}

/// The realm of a transaction.
fn realm_of(mem: &Mem, r: Ref<Transaction>) -> Ref<Realm> {
    mem.get(mem.get(r).connection).realm
}

/// The number of a new store or index.
fn numbered(mem: &mut Mem, of: Ref<Database>) -> u32 {
    let of = mem.edit(of);
    of.last += 1;
    of.last
}

/// The factory of the window, which `indexedDB` makes.
fn factory(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Factory> {
    let of = root::partition(interpreter, mem);
    if let Some(known) = mem.get(of).databases.some() {
        return known;
    }
    let (new, _) = mem.make::<Factory>(0);
    mem.edit(of).databases = new;
    new
}

/// HTML §8.1.7.3 "perform a microtask checkpoint", its step "cleanup Indexed Database transactions": those that a script made rest
/// until one of their requests tells of its result.
pub fn cleanup(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let all = root::partitions(mem, window::site(interpreter, mem)).into_iter();
    let all = all.filter_map(|of| mem.get(of).databases.some());
    for of in Vec::from_iter(all) {
        cleans(interpreter, mem, of);
    }
}

fn cleans(interpreter: &mut Interpreter<'_>, mem: &mut Mem, factory: Ref<Factory>) {
    let fresh = std::mem::take(&mut mem.edit(factory).fresh);
    for one in fresh.iter(mem).collect::<Vec<_>>() {
        let one = of_value::<Transaction>(one);
        if mem.get(one).state() == State::Active {
            mem.edit(one).state = State::Inactive as u32;
            transaction::rest(interpreter, mem, one);
        }
    }
}

/// DOM §2.7 "get the parent" of a request and of a transaction.
pub fn parent(mem: &Mem, r: Ref<Object>, home: Home) -> Ref<Object> {
    let above = match home {
        Home::IDBRequest | Home::IDBOpenDBRequest => {
            let of = mem.get(state::<Request>(mem, r)).transaction.some();
            of.map(|of| mem.get(of).object)
        }
        Home::IDBTransaction => {
            let of = mem.get(state::<Transaction>(mem, r)).connection;
            Some(mem.get(of).object)
        }
        _ => None,
    };
    let above = above.and_then(|above| above.as_object());
    above.unwrap_or(Ref::NONE)
}

/// Fires an event of the interface Event at the object of a record.
fn fire(
    s: &mut Step<'_, '_>,
    at: Value,
    kind: &str,
    flags: u16,
    event: usize,
    then: (usize, i32),
) -> Next {
    let made = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
    send(s, at, Value::object(made), event, then)
}

/// §4.2 "fire a version change event": `new` is null for a database that is deleted.
fn fire_versions(
    s: &mut Step<'_, '_>,
    at: Value,
    kind: &str,
    [old, new]: [Value; 2],
    event: usize,
    then: (usize, i32),
) -> Next {
    let given = [("oldVersion", old), ("newVersion", new)];
    let home = Home::IDBVersionChangeEvent;
    let made = event::create(s.interpreter, s.mem, home, kind, 0, &given);
    send(s, at, Value::object(made), event, then)
}

fn send(s: &mut Step<'_, '_>, at: Value, made: Value, event: usize, then: (usize, i32)) -> Next {
    s.set(event, made);
    let given = [made, at, Value::int(target::OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, then.0, then.1)
}

/// "legacyOutputDidListenersThrowFlag" of the event in this cell.
fn threw(s: &Step<'_, '_>, event: usize) -> bool {
    let event = event::of(s.mem, s.object(event));
    s.mem.get(event).flags & event_flag::THREW != 0
}

fn error(s: &mut Step<'_, '_>, name: &str, message: &str) -> Value {
    Value::object(exception::object(s.interpreter, s.mem, name, message))
}

/// The handle that `this` stands for.
fn this_handle(s: &Step<'_, '_>) -> Ref<StoreHandle> {
    state(s.mem, s.this_node())
}
