//! ECMAScript §24 Keyed Collections. A collection's own cell holds its `Map`, whose entries count on in the order they were
//! added, so that an iterator finds its place whatever was deleted meanwhile.

use crate::assumed::Assumed;
use crate::builtins::{Call, Constant, ConstantOf, Native, Stop, iterator, now, quick, steps, tag};
use crate::interpret::Interpreter;
use crate::iterate::next_entry;
use crate::machine::native::{A, B, NEW_TARGET, OWN, THIS};
use crate::machine::{self, Early, Machine, Next, Step};
use crate::map::{self, Entry, Map};
use crate::need;
use crate::object::{Class, Object, ObjectValue, tag::STATE};
use crate::operate;
use crate::property::Key;
use crate::reads::among;
use crate::realm::Intrinsic::*;
use crate::spot::Sort;
use crate::store::{HIDDEN, Name};
use crate::text;
use crate::unknown::{self, Question, as_unknown};
use renderer_content::code::Compare;
use renderer_content::store::{Symbol, SymbolSort};
use renderer_heap::{List, Mem, Ref, Value};

pub const NATIVES: &[Native] = &[
    quick(
        Global,
        "Map",
        0,
        |call| empty(call, Class::Map),
        3,
        |s| construct(s, Class::Map),
    )
    .constructor(MapConstructor, MapPrototype),
    steps(MapConstructor, "groupBy", 2, 2, group_by),
    now(MapConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    quick(
        MapPrototype,
        "get",
        1,
        |call| quickly(call, Class::Map, Does::Get),
        1,
        |s| keyed(s, Class::Map, Does::Get),
    ),
    quick(
        MapPrototype,
        "set",
        2,
        |call| quickly(call, Class::Map, Does::Set),
        1,
        |s| keyed(s, Class::Map, Does::Set),
    ),
    quick(
        MapPrototype,
        "getOrInsert",
        2,
        |call| quickly(call, Class::Map, Does::GetOrInsert),
        1,
        |s| keyed(s, Class::Map, Does::GetOrInsert),
    ),
    steps(MapPrototype, "getOrInsertComputed", 2, 1, |s| {
        get_or_insert_computed(s, Class::Map)
    }),
    quick(
        MapPrototype,
        "has",
        1,
        |call| quickly(call, Class::Map, Does::Has),
        1,
        |s| keyed(s, Class::Map, Does::Has),
    ),
    quick(
        MapPrototype,
        "delete",
        1,
        |call| quickly(call, Class::Map, Does::Delete),
        1,
        |s| keyed(s, Class::Map, Does::Delete),
    ),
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
    quick(
        Global,
        "Set",
        0,
        |call| empty(call, Class::Set),
        3,
        |s| construct(s, Class::Set),
    )
    .constructor(SetConstructor, SetPrototype),
    now(SetConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    quick(
        SetPrototype,
        "has",
        1,
        |call| quickly(call, Class::Set, Does::Has),
        1,
        |s| keyed(s, Class::Set, Does::Has),
    ),
    quick(
        SetPrototype,
        "add",
        1,
        |call| quickly(call, Class::Set, Does::Set),
        1,
        |s| keyed(s, Class::Set, Does::Set),
    ),
    quick(
        SetPrototype,
        "delete",
        1,
        |call| quickly(call, Class::Set, Does::Delete),
        1,
        |s| keyed(s, Class::Set, Does::Delete),
    ),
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
    quick(
        WeakMapPrototype,
        "delete",
        1,
        |call| quickly(call, Class::WeakMap, Does::Delete),
        1,
        |s| keyed(s, Class::WeakMap, Does::Delete),
    ),
    quick(
        WeakMapPrototype,
        "get",
        1,
        |call| quickly(call, Class::WeakMap, Does::Get),
        1,
        |s| keyed(s, Class::WeakMap, Does::Get),
    ),
    quick(
        WeakMapPrototype,
        "set",
        2,
        |call| quickly(call, Class::WeakMap, Does::Set),
        1,
        |s| keyed(s, Class::WeakMap, Does::Set),
    ),
    quick(
        WeakMapPrototype,
        "getOrInsert",
        2,
        |call| quickly(call, Class::WeakMap, Does::GetOrInsert),
        1,
        |s| keyed(s, Class::WeakMap, Does::GetOrInsert),
    ),
    steps(WeakMapPrototype, "getOrInsertComputed", 2, 1, |s| {
        get_or_insert_computed(s, Class::WeakMap)
    }),
    quick(
        WeakMapPrototype,
        "has",
        1,
        |call| quickly(call, Class::WeakMap, Does::Has),
        1,
        |s| keyed(s, Class::WeakMap, Does::Has),
    ),
    steps(Global, "WeakSet", 0, 3, |s| construct(s, Class::WeakSet))
        .constructor(WeakSetConstructor, WeakSetPrototype),
    quick(
        WeakSetPrototype,
        "delete",
        1,
        |call| quickly(call, Class::WeakSet, Does::Delete),
        1,
        |s| keyed(s, Class::WeakSet, Does::Delete),
    ),
    quick(
        WeakSetPrototype,
        "has",
        1,
        |call| quickly(call, Class::WeakSet, Does::Has),
        1,
        |s| keyed(s, Class::WeakSet, Does::Has),
    ),
    quick(
        WeakSetPrototype,
        "add",
        1,
        |call| quickly(call, Class::WeakSet, Does::Set),
        1,
        |s| keyed(s, Class::WeakSet, Does::Set),
    ),
    // §26.1.1.1 WeakRef ( target ).
    now(Global, "WeakRef", 1, |call| {
        if !call.constructs() {
            return Err(call.type_error("Constructor WeakRef requires 'new'"));
        }
        let target = call.of_sort(call.argument(0))?;
        if !holds_weakly(call.interpreter, target) {
            return Err(call.type_error("WeakRef: invalid target"));
        }
        call.make_under(Class::WeakRef, [target])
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
        let callback = call.of_sort(call.argument(0))?;
        if !operate::is_callable(call.mem, callback) {
            return Err(call.type_error("FinalizationRegistry: cleanup must be callable"));
        }
        let map = Value::handle::<STATE, _>(Map::new(call.mem));
        call.make_under(Class::FinalizationRegistry, [callback, map])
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

const WEAK_KEY: &str = "Invalid value used as weak map key";

/// What a method does with the entry of a key.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    /// §24.1.3.6 Map.prototype.get ( key ).
    Get,
    /// §24.1.3.7 Map.prototype.has ( key ).
    Has,
    /// §24.1.3.10 Map.prototype.set ( key, value ) and §24.2.4.1 Set.prototype.add ( value ).
    Set,
    /// §24.1.3.8 Map.prototype.getOrInsert ( key, value ).
    GetOrInsert,
    /// §24.1.3.3 Map.prototype.delete ( key ).
    Delete,
}

/// The place of a key in a table, or where it has none the key that an addition takes.
type Place = Result<u32, Value>;

/// A method of a key that no unknown has part in.
fn quickly(call: &mut Call<'_, '_>, class: Class, does: Does) -> Option<Value> {
    let r = call
        .this
        .as_object()
        .filter(|r| call.mem.get(*r).is(class))?;
    let map = table(call.mem, r);
    let v = unknown::known(call.mem, call.argument(0))?;
    let (store, key) = (
        call.interpreter.store,
        call.interpreter.table_key(call.mem, v),
    );
    let place = Map::find(store, call.mem, map, key).ok_or(key);
    let is_strange =
        matches!(class, Class::WeakMap | Class::WeakSet) && !holds_weakly(call.interpreter, v);
    if place.is_err() && (is_strange || call.mem.get(map).has_unknown_key()) {
        return None;
    }
    let (value, this) = (call.argument(1), call.this);
    let is_set = matches!(class, Class::Set | Class::WeakSet);
    let given = if does == Does::Set && is_set {
        call.argument(0)
    } else {
        value
    };
    Some(done(
        call.interpreter,
        call.mem,
        map,
        place,
        does,
        given,
        this,
    ))
}

/// The same of any key.
fn keyed(s: &mut Step<'_, '_>, class: Class, does: Does) -> Next {
    let r = s.at(THIS).as_object().filter(|r| s.mem.get(*r).is(class));
    let Some(r) = r else {
        let name = match does {
            Does::Get => "get",
            Does::Has => "has",
            Does::Set if matches!(class, Class::Set | Class::WeakSet) => "add",
            Does::Set => "set",
            Does::GetOrInsert => "getOrInsert",
            Does::Delete => "delete",
        };
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method {class:?}.prototype.{name} called on incompatible receiver {v}"
        ));
    };
    if matches!(class, Class::WeakMap | Class::WeakSet) {
        need!(s.take_sort(A, false, Assumed::MapKey));
        if !holds_weakly(s.interpreter, s.at(A)) {
            return match does {
                Does::Get => Next::Return(Value::UNDEFINED),
                Does::Has | Does::Delete => Next::Return(Value::FALSE),
                Does::Set | Does::GetOrInsert if class == Class::WeakMap => s.type_error(WEAK_KEY),
                Does::Set | Does::GetOrInsert => s.type_error("Invalid value used in weak set"),
            };
        }
    }
    let map = table(s.mem, r);
    let place = need!(place(s, map, A));
    let given = s.at(
        if does == Does::Set && matches!(class, Class::Set | Class::WeakSet) {
            A
        } else {
            B
        },
    );
    let this = s.at(THIS);
    Next::Return(done(s.interpreter, s.mem, map, place, does, given, this))
}

fn done(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    map: Ref<Map>,
    place: Place,
    does: Does,
    given: Value,
    this: Value,
) -> Value {
    let store = interpreter.store;
    match (does, place) {
        (Does::Get, Err(_)) => Value::UNDEFINED,
        (Does::Get | Does::GetOrInsert, Ok(place)) => {
            Map::entry(mem, map, place).expect("just found").value
        }
        (Does::Has, place) => Value::boolean(place.is_ok()),
        (Does::Delete, place) => {
            if let Ok(place) = place {
                Map::remove(store, mem, map, place);
            }
            Value::boolean(place.is_ok())
        }
        (Does::Set, Ok(place)) => {
            let entry = Map::entry(mem, map, place).expect("just found");
            // The value of a set's entry is its key as script first gave it.
            if mem
                .get(this.as_object().expect("a collection"))
                .is(Class::Set)
            {
                return this;
            }
            Map::set(mem, map, place, given, entry.beside);
            this
        }
        (Does::Set | Does::GetOrInsert, Err(key)) => {
            let number = Map::number(mem, map);
            // §24.5.1 CanonicalizeKeyedCollectionKey ( key ): no key is -0, and only a set's value is one.
            let is_set = mem
                .get(this.as_object().expect("a collection"))
                .is(Class::Set);
            let v = if is_set { map::key(given) } else { given };
            Map::add(store, mem, map, key, v, number);
            if does == Does::Set { this } else { given }
        }
    }
}

/// Where the value in a cell stands among the keys of a table. An unknown is asked of the path which of them it is, and where it is none
/// it is a key of its own, of which each other one is asked whether it is that.
pub(crate) fn place(s: &mut Step<'_, '_>, map: Ref<Map>, cell: usize) -> Early<Place> {
    let v = s.at(cell);
    let mut sort = Sort::of(s.mem, v);
    if unknown::known(s.mem, v).is_none() {
        sort = s.ask_sort(v)?;
        match sort {
            _ if unknown::known(s.mem, v).is_some() => {}
            None => s.take_examples(&[cell], Assumed::MapKey)?,
            Some(Sort::Boolean) => {
                let is_true = s.ask_whether(Question::Truth(v))?;
                s.set(cell, Value::boolean(is_true));
            }
            Some(Sort::Text | Sort::Number) => {}
            Some(_) => s.set(
                cell,
                unknown::of_sort(s.mem, v).expect("a sort that is known"),
            ),
        }
    }
    let (store, v) = (s.interpreter.store, s.at(cell));
    let at = unknown::known(s.mem, v);
    let key = s.interpreter.table_key(s.mem, at.unwrap_or(v));
    if let Some(place) = Map::find(store, s.mem, map, key) {
        return Ok(Ok(place));
    }
    let is_other = !matches!(sort, Some(Sort::Text | Sort::Number));
    if is_other || at.is_some() && !s.mem.get(map).has_unknown_key() {
        return Ok(Err(key));
    }
    let (mut texts, mut numbers) = (Vec::new(), Vec::new());
    let end = s.mem.get(map).end();
    s.work.charge(u64::from(end));
    for i in 0..end {
        let Some(entry) = Map::entry(s.mem, map, i) else {
            continue;
        };
        if as_unknown(entry.key).is_some() {
            let same = Question::Compare(Compare::StrictEqual, v, entry.key);
            if unknown::sort(s.mem, entry.key) == sort && s.ask_whether(same)? {
                return Ok(Ok(i));
            }
        } else if at.is_none() && sort == Some(Sort::Text) && entry.key.as_name().is_some() {
            texts.push(entry.key);
        } else if at.is_none() && sort == Some(Sort::Number) {
            numbers.extend(entry.key.as_number());
        }
    }
    let known = match among(s, v, &texts)? {
        Some(known) => Some(known),
        None => among_numbers(s, v, numbers)?,
    };
    let known = known.map(|v| s.interpreter.table_key(s.mem, v));
    let place = known.and_then(|key| Map::find(store, s.mem, map, key));
    Ok(place.ok_or(known.unwrap_or(key)))
}

/// Which of the numbers an unknown one is on this path, or none of them.
pub(crate) fn among_numbers(
    s: &mut Step<'_, '_>,
    v: Value,
    mut numbers: Vec<f64>,
) -> Early<Option<Value>> {
    if numbers.iter().any(|number| number.is_nan()) {
        // No comparison finds NaN.
        Assumed::MapKey.mark(s.mem, s.interpreter.path);
        numbers.retain(|number| !number.is_nan());
    }
    numbers.sort_by(f64::total_cmp);
    let mut left = &numbers[..];
    while left.len() > 1 {
        let (low, high) = left.split_at(left.len() / 2);
        let less = Question::Compare(Compare::Less, v, Value::number(high[0]));
        left = if s.ask_whether(less)? { low } else { high };
    }
    if let [number] = left {
        s.ask_whether(Question::Compare(
            Compare::StrictEqual,
            v,
            Value::number(*number),
        ))?;
    }
    Ok(unknown::known(s.mem, v))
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
    if class == Class::WeakMap {
        need!(s.take_sort(A, false, Assumed::MapKey));
    }
    let (store, map) = (s.interpreter.store, table(s.mem, r));
    match s.stage() {
        0 => {
            if !operate::is_callable(s.mem, s.at(B)) {
                return s.type_error(&format!("{name} is not a function"));
            }
            if class == Class::WeakMap && !holds_weakly(s.interpreter, s.at(A)) {
                return s.type_error(WEAK_KEY);
            }
            if let Ok(place) = need!(place(s, map, A)) {
                let entry = Map::entry(s.mem, map, place).expect("just found");
                return Next::Return(entry.value);
            }
            let key = map::key(s.at(A));
            s.call(s.at(B), Value::UNDEFINED, &[key], OWN, 1)
        }
        _ => {
            // The function may have added the key itself.
            let value = s.at(OWN);
            match need!(place(s, map, A)) {
                Ok(position) => {
                    let entry = Map::entry(s.mem, map, position).expect("just found");
                    Map::set(s.mem, map, position, value, entry.beside);
                }
                Err(key) => {
                    let number = Map::number(s.mem, map);
                    Map::add(store, s.mem, map, key, value, number);
                }
            }
            Next::Return(value)
        }
    }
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
            "Method {class:?}.prototype.forEach called on incompatible receiver {v}"
        ));
    };
    if s.stage() == 0 {
        need!(s.callback(s.frame[A]));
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
            let above = s.class_above(NOW);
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

/// `construct` of nothing, by a `new` of the function itself: its `prototype` is the one that it was made with.
fn empty(call: &mut Call<'_, '_>, class: Class) -> Option<Value> {
    let is_empty = [Value::UNDEFINED, Value::NULL].contains(&call.argument(0));
    let is_own = call.new_target == Value::object(call.callee);
    if !is_empty || !is_own || !call.interpreter.spend(0) {
        return None;
    }
    let above = (call.interpreter).class_above(call.mem, call.callee, call.new_target);
    let map = Value::handle::<STATE, _>(Map::new(call.mem));
    Some(call.make(class, above, &[map]))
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
                return s.become_key(KEY, 6);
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
                let of = if as_property { "Object" } else { "Map" };
                let text = format!("{of}.groupBy called on null or undefined");
                return s.type_error(&text);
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
            let map = s.at(C).as_handle::<STATE, Map>().expect("the groups");
            let store = s.interpreter.store;
            let place = if as_property {
                let key = s.key(KEY).kept();
                Map::find(store, s.mem, map, key).ok_or(key)
            } else {
                need!(place(s, map, KEY))
            };
            let item = s.at(ITEM);
            match place {
                Ok(place) => {
                    let entry = Map::entry(s.mem, map, place).expect("just found");
                    let group = entry.value.as_object().expect("a group is an array");
                    s.interpreter.push(s.mem, group, item);
                }
                Err(key) => {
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
