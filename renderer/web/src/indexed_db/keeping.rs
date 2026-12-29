//! What a page and who runs it say to one another of its databases (`does`): the requests, what comes of them, and what other pages did.

use super::does::Store as OfStore;
use super::does::{Change, Commit, Does, Done, Entry as Said, Head, Index as OfIndex, Path, Units};
use super::open::{self, phase};
use super::operations::{self, Change as Did};
use super::records::{Entry, Records};
use super::transaction::{self, Lock};
use super::{
    Database, Index, Mode, ObjectStore, Request, Transaction, flag, key, of_value, queue_in,
    value_of,
};
use crate::member::web;
use crate::request::{self, How, Request as Asked, Use};
use crate::{exception, frames, kept, tasks};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;

/// Whether who runs the page has the database: `Database::known`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Known {
    /// It was not asked yet.
    Nothing,
    /// The page has all of it, and hears of what others change.
    Is,
    /// Nobody has it but the path.
    Apart,
}

/// Whether what is done to the database is to be said.
pub fn is_shared(mem: &Mem, of: Ref<Database>) -> bool {
    mem.get(of).known == Known::Is as u32
}

/// The kinds of `Does`, by the first cell of the `Row` that `Asked::module` has. The second is the database, or for `LISTS` a promise.
const LISTS: i32 = 0;
const COMES: i32 = 1;
const TELLS: i32 = 2;
const WAITS: i32 = 3;
const LEAVES: i32 = 4;
const CLOSES: i32 = 5;
const HEARD: i32 = 6;
const LOCKS: i32 = 7;
const COMMITS: i32 = 8;
const UNLOCKS: i32 = 9;

fn asks(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    act: i32,
    what: impl IntoIterator<Item = Value>,
) {
    let cells = List::default().push(mem, Value::int(act));
    let cells = cells.extend(mem, what);
    let cells = Row::value(Row::of(mem, cells));
    let address = Value::name(interpreter.store.name("about:databases").0);
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let r = Asked::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    new.set_purpose(Use::Databases);
    new.module = cells;
    request::send(interpreter, mem, r, false);
}

/// §4.3 databases().
pub fn lists(interpreter: &Interpreter<'_>, mem: &mut Mem, promise: Value) {
    asks(interpreter, mem, LISTS, [promise]);
}

/// The first request in the queue of the database is to have its turn.
pub fn comes(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    let reads = mem.get(of).known == Known::Nothing as u32;
    mem.edit(of).is_asked = 1;
    asks(
        interpreter,
        mem,
        COMES,
        [value_of(of), Value::boolean(reads)],
    );
}

/// Whose turn it is wants the connections of other pages to hear of these versions.
pub fn tells(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>, versions: [u64; 2]) {
    let versions = versions.map(|of| Value::number(of as f64));
    let what = [value_of(of), versions[0], versions[1]];
    asks(interpreter, mem, TELLS, what);
}

pub fn waits(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    asks(interpreter, mem, WAITS, [value_of(of)]);
}

fn holds(mem: &Mem, of: Ref<Database>) -> Value {
    Value::boolean(!mem.get(of).connections.is_empty())
}

/// The turn is over.
pub fn leaves(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    let turn = Value::number(mem.get(of).turn.into());
    let what = [value_of(of), turn, holds(mem, of)];
    mem.edit(of).turn = 0;
    asks(interpreter, mem, LEAVES, what);
}

/// A connection is closed. Nobody has to hear of that while another is open, nor at a turn of this page, whose end says it.
pub fn closes(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    let database = mem.get(of);
    if is_shared(mem, of) && database.turn == 0 && database.connections.is_empty() {
        asks(interpreter, mem, CLOSES, [value_of(of)]);
    }
}

/// The connections of the page heard of a new version that the one at this turn wants.
pub fn heard(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>, turn: Value) {
    let what = [value_of(of), turn, holds(mem, of)];
    asks(interpreter, mem, HEARD, what);
}

