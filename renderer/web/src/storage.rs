//! HTML §12.2 The API: the areas of `localStorage` and `sessionStorage`, of which each path has its own state.
//!
//! What the visit found there comes from outside, so the first read of a key asks who holds it, also of one the visit found no
//! item for: another visit may find one. What the page itself wrote, or took away, it finds without asking.

use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::window;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step, operands};
use renderer_js::map::Map;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::property::{Got, Key, Place, Property};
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
        let (of, key) = (area(call.mem, call.this_node()), call.name_of(0));
        let value = call.given(1);
        match write(call.interpreter.store, call.mem, of, key, value) {
            Ok(()) => Ok(Value::UNDEFINED),
            Err(full) => Err(exception::throw(call, QUOTA, &full)),
        }
    }),
    does("removeItem", |call| {
        let (this, key) = (call.this_node(), call.name_of(0));
        remove(call.interpreter.store, call.mem, area(call.mem, this), key);
        Ok(Value::UNDEFINED)
    }),
    does("clear", |call| {
        let of = area(call.mem, call.this_node());
        let (items, absent) = (call.mem.get(of).items, call.mem.get(of).absent);
        Map::clear(call.mem, items);
        Map::clear(call.mem, absent);
        let of = call.mem.edit(of);
        (of.size, of.is_cleared) = (0, 1);
        Ok(Value::UNDEFINED)
    }),
];

/// The members of a window.
pub const WINDOW: &[Built] = &[
    does(NAMES[0], |call| Ok(object(call, Kind::Local))),
    does(NAMES[1], |call| Ok(object(call, Kind::Session))),
];

/// Residual: a document of an opaque origin has no areas, and `localStorage` throws a SecurityError there. A window learns its
/// document's origin with the parser of URLs; until then a page of a `data:` address finds an empty area.
fn object(call: &mut Call<'_, '_>, kind: Kind) -> Value {
    let window = window::window(call.interpreter, call.mem);
    let kept = call.mem.get(window).areas[kind as usize];
    if kept.as_object().is_some() {
        return kept;
    }
    let of = of_window(call.interpreter, call.mem, kind);
    let state = Value::handle::<{ tag::STATE }, _>(of);
    let made = platform::make(call.interpreter, call.mem, Home::Storage, state);
    let made = Value::object(made);
    call.mem.edit(window).areas[kind as usize] = made;
    made
}

/// The area of the window, which has no object as long as no script asked for it.
fn of_window(interpreter: &Interpreter<'_>, mem: &mut Mem, kind: Kind) -> Ref<Area> {
    let window = window::window(interpreter, mem);
    match mem.get(window).areas[kind as usize] {
        Value::HOLE => {}
        kept => {
            let state = kept.as_object().map_or(kept, |r| platform::state(mem, r));
            return state.as_handle::<{ tag::STATE }, _>().expect("an area");
        }
    }
    let (items, absent) = (Map::new(mem), Map::new(mem));
    let (r, new) = mem.make::<Area>(0);
    (new.kind, new.items, new.absent) = (kind as u16, items, absent);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    mem.edit(window).areas[kind as usize] = state;
    r
}

/// Gives an area what the visit finds in it. Before any script runs.
pub fn fill(interpreter: &Interpreter<'_>, mem: &mut Mem, kind: Kind, items: &[(&str, &str)]) {
    let (of, store) = (of_window(interpreter, mem, kind), interpreter.store);
    for (key, value) in items {
        let (key, value) = (store.name(key), text::of_str(mem, value));
        let size = text::len(store, mem, value) + text::len(store, mem, Value::name(key.0));
        mem.edit(of).size += size;
        let to = mem.get(of).items;
        Map::add(store, mem, to, Value::name(key.0), value, Value::int(1));
    }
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

/// HTML §12.2.1 "setItem()", or why the item does not fit.
///
/// Residual: the event `storage`, which other documents of the origin get, comes with messages between documents.
/// Residual: QuotaExceededError is an interface of its own since 2025, with `quota` and `requested`; here it is a DOMException of
/// that name, until the tables of interfaces have it.
fn write(
    store: &Store,
    mem: &mut Mem,
    of: Ref<Area>,
    key: Name,
    value: Value,
) -> Result<(), String> {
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
        let key = store.text(key);
        return Err(format!("Setting the value of '{key}' exceeded the quota."));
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
    Ok(())
}

/// Whether there was an item. The path knows from here on that there is none.
fn remove(store: &Store, mem: &mut Mem, of: Ref<Area>, key: Name) -> bool {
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

pub fn names(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Option<Ref<Map>> {
    let home = platform::interface_of(interpreter.store, mem, r);
    (home == Some(Home::Storage)).then(|| mem.get(area(mem, r)).items)
}

pub fn deletes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
    let Some(name) = visible(interpreter, mem, r, key) else {
        return false;
    };
    let of = area(mem, r);
    remove(interpreter.store, mem, of, name)
}

/// The function that reads the property: none where the path knows its item, or that there is none.
pub fn reads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    let name = visible(interpreter, mem, r, key)?;
    let of = area(mem, r);
    if known(interpreter.store, mem, of, name).is_some() {
        return None;
    }
    Some(named(
        interpreter,
        mem,
        r,
        name,
        web(interpreter.store).reads_named,
    ))
}

pub fn writes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    key: Key,
) -> Option<Value> {
    let name = visible(interpreter, mem, r, key)?;
    Some(named(
        interpreter,
        mem,
        r,
        name,
        web(interpreter.store).writes_named,
    ))
}

/// A function that is made with the object and the name.
fn named(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: Name,
    number: u32,
) -> Value {
    let with = List::default().extend(mem, [Value::object(r), Value::name(name.0)]);
    let with = Row::value(Row::of(mem, with));
    Value::object(interpreter.native(mem, number, with))
}

/// The functions of `reads` and `writes`: each hands its object, its name and the value it was given to a machine.
pub fn read_named(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let [r, name] = made_with(call);
    let machine = web(call.interpreter.store).read_named;
    Err(Stop::Run(machine, operands([r, name])))
}

pub fn write_named(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let [r, name] = made_with(call);
    let machine = web(call.interpreter.store).write_named;
    Err(Stop::Run(machine, operands([r, name, call.argument(0)])))
}

fn made_with(call: &Call<'_, '_>) -> [Value; 2] {
    let cells = call.mem.get(Row::at(call.with)).cells;
    [0, 1].map(|i| cells.get(call.mem, i).expect("made with both"))
}

pub fn reads_name(s: &mut Step<'_, '_>) -> Next {
    let (of, name) = (area(s.mem, s.object(A)), s.at(B));
    read(s, of, name, Value::UNDEFINED)
}

/// Web IDL §3.9.10 "invoke the named property setter".
pub fn writes_name(s: &mut Step<'_, '_>) -> Next {
    let name = Name(s.at(B).as_name().expect("a name"));
    let store = s.interpreter.store;
    let says = |why: &str| {
        let name = store.text(name);
        format!("Failed to set a named property '{name}' on 'Storage': {why}")
    };
    if s.stage() == 0 {
        if s.at(C).as_symbol().is_some() {
            return s.type_error(&says("Cannot convert a Symbol value to a string"));
        }
        return s.text_of(C, 1);
    }
    let (of, value) = (area(s.mem, s.object(A)), s.at(C));
    match write(store, s.mem, of, name, value) {
        Ok(()) => Next::Return(Value::UNDEFINED),
        Err(full) => {
            let error = exception::object(s.interpreter, s.mem, QUOTA, &says(&full));
            Next::Throw(Value::object(error))
        }
    }
}
