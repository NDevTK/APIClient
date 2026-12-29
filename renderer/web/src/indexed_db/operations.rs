//! Indexed Database API 3.0 §6 Database operations, and how what they changed is taken back.
//!
//! A transaction has a list of its changes, a `Row` each, which are undone from the last on: §5.5 "all the changes made to the database
//! by the transaction are reverted".

use super::keeping::as_it_came;
use super::key::{self, Range};
use super::records::{Entry, Place, Records};
use super::{
    Cursor, Database, Direction, Index, ObjectStore, Request, Transaction, error, flag, of_value,
    value_of,
};
use crate::member::web;
use crate::{kept, platform};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::bytes::Bytes;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use std::cmp::Ordering;

/// What a request asks for, with what its `given` holds.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Op {
    /// §5.1 Opening a database connection: the database, and the version or a hole.
    Open,
    /// §5.3 Deleting a database: the database.
    Delete,
    /// §6.1 Object store storage operation: the store, the value, the key or a hole, and true for one that replaces nothing.
    Put,
    /// §6.4 Object store deletion operation: the store and the range.
    Remove,
    /// §6.6 Object store clear operation: the store.
    Clear,
    /// The making of an index and its deletion: the index.
    Fill,
    Drop,
    /// §6.5 Record counting operation: the store or the index, and the range.
    Count,
    /// §6.2 and §6.3, "retrieve a value" and "a key": the store or the index, and the range.
    Value,
    Key,
    /// "Retrieve multiple items": the store or the index, the range, the most there may be or 0, and the direction.
    Values,
    Keys,
    Snapshots,
    /// §6.7 Cursor iteration operation: the cursor, a key and a primary key to go to, or holes, and how many records to go on.
    Iterate,
}

impl Op {
    pub fn of(number: u16) -> Op {
        use Op::*;
        const ALL: [Op; 14] = [
            Open, Delete, Put, Remove, Clear, Fill, Drop, Count, Value, Key, Values, Keys,
            Snapshots, Iterate,
        ];
        ALL[usize::from(number)]
    }
}

/// The kinds of changes, by the first cell of their `Row`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Change {
    /// A record of a store was put in: the store and the key.
    Put = 0,
    /// One was taken out: the store, the key, what the indexes had of it, and the value.
    Removed,
    /// The records of a store were taken away: the store and the `Records`; those of an index.
    Cleared,
    ClearedIndex,
    /// The key generator went on: the store, and its number before.
    Counted,
    /// A store was made or deleted: the store.
    MadeStore,
    DeletedStore,
    /// The same of an index.
    MadeIndex,
    DeletedIndex,
    /// The records of a store got into an index, or are no longer: the index.
    Filled,
    Dropped,
    /// The name of a store or of an index before.
    NamedStore,
    NamedIndex,
    /// The version of a database before.
    Version,
}

impl Change {
    pub fn of(number: i32) -> Change {
        use Change::*;
        const ALL: [Change; 14] = [
            Put,
            Removed,
            Cleared,
            ClearedIndex,
            Counted,
            MadeStore,
            DeletedStore,
            MadeIndex,
            DeletedIndex,
            Filled,
            Dropped,
            NamedStore,
            NamedIndex,
            Version,
        ];
        ALL[usize::try_from(number).expect("a kind of change")]
    }
}

pub fn note(
    mem: &mut Mem,
    of: Ref<Transaction>,
    change: Change,
    what: impl IntoIterator<Item = Value>,
) {
    let cells = List::default().push(mem, Value::int(change as i32));
    let cells = cells.extend(mem, what);
    let change = Row::value(Row::of(mem, cells));
    let undo = std::mem::take(&mut mem.edit(of).undo).push(mem, change);
    mem.edit(of).undo = undo;
}

