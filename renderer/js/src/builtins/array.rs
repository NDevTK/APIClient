//! ECMAScript §23.1 Array Objects. Each method works on any object with a length, as the standard says it, one element a
//! step where the element may run code.

use crate::assumed::Assumed;
use crate::builtins::{Constant, ConstantOf, Native, iterator, now, quick, steps, tail};
use crate::builtins::{array_async, typed_array};
use crate::call::{Args, is_constructor};
use crate::convert::Unary;
use crate::interpret::Interpreter;
use crate::machine::native::{A, ARGUMENTS, B, C, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{self, Early, Machine, Next, Step};
use crate::need;
use crate::object::{Class, Elements, Object, ObjectValue, Row, flag};
use crate::operate;
use crate::property::{self, Got, Key, array_elements};
use crate::reads;
use crate::realm::Intrinsic::{
    ArrayConstructor as OF, ArrayFrom, ArrayPrototype as PROTOTYPE, ArraySpecies, ArrayValues,
    Global,
};
use crate::spot::{self, Sort};
use crate::store::{HIDDEN, Name};
use crate::text;
use crate::unknown::{self, Question, as_unknown};
use renderer_content::code::Compare;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use std::cmp::Ordering;

pub const NATIVES: &[Native] = &[
    steps(Global, "Array", 1, 2, construct).constructor(OF, PROTOTYPE),
    steps(OF, "from", 1, 7, from).is(ArrayFrom),
    steps(
        OF,
        "fromAsync",
        1,
        array_async::CELLS,
        array_async::from_async,
    ),
    quick(
        OF,
        "isArray",
        1,
        |call| {
            let v = call.argument(0);
            let class = v.as_object().map(|r| call.mem.get(r).class());
            let is_simple = as_unknown(v).is_none() && class != Some(Class::Proxy);
            (is_simple && call.interpreter.spend(0))
                .then(|| Value::boolean(class == Some(Class::Array)))
        },
        1,
        |s| match s.stage() {
            0 => s.run(Machine::IsArray, [s.at(A)], OWN, 1),
            _ => Next::Return(s.at(OWN)),
        },
    ),
    steps(OF, "of", 0, 3, of),
    now(OF, "@@species", 0, |call| Ok(call.this))
        .getter()
        .is(ArraySpecies),
    steps(PROTOTYPE, "at", 1, 2, at),
    quick(PROTOTYPE, "concat", 1, concat_quickly, 7, concat),
    steps(PROTOTYPE, "copyWithin", 2, 6, copy_within),
    quick(
        PROTOTYPE,
        "entries",
        0,
        |call| iterate_quickly(call, iterator::ENTRIES),
        0,
        |s| iterate(s, iterator::ENTRIES),
    ),
    steps(PROTOTYPE, "every", 1, 6, |s| visit(s, Visit::Every)),
    steps(PROTOTYPE, "fill", 1, 4, fill),
    steps(PROTOTYPE, "filter", 1, 6, |s| visit(s, Visit::Filter)),
    steps(PROTOTYPE, "find", 1, 6, |s| visit(s, Visit::Find)),
    steps(PROTOTYPE, "findIndex", 1, 6, |s| visit(s, Visit::FindIndex)),
    steps(PROTOTYPE, "findLast", 1, 6, |s| visit(s, Visit::FindLast)),
    steps(PROTOTYPE, "findLastIndex", 1, 6, |s| {
        visit(s, Visit::FindLastIndex)
    }),
    steps(PROTOTYPE, "flat", 0, 4, flat),
    steps(PROTOTYPE, "flatMap", 1, 4, flat_map),
    steps(PROTOTYPE, "forEach", 1, 6, |s| visit(s, Visit::Each)),
    steps(PROTOTYPE, "includes", 1, 3, |s| {
        index_of(s, Search::Includes)
    }),
    steps(PROTOTYPE, "indexOf", 1, 3, |s| index_of(s, Search::First)),
    steps(PROTOTYPE, "join", 1, 5, join),
    quick(
        PROTOTYPE,
        "keys",
        0,
        |call| iterate_quickly(call, iterator::KEYS),
        0,
        |s| iterate(s, iterator::KEYS),
    ),
    steps(PROTOTYPE, "lastIndexOf", 1, 3, |s| {
        index_of(s, Search::Last)
    }),
    steps(PROTOTYPE, "map", 1, 6, |s| visit(s, Visit::Map)),
    quick(PROTOTYPE, "pop", 0, pop_quickly, 2, pop),
    quick(PROTOTYPE, "push", 1, push_quickly, 2, push),
    steps(PROTOTYPE, "reduce", 1, 5, |s| reduce(s, false)),
    steps(PROTOTYPE, "reduceRight", 1, 5, |s| reduce(s, true)),
    steps(PROTOTYPE, "reverse", 0, 5, reverse),
    quick(PROTOTYPE, "shift", 0, shift_quickly, 4, shift),
    quick(PROTOTYPE, "slice", 2, slice_quickly, 6, slice),
    steps(PROTOTYPE, "some", 1, 6, |s| visit(s, Visit::Some)),
    steps(PROTOTYPE, "sort", 1, 5, sort),
    steps(PROTOTYPE, "splice", 2, 8, splice),
    steps(PROTOTYPE, "toLocaleString", 0, 5, to_locale_text),
    steps(PROTOTYPE, "toReversed", 0, 4, to_reversed),
    steps(PROTOTYPE, "toSorted", 1, 5, to_sorted),
    steps(PROTOTYPE, "toSpliced", 2, 6, to_spliced),
    steps(PROTOTYPE, "toString", 0, 1, to_text),
    steps(PROTOTYPE, "unshift", 1, 4, unshift),
    quick(
        PROTOTYPE,
        "values",
        0,
        |call| iterate_quickly(call, iterator::VALUES),
        0,
        |s| iterate(s, iterator::VALUES),
    )
    .is(ArrayValues),
    steps(PROTOTYPE, "with", 2, 5, with),
];

pub const CONSTANTS: &[ConstantOf] = &[(
    PROTOTYPE,
    "@@iterator",
    Constant::Same(PROTOTYPE, "values"),
    HIDDEN,
)];

/// The cell of a method's object, once it is one, and of its length.
const O: usize = THIS;
const LENGTH: usize = OWN;
const AT: usize = OWN + 1;
const NOW: usize = OWN + 2;
const OUT: usize = OWN + 3;

const MOST: f64 = 9007199254740991.0;
const TOO_LONG: &str = "Pushing elements past the largest length an object can have";

/// Reads `this` as an object and its length: ECMAScript §7.3.19 LengthOfArrayLike ( obj ), in the stages 0 and 1.
fn begin(s: &mut Step<'_, '_>, says_name: bool, then: i32) -> Next {
    match s.stage() {
        0 if typed_array::is_method(s) => {
            let (_, length) = need!(typed_array::validate(s, s.frame[THIS]));
            s.give(LENGTH, Value::number(f64::from(length)), then)
        }
        0 if says_name && matches!(s.at(THIS), Value::UNDEFINED | Value::NULL) => {
            s.called_on_nothing()
        }
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
            s.set(O, Value::object(r));
            need!(s.ask_end(r));
            if s.mem.get(r).is(Class::Array) {
                let length = s.mem.get(array_elements(s.mem.get(r))).length;
                return s.give(LENGTH, Value::number(f64::from(length)), then);
            }
            s.get_name(Value::object(r), Name::LENGTH, LENGTH, 1)
        }
        _ => s.convert(Unary::Length, LENGTH, then),
    }
}

impl Step<'_, '_> {
    /// The key of an index, which past 2^32 - 2 is a name.
    pub fn key_at(&self, index: f64) -> Key {
        self.interpreter.key(self.mem, Value::number(index))
    }

    /// The element at an index into the cell, or a hole if the object has none.
    pub fn element(&mut self, of: Value, index: f64, into: usize, then: i32) -> Next {
        self.work.charge(1);
        if let Some(v) = in_row(self.mem, of, index) {
            return self.give(into, v, then);
        }
        let key = self.key_at(index);
        let r = of.as_object().expect("an object with elements");
        match self.interpreter.get(self.mem, r, key) {
            Got::Value(v) => self.give(into, v, then),
            Got::Ask(question) => Next::Ask(question),
            // An element that a typed array lost on the way is undefined to its own methods.
            Got::Absent if typed_array::is_method(self) => self.give(into, Value::UNDEFINED, then),
            Got::Absent => self.give(into, Value::HOLE, then),
            Got::Getter(getter) => self.call(getter, of, &[], into, then),
            Got::Proxy(_) => self.run(Machine::GetIfHas, [of, key.kept()], into, then),
        }
    }

    /// Adds a value at the end of what a method makes: ECMAScript §7.3.7 CreateDataPropertyOrThrow at the index.
    pub fn create_at(&mut self, on: Ref<Object>, index: f64, v: Value, then: i32) -> Next {
        let object = self.mem.get(on);
        if object.is(Class::Array) && !object.has(flag::FIXED) {
            let of = self.mem.get(array_elements(object));
            let dense = of.sparse.is_none() && of.list.len() == of.length;
            if dense && f64::from(of.length) == index && of.fixed_length == 0 {
                self.interpreter.push(self.mem, on, v);
                return self.to(then);
            }
        }
        let key = self.key_at(index);
        self.create(on, key, v, then)
    }

    /// ECMAScript §7.3.4 Set ( O, P, V, true ) of the length.
    pub fn set_length(&mut self, r: Ref<Object>, length: f64, then: i32) -> Next {
        self.put(r, Key::Name(Name::LENGTH), Value::number(length), then)
    }

    /// ECMAScript §7.3.9 DeletePropertyOrThrow ( O, P ).
    fn delete_at(&mut self, r: Ref<Object>, index: f64, then: i32) -> Next {
        let key = self.key_at(index);
        if !self.mem.get(r).is(Class::Proxy) && self.interpreter.delete(self.mem, r, key) {
            return self.to(then);
        }
        let given = [Value::object(r), key.kept(), Value::TRUE];
        self.run(Machine::Delete, given, machine::cell::INTO as usize, then)
    }

    /// ECMAScript §10.4.2.2 ArrayCreate ( length ).
    pub fn new_array(&mut self, length: f64) -> Result<Value, Next> {
        if length > 4294967295.0 {
            return Err(self.range_error("Invalid array length"));
        }
        let array = self.array(List::default());
        let r = array.as_object().expect("an array");
        let of = array_elements(self.mem.get(r));
        self.mem.edit(of).length = length as u32;
        Ok(array)
    }