/// A transaction may begin as far as the page knows, and waits for those of others.
pub fn locks(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    let database = mem.get(mem.get(r).connection).database;
    mem.edit(r).lock = Lock::Asked as u32;
    asks(interpreter, mem, LOCKS, [value_of(database), value_of(r)]);
}

/// A transaction is over that changed nothing.
pub fn unlocks(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Transaction>) {
    let database = mem.get(mem.get(r).connection).database;
    mem.edit(r).lock = Lock::None as u32;
    asks(interpreter, mem, UNLOCKS, [value_of(database), value_of(r)]);
}

/// A database is deleted, by the request whose turn it is.
pub fn deletes(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>) {
    let nothing = Row::value(Row::of(mem, List::default()));
    let what = [value_of(of), Value::NULL, nothing, nothing];
    asks(interpreter, mem, COMMITS, what);
}

/// What a transaction changed of a store: all of it is said, or its head and the records of these keys.
struct Changed {
    of: Ref<ObjectStore>,
    is_whole: bool,
    has_head: bool,
    keys: Vec<Value>,
}

/// What the transaction changed, and the numbers of the stores that it took away.
fn changed_by(store: &Store, mem: &Mem, r: Ref<Transaction>) -> (Vec<Changed>, Vec<Value>) {
    let mut all: Vec<Changed> = Vec::new();
    for change in mem.get(r).undo.iter(mem) {
        let cells = *mem.get(Row::at(change)).cells;
        let cell = |i| cells.get(mem, i).expect("each cell of a change");
        let of_index = || mem.get(of_value::<Index>(cell(1))).store;
        let kind = Did::of(cell(0).as_int().expect("the kind of a change"));
        let of = match kind {
            Did::Version => continue,
            Did::ClearedIndex | Did::MadeIndex | Did::DeletedIndex => of_index(),
            Did::Filled | Did::Dropped | Did::NamedIndex => of_index(),
            _ => of_value::<ObjectStore>(cell(1)),
        };
        let at = all.iter().position(|known| known.of == of);
        let at = at.unwrap_or_else(|| {
            all.push(Changed {
                of,
                is_whole: false,
                has_head: false,
                keys: Vec::new(),
            });
            all.len() - 1
        });
        let known = &mut all[at];
        match kind {
            Did::Put | Did::Removed => known.keys.push(cell(2)),
            Did::Cleared => known.is_whole = true,
            Did::MadeStore | Did::Filled => (known.is_whole, known.has_head) = (true, true),
            Did::Counted | Did::ClearedIndex | Did::Version => {}
            _ => known.has_head = true,
        }
    }
    let is_gone = |of: &Changed| mem.get(of.of).flags & flag::GONE != 0;
    let gone = all.iter().filter(|of| is_gone(of));
    let gone = gone.map(|of| Value::number(mem.get(of.of).number.into()));
    let gone = gone.collect();
    all.retain(|of| !is_gone(of));
    for of in &mut all {
        of.keys.sort_by(|a, b| key::compare(store, mem, *a, *b));
        of.keys
            .dedup_by(|a, b| key::compare(store, mem, *a, *b).is_eq());
    }
    (all, gone)
}

/// The cells of a store in what `commits` asks: the store, whether its head is said, whether all its records are, a `Row` of the keys that are gone, and
/// one of the records: the key, what is beside it, and the bytes of the value.
const EACH: u32 = 5;
const EACH_RECORD: usize = 3;

