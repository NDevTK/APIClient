//! ECMAScript §28 Reflection: the Reflect object and the Proxy constructor.

use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps, tail};
use crate::call::{Args, Invoke, is_constructor};
use crate::convert::{Unary, descriptor_of, from_descriptor};
use crate::keys::ALL;
use crate::machine::native::{A, B, C, D, OWN};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, ObjectValue};
use crate::operate;
use crate::property::Key;
use crate::proxy;
use crate::realm::Intrinsic::{Global, ProxyConstructor, Reflect};
use crate::store::{CONFIGURABLE, PLAIN};
use renderer_heap::Value;

pub const NATIVES: &[Native] = &[
    steps(Reflect, "apply", 3, 1, |s| match s.stage() {
        0 => {
            need!(s.callable(s.frame[A]));
            s.run(Machine::ListOf, [s.at(C)], OWN, 1)
        }
        _ => {
            let given = Args::of_row(s.mem, s.at(OWN));
            tail(s.at(A), s.at(B), given)
        }
    }),
    steps(Reflect, "construct", 2, 1, construct),
    steps(Reflect, "defineProperty", 3, 1, define),
    steps(Reflect, "deleteProperty", 2, 1, delete),
    steps(Reflect, "get", 2, 1, get),
    steps(Reflect, "getOwnPropertyDescriptor", 2, 1, get_own),
    steps(Reflect, "getPrototypeOf", 1, 1, |s| {
        need!(target(s, "getPrototypeOf"));
        match s.stage() {
            0 => proxy::prototype_of(s, s.frame[A], OWN, 1),
            _ => Next::Return(s.at(OWN)),
        }
    }),
    steps(Reflect, "has", 2, 1, has),
    steps(Reflect, "isExtensible", 1, 1, |s| {
        need!(target(s, "isExtensible"));
        match s.stage() {
            0 => proxy::extensible(s, s.frame[A], OWN, 1),
            _ => Next::Return(s.at(OWN)),
        }
    }),
    steps(Reflect, "ownKeys", 1, 1, |s| {
        need!(target(s, "ownKeys"));
        match s.stage() {
            0 => s.run(Machine::Keys, [s.at(A), Value::int(i32::from(ALL))], OWN, 1),
            _ => s.run_last(Machine::KeysArray, [s.at(OWN)]),
        }
    }),
    steps(Reflect, "preventExtensions", 1, 0, |s| {
        need!(target(s, "preventExtensions"));
        s.run_last(Machine::ProxyPreventExtensions, [s.at(A)])
    }),
    steps(Reflect, "set", 3, 1, set),
    steps(Reflect, "setPrototypeOf", 2, 0, |s| {
        need!(target(s, "setPrototypeOf"));
        let to = s.at(B);
        if to.as_object().is_none() && to != Value::NULL {
            return s.type_error("Object prototype may only be an Object or null");
        }
        s.run_last(Machine::ProxySetPrototype, [s.at(A), to])
    }),
    // §28.2.1.1 Proxy ( target, handler ).
    now(Global, "Proxy", 2, |call| {
        if !call.constructs() {
            return Err(call.type_error("Constructor Proxy requires 'new'"));
        }
        make(call)
    })
    .role(Role::Constructor(None))
    .is(ProxyConstructor),
    // §28.2.2.1 Proxy.revocable ( target, handler ).
    now(ProxyConstructor, "revocable", 2, |call| {
        let proxy = make(call)?;
        let revoke = call.interpreter.loose(call.mem, "revoke", proxy);
        let above = call.mem.get(call.interpreter.realm).object_prototype;
        let r = call.interpreter.new_object(call.mem, above);
        for (name, v) in [("proxy", proxy), ("revoke", revoke)] {
            let key = Key::Name(call.interpreter.store.name(name));
            call.interpreter.define_own(call.mem, r, key, v, PLAIN);
        }
        Ok(Value::object(r))
    }),
    now(Global, "revoke", 0, |call| {
        if let Some(proxy) = call.with.as_object() {
            // The target stays for a trap that is running.
            call.mem.edit(proxy).set_own_cell(1, Value::NULL);
            let r = call.callee;
            call.mem.edit(r).set_own_cell(1, Value::NULL);
        }
        Ok(Value::UNDEFINED)
    })
    .role(Role::Loose),
];

