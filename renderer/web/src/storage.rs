//! HTML §12.2 The API: the areas of `localStorage` and `sessionStorage`, of which each path has its own state.
//!
//! What the visit found there comes from outside, so the first read of a key asks who holds it, also of one the visit found no
//! item for: another visit may find one. What the page itself wrote, or took away, it finds without asking.

use crate::event;
use crate::exception;
use crate::frames;
use crate::given::{Given, GivenText};
use crate::member::{Built, does, steps, web};
use crate::named;
use crate::platform;
use crate::root::{self, Root};
use crate::tasks;
use crate::visit::{self, Happened};
use crate::window;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::Names;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::property::{Got, Key, Place, Property};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{Name, PLAIN, Store};
use renderer_js::text;

record! {
    pub struct Area = 53 {
        /// The number of a `Kind`.
        kind: u16,
        /// The units of all keys and values.
        size: u32,
        /// The items: each has 1 beside it until the path has read it, for one that came from outside.
        items: Ref<Map>,
        /// What the path knows of keys without an item, by their names: null, or the unknown it read.
        absent: Ref<Map>,
        /// 1 once the page took away all that came from outside.
        is_cleared: u32,
        gap: u32,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Kind {
    Local = 0,
    Session = 1,
}

impl Area {
    fn kind(&self) -> Kind {
        [Kind::Local, Kind::Session][usize::from(self.kind)]
    }
}

const QUOTA: &str = "QuotaExceededError";
const NAMES: [&str; 2] = ["localStorage", "sessionStorage"];

/// The units an area holds, keys and values together: Chrome's `kPerStorageAreaQuota`, 10 MiB of two bytes a unit
/// (components/services/storage/public/cpp/constants.h), as Chrome 159 has it.
const MOST: u32 = 5 << 20;

pub const MEMBERS: &[Built] = &[
    does("length", |call| {
        let of = area(call.mem, call.this_node());
        let count = call.mem.get(call.mem.get(of).items).count();
        Ok(Value::number(count.into()))
    }),
    does("key", |call| {
        let of = area(call.mem, call.this_node());
        let index = call.number(0) as u32;
        let items = call.mem.get(of).items;
        Map::compact(call.interpreter.store, call.mem, items);
        let is_one = index < call.mem.get(items).count();
        let entry = is_one.then(|| Map::entry(call.mem, items, index)).flatten();
        Ok(entry.map_or(Value::NULL, |entry| entry.key))
    }),
    steps("getItem", 1, |s| {
        let (of, key) = (area(s.mem, s.this_node()), s.given(0));
        read(s, of, key, Value::NULL)
    }),
    does("setItem", |call| {
        let (of, key) = (call.this_node(), call.name_of(0));
        let value = call.given(1);
        match write(call.interpreter, call.mem, of, key, value) {
            Ok(()) => Ok(Value::UNDEFINED),
            Err(full) => Err(exception::throw(call, QUOTA, &full)),
        }
    }),
    does("removeItem", |call| {
        let (this, key) = (call.this_node(), call.name_of(0));
        remove(call.interpreter, call.mem, this, key);
        Ok(Value::UNDEFINED)
    }),
    does("clear", |call| {
        let this = call.this_node();
        let of = area(call.mem, this);
        let (kind, items) = (call.mem.get(of).kind(), call.mem.get(of).items);
        let had_some = call.mem.get(items).count() > 0;
        empty(call.mem, of);
        let changed = had_some.then_some([Value::NULL; 3]);
        tells(
            call.interpreter,
            call.mem,
            (this, kind),
            (None, None),
            changed,
        );
        Ok(Value::UNDEFINED)
    }),
];

/// The members of a window.
pub const WINDOW: &[Built] = &[
    does(NAMES[0], |call| kept(call, Kind::Local)),
    does(NAMES[1], |call| kept(call, Kind::Session)),
];

fn kept(call: &mut Call<'_, '_>, kind: Kind) -> Result<Value, Stop> {
    match root::refuses(call.interpreter, call.mem, "Storage is") {
        Some(why) => Err(exception::throw(call, "SecurityError", &why)),
        None => Ok(object(call.interpreter, call.mem, kind)),
    }
}

fn object(interpreter: &mut Interpreter<'_>, mem: &mut Mem, kind: Kind) -> Value {
    let window = window::window(interpreter, mem);
    let kept = mem.get(window).storages[kind as usize];
    if kept.as_object().is_some() {
        return kept;
    }
    let of = of_window(interpreter, mem, kind);
    let state = Value::handle::<{ tag::STATE }, _>(of);
    let made = platform::make(interpreter, mem, Home::Storage, state);
    let made = Value::object(made);
    mem.edit(window).storages[kind as usize] = made;
    made
}

/// The area that the window whose realm runs has with others, once one was made.
fn known_of_window(interpreter: &Interpreter<'_>, mem: &Mem, kind: Kind) -> Option<Ref<Area>> {
    let root = root::own(interpreter, mem);
    match kind {
        Kind::Local => mem.get(mem.get(root).partition).local.some(),
        Kind::Session => session_of(mem, root),
    }
}

/// The `sessionStorage` that the documents of a tree have, whose tab may have other trees that have it too.
fn session_of(mem: &Mem, root: Ref<Root>) -> Option<Ref<Area>> {
    let of = mem.get(root);
    let tab = frames::value(frames::outermost_of(mem, of.frame));
    let all = *mem.get(of.partition).sessions;
    let mut places = (0..all.len()).step_by(2);
    let at = places.find(|at| all.get(mem, *at) == Some(tab))?;
    let area = all.get(mem, at + 1)?.as_handle::<{ tag::STATE }, _>();
    Some(area.expect("the area of a tab"))
}

fn of_window(interpreter: &Interpreter<'_>, mem: &mut Mem, kind: Kind) -> Ref<Area> {
    if let Some(known) = known_of_window(interpreter, mem, kind) {
        return known;
    }
    let (items, absent) = (Map::new(mem), Map::new(mem));
    let (r, new) = mem.make::<Area>(0);
    (new.kind, new.items, new.absent) = (kind as u16, items, absent);
    let root = root::own(interpreter, mem);
    let of = mem.get(root).partition;
    match kind {
        Kind::Local => mem.edit(of).local = r,
        Kind::Session => {
            let tab = frames::value(frames::outermost_of(mem, mem.get(root).frame));
            let all = std::mem::take(&mut mem.edit(of).sessions);
            let all = all.extend(mem, [tab, Value::handle::<{ tag::STATE }, _>(r)]);
            mem.edit(of).sessions = all;
        }
    }
    r
}

/// §12.2.2 the `sessionStorage` of a new tab, which the window whose realm runs is in, is a copy of that of the opener's.
pub fn copies(interpreter: &Interpreter<'_>, mem: &mut Mem, opener: Ref<Root>) {
    if mem.get(opener).partition != root::partition(interpreter, mem) {
        return;
    }
    let Some(from) = session_of(mem, opener) else {
        return;
    };
    let to = of_window(interpreter, mem, Kind::Session);
    let Area {
        size, is_cleared, ..
    } = *mem.get(from);
    let of = mem.edit(to);
    (of.size, of.is_cleared) = (size, is_cleared);
    let maps = |mem: &Mem, of: Ref<Area>| [mem.get(of).items, mem.get(of).absent];
    let store = interpreter.store;
    for (from, to) in maps(mem, from).into_iter().zip(maps(mem, to)) {
        let all = (0..mem.get(from).end()).filter_map(|i| Map::entry(mem, from, i));
        for entry in Vec::from_iter(all) {
            Map::add(store, mem, to, entry.key, entry.value, entry.beside);
        }
    }
}

/// Gives an area what the visit finds in it, before any script of its document runs. What the documents have of it that are there is what they
/// wrote by now.
pub fn fill(interpreter: &Interpreter<'_>, mem: &mut Mem, kind: Kind, items: &[(&str, &str)]) {
    if known_of_window(interpreter, mem, kind).is_some() {
        return;
    }
    let (of, store) = (of_window(interpreter, mem, kind), interpreter.store);
    for (key, value) in items {
        let (key, value) = (store.name(key), text::of_str(mem, value));
        let size = text::len(store, mem, value) + text::len(store, mem, Value::name(key.0));
        mem.edit(of).size += size;
        let to = mem.get(of).items;
        Map::add(store, mem, to, Value::name(key.0), value, Value::int(1));
    }
}

/// HTML §12.2.1 "broadcast" as the other documents see it: the item is what another wrote, and the event `storage` says so. `by`:
/// whose address the event has, or none where nobody is told.
///
/// Residual. Not covered: an item that a document here wrote while the news of another's was on its way, which the store has last. The next diff
/// builds: how many of the page's own writes the news has in it, as `Changed::Cookies` says it. Absence shows as: two tabs that write one key at
/// once and find each the other's value from then on.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    kind: Kind,
    [key, value, by]: [Option<&str>; 3],
) {
    let (of, store) = (of_window(interpreter, mem, kind), interpreter.store);
    let name = key.map(|key| store.name(key));
    let old = name.and_then(|name| example_of(store, mem, of, name));
    let new = value.map(|value| text::of_str(mem, value));
    match (name, new) {
        (None, _) => empty(mem, of),
        (Some(name), None) => {
            take(store, mem, of, name);
        }
        (Some(name), Some(new)) => {
            put(store, mem, of, name, new);
        }
    }
    if let Some(by) = by {
        let name = name.map_or(Value::NULL, |name| Value::name(name.0));
        let changed = [name, old.unwrap_or(Value::NULL), new.unwrap_or(Value::NULL)];
        let by = text::of_str(mem, by);
        hears(interpreter, mem, kind, changed, by);
        for realm in sharing(interpreter, mem, kind) {
            frames::within(interpreter, mem, realm, |interpreter, mem| {
                hears(interpreter, mem, kind, changed, by);
            });
        }
    }
}

/// Who runs the page and the documents that have the area hear of an item, and what of it `changed`: from the document that the object is
/// of, whichever writes to it.
fn tells(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (r, kind): (Ref<Object>, Kind),
    (key, value): (Option<Name>, Option<Value>),
    changed: Option<[Value; 3]>,
) {
    let is_its = |realm: &Ref<Realm>| {
        let window = mem.get(window::of_realm(mem, *realm));
        window.storages[kind as usize] == Value::object(r)
    };
    let own = match is_its(&interpreter.realm) {
        true => None,
        false => sharing(interpreter, mem, kind).into_iter().find(is_its),
    };
    // One whose document is gone writes as who has it.
    let own = own.unwrap_or(interpreter.realm);
    frames::within(interpreter, mem, own, |interpreter, mem| {
        note(interpreter, mem, kind, key, value);
        if let Some(changed) = changed {
            broadcast(interpreter, mem, kind, changed);
        }
    });
}

/// The windows here but for the one that runs that have its area.
fn sharing(interpreter: &Interpreter<'_>, mem: &Mem, kind: Kind) -> Vec<Ref<Realm>> {
    let of = |root: Ref<Root>| {
        let of = mem.get(root);
        let tab = (kind == Kind::Session).then(|| frames::outermost_of(mem, of.frame));
        (of.partition, tab)
    };
    let own = of(root::own(interpreter, mem));
    let of = |realm| of(mem.get(window::of_realm(mem, realm)).root);
    let mut all = frames::roots(interpreter, mem);
    all.extend(frames::all(interpreter, mem));
    all.retain(|frame| frames::is_alive(mem, *frame));
    let all = all.into_iter().filter_map(|of| frames::realm_here(mem, of));
    all.filter(|realm| *realm != interpreter.realm && of(*realm) == own)
        .collect()
}

/// §12.2.1 "broadcast" to the documents here that have the area too: the item of the key had the first value and has the second, or all are
/// gone where the key is null.
fn broadcast(interpreter: &mut Interpreter<'_>, mem: &mut Mem, kind: Kind, changed: [Value; 3]) {
    let others = sharing(interpreter, mem, kind);
    let by = window::visited_value(interpreter, mem, "location.href");
    for realm in others {
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            hears(interpreter, mem, kind, changed, by);
        });
    }
}