/// Has what the transaction in `A` changed be kept. `did` has what comes of that.
pub fn commits(s: &mut Step<'_, '_>) -> Next {
    /// A `Row` of the stores as above, another of the numbers of those that are gone, one of the records whose value waits (the `Row` it goes to, its
    /// key, what is beside it, its value), and which of these is next.
    const STORES: usize = OWN;
    const GONE: usize = OWN + 1;
    const REST: usize = OWN + 2;
    const NEXT: usize = OWN + 3;
    const KEPT: usize = OWN + 4;
    const EACH_LEFT: u32 = 4;
    let r = of_value::<Transaction>(s.at(A));
    let store = s.interpreter.store;
    if s.stage() == 0 {
        let (all, gone) = changed_by(store, s.mem, r);
        let row = |s: &mut Step<'_, '_>, cells: Vec<Value>| {
            let cells = List::default().extend(s.mem, cells);
            Row::value(Row::of(s.mem, cells))
        };
        let (mut stores, mut rest) = (Vec::new(), Vec::new());
        for of in all {
            let records = s.mem.get(of.of).records;
            let entries = match of.is_whole {
                true => Records::all(s.mem, records),
                false => {
                    let find = |key: &Value| {
                        let at = Records::find(store, s.mem, records, *key, Value::HOLE);
                        Records::get(s.mem, records, at.ok()?)
                    };
                    of.keys.iter().filter_map(find).collect()
                }
            };
            s.work.charge(entries.len() as u64);
            let is_there =
                |key: &Value| Records::find(store, s.mem, records, *key, Value::HOLE).is_ok();
            let keys = of.keys.iter().filter(|key| !of.is_whole && !is_there(key));
            let keys = keys.copied().collect();
            let (keys, into) = (row(s, keys), row(s, Vec::new()));
            for entry in entries {
                rest.extend([into, entry.key, entry.beside, entry.value]);
            }
            let is = [of.has_head, of.is_whole].map(Value::boolean);
            stores.extend([value_of(of.of), is[0], is[1], keys, into]);
        }
        for (at, cells) in [(STORES, stores), (GONE, gone), (REST, rest)] {
            let cells = row(s, cells);
            s.set(at, cells);
        }
        return s.give(NEXT, Value::int(0), 1);
    }
    let at = s.at(NEXT).as_int().expect("a count") as u32;
    let rest = *s.mem.get(s.row(REST)).cells;
    let cell = |s: &Step<'_, '_>, i| rest.get(s.mem, at * EACH_LEFT + i);
    let Some(into) = cell(s, 0) else {
        let database = s.mem.get(s.mem.get(r).connection).database;
        let what = [value_of(database), s.at(A), s.at(STORES), s.at(GONE)];
        asks(s.interpreter, s.mem, COMMITS, what);
        return Next::Return(Value::UNDEFINED);
    };
    let of = |s: &Step<'_, '_>, i| cell(s, i).expect("each cell of a record");
    let value = of(s, 3);
    let kept = match as_it_came(value) {
        Some(_) => value,
        None if s.stage() == 1 => {
            let keep = web(store).keep;
            return s.run(keep, [value, Value::HOLE], KEPT, 2);
        }
        None => {
            let bytes = kept::bytes(s.interpreter, s.mem, s.row(KEPT));
            s.work.charge(bytes.len() as u64 / 8);
            held(s.mem, &bytes)
        }
    };
    for cell in [of(s, 1), of(s, 2), kept] {
        Row::push(s.mem, Row::at(into), cell);
    }
    s.work.charge(4);
    s.give(NEXT, Value::int(at as i32 + 1), 1)
}

fn held(mem: &mut Mem, bytes: &[u8]) -> Value {
    let kept = Bytes::of(mem, bytes.len() as u32, None);
    Bytes::set_row(mem, kept, 0, bytes);
    Value::handle::<{ tag::STATE }, _>(kept)
}

/// The bytes of a value that came from who runs the page, which nobody made a value of yet.
pub fn as_it_came(value: Value) -> Option<Ref<Bytes>> {
    value.as_handle::<{ tag::STATE }, Bytes>()
}

fn head(store: &Store, mem: &Mem, of: Ref<ObjectStore>) -> Head {
    let units = |v| text::units(store, mem, v);
    let path = |v: Value| match key::list_of(mem, v) {
        Some(all) => Path::Many(all.into_iter().map(units).collect()),
        None if v == Value::NULL => Path::None,
        None => Path::One(units(v)),
    };
    let of = mem.get(of);
    let index = |v| {
        let of = mem.get(of_value::<Index>(v));
        OfIndex {
            number: of.number,
            name: units(of.name),
            path: path(of.path),
            is_unique: of.flags & flag::UNIQUE != 0,
            is_multi: of.flags & flag::MULTI != 0,
        }
    };
    Head {
        name: units(of.name),
        path: path(of.path),
        counts: of.flags & flag::COUNTS != 0,
        indexes: of.indexes.iter(mem).map(index).collect(),
    }
}

