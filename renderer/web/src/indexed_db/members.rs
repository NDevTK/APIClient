//! Indexed Database API 3.0 §4 API: what the members of its interfaces do before a task goes on.

use super::key::{self, Range};
use super::operations::{Change, Op, note, source_of};
use super::records::Records;
use super::{
    Connection, Cursor, DIRECTIONS, Database, Direction, Index, Mode, ObjectStore, Request, State,
    StoreHandle, Transaction, factory, flag, index_named, is_same, names_of_indexes,
    names_of_stores, of_value, open, state, store_named, this_handle, transaction, value_of,
    without,
};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, attribute, does, next_type_error, steps, type_error, web};
use crate::root;
use crate::{blob, clone, platform};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;
use std::cmp::Ordering;

/// The name and the words of a DOMException.
type Why = (&'static str, &'static str);

const NO_KEY: Why = ("DataError", "The parameter is not a valid key.");
const NO_RANGE: Why = ("DataError", "No key or key range specified.");
const NO_STORE: Why = ("NotFoundError", "The specified object store was not found.");
const NO_INDEX: Why = ("NotFoundError", "The specified index was not found.");
const STORE_GONE: Why = ("InvalidStateError", "The object store has been deleted.");
const INDEX_GONE: Why = (
    "InvalidStateError",
    "The index or its object store has been deleted.",
);
const SOURCE_GONE: Why = (
    "InvalidStateError",
    "The cursor's source or effective object store has been deleted.",
);
const STORE_TAKEN: Why = (
    "ConstraintError",
    "An object store with the specified name already exists.",
);
const INDEX_TAKEN: Why = (
    "ConstraintError",
    "An index with the specified name already exists.",
);
const NO_UPGRADE: Why = (
    "InvalidStateError",
    "The database is not running a version change transaction.",
);
const OVER: &str = "The transaction has finished.";
const INACTIVE: &str = "The transaction is not active.";
const READ_ONLY: Why = ("ReadOnlyError", "The transaction is read-only.");
const PASSED: Why = (
    "InvalidStateError",
    "The cursor is being iterated or has iterated past its end.",
);

fn refuse(call: &mut Call<'_, '_>, why: Why) -> Stop {
    exception::throw(call, why.0, why.1)
}

fn refused(s: &mut Step<'_, '_>, why: Why) -> Next {
    exception::next(s, why.0, why.1)
}

/// `need!` of what may be refused.
macro_rules! sure {
    ($s:expr, $what:expr) => {
        match $what {
            Ok(known) => known,
            Err(why) => return refused($s, why),
        }
    };
}

/// "If transaction's state is not active".
fn is_active(mem: &Mem, r: Ref<Transaction>) -> Result<(), Why> {
    match mem.get(r).state() {
        State::Active => Ok(()),
        State::Inactive => Err(("TransactionInactiveError", INACTIVE)),
        _ => Err(("TransactionInactiveError", OVER)),
    }
}

/// Whether a handle's store and its index still are.
fn is_there(mem: &Mem, r: Ref<StoreHandle>) -> Result<(), Why> {
    let of = mem.get(r);
    let is_gone = mem.get(of.store).flags & flag::GONE != 0;
    match of.index.some() {
        Some(index) if is_gone || mem.get(index).flags & flag::GONE != 0 => Err(INDEX_GONE),
        None if is_gone => Err(STORE_GONE),
        _ => Ok(()),
    }
}

/// What every request of a store or of an index is first refused for.
fn may_ask(mem: &Mem, r: Ref<StoreHandle>, writes: bool) -> Result<(), Why> {
    is_there(mem, r)?;
    let by = mem.get(r).transaction;
    is_active(mem, by)?;
    if writes && mem.get(by).is(Mode::Read) {
        return Err(READ_ONLY);
    }
    Ok(())
}

/// What only an upgrade transaction may do to a store.
fn may_change(mem: &Mem, r: Ref<StoreHandle>) -> Result<Ref<Transaction>, Why> {
    let by = mem.get(r).transaction;
    if !mem.get(by).is(Mode::Upgrade) {
        return Err(NO_UPGRADE);
    }
    is_there(mem, r)?;
    is_active(mem, by)?;
    Ok(by)
}

/// A DOMStringList of the names in a `Row`.
pub fn string_list(call: &mut Call<'_, '_>, names: Value) -> Result<Value, Stop> {
    let home = Home::DOMStringList;
    Ok(Value::object(platform::make(
        call.interpreter,
        call.mem,
        home,
        names,
    )))
}

/// HTML §2.6.3 The DOMStringList interface.
pub const STRINGS: &[Built] = &[
    does("length", |call| {
        Ok(Value::number(
            blob::count(call.mem, call.this_node()).into(),
        ))
    }),
    does("item", |call| {
        let index = call.number(0) as u32;
        Ok(blob::file(call.mem, call.this_node(), index).unwrap_or(Value::NULL))
    }),
    does("contains", |call| {
        let names = *call
            .mem
            .get(Row::at(platform::state(call.mem, call.this_node())))
            .cells;
        let (store, name) = (call.interpreter.store, call.given(0));
        let mut names = names.iter(call.mem);
        Ok(Value::boolean(
            names.any(|of| is_same(store, call.mem, of, name)),
        ))
    }),
];

pub const WINDOW: &[Built] = &[does("indexedDB", |call| {
    platform::same(call, "indexedDB", Home::IDBFactory)
})];

