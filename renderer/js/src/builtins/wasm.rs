//! WebAssembly JavaScript Interface §5 The WebAssembly Namespace, but for what is done in a task: `compile` and `instantiate` are the web's.

use crate::bigint::{self, BigInt};
use crate::builtins::buffer::viewed_of;
use crate::builtins::error::construct as construct_error;
use crate::builtins::function_::{Compiles, ask_host};
use crate::builtins::wasm_thrown as thrown;
use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps, tag};
use crate::bytes::{Bytes, Window};
use crate::convert::Unary;
use crate::machine::native::{A, B, NEW_TARGET, OWN, THIS};
use crate::machine::{Early, Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, flag, tag as tags};
use crate::property::Key;
use crate::realm::Intrinsic::{self, *};
use crate::store::{CONFIGURABLE, HIDDEN, Name, PLAIN};
use crate::text;
use crate::unknown::known;
use crate::wasm::{self, Global as Cell, MOST_ELEMENTS, Memory, Table};
use renderer_base::Text;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_wasm::{Heap, Limits, Type};
use std::cmp::Ordering;

const fn constructor(name: &'static str, own: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Native {
    steps(WebAssembly, name, 1, own, run)
}

const fn method(
    home: Intrinsic,
    name: &'static str,
    length: u8,
    own: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    steps(home, name, length, own, run).role(Role::Fixed(PLAIN))
}

const fn error(name: &'static str, is: Intrinsic, prototype: Intrinsic) -> Native {
    steps(WebAssembly, name, 1, 3, construct_error).constructor(is, prototype)
}

pub const NATIVES: &[Native] = &[
    wasm::NATIVE,
    // In the order that V8 has them in.
    method(WebAssembly, "validate", 1, 2, validate),
    constructor("Module", 3, construct_module)
        .constructor(WasmModuleConstructor, WasmModulePrototype),
    constructor("Instance", 1, construct_instance)
        .constructor(WasmInstanceConstructor, WasmInstancePrototype),
    constructor("Table", 5, construct_table).constructor(WasmTableConstructor, WasmTablePrototype),
    constructor("Memory", 5, construct_memory)
        .constructor(WasmMemoryConstructor, WasmMemoryPrototype),
    constructor("Global", 5, construct_global)
        .constructor(WasmGlobalConstructor, WasmGlobalPrototype),
    constructor("Tag", 5, thrown::construct_tag).constructor(WasmTagConstructor, WasmTagPrototype),
    steps(WebAssembly, "Exception", 2, 3, thrown::construct_exception)
        .constructor(WasmExceptionConstructor, WasmExceptionPrototype),
    error(
        "CompileError",
        WasmCompileErrorConstructor,
        WasmCompileErrorPrototype,
    ),
    error(
        "LinkError",
        WasmLinkErrorConstructor,
        WasmLinkErrorPrototype,
    ),
    error(
        "RuntimeError",
        WasmRuntimeErrorConstructor,
        WasmRuntimeErrorPrototype,
    ),
    method(WasmModuleConstructor, "imports", 1, 0, |s| {
        parts(s, "imports")
    }),
    method(WasmModuleConstructor, "exports", 1, 0, |s| {
        parts(s, "exports")
    }),
    method(
        WasmModuleConstructor,
        "customSections",
        2,
        0,
        custom_sections,
    ),
    accessor(WasmInstancePrototype, "exports", |call| {
        let r = this_of(call, Class::WasmInstance, "Instance.exports")?;
        Ok(call.mem.get(r).own_cell(1))
    }),
    method(WasmMemoryPrototype, "grow", 1, 0, grow_memory),
    accessor(WasmMemoryPrototype, "buffer", |call| {
        let r = this_of(call, Class::WasmMemory, "Memory.buffer")?;
        Ok(buffer_over(call, r))
    }),
    now(WasmMemoryPrototype, "toFixedLengthBuffer", 0, |call| {
        to_buffer(call, "Memory.toFixedLengthBuffer()", false)
    })
    .role(Role::Fixed(PLAIN)),
    now(WasmMemoryPrototype, "toResizableBuffer", 0, |call| {
        to_buffer(call, "Memory.toResizableBuffer()", true)
    })
    .role(Role::Fixed(PLAIN)),
    accessor(WasmTablePrototype, "length", |call| {
        let r = this_of(call, Class::WasmTable, "Table.length()")?;
        let table = Table::at(call.mem.get(r).own_cell(0));
        let Table { items, is_wide, .. } = call.mem.get(table);
        Ok(address_value(call.mem, items.len().into(), *is_wide != 0))
    }),
    method(WasmTablePrototype, "grow", 1, 1, grow_table),
    method(WasmTablePrototype, "set", 1, 0, set_element),
    method(WasmTablePrototype, "get", 1, 0, element),
    now(WasmGlobalPrototype, "valueOf", 0, |call| {
        let r = this_of(call, Class::WasmGlobal, "Global.valueOf()")?;
        value(call, r, "Global.valueOf()")
    })
    .role(Role::Fixed(PLAIN)),
    accessor(WasmGlobalPrototype, "value", |call| {
        const NAME: &str = "Global.value)";
        let r = this_of(call, Class::WasmGlobal, NAME)?;
        value(call, r, NAME)
    }),
    steps(WasmGlobalPrototype, "value", 1, 0, set_value).role(Role::Setter),
    method(WasmExceptionPrototype, "getArg", 2, 0, thrown::argument_of),
    now(WasmExceptionPrototype, "is", 1, thrown::is).role(Role::Fixed(PLAIN)),
    // One that was made with `traceStack` has a property of its own.
    accessor(WasmExceptionPrototype, "stack", |call| {
        this_of(call, Class::WasmException, "Exception.stack()").map(|_| Value::UNDEFINED)
    }),
];

