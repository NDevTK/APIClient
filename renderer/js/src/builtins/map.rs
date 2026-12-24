//! ECMAScript §24 Keyed Collections. A collection's own cell holds its `Map`, whose entries count on in the order they were
//! added, so that an iterator finds its place whatever was deleted meanwhile.

use crate::assumed::Assumed;
use crate::builtins::{Call, Constant, ConstantOf, Native, Stop, iterator, now, steps, tag};
use crate::interpret::Interpreter;
use crate::iterate::next_entry;
use crate::machine::native::{A, B, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{self, Machine, Next, Step};
use crate::map::{self, Entry, Map};
use crate::need;
use crate::object::{Class, Object, ObjectValue, tag::STATE};
use crate::operate;
use crate::property::Key;
use crate::realm::Intrinsic::*;
use crate::store::{HIDDEN, Name};
use crate::text;
use renderer_content::store::{Symbol, SymbolSort};
use renderer_heap::{List, Mem, Ref, Value};

pub const NATIVES: &[Native] = &[
    steps(Global, "Map", 0, 3, |s| construct(s, Class::Map))
        .constructor(MapConstructor, MapPrototype),
    steps(MapConstructor, "groupBy", 2, 2, group_by),
    now(MapConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    now(MapPrototype, "get", 1, |call| {
        let found = find(call, Class::Map, "Map.prototype.get")?;
        Ok(found.map_or(Value::UNDEFINED, |entry| entry.value))
    }),
    now(MapPrototype, "set", 2, |call| {
        let value = call.argument(1);
        add(call, Class::Map, "Map.prototype.set", value)
    }),
    now(MapPrototype, "getOrInsert", 2, |call| {
        get_or_insert(call, Class::Map)
    }),
    steps(MapPrototype, "getOrInsertComputed", 2, 1, |s| {
        get_or_insert_computed(s, Class::Map)
    }),
    now(MapPrototype, "has", 1, |call| {
        Ok(Value::boolean(
            find(call, Class::Map, "Map.prototype.has")?.is_some(),
        ))
    }),
    now(MapPrototype, "delete", 1, |call| {
        remove(call, Class::Map, "Map.prototype.delete")
    }),
    now(MapPrototype, "clear", 0, |call| {
        clear(call, Class::Map, "Map.prototype.clear")
    }),
    now(MapPrototype, "entries", 0, |call| {
        iterate(call, Class::Map, "Map.prototype.entries", iterator::ENTRIES)
    })
    .is(MapEntries),
    steps(MapPrototype, "forEach", 1, 3, |s| each(s, Class::Map)),
    now(MapPrototype, "keys", 0, |call| {
        iterate(call, Class::Map, "Map.prototype.keys", iterator::KEYS)
    }),
    now(MapPrototype, "size", 0, |call| {
        size(call, Class::Map, "get Map.prototype.size")
    })
    .getter(),
    now(MapPrototype, "values", 0, |call| {
        iterate(call, Class::Map, "Map.prototype.values", iterator::VALUES)
    }),
    now(MapIteratorPrototype, "next", 0, |call| {
        next(call, Class::Map)
    })
    .is(MapIteratorNext),
    steps(Global, "Set", 0, 3, |s| construct(s, Class::Set))
        .constructor(SetConstructor, SetPrototype),
    now(SetConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    now(SetPrototype, "has", 1, |call| {
        Ok(Value::boolean(
            find(call, Class::Set, "Set.prototype.has")?.is_some(),
        ))
    }),
    now(SetPrototype, "add", 1, |call| {
        let value = call.argument(0);
        add(call, Class::Set, "Set.prototype.add", value)
    }),
    now(SetPrototype, "delete", 1, |call| {
        remove(call, Class::Set, "Set.prototype.delete")
    }),
    now(SetPrototype, "clear", 0, |call| {
        clear(call, Class::Set, "Set.prototype.clear")
    }),
    now(SetPrototype, "entries", 0, |call| {
        iterate(call, Class::Set, "Set.prototype.entries", iterator::ENTRIES)
    }),
    steps(SetPrototype, "forEach", 1, 3, |s| each(s, Class::Set)),
    now(SetPrototype, "size", 0, |call| {
        size(call, Class::Set, "get Set.prototype.size")
    })
    .getter(),
    now(SetPrototype, "values", 0, |call| {
        iterate(call, Class::Set, "Set.prototype.values", iterator::VALUES)
    })
    .is(SetValues),
    now(SetIteratorPrototype, "next", 0, |call| {
        next(call, Class::Set)
    })
    .is(SetIteratorNext),
    steps(Global, "WeakMap", 0, 3, |s| construct(s, Class::WeakMap))
        .constructor(WeakMapConstructor, WeakMapPrototype),
    now(WeakMapPrototype, "delete", 1, |call| {
        remove(call, Class::WeakMap, "WeakMap.prototype.delete")
    }),
    now(WeakMapPrototype, "get", 1, |call| {
        let found = find(call, Class::WeakMap, "WeakMap.prototype.get")?;
        Ok(found.map_or(Value::UNDEFINED, |entry| entry.value))
    }),
    now(WeakMapPrototype, "set", 2, |call| {
        let value = call.argument(1);
        add(call, Class::WeakMap, "WeakMap.prototype.set", value)
    }),
    now(WeakMapPrototype, "getOrInsert", 2, |call| {
        get_or_insert(call, Class::WeakMap)
    }),
    steps(WeakMapPrototype, "getOrInsertComputed", 2, 1, |s| {
        get_or_insert_computed(s, Class::WeakMap)
    }),
    now(WeakMapPrototype, "has", 1, |call| {
        Ok(Value::boolean(
            find(call, Class::WeakMap, "WeakMap.prototype.has")?.is_some(),
        ))
    }),
    steps(Global, "WeakSet", 0, 3, |s| construct(s, Class::WeakSet))
        .constructor(WeakSetConstructor, WeakSetPrototype),
    now(WeakSetPrototype, "delete", 1, |call| {
        remove(call, Class::WeakSet, "WeakSet.prototype.delete")
    }),
    now(WeakSetPrototype, "has", 1, |call| {
        Ok(Value::boolean(
            find(call, Class::WeakSet, "WeakSet.prototype.has")?.is_some(),
        ))
    }),
    now(WeakSetPrototype, "add", 1, |call| {
        let value = call.argument(0);
        add(call, Class::WeakSet, "WeakSet.prototype.add", value)
    }),
    // §26.1.1.1 WeakRef ( target ).
    now(Global, "WeakRef", 1, |call| {
        if !call.constructs() {
            return Err(call.type_error("Constructor WeakRef requires 'new'"));
        }
        let target = call.known(call.argument(0))?;
        if !holds_weakly(call.interpreter, target) {
            return Err(call.type_error("WeakRef: target must be an object"));
        }
        let above = call.prototype(WeakRefPrototype)?;
        Ok(call.make(Class::WeakRef, above, &[target]))
    })
    .constructor(WeakRefConstructor, WeakRefPrototype),
    now(WeakRefPrototype, "deref", 0, |call| {
        let r = call.this_of(Class::WeakRef, "WeakRef.prototype.deref")?;
        Ok(call.mem.get(r).own_cell(0))
    }),
    // §26.2.1.1 FinalizationRegistry ( cleanupCallback ). Whether and when a registry's function is called is the host's to
    // say, and here nothing is ever said to be collected.
    now(Global, "FinalizationRegistry", 1, |call| {
        if !call.constructs() {
            return Err(call.type_error("Constructor FinalizationRegistry requires 'new'"));
        }
        let callback = call.known(call.argument(0))?;
        if !operate::is_callable(call.mem, callback) {
            return Err(call.type_error("FinalizationRegistry: cleanup must be callable"));
        }
        let above = call.prototype(FinalizationRegistryPrototype)?;
        let map = Value::handle::<STATE, _>(Map::new(call.mem));
        Ok(call.make(Class::FinalizationRegistry, above, &[callback, map]))
    })
    .constructor(
        FinalizationRegistryConstructor,
        FinalizationRegistryPrototype,
    ),
    now(FinalizationRegistryPrototype, "register", 2, |call| {
        call.this_of(
            Class::FinalizationRegistry,
            "FinalizationRegistry.prototype.register",
        )?;
        let (target, held, token) = (call.argument(0), call.argument(1), call.argument(2));
        if !holds_weakly(call.interpreter, target) {
            return Err(call.type_error("FinalizationRegistry.prototype.register: invalid target"));
        }
        if operate::same_value(call.interpreter.store, call.mem, target, held) {
            return Err(call.type_error(
                "FinalizationRegistry.prototype.register: target and holdings must not be same",
            ));
        }
        if token != Value::UNDEFINED && !holds_weakly(call.interpreter, token) {
            return Err(call.type_error("Invalid unregisterToken"));
        }
        if token != Value::UNDEFINED {
            let map = registry(call);
            if Map::find(call.interpreter.store, call.mem, map, token).is_none() {
                Map::add(
                    call.interpreter.store,
                    call.mem,
                    map,
                    token,
                    target,
                    Value::HOLE,
                );
            }
        }
        Ok(Value::UNDEFINED)
    }),
    now(FinalizationRegistryPrototype, "unregister", 1, |call| {
        call.this_of(
            Class::FinalizationRegistry,
            "FinalizationRegistry.prototype.unregister",
        )?;
        let token = call.argument(0);
        if !holds_weakly(call.interpreter, token) {
            return Err(call.type_error("Invalid unregisterToken"));
        }
        let map = registry(call);
        let found = Map::find(call.interpreter.store, call.mem, map, token);
        if let Some(position) = found {
            Map::remove(call.interpreter.store, call.mem, map, position);
        }
        Ok(Value::boolean(found.is_some()))
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (
        MapPrototype,
        "@@iterator",
        Constant::Same(MapPrototype, "entries"),
        HIDDEN,
    ),
    (
        SetPrototype,
        "keys",
        Constant::Same(SetPrototype, "values"),
        HIDDEN,
    ),
    (
        SetPrototype,
        "@@iterator",
        Constant::Same(SetPrototype, "values"),
        HIDDEN,
    ),
    tag(MapPrototype, "Map"),
    tag(SetPrototype, "Set"),
    tag(WeakMapPrototype, "WeakMap"),
    tag(WeakSetPrototype, "WeakSet"),
    tag(WeakRefPrototype, "WeakRef"),
    tag(FinalizationRegistryPrototype, "FinalizationRegistry"),
];

/// The table of a collection.
///
/// Residual: a weak collection holds its keys, so what only it names is never reclaimed. The diff that lets the trace pass
/// over a weak entry whose key nothing else reaches frees them; until then a page that puts every object it makes into a
/// WeakMap keeps them all.
pub fn table(mem: &Mem, r: Ref<Object>) -> Ref<Map> {
    let own = mem.get(r).own_cell(0).as_handle::<STATE, Map>();
    own.expect("a collection names its table")
}

fn registry(call: &Call<'_, '_>) -> Ref<Map> {
    let r = call.this.as_object().expect("a registry");
    let own = call.mem.get(r).own_cell(1).as_handle::<STATE, Map>();
    own.expect("a registry names its table")
}

/// ECMAScript §7.4 CanBeHeldWeakly ( v ).
fn holds_weakly(interpreter: &Interpreter<'_>, v: Value) -> bool {
    if let Some(symbol) = v.as_symbol() {
        return interpreter.store.symbol(Name(symbol)).sort != SymbolSort::Registered;
    }
    v.as_object().is_some()
}

/// What the symbol is called that stands for a BigInt among the keys: this and its digits.
const BIG: &str = "bigint ";

impl Interpreter<'_> {
    /// The value that `table_key` made a key of.
    pub fn of_table_key(&self, mem: &mut Mem, key: Value) -> Value {
        let Some(symbol) = key.as_symbol() else {
            return key;
        };
        let symbol = self.store.symbol(Name(symbol));
        if symbol.sort != SymbolSort::Private(None) {
            return key;
        }
        let name = symbol.description.expect("the engine's own have one");
        let name = self.store.text(name).to_string();
        let digits = name.strip_prefix(BIG).expect("the key of a BigInt");
        crate::bigint::of_hex(mem, digits)
    }

    /// The key of a collection for a value: a text by its name in the store.
    pub fn table_key(&self, mem: &Mem, v: Value) -> Value {
        if text::is_text(v) {
            return Value::name(self.name_of(mem, v).0);
        }
        if let operate::Kind::BigInt(r) = operate::kind(v) {
            // Equal ones are one key: a symbol that no script has, called by the digits.
            let digits = crate::bigint::text(mem, r, 16);
            let symbol = self.store.symbol_of(Symbol {
                description: Some(self.store.name(&format!("{BIG}{digits}"))),
                sort: SymbolSort::Private(None),
            });
            return Value::name(symbol.0);
        }
        map::key(v)
    }
}

fn find(call: &mut Call<'_, '_>, class: Class, method: &str) -> Result<Option<Entry>, Stop> {
    let r = call.this_of(class, method)?;
    let v = call.known_as(call.argument(0), Assumed::MapKey)?;
    let key = call.interpreter.table_key(call.mem, v);
    Ok(Map::get(
        call.interpreter.store,
        call.mem,
        table(call.mem, r),
        key,
    ))
}

const WEAK_KEY: &str = "Invalid value used as weak map key";

/// §24.1.3.8 Map.prototype.getOrInsert ( key, value ) and §24.3.3.4 WeakMap.prototype.getOrInsert ( key, value ).
fn get_or_insert(call: &mut Call<'_, '_>, class: Class) -> Result<Value, Stop> {
    let name = format!("{class:?}.prototype.getOrInsert");
    if let Some(entry) = find(call, class, &name)? {
        return Ok(entry.value);
    }
    let value = call.argument(1);
    add(call, class, &name, value)?;
    Ok(value)
}

/// §24.1.3.9 Map.prototype.getOrInsertComputed ( key, callback ) and §24.3.3.5 WeakMap.prototype.getOrInsertComputed ( key,
/// callback ).
fn get_or_insert_computed(s: &mut Step<'_, '_>, class: Class) -> Next {
    let name = format!("{class:?}.prototype.getOrInsertComputed");
    let r = s.at(THIS).as_object();
    let Some(r) = r.filter(|r| s.mem.get(*r).is(class)) else {
        let v = s.show(s.at(THIS));
        let text = format!("Method {name} called on incompatible receiver {v}");
        return s.type_error(&text);
    };
    need!(s.take_examples(&[A], Assumed::MapKey));
    let mut key = s.at(A);
    if key.as_number() == Some(0.0) {
        key = Value::int(0);
    }
    let (store, map) = (s.interpreter.store, table(s.mem, r));
    let of = s.interpreter.table_key(s.mem, key);
    match s.stage() {
        0 => {
            if !operate::is_callable(s.mem, s.at(B)) {
                return s.type_error(&format!("{name} is not a function"));
            }
            if class == Class::WeakMap && !holds_weakly(s.interpreter, key) {
                return s.type_error(WEAK_KEY);
            }
            if let Some(entry) = Map::get(store, s.mem, map, of) {
                return Next::Return(entry.value);
            }
            s.call(s.at(B), Value::UNDEFINED, &[key], OWN, 1)
        }
        _ => {
            // The function may have added the key itself.
            let value = s.at(OWN);
            match Map::find(store, s.mem, map, of) {
                Some(position) => {
                    let entry = Map::entry(s.mem, map, position).expect("just found");
                    Map::set(s.mem, map, position, value, entry.beside);
                }
                None => {
                    let number = Map::number(s.mem, map);
                    Map::add(store, s.mem, map, of, value, number);
                }
            }
            Next::Return(value)
        }
    }
}

fn add(call: &mut Call<'_, '_>, class: Class, method: &str, value: Value) -> Result<Value, Stop> {
    let r = call.this_of(class, method)?;
    let v = call.known_as(call.argument(0), Assumed::MapKey)?;
    let weak = matches!(class, Class::WeakMap | Class::WeakSet);
    if weak && !holds_weakly(call.interpreter, v) {
        return Err(call.type_error(if class == Class::WeakMap {
            WEAK_KEY
        } else {
            "Invalid value used in weak set"
        }));
    }
    let key = call.interpreter.table_key(call.mem, v);
    let map = table(call.mem, r);
    let store = call.interpreter.store;
    // The key as script gave it is the value of a set's entry; that of a map's is a name or itself.
    match Map::find(store, call.mem, map, key) {
        Some(position) => {
            if matches!(class, Class::Map | Class::WeakMap) {
                let entry = Map::entry(call.mem, map, position).expect("just found");
                Map::set(call.mem, map, position, value, entry.beside);
            }
        }
        None => {
            let number = Map::number(call.mem, map);
            let zero = |v: Value| {
                if v.as_number() == Some(0.0) {
                    Value::int(0)
                } else {
                    v
                }
            };
            let value = if matches!(class, Class::Set | Class::WeakSet) {
                zero(value)
            } else {
                value
            };
            Map::add(store, call.mem, map, key, value, number);
        }
    }
    Ok(call.this)
}

fn remove(call: &mut Call<'_, '_>, class: Class, method: &str) -> Result<Value, Stop> {
    let r = call.this_of(class, method)?;
    let v = call.known_as(call.argument(0), Assumed::MapKey)?;
    let key = call.interpreter.table_key(call.mem, v);
    let map = table(call.mem, r);
    let store = call.interpreter.store;
    let found = Map::find(store, call.mem, map, key);
    if let Some(position) = found {
        Map::remove(store, call.mem, map, position);
    }
    Ok(Value::boolean(found.is_some()))
}

fn clear(call: &mut Call<'_, '_>, class: Class, method: &str) -> Result<Value, Stop> {
    let r = call.this_of(class, method)?;
    let map = table(call.mem, r);
    Map::clear(call.mem, map);
    Ok(Value::UNDEFINED)
}

fn size(call: &mut Call<'_, '_>, class: Class, method: &str) -> Result<Value, Stop> {
    let r = call.this_of(class, method)?;
    let count = call.mem.get(table(call.mem, r)).count();
    Ok(Value::number(f64::from(count)))
}

/// §24.1.5.1 CreateMapIterator ( map, kind ) and §24.2.6.1 CreateSetIterator ( set, kind ): the table, null once the
/// iterator is done; the position behind the last entry; that entry's number; and what the iterator gives.
fn iterate(call: &mut Call<'_, '_>, class: Class, method: &str, how: i32) -> Result<Value, Stop> {
    let r = call.this_of(class, method)?;
    let of = call.mem.get(r).own_cell(0);
    let above = if class == Class::Map {
        MapIteratorPrototype
    } else {
        SetIteratorPrototype
    };
    let above = call.interpreter.intrinsic(call.mem, above);
    let own = [of, Value::int(0), Value::int(0), Value::int(how)];
    Ok(call.make(Class::MapIterator, above, &own))
}

/// The key of an entry as script has it.
fn key_of(interpreter: &Interpreter<'_>, mem: &mut Mem, entry: &Entry, class: Class) -> Value {
    if class == Class::Set {
        entry.value
    } else {
        interpreter.of_table_key(mem, entry.key)
    }
}

/// §24.1.5.2.1 %MapIteratorPrototype%.next ( ) and §24.2.6.2.1 %SetIteratorPrototype%.next ( ).
fn next(call: &mut Call<'_, '_>, class: Class) -> Result<Value, Stop> {
    let name = if class == Class::Map {
        "Map Iterator.prototype.next"
    } else {
        "Set Iterator.prototype.next"
    };
    let r = call.this_of(Class::MapIterator, name)?;
    let object = call.mem.get(r);
    let (of, position) = (object.own_cell(0), object.own_cell(1));
    let (after, how) = (object.own_cell(2), object.own_cell(3));
    let entry = of.as_handle::<STATE, Map>().and_then(|map| {
        let position = position.as_number().expect("a position") as u32;
        next_entry(
            call.mem,
            map,
            position,
            after.as_number().expect("a number"),
        )
    });
    let Some((position, entry)) = entry else {
        call.mem.edit(r).set_own_cell(0, Value::NULL);
        return Ok(call
            .interpreter
            .iterator_result(call.mem, Value::UNDEFINED, true));
    };
    let object = call.mem.edit(r);
    object.set_own_cell(1, Value::number(f64::from(position + 1)));
    object.set_own_cell(2, entry.beside);
    let key = key_of(call.interpreter, call.mem, &entry, class);
    let value = match how.as_int().expect("what it gives") {
        iterator::KEYS => key,
        iterator::VALUES => entry.value,
        _ => {
            let list = List::default().extend(call.mem, [key, entry.value]);
            call.interpreter.array(call.mem, list)
        }
    };
    Ok(call.interpreter.iterator_result(call.mem, value, false))
}

/// §24.1.3.5 Map.prototype.forEach ( callback [ , thisArg ] ) and §24.2.4.7 Set.prototype.forEach.
fn each(s: &mut Step<'_, '_>, class: Class) -> Next {
    const POSITION: usize = OWN;
    const AFTER: usize = OWN + 1;
    let of = s.at(THIS).as_object();
    let Some(r) = of.filter(|r| s.mem.get(*r).is(class)) else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method forEach called on incompatible receiver {v}"
        ));
    };
    if s.stage() == 0 {
        need!(s.callable(s.frame[A]));
        s.set(POSITION, Value::int(0));
        s.set(AFTER, Value::int(0));
    }
    let (position, after) = (s.number(POSITION) as u32, s.number(AFTER));
    let Some((position, entry)) = next_entry(s.mem, table(s.mem, r), position, after) else {
        return Next::Return(Value::UNDEFINED);
    };
    s.set_number(POSITION, f64::from(position + 1));
    s.set(AFTER, entry.beside);
    s.work.charge(1);
    let key = key_of(s.interpreter, s.mem, &entry, class);
    s.call(
        s.at(A),
        s.at(B),
        &[entry.value, key, s.at(THIS)],
        OWN + 2,
        1,
    )
}

/// §24.1.1.1 Map ( [ iterable ] ) and the constructors like it.
fn construct(s: &mut Step<'_, '_>, class: Class) -> Next {
    const MADE: usize = OWN;
    const NOW: usize = OWN + 1;
    let pairs = matches!(class, Class::Map | Class::WeakMap);
    match s.stage() {
        0 if s.at(NEW_TARGET) == Value::UNDEFINED => {
            s.type_error(&format!("Constructor {class:?} requires 'new'"))
        }
        0 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 1),
        1 => {
            let callee = s.object(CALLEE);
            let own = s.interpreter.own(s.mem, callee, Key::Name(Name::PROTOTYPE));
            let own = own.and_then(|own| own.value.as_object());
            let above = s
                .at(NOW)
                .as_object()
                .or(own)
                .expect("a collection's prototype");
            let map = Value::handle::<STATE, _>(Map::new(s.mem));
            let made = s.interpreter.object_of(s.mem, class, above, &[map]);
            s.set(MADE, Value::object(made));
            if s.at(A) == Value::UNDEFINED || s.at(A) == Value::NULL {
                return Next::Return(s.at(MADE));
            }
            let name = if pairs { Name::SET } else { Name::ADD };
            s.get_name(s.at(MADE), name, NOW, 2)
        }
        2 => {
            let adder = s.at(NOW);
            if !operate::is_callable(s.mem, adder) {
                let v = s.show(adder);
                return s.type_error(&format!(
                    "'{v}' returned for property 'set' of object '#<{class:?}>' is not a function"
                ));
            }
            let given = [s.at(MADE), s.at(A), adder, Value::boolean(!pairs)];
            s.run(Machine::AddEntries, given, NOW, 3)
        }
        _ => Next::Return(s.at(MADE)),
    }
}