pub const FACTORY: &[Built] = &[
    does("open", |call| {
        let (name, version) = (call.given(0), call.given(1));
        if version.as_number() == Some(0.0) {
            return Err(type_error(call, "The version provided must not be 0."));
        }
        if !root::has_origin(call.interpreter, call.mem) {
            let why = "access to the Indexed Database API is denied in this context.";
            return Err(exception::throw(call, "SecurityError", why));
        }
        Ok(open::ask(
            call.interpreter,
            call.mem,
            name,
            Op::Open,
            version,
        ))
    }),
    does("deleteDatabase", |call| {
        let name = call.given(0);
        Ok(open::ask(
            call.interpreter,
            call.mem,
            name,
            Op::Delete,
            Value::HOLE,
        ))
    }),
    does("databases", |call| {
        let all = factory(call.interpreter, call.mem);
        let all: Vec<Value> = call.mem.get(all).databases.iter(call.mem).collect();
        let mut infos = List::default();
        for one in all {
            let of = call.mem.get(of_value::<Database>(one));
            let (name, version) = (of.name, of.told);
            if version == 0 {
                continue;
            }
            let above = call
                .interpreter
                .intrinsic(call.mem, Intrinsic::ObjectPrototype);
            let info = call
                .interpreter
                .object_of(call.mem, Class::Ordinary, above, &[]);
            for (key, value) in [("name", name), ("version", Value::number(version as f64))] {
                let key = Key::Name(call.interpreter.store.name(key));
                call.interpreter
                    .define_own(call.mem, info, key, value, PLAIN);
            }
            infos = infos.push(call.mem, Value::object(info));
        }
        let infos = call.interpreter.array(call.mem, infos);
        let promise = call.interpreter.new_promise(call.mem);
        let given = [promise, infos, Value::FALSE];
        crate::tasks::queue(call.interpreter, call.mem, Machine::Settle, given);
        Ok(promise)
    }),
    steps("cmp", 2, |s| {
        const SECOND: i32 = 1;
        const COMPARED: i32 = 2;
        let given = match s.stage() {
            0 => s.given(0),
            _ if s.at(OWN + s.stage() as usize - 1) == Value::HOLE => return refused(s, NO_KEY),
            SECOND => s.given(1),
            _ => {
                let (a, b) = (s.at(OWN), s.at(OWN + 1));
                let order = key::compare(s.interpreter.store, s.mem, a, b);
                return Next::Return(Value::int(order as i32));
            }
        };
        let stage = s.stage();
        to_key(
            s,
            given,
            OWN + stage as usize,
            if stage == 0 { SECOND } else { COMPARED },
        )
    }),
];

/// "Convert a value to a key" into a cell, a hole for what is none.
fn to_key(s: &mut Step<'_, '_>, given: Value, into: usize, then: i32) -> Next {
    let given = [given, Value::FALSE];
    s.run(web(s.interpreter.store).to_key, given, into, then)
}

/// The bounds that a factory of IDBKeyRange makes one of, and which of its arguments say that they lie outside.
fn range<const LOWER: bool, const UPPER: bool>(s: &mut Step<'_, '_>) -> Next {
    const SECOND: i32 = 1;
    const MADE: i32 = 2;
    let is_bound = LOWER && UPPER;
    match s.stage() {
        0 => {
            let given = s.given(0);
            return to_key(s, given, OWN, if is_bound { SECOND } else { MADE });
        }
        _ if s.at(OWN + s.stage() as usize - 1) == Value::HOLE && (is_bound || s.stage() == 1) => {
            return refused(s, NO_KEY);
        }
        SECOND => {
            let given = s.given(1);
            return to_key(s, given, OWN + 1, MADE);
        }
        _ => {}
    }
    let first = s.at(OWN);
    if first == Value::HOLE {
        return refused(s, NO_KEY);
    }
    let is_open = |i| s.given(i) == Value::TRUE;
    let range = match (LOWER, UPPER) {
        (true, true) => Range {
            lower: first,
            upper: s.at(OWN + 1),
            lower_open: is_open(2),
            upper_open: is_open(3),
        },
        (true, false) => Range {
            lower: first,
            lower_open: is_open(1),
            ..Range::ALL
        },
        (false, true) => Range {
            upper: first,
            upper_open: is_open(1),
            ..Range::ALL
        },
        (false, false) => Range::only(first),
    };
    if is_bound {
        let order = key::compare(s.interpreter.store, s.mem, range.lower, range.upper);
        if order == Ordering::Greater {
            let why = "The lower key is greater than the upper key.";
            return refused(s, ("DataError", why));
        }
        if order == Ordering::Equal && (range.lower_open || range.upper_open) {
            let why = "The lower key and upper key are equal and one of the bounds is open.";
            return refused(s, ("DataError", why));
        }
    }
    let state = range.value(s.mem);
    let made = platform::make(s.interpreter, s.mem, Home::IDBKeyRange, state);
    Next::Return(Value::object(made))
}

fn this_range(call: &Call<'_, '_>) -> Range {
    Range::of(call.mem, platform::state(call.mem, call.this_node()))
}

fn bound(call: &mut Call<'_, '_>, key: Value) -> Result<Value, Stop> {
    Ok(match key {
        Value::HOLE => Value::UNDEFINED,
        key => key::value_of(call.interpreter, call.mem, key),
    })
}

pub const RANGE: &[Built] = &[
    steps("only", 2, range::<false, false>),
    steps("lowerBound", 2, range::<true, false>),
    steps("upperBound", 2, range::<false, true>),
    steps("bound", 2, range::<true, true>),
    does("lower", |call| bound(call, this_range(call).lower)),
    does("upper", |call| bound(call, this_range(call).upper)),
    does("lowerOpen", |call| {
        Ok(Value::boolean(this_range(call).lower_open))
    }),
    does("upperOpen", |call| {
        Ok(Value::boolean(this_range(call).upper_open))
    }),
    steps("includes", 1, |s| {
        if s.stage() == 0 {
            let given = s.given(0);
            return to_key(s, given, OWN, 1);
        }
        let key = s.at(OWN);
        if key == Value::HOLE {
            return refused(s, NO_KEY);
        }
        let range = Range::of(s.mem, platform::state(s.mem, s.this_node()));
        s.return_boolean(range.has(s.interpreter.store, s.mem, key))
    }),
];

fn this_connection(call: &Call<'_, '_>) -> Ref<Connection> {
    state(call.mem, call.this_node())
}

/// The upgrade transaction of this connection's database, for what it alone may do.
fn upgrading(call: &Call<'_, '_>) -> Result<(Ref<Transaction>, Ref<Database>), Why> {
    let database = call.mem.get(this_connection(call)).database;
    let by = call.mem.get(database).upgrade.some();
    let is_mine = |by: &Ref<Transaction>| call.mem.get(*by).connection == this_connection(call);
    let by = by.filter(is_mine).ok_or(NO_UPGRADE)?;
    is_active(call.mem, by)?;
    Ok((by, database))
}