/// The document whose realm runs hears of a change by the one at this address.
fn hears(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    kind: Kind,
    [key, old, new]: [Value; 3],
    by: Value,
) {
    let store = interpreter.store;
    let area = object(interpreter, mem, kind);
    let given = [
        ("key", key),
        ("oldValue", old),
        ("newValue", new),
        ("url", by),
        ("storageArea", area),
    ];
    let home = Home::StorageEvent;
    let event = event::create(interpreter, mem, home, "storage", 0, &given);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [Value::object(event), Value::object(global), outside];
    tasks::queue(interpreter, mem, web(store).dispatch, given);
}

fn area(mem: &Mem, r: Ref<Object>) -> Ref<Area> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a Storage has its area")
}

/// What the path knows of the key: its item's value, or what stands for no item. None where it has to ask.
fn known(store: &Store, mem: &Mem, of: Ref<Area>, key: Name) -> Option<Value> {
    let (area, key) = (mem.get(of), Value::name(key.0));
    match Map::get(store, mem, area.items, key) {
        Some(entry) => (entry.beside == Value::int(0)).then_some(entry.value),
        None => match Map::get(store, mem, area.absent, key) {
            Some(entry) => Some(entry.value),
            None => (area.is_cleared != 0).then_some(Value::NULL),
        },
    }
}