/// What the cells of `commits` say.
fn commit(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    database: Ref<Database>,
    [stores, gone]: [Value; 2],
) -> Commit {
    let store = interpreter.store;
    let list = |v| -> Vec<Value> { mem.get(Row::at(v)).cells.iter(mem).collect() };
    let bytes = |key| key::bytes(store, mem, key);
    let entry = |cells: &[Value]| Said {
        key: bytes(cells[0]),
        beside: list(cells[1])
            .chunks(2)
            .filter(|pair| mem.get(of_value::<Index>(pair[0])).flags & flag::GONE == 0)
            .map(|pair| (mem.get(of_value::<Index>(pair[0])).number, bytes(pair[1])))
            .collect(),
        value: {
            let of = as_it_came(cells[2]).expect("the bytes of a value");
            Bytes::row(mem, of, 0, mem.get(of).length())
        },
    };
    let one = |cells: &[Value]| {
        let of = of_value::<ObjectStore>(cells[0]);
        let (has_head, is_cleared) = (cells[1] == Value::TRUE, cells[2] == Value::TRUE);
        OfStore {
            number: mem.get(of).number,
            head: has_head.then(|| head(store, mem, of)),
            next: mem.get(of).next.to_bits(),
            is_cleared,
            gone: list(cells[3]).into_iter().map(bytes).collect(),
            entries: list(cells[4]).chunks(EACH_RECORD).map(entry).collect(),
        }
    };
    let number = |v: Value| v.as_number().expect("the number of a store") as u32;
    let of = mem.get(database);
    Commit {
        version: of.version,
        last: of.last,
        gone: list(gone).into_iter().map(number).collect(),
        stores: list(stores).chunks(EACH as usize).map(one).collect(),
    }
}

/// What this request asks for.
pub fn of_request(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Asked>) -> Option<Does> {
    let of = mem.get(r);
    if of.purpose() != Use::Databases {
        return None;
    }
    let cells = *mem.get(Row::at(of.module)).cells;
    let cell = |i| cells.get(mem, i).expect("each cell of an act");
    let number = |i| cell(i).as_number().expect("a number");
    let act = number(0) as i32;
    if act == LISTS {
        return Some(Does::Lists);
    }
    let database = of_value::<Database>(cell(1));
    let of = mem.get(database);
    let name: Units = text::units(interpreter.store, mem, of.name);
    let by = |i| mem.get(of_value::<Transaction>(cell(i)));
    Some(match act {
        COMES => Does::Comes {
            name,
            reads: cell(2) == Value::TRUE,
        },
        TELLS => Does::Tells {
            name,
            turn: of.turn,
            versions: [number(2) as u64, number(3) as u64],
        },
        WAITS => Does::Waits {
            name,
            turn: of.turn,
        },
        LEAVES => Does::Leaves {
            name,
            turn: number(2) as u32,
            holds: cell(3) == Value::TRUE,
        },
        CLOSES => Does::Closes { name },
        HEARD => Does::Heard {
            name,
            turn: number(2) as u32,
            holds: cell(3) == Value::TRUE,
        },
        LOCKS => {
            let by = by(2);
            let stores = by.scope.iter(mem).map(of_value::<ObjectStore>);
            Does::Locks {
                name,
                number: by.number,
                stores: stores.map(|of| mem.get(of).number).collect(),
                writes: !by.is(Mode::Read),
            }
        }
        COMMITS => Does::Commits {
            name,
            number: match cell(2) {
                Value::NULL => 0,
                _ if by(2).is(Mode::Upgrade) => 0,
                _ => by(2).number,
            },
            commit: commit(interpreter, mem, database, [cell(3), cell(4)]),
        },
        UNLOCKS => Does::Unlocks {
            name,
            number: by(2).number,
        },
        act => unreachable!("{act} is no act"),
    })
}