/// Takes the last change back. False if there is none.
pub fn undo(store: &Store, mem: &mut Mem, of: Ref<Transaction>) -> bool {
    let all = *mem.get(of).undo;
    let Some(last) = all.len().checked_sub(1) else {
        return false;
    };
    let cells = *mem
        .get(Row::at(all.get(mem, last).expect("the last one")))
        .cells;
    let rest = std::mem::take(&mut mem.edit(of).undo).cut(mem, last);
    mem.edit(of).undo = rest;
    let cell = |mem: &Mem, i| cells.get(mem, i).expect("each cell of a change");
    let kind = cell(mem, 0).as_int().expect("the kind of a change");
    let what = cell(mem, 1);
    let is = |change: Change| change as i32 == kind;
    let of_store = || of_value::<ObjectStore>(what);
    let of_index = || of_value::<Index>(what);
    if is(Change::Put) {
        let key = cell(mem, 2);
        take_out(store, mem, of_store(), key);
    } else if is(Change::Removed) {
        let entry = Entry {
            key: cell(mem, 2),
            beside: cell(mem, 3),
            value: cell(mem, 4),
        };
        put_back(store, mem, of_store(), entry);
    } else if is(Change::Cleared) {
        mem.edit(of_store()).records = of_value(cell(mem, 2));
    } else if is(Change::ClearedIndex) {
        mem.edit(of_index()).records = of_value(cell(mem, 2));
    } else if is(Change::Counted) {
        let before = cell(mem, 2).as_number().expect("a number before");
        mem.edit(of_store()).next = before;
    } else if is(Change::MadeStore) {
        let of = of_store();
        let database = mem.get(of).database;
        let stores = std::mem::take(&mut mem.edit(database).stores);
        let stores = super::without(mem, stores, what);
        mem.edit(database).stores = stores;
        mem.edit(of).flags |= flag::GONE;
    } else if is(Change::DeletedStore) {
        let of = of_store();
        let database = mem.get(of).database;
        let stores = std::mem::take(&mut mem.edit(database).stores).push(mem, what);
        mem.edit(database).stores = stores;
        mem.edit(of).flags &= !flag::GONE;
    } else if is(Change::MadeIndex) {
        let of = of_index();
        let above = mem.get(of).store;
        let indexes = std::mem::take(&mut mem.edit(above).indexes);
        let indexes = super::without(mem, indexes, what);
        mem.edit(above).indexes = indexes;
        mem.edit(of).flags |= flag::GONE;
    } else if is(Change::DeletedIndex) {
        let of = of_index();
        let above = mem.get(of).store;
        let indexes = std::mem::take(&mut mem.edit(above).indexes).push(mem, what);
        mem.edit(above).indexes = indexes;
        mem.edit(of).flags &= !flag::GONE;
    } else if is(Change::Filled) {
        set_filled(mem, of_index(), false);
    } else if is(Change::Dropped) {
        set_filled(mem, of_index(), true);
    } else if is(Change::NamedStore) {
        let name = cell(mem, 2);
        mem.edit(of_store()).name = name;
    } else if is(Change::NamedIndex) {
        let name = cell(mem, 2);
        mem.edit(of_index()).name = name;
    } else {
        debug_assert!(is(Change::Version), "every kind of change is taken back");
        let before = cell(mem, 2).as_number().expect("a version before");
        mem.edit(of_value::<Database>(what)).version = before as u64;
    }
    true
}

/// Whether the records of its store are in the index from here on.
fn set_filled(mem: &mut Mem, index: Ref<Index>, is_filled: bool) {
    let (store, value) = (mem.get(index).store, value_of(index));
    let filled = std::mem::take(&mut mem.edit(store).filled);
    let filled = match is_filled {
        true => filled.push(mem, value),
        false => super::without(mem, filled, value),
    };
    mem.edit(store).filled = filled;
    let of = mem.edit(index);
    of.flags = of.flags & !flag::FILLED | if is_filled { flag::FILLED } else { 0 };
}

/// The pairs that an entry of a store has beside it: each index, and the key it has the record by.
fn pairs(mem: &Mem, beside: Value) -> Vec<(Ref<Index>, Value)> {
    let all: Vec<Value> = mem.get(Row::at(beside)).cells.iter(mem).collect();
    let pair = |pair: &[Value]| (of_value::<Index>(pair[0]), pair[1]);
    all.chunks(2).map(pair).collect()
}

