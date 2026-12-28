//! Calls between JavaScript and WebAssembly, and between instances: WebAssembly JavaScript Interface §5.6 "Exported Functions".

use super::aggregate;
use super::js_string::{self, Gives};
use super::{Activation, Exception, Function, Global, Memory, Rest, run};
use crate::builtins::{Native, Role, atomics, steps};
use crate::bytes::{Bytes, Element};
use crate::call::Args;
use crate::convert::Unary;
use crate::interpret::Interpreter;
use crate::machine::{self, A, B, C, D, Machine, Next, Step, native};
use crate::object::{Class, ObjectValue, tag};
use crate::property::Key;
use crate::realm::Intrinsic;
use crate::store::{CONFIGURABLE, Name};
use renderer_heap::{List, Mem, Record, Ref, Value};
use renderer_wasm::{Builtin, Composite, Heap, Signature, Type, Types};

/// The function that a script has for one of an instance.
pub const NATIVE: Native =
    steps(Intrinsic::Global, "wasm function", 0, 7, called).role(Role::Loose);

/// The function that is behind one that a script has, if it is of WebAssembly.
pub fn exported(mem: &Mem, v: Value) -> Option<Ref<Function>> {
    let of = mem.get(v.as_object()?);
    let of = Some(of).filter(|of| of.is(Class::Native))?;
    let with = of.own_cell(1).as_handle::<{ tag::STATE }, Function>()?;
    (mem.kind_of(with) == Function::KIND).then_some(with)
}

impl Interpreter<'_> {
    /// WebAssembly JavaScript Interface §5.6 "a new Exported Function", or the one that it is already.
    pub fn function_for(&mut self, mem: &mut Mem, r: Ref<Function>) -> Value {
        let of = mem.get(r);
        if of.object != Value::HOLE {
            return of.object;
        }
        let (index, instance) = (of.index, of.instance);
        let home = (self.realm, self.is_inner);
        if let Some(instance) = instance.some() {
            self.realm = mem.get(instance).realm;
            self.is_inner = mem.get(self.realm).is_inner != 0;
        }
        let new = self.loose(mem, "wasm function", Function::value(r));
        (self.realm, self.is_inner) = home;
        let object = new.as_object().expect("just made");
        let count = Function::signature(mem, self.store, r).params.len() as i32;
        let name = self.store.name(&index.to_string());
        for (key, v) in [
            (Name::LENGTH, Value::int(count)),
            (Name::NAME, Value::name(name.0)),
        ] {
            self.define_own(mem, object, Key::Name(key), v, CONFIGURABLE);
        }
        mem.edit(r).object = new;
        new
    }
}

const NO_VALUE: &str = "type incompatibility when transforming from/to JS";

/// How a script has the values of a type that is a number.
fn element(of: Type) -> Element {
    match of {
        Type::I32 => Element::Int32,
        Type::I64 => Element::BigInt64,
        Type::F32 => Element::Float32,
        Type::F64 => Element::Float64,
        Type::V128 | Type::Ref(..) => unreachable!("no script has a number of the type"),
    }
}

/// How a value lies that is of the type's own kind.
pub fn bits(mem: &Mem, of: Type, v: Value) -> u64 {
    element(of).bits(mem, v)
}

/// WebAssembly JavaScript Interface §5.6 ToJSValue, of a number or a reference.
pub fn shown(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Type,
    number: u64,
    reference: Value,
) -> Value {
    match of {
        Type::Ref(..) => aggregate::shown(interpreter, mem, reference),
        _ => element(of).value(mem, number),
    }
}

/// Where a value of WebAssembly goes that a script gives.
#[derive(Clone, Copy)]
pub enum Into {
    /// A register of the activation, by its number in its row.
    Register(Ref<Activation>, u32),
    Global(Ref<Global>),
    /// A value of an exception, by its number in its row.
    Exception(Ref<Exception>, u32),
}

impl Into {
    fn number(self, mem: &mut Mem, bits: u64) {
        match self {
            Into::Register(r, at) => mem.get(r).numbers.set(mem, at, bits),
            Into::Global(r) => mem.edit(r).number = bits,
            Into::Exception(r, at) => mem.get(r).numbers.set(mem, at, bits),
        }
    }

