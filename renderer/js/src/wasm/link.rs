//! From a module to an instance: WebAssembly JavaScript Interface §5 "instantiate a WebAssembly module" with WebAssembly §4.7.2
//! Instantiation, in one machine.

use super::call::{bits, reference as taken};
use super::constant::{Made, evaluated, segment};
use super::run::Around;
use super::{
    Activation, Compiled, Exception, Function, Global, Instance, Memory, Table, Tag, exported,
    thrown,
};
use crate::bytes::Bytes;
use crate::machine::{self, A, B, C, D, Machine, Next, OWN, Step};
use crate::object::{Class, Object, ObjectValue, Row};
use crate::operate;
use crate::property::Key;
use crate::realm::Intrinsic;
use crate::store::{ENUMERABLE, Store};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_wasm::{External, Given, Items, Kind, Limits, Mode, Trap, Type, Types};

/// `Machine::Instantiate`: the number of the module in the store, the import object, the name of the member that asks, and the
/// prototype of the instance's object. It gives that object.
const NOW: usize = OWN;
/// A `Row` of what is imported, and then the instance's record.
const HAS: usize = OWN + 1;
/// How far the stage is among its many, and in one of these.
const INDEX: usize = OWN + 2;
const DONE: usize = OWN + 3;
const EXPORTS: usize = OWN + 4;

const READ: i32 = 1;
const FROM: i32 = 2;
const GOT: i32 = 3;
const LINK: i32 = 4;
const TABLES: i32 = 5;
const SEGMENTS: i32 = 6;
const EXPORT: i32 = 7;
const ELEMENTS: i32 = 8;
const DATA: i32 = 9;
const START: i32 = 10;
const STARTED: i32 = 11;

/// Elements or words of a segment between two looks at the work.
const PIECE: u32 = 4096;

fn made<'s>(s: &Step<'_, 's>) -> (u32, &'s Compiled) {
    let id = s.at(A).as_int().expect("a module's number") as u32;
    let store: &'s Store = s.interpreter.store;
    (id, store.compiled(id))
}

/// Throws with the name of the function that was asked before the words.
fn wrong(s: &mut Step<'_, '_>, of: Intrinsic, why: &str) -> Next {
    let name = s.string(C);
    s.error(of, &format!("WebAssembly.{name}(): {why}"))
}

pub fn instantiate(s: &mut Step<'_, '_>) -> Next {
    let (_, of) = made(s);
    let module = &of.module;
    let index = s.at(INDEX).as_int().unwrap_or(0) as usize;
    match s.stage() {
        0 => {
            let row = Row::of(s.mem, List::default());
            s.set(HAS, Row::value(row));
            if of.given.contains(&None) && s.at(B) == Value::UNDEFINED {
                let why = "Imports argument must be present and must be an object";
                return wrong(s, Intrinsic::TypeErrorPrototype, why);
            }
            go(s, READ)
        }
        READ => match module.imports.get(index) {
            None => go(s, LINK),
            Some(_) if of.given[index].is_some() => s.give(NOW, Value::HOLE, GOT),
            Some((from, ..)) => {
                let key = Key::of(s.interpreter.store, s.interpreter.store.name(from));
                s.get(s.at(B), key, NOW, FROM)
            }
        },
        FROM => {
            let (from, name, _) = &module.imports[index];
            if s.at(NOW).as_object().is_none() {
                let why =
                    format!("Import #{index} \"{from}\": module is not an object or function");
                return wrong(s, Intrinsic::TypeErrorPrototype, &why);
            }
            let key = Key::of(s.interpreter.store, s.interpreter.store.name(name));
            s.get(s.at(NOW), key, NOW, GOT)
        }
        GOT => {
            Row::push(s.mem, s.row(HAS), s.at(NOW));
            s.set(INDEX, Value::int(index as i32 + 1));
            s.to(READ)
        }
        LINK => match link(s) {
            Ok(instance) => {
                s.set(HAS, Instance::value(instance));
                go(s, TABLES)
            }
            Err((of, why)) => wrong(s, of, &why),
        },
        TABLES => tables(s, index),
        SEGMENTS => segments(s, index),
        EXPORT => exports(s, index),
        ELEMENTS => elements(s, index),
        DATA => data(s, index),
        START => {
            s.enter(STARTED);
            let Some(start) = module.start else {
                return Next::More;
            };
            let function = Function::of(s.mem, instance(s), of, start);
            let activation = Activation::new(s.mem, s.interpreter.store, function);
            // One that is imported is called as one that is exported.
            let (into, given) = (machine::cell::INTO.into(), Activation::value(activation));
            if s.mem.get(function).instance.is_none() {
                let callee = s.interpreter.function_for(s.mem, function);
                return s.call(callee, Value::UNDEFINED, &[], into, STARTED);
            }
            s.run(Machine::RunWasm, [given], into, STARTED)
        }
        _ => {
            let above = s.object(D);
            let own = [s.at(HAS), s.at(EXPORTS)];
            let class = Class::WasmInstance;
            let made = s.interpreter.object_of(s.mem, class, above, &own);
            Next::Return(Value::object(made))
        }
    }
}