/// Takes the record with this key out of a store and out of its indexes.
///
/// An index that was dropped keeps what it had, since that is there again where this is taken back.
pub fn take_out(store: &Store, mem: &mut Mem, of: Ref<ObjectStore>, key: Value) -> Option<Entry> {
    let records = mem.get(of).records;
    let at = Records::find(store, mem, records, key, Value::HOLE).ok()?;
    let entry = Records::get(mem, records, at).expect("it was found");
    Records::remove(mem, records, at);
    for (index, by) in pairs(mem, entry.beside) {
        if mem.get(index).flags & flag::FILLED != 0 {
            let records = mem.get(index).records;
            if let Ok(at) = Records::find(store, mem, records, by, entry.key) {
                Records::remove(mem, records, at);
            }
        }
    }
    Some(entry)
}

/// Puts a record into a store that has none with this key, and into the indexes that it is said to be in.
pub fn put_back(store: &Store, mem: &mut Mem, of: Ref<ObjectStore>, entry: Entry) {
    let records = mem.get(of).records;
    let at = Records::find(store, mem, records, entry.key, Value::HOLE);
    let at = at.expect_err("no record has the key");
    Records::insert(mem, records, at, entry);
    for (index, by) in pairs(mem, entry.beside) {
        if mem.get(index).flags & flag::FILLED != 0 {
            into_index(store, mem, index, by, entry.key);
        }
    }
}

fn into_index(store: &Store, mem: &mut Mem, index: Ref<Index>, by: Value, key: Value) {
    let records = mem.get(index).records;
    if let Err(at) = Records::find(store, mem, records, by, key) {
        let entry = Entry {
            key: by,
            beside: key,
            value: Value::HOLE,
        };
        Records::insert(mem, records, at, entry);
    }
}

/// The records of what a request reads, as `source_of` names it, and of an index the store that has the values.
fn records_of(mem: &Mem, source: Value) -> (Ref<Records>, Option<Ref<ObjectStore>>) {
    let cells = *mem.get(Row::at(source)).cells;
    let store = of_value::<ObjectStore>(cells.get(mem, 0).expect("the store"));
    match cells.get(mem, 1) {
        Some(index) => (mem.get(of_value::<Index>(index)).records, Some(store)),
        None => (mem.get(store).records, None),
    }
}

/// How a request names what it reads: a `Row` of the store, and behind it the index if it reads one.
pub fn source_of(mem: &mut Mem, store: Ref<ObjectStore>, index: Ref<Index>) -> Value {
    let mut cells = List::default().push(mem, value_of(store));
    if let Some(index) = index.some() {
        cells = cells.push(mem, value_of(index));
    }
    Row::value(Row::of(mem, cells))
}

/// The value of a record: of an index that of the record it stands for.
fn value_at(store: &Store, mem: &Mem, entry: Entry, of: Option<Ref<ObjectStore>>) -> Value {
    match of {
        None => entry.value,
        Some(of) => {
            let records = mem.get(of).records;
            let at = Records::find(store, mem, records, entry.beside, Value::HOLE);
            let at = at.expect("an index has no record whose store has none");
            Records::get(mem, records, at).expect("it was found").value
        }
    }
}

/// The records in a range, as the places of the first and of the one behind the last.
fn bounds(store: &Store, mem: &Mem, records: Ref<Records>, range: Range) -> (Place, Place) {
    let first = Records::first(mem, records, |of| range.is_behind(store, mem, of.key));
    let last = Records::first(mem, records, |of| range.reaches(store, mem, of.key));
    (first, last)
}

/// Records that one step has its turn with, between which others may have theirs.
const PIECE: u32 = 64;