pub const DATABASE: &[Built] = &[
    does("name", |call| {
        Ok(call
            .mem
            .get(call.mem.get(this_connection(call)).database)
            .name)
    }),
    does("version", |call| {
        let version = call.mem.get(this_connection(call)).version;
        Ok(Value::number(version as f64))
    }),
    does("objectStoreNames", |call| {
        let of = call.mem.get(this_connection(call));
        let stores = *call.mem.get(of.database).stores;
        let names = match of.names {
            Value::HOLE => names_of_stores(call.interpreter.store, call.mem, stores),
            names => names,
        };
        string_list(call, names)
    }),
    does("close", |call| {
        let this = this_connection(call);
        open::close(call.interpreter, call.mem, this);
        Ok(Value::UNDEFINED)
    }),
    does("transaction", make_transaction),
    does("createObjectStore", make_store),
    does("deleteObjectStore", |call| {
        let (by, database) = match upgrading(call) {
            Ok(known) => known,
            Err(why) => return Err(refuse(call, why)),
        };
        let store = call.interpreter.store;
        let Some(of) = store_named(store, call.mem, database, call.given(0)) else {
            return Err(refuse(call, NO_STORE));
        };
        let stores = std::mem::take(&mut call.mem.edit(database).stores);
        let stores = without(call.mem, stores, value_of(of));
        call.mem.edit(database).stores = stores;
        call.mem.edit(of).flags |= flag::GONE;
        note(call.mem, by, Change::DeletedStore, [value_of(of)]);
        Ok(Value::UNDEFINED)
    }),
];

/// §4.4 transaction ( storeNames, mode, options ).
fn make_transaction(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let store = call.interpreter.store;
    let this = this_connection(call);
    let of = call.mem.get(this);
    let (database, is_closing) = (of.database, of.is_closing != 0);
    if !call.mem.get(database).upgrade.is_none() {
        let why = "A version change transaction is running.";
        return Err(refuse(call, ("InvalidStateError", why)));
    }
    if is_closing {
        let why = "The database connection is closing.";
        return Err(refuse(call, ("InvalidStateError", why)));
    }
    let names = key::list_of(call.mem, call.given(0)).unwrap_or(vec![call.given(0)]);
    if names.is_empty() {
        let why = "The storeNames parameter was empty.";
        return Err(refuse(call, ("InvalidAccessError", why)));
    }
    let mut scope: Vec<Value> = Vec::new();
    for name in names {
        let Some(of) = store_named(store, call.mem, database, name) else {
            let why = "One of the specified object stores was not found.";
            return Err(refuse(call, ("NotFoundError", why)));
        };
        if !scope.contains(&value_of(of)) {
            scope.push(value_of(of));
        }
    }
    let mode = text::whole(store, call.mem, call.given(1)).to_string();
    let mode = match mode.as_str() {
        "readonly" => Mode::Read,
        "readwrite" => Mode::Write,
        _ => {
            let why =
                format!("The mode provided ('{mode}') is not one of 'readonly' or 'readwrite'.");
            return Err(type_error(call, &why));
        }
    };
    let scope = List::default().extend(call.mem, scope);
    let durability = call.given_field(2, 0);
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    let r = transaction::make(interpreter, mem, this, mode, scope, durability);
    let all = factory(interpreter, mem);
    let fresh = std::mem::take(&mut mem.edit(all).fresh).push(mem, value_of(r));
    mem.edit(all).fresh = fresh;
    transaction::start(interpreter, mem, database);
    Ok(mem.get(r).object)
}

/// A key path as it is kept: null, a text, or a `Row` of texts.
fn path_of(given: Value) -> Value {
    if matches!(given, Value::HOLE | Value::UNDEFINED) {
        Value::NULL
    } else {
        given
    }
}

/// §4.4 createObjectStore ( name, options ).
fn make_store(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (by, database) = match upgrading(call) {
        Ok(known) => known,
        Err(why) => return Err(refuse(call, why)),
    };
    let (store, name) = (call.interpreter.store, call.given(0));
    let (counts, path) = (
        call.given_field(1, 0) == Value::TRUE,
        path_of(call.given_field(1, 1)),
    );
    if path != Value::NULL && !key::is_path(store, call.mem, path) {
        let why = "The keyPath option is not a valid key path.";
        return Err(refuse(call, ("SyntaxError", why)));
    }
    if store_named(store, call.mem, database, name).is_some() {
        return Err(refuse(call, STORE_TAKEN));
    }
    let is_plain =
        path == Value::NULL || (text::is_text(path) && text::len(store, call.mem, path) > 0);
    if counts && !is_plain {
        let why = "The autoIncrement option was set but the keyPath option was empty or an array.";
        return Err(refuse(call, ("InvalidAccessError", why)));
    }
    let records = Records::new(call.mem);
    let (r, of) = call.mem.make::<ObjectStore>(0);
    of.flags = if counts { flag::COUNTS } else { 0 };
    (of.name, of.path, of.next) = (name, path, 1.0);
    (of.records, of.database) = (records, database);
    let stores = std::mem::take(&mut call.mem.edit(database).stores).push(call.mem, value_of(r));
    call.mem.edit(database).stores = stores;
    note(call.mem, by, Change::MadeStore, [value_of(r)]);
    Ok(handle_of(call.interpreter, call.mem, by, r))
}

/// The object store handle of a store in a transaction, the same each time.
fn handle_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    by: Ref<Transaction>,
    of: Ref<ObjectStore>,
) -> Value {
    let is_it = |r: &Ref<StoreHandle>| mem.get(*r).store == of;
    let known = mem.get(by).handles.iter(mem).map(of_value).find(is_it);
    if let Some(known) = known {
        return mem.get(known).object;
    }
    let name = mem.get(of).name;
    let (r, handle) = mem.make::<StoreHandle>(0);
    (handle.name, handle.store, handle.transaction) = (name, of, by);
    let object = platform::make(interpreter, mem, Home::IDBObjectStore, value_of(r));
    mem.edit(r).object = Value::object(object);
    let handles = std::mem::take(&mut mem.edit(by).handles).push(mem, value_of(r));
    mem.edit(by).handles = handles;
    Value::object(object)
}

