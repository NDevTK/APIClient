//! ECMAScript §7.4 Operations on Iterator Objects. Where nobody can tell the difference, the engine iterates an array or a
//! text itself: the object stands in the iterator's place, and the count of what was taken in that of its `next`.

use crate::assumed::Assumed;
use crate::call::{Args, Invoke};
use crate::interpret::Interpreter;
use crate::machine::{A, B, C, Machine, Next, OWN, Step};
use crate::map::{Entry, Map};
use crate::need;
use crate::object::{Class, Elements, Object, ObjectValue, Row, array, tag};
use crate::operate;
use crate::property::{Got, Key, array_elements, elements};
use crate::realm::Intrinsic;
use crate::spot;
use crate::store::Name;
use crate::store::ShapeId;
use crate::text;
use crate::unknown::as_unknown;
use renderer_heap::{Cells, List, Mem, Ref, Value};

/// What the engine's own iteration came to.
pub enum Taken {
    /// The value, and what was taken with it.
    Value(Value, u32),
    Done,
    /// The element at the place is read by a machine: a getter or a proxy has it.
    Read(u32),
}

/// Elements a step copies.
const PIECE: u32 = 64;

impl Interpreter<'_> {
    /// Whether the engine may iterate the value itself: its @@iterator and what that makes are the realm's own.
    pub fn iterates_itself(&mut self, mem: &mut Mem, v: Value) -> bool {
        let (from, method, above, next) = if text::is_text(v) {
            (
                self.intrinsic(mem, Intrinsic::TextPrototype),
                Intrinsic::TextIterate,
                Intrinsic::TextIteratorPrototype,
                Intrinsic::TextIteratorNext,
            )
        } else {
            match v.as_object() {
                // Whether one of a text from outside ends where it does is asked by the iterator.
                Some(r) if mem.get(r).is(Class::Array) && !spot::is_open(mem, r) => (
                    r,
                    Intrinsic::ArrayValues,
                    Intrinsic::ArrayIteratorPrototype,
                    Intrinsic::ArrayIteratorNext,
                ),
                _ => return false,
            }
        };
        let got = self.get(mem, from, Key::Name(Name::ITERATOR));
        if !self.is_intrinsic(mem, got, method) {
            return false;
        }
        let above = self.intrinsic(mem, above);
        let got = self.get(mem, above, Key::Name(Name::NEXT));
        self.is_intrinsic(mem, got, next)
    }

    pub fn is_intrinsic(&self, mem: &Mem, got: Got, of: Intrinsic) -> bool {
        matches!(got, Got::Value(v) if v == Value::object(self.intrinsic(mem, of)))
    }

    /// The value at `at` of what the engine iterates itself.
    #[inline]
    pub fn take(&mut self, mem: &mut Mem, from: Value, at: u32) -> Taken {
        let Some(r) = from.as_object() else {
            return self.take_character(mem, from, at);
        };
        let of = mem.get(array_elements(mem.get(r)));
        if at >= of.length {
            return Taken::Done;
        }
        match of.list.get(mem, at) {
            Some(v) if v != Value::HOLE => Taken::Value(v, at + 1),
            _ => match self.get(mem, r, Key::Index(at)) {
                Got::Value(v) => Taken::Value(v, at + 1),
                Got::Absent => Taken::Value(Value::UNDEFINED, at + 1),
                Got::Getter(_) | Got::Proxy(_) | Got::Ask(_) => Taken::Read(at),
            },
        }
    }

    /// ECMAScript §22.1.3.36 String.prototype [ %Symbol.iterator% ] ( ): the code point of a text at a unit.
    pub fn take_character(&mut self, mem: &mut Mem, from: Value, at: u32) -> Taken {
        if at >= text::len(self.store, mem, from) {
            return Taken::Done;
        }
        let count = text::character(self.store, mem, from, at).1;
        Taken::Value(text::cut(self.store, mem, from, at, count), at + count)
    }

    /// An array of the values, which it takes over.
    pub fn array(&self, mem: &mut Mem, list: List) -> Value {
        let above = mem.get(self.realm).array_prototype;
        Value::object(self.array_under(mem, list, above))
    }

    pub fn array_under(&self, mem: &mut Mem, list: List, above: Ref<Object>) -> Ref<Object> {
        let (elements, new) = mem.make::<Elements>(0);
        (new.length, new.list) = (list.len(), list);
        let (r, object) = Object::make(mem, Class::Array, self.roots[2], above, 2);
        let elements = Value::handle::<{ tag::STATE }, _>(elements);
        object.set_own_cell(array::ELEMENTS, elements);
        r
    }

    /// ECMAScript §7.4.14 CreateIteratorResultObject ( value, done ).
    pub fn iterator_result(&self, mem: &mut Mem, value: Value, done: bool) -> Value {
        let above = mem.get(self.realm).object_prototype;
        let (r, object) = Object::make(mem, Class::Ordinary, self.roots[6], above, 2);
        object.fill(&[value, Value::boolean(done)]);
        Value::object(r)
    }

    /// Adds a value at the end of an array the engine is making.
    pub fn push(&self, mem: &mut Mem, r: Ref<Object>, value: Value) {
        let of = array_elements(mem.get(r));
        let list = std::mem::take(&mut mem.edit(of).list).push(mem, value);
        let of = mem.edit(of);
        (of.length, of.list) = (list.len(), list);
    }

    /// The values of an array that is nothing but a list, as the engine makes them for a call.
    pub fn list_of(&self, mem: &Mem, r: Ref<Object>) -> Cells {
        let of = mem.get(elements(mem, r).expect("an array has elements"));
        debug_assert!(
            of.list.len() == of.length,
            "an array the engine made has no holes at its end"
        );
        *of.list
    }

    /// The same of an array that is not used any more, which has none from now on: no two lists that are alive have the same places.
    pub fn taken_from(&self, mem: &mut Mem, r: Ref<Object>) -> List {
        debug_assert!(
            self.list_of(mem, r).len() == mem.get(array_elements(mem.get(r))).length,
            "an array the engine made is a list"
        );
        let of = array_elements(mem.get(r));
        let of = mem.edit(of);
        of.length = 0;
        std::mem::take(&mut of.list)
    }
}