/// Performs the request in `A`. Returns what its result is; an error is thrown, behind which its changes are still to be taken back.
pub fn operate(s: &mut Step<'_, '_>) -> Next {
    let r = of_value::<Request>(s.at(A));
    let given = *s.mem.get(Row::at(s.mem.get(r).given)).cells;
    let given = |s: &Step<'_, '_>, i| given.get(s.mem, i).expect("what the operation is given");
    match Op::of(s.mem.get(r).op) {
        Op::Open | Op::Delete => unreachable!("`open` sees to them"),
        Op::Put => put(s, r, given),
        Op::Remove => {
            let source = *s.mem.get(Row::at(given(s, 0))).cells;
            let of = of_value::<ObjectStore>(source.get(s.mem, 0).expect("the store"));
            let range = Range::of(s.mem, given(s, 1));
            remove(s, r, of, range)
        }
        Op::Clear => {
            let of = of_value::<ObjectStore>(given(s, 0));
            clear(s.mem, s.mem.get(r).transaction, of);
            Next::Return(Value::UNDEFINED)
        }
        Op::Fill => {
            let index = of_value::<Index>(given(s, 0));
            fill(s, r, index)
        }
        Op::Drop => {
            let index = of_value::<Index>(given(s, 0));
            set_filled(s.mem, index, false);
            note(
                s.mem,
                s.mem.get(r).transaction,
                Change::Dropped,
                [value_of(index)],
            );
            Next::Return(Value::UNDEFINED)
        }
        Op::Count => {
            let (records, _) = records_of(s.mem, given(s, 0));
            let range = Range::of(s.mem, given(s, 1));
            let (first, last) = bounds(s.interpreter.store, s.mem, records, range);
            s.work.charge(u64::from(last.0 - first.0));
            let count = Records::between(s.mem, records, first, last);
            Next::Return(Value::number(count.into()))
        }
        op @ (Op::Value | Op::Key) => {
            if s.stage() != 0 {
                return Next::Return(s.at(OWN));
            }
            let (records, of) = records_of(s.mem, given(s, 0));
            let range = Range::of(s.mem, given(s, 1));
            let store = s.interpreter.store;
            let (first, _) = bounds(store, s.mem, records, range);
            let entry = Records::get(s.mem, records, first);
            let Some(entry) = entry.filter(|entry| range.reaches(store, s.mem, entry.key)) else {
                return Next::Return(Value::UNDEFINED);
            };
            if op == Op::Key {
                let key = if of.is_some() {
                    entry.beside
                } else {
                    entry.key
                };
                return Next::Return(key::value_of(s.interpreter, s.mem, key));
            }
            let value = value_at(store, s.mem, entry, of);
            copy(s, value, OWN, 1)
        }
        op @ (Op::Values | Op::Keys | Op::Snapshots) => many(s, op, given),
        Op::Iterate => iterate(s, given),
    }
}

/// Copies a value that a store has: StructuredDeserialize, which nothing of the page takes part in.
fn copy(s: &mut Step<'_, '_>, value: Value, into: usize, then: i32) -> Next {
    if let Some(bytes) = as_it_came(value) {
        let made = made_of(s, bytes);
        return s.give(into, made, then);
    }
    let given = [value, Value::int(0), Value::HOLE];
    s.run(web(s.interpreter.store).clone, given, into, then)
}

/// The value that these bytes say, or null where they say none.
fn made_of(s: &mut Step<'_, '_>, bytes: Ref<Bytes>) -> Value {
    let length = s.mem.get(bytes).length();
    s.work.charge(u64::from(length / 8));
    let bytes = Bytes::row(s.mem, bytes, 0, length);
    kept::read(s.interpreter, s.mem, &bytes).unwrap_or(Value::NULL)
}

/// §6.6 Object store clear operation.
fn clear(mem: &mut Mem, by: Ref<Transaction>, of: Ref<ObjectStore>) {
    let old = value_of(mem.get(of).records);
    note(mem, by, Change::Cleared, [value_of(of), old]);
    let new = Records::new(mem);
    mem.edit(of).records = new;
    for index in mem.get(of).filled.iter(mem).collect::<Vec<_>>() {
        let index = of_value::<Index>(index);
        let old = value_of(mem.get(index).records);
        note(mem, by, Change::ClearedIndex, [value_of(index), old]);
        let new = Records::new(mem);
        mem.edit(index).records = new;
    }
}

/// Takes a record out of a store and notes it.
fn remove_one(
    store: &Store,
    mem: &mut Mem,
    by: Ref<Transaction>,
    of: Ref<ObjectStore>,
    key: Value,
) {
    if let Some(old) = take_out(store, mem, of, key) {
        let what = [value_of(of), old.key, old.beside, old.value];
        note(mem, by, Change::Removed, what);
    }
}

/// §6.4 Object store deletion operation.
fn remove(s: &mut Step<'_, '_>, r: Ref<Request>, of: Ref<ObjectStore>, range: Range) -> Next {
    let (store, by) = (s.interpreter.store, s.mem.get(r).transaction);
    for _ in 0..PIECE {
        let records = s.mem.get(of).records;
        let (first, _) = bounds(store, s.mem, records, range);
        let entry = Records::get(s.mem, records, first);
        let Some(entry) = entry.filter(|entry| range.reaches(store, s.mem, entry.key)) else {
            return Next::Return(Value::UNDEFINED);
        };
        remove_one(store, s.mem, by, of, entry.key);
        s.work.charge(8);
    }
    Next::More
}

