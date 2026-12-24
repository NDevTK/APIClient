//! ECMAScript §20.5 Error Objects.

use crate::builtins::{Constant, ConstantOf, Native, now, steps};
use crate::convert::Unary;
use crate::machine::native::{A, B, C, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::object::{Class, Object, ObjectValue};
use crate::property::Key;
use crate::realm::Intrinsic::*;
use crate::store::{HIDDEN, Name};
use crate::text;
use renderer_heap::{List, Value};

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
    steps(ErrorPrototype, "toString", 0, 2, to_text).is(ErrorToText),
    // Error.isError ( arg ), which Chrome has.
    now(ErrorConstructor, "isError", 1, |call| {
        let v = call.known(call.argument(0))?;
        let is = v
            .as_object()
            .is_some_and(|r| call.mem.get(r).is(Class::Error));
        Ok(Value::boolean(is))
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[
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
];

/// The error of a constructor and what its first argument and its options give it: §20.5.1.1 Error ( message [ , options ]
/// ) and §20.5.6.1.1 NativeError. The cells of the message and of the options are the argument's.
fn fill(s: &mut Step<'_, '_>, message: usize, options: usize, done: i32) -> Next {
    const MADE: usize = OWN;
    const NOW: usize = OWN + 1;
    match s.stage() {
        0 => {
            let from = match s.at(NEW_TARGET) {
                Value::UNDEFINED => s.at(CALLEE),
                from => from,
            };
            s.get_name(from, Name::PROTOTYPE, NOW, 1)
        }
        1 => {
            let callee = s.object(CALLEE);
            let own = s.interpreter.own(s.mem, callee, Key::Name(Name::PROTOTYPE));
            let own = own.and_then(|own| own.value.as_object());
            let above = s.at(NOW).as_object().or(own).expect("an error's prototype");
            let shape = s.interpreter.roots[0];
            let (r, _) = Object::make(s.mem, Class::Error, shape, above, 3);
            s.set(MADE, Value::object(r));
            if s.at(message) == Value::UNDEFINED {
                return s.to(3);
            }
            s.convert(Unary::Text, message, 2)
        }
        2 => {
            let (r, v) = (s.object(MADE), s.at(message));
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

fn construct(s: &mut Step<'_, '_>) -> Next {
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
                return Next::Return(text::join(store, s.mem, name, message));
            }
            let between = text::of_str(s.mem, ": ");
            let v = text::join(store, s.mem, name, between);
            Next::Return(text::join(store, s.mem, v, message))
        }
    }
}