fn instance(s: &Step<'_, '_>) -> Ref<Instance> {
    Instance::at(s.at(HAS))
}

/// Begins with the first of a stage's many.
fn go(s: &mut Step<'_, '_>, stage: i32) -> Next {
    s.set(INDEX, Value::int(0));
    s.set(DONE, Value::int(0));
    s.to(stage)
}

type Refused = (Intrinsic, String);

/// WebAssembly JavaScript Interface §5 "read the imports", from what was got, and §4.7.2 up to the segments.
fn link(s: &mut Step<'_, '_>) -> Result<Ref<Instance>, Refused> {
    let (id, of) = made(s);
    let module = &of.module;
    let given = *s.mem.get(s.row(HAS)).cells;
    let mut lists: [List; 4] = Default::default();
    let (mut table, mut functions) = (0, Vec::new());
    for (i, (from, name, wants)) in module.imports.iter().enumerate() {
        let v = given.get(s.mem, i as u32).expect("each was got");
        let named = |why: &str| {
            let why = format!("Import #{i} \"{from}\" \"{name}\": {why}");
            (Intrinsic::WasmLinkErrorPrototype, why)
        };
        match wants {
            External::Func(kind) if let Some(Given::Builtin(builtin)) = of.given[i] => {
                let number = module.types[*kind as usize];
                let r = Function::of_builtin(s.mem, builtin, number);
                s.mem.edit(r).index = functions.len() as u32;
                functions.push(Function::value(r));
            }
            External::Global(wants) if of.given[i].is_some() => {
                let r = Global::new(s.mem, wants.of, false);
                let text = s.interpreter.store.name(name);
                s.mem.edit(r).reference = Value::name(text.0);
                lists[2] = std::mem::take(&mut lists[2]).push(s.mem, Global::value(r));
            }
            External::Func(kind) => {
                let number = module.types[*kind as usize];
                let r = function(s, v, number).map_err(named)?;
                functions.push(Function::value(r));
            }
            External::Memory(limits) => {
                let r = memory(s.mem, v, *limits).map_err(|why| named(&why))?;
                same_width("memory", s.mem.get(Memory::at(r)).is_wide, *limits)?;
                lists[1] = std::mem::take(&mut lists[1]).push(s.mem, r);
            }
            External::Table(wants) => {
                let r = held(s.mem, v, Class::WasmTable);
                let r = r.ok_or_else(|| named("table import requires a WebAssembly.Table"))?;
                let r = Table::at(r);
                same_width("table", s.mem.get(r).is_wide, wants.limits)?;
                if s.mem.get(r).of != wants.of.number() {
                    return Err(named("imported table does not match the expected type"));
                }
                fits(s.mem, r, wants.limits).map_err(|why| {
                    let why = format!("table import {table} {why}");
                    (Intrinsic::WasmLinkErrorPrototype, why)
                })?;
                table += 1;
                lists[0] = std::mem::take(&mut lists[0]).push(s.mem, Table::value(r));
            }
            External::Global(wants) => {
                let types = &module.defined;
                let r = global(s.mem, types, v, (wants.of, wants.is_mutable)).map_err(named)?;
                lists[2] = std::mem::take(&mut lists[2]).push(s.mem, Global::value(r));
            }
            External::Tag(kind) => {
                let r = held(s.mem, v, Class::WasmTag);
                let r = r.ok_or_else(|| named("tag import requires a WebAssembly.Tag"))?;
                if s.mem.get(Tag::at(r)).signature != module.types[*kind as usize] {
                    return Err(named("imported tag does not match the expected type"));
                }
                lists[3] = std::mem::take(&mut lists[3]).push(s.mem, r);
            }
        }
    }
    s.work
        .charge(1 + (module.imports.len() + module.functions.len() / 8) as u64);
    let own = module.functions.len() - functions.len();
    let functions = List::default().extend(s.mem, functions);
    let functions = functions.extend(s.mem, (0..own).map(|_| Value::HOLE));
    let [mut tables, mut memories, globals, tags] = lists;
    let tags = thrown::made(s.mem, of, tags);
    let elements = module.elements.iter().map(|_| Value::HOLE);
    let elements = List::default().extend(s.mem, elements);
    let dropped = List::of_defaults(s.mem, (module.elements.len() + module.data.len()) as u32);
    for limits in &module.memories[memories.len() as usize..] {
        let r = Memory::new(s.mem, *limits);
        let Some(r) = r else {
            let why = "Out of memory: Cannot allocate Wasm memory for new instance";
            return Err((Intrinsic::RangeErrorPrototype, why.to_owned()));
        };
        memories = memories.push(s.mem, Memory::value(r));
    }
    let realm = s.interpreter.realm;
    let (r, new) = s.mem.make::<Instance>(0);
    (new.module, new.realm) = (id, realm);
    (new.functions, new.memories, new.dropped) = (functions, memories, dropped);
    let imported = globals.len() as usize;
    (new.globals, new.tags, new.elements) = (globals, tags, elements);
    let around = around(s, r);
    for (kind, init) in module.globals[imported..].iter().zip(&module.inits) {
        let global = Global::new(s.mem, kind.of, kind.is_mutable);
        let made = evaluated(s.mem, &around, init);
        let made = made.map_err(|trap| {
            (
                Intrinsic::WasmRuntimeErrorPrototype,
                trap.words().to_owned(),
            )
        })?;
        let of = s.mem.edit(global);
        if kind.of.is_reference() {
            of.reference = made.reference();
        } else {
            [of.number, of.high] = made.halves();
        }
        let globals = std::mem::take(&mut s.mem.edit(r).globals);
        let globals = globals.push(s.mem, Global::value(global));
        s.mem.edit(r).globals = globals;
        s.work.charge(1);
    }
    let imported = tables.len() as usize;
    for (of, _) in &module.tables[imported..] {
        let table = Table::new(s.mem, of.of, of.limits.most, of.limits.is_wide);
        tables = tables.push(s.mem, Table::value(table));
    }
    s.mem.edit(r).tables = tables;
    Ok(r)
}