/// §22.1.3.36 String.prototype [ %Symbol.iterator% ] ( ), of a text.
fn of_text(s: &mut Step<'_, '_>, text: Value) -> Value {
    let above = s
        .interpreter
        .intrinsic(s.mem, Intrinsic::TextIteratorPrototype);
    let own = [text, Value::int(0)];
    let iterator = s
        .interpreter
        .object_of(s.mem, Class::TextIterator, above, &own);
    Value::object(iterator)
}

/// The stage of `get_iterator` with a message in `OWN`.
const NO_ITERATOR: i32 = 9;

fn not_iterable(s: &mut Step<'_, '_>, of: Value) -> Next {
    if s.at(C) == Value::TRUE {
        let of = s.show(of);
        return s.type_error(&format!("{of} is not iterable"));
    }
    s.enter(NO_ITERATOR);
    Next::NotIterable { of, into: OWN }
}

/// ECMAScript §7.4.4 GetIterator ( obj, kind ) and §7.4.3 GetIteratorFromMethod ( obj, method ).
pub fn get_iterator(s: &mut Step<'_, '_>) -> Next {
    let from = s.at(A);
    let is_async = s.at(B) == Value::TRUE;
    match s.stage() {
        0 => {
            need!(s.take_iterable(A));
            let from = s.at(A);
            if as_unknown(from).is_some() {
                // The unknown text whose characters are asked for one by one.
                let above = s.interpreter.intrinsic(s.mem, Intrinsic::TextPrototype);
                let got = s.interpreter.get(s.mem, above, Key::Name(Name::ITERATOR));
                if is_async
                    || !s
                        .interpreter
                        .is_intrinsic(s.mem, got, Intrinsic::TextIterate)
                {
                    need!(s.take_examples(&[A], Assumed::Iterated));
                    return Next::More;
                }
                return Next::Return(of_text(s, from));
            }
            if from == Value::UNDEFINED || from == Value::NULL {
                return not_iterable(s, from);
            }
            let name = if is_async {
                Name::ASYNC_ITERATOR
            } else {
                Name::ITERATOR
            };
            s.get_name(from, name, OWN, 1)
        }
        1 if operate::is_callable(s.mem, s.at(OWN)) => s.call(s.at(OWN), from, &[], OWN, 2),
        1 if is_async && matches!(s.at(OWN), Value::UNDEFINED | Value::NULL) => {
            s.run(Machine::GetIterator, [from, Value::FALSE], OWN, 3)
        }
        1 => not_iterable(s, from),
        2 => {
            if s.at(OWN).as_object().is_none() {
                return s.type_error("Result of the Symbol.iterator method is not an object");
            }
            Next::Return(s.at(OWN))
        }
        // §27.1.6.1 CreateAsyncFromSyncIterator ( syncIteratorRecord ).
        3 => s.get_name(s.at(OWN), Name::NEXT, OWN + 1, 4),
        NO_ITERATOR => {
            let text = s.show(s.at(OWN));
            s.type_error(&text)
        }
        _ => {
            let above = s
                .interpreter
                .intrinsic(s.mem, Intrinsic::AsyncFromSyncPrototype);
            let shape = ShapeId::root(Class::AsyncFromSync.own());
            let (iterator, next) = (s.at(OWN), s.at(OWN + 1));
            let (r, object) = Object::make(s.mem, Class::AsyncFromSync, shape, above, 3);
            object.set_own_cell(0, iterator);
            object.set_own_cell(1, next);
            Next::Return(Value::object(r))
        }
    }
}

