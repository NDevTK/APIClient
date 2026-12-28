//! ECMAScript's Explicit Resource Management (<https://tc39.es/proposal-explicit-resource-management>): what a scope with `using` and a
//! stack of resources dispose of.

use crate::builtins::{ConstantOf, Native, now, steps, tag};
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, OWN, THIS};
use crate::machine::{self, Early, Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row};
use crate::property::Key;
use crate::realm::Intrinsic::*;
use crate::store::{HIDDEN, Name};
use renderer_heap::{List, Mem, Ref, Value};

/// §2.1.2 DisposeCapability Records, a `Row`: whether something was thrown so far, and what, and whether something is still to be waited for
/// and was already. Behind them stand the DisposableResource Records of §2.1.1.
const THREW: u32 = 0;
const THROWN: u32 = 1;
const NEEDS: u32 = 2;
const WAITED: u32 = 3;
const HEAD: u32 = 4;
/// Each of three cells: the value, its method, and how that is called.
const SIZE: u32 = 3;

/// How the method of a resource is called.
const SYNC: i32 = 0;
const ASYNC: i32 = 1;
/// §2.1.5 GetDisposeMethod ( V, hint ), step 1.b: an `await using` calls the method of a resource that is no asynchronous one.
const WRAPPED: i32 = 2;
/// Of `adopt`: the value is the argument of the function.
const ADOPTED: i32 = 4;

pub const NATIVES: &[Native] = &[
    now(Global, "DisposableStack", 0, |call| {
        if !call.constructs() {
            return Err(call.type_error("Constructor DisposableStack requires 'new'"));
        }
        let row = capability(call.mem);
        call.make_under(Class::DisposableStack, [row])
    })
    .constructor(DisposableStackConstructor, DisposableStackPrototype),
    steps(DisposableStackPrototype, "use", 1, 1, |s| {
        uses(s, SYNCHRONOUS)
    }),
    steps(DisposableStackPrototype, "dispose", 0, 1, |s| {
        if s.stage() == 1 {
            return Next::Return(Value::UNDEFINED);
        }
        let r = need!(this_of(s, SYNCHRONOUS, "dispose"));
        match taken(s, r) {
            Value::NULL => Next::Return(Value::UNDEFINED),
            row => s.run(Machine::Dispose, [row], OWN, 1),
        }
    }),
    steps(DisposableStackPrototype, "adopt", 2, 0, |s| {
        adopts(s, SYNCHRONOUS)
    }),
    steps(DisposableStackPrototype, "defer", 1, 0, |s| {
        defers(s, SYNCHRONOUS)
    }),
    steps(DisposableStackPrototype, "move", 0, 0, |s| {
        moves(s, SYNCHRONOUS)
    }),
    steps(DisposableStackPrototype, "disposed", 0, 0, |s| {
        is_disposed(s, SYNCHRONOUS)
    })
    .getter(),
    now(Global, "AsyncDisposableStack", 0, |call| {
        if !call.constructs() {
            return Err(call.type_error("Constructor AsyncDisposableStack requires 'new'"));
        }
        let row = capability(call.mem);
        call.make_under(Class::AsyncDisposableStack, [row])
    })
    .constructor(
        AsyncDisposableStackConstructor,
        AsyncDisposableStackPrototype,
    ),
    steps(AsyncDisposableStackPrototype, "use", 1, 1, |s| {
        uses(s, ASYNCHRONOUS)
    }),
    steps(
        AsyncDisposableStackPrototype,
        "disposeAsync",
        0,
        3,
        dispose_async,
    ),
    steps(AsyncDisposableStackPrototype, "adopt", 2, 0, |s| {
        adopts(s, ASYNCHRONOUS)
    }),
    steps(AsyncDisposableStackPrototype, "defer", 1, 0, |s| {
        defers(s, ASYNCHRONOUS)
    }),
    steps(AsyncDisposableStackPrototype, "move", 0, 0, |s| {
        moves(s, ASYNCHRONOUS)
    }),
    steps(AsyncDisposableStackPrototype, "disposed", 0, 0, |s| {
        is_disposed(s, ASYNCHRONOUS)
    })
    .getter(),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (
        DisposableStackPrototype,
        "@@dispose",
        super::Constant::Same(DisposableStackPrototype, "dispose"),
        HIDDEN,
    ),
    (
        AsyncDisposableStackPrototype,
        "@@asyncDispose",
        super::Constant::Same(AsyncDisposableStackPrototype, "disposeAsync"),
        HIDDEN,
    ),
    tag(DisposableStackPrototype, "DisposableStack"),
    tag(AsyncDisposableStackPrototype, "AsyncDisposableStack"),
];