/// Whether what is imported is reached by numbers of the type that the module reaches it by.
fn same_width(of: &str, is_wide: u16, wants: Limits) -> Result<(), Refused> {
    let name = |is_wide| if is_wide { "i64" } else { "i32" };
    let (has, wants) = (is_wide != 0, wants.is_wide);
    if has == wants {
        return Ok(());
    }
    let why = format!("cannot import {} {of} as {}", name(has), name(wants));
    Err((Intrinsic::WasmLinkErrorPrototype, why))
}

/// What an object of this class has the record of.
pub fn held(mem: &Mem, v: Value, class: Class) -> Option<Value> {
    let of = mem.get(v.as_object()?);
    of.is(class).then(|| of.own_cell(0))
}

/// `number`: that of the type in the store.
fn function(s: &mut Step<'_, '_>, v: Value, number: u32) -> Result<Ref<Function>, &'static str> {
    if !operate::is_callable(s.mem, v) {
        return Err("function import requires a callable");
    }
    let Some(r) = exported(s.mem, v) else {
        return Ok(Function::of_callee(s.mem, v, number));
    };
    let types = &s.interpreter.store.wasm.types;
    if !types.is(s.mem.get(r).signature, number) {
        return Err("imported function does not match the expected type");
    }
    Ok(r)
}

