//! ECMAScript §24.2.4, the methods of a set that take another one.

use crate::builtins::map::{place, table};
use crate::builtins::{Native, steps};
use crate::convert::{Unary, integer};
use crate::iterate::next_entry;
use crate::machine::native::{A, OWN, THIS};
use crate::machine::{Early, Machine, Next, Step};
use crate::map::{self, Map};
use crate::need;
use crate::object::{Class, ObjectValue, tag::STATE};
use crate::operate;
use crate::realm::Intrinsic::*;
use crate::store::Name;
use renderer_heap::{Mem, Ref, Value};

const HERE: crate::realm::Intrinsic = SetPrototype;

pub const NATIVES: &[Native] = &[
    steps(HERE, "union", 1, 8, |s| with(s, How::Union)),
    steps(HERE, "intersection", 1, 8, |s| with(s, How::Intersection)),
    steps(HERE, "difference", 1, 8, |s| with(s, How::Difference)),
    steps(HERE, "symmetricDifference", 1, 8, |s| {
        with(s, How::SymmetricDifference)
    }),
    steps(HERE, "isSubsetOf", 1, 8, |s| with(s, How::IsSubsetOf)),
    steps(HERE, "isSupersetOf", 1, 8, |s| with(s, How::IsSupersetOf)),
    steps(HERE, "isDisjointFrom", 1, 8, |s| {
        with(s, How::IsDisjointFrom)
    }),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum How {
    Union,
    Intersection,
    Difference,
    SymmetricDifference,
    IsSubsetOf,
    IsSupersetOf,
    IsDisjointFrom,
}

impl How {
    fn name(self) -> &'static str {
        match self {
            How::Union => "union",
            How::Intersection => "intersection",
            How::Difference => "difference",
            How::SymmetricDifference => "symmetricDifference",
            How::IsSubsetOf => "isSubsetOf",
            How::IsSupersetOf => "isSupersetOf",
            How::IsDisjointFrom => "isDisjointFrom",
        }
    }

    /// Whether the result begins as a copy of the set.
    fn copies(self) -> bool {
        matches!(
            self,
            How::Union | How::Difference | How::SymmetricDifference
        )
    }
}

/// Entries that one step copies.
const PIECE: usize = 128;

/// Whether a table has the element in a cell, and with `adds` that it has it from now on.
fn put(s: &mut Step<'_, '_>, map: Ref<Map>, cell: usize, adds: bool) -> Early<Option<u32>> {
    let place = place(s, map, cell)?;
    if let Err(key) = place
        && adds
    {
        // §24.5.1 CanonicalizeKeyedCollectionKey ( key ): no element is -0.
        let v = map::key(s.at(cell));
        let number = Map::number(s.mem, map);
        Map::add(s.interpreter.store, s.mem, map, key, v, number);
    }
    Ok(place.ok())
}

fn count(mem: &Mem, map: Ref<Map>) -> f64 {
    f64::from(mem.get(map).count())
}