/// The class of a stack, its name, and how it calls what is given to it as a function.
type Stack = (Class, &'static str, i32);
const SYNCHRONOUS: Stack = (Class::DisposableStack, "DisposableStack", SYNC);
const ASYNCHRONOUS: Stack = (Class::AsyncDisposableStack, "AsyncDisposableStack", ASYNC);

/// §2.1.3 NewDisposeCapability ( ).
pub fn capability(mem: &mut Mem) -> Value {
    let head = [Value::FALSE, Value::UNDEFINED, Value::FALSE, Value::FALSE];
    let list = List::default().extend(mem, head);
    Row::value(Row::of(mem, list))
}

fn cell(mem: &Mem, row: Ref<Row>, at: u32) -> Value {
    let v = mem.get(row).cells.get(mem, at);
    v.expect("a capability has its head and whole resources")
}

fn set(mem: &mut Mem, row: Ref<Row>, at: u32, v: Value) {
    let cells = *mem.get(row).cells;
    cells.set(mem, at, v);
}

fn put(mem: &mut Mem, row: Ref<Row>, value: Value, method: Value, how: i32) {
    for v in [value, method, Value::int(how)] {
        Row::push(mem, row, v);
    }
}

/// What was thrown while the capability's resources were disposed of, or before: §2.1.8 DisposeResources ( disposeCapability, completion ),
/// step 3.e.iii.
pub fn threw(interpreter: &mut Interpreter<'_>, mem: &mut Mem, capability: Value, thrown: Value) {
    let row = Row::at(capability);
    let mut now = thrown;
    if cell(mem, row, THREW) == Value::TRUE {
        let text = "An error was suppressed during disposal";
        now = interpreter.error(mem, SuppressedErrorPrototype, text);
        let (r, before) = (now.as_object().expect("an error"), cell(mem, row, THROWN));
        interpreter.define_own(mem, r, Key::Name(Name::ERROR_OF), thrown, HIDDEN);
        interpreter.define_own(mem, r, Key::Name(Name::SUPPRESSED), before, HIDDEN);
    }
    set(mem, row, THREW, Value::TRUE);
    set(mem, row, THROWN, now);
}

/// §2.1.4 AddDisposableResource ( disposeCapability, V, hint ): the capability, the value and whether it is waited for. The result is the
/// capability.
pub fn add(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, OWN};
    let (v, waits) = (s.at(B), s.at(C) == Value::TRUE);
    let how = match s.stage() {
        0 => {
            if v == Value::UNDEFINED || v == Value::NULL {
                if waits {
                    let row = Row::at(s.at(A));
                    put(s.mem, row, Value::UNDEFINED, Value::UNDEFINED, ASYNC);
                }
                return Next::Return(s.at(A));
            }
            if v.as_object().is_none() {
                return s.type_error("An object is expected with `using` declarations");
            }
            return match waits {
                true => s.get_name(v, Name::ASYNC_DISPOSE, OWN, 1),
                false => s.get_name(v, Name::DISPOSE, OWN, 2),
            };
        }
        1 if matches!(s.at(OWN), Value::UNDEFINED | Value::NULL) => {
            return s.get_name(v, Name::DISPOSE, OWN, 2);
        }
        1 => ASYNC,
        _ if waits => WRAPPED,
        _ => SYNC,
    };
    let method = s.at(OWN);
    if !crate::operate::is_callable(s.mem, method) {
        let name = if how == ASYNC {
            "asyncDispose"
        } else {
            "dispose"
        };
        return s.type_error(&format!("Symbol(Symbol.{name}) is not a function"));
    }
    let row = Row::at(s.at(A));
    put(s.mem, row, v, method, how);
    Next::Return(s.at(A))
}