/// ECMAScript §7.4.8 IteratorStepValue ( iteratorRecord ): a hole where the iterator is done.
pub fn step(s: &mut Step<'_, '_>) -> Next {
    let result = s.at(OWN);
    match s.stage() {
        0 if !operate::is_callable(s.mem, s.at(B)) => s.uncallable(s.frame[B]),
        0 => s.call(s.at(B), s.at(A), &[], OWN, 1),
        1 => {
            if result.as_object().is_none() {
                let v = s.show(result);
                return s.type_error(&format!("Iterator result {v} is not an object"));
            }
            s.get_name(result, Name::DONE, C, 2)
        }
        2 => {
            if need!(s.truth(s.at(C))) {
                return Next::Return(Value::HOLE);
            }
            s.get_name(result, Name::VALUE, OWN, 3)
        }
        _ => Next::Return(result),
    }
}

/// ECMAScript §7.4.11 IteratorClose ( iteratorRecord, completion ).
pub fn close(s: &mut Step<'_, '_>) -> Next {
    let throws = s.at(B) == Value::TRUE;
    match s.stage() {
        0 => {
            if throws {
                s.catch_at(3);
            }
            s.get_name(s.at(A), Name::RETURN, OWN, 1)
        }
        1 => match need!(s.method(OWN)) {
            Some(method) => s.call(method, s.at(A), &[], OWN, 2),
            None => Next::Return(Value::UNDEFINED),
        },
        2 if !throws && s.at(OWN).as_object().is_none() => {
            let v = s.show(s.at(OWN));
            s.type_error(&format!("{v} is not an object"))
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// ECMAScript §13.2.4.1 Runtime Semantics: ArrayAccumulation of a spread element.
pub fn append_all(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN + 2;
    let (array, from) = (s.object(A), s.at(B));
    match s.stage() {
        0 => {
            need!(s.take_iterable(B));
            let from = s.at(B);
            if s.interpreter.iterates_itself(s.mem, from) {
                s.set_number(OWN, 0.0);
                return s.to(5);
            }
            s.run(Machine::GetIterator, [from, Value::FALSE], OWN, 1)
        }
        1 => s.get_name(s.at(OWN), Name::NEXT, OWN + 1, 2),
        2 => s.run(Machine::StepIterator, [s.at(OWN), s.at(OWN + 1)], NOW, 3),
        stage @ (3 | 6) => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return Next::Return(Value::UNDEFINED);
            }
            s.work.charge(1);
            s.interpreter.push(s.mem, array, v);
            s.to(stage - 1)
        }
        _ => {
            for _ in 0..PIECE {
                let at = s.number(OWN) as u32;
                match s.interpreter.take(s.mem, from, at) {
                    Taken::Value(v, next) => {
                        s.interpreter.push(s.mem, array, v);
                        s.set_number(OWN, f64::from(next));
                        s.work.charge(1);
                    }
                    Taken::Done => return Next::Return(Value::UNDEFINED),

                    Taken::Read(at) => {
                        s.set_number(OWN, f64::from(at + 1));
                        return s.get(from, Key::Index(at), NOW, 6);
                    }
                }
            }
            Next::More
        }
    }
}

/// Calls the first cell with the second as `this`, or constructs with it as new.target where the fourth is true. The
/// arguments are the values of an array the engine made.
pub fn call_with(s: &mut Step<'_, '_>) -> Next {
    let array = s.object(C);
    let list = s.interpreter.taken_from(s.mem, array);
    let row = Row::value(Row::of(s.mem, list));
    let arguments = Args::of_row(s.mem, row);
    let constructs = s.at(C + 1) == Value::TRUE;
    let (this, new_target) = if constructs {
        (Value::HOLE, s.at(B))
    } else {
        (s.at(B), Value::UNDEFINED)
    };
    Next::Tail(Invoke {
        callee: s.at(A),
        this,
        new_target,
        arguments,
    })
}

/// The next entry of a collection behind the one numbered `after`, which stood at `position - 1` when it was read: the
/// entry's position and what it is.
pub fn next_entry(mem: &Mem, map: Ref<Map>, position: u32, after: f64) -> Option<(u32, Entry)> {
    let stands = position
        .checked_sub(1)
        .and_then(|before| Map::entry(mem, map, before))
        .is_some_and(|entry| entry.beside.as_number() == Some(after));
    let mut position = if stands || position == 0 {
        position
    } else {
        Map::behind(mem, map, after)
    };
    let end = mem.get(map).end();
    while position < end {
        if let Some(entry) = Map::entry(mem, map, position) {
            return Some((position, entry));
        }
        position += 1;
    }
    None
}