    /// An index counted from the end if it is negative, inside of 0 to `length`.
    pub fn relative(&self, cell: usize, length: f64, otherwise: f64) -> f64 {
        match self.at(cell) {
            Value::UNDEFINED => otherwise,
            _ => {
                let v = self.number(cell);
                if v < 0.0 {
                    (length + v).max(0.0)
                } else {
                    v.min(length)
                }
            }
        }
    }

    /// Converts an argument to an integer unless it is undefined.
    pub fn maybe_integer(&mut self, cell: usize, then: i32) -> Next {
        if self.at(cell) == Value::UNDEFINED {
            return self.to(then);
        }
        self.convert(Unary::Integer, cell, then)
    }
}

/// ECMAScript §7.3.12 HasProperty and then §7.3.2 Get: a hole if the object has no such property.
pub fn get_if_has(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C};
    let key = s.key(B);
    match s.stage() {
        0 => s.has(s.object(A), key, C, 1),
        1 if s.at(C) == Value::FALSE => Next::Return(Value::HOLE),
        1 => s.get(s.at(A), key, C, 2),
        _ => Next::Return(s.at(C)),
    }
}

/// ECMAScript §7.2.2 IsArray ( argument ): one proxy a step.
pub fn is_array(s: &mut Step<'_, '_>) -> Next {
    use machine::A;
    if spot::of(s.mem, s.at(A)).is_some() {
        let is_list = Question::Is(s.at(A), Sort::List);
        let is_list = unknown::fixed(s.interpreter.store, s.mem, is_list).ok_or(Next::Ask(is_list));
        return s.return_boolean(need!(is_list));
    }
    need!(s.take_sort(A, false, Assumed::IsArray));
    let Some(r) = s.at(A).as_object() else {
        return Next::Return(Value::FALSE);
    };
    if spot::opens(s.interpreter, s.mem, r, Key::Index(0)) {
        need!(spot::turns(s.interpreter, s.mem, r).map_err(Next::Ask));
    }
    let object = s.mem.get(r);
    if !object.is(Class::Proxy) {
        return s.return_boolean(object.is(Class::Array));
    }
    let (target, handler) = (object.own_cell(0), object.own_cell(1));
    if handler == Value::NULL {
        return s.type_error("Cannot perform 'IsArray' on a proxy that has been revoked");
    }
    s.work.charge(1);
    s.give(A, target, 0)
}

const NO_SPECIES: &str = "object.constructor[Symbol.species] is not a constructor";

/// ECMAScript §23.1.3.1.1 ArraySpeciesCreate ( originalArray, length ).
pub fn array_species(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C};
    let made = s.at(C);
    match s.stage() {
        0 => {
            if let Some(r) = s.at(A).as_object()
                && s.mem.get(r).is(Class::Array)
                && makes_arrays(s.interpreter, s.mem, r)
            {
                let length = s.number(B);
                return Next::Return(need!(s.new_array(length)));
            }
            s.run(Machine::IsArray, [s.at(A)], C, 1)
        }
        1 if made == Value::FALSE => s.give(C, Value::UNDEFINED, 3),
        1 => s.get_name(s.at(A), Name::CONSTRUCTOR, C, 2),
        2 => {
            let Some(r) = made.as_object() else {
                return match made {
                    Value::UNDEFINED => s.to(3),
                    _ => s.type_error(NO_SPECIES),
                };
            };
            // Step 4: the Array of another realm stands for this one's.
            let of = s.mem.get(r);
            if s.interpreter.leaves_realm(s.mem, of) && s.interpreter.is_own(s.mem, r, OF) {
                return s.give(C, Value::UNDEFINED, 3);
            }
            s.get_name(made, Name::SPECIES, C, 3)
        }
        3 => {
            if made == Value::UNDEFINED || made == Value::NULL {
                let length = s.number(B);
                return Next::Return(need!(s.new_array(length)));
            }
            if !is_constructor(s.interpreter, s.mem, made) {
                return s.type_error(NO_SPECIES);
            }
            if made == Value::object(s.interpreter.intrinsic(s.mem, OF)) {
                let length = s.number(B);
                return Next::Return(need!(s.new_array(length)));
            }
            s.construct(made, &[s.frame[B]], C, 4)
        }
        _ => Next::Return(made),
    }
}

/// §23.1.1.1 Array ( ...values ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let from = match s.at(NEW_TARGET) {
                Value::UNDEFINED => s.at(CALLEE),
                from => from,
            };
            s.get_name(from, Name::PROTOTYPE, OWN, 1)
        }
        _ => {
            let above = s.class_above(OWN);
            let count = s.count();
            let mut one = s.at(A);
            if count == 1 && unknown::example(s.mem, one).is_some_and(|v| v.as_number().is_some()) {
                one = need!(s.assume(one, Assumed::Length));
            }
            let mut length = None;
            let list = if let (1, Some(v)) = (count, one.as_number()) {
                if f64::from(v as u32) != v {
                    return s.range_error("Invalid array length");
                }
                length = Some(v as u32);
                List::default()
            } else if count > 4 {
                std::mem::take(&mut s.mem.edit(s.row(ARGUMENTS)).cells)
            } else {
                let given: Vec<_> = (0..count).map(|i| s.argument(i)).collect();
                List::default().extend(s.mem, given)
            };
            let r = s.interpreter.array_under(s.mem, list, above);
            if let Some(length) = length {
                let of = array_elements(s.mem.get(r));
                s.mem.edit(of).length = length;
            }
            Next::Return(Value::object(r))
        }
    }
}

/// §23.1.2.1 Array.from ( items [ , mapper [ , thisArg ] ] ).
fn from(s: &mut Step<'_, '_>) -> Next {
    const ITERATOR: usize = OWN + 4;
    const NEXT: usize = OWN + 5;
    const DIRECT: usize = OWN + 6;
    let (items, mapper) = (s.at(A), s.at(B));
    let make = |s: &mut Step<'_, '_>, length: Option<f64>, then: i32| {
        let of = s.at(THIS);
        if !is_constructor(s.interpreter, s.mem, of) {
            let array = need!(s.new_array(length.unwrap_or(0.0)));
            return s.give(OUT, array, then);
        }
        let given = length.map(Value::number);
        s.construct(of, given.as_slice(), OUT, then)
    };
    match s.stage() {
        0 => {
            if mapper != Value::UNDEFINED {
                need!(s.callback(mapper));
            }
            s.set(AT, Value::int(0));
            s.set(DIRECT, Value::FALSE);
            need!(s.take_iterable(A));
            let items = s.at(A);
            if as_unknown(items).is_some() {
                return s.to(20);
            }
            s.get_name(items, Name::ITERATOR, NOW, 1)
        }
        1 => match need!(s.method(NOW)) {
            None => s.to(10),
            Some(_) => make(s, None, 2),
        },
        // An unknown text.
        20 => make(s, None, 21),
        21 => s.run(Machine::GetIterator, [items, Value::FALSE], ITERATOR, 3),
        2 => {
            if s.interpreter.iterates_itself(s.mem, items) {
                s.set(DIRECT, Value::TRUE);
                s.set(ITERATOR, Value::int(0));
                return s.to(4);
            }
            s.call(s.at(NOW), items, &[], ITERATOR, 3)
        }
        3 => {
            if s.at(ITERATOR).as_object().is_none() {
                return s.type_error("Result of the Symbol.iterator method is not an object");
            }
            s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 4)
        }
        4 if s.at(DIRECT) == Value::TRUE => {
            use crate::iterate::Taken;
            let at = s.number(ITERATOR) as u32;
            match s.interpreter.take(s.mem, items, at) {
                Taken::Value(v, next) => {
                    s.set_number(ITERATOR, f64::from(next));
                    s.give(NOW, v, 5)
                }
                Taken::Done => s.give(NOW, Value::HOLE, 5),
                Taken::Read(at) => {
                    s.set_number(ITERATOR, f64::from(at) + 1.0);
                    s.get(items, Key::Index(at), NOW, 5)
                }
            }
        }
        4 => {
            s.catch_no_more();
            s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], NOW, 5)
        }
        5 => {
            let at = s.number(AT);
            if s.at(NOW) == Value::HOLE {
                return s.set_length(s.object(OUT), at, 9);
            }
            if s.at(DIRECT) == Value::FALSE {
                s.catch_at(8);
            }
            if mapper == Value::UNDEFINED {
                return s.to(6);
            }
            s.call(mapper, s.at(C), &[s.at(NOW), Value::number(at)], NOW, 6)
        }
        6 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            s.create_at(s.object(OUT), at, v, 4)
        }
        // A throw of the mapper or of the definition closes the iterator.
        8 => {
            let thrown = s.caught();
            s.set(NOW, thrown);
            s.run(
                Machine::CloseIterator,
                [s.at(ITERATOR), Value::TRUE],
                NEXT,
                7,
            )
        }
        7 => Next::Throw(s.at(NOW)),
        9 => Next::Return(s.at(OUT)),
        // What has no iterator is read by its length.
        10 => {
            let r = need!(s.to_object(items));
            s.set(A, Value::object(r));
            s.get_name(Value::object(r), Name::LENGTH, LENGTH, 11)
        }
        11 => s.convert(Unary::Length, LENGTH, 12),
        12 => {
            let length = s.number(LENGTH);
            make(s, Some(length), 13)
        }
        13 => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return s.set_length(s.object(OUT), at, 9);
            }
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(items, key, NOW, 14)
        }
        14 => {
            if mapper == Value::UNDEFINED {
                return s.to(15);
            }
            let at = s.at(AT);
            s.call(mapper, s.at(C), &[s.at(NOW), at], NOW, 15)
        }
        _ => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            let key = s.key_at(at);
            s.create(s.object(OUT), key, v, 13)
        }
    }
}

/// §23.1.2.3 Array.of ( ...items ).
fn of(s: &mut Step<'_, '_>) -> Next {
    const MADE: usize = OWN + 2;
    let count = s.count() as f64;
    match s.stage() {
        0 => {
            s.set(AT, Value::int(0));
            if is_constructor(s.interpreter, s.mem, s.frame[THIS]) {
                return s.construct(s.at(THIS), &[Value::number(count)], MADE, 1);
            }
            let array = need!(s.new_array(count));
            s.give(MADE, array, 1)
        }
        1 => {
            let at = s.number(AT);
            if at == count {
                return s.set_length(s.object(MADE), count, 2);
            }
            let v = s.argument(at as usize);
            s.set_number(AT, at + 1.0);
            let key = s.key_at(at);
            s.create(s.object(MADE), key, v, 1)
        }
        _ => Next::Return(s.at(MADE)),
    }
}