fn memory(mem: &Mem, v: Value, wants: Limits) -> Result<Value, String> {
    let Some(r) = held(mem, v, Class::WasmMemory) else {
        return Err("memory import must be a WebAssembly.Memory object".to_owned());
    };
    let of = mem.get(Memory::at(r));
    let is_shared = mem.get(of.bytes).is_shared();
    if is_shared != wants.is_shared {
        let [wants, has] = [wants.is_shared, is_shared].map(u8::from);
        return Err(format!(
            "mismatch in shared state of memory, declared = {wants}, imported = {has}"
        ));
    }
    let (pages, least) = (Memory::pages(mem, Memory::at(r)), wants.least);
    if u64::from(pages) < least {
        return Err(format!(
            "memory import has {pages} pages which is smaller than the declared initial of {least}"
        ));
    }
    let has = mem.get(Memory::at(r)).most;
    match wants.most {
        Some(_) if has == u32::MAX => {
            Err("memory import has no maximum limit, expected at most 4294967295".to_owned())
        }
        Some(most) if u64::from(has) > most => Err(format!(
            "memory import has a larger maximum size {has} than the module's declared maximum {most}"
        )),
        _ => Ok(r),
    }
}

fn fits(mem: &Mem, r: Ref<Table>, wants: Limits) -> Result<(), String> {
    let (count, has, least) = (mem.get(r).items.len(), mem.get(r).most, wants.least);
    if u64::from(count) < least {
        return Err(format!("is smaller than initial {least}, got {count}"));
    }
    match wants.most {
        Some(most) if has == u64::MAX => Err(format!("has no maximum length; required: {most}")),
        Some(most) if has > most => Err(format!(
            "has a larger maximum size {has} than the module's declared maximum {most}"
        )),
        _ => Ok(()),
    }
}

fn global(
    mem: &mut Mem,
    types: &Types,
    v: Value,
    (of, is_mutable): (Type, bool),
) -> Result<Ref<Global>, &'static str> {
    if let Some(r) = held(mem, v, Class::WasmGlobal) {
        let r = Global::at(r);
        let has = mem.get(r);
        if (has.is_mutable != 0) != is_mutable {
            return Err("imported global does not match the expected mutability");
        }
        let found = Type::of_number(has.of);
        if found != of && (is_mutable || !found.is(of, types)) {
            return Err("imported global does not match the expected type");
        }
        return Ok(r);
    }
    if is_mutable {
        return Err("imported mutable global must be a WebAssembly.Global object");
    }
    let r = Global::new(mem, of, false);
    let is_number = v.as_number().is_some();
    let is_big = matches!(operate::kind(v), operate::Kind::BigInt(_));
    match of {
        Type::I32 | Type::F32 | Type::F64 if is_number => {
            mem.edit(r).number = bits(mem, of, v);
        }
        Type::I64 if is_big => {
            mem.edit(r).number = bits(mem, of, v);
        }
        Type::Ref(..) => {
            let v = taken(mem, types, of, v)?;
            mem.edit(r).reference = v;
        }
        _ => {
            return Err(
                "global import must be a number, valid Wasm reference, or WebAssembly.Global object",
            );
        }
    }
    Ok(r)
}

/// Gives each table of the module's own its elements.
fn tables(s: &mut Step<'_, '_>, index: usize) -> Next {
    let (_, of) = made(s);
    let instance = instance(s);
    let imported = of.module.imported(Kind::Table);
    let Some((kind, init)) = of.module.tables.get(imported + index) else {
        return go(s, SEGMENTS);
    };
    let tables = *s.mem.get(instance).tables;
    let table = tables.get(s.mem, (imported + index) as u32);
    let table = Table::at(table.expect("made just now"));
    let with = match init {
        // It is evaluated once, whatever is made then, and stands in the first element while the others are written.
        Some(init) => match s.mem.get(table).items.get(s.mem, 0) {
            Some(first) => first,
            None => match evaluated(s.mem, &around(s, instance), init) {
                Ok(made) => made.reference(),
                Err(trap) => return wrong(s, Intrinsic::WasmRuntimeErrorPrototype, trap.words()),
            },
        },
        None => Value::NULL,
    };
    // The compiler refuses one of more elements than 32 bits count.
    let least = kind.limits.least as u32;
    let now = (least - s.mem.get(table).items.len()).min(PIECE);
    Table::grow(s.mem, table, now, with);
    s.work.charge(1 + u64::from(now / 8));
    if now < PIECE {
        s.set(INDEX, Value::int(index as i32 + 1));
    }
    Next::More
}

/// What a constant expression of the module is evaluated in.
fn around<'s>(s: &Step<'_, 's>, instance: Ref<Instance>) -> Around<'s> {
    let (module, made) = made(s);
    Around {
        store: s.interpreter.store,
        module,
        made,
        instance,
        tables: &[],
    }
}

