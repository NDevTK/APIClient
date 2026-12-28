//! ECMAScript §20.5 Error Objects.

use crate::builtins::{Constant, ConstantOf, Native, Role, now, steps};
use crate::convert::Unary;
use crate::machine::native::{A, B, C, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row, flag};
use crate::operate;
use crate::property::Key;
use crate::realm::Intrinsic::*;
use crate::store::{HIDDEN, Name, PLAIN};
use crate::text;
use crate::trace::{self, Trace};
use crate::unknown;
use renderer_heap::{List, Ref, Value};

pub const NATIVES: &[Native] = &[
    steps(Global, "Error", 1, 3, construct).constructor(ErrorConstructor, ErrorPrototype),
    steps(Global, "EvalError", 1, 3, construct)
        .constructor(EvalErrorConstructor, EvalErrorPrototype),
    steps(Global, "RangeError", 1, 3, construct)
        .constructor(RangeErrorConstructor, RangeErrorPrototype),
    steps(Global, "ReferenceError", 1, 3, construct)
        .constructor(ReferenceErrorConstructor, ReferenceErrorPrototype),
    steps(Global, "SyntaxError", 1, 3, construct)
        .constructor(SyntaxErrorConstructor, SyntaxErrorPrototype),
    steps(Global, "TypeError", 1, 3, construct)
        .constructor(TypeErrorConstructor, TypeErrorPrototype),
    steps(Global, "URIError", 1, 3, construct).constructor(UriErrorConstructor, UriErrorPrototype),
    steps(Global, "AggregateError", 2, 3, construct_aggregate)
        .constructor(AggregateErrorConstructor, AggregateErrorPrototype),
    steps(Global, "SuppressedError", 3, 3, construct_suppressed)
        .constructor(SuppressedErrorConstructor, SuppressedErrorPrototype),
    steps(ErrorPrototype, "toString", 0, 2, to_text).is(ErrorToText),
    // V8's, as Chrome 159 has them: <https://v8.dev/docs/stack-trace-api>.
    steps(ErrorConstructor, "captureStackTrace", 2, 0, capture),
    steps(Global, "get stack", 0, 3, shown)
        .role(Role::Loose)
        .is(StackGetter),
    now(Global, "set stack", 1, |call| {
        let trace = call
            .this
            .as_object()
            .and_then(|r| Trace::of(call.interpreter, call.mem, r));
        if let Some(trace) = trace {
            call.mem.edit(trace).shown = call.argument(0);
        }
        Ok(Value::UNDEFINED)
    })
    .role(Role::Loose)
    .is(StackSetter),
    // Error.isError ( arg ), which Chrome has.
    now(ErrorConstructor, "isError", 1, |call| {
        let v = call.of_sort(call.argument(0))?;
        let is = v
            .as_object()
            .is_some_and(|r| call.mem.get(r).is(Class::Error));
        Ok(Value::boolean(is))
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (
        ErrorConstructor,
        "stackTraceLimit",
        Constant::Number(10.0),
        PLAIN,
    ),
    (ErrorPrototype, "message", Constant::Text(""), HIDDEN),
    (ErrorPrototype, "name", Constant::Text("Error"), HIDDEN),
    (EvalErrorPrototype, "message", Constant::Text(""), HIDDEN),
    (
        EvalErrorPrototype,
        "name",
        Constant::Text("EvalError"),
        HIDDEN,
    ),
    (RangeErrorPrototype, "message", Constant::Text(""), HIDDEN),
    (
        RangeErrorPrototype,
        "name",
        Constant::Text("RangeError"),
        HIDDEN,
    ),
    (
        ReferenceErrorPrototype,
        "message",
        Constant::Text(""),
        HIDDEN,
    ),
    (
        ReferenceErrorPrototype,
        "name",
        Constant::Text("ReferenceError"),
        HIDDEN,
    ),
    (SyntaxErrorPrototype, "message", Constant::Text(""), HIDDEN),
    (
        SyntaxErrorPrototype,
        "name",
        Constant::Text("SyntaxError"),
        HIDDEN,
    ),
    (TypeErrorPrototype, "message", Constant::Text(""), HIDDEN),
    (
        TypeErrorPrototype,
        "name",
        Constant::Text("TypeError"),
        HIDDEN,
    ),
    (UriErrorPrototype, "message", Constant::Text(""), HIDDEN),
    (
        UriErrorPrototype,
        "name",
        Constant::Text("URIError"),
        HIDDEN,
    ),
    (
        AggregateErrorPrototype,
        "message",
        Constant::Text(""),
        HIDDEN,
    ),
    (
        AggregateErrorPrototype,
        "name",
        Constant::Text("AggregateError"),
        HIDDEN,
    ),
    (
        SuppressedErrorPrototype,
        "name",
        Constant::Text("SuppressedError"),
        HIDDEN,
    ),
    (
        SuppressedErrorPrototype,
        "message",
        Constant::Text(""),
        HIDDEN,
    ),
];

/// The error of a constructor and what its first argument and its options give it: §20.5.1.1 Error ( message [ , options ]
/// ) and §20.5.6.1.1 NativeError. The cells of the message and of the options are the argument's.
fn fill(s: &mut Step<'_, '_>, message: usize, options: usize, done: i32) -> Next {
    const MADE: usize = OWN;
    const NOW: usize = OWN + 1;
    const TRACED: i32 = 20;
    match s.stage() {
        0 => {
            let from = match s.at(NEW_TARGET) {
                Value::UNDEFINED => s.at(CALLEE),
                from => from,
            };
            s.get_name(from, Name::PROTOTYPE, NOW, 1)
        }
        1 => {
            let above = s.class_above(NOW);
            let shape = s.interpreter.roots[0];
            let (r, _) = Object::make(s.mem, Class::Error, shape, above, 3);
            s.set(MADE, Value::object(r));
            // The text of `stack` has the message that is given here, whatever becomes of the property.
            s.interpreter
                .give_trace(s.mem, r, Value::name(Name::EMPTY.0));
            let trace = Trace::of(s.interpreter, s.mem, r).expect("just given");
            s.enter(TRACED);
            Next::Trace {
                of: trace,
                below: Value::UNDEFINED,
            }
        }
        TRACED => {
            if s.at(message) == Value::UNDEFINED {
                return s.to(3);
            }
            s.text_of(message, 2)
        }
        2 => {
            let (r, v) = (s.object(MADE), s.at(message));
            let trace = Trace::of(s.interpreter, s.mem, r).expect("given before");
            s.mem.edit(trace).message = v;
            let key = Key::Name(Name::MESSAGE);
            s.interpreter.define_own(s.mem, r, key, v, HIDDEN);
            s.to(3)
        }
        // §20.5.8.1 InstallErrorCause ( O, options ).
        3 => match s.at(options).as_object() {
            Some(of) => s.has(of, Key::Name(Name::CAUSE), NOW, 4),
            None => s.to(done),
        },
        4 if s.at(NOW) == Value::FALSE => s.to(done),
        4 => s.get_name(s.at(options), Name::CAUSE, NOW, 5),
        _ => {
            let (r, v) = (s.object(MADE), s.at(NOW));
            let key = Key::Name(Name::CAUSE);
            s.interpreter.define_own(s.mem, r, key, v, HIDDEN);
            s.to(done)
        }
    }
}

/// Gives an object a `stack` of the calls below this one, and goes on at the stage.
pub fn captures(s: &mut Step<'_, '_>, r: Ref<Object>, below: Value, then: i32) -> Next {
    s.interpreter.give_trace(s.mem, r, Value::HOLE);
    let of = Trace::of(s.interpreter, s.mem, r).expect("just given");
    s.enter(then);
    Next::Trace { of, below }
}

/// `Error.captureStackTrace ( object, constructor )`: gives any object a `stack`, of the calls below the function's.
fn capture(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 1 {
        return Next::Return(Value::UNDEFINED);
    }
    let r = s
        .at(A)
        .as_object()
        .filter(|r| !s.mem.get(*r).is(Class::Proxy));
    let Some(r) = r else {
        return s.type_error("invalid_argument");
    };
    let key = Key::Name(Name::STACK);
    if s.mem.get(r).has(flag::FIXED) && s.interpreter.own(s.mem, r, key).is_none() {
        return s.type_error("Cannot define property stack, object is not extensible");
    }
    // The call of this function is none of them.
    let below = match operate::is_callable(s.mem, s.at(B)) {
        true => s.at(B),
        false => s.at(CALLEE),
    };
    captures(s, r, below, 1)
}

/// What `stack` is: what `Error.prepareStackTrace` makes of the calls, or else a line for each below what the error says, which is found
/// out once.
fn shown(s: &mut Step<'_, '_>) -> Next {
    const NAME: usize = OWN;
    const MESSAGE: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let this = s.at(THIS);
    let trace = this
        .as_object()
        .and_then(|r| Trace::of(s.interpreter, s.mem, r));
    let Some(trace) = trace else {
        return Next::Return(Value::UNDEFINED);
    };
    let error = Value::object(s.interpreter.intrinsic(s.mem, ErrorConstructor));
    match s.stage() {
        0 => match s.mem.get(trace).shown {
            Value::HOLE => {
                let prepare = s.interpreter.store.name("prepareStackTrace");
                s.get_name(error, prepare, NOW, 1)
            }
            shown => Next::Return(shown),
        },
        1 if operate::is_callable(s.mem, s.at(NOW)) => {
            let above = s.interpreter.intrinsic(s.mem, CallSitePrototype);
            let calls = *s.mem.get(trace).calls;
            s.work.charge(u64::from(calls.len()));
            let mut sites = List::default();
            for i in 0..s.mem.get(trace).count() {
                let call = trace::Call::at(s.mem, calls, i).expect("a call of the trace");
                let call = List::default().extend(s.mem, call.cells());
                let call = Row::value(Row::of(s.mem, call));
                let site = s
                    .interpreter
                    .object_of(s.mem, Class::CallSite, above, &[call]);
                sites = sites.push(s.mem, Value::object(site));
            }
            let sites = s.array(sites);
            // Whoever asks for it meanwhile gets nothing.
            s.mem.edit(trace).shown = Value::UNDEFINED;
            s.call(s.at(NOW), error, &[this, sites], NOW, 2)
        }
        1 => {
            s.catch_at(7);
            s.get_name(this, Name::NAME, NAME, 3)
        }
        2 => {
            let made = s.at(NOW);
            s.mem.edit(trace).shown = made;
            Next::Return(made)
        }
        3 if s.at(NAME) == Value::UNDEFINED => s.give(NAME, Value::name(Name::ERROR.0), 4),
        3 => s.convert(Unary::Text, NAME, 4),
        4 => match s.mem.get(trace).message {
            Value::HOLE => s.get_name(this, Name::MESSAGE, MESSAGE, 5),
            message => s.give(MESSAGE, message, 6),
        },
        5 if s.at(MESSAGE) == Value::UNDEFINED => s.give(MESSAGE, Value::name(Name::EMPTY.0), 6),
        5 => s.convert(Unary::Text, MESSAGE, 6),
        6 => {
            let (name, message) = (s.at(NAME), s.at(MESSAGE));
            let of = if message == Value::name(Name::EMPTY.0) || is_empty(s, name) {
                need!(s.join(name, message))
            } else {
                let between = text::of_str(s.mem, ": ");
                let of = need!(s.join(name, between));
                need!(s.join(of, message))
            };
            s.catch_no_more();
            s.give(NAME, of, 8)
        }
        // What the page's own code threw.
        7 => {
            let thrown = s.caught();
            let of = format!("<error: {}>", s.show(thrown));
            let of = text::of_str(s.mem, &of);
            s.give(NAME, of, 8)
        }
        _ => {
            let calls = *s.mem.get(trace).calls;
            let mut lines = String::new();
            for i in 0..s.mem.get(trace).count() {
                let call = trace::Call::at(s.mem, calls, i).expect("a call of the trace");
                let line = s.interpreter.line_in_trace(s.mem, call);
                lines += &format!("\n    at {line}");
            }
            s.work.charge(1 + lines.len() as u64);
            let lines = text::of_str(s.mem, &lines);
            let made = need!(s.join(s.frame[NAME], lines));
            s.mem.edit(trace).shown = made;
            Next::Return(made)
        }
    }
}

fn is_empty(s: &Step<'_, '_>, v: Value) -> bool {
    unknown::known(s.mem, v).is_some_and(|v| text::len(s.interpreter.store, s.mem, v) == 0)
}

pub fn construct(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        9 => Next::Return(s.at(OWN)),
        _ => fill(s, A, B, 9),
    }
}

/// §20.5.7.1.1 AggregateError ( errors, message [ , options ] ).
fn construct_aggregate(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        9 => {
            let out = s.array(List::default());
            s.set(OWN + 2, out);
            s.run(Machine::AppendAll, [out, s.at(A)], OWN + 1, 10)
        }
        10 => {
            let (r, v) = (s.object(OWN), s.at(OWN + 2));
            let key = Key::Name(Name::ERRORS);
            s.interpreter.define_own(s.mem, r, key, v, HIDDEN);
            Next::Return(s.at(OWN))
        }
        _ => fill(s, B, C, 9),
    }
}