/// §23.1.3.1 Array.prototype.at ( index ).
pub fn at(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, A, 3),
        3 => {
            let (length, at) = (s.number(LENGTH), s.number(A));
            let at = if at < 0.0 { length + at } else { at };
            if at < 0.0 || at >= length {
                return Next::Return(Value::UNDEFINED);
            }
            let key = s.key_at(at);
            s.get(s.at(O), key, AT, 4)
        }
        _ => Next::Return(s.at(AT)),
    }
}

/// Puts the object there that a value stands for of which IsArray said that it is one.
fn as_list(s: &mut Step<'_, '_>, cell: usize) -> Early<()> {
    s.take_for(cell, Sort::List)?;
    let r = s.to_object(s.at(cell))?;
    s.set(cell, Value::object(r));
    Ok(())
}

/// §23.1.3.2 Array.prototype.concat ( ...items ).
fn concat(s: &mut Step<'_, '_>) -> Next {
    const ITEM: usize = OWN + 4;
    const ITEMS: usize = OWN + 5;
    const COUNT: usize = OWN + 6;
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
            s.set(O, Value::object(r));
            s.set(COUNT, Value::int(0));
            s.set(ITEMS, Value::int(-1));
            s.run(Machine::ArraySpecies, [s.at(O), Value::int(0)], OUT, 1)
        }
        // The next item, `this` first.
        1 => {
            let at = s.number(ITEMS);
            if at as i64 >= s.count() as i64 {
                let end = s.number(COUNT);
                return s.set_length(s.object(OUT), end, 9);
            }
            let item = if at < 0.0 {
                s.at(O)
            } else {
                s.argument(at as usize)
            };
            s.set(ITEM, item);
            s.set_number(ITEMS, at + 1.0);
            // Of a value in a JSON text the path says whether it is a list, whatever stands there in the text at hand. Another unknown is spread where its example is.
            if spot::of(s.mem, item).is_some() {
                return s.run(Machine::IsArray, [item], NOW, 11);
            }
            let object = unknown::example(s.mem, item).filter(|v| v.as_object().is_some());
            if object.is_none() {
                return s.to(8);
            }
            let object = need!(s.assume(item, Assumed::Object));
            s.set(ITEM, object);
            s.get_name(object, Name::IS_CONCAT_SPREADABLE, NOW, 2)
        }
        2 if s.at(NOW) != Value::UNDEFINED => {
            let yes = need!(s.truth(s.frame[NOW]));
            s.to(if yes { 4 } else { 8 })
        }
        2 => s.run(Machine::IsArray, [s.at(ITEM)], NOW, 3),
        3 => {
            let spread = s.at(NOW) == Value::TRUE;
            s.to(if spread { 4 } else { 8 })
        }
        11 if s.at(NOW) == Value::TRUE => {
            need!(as_list(s, ITEM));
            s.get_name(s.at(ITEM), Name::IS_CONCAT_SPREADABLE, NOW, 2)
        }
        11 => s.to(8),
        4 => s.get_name(s.at(ITEM), Name::LENGTH, LENGTH, 5),
        5 => s.convert(Unary::Length, LENGTH, 6),
        6 => {
            if s.number(COUNT) + s.number(LENGTH) > MOST {
                return s.type_error(TOO_LONG);
            }
            s.set(AT, Value::int(0));
            s.to(7)
        }
        7 => {
            let at = s.number(AT);
            if at == s.number(LENGTH) {
                let count = s.number(COUNT) + at;
                s.set_number(COUNT, count);
                return s.to(1);
            }
            let to = s.number(COUNT) + at;
            let most = s.number(LENGTH) - at;
            if let Some(moved) = moves(s, (s.at(ITEM), at), (s.at(OUT), to), most) {
                s.set_number(AT, at + f64::from(moved));
                return s.to(7);
            }
            s.element(s.frame[ITEM], at, NOW, 10)
        }
        10 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            if v == Value::HOLE {
                return s.to(7);
            }
            let to = s.number(COUNT) + at;
            s.create_at(s.object(OUT), to, v, 7)
        }
        8 => {
            let (count, item) = (s.number(COUNT), s.at(ITEM));
            if count >= MOST {
                return s.type_error(TOO_LONG);
            }
            s.set_number(COUNT, count + 1.0);
            s.create_at(s.object(OUT), count, item, 1)
        }
        _ => Next::Return(s.at(OUT)),
    }
}

/// §23.1.3.4 Array.prototype.copyWithin ( target, start [ , end ] ).
fn copy_within(s: &mut Step<'_, '_>) -> Next {
    const FROM: usize = OWN + 3;
    const TO: usize = OWN + 4;
    const LEFT: usize = OWN + 5;
    let length = s.at(LENGTH).as_number().unwrap_or(0.0);
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, A, 3),
        3 => s.convert(Unary::Integer, B, 4),
        4 => s.maybe_integer(C, 5),
        5 => {
            let (to, from) = (s.relative(A, length, 0.0), s.relative(B, length, 0.0));
            let end = s.relative(C, length, length);
            let count = (end - from).min(length - to);
            // Backwards where the target lies inside of what is copied.
            let back = from < to && to < from + count;
            s.set_number(AT, if back { -1.0 } else { 1.0 });
            let last = if back { (count - 1.0).max(0.0) } else { 0.0 };
            s.set_number(FROM, from + last);
            s.set_number(TO, to + last);
            s.set_number(LEFT, count);
            s.to(6)
        }
        6 => {
            if s.number(LEFT) <= 0.0 {
                return Next::Return(s.at(O));
            }
            let from = s.number(FROM);
            s.element(s.frame[O], from, NOW, 7)
        }
        _ => {
            let (by, from, to) = (s.number(AT), s.number(FROM), s.number(TO));
            let left = s.number(LEFT) - 1.0;
            s.set_number(FROM, from + by);
            s.set_number(TO, to + by);
            s.set_number(LEFT, left);
            let v = s.at(NOW);
            if v == Value::HOLE {
                return s.delete_at(s.object(O), to, 6);
            }
            let key = s.key_at(to);
            s.put(s.object(O), key, v, 6)
        }
    }
}

/// §23.1.3.5 Array.prototype.entries ( ), §23.1.3.19 keys and §23.1.3.38 values.
fn iterate(s: &mut Step<'_, '_>, how: i32) -> Next {
    let r = need!(s.to_object(s.frame[THIS]));
    Next::Return(iterator::of_array(s.interpreter, s.mem, r, how))
}

fn iterate_quickly(call: &mut super::Call<'_, '_>, how: i32) -> Option<Value> {
    let r = call.this.as_object()?;
    let fits = call.interpreter.spend(0);
    fits.then(|| iterator::of_array(call.interpreter, call.mem, r, how))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Visit {
    Every,
    Some,
    Each,
    Map,
    Filter,
    Find,
    FindIndex,
    FindLast,
    FindLastIndex,
}

/// The methods that call a function for each element: §23.1.3.6 every, §23.1.3.8 filter, §23.1.3.12.1 FindViaPredicate (
/// O, len, direction, predicate, thisArg ), §23.1.3.15 forEach, §23.1.3.21 map and §23.1.3.29 some.
/// Goes on with the element at an index that the list of the array has, if it has one there: the callback is called with it, and gives its answer to
/// the cell.
fn visits(s: &mut Step<'_, '_>, at: f64, answer: usize) -> Option<Next> {
    let v = in_row(s.mem, s.at(O), at).filter(|_| at < s.number(LENGTH))?;
    s.work.charge(1);
    s.set_number(AT, at);
    s.set(NOW, v);
    let given = [v, s.at(AT), s.at(O)];
    Some(s.call(s.at(A), s.at(B), &given, answer, 5))
}

pub fn visit(s: &mut Step<'_, '_>, how: Visit) -> Next {
    const COUNT: usize = OWN + 4;
    const ANSWER: usize = OWN + 5;
    let finds = matches!(
        how,
        Visit::Find | Visit::FindIndex | Visit::FindLast | Visit::FindLastIndex
    );
    let back = matches!(how, Visit::FindLast | Visit::FindLastIndex);
    let callback = s.at(A);
    match s.stage() {
        0 | 1 => begin(s, true, 2),
        2 => {
            need!(s.callback(callback));
            let last = s.number(LENGTH) - 1.0;
            s.set_number(AT, if back { last } else { 0.0 });
            s.set(COUNT, Value::int(0));
            match how {
                Visit::Map => s.run(Machine::ArraySpecies, [s.at(O), s.at(LENGTH)], OUT, 3),
                Visit::Filter => s.run(Machine::ArraySpecies, [s.at(O), Value::int(0)], OUT, 3),
                _ => s.to(3),
            }
        }
        3 => {
            let at = s.number(AT);
            if at < 0.0 || at >= s.number(LENGTH) {
                return Next::Return(match how {
                    Visit::Every => Value::TRUE,
                    Visit::Some => Value::FALSE,
                    Visit::Map | Visit::Filter => s.at(OUT),
                    Visit::FindIndex | Visit::FindLastIndex => Value::int(-1),
                    _ => Value::UNDEFINED,
                });
            }
            if finds {
                let key = s.key_at(at);
                s.work.charge(1);
                return s.get(s.at(O), key, NOW, 4);
            }
            match visits(s, at, ANSWER) {
                Some(next) => next,
                None => s.element(s.frame[O], at, NOW, 4),
            }
        }
        4 => {
            let (at, v) = (s.at(AT), s.at(NOW));
            if v == Value::HOLE {
                let next = s.number(AT) + 1.0;
                s.set_number(AT, next);
                return s.to(3);
            }
            s.call(callback, s.at(B), &[v, at, s.at(O)], ANSWER, 5)
        }
        _ => {
            let (at, v, answer) = (s.number(AT), s.at(NOW), s.at(ANSWER));
            let asks = !matches!(how, Visit::Each | Visit::Map);
            let yes = asks && need!(s.truth(answer));
            s.set_number(AT, if back { at - 1.0 } else { at + 1.0 });
            match how {
                Visit::Each => {
                    let next = visits(s, at + 1.0, ANSWER);
                    return next.unwrap_or_else(|| s.to(3));
                }
                Visit::Map if appends(s.mem, s.frame[OUT], at, &[answer]) => {
                    let next = visits(s, at + 1.0, ANSWER);
                    return next.unwrap_or_else(|| s.to(3));
                }
                Visit::Map => {
                    let key = s.key_at(at);
                    return s.create(s.object(OUT), key, answer, 3);
                }
                _ => {}
            }
            match how {
                Visit::Every if !yes => Next::Return(Value::FALSE),
                Visit::Some if yes => Next::Return(Value::TRUE),
                Visit::Filter if yes => {
                    let count = s.number(COUNT);
                    s.set_number(COUNT, count + 1.0);
                    s.create_at(s.object(OUT), count, v, 3)
                }
                Visit::Find | Visit::FindLast if yes => Next::Return(v),
                Visit::FindIndex | Visit::FindLastIndex if yes => Next::Return(Value::number(at)),
                _ => s.to(3),
            }
        }
    }
}

/// ECMAScript §7.2.13 IsStrictlyEqual ( x, y ) or, with `zero`, §7.2.10 SameValueZero ( x, y ), which the path is asked where one
/// of the two is unknown.
pub fn is_same(s: &Step<'_, '_>, a: Value, b: Value, zero: bool) -> Result<bool, Next> {
    let store = s.interpreter.store;
    match (as_unknown(a), as_unknown(b)) {
        (None, None) if zero => return Ok(operate::same_value_zero(store, s.mem, a, b)),
        (None, None) => return Ok(operate::strictly_equal(store, s.mem, a, b)),
        (Some(a), Some(b)) if zero && a == b => return Ok(true),
        _ => {}
    }
    // The two differ where both are NaN, which nothing in JSON is.
    let is_no_nan = |v: Value| match unknown::known(s.mem, v) {
        Some(v) => !v.as_number().is_some_and(f64::is_nan),
        None => {
            let is_other = unknown::sort(s.mem, v).is_some_and(|sort| sort != Sort::Number);
            is_other || spot::of(s.mem, v).is_some()
        }
    };
    if zero && !is_no_nan(a) && !is_no_nan(b) {
        return Err(Next::Gap("whether an unknown is the same NaN"));
    }
    let question = Question::Compare(Compare::StrictEqual, a, b);
    unknown::fixed(store, s.mem, question).ok_or(Next::Ask(question))
}

/// §23.1.3.7 Array.prototype.fill ( value [ , start [ , end ] ] ).
fn fill(s: &mut Step<'_, '_>) -> Next {
    const END: usize = OWN + 3;
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, B, 3),
        3 => s.maybe_integer(C, 4),
        4 => {
            let length = s.number(LENGTH);
            let (from, to) = (s.relative(B, length, 0.0), s.relative(C, length, length));
            s.set_number(AT, from);
            s.set_number(END, to);
            s.to(5)
        }
        _ => {
            let at = s.number(AT);
            if at >= s.number(END) {
                return Next::Return(s.at(O));
            }
            s.set_number(AT, at + 1.0);
            s.work.charge(1);
            let (key, v) = (s.key_at(at), s.at(A));
            s.put(s.object(O), key, v, 5)
        }
    }
}