const fn accessor(
    home: Intrinsic,
    name: &'static str,
    run: fn(&mut Call<'_, '_>) -> Result<Value, Stop>,
) -> Native {
    now(home, name, 0, run).getter()
}

pub const CONSTANTS: &[ConstantOf] = &[
    tag(WebAssembly, "WebAssembly"),
    (Global, "WebAssembly", Constant::Object(WebAssembly), HIDDEN),
    tag(WasmModulePrototype, "WebAssembly.Module"),
    tag(WasmInstancePrototype, "WebAssembly.Instance"),
    tag(WasmMemoryPrototype, "WebAssembly.Memory"),
    tag(WasmTablePrototype, "WebAssembly.Table"),
    tag(WasmGlobalPrototype, "WebAssembly.Global"),
    tag(WasmTagPrototype, "WebAssembly.Tag"),
    tag(WasmExceptionPrototype, "WebAssembly.Exception"),
    (
        WebAssembly,
        "JSTag",
        Constant::Object(WasmJsTag),
        CONFIGURABLE,
    ),
    (
        WasmCompileErrorPrototype,
        "name",
        Constant::Text("CompileError"),
        HIDDEN,
    ),
    (
        WasmCompileErrorPrototype,
        "message",
        Constant::Text(""),
        HIDDEN,
    ),
    (
        WasmLinkErrorPrototype,
        "name",
        Constant::Text("LinkError"),
        HIDDEN,
    ),
    (
        WasmLinkErrorPrototype,
        "message",
        Constant::Text(""),
        HIDDEN,
    ),
    (
        WasmRuntimeErrorPrototype,
        "name",
        Constant::Text("RuntimeError"),
        HIDDEN,
    ),
    (
        WasmRuntimeErrorPrototype,
        "message",
        Constant::Text(""),
        HIDDEN,
    ),
];

/// `this` as an object of the class, for the member of this name.
pub(super) fn this_of(
    call: &mut Call<'_, '_>,
    class: Class,
    name: &str,
) -> Result<Ref<Object>, Stop> {
    let this = known(call.mem, call.this).unwrap_or(call.this).as_object();
    if let Some(r) = this.filter(|r| call.mem.get(*r).is(class)) {
        return Ok(r);
    }
    Err(call.type_error(&receiver(class, name)))
}

fn receiver(class: Class, name: &str) -> String {
    // As V8 has the names of its accessors.
    let get = if name.ends_with("value)") { "get " } else { "" };
    let class = match class {
        Class::WasmInstance => "Instance",
        Class::WasmMemory => "Memory",
        Class::WasmTable => "Table",
        Class::WasmTag => "Tag",
        Class::WasmException => "Exception",
        _ => "Global",
    };
    format!("{get}WebAssembly.{name}: Receiver is not a WebAssembly.{class}")
}

/// The same in a machine: what the object has the record of.
pub(super) fn record_of(s: &mut Step<'_, '_>, class: Class, name: &str) -> Early<Value> {
    let this = s.at(THIS);
    wasm::held(s.mem, this, class).ok_or_else(|| s.type_error(&receiver(class, name)))
}

/// A TypeError of a member that the page asks something wrong.
pub(super) fn wrong(s: &mut Step<'_, '_>, name: &str, why: &str) -> Next {
    s.type_error(&format!("WebAssembly.{name}: {why}"))
}

pub(super) fn too_far(s: &mut Step<'_, '_>, name: &str, why: &str) -> Next {
    s.range_error(&format!("WebAssembly.{name}: {why}"))
}

/// The bytes of a BufferSource, as the name of a text of them in the store, or none for another value.
pub fn bytes_of(s: &mut Step<'_, '_>, v: Value) -> Option<Name> {
    let (bytes, from, count) = match viewed_of(s.mem, v) {
        Some(r) => {
            let bytes = Bytes::at(s.mem, r);
            (bytes, 0, s.mem.get(bytes).length())
        }
        None => {
            let r = v.as_object()?;
            // Chrome takes no DataView, though Web IDL's BufferSource has it.
            if !s.mem.get(r).is(Class::TypedArray) {
                return None;
            }
            let window = Window::of(s.mem, r);
            let count = window.now(s.mem).unwrap_or(0) * window.element.size();
            (Bytes::at(s.mem, window.buffer), window.offset, count)
        }
    };
    s.work.charge(1 + u64::from(count / 64));
    let bytes = match count {
        0 => Vec::new(),
        _ => Bytes::row(s.mem, bytes, from, count),
    };
    Some(s.interpreter.store.intern(Text::Latin1(bytes.into())))
}