/// Reads an item, the first time by asking for it. `otherwise` stands for no item: null for `getItem`, and undefined for a
/// property.
///
/// Residual: a read of a missing key as a property and one by `getItem` are two sources, since the one gives undefined and the
/// other null. The solver joins them once a source may hold nothing; until then a path may find a key by one and not by the other.
fn read(s: &mut Step<'_, '_>, of: Ref<Area>, key: Value, otherwise: Value) -> Next {
    let store = s.interpreter.store;
    let name = match key.as_name() {
        Some(name) => Name(name),
        None => store.intern(text::whole(store, s.mem, key)),
    };
    let (items, key) = (s.mem.get(of).items, Value::name(name.0));
    if s.stage() == 0 {
        if let Some(v) = known(store, s.mem, of, name) {
            return Next::Return(if v == Value::NULL { otherwise } else { v });
        }
        let example = Map::get(store, s.mem, items, key).map_or(otherwise, |entry| entry.value);
        let area = NAMES[usize::from(s.mem.get(of).kind)];
        let source = store.name(&format!("{area}.{}", store.text(name)));
        return s.run(
            Machine::ReadSource,
            [Value::name(source.0), example],
            OWN,
            1,
        );
    }
    let v = s.at(OWN);
    match Map::find(store, s.mem, items, key) {
        Some(position) => Map::set(s.mem, items, position, v, Value::int(0)),
        None if otherwise == Value::NULL => {
            let absent = s.mem.get(of).absent;
            Map::add(store, s.mem, absent, key, v, Value::HOLE);
        }
        None => {}
    }
    Next::Return(v)
}