/// §23.1.3.13 Array.prototype.flat ( [ depth ] ).
fn flat(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 if s.at(A) == Value::UNDEFINED => s.give(A, Value::int(1), 3),
        2 => s.convert(Unary::Integer, A, 3),
        3 => s.run(Machine::ArraySpecies, [s.at(O), Value::int(0)], OUT, 4),
        4 => {
            let undefined = Value::UNDEFINED;
            let source = source_of(s);
            let given = [s.at(OUT), source, s.at(A), undefined, undefined];
            s.run(Machine::Flatten, given, NOW, 5)
        }
        _ => Next::Return(s.at(OUT)),
    }
}

/// §23.1.3.14 Array.prototype.flatMap ( mapperFunction [ , thisArg ] ).
fn flat_map(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            need!(s.callback(s.frame[A]));
            s.run(Machine::ArraySpecies, [s.at(O), Value::int(0)], OUT, 3)
        }
        3 => {
            let given = [s.at(OUT), source_of(s), Value::int(1), s.at(A), s.at(B)];
            s.run(Machine::Flatten, given, NOW, 4)
        }
        _ => Next::Return(s.at(OUT)),
    }
}

/// What `flatten_into` begins with, whose length was read before.
fn source_of(s: &mut Step<'_, '_>) -> Value {
    let source = [s.at(O), s.at(LENGTH), Value::int(0)];
    let source = List::default().extend(s.mem, source);
    Row::value(Row::of(s.mem, source))
}

/// §23.1.3.13.1 FlattenIntoArray ( target, source, sourceLen, start, depth [ , mapperFunction [ , thisArg ] ] ): the arrays
/// inside of one another wait in a `Row`, three values each: the array, its length and the next index. The source is there at first.
pub fn flatten_into(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    const WAITING: usize = OWN;
    const COUNT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const LENGTH: usize = OWN + 3;
    const AT: usize = OWN + 4;
    let mapper = s.at(D);
    match s.stage() {
        0 => {
            s.set(WAITING, s.at(B));
            for cell in [COUNT, LENGTH, AT] {
                s.set(cell, Value::int(0));
            }
            s.to(3)
        }
        1 => s.convert(Unary::Length, LENGTH, 2),
        2 => {
            s.set(AT, Value::int(0));
            s.to(3)
        }
        3 => {
            let at = s.number(AT);
            if at < s.number(LENGTH) {
                s.set_number(AT, at + 1.0);
                return s.element(s.frame[B], at, NOW, 4);
            }
            let row = s.row(WAITING);
            let list = *s.mem.get(row).cells;
            let Some(last) = list.len().checked_sub(3) else {
                return Next::Return(Value::UNDEFINED);
            };
            for (i, cell) in [B, LENGTH, AT].into_iter().enumerate() {
                let v = list.get(s.mem, last + i as u32).expect("three values");
                s.set(cell, v);
            }
            let list = std::mem::take(&mut s.mem.edit(row).cells).cut(s.mem, last);
            s.mem.edit(row).cells = list;
            Next::More
        }
        4 if s.at(NOW) == Value::HOLE => s.to(3),
        4 => {
            let inside = s.mem.get(s.row(WAITING)).cells.len();
            if mapper == Value::UNDEFINED || inside > 0 {
                return s.to(5);
            }
            let at = Value::number(s.number(AT) - 1.0);
            s.call(mapper, s.at(D + 1), &[s.at(NOW), at, s.at(B)], NOW, 5)
        }
        5 => {
            let depth = f64::from(s.mem.get(s.row(WAITING)).cells.len() / 3);
            if depth >= s.number(C) {
                return s.to(7);
            }
            let v = s.at(NOW);
            s.run(Machine::IsArray, [v], machine::cell::INTO as usize, 6)
        }
        6 if s.at(machine::cell::INTO as usize) == Value::TRUE => {
            need!(as_list(s, NOW));
            let row = s.row(WAITING);
            for cell in [B, LENGTH, AT] {
                let v = s.at(cell);
                Row::push(s.mem, row, v);
            }
            let inner = s.at(NOW);
            s.set(B, inner);
            s.get_name(inner, Name::LENGTH, LENGTH, 1)
        }
        _ => {
            let (count, v) = (s.number(COUNT), s.at(NOW));
            s.set_number(COUNT, count + 1.0);
            s.create_at(s.object(A), count, v, 3)
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Search {
    First,
    Last,
    Includes,
}

/// Whether an unknown is one of the texts that an array holds and nothing else: a path that is no such text is asked that, and
/// not of each. `None` where that is no question about a text.
fn is_one_of(s: &mut Step<'_, '_>, v: Value) -> Early<Option<bool>> {
    let example = unknown::example(s.mem, v).filter(|_| unknown::known(s.mem, v).is_none());
    if !example.is_some_and(text::is_text) {
        return Ok(None);
    }
    let elements = s
        .at(O)
        .as_object()
        .and_then(|r| property::elements(s.mem, r));
    let Some(elements) = elements
        .map(|r| s.mem.get(r))
        .filter(|of| of.sparse.is_none())
    else {
        return Ok(None);
    };
    let list = *elements.list;
    let texts = (0..list.len()).map(|i| list.get(s.mem, i).filter(|v| text::is_text(*v)));
    match texts.collect::<Option<Vec<Value>>>() {
        Some(texts) => reads::is_one_of(s, v, &texts).map(Some),
        None => Ok(None),
    }
}

/// §23.1.3.16 Array.prototype.includes ( searchElement [ , fromIndex ] ), §23.1.3.17 indexOf and §23.1.3.20 lastIndexOf.
enum Looked {
    Found(f64),
    /// It is none of those before this one.
    Until(f64),
}

/// Looks for a known value among the next elements of an array, as many as a step looks at, up to one that its list has not or that is unknown.
fn looks(s: &mut Step<'_, '_>, v: Value, from: f64, how: Search) -> Looked {
    let (store, by) = (
        s.interpreter.store,
        if how == Search::Last { -1.0 } else { 1.0 },
    );
    let (list, mut at) = (s.at(O), from);
    for _ in 0..FEW {
        let Some(found) = in_row(s.mem, list, at).filter(|v| as_unknown(*v).is_none()) else {
            break;
        };
        s.work.charge(1);
        let is_it = match how {
            Search::Includes => operate::same_value_zero(store, s.mem, v, found),
            _ => operate::strictly_equal(store, s.mem, v, found),
        };
        if is_it {
            return Looked::Found(at);
        }
        at += by;
    }
    Looked::Until(at)
}

pub fn index_of(s: &mut Step<'_, '_>, how: Search) -> Next {
    let v = s.at(A);
    match s.stage() {
        0 | 1 => begin(s, how == Search::First, 2),
        2 => {
            if s.number(LENGTH) == 0.0 {
                return s.to(6);
            }
            if s.count() < 2 {
                match need!(is_one_of(s, v)) {
                    Some(false) => return s.to(6),
                    Some(true) if how == Search::Includes => return Next::Return(Value::TRUE),
                    Some(true) | None => {}
                }
                let otherwise = if how == Search::Last {
                    s.number(LENGTH) - 1.0
                } else {
                    0.0
                };
                s.set_number(B, otherwise);
            }
            s.convert(Unary::Integer, B, 3)
        }
        3 => {
            let (length, from) = (s.number(LENGTH), s.number(B));
            let at = match (how == Search::Last, from < 0.0) {
                (false, false) => from,
                (false, true) => (length + from).max(0.0),
                (true, false) => from.min(length - 1.0),
                (true, true) => length + from,
            };
            s.set_number(AT, at);
            s.to(4)
        }
        4 => {
            let at = s.number(AT);
            if at < 0.0 || at >= s.number(LENGTH) {
                return s.to(6);
            }
            if as_unknown(v).is_none() {
                match looks(s, v, at, how) {
                    Looked::Found(_) if how == Search::Includes => {
                        return Next::Return(Value::TRUE);
                    }
                    Looked::Found(at) => return Next::Return(Value::number(at)),
                    Looked::Until(next) if next != at => {
                        s.set_number(AT, next);
                        return s.to(4);
                    }
                    Looked::Until(_) => {}
                }
            }
            if how == Search::Includes {
                let key = s.key_at(at);
                s.work.charge(1);
                return s.get(s.at(O), key, NOW, 5);
            }
            if typed_array::is_method(s) {
                let (store, r) = (s.interpreter.store, s.object(O));
                s.work.charge(1);
                let v = typed_array::element(store, s.mem, r, at);
                return s.give(NOW, v.unwrap_or(Value::HOLE), 5);
            }
            s.element(s.frame[O], at, NOW, 5)
        }
        5 => {
            let (at, found) = (s.number(AT), s.at(NOW));
            let zero = how == Search::Includes;
            let same = found != Value::HOLE && need!(is_same(s, v, found, zero));
            if same {
                return Next::Return(match how {
                    Search::Includes => Value::TRUE,
                    _ => Value::number(at),
                });
            }
            s.set_number(
                AT,
                if how == Search::Last {
                    at - 1.0
                } else {
                    at + 1.0
                },
            );
            s.to(4)
        }
        _ => Next::Return(match how {
            Search::Includes => Value::FALSE,
            _ => Value::int(-1),
        }),
    }
}

/// The elements as one text: the object, its length, the text between two of them, and false, or an array of what the
/// `toLocaleString` of each is given. An array that is being joined already, further out, gives no text, as in Chromium.
pub fn join_all(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    const AT: usize = OWN;
    const NOW: usize = OWN + 1;
    const TEXT: usize = OWN + 2;
    let joining = s.mem.get(s.interpreter.path).joining;
    let leave = |s: &mut Step<'_, '_>| {
        let cells = *s.mem.get(joining).cells;
        let cells = std::mem::take(&mut s.mem.edit(joining).cells).cut(s.mem, cells.len() - 1);
        s.mem.edit(joining).cells = cells;
    };
    match s.stage() {
        0 => {
            let cells = *s.mem.get(joining).cells;
            s.work.charge(1 + u64::from(cells.len()));
            if (0..cells.len()).any(|i| cells.get(s.mem, i) == Some(s.at(A))) {
                return Next::Return(Value::name(Name::EMPTY.0));
            }
            let of = s.at(A);
            Row::push(s.mem, joining, of);
            s.catch_at(6);
            s.set(AT, Value::int(0));
            s.give(TEXT, Value::name(Name::EMPTY.0), 1)
        }
        1 => {
            let at = s.number(AT);
            if at >= s.number(B) {
                leave(s);
                return Next::Return(s.at(TEXT));
            }
            if at > 0.0 {
                let (text, between) = (s.at(TEXT), s.at(C));
                let text = need!(s.join(text, between));
                s.set(TEXT, text);
            }
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(s.at(A), key, NOW, 2)
        }
        2 => {
            let v = s.at(NOW);
            if v == Value::UNDEFINED || v == Value::NULL {
                return s.give(NOW, Value::name(Name::EMPTY.0), 5);
            }
            if as_unknown(v).is_some() {
                // The text of an unknown is one, and what it is joined into is.
                return s.text_of(NOW, 5);
            }
            if s.at(D) == Value::FALSE {
                return s.text_of(NOW, 5);
            }
            let name = s.interpreter.store.name("toLocaleString");
            s.get_name(v, name, OWN + 3, 3)
        }
        3 => {
            let method = need!(s.callable(s.frame[OWN + 3]));
            let asked = s.object(D);
            let given = [0, 1].map(|i| s.interpreter.get_now(s.mem, asked, Key::Index(i)));
            s.call(method, s.at(NOW), &given, NOW, 4)
        }
        4 => s.convert(Unary::Text, NOW, 5),
        5 => {
            let (text, v) = (s.at(TEXT), s.at(NOW));
            let add = renderer_content::code::Math::Add;
            let text = match s.interpreter.math(s.mem, add, text, v) {
                Ok(text) => text,
                Err(fault) => return s.fault(fault),
            };
            s.set(TEXT, text);
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.to(1)
        }
        _ => {
            leave(s);
            Next::Throw(s.caught())
        }
    }
}

/// §23.1.3.18 Array.prototype.join ( separator ).
pub fn join(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 if let Some(text) = spot::text_of_given(s.interpreter.store, s.mem, s.at(THIS)) => {
            Next::Return(text)
        }
        0 | 1 => begin(s, false, 2),
        2 if s.at(A) == Value::UNDEFINED => {
            let comma = s.interpreter.store.name(",");
            s.give(A, Value::name(comma.0), 3)
        }
        2 => s.convert(Unary::Text, A, 3),
        3 => {
            let given = [s.at(O), s.at(LENGTH), s.at(A), Value::FALSE];
            s.run(Machine::JoinAll, given, NOW, 4)
        }
        _ => Next::Return(s.at(NOW)),
    }
}

/// §23.1.3.32 Array.prototype.toLocaleString ( ).
pub fn to_locale_text(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            let comma = Value::name(s.interpreter.store.name(",").0);
            // ECMA-402 §20.5.1 Array.prototype.toLocaleString ( [ locales [ , options ] ] ).
            let asked = [s.argument(0), s.argument(1)];
            let asked = List::default().extend(s.mem, asked);
            let asked = s.array(asked);
            let given = [s.at(O), s.at(LENGTH), comma, asked];
            s.run(Machine::JoinAll, given, NOW, 3)
        }
        _ => Next::Return(s.at(NOW)),
    }
}