/// What an index says to a record that has a key it has already.
fn not_unique(s: &mut Step<'_, '_>, index: Ref<Index>) -> Next {
    let name = text::whole(s.interpreter.store, s.mem, s.mem.get(index).name);
    let why = format!(
        "Unable to add key to index '{name}': at least one key does not satisfy the uniqueness requirements."
    );
    Next::Throw(error(s, "ConstraintError", &why))
}

/// The keys by which an index has a record, of what `key::convert` made of its key path's value.
fn keys_in(mem: &Mem, index: Ref<Index>, key: Value) -> Vec<Value> {
    if key == Value::HOLE {
        return Vec::new();
    }
    let is_multi = mem.get(index).flags & flag::MULTI != 0;
    let keys = is_multi.then(|| key::keys_of(mem, key)).flatten();
    keys.unwrap_or(vec![key])
}

/// Has the key of a value in an index be made in the cell `into`, a hole if it has none.
fn key_in(s: &mut Step<'_, '_>, index: Ref<Index>, value: Value, into: usize, then: i32) -> Next {
    let of = s.mem.get(index);
    let (path, is_multi) = (of.path, of.flags & flag::MULTI != 0);
    match key::evaluate(s.interpreter, s.mem, value, path) {
        Some(found) => {
            let given = [found, Value::boolean(is_multi)];
            s.run(web(s.interpreter.store).to_key, given, into, then)
        }
        None => s.give(into, Value::HOLE, then),
    }
}

/// Whether an index that is unique has one of these keys.
fn is_taken(store: &Store, mem: &Mem, index: Ref<Index>, keys: &[Value]) -> bool {
    let of = mem.get(index);
    of.flags & flag::UNIQUE != 0
        && keys.iter().any(|key| {
            let at = Records::first(mem, of.records, |of| {
                key::compare(store, mem, of.key, *key) == Ordering::Less
            });
            let found = Records::get(mem, of.records, at);
            found.is_some_and(|of| key::compare(store, mem, of.key, *key).is_eq())
        })
}

/// §2.11 the greatest number that a key generator gives.
const LAST: f64 = 9007199254740992.0;