    fn reference(self, mem: &mut Mem, v: Value) {
        match self {
            Into::Register(r, at) => mem.get(r).references.set(mem, at, v),
            Into::Global(r) => mem.edit(r).reference = v,
            Into::Exception(r, at) => mem.get(r).references.set(mem, at, v),
        }
    }
}

/// §5.6 ToWebAssemblyValue ( v, type ) for a type that is a reference, or V8's words for why the value is none.
pub fn reference(mem: &Mem, types: &Types, of: Type, v: Value) -> Result<Value, &'static str> {
    let Type::Ref(heap, may_be_null) = of else {
        unreachable!("a number is no reference");
    };
    if v == Value::NULL && may_be_null && of.is_open() {
        return Ok(v);
    }
    // What stands for the object of a script's in WebAssembly: a function, a structure or an array.
    let behind = aggregate::behind(mem, v);
    let is_function = matches!(heap, Heap::Func | Heap::NoFunc)
        || matches!(heap, Heap::Of(number) if matches!(types.kind(number), Composite::Func(_)));
    let made = match heap {
        _ if is_function => exported(mem, v).map(Function::value),
        Heap::Extern | Heap::Any if v == Value::NULL => {
            return Err("null is not allowed for a non-nullable type");
        }
        Heap::Extern => return Ok(behind.unwrap_or(v)),
        Heap::Any => return Ok(aggregate::small(v).or(behind).unwrap_or(v)),
        // No script has a value of theirs, null neither.
        Heap::Exn if v == Value::NULL && may_be_null => return Err("invalid type (ref null exn)"),
        Heap::Exn => return Err("invalid type (ref exn)"),
        Heap::NoExn if v == Value::NULL && may_be_null => {
            return Err("invalid type (ref null noexn)");
        }
        Heap::NoExn => return Err("invalid type (ref noexn)"),
        _ => aggregate::small(v).or(behind),
    };
    let wants = Type::Ref(heap, false);
    if let Some(made) = made.filter(|made| aggregate::tests(mem, types, *made, wants)) {
        return Ok(made);
    }
    Err(match heap {
        Heap::Eq => {
            "eqref object must be null (if nullable), or a wasm i31 object, or a Number that fits in i31ref range"
        }
        Heap::I31 => {
            "i31ref object must be null (if nullable) or a wasm i31 object or a Number that fits in i31ref range"
        }
        Heap::Func => "function-typed object must be null (if nullable) or a Wasm function object",
        Heap::Struct => "structref object must be null (if nullable) or a wasm struct",
        Heap::Array => "arrayref object must be null (if nullable) or a wasm array",
        Heap::NoFunc | Heap::NoExtern | Heap::None => "only null allowed for null types",
        _ if is_function => "assigned exported function has to be a subtype of the expected type",
        _ => "object is not a subtype of expected type",
    })
}

/// §5.6 ToWebAssemblyValue where that needs no code of the page. Whether it does not.
fn gives(mem: &mut Mem, types: &Types, into: Into, of: Type, v: Value) -> bool {
    match of {
        Type::I32 | Type::F32 | Type::F64 if v.as_number().is_some() => {
            let bits = element(of).bits(mem, v);
            into.number(mem, bits);
        }
        Type::Ref(..) => match reference(mem, types, of, v) {
            Ok(v) => into.reference(mem, v),
            Err(_) => return false,
        },
        _ => return false,
    }
    true
}