/// The index handle of an index and its store's handle, the same each time.
fn index_handle(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    above: Ref<StoreHandle>,
    of: Ref<Index>,
) -> Value {
    let is_it = |r: &Ref<StoreHandle>| mem.get(*r).index == of;
    let known = mem.get(above).indexes.iter(mem).map(of_value).find(is_it);
    if let Some(known) = known {
        return mem.get(known).object;
    }
    let name = mem.get(of).name;
    let from = mem.get(above);
    let (store, by) = (from.store, from.transaction);
    let (r, handle) = mem.make::<StoreHandle>(0);
    (handle.name, handle.store, handle.transaction) = (name, store, by);
    (handle.index, handle.above) = (of, above);
    let object = platform::make(interpreter, mem, Home::IDBIndex, value_of(r));
    mem.edit(r).object = Value::object(object);
    let handles = std::mem::take(&mut mem.edit(above).indexes).push(mem, value_of(r));
    mem.edit(above).indexes = handles;
    Value::object(object)
}

fn handle(call: &Call<'_, '_>) -> Ref<StoreHandle> {
    state(call.mem, call.this_node())
}

/// "Asynchronously execute a request" with this source. Returns the request.
fn ask(
    s: &mut Step<'_, '_>,
    source: Value,
    by: Ref<Transaction>,
    op: Op,
    given: &[Value],
) -> Ref<Request> {
    let given = List::default().extend(s.mem, given.iter().copied());
    let given = Row::value(Row::of(s.mem, given));
    let (r, of) = s.mem.make::<Request>(0);
    (of.op, of.source, of.transaction) = (op as u16, source, by);
    (of.given, of.result, of.error) = (given, Value::UNDEFINED, Value::NULL);
    let object = platform::make(s.interpreter, s.mem, Home::IDBRequest, value_of(r));
    s.mem.edit(r).object = Value::object(object);
    transaction::ask(s.interpreter, s.mem, r);
    r
}

fn asked(
    s: &mut Step<'_, '_>,
    source: Value,
    by: Ref<Transaction>,
    op: Op,
    given: &[Value],
) -> Next {
    let r = ask(s, source, by, op, given);
    Next::Return(s.mem.get(r).object)
}

/// Whether a value may be a key or a range, and is not the options of getAll(): §4.5 "is a potentially valid key range".
fn is_query(store: &Store, mem: &Mem, given: Value) -> bool {
    let Some(r) = given.as_object() else {
        return true;
    };
    let class = mem.get(r).class();
    let keys = [
        Class::Array,
        Class::Date,
        Class::Buffer,
        Class::TypedArray,
        Class::DataView,
    ];
    keys.contains(&class) || platform::implements(store, mem, r, Home::IDBKeyRange)
}

/// The requests that ask for what a range has, of a store or of an index: `OP` is the number of the operation, and `VALUES` whether a
/// cursor has those too.
fn ask_range<const OP: u16, const VALUES: bool>(s: &mut Step<'_, '_>) -> Next {
    const QUERY: usize = OWN;
    const COUNT: usize = OWN + 1;
    const DIRECTION: usize = OWN + 2;
    const OPTIONS: usize = OWN + 3;
    const READ: i32 = 1;
    const RANGED: i32 = 2;
    const KEYED: i32 = 3;
    let (this, op, store) = (this_handle(s), Op::of(OP), s.interpreter.store);
    let is_many = matches!(op, Op::Values | Op::Keys | Op::Snapshots);
    let first = Value::name(store.name(DIRECTIONS[0]).0);
    match s.stage() {
        0 => {
            sure!(s, may_ask(s.mem, this, op == Op::Remove));
            let given = s.given(0);
            s.set(COUNT, Value::int(0));
            s.set(DIRECTION, first);
            if op == Op::Iterate {
                let direction = s.given(1);
                s.set(DIRECTION, direction);
            }
            if op == Op::Snapshots {
                return s.give(OPTIONS, given, READ);
            }
            if is_many && !is_query(store, s.mem, given) {
                let context = Value::int(web(store).context_of(store, s.mem, s.object(A)));
                let given = [
                    given,
                    Value::int(renderer_idl::GET_ALL_OPTIONS.into()),
                    context,
                ];
                return s.run(web(store).convert, given, OPTIONS, READ);
            }
            if is_many && s.given(1) != Value::HOLE {
                let count = s.given(1);
                s.set(COUNT, count);
            }
            return s.give(QUERY, given, RANGED);
        }
        READ => {
            let options = *s.mem.get(s.row(OPTIONS)).cells;
            let field = |i| options.get(s.mem, i).expect("each member of the options");
            let (count, direction, query) = (field(0), field(1), field(2));
            if count != Value::HOLE {
                s.set(COUNT, count);
            }
            s.set(DIRECTION, direction);
            return s.give(QUERY, query, RANGED);
        }
        RANGED => {
            let query = s.at(QUERY);
            let is_none = matches!(query, Value::HOLE | Value::UNDEFINED | Value::NULL);
            if is_none && matches!(op, Op::Value | Op::Key | Op::Remove) {
                return refused(s, NO_RANGE);
            }
            let is_range = query
                .as_object()
                .filter(|r| platform::implements(store, s.mem, *r, Home::IDBKeyRange));
            if let Some(range) = is_range {
                let range = platform::state(s.mem, range);
                s.set(QUERY, range);
            } else if is_none {
                let all = Range::ALL.value(s.mem);
                s.set(QUERY, all);
            } else {
                return to_key(s, query, QUERY, KEYED);
            }
        }
        _ => {
            let key = s.at(QUERY);
            if key == Value::HOLE {
                return refused(s, NO_KEY);
            }
            let range = Range::only(key).value(s.mem);
            s.set(QUERY, range);
        }
    }
    // What converting the key ran may have ended the transaction.
    sure!(s, may_ask(s.mem, this, op == Op::Remove));
    let of = s.mem.get(this);
    let (by, source) = (of.transaction, of.object);
    let (index, from) = (of.index, of.store);
    let from = source_of(s.mem, from, index);
    let direction = text::whole(store, s.mem, s.at(DIRECTION)).to_string();
    let direction = DIRECTIONS.iter().position(|of| *of == direction);
    let direction = direction.expect("a value of the enumeration") as u16;
    if op != Op::Iterate {
        let given = [from, s.at(QUERY), s.at(COUNT), Value::int(direction.into())];
        return asked(s, source, by, op, &given);
    }
    let range = s.at(QUERY);
    let (r, of) = s.mem.make::<Cursor>(0);
    (of.direction, of.source, of.has_value) = (direction, this, VALUES.into());
    of.range = range;
    let home = if VALUES {
        Home::IDBCursorWithValue
    } else {
        Home::IDBCursor
    };
    let object = platform::make(s.interpreter, s.mem, home, value_of(r));
    s.mem.edit(r).object = Value::object(object);
    let given = [value_of(r), Value::HOLE, Value::HOLE, Value::int(1)];
    let request = ask(s, source, by, op, &given);
    s.mem.edit(r).request = request;
    Next::Return(s.mem.get(request).object)
}