/// This came of what the request asked.
pub fn did(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Asked>, done: &Done) {
    let cells = std::mem::replace(&mut mem.edit(r).module, Value::HOLE);
    let cells = *mem.get(Row::at(cells)).cells;
    let cell = |mem: &Mem, i| cells.get(mem, i).expect("each cell of an act");
    let act = cell(mem, 0).as_int().expect("which act it is");
    if act == LISTS {
        let promise = cell(mem, 1);
        return listed(interpreter, mem, promise, done);
    }
    let database = of_value::<Database>(cell(mem, 1));
    if *done == Done::Apart && act != COMES {
        mem.edit(database).known = Known::Apart as u32;
    }
    let first = mem.get(database).queue.get(mem, 0).map(of_value::<Request>);
    let goes_on = |interpreter: &mut Interpreter<'_>, mem: &mut Mem, from, to| {
        let first = first.filter(|first| mem.get(*first).phase == from);
        if let Some(first) = first {
            mem.edit(first).phase = to;
            open::queue(interpreter, mem, database);
        }
    };
    match act {
        COMES => {
            let (turn, found) = match done {
                Done::Turn { turn, found } => (*turn, found.as_ref()),
                _ => (0, None),
            };
            if mem.get(database).known == Known::Nothing as u32
                && let Some(found) = found
            {
                takes(interpreter, mem, database, found);
            }
            let of = mem.edit(database);
            of.turn = turn;
            of.known = match turn {
                0 => Known::Apart,
                _ => Known::Is,
            } as u32;
            of.is_asked = 0;
            match first {
                Some(first) => {
                    let is_new = [phase::NEW, phase::COMES].contains(&mem.get(first).phase);
                    debug_assert!(is_new, "a request before its turn");
                    mem.edit(first).phase = phase::TURN;
                    open::queue(interpreter, mem, database);
                }
                // Who asked for it is gone.
                None if turn != 0 => leaves(interpreter, mem, database),
                None => {}
            }
        }
        TELLS | WAITS => {
            let is_alone = !matches!(done, Done::Told { is_alone: false });
            mem.edit(database).is_alone = is_alone.into();
            match act {
                TELLS => goes_on(interpreter, mem, phase::TELLS, phase::TOLD),
                _ => goes_on(interpreter, mem, phase::WAITS, phase::WAITS),
            }
        }
        LOCKS => {
            let r = of_value::<Transaction>(cell(mem, 2));
            if !mem.get(r).is_over() {
                let is_shared = is_shared(mem, database);
                mem.edit(r).lock = if is_shared { Lock::Held } else { Lock::None } as u32;
                transaction::begins(interpreter, mem, r);
            }
        }
        COMMITS if cell(mem, 2) == Value::NULL => {
            goes_on(interpreter, mem, phase::DROPS, phase::DROPPED)
        }
        COMMITS => {
            let r = of_value::<Transaction>(cell(mem, 2));
            if mem.get(r).is_over() {
                return;
            }
            let machines = web(interpreter.store);
            if *done == Done::TooMuch {
                let why = "Encountered disk full while committing transaction.";
                let name = "QuotaExceededError";
                let realm = super::realm_of(mem, r);
                return frames::within(interpreter, mem, realm, |interpreter, mem| {
                    let error = exception::object(interpreter, mem, name, why);
                    let given = [value_of(r), Value::object(error)];
                    tasks::queue(interpreter, mem, machines.abort_transaction, given);
                });
            }
            mem.edit(r).lock = Lock::Kept as u32;
            let realm = super::realm_of(mem, r);
            queue_in(
                interpreter,
                mem,
                realm,
                machines.finish_transaction,
                value_of(r),
            );
        }
        _ => {}
    }
}