/// The seven of them: §24.2.1.2 GetSetRecord ( obj ), and then either each element of the set is asked of the other's `has`, or
/// each of the other's `keys` is looked up in the set.
fn with(s: &mut Step<'_, '_>, how: How) -> Next {
    const SIZE: usize = OWN;
    const HAS: usize = OWN + 1;
    const KEYS: usize = OWN + 2;
    /// Behind the stages of the record: the iterator's `next`, or the number of the last element that was asked about.
    const NEXT: usize = OWN + 3;
    const AFTER: usize = NEXT;
    const RESULT: usize = OWN + 4;
    const POSITION: usize = OWN + 5;
    const NOW: usize = OWN + 6;
    const ELEMENT: usize = OWN + 7;
    let name = how.name();
    let this = s.at(THIS);
    let Some(r) = this.as_object().filter(|r| s.mem.get(*r).is(Class::Set)) else {
        let v = s.show(this);
        return s.type_error(&format!(
            "Method Set.prototype.{name} called on incompatible receiver {v}"
        ));
    };
    let (own, other) = (table(s.mem, r), s.at(A));
    let result = s.at(RESULT);
    let made = |s: &Step<'_, '_>| table(s.mem, s.object(RESULT));
    match s.stage() {
        0 if other.as_object().is_none() => {
            s.type_error(&format!("Set.prototype.{name} argument must be an object"))
        }
        0 => s.get_name(other, Name::SIZE, SIZE, 1),
        1 => s.convert(Unary::Number, SIZE, 2),
        2 => {
            let size = s.number(SIZE);
            if size.is_nan() {
                return s.type_error("The .size property is NaN");
            }
            let size = integer(size);
            if size < 0.0 {
                let size = crate::number::text(size);
                return s.range_error(&format!("'{size}' is an invalid size"));
            }
            s.set_number(SIZE, size);
            s.get_name(other, Name::HAS, HAS, 3)
        }
        3 if !operate::is_callable(s.mem, s.at(HAS)) => {
            s.type_error("string \"has\" is not a function")
        }
        3 => s.get_name(other, Name::KEYS, KEYS, 4),
        4 if !operate::is_callable(s.mem, s.at(KEYS)) => {
            s.type_error("string \"keys\" is not a function")
        }
        4 => {
            let (here, there) = (count(s.mem, own), s.number(SIZE));
            s.set(POSITION, Value::int(0));
            s.set(AFTER, Value::int(0));
            let asks = match how {
                How::Union | How::SymmetricDifference => false,
                How::Intersection | How::Difference | How::IsDisjointFrom => here <= there,
                How::IsSubsetOf if here > there => return Next::Return(Value::FALSE),
                How::IsSubsetOf => true,
                How::IsSupersetOf if here < there => return Next::Return(Value::FALSE),
                How::IsSupersetOf => false,
            };
            // What the other's `keys` does to the set is before the copy, but for the difference.
            s.to(if asks || how == How::Difference {
                5
            } else {
                20
            })
        }
        // The result's set.
        stage @ (5 | 22) => {
            let map = Value::handle::<STATE, _>(Map::new(s.mem));
            let above = s.interpreter.intrinsic(s.mem, SetPrototype);
            let made = s.interpreter.object_of(s.mem, Class::Set, above, &[map]);
            s.set(RESULT, Value::object(made));
            s.set(POSITION, Value::int(0));
            s.to(if how.copies() { stage + 1 } else { stage + 2 })
        }
        stage @ (6 | 23) => {
            let from = s.number(POSITION) as u32;
            let end = s.mem.get(own).end().min(from + PIECE as u32);
            let map = made(s);
            for position in from..end {
                if let Some(entry) = Map::entry(s.mem, own, position) {
                    let number = Map::number(s.mem, map);
                    let store = s.interpreter.store;
                    Map::add(store, s.mem, map, entry.key, entry.value, number);
                }
            }
            s.work.charge(u64::from(end - from));
            s.set_number(POSITION, f64::from(end));
            if end < s.mem.get(own).end() {
                return Next::More;
            }
            s.set(POSITION, Value::int(0));
            if stage == 6 && f64::from(s.mem.get(own).count()) > s.number(SIZE) {
                return s.to(20);
            }
            s.to(stage + 1)
        }
        // Each element, asked of the other.
        7 => {
            let (position, after) = (s.number(POSITION) as u32, s.number(AFTER));
            // §24.2.4.5: of the difference it is the copy that is gone through.
            let of = if how == How::Difference { made(s) } else { own };
            let Some((position, entry)) = next_entry(s.mem, of, position, after) else {
                return Next::Return(match how {
                    How::IsSubsetOf | How::IsDisjointFrom => Value::TRUE,
                    _ => result,
                });
            };
            s.set_number(POSITION, f64::from(position + 1));
            s.set(AFTER, entry.beside);
            s.set(ELEMENT, entry.value);
            s.work.charge(1);
            s.call(s.at(HAS), other, &[entry.value], NOW, 8)
        }
        8 => {
            let has = need!(s.truth(s.frame[NOW]));
            match how {
                How::IsSubsetOf if !has => return Next::Return(Value::FALSE),
                How::IsDisjointFrom if has => return Next::Return(Value::FALSE),
                How::Intersection if has => {
                    let map = made(s);
                    need!(put(s, map, ELEMENT, true));
                }
                How::Difference if has => {
                    let map = made(s);
                    if let Some(position) = need!(put(s, map, ELEMENT, false)) {
                        Map::remove(s.interpreter.store, s.mem, map, position);
                    }
                }
                _ => {}
            }
            s.to(7)
        }
        // Each of the other's keys: its iterator takes the place of `keys`.
        20 => s.call(s.at(KEYS), other, &[], KEYS, 21),
        21 if s.at(KEYS).as_object().is_none() => {
            s.type_error("Result of the keys method is not an object")
        }
        21 => {
            let then = if how == How::Difference { 24 } else { 22 };
            s.get_name(s.at(KEYS), Name::NEXT, NEXT, then)
        }
        24 => s.run(Machine::StepIterator, [s.at(KEYS), s.at(NEXT)], NOW, 25),
        25 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return Next::Return(match how {
                    How::IsSupersetOf | How::IsDisjointFrom => Value::TRUE,
                    _ => result,
                });
            }
            let map = made(s);
            let asks_own = !matches!(how, How::Union | How::Difference);
            let is_own = asks_own && need!(put(s, own, NOW, false)).is_some();
            match how {
                How::Union => {
                    need!(put(s, map, NOW, true));
                }
                How::Intersection if is_own => {
                    need!(put(s, map, NOW, true));
                }
                How::Difference => {
                    if let Some(position) = need!(put(s, map, NOW, false)) {
                        Map::remove(s.interpreter.store, s.mem, map, position);
                    }
                }
                How::SymmetricDifference if is_own => {
                    if let Some(position) = need!(put(s, map, NOW, false)) {
                        Map::remove(s.interpreter.store, s.mem, map, position);
                    }
                }
                How::SymmetricDifference => {
                    need!(put(s, map, NOW, true));
                }
                How::IsSupersetOf if !is_own => return s.to(26),
                How::IsDisjointFrom if is_own => return s.to(26),
                _ => {}
            }
            s.to(24)
        }
        26 => s.run(Machine::CloseIterator, [s.at(KEYS), Value::FALSE], NOW, 27),
        _ => Next::Return(Value::FALSE),
    }
}