/// The machine that does the rest of it: the value, the number of the type, and what it goes into with the register.
pub fn give(s: &mut Step<'_, '_>) -> Next {
    let of = Type::of_number(s.at(B).as_int().expect("a type's number") as u32);
    let holder = s.at(C);
    let kind = holder.as_handle::<{ tag::STATE }, Global>();
    let kind = s
        .mem
        .kind_of(kind.expect("the record of what it goes into"));
    let into = match s.at(D).as_int() {
        Some(at) if kind == Exception::KIND => Into::Exception(Exception::at(holder), at as u32),
        Some(at) => Into::Register(Activation::at(holder), at as u32),
        None => Into::Global(Global::at(holder)),
    };
    if s.stage() == 0 {
        match of {
            Type::I32 | Type::F32 | Type::F64 => return s.convert(Unary::Number, A, 1),
            Type::I64 => return s.convert(Unary::BigInt, A, 1),
            Type::V128 | Type::Ref(..) => return s.type_error(NO_VALUE),
        }
    }
    let v = s.at(A);
    if of == Type::I64 {
        let bits = element(of).bits(s.mem, v);
        into.number(s.mem, bits);
    } else {
        let is_done = gives(s.mem, &s.interpreter.store.wasm.types, into, of, v);
        debug_assert!(is_done, "a value of the type");
    }
    Next::Return(Value::UNDEFINED)
}

/// Puts a value there, and goes on at the stage.
pub fn give_to(s: &mut Step<'_, '_>, v: Value, of: Type, into: Into, then: i32) -> Next {
    if gives(s.mem, &s.interpreter.store.wasm.types, into, of, v) {
        return s.to(then);
    }
    let of = Value::int(of.number() as i32);
    let (holder, at) = match into {
        Into::Register(r, at) => (Activation::value(r), Value::int(at as i32)),
        Into::Global(r) => (Global::value(r), Value::HOLE),
        Into::Exception(r, at) => (Exception::value(r), Value::int(at as i32)),
    };
    s.run(
        Machine::GiveWasm,
        [v, of, holder, at],
        machine::cell::INTO.into(),
        then,
    )
}

/// The register behind this one, by the row that the type is of, beside the row's number.
pub fn places(of: &[Type], at: [u32; 2]) -> impl Iterator<Item = (Type, u32)> {
    let mut next = at;
    of.iter().map(move |of| {
        let next = &mut next[usize::from(of.is_reference())];
        let at = *next;
        *next += of.width();
        (*of, at)
    })
}

/// The cells and the stages of a machine that runs an activation.
struct Runs {
    /// The activation, behind it that of a function that was called or what JavaScript returned, then the register of each row that
    /// arguments and results stand from, the function called, and how many results are converted.
    own: usize,
}
const CHILD: usize = 1;
const NUMBERS: usize = 2;
const REFERENCES: usize = 3;
const CALLED: usize = 4;
const INDEX: usize = 5;
pub const RUNS: i32 = -1;
const CAME_BACK: i32 = -2;
const GAVE: i32 = -3;
const LISTED: i32 = -4;
/// What was called threw.
const THREW: i32 = -5;
/// It stood still.
const WAITED: i32 = -6;
/// A builtin had something done before.
const PREPARED: i32 = -7;

/// The bytes of a memory of the instance that an activation is of.
fn memory_of(mem: &Mem, r: Ref<Activation>, which: u32) -> Ref<Bytes> {
    let memories = &mem.get(mem.get(r).instance).memories;
    let memory = memories.get(mem, which).expect("validation saw it");
    mem.get(Memory::at(memory)).bytes
}

/// Goes on with the activation in the cell `own`, at its own stages. None once it has returned.
pub fn execute(s: &mut Step<'_, '_>, own: usize) -> Option<Next> {
    let of = Runs { own };
    match s.stage() {
        RUNS => of.run(s),
        CAME_BACK => Some(of.came_back(s)),
        GAVE => of.gave(s),
        LISTED => of.listed(s),
        THREW => Some(of.threw(s)),
        WAITED => Some(of.waited(s)),
        PREPARED => {
            let (function, at) = (Function::at(s.frame[own + CALLED]), of.at(s));
            of.call(s, function, at)
        }
        stage => unreachable!("no stage of a call: {stage}"),
    }
}

impl Runs {
    fn activation(&self, s: &Step<'_, '_>) -> Ref<Activation> {
        Activation::at(s.frame[self.own])
    }

    fn at(&self, s: &Step<'_, '_>) -> [u32; 2] {
        [NUMBERS, REFERENCES].map(|cell| s.number(self.own + cell) as u32)
    }

