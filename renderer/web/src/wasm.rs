//! What the WebAssembly namespace does in a task: WebAssembly JavaScript Interface §5 compile and instantiate, and WebAssembly Web API §2
//! Streaming Module Compilation and Instantiation.

use crate::body::{self, Whose};
use crate::member::web;
use crate::security_policy;
use crate::tasks;
use renderer_heap::{List, Ref, Value};
use renderer_js::builtins::promise::Reaction;
use renderer_js::builtins::wasm::{bytes_of, compiled, forbidden, module_of, module_under};
use renderer_js::builtins::{Home as Place, Native, Role, Run, Tables};
use renderer_js::machine::native::{A as FIRST, B as SECOND, C as THIRD, OWN as FREE};
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, PLAIN};
use renderer_js::text;

/// The members, in their order.
pub fn members(tables: &mut Tables) {
    let mut add = |name, own, run| {
        let place = Intrinsic::WebAssembly as Place;
        let native = Native::of(place, name, 1, Run::Steps(own, run));
        tables.natives.push(native.role(Role::Fixed(PLAIN)));
    };
    add("compile", 1, |s| {
        const WHY: &str = "Argument 0 must be a buffer source";
        match s.stage() {
            0 => {
                if let Some(why) = forbids(s, "compile") {
                    return rejected(s, why);
                }
                s.catch_at(2);
                s.run(Machine::WasmOptions, [s.at(SECOND)], FREE, 1)
            }
            1 => match bytes_of(s, s.at(FIRST)) {
                Some(bytes) => {
                    s.catch_no_more();
                    let promise = s.interpreter.new_promise(s.mem);
                    let with = asked(s, "compile", Value::HOLE, s.at(FREE));
                    let given = [promise, Value::name(bytes.0), with];
                    let machine = web(s.interpreter.store).compiles_wasm;
                    tasks::queue(s.interpreter, s.mem, machine, given);
                    Next::Return(promise)
                }
                None => refused(s, "WebAssembly.compile()", WHY),
            },
            _ => {
                let thrown = s.caught();
                rejected(s, thrown)
            }
        }
    });
    add("instantiate", 2, instantiate);
    add("compileStreaming", 2, |s| streams(s, "compileStreaming"));
    add("instantiateStreaming", 2, |s| {
        streams(s, "instantiateStreaming")
    });
}

/// Who asks for a module, a `Row`: the name of the member, the import object where the module is instantiated, else a hole, and the options.
fn asked(s: &mut Step<'_, '_>, member: &str, imports: Value, options: Value) -> Value {
    let name = s.interpreter.store.name(member);
    let row = [Value::name(name.0), imports, options];
    let list = List::default().extend(s.mem, row);
    Row::value(Row::of(s.mem, list))
}

fn rejected(s: &mut Step<'_, '_>, reason: Value) -> Next {
    let promise = s.interpreter.new_promise(s.mem);
    s.interpreter.reject(s.mem, promise, reason);
    Next::Return(promise)
}

/// The error of a module that a policy of the document forbids to compile for this member.
fn forbids(s: &mut Step<'_, '_>, member: &str) -> Option<Value> {
    let directive = security_policy::blocks_wasm(s.interpreter, s.mem)?;
    let (of, why) = (
        Intrinsic::WasmCompileErrorPrototype,
        forbidden(member, &directive),
    );
    Some(s.interpreter.error(s.mem, of, &why))
}

fn refused(s: &mut Step<'_, '_>, member: &str, why: &str) -> Next {
    let error = s.interpreter.type_error(s.mem, &format!("{member}: {why}"));
    rejected(s, error)
}

/// Whether the second argument is no import object.
fn has_no_imports(s: &Step<'_, '_>) -> bool {
    let v = s.at(SECOND);
    v != Value::UNDEFINED && v.as_object().is_none()
}