/// §2.1.8 DisposeResources ( disposeCapability, completion ), until something is to be waited for, which is the result: it goes on where the
/// machine runs again. At the end the result is a hole, or what the completion threw is thrown.
pub fn dispose(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, OWN};
    const HOW: usize = OWN + 1;
    let row = Row::at(s.at(A));
    let waits = |s: &mut Step<'_, '_>| {
        let is_due = cell(s.mem, row, NEEDS) == Value::TRUE;
        set(s.mem, row, NEEDS, Value::FALSE);
        is_due && cell(s.mem, row, WAITED) == Value::FALSE
    };
    match s.stage() {
        0 => {
            let count = s.mem.get(row).cells.len();
            if count == HEAD {
                if waits(s) {
                    return Next::Return(Value::UNDEFINED);
                }
                return match cell(s.mem, row, THREW) {
                    Value::TRUE => Next::Throw(cell(s.mem, row, THROWN)),
                    _ => Next::Return(Value::HOLE),
                };
            }
            let last = count - SIZE;
            let [value, method, how] = [0, 1, 2].map(|i| cell(s.mem, row, last + i));
            let number = how.as_int().expect("how its method is called");
            if number & ASYNCS == 0 && waits(s) {
                return Next::Return(Value::UNDEFINED);
            }
            let cells = std::mem::take(&mut s.mem.edit(row).cells);
            s.mem.edit(row).cells = cells.cut(s.mem, last);
            if method == Value::UNDEFINED {
                set(s.mem, row, NEEDS, Value::TRUE);
                return Next::More;
            }
            s.set(HOW, how);
            s.catch_at(2);
            match number & ADOPTED == 0 {
                true => s.call(method, value, &[], OWN, 1),
                false => s.call(method, Value::UNDEFINED, &[value], OWN, 1),
            }
        }
        1 => {
            s.catch_no_more();
            let how = s.number(HOW) as i32;
            if how & ASYNCS == 0 {
                return s.to(0);
            }
            set(s.mem, row, WAITED, Value::TRUE);
            Next::Return(match how & WRAPPED == 0 {
                true => s.at(OWN),
                false => Value::UNDEFINED,
            })
        }
        _ => {
            let thrown = s.caught();
            if s.number(HOW) as i32 & WRAPPED != 0 {
                set(s.mem, row, WAITED, Value::TRUE);
                let promise = s.interpreter.new_promise(s.mem);
                s.interpreter.reject(s.mem, promise, thrown);
                return Next::Return(promise);
            }
            let of = s.at(A);
            threw(s.interpreter, s.mem, of, thrown);
            s.to(0)
        }
    }
}

const ASYNCS: i32 = ASYNC | WRAPPED;

fn this_of(s: &mut Step<'_, '_>, stack: Stack, method: &str) -> Early<Ref<Object>> {
    let (class, name, _) = stack;
    let r = s.at(THIS).as_object();
    if let Some(r) = r.filter(|r| s.mem.get(*r).is(class)) {
        return Ok(r);
    }
    let v = s.show(s.at(THIS));
    let get = if method == "disposed" { "get " } else { "" };
    Err(s.type_error(&format!(
        "Method {get}{name}.prototype.{method} called on incompatible receiver {v}"
    )))
}

/// The capability of a stack that is not disposed of yet.
fn open(s: &mut Step<'_, '_>, stack: Stack, method: &str) -> Early<Value> {
    let r = this_of(s, stack, method)?;
    match s.mem.get(r).own_cell(0) {
        Value::NULL => {
            let name = stack.1;
            Err(s.error(
                ReferenceErrorPrototype,
                &format!(
                    "Cannot call {name}.prototype.{method} on an already-disposed DisposableStack"
                ),
            ))
        }
        row => Ok(row),
    }
}

