//! ECMAScript §27.1 Iteration: the prototypes that iterators have.

use crate::builtins::{Call, ConstantOf, Native, now, quick, steps, tag};
use crate::convert::Unary;
use crate::interpret::Interpreter;
use crate::iterate::Taken;
use crate::machine::native::{OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue};
use crate::pattern;
use crate::property::{Got, Key};
use crate::realm::Intrinsic::*;
use crate::store::Name;
use crate::unknown::{self, Question};
use renderer_heap::{List, Mem, Ref, Value};

pub const NATIVES: &[Native] = &[
    now(IteratorPrototype, "@@iterator", 0, |call| Ok(call.this)).is(IteratorSelf),
    now(AsyncIteratorPrototype, "@@asyncIterator", 0, |call| {
        Ok(call.this)
    }),
    // §27.1.5.1 %AsyncIteratorPrototype% [ %Symbol.asyncDispose% ] ( ).
    steps(AsyncIteratorPrototype, "@@asyncDispose", 0, 2, |s| {
        const NOW: usize = OWN + 1;
        match s.stage() {
            0 => {
                let promise = s.interpreter.new_promise(s.mem);
                s.set(OWN, promise);
                s.catch_at(4);
                s.get_name(s.at(THIS), Name::RETURN, NOW, 1)
            }
            1 => match need!(s.method(NOW)) {
                Some(method) => s.call(method, s.at(THIS), &[], NOW, 2),
                None => s.to(3),
            },
            2 => s.wait(NOW, s.at(OWN), 3),
            3 => {
                s.catch_no_more();
                let given = [s.at(OWN), Value::UNDEFINED, Value::FALSE];
                s.run(Machine::Settle, given, NOW, 5)
            }
            4 => {
                let (thrown, promise) = (s.caught(), s.at(OWN));
                s.interpreter.reject(s.mem, promise, thrown);
                s.to(5)
            }
            _ => Next::Return(s.at(OWN)),
        }
    }),
    quick(
        ArrayIteratorPrototype,
        "next",
        0,
        next_quickly,
        3,
        next_of_array,
    )
    .is(ArrayIteratorNext),
    steps(TextIteratorPrototype, "next", 0, 5, next_of_text).is(TextIteratorNext),
];

pub const CONSTANTS: &[ConstantOf] = &[
    tag(ArrayIteratorPrototype, "Array Iterator"),
    tag(TextIteratorPrototype, "String Iterator"),
    tag(MapIteratorPrototype, "Map Iterator"),
    tag(SetIteratorPrototype, "Set Iterator"),
];

/// What an iterator gives of each entry, by its number.
pub const KEYS: i32 = 0;
pub const VALUES: i32 = 1;
pub const ENTRIES: i32 = 2;

/// §23.1.5.2.1 %ArrayIteratorPrototype%.next ( ), with §23.1.5.1 CreateArrayIterator ( array, kind ). The iterator's cells:
/// the object, null once it is done; the next index; and what it gives.
fn next_of_array(s: &mut Step<'_, '_>) -> Next {
    const LENGTH: usize = OWN;
    const NOW: usize = OWN + 1;
    let of = s.at(THIS).as_object();
    let Some(r) = of.filter(|r| s.mem.get(*r).is(Class::ArrayIterator)) else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method Array Iterator.prototype.next called on incompatible receiver {v}"
        ));
    };
    let iterator = s.mem.get(r);
    let (from, at) = (iterator.own_cell(0), iterator.own_cell(1));
    let how = iterator.own_cell(2).as_int().expect("what it gives");
    match s.stage() {
        0 => {
            let Some(of) = from.as_object() else {
                let done = s.interpreter.iterator_result(s.mem, Value::UNDEFINED, true);
                return Next::Return(done);
            };
            if s.mem.get(of).is(Class::TypedArray) {
                let Some(length) = super::typed_array::length(s.mem, of) else {
                    return s.type_error(
                        "Cannot perform %ArrayIteratorPrototype%.next on a detached ArrayBuffer",
                    );
                };
                s.set_number(LENGTH, length as f64);
                return s.to(2);
            }
            s.get_name(from, Name::LENGTH, LENGTH, 1)
        }
        1 => s.convert(Unary::Length, LENGTH, 2),
        2 => {
            let index = at.as_number().expect("an index");
            if index >= s.number(LENGTH) {
                s.mem.edit(r).set_own_cell(0, Value::NULL);
                let done = s.interpreter.iterator_result(s.mem, Value::UNDEFINED, true);
                return Next::Return(done);
            }
            s.mem.edit(r).set_own_cell(1, Value::number(index + 1.0));
            if how == KEYS {
                return Next::Return(s.interpreter.iterator_result(s.mem, at, false));
            }
            let key = s.interpreter.key(s.mem, at);
            s.get(from, key, NOW, 3)
        }
        _ => {
            let mut v = s.at(NOW);
            if how == ENTRIES {
                let index = Value::number(at.as_number().expect("an index") - 1.0);
                let list = List::default().extend(s.mem, [index, v]);
                v = s.array(list);
            }
            Next::Return(s.interpreter.iterator_result(s.mem, v, false))
        }
    }
}