    fn run(&self, s: &mut Step<'_, '_>) -> Option<Next> {
        let r = self.activation(s);
        let store = s.interpreter.store;
        if s.mem.get(r).instance.is_none() {
            // It is a call of what the function in the cell stands for.
            let function = Function::at(s.frame[self.own + CALLED]);
            return self.call(s, function, [0, 0]);
        }
        let may_wait = s.mem.get(s.interpreter.path).can_suspend != 0;
        let window = &mut s.interpreter.registers;
        Some(match run(s.mem, store, window, r, may_wait, s.work) {
            Rest::Work => Next::More,
            Rest::Returned => return None,
            Rest::Trap(trap) => {
                let of = Intrinsic::WasmRuntimeErrorPrototype;
                Next::Throw(s.interpreter.error_of_wasm(s.mem, of, trap.words()))
            }
            Rest::Throws(exception) => Next::Throw(s.interpreter.thrown_by_wasm(s.mem, exception)),
            Rest::Deep => Next::Throw(s.interpreter.too_deep(s.mem)),
            Rest::Calls { function, at } => return self.call(s, function, at),
            Rest::Notifies {
                memory,
                at,
                count,
                to,
            } => {
                let place = (memory_of(s.mem, r, memory), at);
                let woken = atomics::wake(s, place, count.into());
                s.mem.get(r).numbers.set(s.mem, to, woken.into());
                Next::More
            }
            Rest::Waits {
                memory,
                at,
                most,
                to,
            } => {
                let place = (memory_of(s.mem, r, memory), at);
                let most = if most < 0 {
                    f64::INFINITY
                } else {
                    most as f64 / 1e6
                };
                let waiter = atomics::begins(s.interpreter, s.mem, place, most, Value::HOLE);
                s.set_number(self.own + NUMBERS, to.into());
                s.set(self.own + CHILD, waiter);
                atomics::stands_still(s, waiter, machine::cell::INTO.into(), WAITED)
            }
        })
    }

    /// The threads proposal, memory.atomic.wait, for one that waits no more.
    fn waited(&self, s: &mut Step<'_, '_>) -> Next {
        let is_woken = atomics::end_of(s.mem, s.frame[self.own + CHILD]) == atomics::End::Woken;
        let numbers = *s.mem.get(self.activation(s)).numbers;
        let how = if is_woken { 0 } else { 2 };
        numbers.set(s.mem, s.number(self.own + NUMBERS) as u32, how);
        s.set(self.own + CHILD, Value::HOLE);
        s.to(RUNS)
    }

    /// WebAssembly JavaScript Interface §5.6 "run a host function", for one that threw: the instance goes on with that where it called.
    fn threw(&self, s: &mut Step<'_, '_>) -> Next {
        let v = s.caught();
        s.set(self.own + CHILD, Value::HOLE);
        let Some(exception) = s.interpreter.exception_of(s.mem, v) else {
            return Next::Throw(v);
        };
        let r = self.activation(s);
        s.mem.edit(r).thrown = Exception::value(exception);
        s.to(RUNS)
    }

    fn call(&self, s: &mut Step<'_, '_>, function: Ref<Function>, at: [u32; 2]) -> Option<Next> {
        let store = s.interpreter.store;
        let r = self.activation(s);
        let caller = s.mem.get(r).instance.some();
        if caller.is_some_and(|of| store.compiled(s.mem.get(of).module).catches) {
            s.catch_at(THREW);
        }
        s.set_number(self.own + NUMBERS, at[0].into());
        s.set_number(self.own + REFERENCES, at[1].into());
        s.set(self.own + CALLED, Function::value(function));
        let signature = Function::signature(s.mem, store, function);
        s.work.charge(1 + signature.params.len() as u64);
        if !s.mem.get(function).instance.is_none() {
            let child = Activation::new(s.mem, store, function);
            copy(s.mem, &signature.params, (r, at), (child, [0, 0]));
            s.set(self.own + CHILD, Activation::value(child));
            let given = [Activation::value(child)];
            return Some(s.run(
                Machine::RunWasm,
                given,
                machine::cell::INTO.into(),
                CAME_BACK,
            ));
        }
        if let Some(builtin) = s.mem.get(function).builtin.checked_sub(1) {
            return self.applies(s, Builtin::of(builtin), signature, (r, at));
        }
        if is_closed(signature) {
            return Some(s.type_error(NO_VALUE));
        }
        let values = values(s, &signature.params, r, at);
        let (callee, arguments) = (s.mem.get(function).callee, Args::of_slice(s.mem, &values));
        s.set_number(self.own + INDEX, 0.0);
        Some(s.call_with(callee, Value::UNDEFINED, arguments, self.own + CHILD, GAVE))
    }