macro_rules! ranged {
    ($name:literal, $op:ident) => {
        steps($name, 4, ask_range::<{ Op::$op as u16 }, false>)
    };
}

/// The key path of a store or of an index as a script has it, an array the same each time.
fn key_path(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = handle(call);
    let of = call.mem.get(r);
    if of.path != Value::HOLE {
        return Ok(of.path);
    }
    let path = match of.index.some() {
        Some(index) => call.mem.get(index).path,
        None => call.mem.get(of.store).path,
    };
    let path = match key::list_of(call.mem, path) {
        Some(paths) => {
            let paths = List::default().extend(call.mem, paths);
            call.interpreter.array(call.mem, paths)
        }
        None => path,
    };
    call.mem.edit(r).path = path;
    Ok(path)
}

/// The setter of `name` of a store and of an index.
fn rename(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (r, name, store) = (handle(call), call.given(0), call.interpreter.store);
    let by = match may_change(call.mem, r) {
        Ok(by) => by,
        Err(why) => return Err(refuse(call, why)),
    };
    let of = call.mem.get(r);
    let (above, index) = (of.store, of.index.some());
    let old = index.map_or(call.mem.get(above).name, |index| call.mem.get(index).name);
    if is_same(store, call.mem, old, name) {
        return Ok(Value::UNDEFINED);
    }
    match index {
        Some(index) => {
            if index_named(store, call.mem, above, name).is_some() {
                return Err(refuse(call, INDEX_TAKEN));
            }
            note(call.mem, by, Change::NamedIndex, [value_of(index), old]);
            call.mem.edit(index).name = name;
        }
        None => {
            let database = call.mem.get(above).database;
            if store_named(store, call.mem, database, name).is_some() {
                return Err(refuse(call, STORE_TAKEN));
            }
            note(call.mem, by, Change::NamedStore, [value_of(above), old]);
            call.mem.edit(above).name = name;
        }
    }
    call.mem.edit(r).name = name;
    Ok(Value::UNDEFINED)
}

pub const STORE: &[Built] = &[
    attribute("name", |call| Ok(call.mem.get(handle(call)).name), rename),
    does("keyPath", key_path),
    does("indexNames", |call| {
        let of = call.mem.get(handle(call));
        let (names, from) = (of.names, of.store);
        let names = match names {
            Value::HOLE => names_of_indexes(call.interpreter.store, call.mem, from),
            names => names,
        };
        string_list(call, names)
    }),
    does("transaction", |call| {
        Ok(call.mem.get(call.mem.get(handle(call)).transaction).object)
    }),
    does("autoIncrement", |call| {
        let of = call.mem.get(call.mem.get(handle(call)).store);
        Ok(Value::boolean(of.flags & flag::COUNTS != 0))
    }),
    steps("put", 3, put::<false>),
    steps("add", 3, put::<true>),
    ranged!("delete", Remove),
    steps("clear", 0, |s| {
        let this = this_handle(s);
        sure!(s, may_ask(s.mem, this, true));
        let of = s.mem.get(this);
        let (source, by, from) = (of.object, of.transaction, value_of(of.store));
        asked(s, source, by, Op::Clear, &[from])
    }),
    ranged!("get", Value),
    ranged!("getKey", Key),
    ranged!("getAll", Values),
    ranged!("getAllKeys", Keys),
    ranged!("getAllRecords", Snapshots),
    ranged!("count", Count),
    steps("openCursor", 4, ask_range::<{ Op::Iterate as u16 }, true>),
    ranged!("openKeyCursor", Iterate),
    does("index", |call| {
        let (r, name) = (handle(call), call.given(0));
        if let Err(why) = is_there(call.mem, r) {
            return Err(refuse(call, why));
        }
        if call.mem.get(call.mem.get(r).transaction).is_over() {
            return Err(refuse(call, ("InvalidStateError", OVER)));
        }
        let of = call.mem.get(r).store;
        match index_named(call.interpreter.store, call.mem, of, name) {
            Some(index) => Ok(index_handle(call.interpreter, call.mem, r, index)),
            None => Err(refuse(call, NO_INDEX)),
        }
    }),
    steps("createIndex", 0, make_index),
    does("deleteIndex", |call| {
        let (r, name) = (handle(call), call.given(0));
        let by = match may_change(call.mem, r) {
            Ok(by) => by,
            Err(why) => return Err(refuse(call, why)),
        };
        let of = call.mem.get(r).store;
        let Some(index) = index_named(call.interpreter.store, call.mem, of, name) else {
            return Err(refuse(call, NO_INDEX));
        };
        let indexes = std::mem::take(&mut call.mem.edit(of).indexes);
        let indexes = without(call.mem, indexes, value_of(index));
        call.mem.edit(of).indexes = indexes;
        call.mem.edit(index).flags |= flag::GONE;
        note(call.mem, by, Change::DeletedIndex, [value_of(index)]);
        ask_quietly(call.interpreter, call.mem, by, Op::Drop, index);
        Ok(Value::UNDEFINED)
    }),
];

/// A request about an index that no script sees.
fn ask_quietly(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    by: Ref<Transaction>,
    op: Op,
    index: Ref<Index>,
) {
    let given = List::default().push(mem, value_of(index));
    let given = Row::value(Row::of(mem, given));
    let (r, of) = mem.make::<Request>(0);
    (of.op, of.given, of.transaction) = (op as u16, given, by);
    transaction::ask(interpreter, mem, r);
}