/// §5 "compile a WebAssembly module" from the bytes whose name the cell has: the number of the module, which it then has, or why it is
/// none. The step runs again until that is known. The other cell has its options, as `options` gives them.
pub fn compiled(s: &mut Step<'_, '_>, cell: usize, options: usize) -> Early<Result<u32, String>> {
    let name = |cell| Name(s.at(cell).as_name().expect("a name"));
    let id = s.interpreter.store.module_of(name(cell), name(options));
    let made = wasm::module(s, id)?;
    Ok(match &made.module {
        Ok(_) => Ok(id),
        Err(why) if why.why.ends_with("is empty") => Err(why.why.clone()),
        Err(why) => Err(format!("{} @+{}", why.why, why.at)),
    })
}

/// A Module object of the module in the store.
pub fn module_under(s: &mut Step<'_, '_>, id: u32, above: Ref<Object>) -> Value {
    let own = [Value::int(id as i32)];
    let r = s
        .interpreter
        .object_of(s.mem, Class::WasmModule, above, &own);
    Value::object(r)
}

/// The number of the module that a Module object is of.
pub fn module_of(mem: &Mem, v: Value) -> Option<u32> {
    let id = wasm::held(mem, v, Class::WasmModule)?;
    Some(id.as_int().expect("a module's number") as u32)
}

/// The options that a page gives with a module's bytes: which sets of builtins there are, and the module whose imports are texts. What is
/// neither an object nor a text in them is passed over, as by V8.
pub fn options(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, OWN};
    const SETS: usize = OWN;
    const COUNT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const AT: usize = OWN + 3;
    const HAS: usize = OWN + 4;
    let store = s.interpreter.store;
    let named = |s: &Step<'_, '_>, constants: Option<&str>| {
        let name = wasm::options_named(s.at(HAS) == Value::TRUE, constants);
        Next::Return(Value::name(store.name(&name).0))
    };
    let Some(of) = s.at(A).as_object() else {
        return named(s, None);
    };
    match s.stage() {
        0 => s.get_name(s.at(A), store.name("builtins"), SETS, 1),
        1 if s.at(SETS).as_object().is_none() => s.to(5),
        1 => s.get_name(s.at(SETS), Name::LENGTH, COUNT, 2),
        2 => {
            s.set(AT, Value::int(0));
            s.convert(Unary::Length, COUNT, 3)
        }
        3 => {
            let at = s.number(AT);
            if at >= s.number(COUNT) {
                return s.to(5);
            }
            s.set_number(AT, at + 1.0);
            s.work.charge(1);
            s.get(s.at(SETS), Key::Index(at as u32), NOW, 4)
        }
        4 => {
            let v = s.at(NOW);
            if text::is_text(v) && text::whole(store, s.mem, v).to_string() == renderer_wasm::SET {
                s.set(HAS, Value::TRUE);
            }
            s.to(3)
        }
        5 => s.has(of, Key::Name(store.name("importedStringConstants")), NOW, 6),
        6 if s.at(NOW) == Value::FALSE => named(s, None),
        6 => s.get_name(s.at(A), store.name("importedStringConstants"), NOW, 7),
        _ => {
            let v = s.at(NOW);
            let is_named = text::is_text(v);
            let from = is_named.then(|| text::whole(store, s.mem, v).to_string());
            named(s, from.as_deref())
        }
    }
}

/// §5 validate(bytes, options).
fn validate(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let Some(bytes) = bytes_of(s, s.at(A)) else {
                return wrong(s, "validate()", "Argument 0 must be a buffer source");
            };
            s.set(OWN, Value::name(bytes.0));
            s.catch_at(2);
            s.run(Machine::WasmOptions, [s.at(B)], OWN + 1, 1)
        }
        1 => {
            let is = need!(compiled(s, OWN, OWN + 1)).is_ok();
            Next::Return(Value::boolean(is))
        }
        // V8 has it that such options are of no module.
        _ => {
            s.caught();
            Next::Return(Value::FALSE)
        }
    }
}

/// Whether a constructor is called without `new`.
pub(super) fn is_called(s: &mut Step<'_, '_>, name: &str) -> Early<()> {
    if s.at(NEW_TARGET) != Value::UNDEFINED {
        return Ok(());
    }
    let why = format!("WebAssembly.{name} must be invoked with 'new'");
    Err(wrong(s, &format!("{name}()"), &why))
}

/// Chrome's words where a directive of a Content Security Policy forbids the member to compile.
pub fn forbidden(member: &str, directive: &str) -> String {
    format!(
        "WebAssembly.{member}(): Compiling or instantiating WebAssembly module violates the following Content Security policy directive \
         because 'unsafe-eval' is not an allowed source of script in the following Content Security Policy directive: \"{directive}\"."
    )
}