/// §4.3 databases(), once it is known what there is: what the path has of its own goes before what others know of a database.
fn listed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value, done: &Done) {
    let store = interpreter.store;
    let all = super::factory(interpreter, mem);
    let all = *mem.get(all).databases;
    let mut found = Vec::new();
    let mut known = Vec::new();
    for of in all.iter(mem).map(of_value::<Database>).collect::<Vec<_>>() {
        let of = mem.get(of);
        if of.known != Known::Nothing as u32 {
            known.push(text::units(store, mem, of.name));
            found.extend((of.told != 0).then_some((of.name, of.told)));
        }
    }
    if let Done::Lists(others) = done {
        for (name, version) in others.iter().filter(|(name, _)| !known.contains(name)) {
            let name = text::of_units(mem, name);
            found.push((name, *version));
        }
    }
    let mut infos = List::default();
    for (name, version) in found {
        let above = interpreter.intrinsic(mem, Intrinsic::ObjectPrototype);
        let info = interpreter.object_of(mem, Class::Ordinary, above, &[]);
        for (key, value) in [("name", name), ("version", Value::number(version as f64))] {
            let key = Key::Name(store.name(key));
            interpreter.define_own(mem, info, key, value, PLAIN);
        }
        infos = infos.push(mem, Value::object(info));
    }
    let infos = interpreter.array(mem, infos);
    let given = [promise, infos, Value::FALSE];
    tasks::queue(interpreter, mem, Machine::Settle, given);
}

/// Another page, or the person, did this to the databases of the document whose realm runs.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, change: &Change) {
    let store = interpreter.store;
    let all = super::factory(interpreter, mem);
    let all = *mem.get(all).databases;
    let all: Vec<Ref<Database>> = all.iter(mem).map(of_value).collect();
    let named = |mem: &Mem, name: &Units| {
        let is_it = |of: &Ref<Database>| {
            is_shared(mem, *of) && text::units(store, mem, mem.get(*of).name) == *name
        };
        all.iter().copied().find(is_it)
    };
    match change {
        Change::Commits { name, commit } => {
            if let Some(of) = named(mem, name) {
                takes(interpreter, mem, of, commit);
            }
        }
        Change::Tells {
            name,
            turn,
            versions,
        } => {
            if let Some(of) = named(mem, name) {
                let [old, new] = versions.map(|of| Value::number(of as f64));
                let turn = Value::number((*turn).into());
                let what = List::default().extend(mem, [old, new, turn]);
                let what = Row::value(Row::of(mem, what));
                let hears = web(store).hears_of_version;
                tasks::queue(interpreter, mem, hears, [value_of(of), what]);
            }
        }
        Change::Ends => {
            let shared = all.iter().copied().filter(|of| is_shared(mem, *of));
            for of in Vec::from_iter(shared) {
                let closes = web(store).force_close;
                tasks::queue(interpreter, mem, closes, [value_of(of)]);
            }
        }
    }
}

/// Nothing is in the database any more.
pub fn empties(mem: &mut Mem, of: Ref<Database>) {
    let of = mem.edit(of);
    (of.version, of.told) = (0, 0);
    let stores = std::mem::take(&mut of.stores);
    for store in stores.iter(mem).collect::<Vec<_>>() {
        mem.edit(of_value::<ObjectStore>(store)).flags |= flag::GONE;
    }
}

/// The database has this from now on.
fn takes(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Database>, commit: &Commit) {
    if commit.version == 0 {
        return empties(mem, of);
    }
    let database = mem.edit(of);
    (database.version, database.told) = (commit.version, commit.version);
    database.last = database.last.max(commit.last);
    let numbered = |mem: &Mem, number| {
        let mut stores = mem.get(of).stores.iter(mem).map(of_value::<ObjectStore>);
        stores.find(|of| mem.get(*of).number == number)
    };
    for number in &commit.gone {
        if let Some(store) = numbered(mem, *number) {
            mem.edit(store).flags |= flag::GONE;
            let stores = std::mem::take(&mut mem.edit(of).stores);
            let stores = super::without(mem, stores, value_of(store));
            mem.edit(of).stores = stores;
        }
    }
    for said in &commit.stores {
        let store = match numbered(mem, said.number) {
            Some(known) => known,
            // Another renderer says so, whose word is not to be relied on: what has no name is no store.
            None if said.head.is_none() => continue,
            None => {
                let records = Records::new(mem);
                let (new, store) = mem.make::<ObjectStore>(0);
                (store.number, store.database, store.records) = (said.number, of, records);
                let stores = std::mem::take(&mut mem.edit(of).stores).push(mem, value_of(new));
                mem.edit(of).stores = stores;
                new
            }
        };
        store_takes(interpreter.store, mem, store, said);
    }
}