    /// A call of a builtin, whose result stands where its arguments did.
    fn applies(
        &self,
        s: &mut Step<'_, '_>,
        builtin: Builtin,
        signature: &Signature,
        (r, at): Registers,
    ) -> Option<Next> {
        let (numbers, references) = (*s.mem.get(r).numbers, *s.mem.get(r).references);
        let given = places(&signature.params, at).map(|(of, at)| {
            let v = match of.is_reference() {
                true => references.get(s.mem, at),
                false => numbers.get(s.mem, at).map(|v| Value::int(v as i32)),
            };
            v.expect("a register of the frame")
        });
        let given: Vec<Value> = given.collect();
        let of = Intrinsic::WasmRuntimeErrorPrototype;
        let why = match js_string::applies(s, builtin, &given, PREPARED) {
            Err(next) => return Some(next),
            Ok(Gives::Value(v)) => {
                if signature.results[0].is_reference() {
                    references.set(s.mem, at[1], v);
                } else {
                    let v = v.as_int().expect("an integer");
                    numbers.set(s.mem, at[0], v as u32 as u64);
                }
                return self.is_back(s);
            }
            Ok(Gives::Traps(trap)) => trap.words().to_owned(),
            Ok(Gives::NoCodePoint(code)) => format!("Invalid code point {code}"),
        };
        Some(Next::Throw(s.interpreter.error_of_wasm(s.mem, of, &why)))
    }

    fn came_back(&self, s: &mut Step<'_, '_>) -> Next {
        let function = Function::at(s.frame[self.own + CALLED]);
        let signature = Function::signature(s.mem, s.interpreter.store, function);
        let child = Activation::at(s.frame[self.own + CHILD]);
        let into = (self.activation(s), self.at(s));
        copy(s.mem, &signature.results, (child, [0, 0]), into);
        s.set(self.own + CHILD, Value::HOLE);
        s.catch_no_more();
        s.to(RUNS)
    }

    /// Where it goes on once the results are there.
    fn is_back(&self, s: &mut Step<'_, '_>) -> Option<Next> {
        if s.mem.get(self.activation(s)).instance.is_none() {
            return None;
        }
        s.catch_no_more();
        Some(s.to(RUNS))
    }

    /// WebAssembly JavaScript Interface §5.6 "run a host function": what the function of JavaScript returned.
    fn gave(&self, s: &mut Step<'_, '_>) -> Option<Next> {
        let function = Function::at(s.frame[self.own + CALLED]);
        let signature = Function::signature(s.mem, s.interpreter.store, function);
        let v = s.at(self.own + CHILD);
        match signature.results.len() {
            0 => self.is_back(s),
            1 if s.number(self.own + INDEX) == 1.0 => self.is_back(s),
            1 => {
                s.set_number(self.own + INDEX, 1.0);
                let of = signature.results[0];
                let at = self.at(s)[usize::from(of.is_reference())];
                let into = Into::Register(self.activation(s), at);
                Some(give_to(s, v, of, into, GAVE))
            }
            _ => {
                if v.as_object().is_none() {
                    return Some(s.type_error("multi-return value must be iterable"));
                }
                let list = s.array(List::default());
                s.set(self.own + CHILD, list);
                let into = machine::cell::INTO.into();
                Some(s.run(Machine::AppendAll, [list, v], into, LISTED))
            }
        }
    }