/// §5.1 Module(bytes, options).
fn construct_module(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN + 1;
    const OPTIONS: usize = OWN + 2;
    match s.stage() {
        0 => {
            need!(is_called(s, "Module"));
            ask_host(s, (Value::UNDEFINED, Value::HOLE), Compiles::Wasm, GOT, 1)
        }
        1 => {
            if s.at(GOT) != Value::UNDEFINED {
                let directive = s.show(s.at(GOT));
                return s.error(WasmCompileErrorPrototype, &forbidden("Module", &directive));
            }
            let Some(bytes) = bytes_of(s, s.at(A)) else {
                return wrong(s, "Module()", "Argument 0 must be a buffer source");
            };
            s.set(OWN, Value::name(bytes.0));
            s.run(Machine::WasmOptions, [s.at(B)], OPTIONS, 2)
        }
        2 => match need!(compiled(s, OWN, OPTIONS)) {
            Ok(_) => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, GOT, 3),
            Err(why) => s.error(
                WasmCompileErrorPrototype,
                &format!("WebAssembly.Module(): {why}"),
            ),
        },
        _ => {
            let id = need!(compiled(s, OWN, OPTIONS)).expect("it was valid before");
            let above = s.class_above(GOT);
            Next::Return(module_under(s, id, above))
        }
    }
}

/// §5.1 Module.imports(moduleObject) and Module.exports(moduleObject).
fn parts(s: &mut Step<'_, '_>, which: &str) -> Next {
    let Some(id) = module_of(s.mem, s.at(A)) else {
        let name = format!("Module.{which}()");
        return wrong(s, &name, "Argument 0 must be a WebAssembly.Module");
    };
    let store = s.interpreter.store;
    let of = store.compiled(id);
    let module = &of.module;
    let all: Vec<[(&str, &str); 3]> = if which == "imports" {
        // Nobody is asked for what the engine gives.
        let imports = module.imports.iter().zip(&of.given);
        let imports = imports.filter(|(_, given)| given.is_none());
        let imports = imports.map(|((from, name, of), _)| {
            [
                ("module", &from[..]),
                ("name", name),
                ("kind", of.kind().name()),
            ]
        });
        imports.collect()
    } else {
        let exports = module.exports.iter();
        exports
            .map(|(name, kind, _)| [("name", &name[..]), ("kind", kind.name()), ("", "")])
            .collect()
    };
    s.work.charge(1 + all.len() as u64 * 4);
    let mut list = List::default();
    for of in all {
        let r = s
            .interpreter
            .new_object(s.mem, s.mem.get(s.interpreter.realm).object_prototype);
        for (key, v) in of.iter().filter(|(key, _)| !key.is_empty()) {
            let (key, v) = (store.name(key), Value::name(store.name(v).0));
            s.interpreter.define_own(s.mem, r, Key::Name(key), v, PLAIN);
        }
        list = list.push(s.mem, Value::object(r));
    }
    Next::Return(s.array(list))
}

/// §5.1 Module.customSections(moduleObject, sectionName).
fn custom_sections(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Module.customSections()";
    let Some(id) = module_of(s.mem, s.at(A)) else {
        return wrong(s, NAME, "Argument 0 must be a WebAssembly.Module");
    };
    if s.stage() == 0 {
        if s.at(B) == Value::UNDEFINED {
            return wrong(s, NAME, "Argument 1 is required");
        }
        return s.convert(Unary::Text, B, 1);
    }
    let store = s.interpreter.store;
    let name = text::units(store, s.mem, s.at(B));
    let mut list = List::default();
    for (of, range) in &store.compiled(id).module.custom {
        if of.encode_utf16().eq(name.iter().copied()) {
            let bytes = &store.module_bytes(id)[range.clone()];
            s.work.charge(1 + bytes.len() as u64 / 64);
            let r = s.interpreter.new_buffer(s.mem, bytes.len() as u32);
            let into = Bytes::at(s.mem, r);
            Bytes::set_row(s.mem, into, 0, bytes);
            list = list.push(s.mem, Value::object(r));
        }
    }
    Next::Return(s.array(list))
}

/// §5.2 Instance(module, importObject).
fn construct_instance(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            need!(is_called(s, "Instance"));
            if module_of(s.mem, s.at(A)).is_none() {
                let why = "Argument 0 must be a WebAssembly.Module";
                return wrong(s, "Instance()", why);
            }
            if s.at(B) != Value::UNDEFINED && s.at(B).as_object().is_none() {
                return wrong(s, "Instance()", "Argument 1 must be an object");
            }
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, OWN, 1)
        }
        _ => {
            let id = module_of(s.mem, s.at(A)).expect("looked at before");
            let above = Value::object(s.class_above(OWN));
            let name = Value::name(s.interpreter.store.name("Instance").0);
            let given = [Value::int(id as i32), s.at(B), name, above];
            s.run_last(Machine::Instantiate, given)
        }
    }
}

/// §5.6 AddressValueToU64 of a cell that was converted by `address`, with V8's words. `what`: how these name it.
pub(super) fn enforce(s: &mut Step<'_, '_>, cell: usize, name: &str, what: &str) -> Early<u64> {
    let v = s.at(cell);
    if let Some(v) = v.as_handle::<{ tags::BIGINT }, BigInt>() {
        let bits = bigint::low_bits(s.mem, v);
        let same = bigint::of_unsigned(s.mem, bits).as_handle::<{ tags::BIGINT }, BigInt>();
        let same = same.expect("just made");
        if bigint::order(s.mem, v, same) == Ordering::Equal {
            return Ok(bits);
        }
        return Err(wrong(s, name, &format!("{what} must be in u64 range")));
    }
    let v = s.number(cell);
    let why = if !v.is_finite() {
        "must be convertible to a valid number"
    } else if v <= -1.0 {
        "must be non-negative"
    } else if v.trunc() > f64::from(u32::MAX) {
        "must be in the unsigned long range"
    } else {
        return Ok(v as u64);
    };
    Err(wrong(s, name, &format!("{what} {why}")))
}