/// §6.1 Object store storage operation.
fn put(s: &mut Step<'_, '_>, r: Ref<Request>, given: impl Fn(&Step<'_, '_>, u32) -> Value) -> Next {
    /// The key, what the indexes have so far, which of them is next, and the key that it has.
    const KEY: usize = OWN;
    const BESIDE: usize = OWN + 1;
    const NEXT: usize = OWN + 2;
    const FOUND: usize = OWN + 3;
    const INDEXED: i32 = 1;
    const FOUND_IT: i32 = 2;
    let store = s.interpreter.store;
    let of = of_value::<ObjectStore>(given(s, 0));
    let (by, value) = (s.mem.get(r).transaction, given(s, 1));
    match s.stage() {
        0 => {
            let mut key = given(s, 2);
            let (counts, next) = (s.mem.get(of).flags & flag::COUNTS != 0, s.mem.get(of).next);
            if counts {
                let number = match key {
                    Value::HOLE => {
                        if next > LAST {
                            let why = "Maximum key generator value reached.";
                            return Next::Throw(error(s, "ConstraintError", why));
                        }
                        key = Value::number(next);
                        let path = s.mem.get(of).path;
                        if path != Value::NULL {
                            key::inject(s.interpreter, s.mem, value, key, path);
                        }
                        Some(next)
                    }
                    key => key.as_number().filter(|number| *number >= next),
                };
                if let Some(number) = number {
                    let before = Value::number(next);
                    note(s.mem, by, Change::Counted, [value_of(of), before]);
                    let number = number.min(LAST).floor();
                    // The number behind the greatest is one that says that there is none.
                    let next = if number == LAST {
                        LAST + 2.0
                    } else {
                        number + 1.0
                    };
                    s.mem.edit(of).next = next;
                }
            }
            s.set(KEY, key);
            let records = s.mem.get(of).records;
            if Records::find(store, s.mem, records, key, Value::HOLE).is_ok() {
                if given(s, 3) == Value::TRUE {
                    let why = "Key already exists in the object store.";
                    return Next::Throw(error(s, "ConstraintError", why));
                }
                remove_one(store, s.mem, by, of, key);
            }
            let beside = Row::value(Row::of(s.mem, List::default()));
            s.set(BESIDE, beside);
            s.work.charge(8);
            s.give(NEXT, Value::int(0), INDEXED)
        }
        INDEXED => {
            let at = s.at(NEXT).as_int().expect("a count") as u32;
            let Some(index) = s.mem.get(of).filled.get(s.mem, at) else {
                let entry = Entry {
                    key: s.at(KEY),
                    beside: s.at(BESIDE),
                    value,
                };
                put_back(store, s.mem, of, entry);
                note(s.mem, by, Change::Put, [value_of(of), entry.key]);
                return Next::Return(key::value_of(s.interpreter, s.mem, entry.key));
            };
            key_in(s, of_value(index), value, FOUND, FOUND_IT)
        }
        _ => {
            let at = s.at(NEXT).as_int().expect("a count") as u32;
            let index = s.mem.get(of).filled.get(s.mem, at);
            let index = of_value::<Index>(index.expect("the index whose turn it was"));
            let keys = keys_in(s.mem, index, s.at(FOUND));
            if is_taken(store, s.mem, index, &keys) {
                return not_unique(s, index);
            }
            let beside = s.row(BESIDE);
            for key in keys {
                Row::push(s.mem, beside, value_of(index));
                Row::push(s.mem, beside, key);
            }
            s.give(NEXT, Value::int(at as i32 + 1), INDEXED)
        }
    }
}

/// The making of an index: every record of its store gets into it, as §4.5 createIndex() has it "processed as an asynchronous request
/// within the upgrade transaction".
fn fill(s: &mut Step<'_, '_>, r: Ref<Request>, index: Ref<Index>) -> Next {
    /// Which record is next, as the two numbers of its place, and its key in the index.
    const PIECE_AT: usize = OWN;
    const AT: usize = OWN + 1;
    const FOUND: usize = OWN + 2;
    const NEXT: i32 = 1;
    const FOUND_IT: i32 = 2;
    let store = s.interpreter.store;
    let of = s.mem.get(index).store;
    if s.stage() == 0 {
        s.set(PIECE_AT, Value::int(0));
        return s.give(AT, Value::int(0), NEXT);
    }
    let records = s.mem.get(of).records;
    let number = |cell| s.at(cell).as_int().expect("a place") as u32;
    let at = Place(number(PIECE_AT), number(AT));
    let Some(entry) = Records::get(s.mem, records, at) else {
        set_filled(s.mem, index, true);
        note(
            s.mem,
            s.mem.get(r).transaction,
            Change::Filled,
            [value_of(index)],
        );
        return Next::Return(Value::UNDEFINED);
    };
    s.work.charge(4);
    if s.stage() == NEXT {
        let value = match as_it_came(entry.value) {
            Some(bytes) => made_of(s, bytes),
            None => entry.value,
        };
        return key_in(s, index, value, FOUND, FOUND_IT);
    }
    let keys = keys_in(s.mem, index, s.at(FOUND));
    if is_taken(store, s.mem, index, &keys) {
        return not_unique(s, index);
    }
    if !keys.is_empty() {
        // The record has a list of its own from here on: a change that was noted has the one before.
        let beside = *s.mem.get(Row::at(entry.beside)).cells;
        let beside: Vec<Value> = beside.iter(s.mem).collect();
        let more = keys.iter().flat_map(|key| [value_of(index), *key]);
        let beside = List::default().extend(s.mem, beside.into_iter().chain(more));
        let beside = Row::value(Row::of(s.mem, beside));
        Records::replace(s.mem, records, at, Entry { beside, ..entry });
        for key in keys {
            into_index(store, s.mem, index, key, entry.key);
        }
    }
    let next = Records::next(s.mem, records, at);
    s.set(PIECE_AT, Value::int(next.0 as i32));
    s.give(AT, Value::int(next.1 as i32), NEXT)
}