/// §23.1.3.36 Array.prototype.toString ( ).
fn to_text(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
            s.set(O, Value::object(r));
            s.get_name(Value::object(r), Name::JOIN, OWN, 1)
        }
        _ => {
            let method = s.at(OWN);
            if operate::is_callable(s.mem, method) {
                return tail(method, s.at(O), Args::NONE);
            }
            let method = s
                .interpreter
                .intrinsic(s.mem, crate::realm::Intrinsic::ObjectToText);
            tail(Value::object(method), s.at(O), Args::NONE)
        }
    }
}

/// An array that is nothing but its list, which a method may cut or lengthen at once.
fn plain_array(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    let r = v.as_object()?;
    let object = mem.get(r);
    if !object.is(Class::Array) || object.has(flag::FIXED) {
        return None;
    }
    let of = mem.get(array_elements(object));
    let plain = of.sparse.is_none()
        && of.spot.is_none()
        && of.lost == 0
        && of.fixed_length == 0
        && of.list.len() == of.length;
    // A setter above for an index that is new is met by nobody who does not look.
    plain.then_some(r)
}

/// The element at an index of an array that has it in its list.
#[inline]
fn in_row(mem: &Mem, of: Value, index: f64) -> Option<Value> {
    let object = mem.get(of.as_object()?);
    if !object.is(Class::Array) || !(0.0..f64::from(u32::MAX)).contains(&index) {
        return None;
    }
    let list = *mem.get(array_elements(object)).list;
    list.get(mem, index as u32).filter(|v| *v != Value::HOLE)
}

/// Whether the prototypes of an array say something of indices.
fn above_has_indices(mem: &Mem, r: Ref<Object>) -> bool {
    let mut at = mem.get(r).prototype;
    while let Some(above) = at.some() {
        let object = mem.get(above);
        let empty = crate::property::elements(mem, above).is_none_or(|of| mem.get(of).length == 0);
        let has_own = [Class::Proxy, Class::Text, Class::TypedArray];
        if !empty || has_own.into_iter().any(|class| object.is(class)) {
            return true;
        }
        at = object.prototype;
    }
    false
}

/// How many elements a method moves in one step of an array that a page may make as long as it likes.
const FEW: u32 = 64;
/// The same of a method that only copies them.
const ROW: u32 = 1024;

/// The list of an array that has all of its elements there, frozen or not.
fn list_of(mem: &Mem, v: Value) -> Option<Cells> {
    let object = mem.get(v.as_object()?);
    if !object.is(Class::Array) {
        return None;
    }
    let of = mem.get(array_elements(object));
    let is_all = of.sparse.is_none() && of.spot.is_none() && of.list.len() == of.length;
    is_all.then(|| *of.list)
}

/// The elements of an array that is copied in one step, each a value and none a hole.
fn row(mem: &Mem, v: Value) -> Option<Cells> {
    let list = list_of(mem, v)?;
    let is_whole = |i| list.get(mem, i) != Some(Value::HOLE);
    (list.len() <= ROW && (0..list.len()).all(is_whole)).then_some(list)
}

/// Appends values to an array that a method makes, which is nothing but its list, where the next one goes behind the last. Whether it did.
fn appends(mem: &mut Mem, to: Value, next: f64, values: &[Value]) -> bool {
    let Some(object) = to.as_object().map(|r| mem.get(r)) else {
        return false;
    };
    if !object.is(Class::Array) || object.has(flag::FIXED) {
        return false;
    }
    let to = array_elements(object);
    let of = mem.get(to);
    // Its length may be said already, as `ArraySpeciesCreate` does.
    let is_plain = of.sparse.is_none() && of.spot.is_none() && of.lost == 0 && of.fixed_length == 0;
    if !is_plain || f64::from(of.list.len()) != next {
        return false;
    }
    let list = std::mem::take(&mut mem.edit(to).list).extend(mem, values.iter().copied());
    let of = mem.edit(to);
    (of.length, of.list) = (of.length.max(list.len()), list);
    true
}

/// Appends at most so many elements of a list from a place on to another one that a method makes, as many as it moves in one step and up to a
/// hole. How many, or none where they are to be moved one by one.
fn moves(
    s: &mut Step<'_, '_>,
    (from, at): (Value, f64),
    (to, next): (Value, f64),
    most: f64,
) -> Option<u32> {
    let from = list_of(s.mem, from)?;
    let row = (at as u32..from.len()).take(ROW.min(most as u32) as usize);
    let row = row.map_while(|i| from.get(s.mem, i).filter(|v| *v != Value::HOLE));
    let row: Vec<Value> = row.collect();
    if row.is_empty() || !appends(s.mem, to, next, &row) {
        return None;
    }
    s.work.charge(row.len() as u64);
    Some(u32::try_from(row.len()).expect("a row"))
}

/// Whether what a method makes of the array is an array of this realm, by `array_species`.
fn makes_arrays(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) -> bool {
    let constructor = interpreter.get(mem, r, Key::Name(Name::CONSTRUCTOR));
    if !interpreter.is_intrinsic(mem, constructor, OF) {
        return false;
    }
    let of = interpreter.intrinsic(mem, OF);
    let species = interpreter.get(mem, of, Key::Name(Name::SPECIES));
    matches!(species, Got::Getter(v) if v == Value::object(interpreter.intrinsic(mem, ArraySpecies)))
}