/// §4.5 createIndex ( name, keyPath, options ).
fn make_index(s: &mut Step<'_, '_>) -> Next {
    let (r, store) = (this_handle(s), s.interpreter.store);
    let by = sure!(s, may_change(s.mem, r));
    let (of, name, path) = (s.mem.get(r).store, s.given(0), s.given(1));
    if index_named(store, s.mem, of, name).is_some() {
        return refused(s, INDEX_TAKEN);
    }
    if !key::is_path(store, s.mem, path) {
        let why = "The keyPath argument contains an invalid key path.";
        return refused(s, ("SyntaxError", why));
    }
    let is = |field| s.given_field(2, field) == Value::TRUE;
    let (is_multi, is_unique) = (is(0), is(1));
    if is_multi && key::list_of(s.mem, path).is_some() {
        let why = "The keyPath argument was an array and the multiEntry option is true.";
        return refused(s, ("InvalidAccessError", why));
    }
    let records = Records::new(s.mem);
    let (index, new) = s.mem.make::<Index>(0);
    new.flags = if is_multi { flag::MULTI } else { 0 } | if is_unique { flag::UNIQUE } else { 0 };
    (new.name, new.path, new.records, new.store) = (name, path, records, of);
    let indexes = std::mem::take(&mut s.mem.edit(of).indexes).push(s.mem, value_of(index));
    s.mem.edit(of).indexes = indexes;
    note(s.mem, by, Change::MadeIndex, [value_of(index)]);
    ask_quietly(s.interpreter, s.mem, by, Op::Fill, index);
    Next::Return(index_handle(s.interpreter, s.mem, r, index))
}

/// §4.5 "add or put"; `ADDS` for the one that replaces nothing.
fn put<const ADDS: bool>(s: &mut Step<'_, '_>) -> Next {
    const KEY: usize = OWN;
    const VALUE: usize = OWN + 1;
    const FOUND: usize = OWN + 2;
    const KEYED: i32 = 1;
    const CLONED: i32 = 2;
    const THREW: i32 = 3;
    const EXTRACTED: i32 = 4;
    let this = this_handle(s);
    let of = s.mem.get(this);
    let (by, from, source) = (of.transaction, of.store, of.object);
    let of = s.mem.get(from);
    let (path, counts) = (of.path, of.flags & flag::COUNTS != 0);
    match s.stage() {
        0 => {
            sure!(s, may_ask(s.mem, this, true));
            let key = s.given(1);
            let is_given = !matches!(key, Value::HOLE | Value::UNDEFINED);
            if path != Value::NULL && is_given {
                let why = "The object store uses in-line keys and the key parameter was provided.";
                return refused(s, ("DataError", why));
            }
            if path == Value::NULL && !counts && !is_given {
                let why = "The object store uses out-of-line keys and has no key generator and the key parameter was not provided.";
                return refused(s, ("DataError", why));
            }
            if is_given {
                return to_key(s, key, KEY, KEYED);
            }
            copy_value(s, by, VALUE, [CLONED, THREW])
        }
        KEYED => {
            if s.at(KEY) == Value::HOLE {
                return refused(s, NO_KEY);
            }
            copy_value(s, by, VALUE, [CLONED, THREW])
        }
        THREW => thrown_on(s, by),
        CLONED => {
            wakes(s.mem, by);
            s.catch_no_more();
            if path == Value::NULL {
                return s.give(FOUND, Value::HOLE, EXTRACTED);
            }
            let value = s.at(VALUE);
            match key::evaluate(s.interpreter, s.mem, value, path) {
                Some(found) => {
                    s.set(KEY, Value::TRUE);
                    to_key(s, found, FOUND, EXTRACTED)
                }
                None => {
                    if !counts {
                        let why = "Evaluating the object store's key path did not yield a value.";
                        return refused(s, ("DataError", why));
                    }
                    if !key::takes_key(s.interpreter, s.mem, value, path) {
                        let why = "A generated key could not be inserted into the value.";
                        return refused(s, ("DataError", why));
                    }
                    s.give(FOUND, Value::HOLE, EXTRACTED)
                }
            }
        }
        _ => {
            let is_inline = path != Value::NULL;
            let (key, found) = (s.at(KEY), s.at(FOUND));
            if is_inline && key == Value::TRUE && found == Value::HOLE {
                let why = "Evaluating the object store's key path yielded a value that is not a valid key.";
                return refused(s, ("DataError", why));
            }
            sure!(s, may_ask(s.mem, this, true));
            let key = if is_inline { found } else { key };
            let given = [value_of(from), s.at(VALUE), key, Value::boolean(ADDS)];
            asked(s, source, by, Op::Put, &given)
        }
    }
}

/// §5.11 "clone a value": the transaction takes no request while what the value has runs. `then`: behind it, and where it threw.
fn copy_value(s: &mut Step<'_, '_>, by: Ref<Transaction>, into: usize, then: [i32; 2]) -> Next {
    sure!(s, is_active(s.mem, by));
    s.mem.edit(by).state = State::Inactive as u32;
    s.catch_at(then[1]);
    let value = s.given(0);
    clone::run(s, value, Value::HOLE, into, then[0])
}

fn wakes(mem: &mut Mem, by: Ref<Transaction>) {
    if mem.get(by).state() == State::Inactive {
        mem.edit(by).state = State::Active as u32;
    }
}

fn thrown_on(s: &mut Step<'_, '_>, by: Ref<Transaction>) -> Next {
    wakes(s.mem, by);
    Next::Throw(s.caught())
}

pub const INDEX: &[Built] = &[
    attribute("name", |call| Ok(call.mem.get(handle(call)).name), rename),
    does("objectStore", |call| {
        Ok(call.mem.get(call.mem.get(handle(call)).above).object)
    }),
    does("keyPath", key_path),
    does("multiEntry", |call| {
        let of = call.mem.get(call.mem.get(handle(call)).index);
        Ok(Value::boolean(of.flags & flag::MULTI != 0))
    }),
    does("unique", |call| {
        let of = call.mem.get(call.mem.get(handle(call)).index);
        Ok(Value::boolean(of.flags & flag::UNIQUE != 0))
    }),
    ranged!("get", Value),
    ranged!("getKey", Key),
    ranged!("getAll", Values),
    ranged!("getAllKeys", Keys),
    ranged!("getAllRecords", Snapshots),
    ranged!("count", Count),
    steps("openCursor", 4, ask_range::<{ Op::Iterate as u16 }, true>),
    ranged!("openKeyCursor", Iterate),
];