/// ECMAScript §24.1.1.2 AddEntriesFromIterable ( target, iterable, adder ).
pub fn add_entries(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    const ITERATOR: usize = OWN;
    const NEXT: usize = OWN + 1;
    const ITEM: usize = OWN + 2;
    const KEY: usize = OWN + 3;
    const VALUE: usize = OWN + 4;
    match s.stage() {
        0 => s.run(Machine::GetIterator, [s.at(B), Value::FALSE], ITERATOR, 1),
        1 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 2),
        2 => {
            s.catch_no_more();
            s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], ITEM, 3)
        }
        3 => {
            let item = s.at(ITEM);
            if item == Value::HOLE {
                return Next::Return(s.at(A));
            }
            s.catch_at(8);
            if s.at(D) == Value::TRUE {
                return s.call(s.at(C), s.at(A), &[item], VALUE, 2);
            }
            if item.as_object().is_none() {
                let v = s.show(item);
                return s.type_error(&format!("Iterator value {v} is not an entry object"));
            }
            s.get(item, Key::Index(0), KEY, 4)
        }
        4 => s.get(s.at(ITEM), Key::Index(1), VALUE, 5),
        5 => {
            if s.at(C) == Value::HOLE {
                return s.convert(crate::convert::Unary::Key, KEY, 6);
            }
            s.call(s.at(C), s.at(A), &[s.at(KEY), s.at(VALUE)], VALUE, 2)
        }
        6 => {
            let (key, v) = (s.key(KEY), s.at(VALUE));
            s.create(s.object(A), key, v, 2)
        }
        8 => {
            let thrown = s.caught();
            s.set(VALUE, thrown);
            s.run(
                Machine::CloseIterator,
                [s.at(ITERATOR), Value::TRUE],
                KEY,
                9,
            )
        }
        _ => Next::Throw(s.at(VALUE)),
    }
}