/// Converts what a cell has to what `enforce` reads: a BigInt for a memory or a table whose addresses have 64 bits.
fn address(s: &mut Step<'_, '_>, cell: usize, is_wide: bool, then: i32) -> Next {
    let how = if is_wide {
        Unary::BigInt
    } else {
        Unary::Number
    };
    s.convert(how, cell, then)
}

/// §5.6 U64ToAddressValue.
fn address_value(mem: &mut Mem, v: u64, is_wide: bool) -> Value {
    if is_wide {
        bigint::of_unsigned(mem, v)
    } else {
        Value::number(v as f64)
    }
}

/// The cells that `limits` fills: `initial`, `maximum` or undefined, and whether addresses have 64 bits.
const INITIAL: usize = OWN;
const MAXIMUM: usize = OWN + 1;
const WIDE: usize = OWN + 2;
const PROTOTYPE: usize = OWN + 3;

/// Reads the limits of a descriptor in the first argument at the stages from `from` on. `most`: what each may be at most, which for a
/// memory follows from its addresses. None once they are there, at the stage `from` + `LIMITS`.
fn limits(s: &mut Step<'_, '_>, name: &str, from: i32) -> Option<Next> {
    let (initial, maximum) = ("Property 'initial'", "Property 'maximum'");
    let is_memory = name.starts_with("Memory");
    let is_wide = s.at(WIDE) == Value::TRUE;
    let bound = |s: &mut Step<'_, '_>, v: u64, what: &str| {
        let most = match (is_memory, what == initial, is_wide) {
            (true, _, false) => 65_536,
            (true, _, true) => 262_144,
            (false, true, _) => u64::from(MOST_ELEMENTS),
            (false, false, false) => u64::from(u32::MAX),
            (false, false, true) => u64::MAX,
        };
        let least = if what == maximum {
            size_in(s, INITIAL)
        } else {
            0
        };
        let why = if v > most {
            format!("{what}: value {v} is above the upper bound {most}")
        } else if v < least {
            format!("{what}: value {v} is below the lower bound {least}")
        } else {
            return Ok(());
        };
        Err(too_far(s, name, &why))
    };
    let get = |s: &mut Step<'_, '_>, text, into, then| {
        let key = Key::Name(s.interpreter.store.name(text));
        s.get(s.at(A), key, into, then)
    };
    let next = match s.stage() - from {
        0 => get(s, "address", WIDE, from + 1),
        1 if s.at(WIDE) == Value::UNDEFINED => s.give(WIDE, Value::FALSE, from + 3),
        1 => s.convert(Unary::Text, WIDE, from + 2),
        2 => {
            let of = s.string(WIDE);
            if of != "i32" && of != "i64" {
                let why = format!("Unknown address type '{of}'; pass 'i32' or 'i64'");
                return Some(wrong(s, name, &why));
            }
            s.give(WIDE, Value::boolean(of == "i64"), from + 3)
        }
        3 => get(s, "initial", INITIAL, from + 4),
        4 if s.at(INITIAL) == Value::UNDEFINED => wrong(s, name, &format!("{initial} is required")),
        4 => address(s, INITIAL, is_wide, from + 5),
        5 => {
            let checked = enforce(s, INITIAL, name, initial);
            match checked.and_then(|v| bound(s, v, initial)) {
                Ok(()) => get(s, "maximum", MAXIMUM, from + 6),
                Err(next) => next,
            }
        }
        6 if s.at(MAXIMUM) == Value::UNDEFINED => s.to(from + 8),
        6 => address(s, MAXIMUM, is_wide, from + 7),
        7 => {
            let checked = enforce(s, MAXIMUM, name, maximum);
            match checked.and_then(|v| bound(s, v, maximum)) {
                Ok(()) => s.to(from + 8),
                Err(next) => next,
            }
        }
        8 if is_memory => get(s, "shared", PROTOTYPE, from + LIMITS),
        8 => s.to(from + LIMITS),
        _ => return None,
    };
    Some(next)
}
const LIMITS: i32 = 9;

/// A size that `limits` checked.
fn size_in(s: &Step<'_, '_>, cell: usize) -> u64 {
    match s.at(cell).as_handle::<{ tags::BIGINT }, BigInt>() {
        Some(v) => bigint::low_bits(s.mem, v),
        None => s.number(cell) as u64,
    }
}

fn maximum(s: &Step<'_, '_>) -> Option<u64> {
    (s.at(MAXIMUM) != Value::UNDEFINED).then(|| size_in(s, MAXIMUM))
}