/// What a record's snapshot has: the value of its key, of its primary key, and its own.
fn snapshot(call: &Call<'_, '_>, i: u32) -> Result<Value, Stop> {
    let cells = *call
        .mem
        .get(Row::at(platform::state(call.mem, call.this_node())))
        .cells;
    Ok(cells.get(call.mem, i).expect("each of the three"))
}

pub const RECORD: &[Built] = &[
    does("key", |call| snapshot(call, 0)),
    does("primaryKey", |call| snapshot(call, 1)),
    does("value", |call| snapshot(call, 2)),
];

pub const TRANSACTION: &[Built] = &[
    does("objectStoreNames", |call| {
        let r = this_transaction(call);
        let names = transaction::names(call.interpreter.store, call.mem, r);
        string_list(call, names)
    }),
    does("mode", |call| {
        let mode = ["readonly", "readwrite", "versionchange"];
        let mode = mode[usize::from(call.mem.get(this_transaction(call)).mode)];
        Ok(Value::name(call.interpreter.store.name(mode).0))
    }),
    does("durability", |call| {
        Ok(call.mem.get(this_transaction(call)).durability)
    }),
    does("db", |call| {
        Ok(call
            .mem
            .get(call.mem.get(this_transaction(call)).connection)
            .object)
    }),
    does("error", |call| {
        Ok(call.mem.get(this_transaction(call)).error)
    }),
    does("objectStore", |call| {
        let (r, name, store) = (
            this_transaction(call),
            call.given(0),
            call.interpreter.store,
        );
        let of = call.mem.get(r);
        if of.is_over() || of.state() == State::Committing {
            return Err(refuse(call, ("InvalidStateError", OVER)));
        }
        let database = call.mem.get(of.connection).database;
        let (scope, is_all) = (*of.scope, of.is(Mode::Upgrade));
        let found = store_named(store, call.mem, database, name)
            .filter(|of| is_all || scope.iter(call.mem).any(|one| one == value_of(*of)));
        match found {
            Some(of) => Ok(handle_of(call.interpreter, call.mem, r, of)),
            None => Err(refuse(call, NO_STORE)),
        }
    }),
    does("commit", |call| {
        let r = this_transaction(call);
        let why = match call.mem.get(r).state() {
            State::Active => {
                call.mem.edit(r).state = State::Committing as u32;
                transaction::rest(call.interpreter, call.mem, r);
                return Ok(Value::UNDEFINED);
            }
            State::Inactive => INACTIVE,
            _ => OVER,
        };
        Err(refuse(call, ("InvalidStateError", why)))
    }),
    does("abort", |call| {
        let r = this_transaction(call);
        if !matches!(call.mem.get(r).state(), State::Active | State::Inactive) {
            return Err(refuse(call, ("InvalidStateError", OVER)));
        }
        let abort = web(call.interpreter.store).abort_transaction;
        let given = [value_of(r), Value::NULL];
        Err(Stop::Run(abort, renderer_js::machine::operands(given)))
    }),
];

fn this_transaction(call: &Call<'_, '_>) -> Ref<Transaction> {
    state(call.mem, call.this_node())
}

fn this_request(call: &Call<'_, '_>) -> Ref<Request> {
    state(call.mem, call.this_node())
}

/// The result or the error of a request that is done.
fn outcome(call: &mut Call<'_, '_>, of: impl Fn(&Request) -> Value) -> Result<Value, Stop> {
    let r = this_request(call);
    if call.mem.get(r).is_done == 0 {
        return Err(refuse(
            call,
            ("InvalidStateError", "The request has not finished."),
        ));
    }
    Ok(of(call.mem.get(r)))
}

pub const REQUEST: &[Built] = &[
    does("result", |call| outcome(call, |of| of.result)),
    does("error", |call| outcome(call, |of| of.error)),
    does("source", |call| Ok(call.mem.get(this_request(call)).source)),
    does("transaction", |call| {
        let by = call.mem.get(this_request(call)).transaction.some();
        Ok(by.map_or(Value::NULL, |by| call.mem.get(by).object))
    }),
    does("readyState", |call| {
        let is_done = call.mem.get(this_request(call)).is_done != 0;
        let state = if is_done { "done" } else { "pending" };
        Ok(Value::name(call.interpreter.store.name(state).0))
    }),
];

/// Chrome 159 says of every database that nothing was lost.
pub const VERSION_CHANGE: &[Built] = &[
    does("dataLoss", |call| {
        Ok(Value::name(call.interpreter.store.name("none").0))
    }),
    does("dataLossMessage", |call| {
        Ok(Value::name(call.interpreter.store.name("").0))
    }),
];

fn this_cursor(call: &Call<'_, '_>) -> Ref<Cursor> {
    state(call.mem, call.this_node())
}

/// What every request of a cursor is first refused for.
fn may_move(mem: &Mem, r: Ref<Cursor>, writes: bool) -> Result<Ref<Transaction>, Why> {
    let handle = mem.get(r).source;
    let by = mem.get(handle).transaction;
    is_active(mem, by)?;
    if writes && mem.get(by).is(Mode::Read) {
        return Err(READ_ONLY);
    }
    is_there(mem, handle).map_err(|_| SOURCE_GONE)?;
    Ok(by)
}

/// Has the request of the cursor go on `count` records, and to these keys at least.
fn go_on(s: &mut Step<'_, '_>, r: Ref<Cursor>, to: [Value; 2], count: Value) -> Next {
    let of = s.mem.edit(r);
    of.got = 0;
    let request = of.request;
    let given = List::default().extend(s.mem, [value_of(r), to[0], to[1], count]);
    let given = Row::value(Row::of(s.mem, given));
    let of = s.mem.edit(request);
    (of.given, of.is_done) = (given, 0);
    transaction::ask(s.interpreter, s.mem, request);
    Next::Return(Value::UNDEFINED)
}