    fn listed(&self, s: &mut Step<'_, '_>) -> Option<Next> {
        let function = Function::at(s.frame[self.own + CALLED]);
        let signature = Function::signature(s.mem, s.interpreter.store, function);
        let list = s.interpreter.list_of(s.mem, s.object(self.own + CHILD));
        let count = signature.results.len();
        if list.len() as usize != count {
            return Some(s.type_error("multi-return length mismatch"));
        }
        let index = s.number(self.own + INDEX) as usize;
        if index == count {
            return self.is_back(s);
        }
        s.set_number(self.own + INDEX, index as f64 + 1.0);
        let v = list.get(s.mem, index as u32).expect("as many as asked");
        let mut all = places(&signature.results, self.at(s));
        let (of, at) = all.nth(index).expect("as many");
        let into = Into::Register(self.activation(s), at);
        Some(give_to(s, v, of, into, LISTED))
    }
}

/// The values of these types that stand in the registers from there on.
fn values(s: &mut Step<'_, '_>, of: &[Type], r: Ref<Activation>, at: [u32; 2]) -> Vec<Value> {
    let (numbers, references) = (*s.mem.get(r).numbers, *s.mem.get(r).references);
    let all = places(of, at).map(|(of, at)| {
        let number = numbers.get(s.mem, at).filter(|_| !of.is_reference());
        let reference = references.get(s.mem, at).filter(|_| of.is_reference());
        let (number, reference) = (number.unwrap_or(0), reference.unwrap_or(Value::NULL));
        shown(s.interpreter, s.mem, of, number, reference)
    });
    all.collect()
}

/// Whether no script can call the function or be called as it: none has a value of one of its types.
fn is_closed(of: &Signature) -> bool {
    of.params
        .iter()
        .chain(&of.results[..])
        .any(|of| !of.is_open())
}

type Registers = (Ref<Activation>, [u32; 2]);

fn copy(mem: &mut Mem, of: &[Type], (from, at): Registers, (into, to): Registers) {
    for ((of, at), (_, to)) in places(of, at).zip(places(of, to)) {
        if of.is_reference() {
            let v = mem.get(from).references.get(mem, at);
            let row = *mem.get(into).references;
            row.set(mem, to, v.expect("a register of the frame"));
        } else {
            for i in 0..of.width() {
                let v = mem.get(from).numbers.get(mem, at + i);
                let row = *mem.get(into).numbers;
                row.set(mem, to + i, v.expect("a register of the frame"));
            }
        }
    }
}

/// `Machine::RunWasm`: the activation in the first cell, to its end.
pub fn runs(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        s.set(machine::OWN, s.frame[A]);
        s.enter(RUNS);
    }
    execute(s, machine::OWN).unwrap_or(Next::Return(Value::UNDEFINED))
}

/// WebAssembly JavaScript Interface §5.6 "call an Exported Function".
fn called(s: &mut Step<'_, '_>) -> Next {
    const OWN: usize = native::OWN;
    let store = s.interpreter.store;
    let callee = s.mem.get(s.object(native::CALLEE)).own_cell(1);
    let function = Function::at(callee);
    let signature = Function::signature(s.mem, store, function);
    if s.stage() >= 0 {
        if is_closed(signature) {
            return s.type_error(NO_VALUE);
        }
        if s.stage() == 0 {
            let r = Activation::new(s.mem, store, function);
            s.set(OWN, Activation::value(r));
            s.set(OWN + CALLED, callee);
            s.work.charge(1);
        }
        let from = s.stage() as usize;
        let params = places(&signature.params, [0, 0]).enumerate().skip(from);
        for (i, (of, at)) in params {
            let into = Into::Register(Activation::at(s.frame[OWN]), at);
            let v = s.argument(i);
            if !gives(s.mem, &store.wasm.types, into, of, v) {
                return give_to(s, v, of, into, i as i32 + 1);
            }
        }
        s.enter(RUNS);
    }
    if let Some(next) = execute(s, OWN) {
        return next;
    }
    let results = values(s, &signature.results, Activation::at(s.frame[OWN]), [0, 0]);
    Next::Return(match results[..] {
        [] => Value::UNDEFINED,
        [one] => one,
        _ => {
            let list = List::default().extend(s.mem, results);
            s.array(list)
        }
    })
}