fn slice_quickly(call: &mut super::Call<'_, '_>) -> Option<Value> {
    let list = row(call.mem, call.this)?;
    let length = list.len() as i32;
    let place = |v: Value, otherwise| match v {
        Value::UNDEFINED => Some(otherwise),
        v => v.as_int().map(|v| match v < 0 {
            true => v.saturating_add(length).max(0),
            false => v.min(length),
        }),
    };
    let from = place(call.argument(0), 0)?;
    let to = place(call.argument(1), length)?.max(from);
    let r = call.this.as_object()?;
    if !makes_arrays(call.interpreter, call.mem, r) || !call.interpreter.spend((to - from) as u64) {
        return None;
    }
    let mem = &mut *call.mem;
    let kept: Vec<Value> = (from..to).filter_map(|i| list.get(mem, i as u32)).collect();
    let kept = List::default().extend(mem, kept);
    Some(call.interpreter.array(mem, kept))
}

fn concat_quickly(call: &mut super::Call<'_, '_>) -> Option<Value> {
    let this = call.this.as_object()?;
    let (mut all, mut spread) = (Vec::new(), 0);
    for v in std::iter::once(call.this).chain(call.arguments.iter().copied()) {
        let Some(r) = v.as_object() else {
            if as_unknown(v).is_some() {
                return None;
            }
            all.push(v);
            continue;
        };
        let key = Key::Name(Name::IS_CONCAT_SPREADABLE);
        let says = call.interpreter.get(call.mem, r, key);
        if !matches!(says, Got::Absent) || call.mem.get(r).is(Class::Proxy) {
            return None;
        }
        if !call.mem.get(r).is(Class::Array) {
            all.push(v);
            continue;
        }
        let list = row(call.mem, v)?;
        spread += list.len();
        all.extend((0..list.len()).filter_map(|i| list.get(call.mem, i)));
    }
    let makes_arrays =
        !call.mem.get(this).is(Class::Array) || makes_arrays(call.interpreter, call.mem, this);
    if spread > ROW || !makes_arrays || !call.interpreter.spend(u64::from(spread)) {
        return None;
    }
    let all = List::default().extend(call.mem, all);
    Some(call.interpreter.array(call.mem, all))
}

fn push_quickly(call: &mut super::Call<'_, '_>) -> Option<Value> {
    let r = plain_array(call.mem, call.this)?;
    if above_has_indices(call.mem, r) {
        return None;
    }
    let of = array_elements(call.mem.get(r));
    let count = call.mem.get(of).list.len();
    let count = count.checked_add(call.arguments.len() as u32)?;
    let mut list = std::mem::take(&mut call.mem.edit(of).list);
    for v in call.arguments {
        list = list.push(call.mem, *v);
    }
    let elements = call.mem.edit(of);
    (elements.list, elements.length) = (list, count);
    Some(Value::number(f64::from(count)))
}

fn pop_quickly(call: &mut super::Call<'_, '_>) -> Option<Value> {
    let r = plain_array(call.mem, call.this)?;
    let of = array_elements(call.mem.get(r));
    let list = *call.mem.get(of).list;
    let Some(last) = list.len().checked_sub(1) else {
        return Some(Value::UNDEFINED);
    };
    let v = list.get(call.mem, last).filter(|v| *v != Value::HOLE)?;
    let list = std::mem::take(&mut call.mem.edit(of).list).cut(call.mem, last);
    let elements = call.mem.edit(of);
    (elements.list, elements.length) = (list, last);
    Some(v)
}

/// A hole that nothing above gives a value moves like any other element, so every element does what the steps say.
fn shift_quickly(call: &mut super::Call<'_, '_>) -> Option<Value> {
    let r = plain_array(call.mem, call.this).filter(|r| !above_has_indices(call.mem, *r))?;
    let of = array_elements(call.mem.get(r));
    let list = *call.mem.get(of).list;
    let first = list.get(call.mem, 0).filter(|v| *v != Value::HOLE);
    let list = std::mem::take(&mut call.mem.edit(of).list).without_first(call.mem, 1);
    let elements = call.mem.edit(of);
    (elements.length, elements.list) = (list.len(), list);
    Some(first.unwrap_or(Value::UNDEFINED))
}

/// Puts `items` in the place of `gone` elements of an array from `start` on, and those into the array `out` if there is one. The elements
/// that move are charged as words are, eight to a unit. `false` where the steps of the standard have to do it.
fn replaced_at_once(
    s: &mut Step<'_, '_>,
    [start, gone]: [u32; 2],
    items: &[Value],
    out: Option<Value>,
) -> bool {
    let (v, length) = (s.at(O), s.number(LENGTH));
    let Some(r) = plain_array(s.mem, v).filter(|r| !above_has_indices(s.mem, *r)) else {
        return false;
    };
    let of = array_elements(s.mem.get(r));
    let list = *s.mem.get(of).list;
    if f64::from(list.len()) != length || length + items.len() as f64 > f64::from(u32::MAX) {
        return false;
    }
    if let Some(out) = out {
        let Some(out) = out.as_object().filter(|out| *out != r) else {
            return false;
        };
        let object = s.mem.get(out);
        if !object.is(Class::Array) || object.has(flag::FIXED) {
            return false;
        }
        let into = array_elements(object);
        let is_new = |of: &Elements| {
            of.sparse.is_none() && of.fixed_length == 0 && of.lost == 0 && of.list.is_empty()
        };
        if !is_new(s.mem.get(into)) {
            return false;
        }
        let taken = (start..start + gone).map(|i| list.get(s.mem, i).expect("inside the list"));
        let taken: Vec<Value> = taken.collect();
        let taken = List::default().extend(s.mem, taken);
        let elements = s.mem.edit(into);
        (elements.list, elements.length) = (taken, gone);
    }
    let (count, behind) = (items.len() as u32, list.len() - start - gone);
    let list = std::mem::take(&mut s.mem.edit(of).list);
    let list = match count.cmp(&gone) {
        Ordering::Less => list.closed(s.mem, start, gone - count),
        Ordering::Equal => list,
        Ordering::Greater => list.opened(s.mem, start, count - gone),
    };
    for (i, item) in (start..).zip(items) {
        list.set(s.mem, i, *item);
    }
    let moved = match count.cmp(&gone) {
        Ordering::Equal => 0,
        _ => start.min(behind),
    };
    s.work
        .charge(1 + u64::from(moved + gone) / 8 + u64::from(count));
    let elements = s.mem.edit(of);
    (elements.length, elements.list) = (list.len(), list);
    true
}

/// §23.1.3.22 Array.prototype.pop ( ).
fn pop(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            let length = s.number(LENGTH);
            if length == 0.0 {
                s.set(AT, Value::UNDEFINED);
                return s.set_length(s.object(O), 0.0, 5);
            }
            let key = s.key_at(length - 1.0);
            s.get(s.at(O), key, AT, 3)
        }
        3 => s.delete_at(s.object(O), s.number(LENGTH) - 1.0, 4),
        4 => s.set_length(s.object(O), s.number(LENGTH) - 1.0, 5),
        _ => Next::Return(s.at(AT)),
    }
}

/// §23.1.3.23 Array.prototype.push ( ...items ).
fn push(s: &mut Step<'_, '_>) -> Next {
    let count = s.count() as f64;
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            if s.number(LENGTH) + count > MOST {
                return s.type_error(TOO_LONG);
            }
            s.set(AT, Value::int(0));
            s.to(3)
        }
        3 => {
            let (at, length) = (s.number(AT), s.number(LENGTH));
            if at == count {
                return s.set_length(s.object(O), length + count, 4);
            }
            s.set_number(AT, at + 1.0);
            let (key, v) = (s.key_at(length + at), s.argument(at as usize));
            s.put(s.object(O), key, v, 3)
        }
        _ => Next::Return(Value::number(s.number(LENGTH) + count)),
    }
}

/// §23.1.3.24 Array.prototype.reduce ( callback [ , initialValue ] ) and §23.1.3.25 reduceRight.
pub fn reduce(s: &mut Step<'_, '_>, back: bool) -> Next {
    const SUM: usize = OWN + 3;
    let callback = s.at(A);
    match s.stage() {
        0 | 1 => begin(s, true, 2),
        2 => {
            need!(s.callback(callback));
            let last = s.number(LENGTH) - 1.0;
            s.set_number(AT, if back { last } else { 0.0 });
            let given = s.count() > 1;
            let sum = if given { s.at(B) } else { Value::HOLE };
            s.give(SUM, sum, 3)
        }
        3 => {
            let at = s.number(AT);
            if at < 0.0 || at >= s.number(LENGTH) {
                if s.at(SUM) == Value::HOLE {
                    return s.type_error("Reduce of empty array with no initial value");
                }
                return Next::Return(s.at(SUM));
            }
            s.element(s.frame[O], at, NOW, 4)
        }
        _ => {
            let (at, v, sum) = (s.at(AT), s.at(NOW), s.at(SUM));
            let next = s.number(AT) + if back { -1.0 } else { 1.0 };
            s.set_number(AT, next);
            if v == Value::HOLE {
                return s.to(3);
            }
            if sum == Value::HOLE {
                return s.give(SUM, v, 3);
            }
            s.call(callback, Value::UNDEFINED, &[sum, v, at, s.at(O)], SUM, 3)
        }
    }
}

/// §23.1.3.26 Array.prototype.reverse ( ).
pub fn reverse(s: &mut Step<'_, '_>) -> Next {
    const LOW: usize = OWN + 3;
    const HIGH: usize = OWN + 4;
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            s.set(AT, Value::int(0));
            s.to(3)
        }
        3 => {
            let at = s.number(AT);
            if at >= (s.number(LENGTH) / 2.0).floor() {
                return Next::Return(s.at(O));
            }
            s.element(s.frame[O], at, LOW, 4)
        }
        4 => {
            let high = s.number(LENGTH) - s.number(AT) - 1.0;
            s.element(s.frame[O], high, HIGH, 5)
        }
        stage => {
            let low = s.number(AT);
            let high = s.number(LENGTH) - low - 1.0;
            let (r, a, b) = (s.object(O), s.at(LOW), s.at(HIGH));
            let (to, v) = if stage == 5 { (low, b) } else { (high, a) };
            if stage == 6 {
                s.set_number(AT, low + 1.0);
            }
            let then = if stage == 5 { 6 } else { 3 };
            if v != Value::HOLE {
                let key = s.key_at(to);
                return s.put(r, key, v, then);
            }
            if a == Value::HOLE && b == Value::HOLE {
                return s.to(then);
            }
            s.delete_at(r, to, then)
        }
    }
}