/// §4.7.2 "Instantiation", the elements of the segments that have expressions, each evaluated once.
fn segments(s: &mut Step<'_, '_>, index: usize) -> Next {
    let (_, of) = made(s);
    let Some(segment) = of.module.elements.get(index) else {
        return go(s, EXPORT);
    };
    let instance = instance(s);
    if let Items::Inits(all) = &segment.items {
        let elements = *s.mem.get(instance).elements;
        let row = match elements.get(s.mem, index as u32) {
            Some(Value::HOLE) | None => {
                let row = Row::of(s.mem, List::default());
                elements.set(s.mem, index as u32, Row::value(row));
                row
            }
            Some(row) => Row::at(row),
        };
        let done = s.mem.get(row).cells.len() as usize;
        let now = &all[done..(done + PIECE as usize).min(all.len())];
        let around = around(s, instance);
        let made = now
            .iter()
            .map(|init| evaluated(s.mem, &around, init).map(Made::reference));
        let made: Result<Vec<Value>, Trap> = made.collect();
        let made = match made {
            Ok(made) => made,
            Err(trap) => return wrong(s, Intrinsic::WasmRuntimeErrorPrototype, trap.words()),
        };
        let cells = std::mem::take(&mut s.mem.edit(row).cells).extend(s.mem, made);
        s.mem.edit(row).cells = cells;
        s.work.charge(1 + now.len() as u64 / 4);
        if done + now.len() < all.len() {
            return Next::More;
        }
    }
    s.set(INDEX, Value::int(index as i32 + 1));
    Next::More
}

/// WebAssembly JavaScript Interface §5 "create an exports object".
fn exports(s: &mut Step<'_, '_>, index: usize) -> Next {
    let (_, of) = made(s);
    if index == 0 {
        let (r, _) = Object::make(
            s.mem,
            Class::Ordinary,
            s.interpreter.roots[0],
            Ref::NONE,
            of.module.exports.len().clamp(1, 8),
        );
        s.set(EXPORTS, Value::object(r));
    }
    let r = s.object(EXPORTS);
    let Some((name, kind, k)) = of.module.exports.get(index) else {
        s.interpreter.restrict(s.mem, r, true);
        return go(s, ELEMENTS);
    };
    let instance = instance(s);
    let Instance {
        tables,
        memories,
        globals,
        tags,
        ..
    } = s.mem.get(instance);
    let [tables, memories, globals, tags] = [tables, memories, globals, tags].map(|of| **of);
    let of = |list: Cells, mem: &Mem| list.get(mem, *k).expect("validation saw it");
    let v = match kind {
        Kind::Func => {
            let (_, made) = made(s);
            let function = Function::of(s.mem, instance, made, *k);
            s.interpreter.function_for(s.mem, function)
        }
        Kind::Table => object_of(s, of(tables, s.mem), Class::WasmTable),
        Kind::Memory => object_of(s, of(memories, s.mem), Class::WasmMemory),
        Kind::Global => object_of(s, of(globals, s.mem), Class::WasmGlobal),
        Kind::Tag => object_of(s, of(tags, s.mem), Class::WasmTag),
    };
    let key = Key::of(s.interpreter.store, s.interpreter.store.name(name));
    s.interpreter.define_own(s.mem, r, key, v, ENUMERABLE);
    s.work.charge(4);
    s.set(INDEX, Value::int(index as i32 + 1));
    Next::More
}

/// The object that a script has for a memory, a table, a global or a tag.
fn object_of(s: &mut Step<'_, '_>, of: Value, class: Class) -> Value {
    let there = match class {
        Class::WasmTable => s.mem.get(Table::at(of)).object,
        Class::WasmMemory => s.mem.get(Memory::at(of)).object,
        Class::WasmTag => s.mem.get(Tag::at(of)).object,
        _ => s.mem.get(Global::at(of)).object,
    };
    if there != Value::HOLE {
        return there;
    }
    let above = match class {
        Class::WasmTable => Intrinsic::WasmTablePrototype,
        Class::WasmMemory => Intrinsic::WasmMemoryPrototype,
        Class::WasmTag => Intrinsic::WasmTagPrototype,
        _ => Intrinsic::WasmGlobalPrototype,
    };
    let above = s.interpreter.intrinsic(s.mem, above);
    object_under(s, of, class, above)
}