pub const CONSTANTS: &[ConstantOf] = &[(
    Reflect,
    "@@toStringTag",
    Constant::Text("Reflect"),
    CONFIGURABLE,
)];

fn make(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (target, handler) = (
        call.of_sort(call.argument(0))?,
        call.of_sort(call.argument(1))?,
    );
    let (Some(_), Some(_)) = (target.as_object(), handler.as_object()) else {
        return Err(call.type_error("Cannot create proxy with a non-object as target or handler"));
    };
    let kind = i32::from(operate::is_callable(call.mem, target))
        + 2 * i32::from(is_constructor(call.interpreter, call.mem, target));
    Ok(call.make(
        Class::Proxy,
        Default::default(),
        &[target, handler, Value::int(kind)],
    ))
}

/// The object a function of Reflect is about.
fn target(s: &mut Step<'_, '_>, name: &str) -> Result<(), Next> {
    if s.at(A).as_object().is_some() {
        return Ok(());
    }
    Err(s.type_error(&format!("Reflect.{name} called on non-object")))
}

/// §28.1.2 Reflect.construct ( target, argumentsList [ , newTarget ] ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            if s.count() < 3 {
                s.set(C, s.frame[A]);
            }
            for cell in [A, C] {
                if !is_constructor(s.interpreter, s.mem, s.frame[cell]) {
                    let v = s.show(s.at(cell));
                    return s.type_error(&format!("{v} is not a constructor"));
                }
            }
            s.run(Machine::ListOf, [s.at(B)], OWN, 1)
        }
        _ => {
            let arguments = Args::of_row(s.mem, s.at(OWN));
            Next::Tail(Invoke {
                callee: s.at(A),
                this: Value::HOLE,
                new_target: s.at(C),
                arguments,
            })
        }
    }
}

/// §28.1.3 Reflect.defineProperty ( target, propertyKey, attributes ).
fn define(s: &mut Step<'_, '_>) -> Next {
    need!(target(s, "defineProperty"));
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        1 => s.run(Machine::ToDescriptor, [s.at(C)], OWN, 2),
        _ => {
            let key = s.key(B).kept();
            s.run_last(Machine::Define, [s.at(A), key, s.at(OWN), Value::TRUE])
        }
    }
}

fn delete(s: &mut Step<'_, '_>) -> Next {
    need!(target(s, "deleteProperty"));
    s.run_last(Machine::Delete, [s.at(A), s.at(B), Value::FALSE])
}

/// §28.1.5 Reflect.get ( target, propertyKey [ , receiver ] ).
fn get(s: &mut Step<'_, '_>) -> Next {
    need!(target(s, "get"));
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        1 => {
            let receiver = if s.count() < 3 { s.at(A) } else { s.at(C) };
            let key = s.key(B);
            s.get_with(s.at(A), key, receiver, OWN, 2)
        }
        _ => Next::Return(s.at(OWN)),
    }
}

fn get_own(s: &mut Step<'_, '_>) -> Next {
    need!(target(s, "getOwnPropertyDescriptor"));
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        1 => {
            let kept = s.key(B).kept();
            proxy::own_of(s, s.frame[A], kept, OWN, 2)
        }
        _ if s.at(OWN) == Value::UNDEFINED => Next::Return(Value::UNDEFINED),
        _ => {
            let own = descriptor_of(s.mem, s.at(OWN));
            Next::Return(from_descriptor(s.interpreter, s.mem, &own))
        }
    }
}

fn has(s: &mut Step<'_, '_>) -> Next {
    need!(target(s, "has"));
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        1 => {
            let key = s.key(B);
            s.has(s.object(A), key, OWN, 2)
        }
        _ => Next::Return(s.at(OWN)),
    }
}

/// §28.1.12 Reflect.set ( target, propertyKey, V [ , receiver ] ).
fn set(s: &mut Step<'_, '_>) -> Next {
    need!(target(s, "set"));
    match s.stage() {
        0 => s.convert(Unary::Key, B, 1),
        _ => {
            let receiver = if s.count() < 4 { s.at(A) } else { s.at(D) };
            let key = s.key(B).kept();
            let given = [s.at(A), key, s.at(C), Value::FALSE, receiver];
            s.run_last(Machine::PutValue, given)
        }
    }
}
