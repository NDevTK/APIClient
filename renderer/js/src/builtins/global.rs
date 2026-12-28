//! ECMAScript §19 The Global Object, and what stands on it for scripts that have no page.

use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps};
use crate::convert::Unary;
use crate::machine::native::OWN;
use crate::machine::{Machine, Next, Step, operands};
use crate::object::ObjectValue;
use crate::realm::Intrinsic::{self, Global};
use crate::store::{HIDDEN, Name};
use crate::unknown::as_unknown;
use renderer_heap::Value;

pub const NATIVES: &[Native] = &[
    // §20.2.3 Properties of the Function Prototype Object: it accepts any arguments and returns undefined.
    now(Global, "", 0, |_| Ok(Value::UNDEFINED)).role(Role::Loose),
    steps(Global, "print", 0, 1, print),
    // `unknown(source, example)`: what a page would read from outside, for a script that has no page.
    now(Global, "unknown", 2, |call| {
        let example = call.arguments.get(1).copied().unwrap_or(Value::HOLE);
        let given = crate::machine::operands([call.argument(0), example]);
        Err(Stop::Run(Machine::ReadSource, given))
    }),
    // The global object of a new realm of this agent.
    now(Global, "createRealm", 0, |call| {
        let realm = call.interpreter.another_realm(call.mem, 1);
        Ok(Value::object(call.mem.get(realm).global))
    }),
    now(Global, "absent", 0, crate::realm::absent).role(Role::Abstract(None)),
    // HTML §8.4.3 document.write().
    now(Global, "write", 1, |call| host(call, Name::WRITE)),
    now(Global, "", 0, |call| {
        Err(call.type_error(
            "'caller', 'callee', and 'arguments' properties may not be accessed on strict mode functions or the arguments objects for calls to them",
        ))
    })
    .role(Role::Loose)
    .is(Intrinsic::ThrowTypeError),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (Global, "globalThis", Constant::Object(Global), HIDDEN),
    (Global, "undefined", Constant::Undefined, 0),
    (Global, "NaN", Constant::Number(f64::NAN), 0),
    (Global, "Infinity", Constant::Number(f64::INFINITY), 0),
    (
        Global,
        "Reflect",
        Constant::Object(Intrinsic::Reflect),
        HIDDEN,
    ),
    (Global, "Math", Constant::Object(Intrinsic::Math), HIDDEN),
    (Global, "JSON", Constant::Object(Intrinsic::Json), HIDDEN),
    (
        Global,
        "Atomics",
        Constant::Object(Intrinsic::Atomics),
        HIDDEN,
    ),
];

/// Has the host do what its function of this name does with the argument.
fn host(call: &mut Call<'_, '_>, name: Name) -> Result<Value, Stop> {
    let given = [Value::name(name.0), call.argument(0)];
    Err(Stop::Run(Machine::Host, operands(given)))
}

/// Writes its arguments as texts, an unknown as what is known of it.
fn print(s: &mut Step<'_, '_>) -> Next {
    let at = s.stage() as usize;
    if at > 0 {
        let v = s.at(OWN);
        let mut line = s.show(v);
        if at > 1 {
            let before = s.interpreter.printed.pop().expect("the words before");
            line = format!("{before} {line}");
        }
        s.interpreter.printed.push(line);
    }
    if at == s.count() {
        return Next::Return(Value::UNDEFINED);
    }
    let v = s.argument(at);
    s.set(OWN, v);
    if as_unknown(v).is_some() || v.as_symbol().is_some() {
        return s.to(at as i32 + 1);
    }
    s.convert(Unary::Text, OWN, at as i32 + 1)
}