/// §6.2 and §6.3 "retrieve multiple items".
fn many(s: &mut Step<'_, '_>, op: Op, given: impl Fn(&Step<'_, '_>, u32) -> Value) -> Next {
    /// The `Entry`s that are given, three values each, how many had their turn, what they are made, and the copy of a value.
    const ENTRIES: usize = OWN;
    const DONE: usize = OWN + 1;
    const MADE: usize = OWN + 2;
    const COPY: usize = OWN + 3;
    const NEXT: i32 = 1;
    const COPIED: i32 = 2;
    let store = s.interpreter.store;
    let (records, of) = records_of(s.mem, given(s, 0));
    if s.stage() == 0 {
        let range = Range::of(s.mem, given(s, 1));
        let most = given(s, 2).as_number().expect("a count") as u32;
        let most = if most == 0 { u32::MAX } else { most };
        let direction = Direction::of(given(s, 3).as_int().expect("a direction") as u16);
        let all = chosen(store, s.mem, records, range, direction, most);
        s.work.charge(all.len() as u64);
        let all = all.iter().flat_map(|of| [of.key, of.beside, of.value]);
        let all = List::default().extend(s.mem, all);
        let all = Row::value(Row::of(s.mem, all));
        s.set(ENTRIES, all);
        let made = Row::value(Row::of(s.mem, List::default()));
        s.set(MADE, made);
        return s.give(DONE, Value::int(0), NEXT);
    }
    let all = *s.mem.get(s.row(ENTRIES)).cells;
    let done = s.at(DONE).as_int().expect("a count") as u32;
    let Some(key) = all.get(s.mem, done * 3) else {
        let made = s.row(MADE);
        let made = std::mem::take(&mut s.mem.edit(made).cells);
        return Next::Return(s.array(made));
    };
    let cell = |i| all.get(s.mem, done * 3 + i).expect("each cell of a record");
    let entry = Entry {
        key,
        beside: cell(1),
        value: cell(2),
    };
    let primary = if of.is_some() {
        entry.beside
    } else {
        entry.key
    };
    if s.stage() == NEXT && op != Op::Keys {
        let value = value_at(store, s.mem, entry, of);
        return copy(s, value, COPY, COPIED);
    }
    let made = match op {
        Op::Keys => key::value_of(s.interpreter, s.mem, primary),
        Op::Values => s.at(COPY),
        _ => {
            let key = key::value_of(s.interpreter, s.mem, key);
            let primary = key::value_of(s.interpreter, s.mem, primary);
            let state = List::default().extend(s.mem, [key, primary, s.at(COPY)]);
            let state = Row::value(Row::of(s.mem, state));
            Value::object(platform::make(s.interpreter, s.mem, Home::IDBRecord, state))
        }
    };
    let row = s.row(MADE);
    Row::push(s.mem, row, made);
    s.work.charge(4);
    s.give(DONE, Value::int(done as i32 + 1), NEXT)
}

/// The records of a range in this direction, `most` of them. Of those with the same key a direction that says each once has the
/// first.
fn chosen(
    store: &Store,
    mem: &Mem,
    records: Ref<Records>,
    range: Range,
    direction: Direction,
    most: u32,
) -> Vec<Entry> {
    let (first, last) = bounds(store, mem, records, range);
    let mut all: Vec<Entry> = Vec::new();
    let is_same = |all: &[Entry], entry: Entry| {
        let same = |last: &Entry| key::compare(store, mem, last.key, entry.key).is_eq();
        direction.is_unique() && all.last().is_some_and(same)
    };
    if direction.is_back() {
        let mut at = last;
        while at != first
            && let Some(before) = Records::before(mem, records, at)
        {
            let entry = Records::get(mem, records, before).expect("inside the records");
            if is_same(&all, entry) {
                let last = all.len() - 1;
                all[last] = entry;
            } else if all.len() as u32 == most {
                break;
            } else {
                all.push(entry);
            }
            at = before;
        }
        return all;
    }
    let mut at = first;
    while at != last && (all.len() as u32) < most {
        let entry = Records::get(mem, records, at).expect("inside the records");
        if !is_same(&all, entry) {
            all.push(entry);
        }
        at = Records::next(mem, records, at);
    }
    all
}