/// §4.9 continue ( key ), and continuePrimaryKey ( key, primaryKey ).
fn go_to<const BOTH: bool>(s: &mut Step<'_, '_>) -> Next {
    const KEYED: i32 = 1;
    const BOTH_KEYED: i32 = 2;
    let r = state::<Cursor>(s.mem, s.this_node());
    let of = s.mem.get(r);
    let (is_index, direction) = (
        !s.mem.get(of.source).index.is_none(),
        Direction::of(of.direction),
    );
    let (position, primary) = (of.position, of.primary);
    match s.stage() {
        0 => {
            sure!(s, may_move(s.mem, r, false));
            if BOTH && !is_index {
                let why = "The cursor's source is not an index.";
                return refused(s, ("InvalidAccessError", why));
            }
            if BOTH && direction.is_unique() {
                let why = "The cursor's direction is not 'next' or 'prev'.";
                return refused(s, ("InvalidAccessError", why));
            }
            if s.mem.get(r).got == 0 {
                return refused(s, PASSED);
            }
            let key = s.given(0);
            if !BOTH && matches!(key, Value::HOLE | Value::UNDEFINED) {
                return go_on(s, r, [Value::HOLE; 2], Value::int(1));
            }
            return to_key(s, key, OWN, KEYED);
        }
        KEYED => {
            if s.at(OWN) == Value::HOLE {
                return refused(s, NO_KEY);
            }
            if BOTH {
                let key = s.given(1);
                return to_key(s, key, OWN + 1, BOTH_KEYED);
            }
        }
        _ => {
            if s.at(OWN + 1) == Value::HOLE {
                return refused(s, NO_KEY);
            }
        }
    }
    sure!(s, may_move(s.mem, r, false));
    if s.mem.get(r).got == 0 {
        return refused(s, PASSED);
    }
    let store = s.interpreter.store;
    let mut order = key::compare(store, s.mem, s.at(OWN), position);
    if BOTH {
        order = order.then_with(|| key::compare(store, s.mem, s.at(OWN + 1), primary));
    }
    let why = match (direction.is_back(), order) {
        (false, Ordering::Greater) | (true, Ordering::Less) => {
            let to = [s.at(OWN), if BOTH { s.at(OWN + 1) } else { Value::HOLE }];
            return go_on(s, r, to, Value::int(1));
        }
        (false, _) => "The parameter is less than or equal to this cursor's position.",
        (true, _) => "The parameter is greater than or equal to this cursor's position.",
    };
    refused(s, ("DataError", why))
}

pub const CURSOR: &[Built] = &[
    does("source", |call| {
        Ok(call.mem.get(call.mem.get(this_cursor(call)).source).object)
    }),
    does("direction", |call| {
        let direction = DIRECTIONS[usize::from(call.mem.get(this_cursor(call)).direction)];
        Ok(Value::name(call.interpreter.store.name(direction).0))
    }),
    does("key", |call| Ok(call.mem.get(this_cursor(call)).key)),
    does("primaryKey", |call| {
        Ok(call.mem.get(this_cursor(call)).primary_key)
    }),
    does("request", |call| {
        Ok(call.mem.get(call.mem.get(this_cursor(call)).request).object)
    }),
    steps("advance", 0, |s| {
        let r = state::<Cursor>(s.mem, s.this_node());
        let count = s.given(0);
        if count.as_number() == Some(0.0) {
            let why = "A count argument with value 0 (zero) was supplied, must be greater than 0.";
            return next_type_error(s, why);
        }
        sure!(s, may_move(s.mem, r, false));
        if s.mem.get(r).got == 0 {
            return refused(s, PASSED);
        }
        go_on(s, r, [Value::HOLE; 2], count)
    }),
    steps("continue", 2, go_to::<false>),
    steps("continuePrimaryKey", 2, go_to::<true>),
    steps("update", 2, update),
    steps("delete", 0, |s| {
        let r = state::<Cursor>(s.mem, s.this_node());
        let by = sure!(s, may_move(s.mem, r, true));
        sure!(s, has_value(s.mem, r));
        let (from, key, source) = effective(s.mem, r);
        let range = Range::only(key).value(s.mem);
        let from = source_of(s.mem, from, Ref::NONE);
        asked(s, source, by, Op::Remove, &[from, range])
    }),
];

/// Whether the cursor stands at a record whose value it has.
fn has_value(mem: &Mem, r: Ref<Cursor>) -> Result<(), Why> {
    let of = mem.get(r);
    if of.got == 0 {
        return Err(PASSED);
    }
    if of.has_value == 0 {
        return Err(("InvalidStateError", "The cursor is a key cursor."));
    }
    Ok(())
}

/// §2.10 "effective object store" and "effective key" of a cursor, and its object.
fn effective(mem: &Mem, r: Ref<Cursor>) -> (Ref<ObjectStore>, Value, Value) {
    let of = mem.get(r);
    let handle = mem.get(of.source);
    let key = if handle.index.is_none() {
        of.position
    } else {
        of.primary
    };
    (handle.store, key, of.object)
}

/// §4.9 update ( value ).
fn update(s: &mut Step<'_, '_>) -> Next {
    const VALUE: usize = OWN;
    const FOUND: usize = OWN + 1;
    const CLONED: i32 = 1;
    const THREW: i32 = 2;
    const EXTRACTED: i32 = 3;
    let r = state::<Cursor>(s.mem, s.this_node());
    let by = s.mem.get(s.mem.get(r).source).transaction;
    let (from, key, source) = effective(s.mem, r);
    let path = s.mem.get(from).path;
    match s.stage() {
        0 => {
            sure!(s, may_move(s.mem, r, true));
            sure!(s, has_value(s.mem, r));
            return copy_value(s, by, VALUE, [CLONED, THREW]);
        }
        THREW => return thrown_on(s, by),
        CLONED => {
            wakes(s.mem, by);
            s.catch_no_more();
            if path != Value::NULL {
                let value = s.at(VALUE);
                return match key::evaluate(s.interpreter, s.mem, value, path) {
                    Some(found) => to_key(s, found, FOUND, EXTRACTED),
                    None => s.give(FOUND, Value::HOLE, EXTRACTED),
                };
            }
        }
        _ => {
            let found = s.at(FOUND);
            let is_it = found != Value::HOLE
                && key::compare(s.interpreter.store, s.mem, found, key).is_eq();
            if !is_it {
                let why = "The effective object store of this cursor uses in-line keys and evaluating the key path of the value parameter results in a different value than the cursor's effective key.";
                return refused(s, ("DataError", why));
            }
        }
    }
    sure!(s, may_move(s.mem, r, true));
    let given = [value_of(from), s.at(VALUE), key, Value::FALSE];
    asked(s, source, by, Op::Put, &given)
}

pub const CURSOR_VALUE: &[Built] = &[does("value", |call| {
    Ok(call.mem.get(this_cursor(call)).value)
})];
