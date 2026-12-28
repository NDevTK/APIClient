//! ECMAScript §23.1.2.2 Array.fromAsync ( items [ , mapper [ , thisArg ] ] ).

use crate::assumed::Assumed;
use crate::call::is_constructor;
use crate::convert::Unary;
use crate::iterate;
use crate::machine::native::{A, B, C, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::ObjectValue;
use crate::operate;
use crate::store::Name;
use crate::unknown::as_unknown;
use renderer_heap::Value;

/// The promise of the result, and the array.
const PROMISE: usize = OWN;
const OUT: usize = OWN + 1;
const ITERATOR: usize = OWN + 2;
const NEXT: usize = OWN + 3;
const NOW: usize = OWN + 4;
const AT: usize = OWN + 5;
/// Of what has no iterator its length, and a hole otherwise.
const LENGTH: usize = OWN + 6;
const THROWN: usize = OWN + 7;
pub const CELLS: u8 = 8;

/// The stages at which a throw arrives: the promise is rejected, and before that the iterator is closed.
const REJECTS: i32 = 30;
const CLOSES: i32 = 31;
const ENDS: i32 = 40;

/// The array, by the constructor that it is called on.
fn make(s: &mut Step<'_, '_>, length: Option<f64>, then: i32) -> Next {
    let of = s.at(THIS);
    if !is_constructor(s.interpreter, s.mem, of) {
        let array = need!(s.new_array(length.unwrap_or(0.0)));
        return s.give(OUT, array, then);
    }
    let given = length.map(Value::number);
    s.construct(of, given.as_slice(), OUT, then)
}

pub fn from_async(s: &mut Step<'_, '_>) -> Next {
    let (items, mapper) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            need!(s.take_iterable(A));
            if as_unknown(s.at(A)).is_some() {
                need!(s.take_examples(&[A], Assumed::Iterated));
                return Next::More;
            }
            let promise = s.interpreter.new_promise(s.mem);
            s.set(PROMISE, promise);
            s.set(AT, Value::int(0));
            s.catch_at(REJECTS);
            if mapper != Value::UNDEFINED {
                need!(s.callable(mapper));
            }
            s.get_name(items, Name::ASYNC_ITERATOR, NOW, 1)
        }
        stage @ (1 | 2) => {
            let is_async = stage == 1;
            match s.at(NOW) {
                Value::UNDEFINED | Value::NULL if is_async => {
                    s.get_name(items, Name::ITERATOR, NOW, 2)
                }
                Value::UNDEFINED | Value::NULL => s.to(20),
                method if operate::is_callable(s.mem, method) => {
                    make(s, None, if is_async { 3 } else { 5 })
                }
                _ => {
                    let name = if is_async {
                        "asyncIterator"
                    } else {
                        "iterator"
                    };
                    s.type_error(&format!(
                        "Array.fromAsync requires that the property of the first argument, items[Symbol.{name}], when exists, be a function"
                    ))
                }
            }
        }
        3 => s.call(s.at(NOW), items, &[], ITERATOR, 4),
        4 | 6 if s.at(ITERATOR).as_object().is_none() => {
            s.type_error("Result of the Symbol.iterator method is not an object")
        }
        4 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 8),
        5 => s.call(s.at(NOW), items, &[], ITERATOR, 6),
        6 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 7),
        7 => {
            let (iterator, next) = (s.at(ITERATOR), s.at(NEXT));
            let made = iterate::async_from_sync(s, iterator, next);
            s.set(ITERATOR, made);
            s.to(4)
        }
        // Chrome 159.0.8154.112 closes the iterator where its `next` throws or rejects too, and its result is none, where step 3.k of the
        // standard does not.
        8 => {
            s.catch_at(CLOSES);
            s.call(s.at(NEXT), s.at(ITERATOR), &[], NOW, 9)
        }
        9 => s.wait(NOW, s.at(PROMISE), 10),
        10 => {
            if s.at(NOW).as_object().is_none() {
                // What Chrome says of any.
                return s.type_error("Iterator result Array.fromAsync is not an object");
            }
            s.set(THROWN, s.at(NOW));
            s.get_name(s.at(NOW), Name::DONE, NOW, 11)
        }
        11 => match need!(s.truth(s.frame[NOW])) {
            true => s.to(16),
            false => s.get_name(s.at(THROWN), Name::VALUE, NOW, 12),
        },
        stage @ (12 | 23) => {
            let then = stage + 1;
            if mapper == Value::UNDEFINED {
                return s.to(then + 1);
            }
            let given = [s.at(NOW), s.at(AT)];
            s.call(mapper, s.at(C), &given, NOW, then)
        }
        stage @ (13 | 24) => s.wait(NOW, s.at(PROMISE), stage + 1),
        stage @ (14 | 25) => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            s.create_at(s.object(OUT), at, v, if stage == 14 { 8 } else { 22 })
        }
        16 => {
            let (out, length) = (s.object(OUT), s.number(AT));
            s.set_length(out, length, 17)
        }
        17 => {
            s.catch_no_more();
            let given = [s.at(PROMISE), s.at(OUT), Value::FALSE];
            s.run(Machine::Settle, given, NOW, ENDS)
        }
        // What has no iterator is read by its length.
        20 => {
            let r = need!(s.to_object(items));
            s.set(A, Value::object(r));
            s.get_name(Value::object(r), Name::LENGTH, LENGTH, 21)
        }
        21 => s.convert(Unary::Length, LENGTH, 26),
        26 => {
            let length = s.number(LENGTH);
            make(s, Some(length), 22)
        }
        22 => {
            // A wait before took what catches.
            s.catch_at(REJECTS);
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return s.to(16);
            }
            let key = s.key_at(at);
            s.get(items, key, NOW, 27)
        }
        27 => s.wait(NOW, s.at(PROMISE), 23),
        REJECTS => {
            let thrown = s.caught();
            s.give(THROWN, thrown, 34)
        }
        // §7.4.13 AsyncIteratorClose ( iteratorRecord, completion ), whose own throws are nobody's.
        CLOSES => {
            let thrown = s.caught();
            s.set(THROWN, thrown);
            s.catch_at(35);
            s.get_name(s.at(ITERATOR), Name::RETURN, NOW, 32)
        }
        32 => match s.at(NOW) {
            method if operate::is_callable(s.mem, method) => {
                s.call(method, s.at(ITERATOR), &[], NOW, 33)
            }
            _ => s.to(34),
        },
        33 => s.wait(NOW, s.at(PROMISE), 34),
        35 => {
            s.caught();
            s.to(34)
        }
        34 => {
            s.catch_no_more();
            let (promise, thrown) = (s.at(PROMISE), s.at(THROWN));
            s.interpreter.reject(s.mem, promise, thrown);
            s.to(ENDS)
        }
        _ => Next::Return(s.at(PROMISE)),
    }
}