/// WebAssembly JavaScript Interface §5 instantiate(bytes, importObject, options) and instantiate(moduleObject, importObject). Of a module
/// it is done at once, as by V8.
fn instantiate(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "WebAssembly.instantiate()";
    const THREW: i32 = 1;
    const READ: i32 = 3;
    match s.stage() {
        0 | READ => {}
        THREW => {
            let thrown = s.caught();
            return rejected(s, thrown);
        }
        _ => {
            let promise = s.interpreter.new_promise(s.mem);
            let given = [promise, s.at(FREE), Value::FALSE, Value::FALSE];
            return s.run_last(Machine::Settle, given);
        }
    }
    let given = s.at(FIRST);
    if given.as_object().is_none() {
        let why = "Argument 0 must be a buffer source or a WebAssembly.Module object";
        return refused(s, NAME, why);
    }
    if has_no_imports(s) {
        return refused(s, NAME, "Argument 1 must be an object");
    }
    if let Some(id) = module_of(s.mem, given) {
        s.catch_at(THREW);
        let given = instance_of(s, id, s.at(SECOND), "instantiate");
        return s.run(Machine::Instantiate, given, FREE, THREW + 1);
    }
    if let Some(why) = forbids(s, "instantiate") {
        return rejected(s, why);
    }
    if s.stage() == 0 {
        s.catch_at(THREW);
        return s.run(Machine::WasmOptions, [s.at(THIRD)], FREE, READ);
    }
    s.catch_no_more();
    let Some(bytes) = bytes_of(s, given) else {
        return refused(s, NAME, "Argument 0 must be a buffer source");
    };
    let promise = s.interpreter.new_promise(s.mem);
    let with = asked(s, "instantiate", s.at(SECOND), s.at(FREE));
    let machine = web(s.interpreter.store).compiles_wasm;
    let given = [promise, Value::name(bytes.0), with];
    tasks::queue(s.interpreter, s.mem, machine, given);
    Next::Return(promise)
}

/// The operands of `Machine::Instantiate`.
fn instance_of(s: &Step<'_, '_>, id: u32, imports: Value, member: &str) -> [Value; 4] {
    let above = Intrinsic::WasmInstancePrototype;
    let above = s.interpreter.intrinsic(s.mem, above);
    let name = s.interpreter.store.name(member);
    [
        Value::int(id as i32),
        imports,
        Value::name(name.0),
        Value::object(above),
    ]
}

/// The task: the promise, the bytes as a text of them, and what `asked` made. Of a module that is to be instantiated the promise is
/// settled with both: §5 WebAssemblyInstantiatedSource.
pub fn compiles(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    const THREW: i32 = 2;
    const MADE: i32 = 3;
    let asked = *s.mem.get(s.row(C)).cells;
    let [member, imports, options] = [0, 1, 2].map(|i| asked.get(s.mem, i).expect("all of them"));
    let store = s.interpreter.store;
    let member = text::whole(store, s.mem, member).to_string();
    let settles = |s: &mut Step<'_, '_>, v: Value, is_refused: bool| {
        let given = [s.at(A), v, Value::boolean(is_refused), Value::TRUE];
        s.run_last(Machine::Settle, given)
    };
    match s.stage() {
        0 => {
            let bytes = s.at(B);
            if bytes.as_name().is_none() {
                let bytes = body::bytes(store, s.mem, bytes);
                s.work.charge(bytes.len() as u64 / 64);
                let name = store.intern(renderer_base::Text::Latin1(bytes.into()));
                s.set(B, Value::name(name.0));
            }
            s.to(1)
        }
        1 => {
            s.set(NOW, options);
            let id = match need!(compiled(s, [B, NOW], true)) {
                Ok(id) => id,
                Err(why) => {
                    let is_empty = s.at(B) == Value::name(Name::EMPTY.0);
                    let why = match is_empty && member.ends_with("Streaming") {
                        true => "expected 4 bytes, fell off end @+0",
                        false => &why,
                    };
                    let why = format!("WebAssembly.{member}(): {why}");
                    let of = Intrinsic::WasmCompileErrorPrototype;
                    let error = s.interpreter.error(s.mem, of, &why);
                    return settles(s, error, true);
                }
            };
            let above = Intrinsic::WasmModulePrototype;
            let above = s.interpreter.intrinsic(s.mem, above);
            let module = module_under(s, id, above);
            if imports == Value::HOLE {
                return settles(s, module, false);
            }
            s.set(B, module);
            s.catch_at(THREW);
            let given = instance_of(s, id, imports, &member);
            s.run(Machine::Instantiate, given, NOW, MADE)
        }
        THREW => {
            let thrown = s.caught();
            settles(s, thrown, true)
        }
        _ => {
            let above = s.interpreter.intrinsic(s.mem, Intrinsic::ObjectPrototype);
            let r = s.interpreter.new_object(s.mem, above);
            for (name, cell) in [("module", B), ("instance", NOW)] {
                let (key, v) = (Key::Name(store.name(name)), s.at(cell));
                s.interpreter.define_own(s.mem, r, key, v, PLAIN);
            }
            settles(s, Value::object(r), false)
        }
    }
}

