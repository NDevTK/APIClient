//! ECMAScript §27.1 Iteration: the prototypes that iterators have.

use crate::builtins::{Call, ConstantOf, Native, Stop, now, steps, tag};
use crate::convert::Unary;
use crate::iterate::Taken;
use crate::machine::native::{OWN, THIS};
use crate::machine::{Next, Step};
use crate::object::{Class, ObjectValue};
use crate::realm::Intrinsic::*;
use crate::store::Name;
use renderer_heap::{List, Value};

pub const NATIVES: &[Native] = &[
    now(IteratorPrototype, "@@iterator", 0, |call| Ok(call.this)).is(IteratorSelf),
    now(AsyncIteratorPrototype, "@@asyncIterator", 0, |call| {
        Ok(call.this)
    }),
    steps(ArrayIteratorPrototype, "next", 0, 3, next_of_array).is(ArrayIteratorNext),
    now(TextIteratorPrototype, "next", 0, next_of_text).is(TextIteratorNext),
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
        return s.type_error(&format!("next method called on incompatible receiver {v}"));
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

/// §22.1.5.1.1 %StringIteratorPrototype%.next ( ). The iterator's cells: the text and the next unit.
fn next_of_text(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = call.this_of(Class::TextIterator, "String Iterator.prototype.next")?;
    let iterator = call.mem.get(r);
    let (from, at) = (iterator.own_cell(0), iterator.own_cell(1));
    let at = at.as_number().expect("a unit's index") as u32;
    let (v, done) = match call.interpreter.take_character(call.mem, from, at) {
        Taken::Value(v, next) => {
            let next = Value::number(f64::from(next));
            call.mem.edit(r).set_own_cell(1, next);
            (v, false)
        }
        _ => (Value::UNDEFINED, true),
    };
    Ok(call.interpreter.iterator_result(call.mem, v, done))
}

/// A new iterator of the elements of an object.
pub fn of_array(s: &mut Step<'_, '_>, r: Value, how: i32) -> Next {
    let above = s.interpreter.intrinsic(s.mem, ArrayIteratorPrototype);
    let own = [r, Value::int(0), Value::int(how)];
    let iterator = s
        .interpreter
        .object_of(s.mem, Class::ArrayIterator, above, &own);
    Next::Return(Value::object(iterator))
}