/// §24.1.2.1 Map.groupBy ( items, callback ).
fn group_by(s: &mut Step<'_, '_>) -> Next {
    const GROUPS: usize = OWN;
    match s.stage() {
        0 => {
            let groups = Value::handle::<STATE, _>(Map::new(s.mem));
            s.set(GROUPS, groups);
            s.run(
                Machine::Group,
                [s.at(A), s.at(B), groups, Value::FALSE],
                OWN + 1,
                1,
            )
        }
        _ => {
            let above = s.interpreter.intrinsic(s.mem, MapPrototype);
            let made = s
                .interpreter
                .object_of(s.mem, Class::Map, above, &[s.frame[GROUPS]]);
            Next::Return(Value::object(made))
        }
    }
}

/// ECMAScript §7.3.36 GroupBy ( items, callback, keyCoercion ): each entry's value is the array of a group.
pub fn group(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    const ITERATOR: usize = OWN;
    const NEXT: usize = OWN + 1;
    const ITEM: usize = OWN + 2;
    const KEY: usize = OWN + 3;
    const COUNT: usize = OWN + 4;
    let as_property = s.at(D) == Value::TRUE;
    match s.stage() {
        0 => {
            if s.at(A) == Value::UNDEFINED || s.at(A) == Value::NULL {
                let v = s.show(s.at(A));
                return s.type_error(&format!("{v} is not iterable"));
            }
            need!(s.callable(s.frame[B]));
            s.set(COUNT, Value::int(0));
            s.run(Machine::GetIterator, [s.at(A), Value::FALSE], ITERATOR, 1)
        }
        1 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 2),
        2 => {
            s.catch_no_more();
            s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], ITEM, 3)
        }
        3 => {
            let (item, count) = (s.at(ITEM), s.at(COUNT));
            if item == Value::HOLE {
                return Next::Return(Value::UNDEFINED);
            }
            s.catch_at(8);
            s.call(s.at(B), Value::UNDEFINED, &[item, count], KEY, 4)
        }
        4 if as_property => s.convert(crate::convert::Unary::Key, KEY, 5),
        4 => s.to(5),
        5 => {
            let v = s.at(KEY);
            let key = if as_property {
                s.key(KEY).kept()
            } else {
                s.interpreter.table_key(s.mem, v)
            };
            let map = s.at(C).as_handle::<STATE, Map>().expect("the groups");
            let store = s.interpreter.store;
            let item = s.at(ITEM);
            match Map::get(store, s.mem, map, key) {
                Some(entry) => {
                    let group = entry.value.as_object().expect("a group is an array");
                    s.interpreter.push(s.mem, group, item);
                }
                None => {
                    let list = List::default().extend(s.mem, [item]);
                    let group = s.array(list);
                    let number = Map::number(s.mem, map);
                    Map::add(store, s.mem, map, key, group, number);
                }
            }
            let count = s.number(COUNT) + 1.0;
            s.set_number(COUNT, count);
            s.to(2)
        }
        8 => {
            let thrown = s.caught();
            s.set(ITEM, thrown);
            s.run(
                Machine::CloseIterator,
                [s.at(ITERATOR), Value::TRUE],
                KEY,
                9,
            )
        }
        _ => Next::Throw(s.at(ITEM)),
    }
}