/// WebAssembly Web API §2 compileStreaming(source, options) and instantiateStreaming(source, importObject, options): "Promise resolve" with
/// the source, and what `streamed` does once that is settled.
fn streams(s: &mut Step<'_, '_>, member: &str) -> Next {
    let is_instance = member == "instantiateStreaming";
    if s.stage() == 0 {
        if is_instance && has_no_imports(s) {
            let name = format!("WebAssembly.{member}()");
            return refused(s, &name, "Argument 1 must be an object");
        }
        if let Some(why) = forbids(s, member) {
            return rejected(s, why);
        }
        let of = |of| Value::object(s.interpreter.intrinsic(s.mem, of));
        let (resolve, promise) = (
            of(Intrinsic::PromiseResolve),
            of(Intrinsic::PromiseConstructor),
        );
        return s.call(resolve, promise, &[s.at(FIRST)], FREE, 1);
    }
    if s.stage() == 1 {
        let options = if is_instance { THIRD } else { SECOND };
        s.catch_at(3);
        return s.run(Machine::WasmOptions, [s.at(options)], FREE + 1, 2);
    }
    if s.stage() == 3 {
        let thrown = s.caught();
        return rejected(s, thrown);
    }
    s.catch_no_more();
    let imports = if is_instance {
        s.at(SECOND)
    } else {
        Value::HOLE
    };
    let with = asked(s, member, imports, s.at(FREE + 1));
    let promise = s.interpreter.new_promise(s.mem);
    Row::push(s.mem, Row::at(with), promise);
    let machine = web(s.interpreter.store).streams_wasm;
    let runs = Value::int(Reaction::Runs as i32);
    let reaction = [runs, Value::int(machine.number()), with, Value::HOLE];
    s.interpreter.react(s.mem, s.at(FREE), &reaction);
    Next::Return(promise)
}

/// §2 "compile a potential WebAssembly response" of what the source came to: what `asked` made with the promise behind it, the value, and
/// whether that was thrown.
pub fn streamed(s: &mut Step<'_, '_>) -> Next {
    let promise = s.mem.get(s.row(A)).cells.get(s.mem, 3);
    let promise = promise.expect("the promise behind the others");
    if s.at(C) == Value::TRUE {
        let reason = s.at(B);
        s.interpreter.reject(s.mem, promise, reason);
        return Next::Return(Value::UNDEFINED);
    }
    let response = body::response_of(s.interpreter, s.mem, s.at(B));
    let refusal = match response {
        None => Some(
            "An argument must be provided, which must be a Response or Promise<Response> object",
        ),
        Some(r) => refusal(s, r),
    };
    if let Some(why) = refusal {
        let why = format!("Failed to execute 'compile' on 'WebAssembly': {why}");
        let of = match why.ends_with("module") {
            true => Intrinsic::WasmCompileErrorPrototype,
            false => Intrinsic::TypeErrorPrototype,
        };
        let error = s.interpreter.error(s.mem, of, &why);
        s.interpreter.reject(s.mem, promise, error);
        return Next::Return(Value::UNDEFINED);
    }
    let r = response.expect("looked at above");
    body::compiles(s, r, promise, s.at(A))
}

/// Why a response is not compiled, with Chrome's words and in its order.
fn refusal(s: &mut Step<'_, '_>, r: Ref<body::Response>) -> Option<&'static str> {
    if !body::is_ok(s.mem, r) {
        return Some("HTTP status code is not ok");
    }
    // The type has no parameters.
    let kind = body::kind(s.interpreter.store, s.mem, r).unwrap_or_default();
    if !kind.trim().eq_ignore_ascii_case("application/wasm") {
        return Some("Incorrect response MIME type. Expected 'application/wasm'.");
    }
    let whose = Whose::Response(r);
    if whose.is_taken(s.mem) {
        return Some("Cannot compile WebAssembly.Module from an already read Response");
    }
    let is_empty = whose.body(s.mem) == Value::NULL;
    is_empty.then_some("Empty WebAssembly module")
}