/// Takes the capability of a stack, which is disposed of from then on. Null where it is already.
fn taken(s: &mut Step<'_, '_>, r: Ref<Object>) -> Value {
    let row = s.mem.get(r).own_cell(0);
    s.mem.edit(r).set_own_cell(0, Value::NULL);
    row
}

/// §12.3.3.4 DisposableStack.prototype.use( value ) and §12.4.3.5 of the asynchronous one.
fn uses(s: &mut Step<'_, '_>, stack: Stack) -> Next {
    if s.stage() == 1 {
        return Next::Return(s.frame[A]);
    }
    let row = need!(open(s, stack, "use"));
    let waits = Value::boolean(stack.2 == ASYNC);
    s.run(Machine::AddResource, [row, s.at(A), waits], OWN, 1)
}

/// §12.3.3.1 DisposableStack.prototype.adopt( value, onDispose ).
fn adopts(s: &mut Step<'_, '_>, stack: Stack) -> Next {
    let row = Row::at(need!(open(s, stack, "adopt")));
    let method = need!(s.callable(s.frame[B]));
    put(s.mem, row, s.frame[A], method, stack.2 | ADOPTED);
    Next::Return(s.frame[A])
}

/// §12.3.3.2 DisposableStack.prototype.defer( onDispose ).
fn defers(s: &mut Step<'_, '_>, stack: Stack) -> Next {
    let row = Row::at(need!(open(s, stack, "defer")));
    let method = need!(s.callable(s.frame[A]));
    put(s.mem, row, Value::UNDEFINED, method, stack.2);
    Next::Return(Value::UNDEFINED)
}

/// §12.3.3.5 DisposableStack.prototype.move().
fn moves(s: &mut Step<'_, '_>, stack: Stack) -> Next {
    let row = need!(open(s, stack, "move"));
    let r = s.object(THIS);
    taken(s, r);
    let above = match stack.2 {
        SYNC => DisposableStackPrototype,
        _ => AsyncDisposableStackPrototype,
    };
    let above = s.interpreter.intrinsic(s.mem, above);
    let made = s.interpreter.object_of(s.mem, stack.0, above, &[row]);
    Next::Return(Value::object(made))
}

/// §12.3.3.3 get DisposableStack.prototype.disposed.
fn is_disposed(s: &mut Step<'_, '_>, stack: Stack) -> Next {
    let r = need!(this_of(s, stack, "disposed"));
    let is = s.mem.get(r).own_cell(0) == Value::NULL;
    s.return_boolean(is)
}

/// §12.4.3.3 AsyncDisposableStack.prototype.disposeAsync().
fn dispose_async(s: &mut Step<'_, '_>) -> Next {
    const PROMISE: usize = OWN;
    const OF: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    match s.stage() {
        0 => {
            let promise = s.interpreter.new_promise(s.mem);
            s.set(PROMISE, promise);
            let r = s.at(THIS).as_object();
            let Some(r) = r.filter(|r| s.mem.get(*r).is(Class::AsyncDisposableStack)) else {
                s.catch_at(4);
                return s.type_error("Receiver is not an AsyncDisposableStack");
            };
            match taken(s, r) {
                Value::NULL => s.give(NOW, Value::HOLE, 2),
                row => s.give(OF, row, 1),
            }
        }
        1 => {
            s.catch_at(4);
            s.run(Machine::Dispose, [s.at(OF)], NOW, 2)
        }
        2 if s.at(NOW) == Value::HOLE => {
            s.catch_no_more();
            let given = [s.at(PROMISE), Value::UNDEFINED, Value::FALSE];
            s.run(Machine::Settle, given, NOW, 5)
        }
        2 => {
            s.catch_at(3);
            s.wait(NOW, s.at(PROMISE), 1)
        }
        3 => {
            let (thrown, of) = (s.caught(), s.at(OF));
            threw(s.interpreter, s.mem, of, thrown);
            s.to(1)
        }
        4 => {
            let (thrown, promise) = (s.caught(), s.at(PROMISE));
            s.interpreter.reject(s.mem, promise, thrown);
            s.to(5)
        }
        _ => Next::Return(s.at(PROMISE)),
    }
}