/// §6.7 Cursor iteration operation.
fn iterate(s: &mut Step<'_, '_>, given: impl Fn(&Step<'_, '_>, u32) -> Value) -> Next {
    let store = s.interpreter.store;
    let cursor = of_value::<Cursor>(given(s, 0));
    if s.stage() != 0 {
        let value = s.at(OWN);
        let of = s.mem.edit(cursor);
        (of.value, of.got) = (value, 1);
        return Next::Return(of.object);
    }
    let of = s.mem.get(cursor);
    let (direction, range) = (Direction::of(of.direction), Range::of(s.mem, of.range));
    let handle = s.mem.get(of.source);
    let is_index = !handle.index.is_none();
    let (records, value_of) = match handle.index.some() {
        Some(index) => (s.mem.get(index).records, Some(handle.store)),
        None => (s.mem.get(handle.store).records, None),
    };
    let (to, to_primary) = (given(s, 1), given(s, 2));
    let (mut position, mut primary) = (of.position, of.primary);
    let count = given(s, 3).as_number().expect("a count") as u32;
    let mut found = None;
    for _ in 0..count {
        found = next_of(
            store,
            s.mem,
            records,
            (direction, range, is_index),
            [to, to_primary],
            [position, primary],
        );
        s.work.charge(4);
        let Some(entry) = found else { break };
        (position, primary) = (entry.key, entry.beside);
    }
    let Some(entry) = found else {
        let of = s.mem.edit(cursor);
        (of.key, of.primary_key, of.value) = (Value::UNDEFINED, Value::UNDEFINED, Value::UNDEFINED);
        return Next::Return(Value::NULL);
    };
    let effective = if is_index { entry.beside } else { entry.key };
    let key = key::value_of(s.interpreter, s.mem, entry.key);
    let primary_key = key::value_of(s.interpreter, s.mem, effective);
    let of = s.mem.edit(cursor);
    (of.position, of.primary) = (position, if is_index { primary } else { Value::HOLE });
    (of.key, of.primary_key) = (key, primary_key);
    if of.has_value == 0 {
        of.got = 1;
        return Next::Return(of.object);
    }
    let value = value_at(store, s.mem, entry, value_of);
    copy(s, value, OWN, 1)
}

/// The "found record" of §6.7 for a cursor in this direction at `position`, which is to go to the keys of `to` at least.
fn next_of(
    store: &Store,
    mem: &Mem,
    records: Ref<Records>,
    (direction, range, is_index): (Direction, Range, bool),
    [to, to_primary]: [Value; 2],
    [position, primary]: [Value; 2],
) -> Option<Entry> {
    let order = |entry: Entry, key: Value, beside: Value| {
        let order = key::compare(store, mem, entry.key, key);
        match beside {
            Value::HOLE => order,
            beside => order.then_with(|| key::compare(store, mem, entry.beside, beside)),
        }
    };
    // Whether the cursor passed the record, or is to pass it. One that says each key once goes on by the keys alone.
    let beside = if is_index && !direction.is_unique() {
        primary
    } else {
        Value::HOLE
    };
    let is_back = direction.is_back();
    let passes = |entry: Entry| {
        let (behind, ahead) = match is_back {
            true => (Ordering::Greater, range.reaches(store, mem, entry.key)),
            false => (Ordering::Less, !range.is_behind(store, mem, entry.key)),
        };
        let passed = position != Value::HOLE
            && matches!(order(entry, position, beside), of if of == behind || of == Ordering::Equal);
        !ahead || passed || (to != Value::HOLE && order(entry, to, to_primary) == behind)
    };
    if !is_back {
        let at = Records::first(mem, records, passes);
        let entry = Records::get(mem, records, at)?;
        return range.reaches(store, mem, entry.key).then_some(entry);
    }
    let behind = Records::first(mem, records, |entry| !passes(entry));
    let at = Records::before(mem, records, behind)?;
    let entry = Records::get(mem, records, at).expect("inside the records");
    if range.is_behind(store, mem, entry.key) {
        return None;
    }
    if !direction.is_unique() {
        return Some(entry);
    }
    let first = Records::first(mem, records, |of| {
        key::compare(store, mem, of.key, entry.key) == Ordering::Less
    });
    Records::get(mem, records, first)
}