/// Takes all items away.
fn empty(mem: &mut Mem, of: Ref<Area>) {
    let (items, absent) = (mem.get(of).items, mem.get(of).absent);
    Map::clear(mem, items);
    Map::clear(mem, absent);
    let of = mem.edit(of);
    (of.size, of.is_cleared) = (0, 1);
}

/// HTML §12.2.1 "setItem()", or why the item does not fit.
///
/// Residual: QuotaExceededError is an interface of its own since 2025, with `quota` and `requested`; here it is a DOMException of
/// that name, until the tables of interfaces have it.
fn write(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Name,
    value: Value,
) -> Result<(), String> {
    let of = area(mem, r);
    let old = example_of(interpreter.store, mem, of, key);
    if !put(interpreter.store, mem, of, key, value) {
        let key = interpreter.store.text(key);
        return Err(format!("Setting the value of '{key}' exceeded the quota."));
    }
    let kind = mem.get(of).kind();
    let units = |v| text::whole(interpreter.store, mem, v);
    let new = renderer_js::unknown::example(mem, value).filter(|v| text::is_text(*v));
    let is_other = old.map(units) != new.map(units);
    let old = old.unwrap_or(Value::NULL);
    let changed = is_other.then_some([Value::name(key.0), old, value]);
    let item = (Some(key), Some(value));
    tells(interpreter, mem, (r, kind), item, changed);
    Ok(())
}

/// The text of an item, or of what it is an example of.
fn example_of(store: &Store, mem: &Mem, of: Ref<Area>, key: Name) -> Option<Value> {
    let entry = Map::get(store, mem, mem.get(of).items, Value::name(key.0))?;
    renderer_js::unknown::example(mem, entry.value).filter(|v| text::is_text(*v))
}

/// Gives the item a value, unless the area would be over its quota.
fn put(store: &Store, mem: &mut Mem, of: Ref<Area>, key: Name, value: Value) -> bool {
    let named = Value::name(key.0);
    let area = mem.get(of);
    let (items, absent) = (area.items, area.absent);
    let units = |mem: &Mem, v| match renderer_js::unknown::example(mem, v) {
        Some(v) if text::is_text(v) => text::len(store, mem, v),
        _ => 0,
    };
    let old = Map::find(store, mem, items, named);
    let was = old.and_then(|position| Map::entry(mem, items, position));
    let was = was.map_or(0, |entry| units(mem, named) + units(mem, entry.value));
    let size =
        u64::from(area.size - was) + u64::from(units(mem, named)) + u64::from(units(mem, value));
    if size > MOST.into() {
        return false;
    }
    mem.edit(of).size = size as u32;
    match old {
        Some(position) => Map::set(mem, items, position, value, Value::int(0)),
        None => {
            Map::add(store, mem, items, named, value, Value::int(0));
            if let Some(position) = Map::find(store, mem, absent, named) {
                Map::remove(store, mem, absent, position);
            }
        }
    }
    true
}

/// Notes a change of an area for who keeps it.
fn note(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    kind: Kind,
    key: Option<Name>,
    value: Option<Value>,
) {
    let store = interpreter.store;
    visit::happened(interpreter, mem, || Happened::Stored {
        kind,
        key: key.map(|key| store.text(key).to_string()),
        value: value.map(|v| {
            let v = renderer_js::unknown::example(mem, v).filter(|v| text::is_text(*v));
            v.map_or(String::new(), |v| text::whole(store, mem, v).to_string())
        }),
    });
}