/// §5.3 Memory(descriptor).
fn construct_memory(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Memory()";
    const SHARED: usize = OWN + 4;
    if s.stage() == 0 {
        need!(is_called(s, "Memory"));
        if s.at(A).as_object().is_none() {
            return wrong(s, NAME, "Argument 0 must be a memory descriptor");
        }
        s.enter(1);
    }
    if let Some(next) = limits(s, NAME, 1) {
        return next;
    }
    if s.stage() == 1 + LIMITS {
        let is_shared = need!(s.truth(s.at(PROTOTYPE)));
        if is_shared && maximum(s).is_none() {
            let why = "If shared is true, maximum property should be defined.";
            return wrong(s, NAME, why);
        }
        s.set(SHARED, Value::boolean(is_shared));
        return s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, PROTOTYPE, 2 + LIMITS);
    }
    let above = s.class_above(PROTOTYPE);
    let limits = Limits {
        least: size_in(s, INITIAL),
        most: maximum(s),
        is_wide: s.at(WIDE) == Value::TRUE,
        is_shared: s.at(SHARED) == Value::TRUE,
    };
    let Some(r) = Memory::new(s.mem, limits) else {
        return too_far(s, NAME, "could not allocate memory");
    };
    let v = wasm::object_under(s, Memory::value(r), Class::WasmMemory, above);
    Next::Return(v)
}

/// §5.3 grow(delta).
fn grow_memory(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Memory.grow()";
    let r = Memory::at(need!(record_of(s, Class::WasmMemory, NAME)));
    let is_wide = s.mem.get(r).is_wide != 0;
    if s.stage() == 0 {
        return address(s, A, is_wide, 1);
    }
    let by = need!(enforce(s, A, NAME, "Argument 0"));
    match Memory::grow(s.mem, r, by.try_into().unwrap_or(u32::MAX)) {
        Some(old) => Next::Return(address_value(s.mem, old.into(), is_wide)),
        None => too_far(s, NAME, "Maximum memory size exceeded"),
    }
}

/// §5.3 buffer: the one that the object of the memory has, or a new one.
fn buffer_over(call: &mut Call<'_, '_>, r: Ref<Object>) -> Value {
    let memory = Memory::at(call.mem.get(r).own_cell(0));
    let of = call.mem.get(memory);
    let bytes = of.bytes;
    let is_shared = call.mem.get(bytes).is_shared();
    // One of a fixed length that agents share has the length no more once the memory grew.
    let is_its = |buffer| Bytes::length_of(call.mem, buffer) == call.mem.get(bytes).length();
    if of.buffer.as_object().is_some_and(is_its) {
        return of.buffer;
    }
    let buffer = if is_shared {
        let above = call.interpreter.intrinsic(call.mem, SharedBufferPrototype);
        let buffer = call.interpreter.shared_buffer(call.mem, bytes, above);
        call.mem.edit(buffer).raise(flag::FIXED);
        buffer
    } else {
        let above = call.interpreter.intrinsic(call.mem, BufferPrototype);
        call.interpreter.buffer_under(call.mem, bytes, above)
    };
    let buffer = Value::object(buffer);
    call.mem.edit(memory).buffer = buffer;
    buffer
}

fn to_buffer(call: &mut Call<'_, '_>, name: &str, is: bool) -> Result<Value, Stop> {
    let r = this_of(call, Class::WasmMemory, name)?;
    let memory = Memory::at(call.mem.get(r).own_cell(0));
    if is && call.mem.get(memory).most == u32::MAX {
        let why = format!("WebAssembly.{name}: Memory must have a maximum");
        return Err(call.type_error(&why));
    }
    Memory::become_resizable(call.mem, memory, is);
    Ok(buffer_over(call, r))
}

/// WebAssembly JavaScript Interface §5.4 TableKind and §5.5 ValueType, of a text, with the types that V8 takes beside these.
fn type_of(name: &str) -> Option<Type> {
    Some(match name {
        "i32" => Type::I32,
        "i64" => Type::I64,
        "f32" => Type::F32,
        "f64" => Type::F64,
        "anyfunc" => Type::FUNC,
        "externref" => Type::EXTERN,
        "anyref" => Type::Ref(Heap::Any, true),
        "eqref" => Type::Ref(Heap::Eq, true),
        "i31ref" => Type::Ref(Heap::I31, true),
        "structref" => Type::Ref(Heap::Struct, true),
        "arrayref" => Type::Ref(Heap::Array, true),
        "exnref" => Type::EXN,
        "v128" => Type::V128,
        _ => return None,
    })
}

/// The type that a cell with a text names.
pub(super) fn type_in(s: &Step<'_, '_>, cell: usize) -> Option<Type> {
    let store = s.interpreter.store;
    type_of(&text::whole(store, s.mem, s.at(cell)).to_string())
}

/// §5.5 DefaultValue ( valuetype ) of one.
fn default_of(of: Type) -> Value {
    match of {
        Type::EXTERN => Value::UNDEFINED,
        _ => Value::NULL,
    }
}