/// Explicit Resource Management §10.1.1.1.1 SuppressedError ( error, suppressed, message ).
fn construct_suppressed(s: &mut Step<'_, '_>) -> Next {
    // It takes no options, so nothing is ever in their cell.
    const OPTIONS: usize = OWN + 2;
    if s.stage() != 9 {
        return fill(s, C, OPTIONS, 9);
    }
    let r = s.object(OWN);
    for (name, cell) in [(Name::ERROR_OF, A), (Name::SUPPRESSED, B)] {
        let v = s.frame[cell];
        s.interpreter
            .define_own(s.mem, r, Key::Name(name), v, HIDDEN);
    }
    Next::Return(s.at(OWN))
}

/// §20.5.3.4 Error.prototype.toString ( ).
fn to_text(s: &mut Step<'_, '_>) -> Next {
    const NAME: usize = OWN;
    const MESSAGE: usize = OWN + 1;
    let this = s.at(THIS);
    match s.stage() {
        0 => {
            if this.as_object().is_none() {
                let v = s.show(this);
                return s.type_error(&format!(
                    "Error.prototype.toString requires that 'this' be a JSReceiver, got {v}"
                ));
            }
            s.get_name(this, Name::NAME, NAME, 1)
        }
        1 if s.at(NAME) == Value::UNDEFINED => s.give(NAME, Value::name(Name::ERROR.0), 2),
        1 => s.convert(Unary::Text, NAME, 2),
        2 => s.get_name(this, Name::MESSAGE, MESSAGE, 3),
        3 if s.at(MESSAGE) == Value::UNDEFINED => s.give(MESSAGE, Value::name(Name::EMPTY.0), 4),
        3 => s.convert(Unary::Text, MESSAGE, 4),
        _ => {
            let (name, message) = (s.at(NAME), s.at(MESSAGE));
            let store = s.interpreter.store;
            if text::len(store, s.mem, name) == 0 || text::len(store, s.mem, message) == 0 {
                return Next::Return(need!(s.join(name, message)));
            }
            let between = text::of_str(s.mem, ": ");
            let v = need!(s.join(name, between));
            Next::Return(need!(s.join(v, message)))
        }
    }
}