/// §23.1.3.27 Array.prototype.shift ( ).
fn shift(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            if s.number(LENGTH) == 0.0 {
                s.set(OUT, Value::UNDEFINED);
                return s.set_length(s.object(O), 0.0, 8);
            }
            s.set(AT, Value::int(1));
            s.get(s.at(O), Key::Index(0), OUT, 3)
        }
        3 => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return s.delete_at(s.object(O), at - 1.0, 5);
            }
            s.element(s.frame[O], at, NOW, 4)
        }
        4 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            if v == Value::HOLE {
                return s.delete_at(s.object(O), at - 1.0, 3);
            }
            let key = s.key_at(at - 1.0);
            s.put(s.object(O), key, v, 3)
        }
        5 => s.set_length(s.object(O), s.number(LENGTH) - 1.0, 8),
        _ => Next::Return(s.at(OUT)),
    }
}

/// §23.1.3.28 Array.prototype.slice ( start, end ).
fn slice(s: &mut Step<'_, '_>) -> Next {
    const END: usize = OWN + 4;
    const COUNT: usize = OWN + 5;
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, A, 3),
        3 => s.maybe_integer(B, 4),
        4 => {
            let length = s.number(LENGTH);
            let (from, to) = (s.relative(A, length, 0.0), s.relative(B, length, length));
            s.set_number(AT, from);
            s.set_number(END, to);
            s.set(COUNT, Value::int(0));
            let count = Value::number((to - from).max(0.0));
            s.run(Machine::ArraySpecies, [s.at(O), count], OUT, 5)
        }
        5 => {
            let at = s.number(AT);
            if at >= s.number(END) {
                let count = s.number(COUNT);
                return s.set_length(s.object(OUT), count, 7);
            }
            let (to, most) = (s.number(COUNT), s.number(END) - at);
            if let Some(moved) = moves(s, (s.at(O), at), (s.at(OUT), to), most) {
                s.set_number(AT, at + f64::from(moved));
                s.set_number(COUNT, to + f64::from(moved));
                return s.to(5);
            }
            s.element(s.frame[O], at, NOW, 6)
        }
        6 => {
            let (v, count) = (s.at(NOW), s.number(COUNT));
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.set_number(COUNT, count + 1.0);
            if v == Value::HOLE {
                return s.to(5);
            }
            let key = s.key_at(count);
            s.create(s.object(OUT), key, v, 5)
        }
        _ => Next::Return(s.at(OUT)),
    }
}

/// §23.1.3.30 Array.prototype.sort ( comparator ), with §23.1.3.30.1 SortIndexedProperties ( obj, len, SortCompare, holes ).
fn sort(s: &mut Step<'_, '_>) -> Next {
    const VALUES: usize = OWN + 3;
    const HOLES: usize = OWN + 4;
    match s.stage() {
        0 if s.at(A) != Value::UNDEFINED && !operate::is_callable(s.mem, s.frame[A]) => {
            let v = s.show(s.at(A));
            s.type_error(&format!(
                "The comparison function must be either a function or undefined: {v}"
            ))
        }
        0 | 1 => begin(s, false, 2),
        2 => {
            let row = Row::of(s.mem, List::default());
            s.set(VALUES, Row::value(row));
            s.set(HOLES, Value::int(0));
            s.set(AT, Value::int(0));
            s.to(3)
        }
        3 => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return s.run(Machine::Sort, [s.at(VALUES), s.at(A)], NOW, 5);
            }
            s.element(s.frame[O], at, NOW, 4)
        }
        4 => {
            let (next, v) = (s.number(AT) + 1.0, s.at(NOW));
            s.set_number(AT, next);
            if v == Value::HOLE {
                let holes = s.number(HOLES) + 1.0;
                s.set_number(HOLES, holes);
            } else {
                Row::push(s.mem, Row::at(s.frame[VALUES]), v);
            }
            s.to(3)
        }
        5 => {
            s.set(AT, Value::int(0));
            s.to(6)
        }
        _ => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return Next::Return(s.at(O));
            }
            s.set_number(AT, at + 1.0);
            s.work.charge(1);
            let sorted = *s.mem.get(s.row(VALUES)).cells;
            match sorted.get(s.mem, at as u32) {
                Some(v) => {
                    let key = s.key_at(at);
                    s.put(s.object(O), key, v, 6)
                }
                None => s.delete_at(s.object(O), at, 6),
            }
        }
    }
}

/// §23.1.3.31 Array.prototype.splice ( start, deleteCount, ...items ).
fn splice(s: &mut Step<'_, '_>) -> Next {
    const START: usize = OWN + 4;
    const GONE: usize = OWN + 5;
    const ITEMS: usize = OWN + 6;
    let (given, length) = (s.count(), s.at(LENGTH).as_number().unwrap_or(0.0));
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, A, 3),
        3 => {
            let start = s.relative(A, length, 0.0);
            s.set_number(START, start);
            s.set_number(ITEMS, given.saturating_sub(2) as f64);
            match given {
                0 => s.give(GONE, Value::int(0), 5),
                1 => s.give(GONE, Value::number(length - start), 5),
                _ => s.convert(Unary::Integer, B, 4),
            }
        }
        4 => {
            let gone = s.number(B).max(0.0).min(length - s.number(START));
            s.give(GONE, Value::number(gone), 5)
        }
        5 => {
            if length + s.number(ITEMS) - s.number(GONE) > MOST {
                return s.type_error(TOO_LONG);
            }
            s.set(AT, Value::int(0));
            s.run(Machine::ArraySpecies, [s.at(O), s.at(GONE)], OUT, 6)
        }
        // What is taken out.
        6 => {
            let at = s.number(AT);
            if at == 0.0 {
                let places = [s.number(START) as u32, s.number(GONE) as u32];
                let items: Vec<Value> = (2..given).map(|i| s.argument(i)).collect();
                let out = s.at(OUT);
                if length <= f64::from(u32::MAX) && replaced_at_once(s, places, &items, Some(out)) {
                    return Next::Return(out);
                }
            }
            if at >= s.number(GONE) {
                return s.set_length(s.object(OUT), at, 8);
            }
            let from = s.number(START) + at;
            s.element(s.frame[O], from, NOW, 7)
        }
        7 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            if v == Value::HOLE {
                return s.to(6);
            }
            let key = s.key_at(at);
            s.create(s.object(OUT), key, v, 6)
        }
        // What stands behind it moves, from the side that nothing is lost on.
        8 => {
            let (items, gone, start) = (s.number(ITEMS), s.number(GONE), s.number(START));
            if items < gone {
                s.set_number(AT, start);
                return s.to(9);
            }
            s.set_number(AT, length - gone);
            s.to(if items == gone { 14 } else { 12 })
        }
        9 => {
            let at = s.number(AT);
            if at >= length - s.number(GONE) {
                s.set_number(AT, length);
                return s.to(11);
            }
            let from = at + s.number(GONE);
            s.element(s.frame[O], from, NOW, 10)
        }
        10 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at + 1.0);
            let to = at + s.number(ITEMS);
            if v == Value::HOLE {
                return s.delete_at(s.object(O), to, 9);
            }
            let key = s.key_at(to);
            s.put(s.object(O), key, v, 9)
        }
        11 => {
            let at = s.number(AT);
            if at <= length - s.number(GONE) + s.number(ITEMS) {
                return s.to(14);
            }
            s.set_number(AT, at - 1.0);
            s.delete_at(s.object(O), at - 1.0, 11)
        }
        12 => {
            let at = s.number(AT);
            if at <= s.number(START) {
                return s.to(14);
            }
            let from = at + s.number(GONE) - 1.0;
            s.element(s.frame[O], from, NOW, 13)
        }
        13 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at - 1.0);
            let to = at + s.number(ITEMS) - 1.0;
            if v == Value::HOLE {
                return s.delete_at(s.object(O), to, 12);
            }
            let key = s.key_at(to);
            s.put(s.object(O), key, v, 12)
        }
        14 => {
            s.set(AT, Value::int(0));
            s.to(15)
        }
        15 => {
            let at = s.number(AT);
            if at >= s.number(ITEMS) {
                let end = length - s.number(GONE) + s.number(ITEMS);
                return s.set_length(s.object(O), end, 16);
            }
            s.set_number(AT, at + 1.0);
            let key = s.key_at(s.number(START) + at);
            let v = s.argument(at as usize + 2);
            s.put(s.object(O), key, v, 15)
        }
        _ => Next::Return(s.at(OUT)),
    }
}

/// §23.1.3.37 Array.prototype.unshift ( ...items ).
fn unshift(s: &mut Step<'_, '_>) -> Next {
    let count = s.count() as f64;
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            let length = s.number(LENGTH);
            if length + count > MOST {
                return s.type_error(TOO_LONG);
            }
            let items: Vec<Value> = (0..s.count()).map(|i| s.argument(i)).collect();
            if replaced_at_once(s, [0, 0], &items, None) {
                return Next::Return(Value::number(length + count));
            }
            s.set_number(AT, if count > 0.0 { length } else { 0.0 });
            s.to(3)
        }
        3 => {
            let at = s.number(AT);
            if at <= 0.0 {
                s.set(AT, Value::int(0));
                return s.to(5);
            }
            s.element(s.frame[O], at - 1.0, NOW, 4)
        }
        4 => {
            let (at, v) = (s.number(AT), s.at(NOW));
            s.set_number(AT, at - 1.0);
            let to = at - 1.0 + count;
            if v == Value::HOLE {
                return s.delete_at(s.object(O), to, 3);
            }
            let key = s.key_at(to);
            s.put(s.object(O), key, v, 3)
        }
        5 => {
            let at = s.number(AT);
            if at >= count {
                let length = s.number(LENGTH) + count;
                return s.set_length(s.object(O), length, 6);
            }
            s.set_number(AT, at + 1.0);
            let (key, v) = (s.key_at(at), s.argument(at as usize));
            s.put(s.object(O), key, v, 5)
        }
        _ => Next::Return(Value::number(s.number(LENGTH) + count)),
    }
}

/// §23.1.3.33 Array.prototype.toReversed ( ).
fn to_reversed(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => {
            let length = s.number(LENGTH);
            let out = need!(s.new_array(length));
            empty(s, out);
            s.set(AT, s.frame[LENGTH]);
            s.give(OUT, out, 3)
        }
        3 => {
            let at = s.number(AT) - 1.0;
            if at < 0.0 {
                return Next::Return(s.at(OUT));
            }
            s.set_number(AT, at);
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(s.at(O), key, NOW, 4)
        }
        _ => {
            let (out, v) = (s.object(OUT), s.at(NOW));
            s.interpreter.push(s.mem, out, v);
            s.to(3)
        }
    }
}

/// Lets an array that was checked for its length begin without an element.
fn empty(s: &mut Step<'_, '_>, array: Value) {
    let of = array_elements(s.mem.get(array.as_object().expect("an array")));
    s.mem.edit(of).length = 0;
}