/// §5.4 Table(descriptor, value).
fn construct_table(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Table()";
    const OF: usize = OWN + 4;
    match s.stage() {
        0 => {
            need!(is_called(s, "Table"));
            if s.at(A).as_object().is_none() {
                return wrong(s, NAME, "Argument 0 must be a table descriptor");
            }
            let key = Key::Name(s.interpreter.store.name("element"));
            return s.get(s.at(A), key, OF, 1);
        }
        1 => return s.convert(Unary::Text, OF, 2),
        2 => {
            if type_in(s, OF).is_none_or(|of| !of.is_reference() || of == Type::EXN) {
                let why = "Descriptor property 'element' must be a WebAssembly reference type";
                return wrong(s, NAME, why);
            }
            s.enter(3);
        }
        _ => {}
    }
    if let Some(next) = limits(s, NAME, 3) {
        return next;
    }
    if s.stage() == 3 + LIMITS {
        return s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, PROTOTYPE, 4 + LIMITS);
    }
    let of = type_in(s, OF).expect("looked at before");
    if s.stage() == 4 + LIMITS {
        let v = match s.count() > 1 && s.at(B) != Value::UNDEFINED {
            true => wasm::reference(s.mem, &s.interpreter.store.wasm.types, of, s.at(B)),
            false => Ok(default_of(of)),
        };
        let v = match v {
            Ok(v) => v,
            Err(why) => {
                let why = format!(
                    "Argument 2 must be undefined or a value of type compatible with the type of the new table: {why}."
                );
                return wrong(s, NAME, &why);
            }
        };
        s.set(B, v);
        let is_wide = s.at(WIDE) == Value::TRUE;
        let table = Table::new(s.mem, of, maximum(s), is_wide);
        let above = s.class_above(PROTOTYPE);
        let made = wasm::object_under(s, Table::value(table), Class::WasmTable, above);
        return s.give(PROTOTYPE, made, 5 + LIMITS);
    }
    // The object is in the cell of its prototype by now.
    let made = s.at(PROTOTYPE);
    let table = Table::at(s.mem.get(s.object(PROTOTYPE)).own_cell(0));
    match fills(s, table, size_in(s, INITIAL) as u32, B) {
        Some(next) => next,
        None => Next::Return(made),
    }
}

/// Lengthens a table by the elements that are missing up to so many, a piece in each step. None once it has them.
fn fills(s: &mut Step<'_, '_>, table: Ref<Table>, count: u32, with: usize) -> Option<Next> {
    const PIECE: u32 = 4096;
    let left = count - s.mem.get(table).items.len();
    if left == 0 {
        return None;
    }
    let now = left.min(PIECE);
    s.work.charge(1 + u64::from(now / 8));
    Table::grow(s.mem, table, now, s.frame[with]);
    Some(Next::More)
}

/// §5.4 grow(delta, value).
fn grow_table(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Table.grow()";
    let r = Table::at(need!(record_of(s, Class::WasmTable, NAME)));
    let is_wide = s.mem.get(r).is_wide != 0;
    match s.stage() {
        0 => address(s, A, is_wide, 1),
        1 => {
            let by = need!(enforce(s, A, NAME, "Argument 0"));
            let of = Type::of_number(s.mem.get(r).of);
            let v = match s.count() > 1 && s.at(B) != Value::UNDEFINED {
                true => wasm::reference(s.mem, &s.interpreter.store.wasm.types, of, s.at(B)),
                false => Ok(default_of(of)),
            };
            match v {
                Ok(v) => s.set(B, v),
                Err(why) => return wrong(s, NAME, &format!("Argument 1 is invalid: {why}")),
            }
            let count = u32::try_from(by).unwrap_or(u32::MAX);
            if !Table::may_grow(s.mem, r, count) {
                return too_far(s, NAME, &format!("failed to grow table by {by}"));
            }
            let old = s.mem.get(r).items.len();
            s.set_number(A, (old + count).into());
            let old = address_value(s.mem, old.into(), is_wide);
            s.set(OWN, old);
            s.to(2)
        }
        _ => {
            let count = s.number(A) as u32;
            match fills(s, r, count, B) {
                Some(next) => next,
                None => Next::Return(s.at(OWN)),
            }
        }
    }
}

/// The place that the first argument names, which is in the table.
fn place(s: &mut Step<'_, '_>, r: Ref<Table>, name: &str) -> Early<u32> {
    let at = enforce(s, A, name, "Argument 0")?;
    let of = s.mem.get(r);
    let (of, count) = (of.of, of.items.len());
    if at < count.into() {
        return Ok(at as u32);
    }
    let of = Type::of_number(of).name(&[]);
    let why = format!("invalid address {at} in {of} table of size {count}");
    Err(too_far(s, name, &why))
}

/// §5.4 get(index).
fn element(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Table.get()";
    let r = Table::at(need!(record_of(s, Class::WasmTable, NAME)));
    if s.stage() == 0 {
        let is_wide = s.mem.get(r).is_wide != 0;
        return address(s, A, is_wide, 1);
    }
    let at = need!(place(s, r, NAME));
    let v = s.mem.get(r).items.get(s.mem, at).expect("a place in it");
    let of = Type::of_number(s.mem.get(r).of);
    if !of.is_open() {
        return wrong(s, NAME, &format!("invalid type {}", of.name(&[])));
    }
    Next::Return(wasm::shown(s.interpreter, s.mem, of, 0, v))
}