fn path_of(mem: &mut Mem, path: &Path) -> Value {
    match path {
        Path::None => Value::NULL,
        Path::One(units) => text::of_units(mem, units),
        Path::Many(all) => {
            let all: Vec<Value> = all.iter().map(|of| text::of_units(mem, of)).collect();
            let all = List::default().extend(mem, all);
            Row::value(Row::of(mem, all))
        }
    }
}

fn indexes_of(mem: &Mem, of: Ref<ObjectStore>) -> Vec<Ref<Index>> {
    mem.get(of).indexes.iter(mem).map(of_value).collect()
}

fn store_takes(store: &Store, mem: &mut Mem, of: Ref<ObjectStore>, said: &OfStore) {
    if let Some(head) = &said.head {
        let known = indexes_of(mem, of);
        let mut all = List::default();
        for index in &head.indexes {
            let is_it = |r: &Ref<Index>| mem.get(*r).number == index.number;
            let r = known.iter().copied().find(is_it).unwrap_or_else(|| {
                let records = Records::new(mem);
                let (new, of_index) = mem.make::<Index>(0);
                (of_index.number, of_index.store) = (index.number, of);
                of_index.records = records;
                new
            });
            let (name, path) = (text::of_units(mem, &index.name), path_of(mem, &index.path));
            let new = mem.edit(r);
            (new.name, new.path) = (name, path);
            new.flags = [
                (true, flag::FILLED),
                (index.is_unique, flag::UNIQUE),
                (index.is_multi, flag::MULTI),
            ]
            .into_iter()
            .fold(0, |all, (is, one)| if is { all | one } else { all });
            all = all.push(mem, value_of(r));
        }
        for r in known {
            if !all.iter(mem).any(|of| of == value_of(r)) {
                let of = mem.edit(r);
                of.flags = of.flags & !flag::FILLED | flag::GONE;
            }
        }
        let filled: Vec<Value> = all.iter(mem).collect();
        let filled = List::default().extend(mem, filled);
        let (name, path) = (text::of_units(mem, &head.name), path_of(mem, &head.path));
        let of = mem.edit(of);
        (of.name, of.path) = (name, path);
        of.flags = if head.counts { flag::COUNTS } else { 0 };
        (of.indexes, of.filled) = (all, filled);
    }
    mem.edit(of).next = f64::from_bits(said.next);
    if said.is_cleared {
        let new = Records::new(mem);
        mem.edit(of).records = new;
        for index in indexes_of(mem, of) {
            let new = Records::new(mem);
            mem.edit(index).records = new;
        }
    }
    let indexes: Vec<(u32, Ref<Index>)> = indexes_of(mem, of)
        .into_iter()
        .map(|r| (mem.get(r).number, r))
        .collect();
    for gone in &said.gone {
        if let Some(key) = key::read(mem, gone) {
            operations::take_out(store, mem, of, key);
        }
    }
    for entry in &said.entries {
        let Some(key) = key::read(mem, &entry.key) else {
            continue;
        };
        let mut beside = Vec::new();
        for (number, by) in &entry.beside {
            let index = indexes.iter().find(|(known, _)| known == number);
            if let (Some((_, index)), Some(by)) = (index, key::read(mem, by)) {
                beside.extend([value_of(*index), by]);
            }
        }
        let beside = List::default().extend(mem, beside);
        let beside = Row::value(Row::of(mem, beside));
        let value = held(mem, &entry.value);
        operations::take_out(store, mem, of, key);
        let entry = Entry { key, beside, value };
        operations::put_back(store, mem, of, entry);
    }
}