/// §23.1.3.34 Array.prototype.toSorted ( comparator ).
fn to_sorted(s: &mut Step<'_, '_>) -> Next {
    const VALUES: usize = OWN + 3;
    match s.stage() {
        0 if s.at(A) != Value::UNDEFINED && !operate::is_callable(s.mem, s.frame[A]) => {
            let v = s.show(s.at(A));
            s.type_error(&format!(
                "The comparison function must be either a function or undefined: {v}"
            ))
        }
        0 | 1 => begin(s, false, 2),
        2 => {
            let length = s.number(LENGTH);
            need!(s.new_array(length));
            let row = Row::of(s.mem, List::default());
            s.set(VALUES, Row::value(row));
            s.set(AT, Value::int(0));
            s.to(3)
        }
        3 => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return s.run(Machine::Sort, [s.at(VALUES), s.at(A)], NOW, 5);
            }
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(s.at(O), key, NOW, 4)
        }
        4 => {
            let (next, v, row) = (s.number(AT) + 1.0, s.at(NOW), s.row(VALUES));
            s.set_number(AT, next);
            Row::push(s.mem, row, v);
            s.to(3)
        }
        _ => {
            let row = s.row(VALUES);
            let list = std::mem::take(&mut s.mem.edit(row).cells);
            Next::Return(s.array(list))
        }
    }
}

/// §23.1.3.35 Array.prototype.toSpliced ( start, skipCount, ...items ).
fn to_spliced(s: &mut Step<'_, '_>) -> Next {
    const START: usize = OWN + 4;
    const SKIP: usize = OWN + 5;
    let (given, length) = (s.count(), s.at(LENGTH).as_number().unwrap_or(0.0));
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, A, 3),
        3 => {
            let start = s.relative(A, length, 0.0);
            s.set_number(START, start);
            match given {
                0 => s.give(SKIP, Value::int(0), 5),
                1 => s.give(SKIP, Value::number(length - start), 5),
                _ => s.convert(Unary::Integer, B, 4),
            }
        }
        4 => {
            let skip = s.number(B).max(0.0).min(length - s.number(START));
            s.give(SKIP, Value::number(skip), 5)
        }
        5 => {
            let items = given.saturating_sub(2) as f64;
            let end = length + items - s.number(SKIP);
            if end > MOST {
                return s.type_error(TOO_LONG);
            }
            let out = need!(s.new_array(end));
            empty(s, out);
            s.set(AT, Value::int(0));
            s.give(OUT, out, 6)
        }
        6 => {
            let (at, start) = (s.number(AT), s.number(START));
            if at == start {
                for i in 2..given {
                    let (out, v) = (s.object(OUT), s.argument(i));
                    s.interpreter.push(s.mem, out, v);
                }
                let past = start + s.number(SKIP);
                s.set_number(AT, past);
                return s.to(8);
            }
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(s.at(O), key, NOW, 7)
        }
        8 => {
            let at = s.number(AT);
            if at >= length {
                return Next::Return(s.at(OUT));
            }
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(s.at(O), key, NOW, 9)
        }
        stage => {
            let (out, v) = (s.object(OUT), s.at(NOW));
            s.interpreter.push(s.mem, out, v);
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.to(stage - 1)
        }
    }
}

/// §23.1.3.39 Array.prototype.with ( index, value ).
fn with(s: &mut Step<'_, '_>) -> Next {
    let length = s.at(LENGTH).as_number().unwrap_or(0.0);
    match s.stage() {
        0 | 1 => begin(s, false, 2),
        2 => s.convert(Unary::Integer, A, 3),
        3 => {
            let at = s.number(A);
            let at = if at < 0.0 { length + at } else { at };
            if at >= length || at < 0.0 {
                return s.range_error("Invalid index : ");
            }
            s.set_number(A, at);
            let out = need!(s.new_array(length));
            empty(s, out);
            s.set(AT, Value::int(0));
            s.give(OUT, out, 4)
        }
        4 => {
            let at = s.number(AT);
            if at >= length {
                return Next::Return(s.at(OUT));
            }
            if at == s.number(A) {
                return s.give(NOW, s.frame[B], 5);
            }
            let key = s.key_at(at);
            s.work.charge(1);
            s.get(s.at(O), key, NOW, 5)
        }
        _ => {
            let (out, v) = (s.object(OUT), s.at(NOW));
            s.interpreter.push(s.mem, out, v);
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.to(4)
        }
    }
}

/// Runs a `Row` of values in order: ECMAScript §23.1.3.30.2 CompareArrayElements ( x, y, comparator ), undefined last. It
/// merges runs that are sorted, twice as long each time, from one list into another. The cells: the values, the function or
/// undefined, and the machine's own.
pub fn sort_row(s: &mut Step<'_, '_>) -> Next {
    use machine::{A, B, C, D, OWN};
    /// The texts of the values, where no function compares.
    const TEXTS: usize = C;
    const COUNT: usize = D;
    /// Lists of the values' places: those sorted in runs, and those that are merged.
    const FROM: usize = OWN;
    const INTO: usize = OWN + 1;
    const WIDTH: usize = OWN + 2;
    /// Where the two runs begin that are merged, and how far each is taken.
    const START: usize = OWN + 3;
    const LEFT: usize = OWN + 4;
    const RIGHT: usize = OWN + 5;
    const NOW: usize = OWN + 6;
    let compares = s.at(B) != Value::UNDEFINED;
    let place = |s: &Step<'_, '_>, cell: usize, at: u32| {
        let v = s.mem.get(s.row(cell)).cells.get(s.mem, at);
        v.and_then(Value::as_int).expect("a place") as u32
    };
    match s.stage() {
        0 => {
            // Undefined values go behind the others, and are compared with nothing.
            let values = *s.mem.get(s.row(A)).cells;
            let mut some = Vec::new();
            let mut none = 0;
            for i in 0..values.len() {
                match values.get(s.mem, i) {
                    Some(Value::UNDEFINED) => none += 1,
                    Some(v) => some.push(v),
                    None => {}
                }
            }
            let count = some.len() as u32;
            let all = some.into_iter().chain((0..none).map(|_| Value::UNDEFINED));
            let list = List::with_room(s.mem, values.len()).extend(s.mem, all);
            let row = s.row(A);
            s.mem.edit(row).cells = list;
            s.work.charge(1 + u64::from(values.len()));
            s.set(COUNT, Value::int(count as i32));
            for cell in [FROM, INTO, TEXTS] {
                let row = Row::of(s.mem, List::default());
                s.set(cell, Row::value(row));
            }
            let places = (0..count).map(|i| Value::int(i as i32));
            let places = List::with_room(s.mem, count).extend(s.mem, places);
            let from = s.row(FROM);
            s.mem.edit(from).cells = places;
            s.set(WIDTH, Value::int(1));
            s.set(START, Value::int(0));
            s.to(if compares { 3 } else { 1 })
        }
        // The text of each value.
        1 => {
            let at = s.mem.get(s.row(TEXTS)).cells.len();
            if at == s.number(COUNT) as u32 {
                return s.to(3);
            }
            let v = s.mem.get(s.row(A)).cells.get(s.mem, at).expect("a value");
            s.set(NOW, v);
            s.convert(Unary::Text, NOW, 2)
        }
        2 => {
            let (texts, v) = (s.row(TEXTS), s.at(NOW));
            Row::push(s.mem, texts, v);
            s.to(1)
        }
        // Begins to merge the two runs at START.
        3 => {
            let (count, width, start) = (s.number(COUNT), s.number(WIDTH), s.number(START));
            if width >= count {
                return s.to(7);
            }
            if start >= count {
                let (from, into) = (s.at(FROM), s.at(INTO));
                s.set(FROM, into);
                s.set(INTO, from);
                s.mem.edit(Row::at(from)).cells = List::default();
                s.set_number(WIDTH, width * 2.0);
                s.set(START, Value::int(0));
                return Next::More;
            }
            s.set_number(LEFT, start);
            s.set_number(RIGHT, (start + width).min(count));
            s.to(4)
        }
        4 => {
            let (count, width, start) = (s.number(COUNT), s.number(WIDTH), s.number(START));
            let middle = (start + width).min(count);
            let end = (start + 2.0 * width).min(count);
            for _ in 0..64 {
                let (left, right) = (s.number(LEFT), s.number(RIGHT));
                if left == middle && right == end {
                    s.set_number(START, end);
                    return s.to(3);
                }
                let mut from_left = right == end;
                if left < middle && right < end {
                    let (a, b) = (place(s, FROM, left as u32), place(s, FROM, right as u32));
                    let of = if compares { A } else { TEXTS };
                    let list = *s.mem.get(s.row(of)).cells;
                    let (x, y) = (list.get(s.mem, a), list.get(s.mem, b));
                    let (x, y) = (x.expect("a value"), y.expect("a value"));
                    if compares {
                        return s.call(s.at(B), Value::UNDEFINED, &[x, y], NOW, 5);
                    }
                    let order = operate::text_order(s.interpreter.store, s.mem, x, y);
                    from_left = order != std::cmp::Ordering::Greater;
                }
                s.work.charge(1);
                take(s, from_left);
            }
            Next::More
        }
        5 => s.convert(Unary::Number, NOW, 6),
        6 => {
            // NaN is as zero, and equal values keep their order.
            let order = s.number(NOW);
            take(s, order <= 0.0 || order.is_nan());
            s.to(4)
        }
        // The values in the order of the places.
        _ => {
            let (count, places) = (s.number(COUNT) as u32, *s.mem.get(s.row(FROM)).cells);
            let row = s.row(A);
            let values = *s.mem.get(row).cells;
            let mut sorted = List::with_room(s.mem, values.len());
            for i in 0..values.len() {
                let from = if i < count {
                    let place = places.get(s.mem, i).and_then(Value::as_int);
                    place.expect("a place") as u32
                } else {
                    i
                };
                let v = values.get(s.mem, from).expect("a value");
                sorted = sorted.push(s.mem, v);
            }
            s.work.charge(u64::from(values.len()));
            s.mem.edit(row).cells = sorted;
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Moves the next place of the left or the right run to the merged ones.
fn take(s: &mut Step<'_, '_>, left: bool) {
    use machine::OWN;
    let cell = if left { OWN + 4 } else { OWN + 5 };
    let at = s.number(cell);
    let v = s.mem.get(s.row(OWN)).cells.get(s.mem, at as u32);
    let into = s.row(OWN + 1);
    Row::push(s.mem, into, v.expect("inside of its run"));
    s.set_number(cell, at + 1.0);
}