/// §5.4 set(index, value).
fn set_element(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Table.set()";
    let r = Table::at(need!(record_of(s, Class::WasmTable, NAME)));
    if s.stage() == 0 {
        let is_wide = s.mem.get(r).is_wide != 0;
        return address(s, A, is_wide, 1);
    }
    let at = need!(place(s, r, NAME));
    let of = Type::of_number(s.mem.get(r).of);
    let v = match s.count() > 1 {
        true => wasm::reference(s.mem, &s.interpreter.store.wasm.types, of, s.at(B)),
        false => Ok(default_of(of)),
    };
    match v {
        Ok(v) => {
            s.mem.get(r).items.set(s.mem, at, v);
            Next::Return(Value::UNDEFINED)
        }
        Err(why) => wrong(s, NAME, &format!("Argument 1 is invalid for table: {why}")),
    }
}

/// §5.5 Global(descriptor, v).
fn construct_global(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Global()";
    const MUTABLE: usize = OWN;
    const OF: usize = OWN + 1;
    const MADE: usize = OWN + 2;
    let key = |s: &Step<'_, '_>, text| Key::Name(s.interpreter.store.name(text));
    match s.stage() {
        0 => {
            need!(is_called(s, "Global"));
            if s.at(A).as_object().is_none() {
                return wrong(s, NAME, "Argument 0 must be a global descriptor");
            }
            let key = key(s, "mutable");
            s.get(s.at(A), key, MUTABLE, 1)
        }
        1 => {
            let is = need!(s.truth(s.at(MUTABLE)));
            s.set(MUTABLE, Value::boolean(is));
            let key = key(s, "value");
            s.get(s.at(A), key, OF, 2)
        }
        2 => s.convert(Unary::Text, OF, 3),
        3 => {
            let of = type_in(s, OF);
            if of.is_none_or(|of| of == Type::V128) {
                let why = match of {
                    Some(_) => "A global of type 'v128' cannot be created in JavaScript",
                    _ => "Descriptor property 'value' must be a WebAssembly type",
                };
                return wrong(s, NAME, why);
            }
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, MADE, 4)
        }
        4 => {
            let of = type_in(s, OF).expect("looked at before");
            let above = s.class_above(MADE);
            let r = Cell::new(s.mem, of, s.at(MUTABLE) == Value::TRUE);
            let made = wasm::object_under(s, Cell::value(r), Class::WasmGlobal, above);
            s.set(MADE, made);
            if of.is_reference() {
                let v = match s.count() > 1 {
                    true => wasm::reference(s.mem, &s.interpreter.store.wasm.types, of, s.at(B)),
                    false => Ok(default_of(of)),
                };
                return match v {
                    Ok(v) => {
                        s.mem.edit(r).reference = v;
                        Next::Return(made)
                    }
                    Err(why) => wrong(s, NAME, why),
                };
            }
            if s.at(B) == Value::UNDEFINED {
                return Next::Return(made);
            }
            wasm::give_to(s, s.at(B), of, wasm::Into::Global(r), 5)
        }
        _ => Next::Return(s.at(MADE)),
    }
}

/// §5.5 GetGlobalValue, for the member of this name.
fn value(call: &mut Call<'_, '_>, r: Ref<Object>, name: &str) -> Result<Value, Stop> {
    let Cell {
        of,
        number,
        reference,
        ..
    } = *call.mem.get(Cell::at(call.mem.get(r).own_cell(0)));
    let of = Type::of_number(of);
    if !of.is_open() {
        let why = match of {
            Type::V128 => "Can't get the value of s128 WebAssembly.Global".to_owned(),
            _ => format!("invalid type {}", of.name(&[])),
        };
        let get = if name.ends_with("value)") { "get " } else { "" };
        return Err(call.type_error(&format!("{get}WebAssembly.{name}: {why}")));
    }
    Ok(wasm::shown(
        call.interpreter,
        call.mem,
        of,
        number,
        reference,
    ))
}

fn set_value(s: &mut Step<'_, '_>) -> Next {
    let this = s.at(THIS);
    let Some(r) = wasm::held(s.mem, this, Class::WasmGlobal) else {
        return s.type_error("set WebAssembly.Global.value): Receiver is not a WebAssembly.Global");
    };
    if s.stage() == 1 {
        return Next::Return(Value::UNDEFINED);
    }
    let r = Cell::at(r);
    if s.mem.get(r).is_mutable == 0 {
        let why = "set WebAssembly.Global.value): Can't set the value of an immutable global.";
        return s.type_error(why);
    }
    let of = Type::of_number(s.mem.get(r).of);
    if of == Type::V128 {
        let why = "set WebAssembly.Global.value): Can't set the value of s128 WebAssembly.Global";
        return s.type_error(why);
    }
    let v = s.at(A);
    if s.count() == 0 && of != Type::I64 && !of.is_reference() {
        s.mem.edit(r).number = 0;
        return Next::Return(Value::UNDEFINED);
    }
    if of.is_reference() {
        return match wasm::reference(s.mem, &s.interpreter.store.wasm.types, of, v) {
            Ok(v) => {
                s.mem.edit(r).reference = v;
                Next::Return(Value::UNDEFINED)
            }
            Err(why) => s.type_error(&format!("set WebAssembly.Global.value): {why}")),
        };
    }
    wasm::give_to(s, v, of, wasm::Into::Global(r), 1)
}