/// The same, new and with this prototype.
pub fn object_under(s: &mut Step<'_, '_>, of: Value, class: Class, above: Ref<Object>) -> Value {
    let new = s.interpreter.object_of(s.mem, class, above, &[of]);
    let new = Value::object(new);
    match class {
        Class::WasmTable => s.mem.edit(Table::at(of)).object = new,
        Class::WasmMemory => s.mem.edit(Memory::at(of)).object = new,
        Class::WasmTag => s.mem.edit(Tag::at(of)).object = new,
        Class::WasmException => s.mem.edit(Exception::at(of)).object = new,
        _ => s.mem.edit(Global::at(of)).object = new,
    }
    new
}

/// Whether so many from there on are inside.
fn is_inside(from: u64, count: usize, length: u32) -> bool {
    let end = from.checked_add(count as u64);
    end.is_some_and(|end| end <= length.into())
}

/// §4.7.2 "Instantiation", the active element segments.
fn elements(s: &mut Step<'_, '_>, index: usize) -> Next {
    let (_, of) = made(s);
    let Some(has) = of.module.elements.get(index) else {
        return go(s, DATA);
    };
    let instance = instance(s);
    let Instance {
        tables, dropped, ..
    } = s.mem.get(instance);
    let (tables, dropped) = (**tables, **dropped);
    let around = around(s, instance);
    if let Mode::Active(table, from) = &has.mode {
        let table = tables.get(s.mem, *table).expect("validation saw it");
        let into = *s.mem.get(Table::at(table)).items;
        let from = evaluated(s.mem, &around, from);
        let from = from.expect("numbers make no trap").number();
        if !is_inside(from, has.items.len(), into.len()) {
            let why = "table index is out of bounds";
            return wrong(s, Intrinsic::WasmRuntimeErrorPrototype, why);
        }
        let done = s.at(DONE).as_int().expect("how far it is") as u32;
        let count = has.items.len() as u32;
        let now = (count - done).min(PIECE);
        for i in done..done + now {
            let v = segment(s.mem, &around, index as u32, i);
            into.set(s.mem, from as u32 + i, v);
        }
        s.work.charge(1 + u64::from(now / 8));
        s.set(DONE, Value::int((done + now) as i32));
        if done + now < count {
            return Next::More;
        }
    }
    if has.mode != Mode::Passive {
        dropped.set(s.mem, index as u32, 1);
        let elements = *s.mem.get(instance).elements;
        elements.set(s.mem, index as u32, Value::HOLE);
    }
    s.set(DONE, Value::int(0));
    s.set(INDEX, Value::int(index as i32 + 1));
    Next::More
}

/// §4.7.2 "Instantiation", the active data segments.
fn data(s: &mut Step<'_, '_>, index: usize) -> Next {
    let (id, of) = made(s);
    let Some(segment) = of.module.data.get(index) else {
        return s.to(START);
    };
    let instance = instance(s);
    let Instance {
        memories, dropped, ..
    } = s.mem.get(instance);
    let (memories, dropped) = (**memories, **dropped);
    if let Mode::Active(memory, from) = &segment.mode {
        let memory = memories.get(s.mem, *memory).expect("validation saw it");
        let into = s.mem.get(Memory::at(memory)).bytes;
        let from = evaluated(s.mem, &around(s, instance), from);
        let from = from.expect("numbers make no trap").number();
        let (count, length) = (segment.bytes.len(), s.mem.get(into).length());
        if !is_inside(from, count, length) {
            let why = format!(
                "data segment {index} is out of bounds (offset {from}, length {count}, memory size {length})"
            );
            return wrong(s, Intrinsic::WasmRuntimeErrorPrototype, &why);
        }
        let done = s.at(DONE).as_int().expect("how far it is") as usize;
        let now = (count - done).min(PIECE as usize * 8);
        let first = segment.bytes.start + done;
        let bytes = &s.interpreter.store.module_bytes(id)[first..first + now];
        Bytes::set_row(s.mem, into, from as u32 + done as u32, bytes);
        s.work.charge(1 + now as u64 / 64);
        s.set(DONE, Value::int((done + now) as i32));
        if done + now < count {
            return Next::More;
        }
        dropped.set(s.mem, (of.module.elements.len() + index) as u32, 1);
    }
    s.set(DONE, Value::int(0));
    s.set(INDEX, Value::int(index as i32 + 1));
    Next::More
}