/// Whether there was an item. The path knows from here on that there is none.
fn remove(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, key: Name) -> bool {
    let of = area(mem, r);
    let old = example_of(interpreter.store, mem, of, key);
    let was_there = take(interpreter.store, mem, of, key);
    if was_there {
        let kind = mem.get(of).kind();
        let changed = [Value::name(key.0), old.unwrap_or(Value::NULL), Value::NULL];
        let item = (Some(key), None);
        tells(interpreter, mem, (r, kind), item, Some(changed));
    }
    was_there
}

fn take(store: &Store, mem: &mut Mem, of: Ref<Area>, key: Name) -> bool {
    let (items, absent, key) = (mem.get(of).items, mem.get(of).absent, Value::name(key.0));
    let found = Map::find(store, mem, items, key);
    if let Some(position) = found {
        let value = Map::entry(mem, items, position).expect("just found").value;
        let value = renderer_js::unknown::example(mem, value).filter(|v| text::is_text(*v));
        let units = value.map_or(0, |v| text::len(store, mem, v)) + text::len(store, mem, key);
        mem.edit(of).size -= units;
        Map::remove(store, mem, items, position);
    }
    match Map::find(store, mem, absent, key) {
        Some(position) => Map::set(mem, absent, position, Value::NULL, Value::HOLE),
        None => {
            Map::add(store, mem, absent, key, Value::NULL, Value::HOLE);
        }
    }
    found.is_some()
}

/// The name that a key has among the properties of an area's object, where no ordinary property hides it: Web IDL §3.9.7
/// "named property visibility algorithm".
fn visible(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Name> {
    if platform::interface_of(interpreter.store, mem, r) != Some(Home::Storage) {
        return None;
    }
    let name = match key {
        Key::Index(index) => return Some(interpreter.store.name(&index.to_string())),
        Key::Open(_) => return None,
        Key::Name(name) if name.is_symbol() => return None,
        Key::Name(name) => name,
    };
    if interpreter.own_name(mem, r, name).is_some() {
        return None;
    }
    let above = mem.get(r).prototype.some();
    let is_hidden =
        above.is_some_and(|above| !matches!(interpreter.get(mem, above, key), Got::Absent));
    (!is_hidden).then_some(name)
}

/// [[GetOwnProperty]] of an area's object.
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Property> {
    let name = visible(interpreter, mem, r, key)?;
    let items = mem.get(area(mem, r)).items;
    let entry = Map::get(interpreter.store, mem, items, Value::name(name.0))?;
    Some(Property {
        value: entry.value,
        attributes: PLAIN,
        place: Place::Computed,
    })
}

pub fn names(mem: &Mem, r: Ref<Object>) -> Names {
    Names::Of(mem.get(area(mem, r)).items)
}

pub fn deletes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
    let Some(name) = visible(interpreter, mem, r, key) else {
        return false;
    };
    remove(interpreter, mem, r, name)
}

/// The function that reads the property: none where the path knows its item, or that there is none, as a visit does from the first.
///
/// Residual: `in` finds a property wherever there is such a function, so a path for the solver finds each key that it has not read.
/// The diff that has `in` read the item and compare it asks for one there too.
pub fn reads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    let name = visible(interpreter, mem, r, key)?;
    let of = area(mem, r);
    let store = interpreter.store;
    if known(store, mem, of, name).is_some() {
        return None;
    }
    let items = mem.get(of).items;
    let has_none = Map::get(store, mem, items, Value::name(name.0)).is_none();
    if has_none && mem.get(interpreter.path).is_plain != 0 {
        return None;
    }
    let reads = web(interpreter.store).reads_named;
    Some(named::function(interpreter, mem, r, name, reads))
}

pub fn writes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    let name = visible(interpreter, mem, r, key)?;
    let writes = web(interpreter.store).writes_named;
    Some(named::function(interpreter, mem, r, name, writes))
}

/// The machine of `reads`.
pub fn reads_name(s: &mut Step<'_, '_>) -> Next {
    let (of, name) = (area(s.mem, s.object(A)), s.at(B));
    read(s, of, name, Value::UNDEFINED)
}

/// Sets the item of the name to a text, or gives why not.
pub fn set(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: Name,
    value: Value,
) -> Result<(), (&'static str, String)> {
    let full = |why| (QUOTA, why);
    write(interpreter, mem, r, name, value).map_err(full)
}