/// `next_of_array` where the object gives its length and the element without code of the page.
fn next_quickly(call: &mut Call<'_, '_>) -> Option<Value> {
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    let r = (call.this.as_object()).filter(|r| mem.get(*r).is(Class::ArrayIterator))?;
    let iterator = mem.get(r);
    let (from, at) = (iterator.own_cell(0), iterator.own_cell(1));
    let how = iterator.own_cell(2).as_int().expect("what it gives");
    let from = from
        .as_object()
        .filter(|of| !mem.get(*of).is(Class::TypedArray))?;
    let Got::Value(length) = interpreter.get(mem, from, Key::Name(Name::LENGTH)) else {
        return None;
    };
    let (index, length) = (at.as_int()?, length.as_int()?);
    if index >= length {
        mem.edit(r).set_own_cell(0, Value::NULL);
        return Some(interpreter.iterator_result(mem, Value::UNDEFINED, true));
    }
    let mut v = at;
    if how != KEYS {
        v = match interpreter.get(mem, from, Key::Index(index as u32)) {
            Got::Value(v) => v,
            Got::Absent => Value::UNDEFINED,
            _ => return None,
        };
        if how == ENTRIES {
            let list = List::default().extend(mem, [at, v]);
            v = interpreter.array(mem, list);
        }
    }
    let next = Value::number(f64::from(index) + 1.0);
    mem.edit(r).set_own_cell(1, next);
    Some(interpreter.iterator_result(mem, v, false))
}

/// §22.1.5.1.1 %StringIteratorPrototype%.next ( ). The iterator's cells: the text and the next unit.
///
/// Of an unknown text the path is asked whether it goes on, and whether the units there are a surrogate pair where it has any surrogate.
fn next_of_text(s: &mut Step<'_, '_>) -> Next {
    const PAIR: usize = OWN;
    const FIRST: usize = OWN + 1;
    const SECOND: usize = OWN + 2;
    let r = s
        .at(THIS)
        .as_object()
        .filter(|r| s.mem.get(*r).is(Class::TextIterator));
    let Some(r) = r else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "String Iterator.prototype.next called on incompatible receiver {v}"
        ));
    };
    let iterator = s.mem.get(r);
    let (from, at) = (iterator.own_cell(0), iterator.own_cell(1));
    let at = at.as_number().expect("a unit's index");
    let result = |s: &mut Step<'_, '_>, v: Value, units: f64| {
        s.mem.edit(r).set_own_cell(1, Value::number(at + units));
        Next::Return(s.interpreter.iterator_result(s.mem, v, units == 0.0))
    };
    if let Some(from) = unknown::known(s.mem, from) {
        return match s.interpreter.take_character(s.mem, from, at as u32) {
            Taken::Value(v, next) => result(s, v, f64::from(next) - at),
            _ => result(s, Value::UNDEFINED, 0.0),
        };
    }
    let unit = |s: &mut Step<'_, '_>, by: f64, into, then| {
        s.run(Machine::UnitOf, [from, Value::number(at + by)], into, then)
    };
    let store = s.interpreter.store;
    let matches = |s: &mut Step<'_, '_>, v: Value, units: &str| {
        s.ask_whether(Question::Match(pattern::ready(store, units, ""), v, 0))
    };
    match s.stage() {
        0 => unit(s, 0.0, FIRST, 1),
        1 if s.at(FIRST) == Value::UNDEFINED => result(s, Value::UNDEFINED, 0.0),
        1 => {
            let may_pair = need!(matches(s, from, "[\\ud800-\\udfff]"))
                && need!(matches(s, s.frame[FIRST], "[\\ud800-\\udbff]"));
            match may_pair {
                true => unit(s, 1.0, SECOND, 2),
                false => result(s, s.frame[FIRST], 1.0),
            }
        }
        2 if s.at(SECOND) != Value::UNDEFINED
            && need!(matches(s, s.frame[SECOND], "[\\udc00-\\udfff]")) =>
        {
            let both = [
                from,
                Value::number(at),
                Value::number(at + 2.0),
                Value::TRUE,
            ];
            s.run(Machine::Slice, both, PAIR, 3)
        }
        2 => result(s, s.frame[FIRST], 1.0),
        _ => result(s, s.frame[PAIR], 2.0),
    }
}

/// A new iterator of the elements of an object.
pub fn of_array(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, how: i32) -> Value {
    let above = interpreter.intrinsic(mem, ArrayIteratorPrototype);
    let own = [Value::object(r), Value::int(0), Value::int(how)];
    Value::object(interpreter.object_of(mem, Class::ArrayIterator, above, &own))
}
