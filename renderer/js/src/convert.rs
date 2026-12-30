//! ECMAScript §7.1 Type Conversion and the operators that convert: as steps where an object's own conversion runs the
//! page's code, and at once where nothing does.

use crate::assumed::Assumed;
use crate::builtins::map::among_numbers;
use crate::bytes::Window;
use crate::call::{Args, Invoke, is_constructor};
use crate::codes;
use crate::interpret::Interpreter;
use crate::machine::{self, A, B, C, D, Machine, Next, OWN, Step, flatten};
use crate::measure;
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row};
use crate::operate::{self, Fault, Kind};
use crate::property::{self, Descriptor, Got, Key, Place, Put, Refusal};
use crate::realm::Intrinsic;
use crate::spot::{self, Sort};
use crate::store::{CONFIGURABLE, ENUMERABLE, Name, ShapeId, Store, WRITABLE};
use crate::text;
use crate::unknown::{self, Made, Question, as_unknown};
use renderer_content::code::{Compare, Math};
use renderer_heap::{List, Mem, Ref, Value};

/// ECMAScript §7.1.1 ToPrimitive ( input [ , preferredType ] ).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Hint {
    Default,
    Text,
    Number,
}

/// A conversion of one value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Unary {
    Number,
    Numeric,
    Negate,
    BitNot,
    Text,
    Key,
    /// ECMAScript §7.1.5 ToIntegerOrInfinity ( argument ), and §7.1.20 ToLength ( argument ).
    Integer,
    Length,
    /// ECMAScript §7.1.22 ToIndex ( value ).
    Index,
    BigInt,
    /// ECMAScript §13.4 Update Expressions: `Numeric` with 1 added or taken away.
    Up,
    Down,
}

const UNARY: &[Unary] = &[
    Unary::Number,
    Unary::Numeric,
    Unary::Negate,
    Unary::BitNot,
    Unary::Text,
    Unary::Key,
    Unary::Integer,
    Unary::Length,
    Unary::Index,
    Unary::BigInt,
    Unary::Up,
    Unary::Down,
];

/// What a built-in wants an argument converted to, before it runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum To {
    /// As it is.
    Any,
    Text,
    Number,
    Integer,
    Length,
    Numeric,
    Index,
    BigInt,
    Primitive,
    /// Undefined stays undefined.
    MaybeText,
    MaybeNumber,
    MaybeInteger,
    /// ECMAScript §7.2.1 RequireObjectCoercible ( argument ) and then ToString: the `this` of the methods of texts.
    ThisText,
}

/// ECMAScript §7.1.5 ToIntegerOrInfinity ( argument ) of a number.
pub fn integer(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v.trunc() + 0.0 }
}

/// ECMAScript §7.1.20 ToLength ( argument ) of a number.
pub fn length(v: f64) -> f64 {
    integer(v).clamp(0.0, 9007199254740991.0)
}

/// The conversion, if it runs no code of the page.
pub fn at_once(store: &Store, mem: &mut Mem, how: Unary, v: Value) -> Result<Value, Fault> {
    let number = |mem: &Mem| operate::number(store, mem, v);
    Ok(match how {
        Unary::Number => Value::number(number(mem)?),
        Unary::Numeric => operate::numeric(store, mem, v)?,
        Unary::Negate => {
            return operate::math(
                store,
                mem,
                Math::Mul,
                operate::numeric(store, mem, v)?,
                Value::int(-1),
            )
            .or_else(|fault| match operate::kind(v) {
                Kind::BigInt(r) => Ok(crate::bigint::negated(mem, r)),
                _ => Err(fault),
            });
        }
        Unary::BitNot => match operate::numeric(store, mem, v)?.as_number() {
            Some(v) => Value::int(!operate::int32(v)),
            None => match operate::kind(v) {
                Kind::BigInt(r) => crate::bigint::inverted(mem, r),
                kind => unreachable!("ToNumeric gave {kind:?}"),
            },
        },
        Unary::Text => operate::text_of(mem, v)?,
        Unary::Key => match operate::kind(v) {
            Kind::Symbol(_) => v,
            _ => operate::text_of(mem, v)?,
        },
        Unary::Integer => Value::number(integer(number(mem)?)),
        Unary::Length => Value::number(length(number(mem)?)),
        Unary::Index => {
            let index = integer(number(mem)?);
            if !(0.0..=9007199254740991.0).contains(&index) {
                return Err(Fault::Range("Invalid index"));
            }
            Value::number(index)
        }
        Unary::BigInt => crate::bigint::of_value(store, mem, v)?,
        Unary::Up | Unary::Down => {
            let by = if how == Unary::Up { 1 } else { -1 };
            let v = operate::numeric(store, mem, v)?;
            let one = one_of(mem, v, by);
            operate::math(store, mem, Math::Add, v, one)?
        }
    })
}

/// The number `by` of the type that the number or the BigInt `v` has.
pub fn one_of(mem: &mut Mem, v: Value, by: i8) -> Value {
    match operate::kind(v) {
        Kind::BigInt(_) => crate::bigint::of_int(mem, i64::from(by)),
        _ => Value::int(i32::from(by)),
    }
}

/// The argument of a built-in as it wants it.
#[inline]
pub fn argument(store: &Store, mem: &mut Mem, to: To, v: Value) -> Result<Value, Fault> {
    let is_so = match to {
        To::Any => true,
        To::Number | To::Numeric => v.as_number().is_some(),
        To::Integer => v.as_int().is_some(),
        To::Text | To::ThisText => text::is_text(v),
        _ => false,
    };
    if is_so {
        return Ok(v);
    }
    converted(store, mem, to, v)
}

/// The same of a value that is not of the sort yet, or may not be.
fn converted(store: &Store, mem: &mut Mem, to: To, v: Value) -> Result<Value, Fault> {
    let how = match to {
        To::Any => return Ok(v),
        To::MaybeText | To::MaybeNumber | To::MaybeInteger if v == Value::UNDEFINED => {
            return Ok(v);
        }
        To::Primitive => {
            return match operate::kind(v) {
                Kind::Object(_) => Err(Fault::Object),
                Kind::Unknown(_) => Err(Fault::Unknown),
                _ => Ok(v),
            };
        }
        To::ThisText if v == Value::UNDEFINED || v == Value::NULL => {
            return Err(Fault::This);
        }
        To::Text | To::MaybeText | To::ThisText => Unary::Text,
        To::Number | To::MaybeNumber => Unary::Number,
        To::Integer | To::MaybeInteger => Unary::Integer,
        To::Length => Unary::Length,
        To::Numeric => Unary::Numeric,
        To::Index => Unary::Index,
        To::BigInt => Unary::BigInt,
    };
    at_once(store, mem, how, v)
}

impl To {
    /// The same of a value that is there.
    fn given(self) -> To {
        match self {
            To::MaybeText => To::Text,
            To::MaybeNumber => To::Number,
            To::MaybeInteger => To::Integer,
            to => to,
        }
    }

    /// The hint an object is asked for its primitive value with.
    fn hint(self) -> Hint {
        match self {
            To::Text | To::MaybeText | To::ThisText => Hint::Text,
            _ => Hint::Number,
        }
    }
}

fn hint_of(v: Value) -> Hint {
    [Hint::Default, Hint::Text, Hint::Number][v.as_int().expect("a hint's number") as usize]
}

/// ECMAScript §7.1.1 ToPrimitive ( input [ , preferredType ] ), or with a third cell that is true §7.1.1.1
/// OrdinaryToPrimitive ( O, hint ).
pub fn to_primitive(s: &mut Step<'_, '_>) -> Next {
    let v = s.at(A);
    let hint = hint_of(s.at(B));
    let names = match hint {
        Hint::Text => [Name::TO_STRING, Name::VALUE_OF],
        _ => [Name::VALUE_OF, Name::TO_STRING],
    };
    let is_object = |v| matches!(operate::kind(v), Kind::Object(_));
    match s.stage() {
        0 if !is_object(v) => Next::Return(v),
        // What nobody gave yet has a text of its own where it is made one, as a class for addresses has.
        0 if hint != Hint::Number
            && (spot::is_given_object(s.interpreter.store, s.mem, v)
                || spot::is_open_item(s.interpreter.store, s.mem, v)) =>
        {
            let text = s.interpreter.store.name(spot::TEXT);
            s.get_name(v, text, OWN, 10)
        }
        10 => Next::Return(spot::is_text(s.interpreter.store, s.mem, s.at(OWN))),
        0 if s.at(C) == Value::TRUE => s.to(3),
        0 => s.get_name(v, Name::TO_PRIMITIVE, OWN, 1),
        1 => {
            let Some(method) = need!(s.method(OWN)) else {
                return s.to(3);
            };
            let hint = match hint {
                Hint::Default => Name::DEFAULT,
                Hint::Text => Name::STRING,
                Hint::Number => Name::NUMBER,
            };
            s.call(method, v, &[Value::name(hint.0)], OWN, 2)
        }
        // What a method that is asked returned.
        2 if is_object(s.at(OWN)) => s.type_error("Cannot convert object to primitive value"),
        3 | 5 => {
            let name = names[(s.stage() as usize - 3) / 2];
            let then = s.stage() + 1;
            s.get_name(v, name, OWN, then)
        }
        4 | 6 => {
            let (method, next) = (s.at(OWN), s.stage() + 1);
            if !operate::is_callable(s.mem, method) {
                return s.to(if next == 5 { 5 } else { 9 });
            }
            s.call(method, v, &[], OWN, if next == 5 { 7 } else { 8 })
        }
        7 if is_object(s.at(OWN)) => s.to(5),
        8 if is_object(s.at(OWN)) => s.to(9),
        9 => s.type_error("Cannot convert object to primitive value"),
        _ => Next::Return(s.at(OWN)),
    }
}

/// Converts an object in a cell to its primitive value, and goes on at the stage; none if the cell has one already.
fn primitive(s: &mut Step<'_, '_>, cell: usize, hint: Hint, then: i32) -> Option<Next> {
    let v = s.at(cell);
    if !matches!(operate::kind(v), Kind::Object(_)) {
        return None;
    }
    let given = [v, Value::int(hint as i32)];
    Some(s.run(Machine::ToPrimitive, given, cell, then))
}

/// ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator ( lVal, opText, rVal ) where an operand is an object.
pub fn math(s: &mut Step<'_, '_>) -> Next {
    let math = math_of(s.at(C));
    let hint = if math == Math::Add {
        Hint::Default
    } else {
        Hint::Number
    };
    match s.stage() {
        0 => primitive(s, A, hint, 1).unwrap_or_else(|| s.to(1)),
        1 => {
            if math != Math::Add && matches!(operate::kind(s.at(A)), Kind::Symbol(_)) {
                return s.type_error("Cannot convert a Symbol value to a number");
            }
            primitive(s, B, hint, 2).unwrap_or_else(|| s.to(2))
        }
        _ => match s.interpreter.math(s.mem, math, s.frame[A], s.frame[B]) {
            Ok(v) => Next::Return(v),
            Err(fault) => s.fault(fault),
        },
    }
}

pub fn math_of(v: Value) -> Math {
    const ALL: [Math; 12] = [
        Math::Add,
        Math::Sub,
        Math::Mul,
        Math::Div,
        Math::Mod,
        Math::Exp,
        Math::And,
        Math::Or,
        Math::Xor,
        Math::Shl,
        Math::Sar,
        Math::Shr,
    ];
    ALL[v.as_int().expect("an operator's number") as usize]
}

pub fn compare_of(v: Value) -> Compare {
    const ALL: [Compare; 8] = [
        Compare::Less,
        Compare::LessEqual,
        Compare::Greater,
        Compare::GreaterEqual,
        Compare::Equal,
        Compare::NotEqual,
        Compare::StrictEqual,
        Compare::StrictNotEqual,
    ];
    ALL[v.as_int().expect("a comparison's number") as usize]
}

/// ECMAScript §7.2.13 IsLessThan ( x, y, LeftFirst ) and §7.2.14 IsLooselyEqual ( x, y ) where an operand is an object.
pub fn compare(s: &mut Step<'_, '_>) -> Next {
    let compare = compare_of(s.at(C));
    let equality = matches!(compare, Compare::Equal | Compare::NotEqual);
    let hint = if equality {
        Hint::Default
    } else {
        Hint::Number
    };
    match s.stage() {
        0 => primitive(s, A, hint, 1).unwrap_or_else(|| s.to(1)),
        1 => primitive(s, B, hint, 2).unwrap_or_else(|| s.to(2)),
        2 => {
            let (a, b) = (s.at(A), s.at(B));
            let question = Question::Compare(compare, a, b);
            if question.known(s.mem).is_none() {
                let store = s.interpreter.store;
                return Next::Return(unknown::answer(store, s.mem, question, false));
            }
            let known = |v| unknown::known(s.mem, v).expect("both are known");
            let (a, b) = (known(a), known(b));
            if operate::are_long_texts(s.interpreter.store, s.mem, compare, a, b) {
                return s.run(Machine::CompareTexts, [a, b, s.at(C)], OWN - 1, 3);
            }
            match operate::compare(s.interpreter.store, s.mem, compare, a, b) {
                Ok(v) => s.return_boolean(v),
                Err(fault) => s.fault(fault),
            }
        }
        _ => Next::Return(s.at(OWN - 1)),
    }
}

pub fn unary(s: &mut Step<'_, '_>) -> Next {
    let how = UNARY[s.at(B).as_int().expect("a conversion's number") as usize];
    if s.stage() == 0 {
        let hint = match how {
            Unary::Text | Unary::Key => Hint::Text,
            _ => Hint::Number,
        };
        if let Some(next) = primitive(s, A, hint, 1) {
            return next;
        }
    }
    let v = s.at(A);
    let made = match as_unknown(v) {
        Some(_) if s.at(C) == Value::TRUE => s.text_of_unknown(v),
        Some(_) => {
            let example = need!(s.assume(v, Assumed::Conversion));
            at_once(s.interpreter.store, s.mem, how, example)
        }
        None => at_once(s.interpreter.store, s.mem, how, v),
    };
    match made {
        Ok(v) => Next::Return(v),
        Err(fault) => s.fault(fault),
    }
}

/// Converts what a built-in is given in the order it asks for it, an object by the page's own code, and then calls it. The
/// built-in, `this`, a `Row` of the arguments, and new.target.
pub fn coerce(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    let at = s.stage() as usize;
    let callee = s.object(A);
    let number = s.mem.get(callee).own_cell(crate::object::function::CODE);
    let native = s
        .interpreter
        .store
        .tables
        .native(number.as_int().expect("a built-in's number") as u32);
    let row = s.row(C);
    let takes = |i: usize| native.takes.get(i).copied().unwrap_or(native.rest);
    // Two stages for each value: its primitive value, and what is made of that.
    if at % 2 == 1 {
        let to = if at == 1 {
            native.this
        } else {
            takes(at / 2 - 1)
        };
        let v = s.at(NOW);
        let row = s.mem.get(row);
        let given = match at {
            1 => s.at(B),
            _ => row.cells.get(s.mem, (at / 2 - 1) as u32).unwrap_or(v),
        };
        // An object that says it is undefined was given all the same.
        let to = if given == v { to } else { to.given() };
        let v = match argument(s.interpreter.store, s.mem, to, v) {
            Ok(v) => v,
            Err(Fault::This) => {
                let name = s.interpreter.method_name(s.mem, s.at(A));
                return s.type_error(&format!("{name} called on null or undefined"));
            }
            Err(fault) => return s.fault(fault),
        };
        if at == 1 {
            s.set(B, v);
        } else {
            let row = s.row(C);
            let mut cells = std::mem::take(&mut s.mem.edit(row).cells);
            while cells.len() < (at / 2) as u32 {
                cells = cells.push(s.mem, Value::UNDEFINED);
            }
            cells.set(s.mem, (at / 2 - 1) as u32, v);
            s.mem.edit(row).cells = cells;
        }
        return s.to(at as i32 + 1);
    }
    let given = s.mem.get(row).cells.len() as usize;
    if at / 2 > native.takes.len().max(given) {
        let arguments = Args::of_row(s.mem, s.at(C));
        return Next::Tail(Invoke {
            callee: s.at(A),
            this: s.at(B),
            new_target: s.at(D),
            arguments,
        });
    }
    let (to, v) = if at == 0 {
        (native.this, s.at(B))
    } else {
        let given = s.mem.get(row).cells.get(s.mem, (at / 2 - 1) as u32);
        (takes(at / 2 - 1), given.unwrap_or(Value::UNDEFINED))
    };
    s.set(NOW, v);
    let then = at as i32 + 1;
    if to == To::Any {
        return s.to(then);
    }
    primitive(s, NOW, to.hint(), then).unwrap_or_else(|| s.to(then))
}

/// ECMAScript §6.2.5.5 GetValue ( V ) of `object[key]`, whose key is any value.
pub fn get_value(s: &mut Step<'_, '_>) -> Next {
    let from = s.at(A);
    match s.stage() {
        0 => {
            if from == Value::UNDEFINED || from == Value::NULL {
                let error = s.interpreter.nothing_read_at(s.mem, from, s.frame[B]);
                return Next::Throw(error);
            }
            need!(s.take_examples(&[B], Assumed::Property));
            s.convert(Unary::Key, B, 1)
        }
        1 => {
            s.expect(OWN, 2);
            flatten(s, B).unwrap_or(Next::More)
        }
        2 => {
            let key = s.key(B);
            if let Key::Index(index) = key
                && text::is_text(from)
                && text::in_pieces(s.interpreter.store, s.mem, from).is_some()
            {
                let given = [
                    from,
                    Value::number(f64::from(index)),
                    Value::int(machine::Unit::Item as i32),
                ];
                return s.run(Machine::UnitAt, given, OWN, 3);
            }
            let receiver = if s.at(C) == Value::HOLE {
                from
            } else {
                s.at(C)
            };
            if let Some(r) = from.as_object() {
                if spot::opens(s.interpreter, s.mem, r, key) {
                    need!(spot::turns(s.interpreter, s.mem, r).map_err(Next::Ask));
                }
                if key == Key::Name(Name::LENGTH) {
                    need!(s.ask_end(r));
                }
                if let Got::Ask(question) = s.interpreter.get(s.mem, r, key) {
                    return Next::Ask(question);
                }
            }
            s.get_with(from, key, receiver, OWN, 3)
        }
        _ => Next::Return(s.at(OWN)),
    }
}

/// Whether an object may have a property whose name is unknown: one whose class says nothing of its names.
pub fn takes_unknown_names(mem: &Mem, r: Ref<Object>) -> bool {
    let class = mem.get(r).class();
    let has_its_own = matches!(
        class,
        Class::Array
            | Class::Arguments
            | Class::Text
            | Class::TypedArray
            | Class::Namespace
            | Class::Proxy
    );
    !has_its_own && !class.is_exotic()
}

/// The places of an array where a write changes an element or adds the next one.
///
/// Residual: a write further behind goes to the place of the number at hand, and the path says that it assumed so. The diff that lets an
/// array hold an element whose place is unknown ends that; until then such a write shows nothing of another place.
fn places(mem: &Mem, r: Ref<Object>) -> Option<Vec<f64>> {
    let of = property::elements(mem, r).filter(|_| mem.get(r).is(Class::Array))?;
    let of = mem.get(of);
    (of.sparse.is_none()).then(|| (0..=of.length).map(f64::from).collect())
}

/// ECMAScript §6.2.5.6 PutValue ( V, W ): the object, the key, the value, whether a refusal throws, and the receiver, a
/// hole if that is the object.
pub fn put_value(s: &mut Step<'_, '_>) -> Next {
    let into = s.at(A);
    let receiver = match s.at(machine::A + 4) {
        Value::HOLE => into,
        receiver => receiver,
    };
    match s.stage() {
        0 => {
            let sort = match unknown::known(s.mem, s.at(B)).and_then(Value::as_number) {
                Some(_) => Sort::List,
                None => Sort::Members,
            };
            need!(s.take_for(A, sort));
            need!(s.take_sort(A, false, Assumed::Write));
            let into = s.at(A);
            if into == Value::UNDEFINED || into == Value::NULL {
                let (into, key) = (s.show(into), s.show(s.at(B)));
                let text = match s.at(B).as_object() {
                    Some(_) => format!("Cannot set properties of {into}"),
                    None => format!("Cannot set properties of {into} (setting '{key}')"),
                };
                return s.type_error(&text);
            }
            let key = s.at(B);
            if let (None, Some(r)) = (unknown::known(s.mem, key), into.as_object()) {
                let sort = need!(s.ask_sort(key));
                if sort == Some(Sort::Number)
                    && let Some(places) = places(s.mem, r)
                {
                    s.work.charge(places.len() as u64);
                    if let Some(place) = need!(among_numbers(s, key, places)) {
                        return s.give(B, place, 1);
                    }
                }
                // A symbol and an object are known, now that the sort was asked: every other value is the text it says.
                let is_array = s.mem.get(r).is(Class::Array) && sort == Some(Sort::Text);
                let is_said = sort.is_some() || unknown::example(s.mem, key).is_some();
                if unknown::known(s.mem, key).is_none()
                    && (is_array || takes_unknown_names(s.mem, r) && is_said)
                {
                    let name = match s.interpreter.unary(s.mem, Unary::Text, key) {
                        Ok(name) => name,
                        Err(fault) => return s.fault(fault),
                    };
                    s.set(B, name);
                    return s.run(Machine::NameIn, [into, name], OWN, 10);
                }
            }
            need!(s.take_examples(&[B], Assumed::Write));
            s.convert(Unary::Key, B, 1)
        }
        // A name of its own, where it is none of the object's.
        10 => {
            let name = s.at(OWN);
            if name != Value::HOLE {
                s.set(B, name);
            } else if !takes_unknown_names(s.mem, s.object(A)) {
                // Another place of an array: see `places`.
                need!(s.take_examples(&[B], Assumed::Write));
                return s.convert(Unary::Key, B, 1);
            }
            s.to(1)
        }
        1 => {
            let key = s.key(B);
            let on = match into.as_object() {
                Some(r) => r,
                None => s
                    .interpreter
                    .prototype_of_primitive(s.mem, into)
                    .expect("no undefined and no null"),
            };
            if into.as_object().is_none() && text::is_text(into) && own_of_text(s, into, key) {
                return s.interpreter.refusal(
                    s.mem,
                    Refusal::ReadOnly,
                    key,
                    into,
                    s.frame[D] == Value::TRUE,
                );
            }
            match s.interpreter.put(s.mem, on, key, s.frame[C], receiver) {
                Put::Ask(question) => Next::Ask(question),
                Put::Done => Next::Return(Value::TRUE),
                Put::Refused(why) => {
                    let strict = s.at(D) == Value::TRUE;
                    s.interpreter.refusal(s.mem, why, key, receiver, strict)
                }
                Put::Setter(setter) => s.call(setter, receiver, &[s.frame[C]], OWN, 9),
                Put::Proxy(proxy) if Value::object(proxy) == receiver && on != proxy => {
                    // The property is defined on a receiver that has its own ways: §10.1.9.2, steps 2.c to 2.e.
                    crate::proxy::own_of(s, receiver, key.kept(), OWN, 6)
                }
                Put::Proxy(proxy) => {
                    let given = [Value::object(proxy), key.kept(), s.at(C), receiver];
                    s.run(Machine::ProxySet, given, OWN, 5)
                }
                // §10.4.2.4 ArraySetLength ( A, Desc ), steps 3 to 5: both conversions, and they agree.
                Put::Length => {
                    let v = s.at(C);
                    s.set(OWN, v);
                    s.convert(Unary::Number, OWN, 2)
                }
                Put::Element(r, key) => {
                    let how = crate::builtins::typed_array::conversion(s.mem, r);
                    let was = s.at(C);
                    s.set(OWN, Value::object(r));
                    s.set(OWN + 1, was);
                    s.set(B, key.kept());
                    s.convert(how, C, 4)
                }
            }
        }
        2 => {
            let v = s.at(C);
            s.set(OWN + 1, v);
            s.convert(Unary::Number, OWN + 1, 3)
        }
        3 => {
            let (first, second) = (s.number(OWN), s.number(OWN + 1));
            if f64::from(first as u32) != second {
                return s.range_error("Invalid array length");
            }
            s.set_number(C, second);
            s.to(1)
        }
        4 => {
            let (r, key) = (s.object(OWN), s.key(B));
            crate::builtins::typed_array::set_element(
                s.interpreter.store,
                s.mem,
                r,
                key,
                s.frame[C],
            );
            let store: &Store = s.interpreter.store;
            crate::builtins::typed_array::say_element(store, s.mem, r, key, s.at(OWN + 1));
            Next::Return(Value::TRUE)
        }
        // What a proxy's [[Set]] returned.
        5 | 8 => {
            if s.at(OWN) == Value::TRUE {
                return Next::Return(Value::TRUE);
            }
            let (key, strict) = (s.key(B), s.at(D) == Value::TRUE);
            s.interpreter
                .refusal(s.mem, Refusal::ByProxy, key, receiver, strict)
        }
        // The own property of the receiver that is a proxy or a namespace.
        6 => {
            let to = match s.at(OWN) {
                Value::UNDEFINED => Descriptor::data(s.at(C), crate::store::PLAIN),
                row => {
                    let own = descriptor_of(s.mem, row);
                    if own.is_accessor() || own.writable == Some(false) {
                        s.set(OWN, Value::FALSE);
                        return s.to(8);
                    }
                    Descriptor {
                        value: Some(s.at(C)),
                        ..Descriptor::default()
                    }
                }
            };
            let to = descriptor_row(s.mem, &to);
            let key = s.key(B).kept();
            s.run(Machine::Define, [receiver, key, to, Value::TRUE], OWN, 8)
        }
        _ => Next::Return(Value::TRUE),
    }
}

fn own_of_text(s: &Step<'_, '_>, text: Value, key: Key) -> bool {
    match key {
        Key::Open(_) => false,
        Key::Name(name) => name == Name::LENGTH,
        Key::Index(index) => index < text::len(s.interpreter.store, s.mem, text),
    }
}

/// ECMAScript §13.5.1.2 Runtime Semantics: Evaluation of `delete object[key]`, and with a fourth cell that is true the
/// [[Delete]] alone.
pub fn delete(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            need!(s.take_sort(A, true, Assumed::Delete));
            let from = s.at(A);
            if from == Value::UNDEFINED || from == Value::NULL {
                return s.type_error("Cannot convert undefined or null to object");
            }
            if as_unknown(s.at(B)).is_some() {
                let r = need!(s.to_object(from));
                s.set(A, Value::object(r));
            }
            s.name_among(A, B, Machine::OwnNameIn, Assumed::Delete, 3)
                .unwrap_or_else(|| s.convert(Unary::Key, B, 1))
        }
        3 if s.at(B) == Value::HOLE => Next::Return(Value::TRUE),
        3 => s.to(1),
        1 => {
            let key = s.key(B);
            let r = need!(s.to_object(s.frame[A]));
            if s.mem.get(r).is(Class::Proxy) {
                return s.run(Machine::ProxyDelete, [Value::object(r), key.kept()], D, 2);
            }
            if let Some(question) = s.interpreter.asks_name(s.mem, r, key) {
                return Next::Ask(question);
            }
            let done = s.interpreter.delete(s.mem, r, key);
            s.set(D, Value::boolean(done));
            s.to(2)
        }
        _ => {
            if s.at(D) == Value::FALSE && s.at(C) == Value::TRUE {
                let (key, of) = (s.show(s.at(B)), s.show(s.at(A)));
                let r = s.at(A).as_object();
                if r.is_some_and(|r| s.mem.get(r).is(Class::Proxy)) {
                    return s.type_error(&format!(
                        "'deleteProperty' on proxy: trap returned falsish for property '{key}'"
                    ));
                }
                return s.type_error(&format!("Cannot delete property '{key}' of {of}"));
            }
            Next::Return(s.at(D))
        }
    }
}

/// ECMAScript §13.10.1 Runtime Semantics: Evaluation of `a in b`.
pub fn is_in(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            need!(s.take_for(B, Sort::Members));
            need!(s.take_sort(B, false, Assumed::In));
            let Some(_) = s.at(B).as_object() else {
                let (key, of) = (s.show(s.at(A)), s.show(s.at(B)));
                return s.type_error(&format!(
                    "Cannot use 'in' operator to search for '{key}' in {of}"
                ));
            };
            s.name_among(B, A, Machine::NameIn, Assumed::In, 3)
                .unwrap_or_else(|| s.convert(Unary::Key, A, 1))
        }
        3 if s.at(A) == Value::HOLE => Next::Return(Value::FALSE),
        3 => s.to(1),
        1 => {
            let (of, key) = (s.object(B), s.key(A));
            s.has(of, key, C, 2)
        }
        _ if s.at(C) == Value::FALSE => {
            let (of, key) = (s.object(B), s.key(A));
            let lacks = need!(s.lacks(of, key));
            s.return_boolean(!lacks)
        }
        _ => Next::Return(s.at(C)),
    }
}

/// ECMAScript §7.3.12 HasProperty ( O, P ), with §10.1.7.1 OrdinaryHasProperty ( O, P ).
pub fn has(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 1 {
        return Next::Return(s.at(C));
    }
    let key = s.key(B);
    let r = s.object(A);
    if let Got::Ask(question) = s.interpreter.get(s.mem, r, key) {
        return Next::Ask(question);
    }
    match s.interpreter.has(s.mem, r, key) {
        Ok(has) => s.return_boolean(has),
        Err(proxy) => s.run(Machine::ProxyHas, [Value::object(proxy), key.kept()], C, 1),
    }
}

/// ECMAScript §13.10.2 InstanceofOperator ( V, target ).
pub fn instance_of(s: &mut Step<'_, '_>) -> Next {
    let (v, target) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            need!(s.take_sort(A, false, Assumed::InstanceOf));
            need!(s.take_sort(B, false, Assumed::InstanceOf));
            let target = s.at(B);
            if target.as_object().is_none() {
                return s.type_error("Right-hand side of 'instanceof' is not an object");
            }
            s.get_name(target, Name::HAS_INSTANCE, OWN, 1)
        }
        1 => match need!(s.method(OWN)) {
            Some(method) => s.call(method, target, &[v], OWN, 2),
            None if !operate::is_callable(s.mem, target) => {
                s.type_error("Right-hand side of 'instanceof' is not callable")
            }
            None => s.run(Machine::HasInstance, [target, v], OWN, 2),
        },
        _ => {
            let yes = need!(s.truth(s.frame[OWN]));
            s.return_boolean(yes)
        }
    }
}

impl Interpreter<'_> {
    /// `instance_of` in one step, where the class has the realm's own `Symbol.hasInstance` and nothing of the page has to run.
    pub fn is_instance(&mut self, mem: &mut Mem, v: Value, target: Value) -> Option<bool> {
        let class = target.as_object()?;
        let method = self.get(mem, class, Key::Name(Name::HAS_INSTANCE));
        let is_own = self.is_intrinsic(mem, method, Intrinsic::HasInstance);
        let of = mem.get(class);
        if self.by_machines
            || !is_own
            || !of.is_callable()
            || of.is(Class::Bound)
            || as_unknown(v).is_some()
        {
            return None;
        }
        let Some(mut at) = v.as_object() else {
            return Some(false);
        };
        let prototype = match self.get(mem, class, Key::Name(Name::PROTOTYPE)) {
            Got::Value(v) => v.as_object()?,
            _ => return None,
        };
        let mut climbs = 0;
        let is = loop {
            let object = mem.get(at);
            if object.is(Class::Proxy) {
                return None;
            }
            climbs += 1;
            match object.prototype.some() {
                Some(above) if above == prototype => break true,
                Some(above) => at = above,
                None => break false,
            }
        };
        self.spend(climbs).then_some(is)
    }
}

/// ECMAScript §7.3.20 OrdinaryHasInstance ( C, O ).
pub fn has_instance(s: &mut Step<'_, '_>) -> Next {
    let (constructor, v) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            if !operate::is_callable(s.mem, constructor) {
                return Next::Return(Value::FALSE);
            }
            let r = s.object(A);
            if s.mem.get(r).is(Class::Bound) {
                let target = s.mem.get(r).own_cell(0);
                return s.run(Machine::InstanceOf, [v, target], OWN, 9);
            }
            if v.as_object().is_none() {
                return Next::Return(Value::FALSE);
            }
            s.get_name(constructor, Name::PROTOTYPE, OWN, 1)
        }
        1 => {
            if s.at(OWN).as_object().is_none() {
                let prototype = s.show(s.at(OWN));
                return s.type_error(&format!(
                    "Function has non-object prototype '{prototype}' in instanceof check"
                ));
            }
            s.to(2)
        }
        // Goes up one prototype a step.
        2 => {
            let r = s.object(B);
            if s.mem.get(r).is(Class::Proxy) {
                return s.run(Machine::ProxyGetPrototype, [Value::object(r)], B, 3);
            }
            let above = s.mem.get(r).prototype;
            s.work.charge(1);
            let above = above.some().map_or(Value::NULL, Value::object);
            s.give(B, above, 3)
        }
        3 if s.at(B) == Value::NULL => Next::Return(Value::FALSE),
        3 if s.at(B) == s.at(OWN) => Next::Return(Value::TRUE),
        3 => s.to(2),
        _ => Next::Return(s.at(OWN)),
    }
}

/// ECMAScript §7.3.23 SpeciesConstructor ( O, defaultConstructor ).
pub fn species(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.get_name(s.at(A), Name::CONSTRUCTOR, OWN, 1),
        1 => {
            let constructor = s.at(OWN);
            if constructor == Value::UNDEFINED {
                return Next::Return(s.at(B));
            }
            if constructor.as_object().is_none() {
                return s.type_error("The .constructor property is not an object");
            }
            s.get_name(constructor, Name::SPECIES, OWN, 2)
        }
        _ => {
            let species = s.at(OWN);
            if species == Value::UNDEFINED || species == Value::NULL {
                return Next::Return(s.at(B));
            }
            if is_constructor(s.interpreter, s.mem, species) {
                return Next::Return(species);
            }
            s.type_error("object.constructor[Symbol.species] is not a constructor")
        }
    }
}

/// A descriptor as a `Row`: the value, the getter, the setter, and the three attributes, each a hole where it is not given.
pub fn descriptor_row(mem: &mut Mem, of: &Descriptor) -> Value {
    let flag = |v: Option<bool>| v.map_or(Value::HOLE, Value::boolean);
    let cells = [
        of.value.unwrap_or(Value::HOLE),
        of.get.unwrap_or(Value::HOLE),
        of.set.unwrap_or(Value::HOLE),
        flag(of.writable),
        flag(of.enumerable),
        flag(of.configurable),
    ];
    let list = List::default().extend(mem, cells);
    Row::value(Row::of(mem, list))
}

pub fn descriptor_of(mem: &Mem, row: Value) -> Descriptor {
    let list = *mem.get(Row::at(row)).cells;
    let at = |i| list.get(mem, i).filter(|v| *v != Value::HOLE);
    let flag = |i| at(i).map(|v| v == Value::TRUE);
    Descriptor {
        value: at(0),
        get: at(1),
        set: at(2),
        writable: flag(3),
        enumerable: flag(4),
        configurable: flag(5),
    }
}

/// Whether a definition takes more than one step: of a proxy, of the length of an array and of an element that is converted.
pub fn needs_machine(mem: &Mem, on: Ref<Object>, key: Key, to: &Descriptor) -> bool {
    match mem.get(on).class() {
        _ if matches!(key, Key::Open(_)) => true,
        Class::Proxy => true,
        Class::Array => key == Key::Name(Name::LENGTH) && to.value.is_some(),
        Class::TypedArray => to.value.is_some(),
        // A setter of its named properties may run.
        Class::Platform => true,
        _ => false,
    }
}

/// ECMAScript §7.3.8 DefinePropertyOrThrow ( O, P, desc ).
pub fn define(s: &mut Step<'_, '_>) -> Next {
    let (r, key) = (s.object(A), s.key(B));
    let mut to = descriptor_of(s.mem, s.at(C));
    let throws = s.at(D) != Value::TRUE;
    match s.stage() {
        0 => {
            if s.mem.get(r).is(Class::Proxy) {
                return s.run(Machine::ProxyDefine, [s.at(A), s.at(B), s.at(C)], OWN, 1);
            }
            if matches!(key, Key::Open(_)) {
                if takes_unknown_names(s.mem, r) {
                    return s.run(Machine::OwnNameIn, [s.at(A), s.at(B)], OWN, 7);
                }
                need!(s.take_examples(&[B], Assumed::Defined));
                let kept = s.key(B).kept();
                s.set(B, kept);
                return Next::More;
            }
            if let Some(question) = s.interpreter.asks_name(s.mem, r, key) {
                return Next::Ask(question);
            }
            let length = key == Key::Name(Name::LENGTH) && s.mem.get(r).is(Class::Array);
            if let Some(value) = to.value.filter(|_| length) {
                s.set(OWN, value);
                return s.convert(Unary::Number, OWN, 2);
            }
            s.to(4)
        }
        1 if s.at(OWN) == Value::TRUE => Next::Return(Value::TRUE),
        1 => {
            if !throws {
                return Next::Return(Value::FALSE);
            }
            let key = key.value(s.mem);
            let key = s.show(key);
            s.type_error(&format!(
                "'defineProperty' on proxy: trap returned falsish for property '{key}'"
            ))
        }
        2 => {
            // The value is converted a second time, and the two agree: §10.4.2.4, steps 3 to 5.
            let first = s.at(OWN);
            s.set(machine::A + 4, first);
            s.set(OWN, to.value.expect("the length is given"));
            s.convert(Unary::Number, OWN, 3)
        }
        3 => {
            let (first, second) = (s.number(machine::A + 4), s.number(OWN));
            if f64::from(first as u32) != second {
                return s.range_error("Invalid array length");
            }
            to.value = Some(Value::number(second));
            let row = descriptor_row(s.mem, &to);
            s.give(C, row, 4)
        }
        // The name that the unknown one is, or none of the object's.
        7 => {
            if s.at(OWN) != Value::HOLE {
                let kept = s.key(OWN).kept();
                s.set(B, kept);
            }
            s.to(4)
        }
        4 if s.interpreter.asks_name(s.mem, r, key).is_some() => {
            let question = s.interpreter.asks_name(s.mem, r, key);
            Next::Ask(question.expect("just there"))
        }
        4 => match s.interpreter.define(s.mem, r, key, &to) {
            Put::Done => Next::Return(Value::TRUE),
            Put::Element(..) => {
                let how = crate::builtins::typed_array::conversion(s.mem, r);
                s.set(OWN, to.value.expect("an element is given"));
                s.convert(how, OWN, 5)
            }
            Put::Setter(setter) => {
                let value = to.value.unwrap_or(Value::UNDEFINED);
                s.call(setter, s.frame[A], &[value], OWN, 6)
            }
            Put::Refused(why) if !throws => Next::Return(Value::boolean(why.says())),
            Put::Refused(why) => {
                let error = s.interpreter.refused(s.mem, why, key, s.frame[A]);
                Next::Throw(error)
            }
            put => unreachable!("a definition came to {put:?}"),
        },
        6 => Next::Return(Value::TRUE),
        _ => {
            crate::builtins::typed_array::set_element(
                s.interpreter.store,
                s.mem,
                r,
                key,
                s.frame[OWN],
            );
            Next::Return(Value::TRUE)
        }
    }
}

/// ECMAScript §6.2.6.5 ToPropertyDescriptor ( Obj ): each field is asked for with HasProperty and then read.
pub fn to_descriptor(s: &mut Step<'_, '_>) -> Next {
    const FIELDS: [(Name, u32); 6] = [
        (Name::ENUMERABLE, 4),
        (Name::CONFIGURABLE, 5),
        (Name::VALUE, 0),
        (Name::WRITABLE, 3),
        (Name::GET, 1),
        (Name::SET, 2),
    ];
    const ROW: usize = OWN;
    const NOW: usize = OWN + 1;
    let at = s.stage();
    if at == 0 {
        if s.at(A).as_object().is_none() {
            let v = s.show(s.at(A));
            return s.type_error(&format!("Property description must be an object: {v}"));
        }
        let row = descriptor_row(s.mem, &Descriptor::default());
        s.set(ROW, row);
        return s.to(1);
    }
    let (field, part) = ((at - 1) / 3, (at - 1) % 3);
    let Some(&(name, cell)) = FIELDS.get(field as usize) else {
        let of = descriptor_of(s.mem, s.at(ROW));
        if of.is_accessor() && of.is_data() {
            let v = s.show(s.at(A));
            return s.type_error(&format!(
                "Invalid property descriptor. Cannot both specify accessors and a value or writable attribute, {v}"
            ));
        }
        return Next::Return(s.at(ROW));
    };
    match part {
        0 => s.has(s.object(A), Key::Name(name), NOW, at + 1),
        1 if s.at(NOW) == Value::FALSE => s.to(at + 2),
        1 => s.get_name(s.at(A), name, NOW, at + 1),
        _ => {
            let mut v = s.at(NOW);
            if matches!(cell, 1 | 2) {
                if v != Value::UNDEFINED && !operate::is_callable(s.mem, v) {
                    let what = if cell == 1 { "Getter" } else { "Setter" };
                    let v = s.show(v);
                    return s.type_error(&format!("{what} must be a function: {v}"));
                }
            } else if cell > 2 {
                v = Value::boolean(need!(s.truth(v)));
            }
            let row = s.row(ROW);
            let cells = *s.mem.get(row).cells;
            cells.set(s.mem, cell, v);
            s.to(at + 1)
        }
    }
}

/// ECMAScript §6.2.6.4 FromPropertyDescriptor ( Desc ).
pub fn from_descriptor(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Descriptor) -> Value {
    let above = mem.get(interpreter.realm).object_prototype;
    let r = interpreter.new_object(mem, above);
    let flag = |v: Option<bool>| v.map(Value::boolean);
    for (name, value) in [
        (Name::VALUE, of.value),
        (Name::WRITABLE, flag(of.writable)),
        (Name::GET, of.get),
        (Name::SET, of.set),
        (Name::ENUMERABLE, flag(of.enumerable)),
        (Name::CONFIGURABLE, flag(of.configurable)),
    ] {
        if let Some(value) = value {
            interpreter.define_own(mem, r, Key::Name(name), value, crate::store::PLAIN);
        }
    }
    Value::object(r)
}

impl Interpreter<'_> {
    /// The descriptor of an own property: ECMAScript §10.1.5.1 OrdinaryGetOwnProperty ( O, P ).
    pub fn own_descriptor(
        &mut self,
        mem: &mut Mem,
        r: Ref<Object>,
        key: Key,
    ) -> Option<Descriptor> {
        let own = self.own(mem, r, key)?;
        let mut of = Descriptor {
            enumerable: Some(own.has(ENUMERABLE)),
            configurable: Some(own.has(CONFIGURABLE)),
            ..Descriptor::default()
        };
        if own.is_accessor() {
            let accessor = mem.get(crate::object::Accessor::at(own.value));
            (of.get, of.set) = (Some(accessor.get), Some(accessor.set));
        } else {
            (of.value, of.writable) = (Some(own.value), Some(own.has(WRITABLE)));
        }
        Some(of)
    }

    /// ECMAScript §10.1.7.1 OrdinaryHasProperty ( O, P ), or the proxy that is met.
    pub fn has(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Result<bool, Ref<Object>> {
        match self.get(mem, r, key) {
            Got::Proxy(proxy) => Err(proxy),
            Got::Absent => Ok(false),
            _ => Ok(true),
        }
    }

    /// ECMAScript §7.1.18 ToObject ( argument ) of a primitive value; none for undefined and null.
    pub fn wrap(&mut self, mem: &mut Mem, v: Value) -> Option<Ref<Object>> {
        let above = self.prototype_of_primitive(mem, v)?;
        let class = if text::is_text(v) {
            Class::Text
        } else {
            Class::Primitive
        };
        let length = text::is_text(v).then(|| measure::length_of(self.store, mem, v));
        let shape = ShapeId::root(class.own());
        let (r, object) = Object::make(mem, class, shape, above, 4);
        object.set_own_cell(0, v);
        if let Some(length) = length {
            object.set_own_cell(1, length);
        }
        Some(r)
    }

    /// The operator, on values of which some may be unknown but none is an object.
    pub fn math(&mut self, mem: &mut Mem, math: Math, a: Value, b: Value) -> Result<Value, Fault> {
        // An object says its own primitive value, whatever is unknown of the other.
        if a.as_object().is_some() || b.as_object().is_some() {
            return Err(Fault::Object);
        }
        let store = self.store;
        let mut of = [a, b];
        // What is known of the whole stays so beside a part that no text is known of.
        for i in [0, 1] {
            let is_text = |v| unknown::sort(mem, v) == Some(Sort::Text);
            if math == Math::Add
                && unknown::example(mem, of[i]).is_none()
                && (is_text(of[i]) || is_text(of[1 - i]))
            {
                of[i] = unknown::as_text(store, mem, of[i], Value::name(Name::EMPTY.0));
            }
        }
        let v = unknown::operate(mem, of, |mem, [a, b]| {
            if math == Math::Add && (text::is_text(a) || text::is_text(b)) {
                let [a, b] = [(of[0], a), (of[1], b)].map(|(of, is)| said_of(store, mem, of, is));
                return text::join(store, mem, a?, b?);
            }
            operate::math(store, mem, math, a, b)
        })?;
        if as_unknown(v).is_none() {
            return Ok(v);
        }
        let adds = [a, b].into_iter().all(|v| match math {
            Math::Add => unknown::sort(mem, v).is_some_and(|sort| sort != Sort::Text),
            _ => unknown::is_no_bigint(mem, v),
        });
        if adds {
            unknown::always(mem, v, Sort::Number);
        }
        if let Some(by) = b.as_int().filter(|_| matches!(math, Math::Add | Math::Sub)) {
            let by = if math == Math::Add {
                Some(by)
            } else {
                by.checked_neg()
            };
            by.into_iter().for_each(|by| measure::added(mem, v, a, by));
        }
        for (of, with, is_left) in [(a, b, false), (b, a, true)] {
            let with = unknown::known(mem, with).filter(|v| match operate::kind(*v) {
                Kind::Object(_) | Kind::BigInt(_) | Kind::Symbol(_) => false,
                Kind::Text(_) => math != Math::Add,
                _ => true,
            });
            if let Some(with) = with.and_then(|with| operate::number(store, mem, with).ok()) {
                codes::stepped(mem, v, of, math, with, is_left);
            }
        }
        if math == Math::Add {
            // An operand whose text comes from outside makes this a join.
            unknown::made(store, mem, v, Made::Joined(a, b));
        }
        Ok(v)
    }

    /// What a value throws that has no property to read.
    pub fn nothing_read(&mut self, mem: &mut Mem, from: Value, key: Key) -> Value {
        let key = key.value(mem);
        self.nothing_read_at(mem, from, key)
    }

    pub fn nothing_read_at(&mut self, mem: &mut Mem, from: Value, key: Value) -> Value {
        let text = if key.as_symbol() == Some(Name::ITERATOR.0) {
            let from = self.described(mem, from);
            format!("{from} is not iterable (cannot read property Symbol(Symbol.iterator))")
        } else {
            let (from, key) = (self.show(mem, from), self.show(mem, key));
            format!("Cannot read properties of {from} (reading '{key}')")
        };
        self.type_error(mem, &text)
    }

    /// The TypeError of a write or a definition that was refused, as V8 words it.
    pub fn refused(&mut self, mem: &mut Mem, why: Refusal, key: Key, of: Value) -> Value {
        let (is_index, key) = (matches!(key, Key::Index(_)), key.value(mem));
        let made_by = of.as_object().and_then(|r| self.constructor_name(mem, r));
        let has_kind = of.as_object().is_none() && as_unknown(of).is_none();
        let kind = has_kind.then(|| operate::type_of(mem, of));
        let kind = kind.map(|kind| self.show(mem, kind));
        let (key, of) = (self.show(mem, key), self.show(mem, of));
        let text = match why {
            Refusal::ReadOnly => {
                let kind = kind.unwrap_or("object".to_owned());
                format!("Cannot assign to read only property '{key}' of {kind} '{of}'")
            }
            Refusal::NotMade => {
                let kind = kind.unwrap_or("object".to_owned());
                format!("Cannot create property '{key}' on {kind} '{of}'")
            }
            Refusal::NoSetter => {
                format!("Cannot set property {key} of {of} which has only a getter")
            }
            Refusal::Fixed => format!("Cannot add property {key}, object is not extensible"),
            Refusal::Closed => format!("Cannot define property {key}, object is not extensible"),
            Refusal::Redefined => format!("Cannot redefine property: {key}"),
            Refusal::OfModule => format!("Cannot assign to property '{key}' of {of}"),
            Refusal::NoIndex => "Invalid typed array index".to_owned(),
            Refusal::Named | Refusal::OfWeb | Refusal::WebDefines => {
                let of = made_by.unwrap_or(of);
                let (what, kind) = match is_index {
                    true if why == Refusal::OfWeb => {
                        (format!("an indexed property [{key}]"), "Indexed")
                    }
                    true => (format!("an indexed property [{key}]"), "Index"),
                    false => (format!("a named property '{key}'"), "Named"),
                };
                let because = match why {
                    Refusal::Named => "Accessor properties are not allowed".to_owned(),
                    _ => format!("{kind} property setter is not supported"),
                };
                format!("Failed to set {what} on '{of}': {because}.")
            }
            Refusal::ByProxy => {
                format!("'set' on proxy: trap returned falsish for property '{key}'")
            }
        };
        self.type_error(mem, &text)
    }

    /// What a refused write comes to: a throw in strict code, and nothing in sloppy code.
    fn refusal(&mut self, mem: &mut Mem, why: Refusal, key: Key, of: Value, strict: bool) -> Next {
        if strict {
            Next::Throw(self.refused(mem, why, key, of))
        } else {
            Next::Return(Value::boolean(why.says()))
        }
    }

    /// The error a fault throws, or the name of what is not built.
    pub fn fault(&mut self, mem: &mut Mem, fault: Fault) -> Result<Value, &'static str> {
        let (of, text) = match fault {
            Fault::Type(text) => (Intrinsic::TypeErrorPrototype, text),
            Fault::Range(text) => (Intrinsic::RangeErrorPrototype, text),
            Fault::This => unreachable!("`Interpreter::stop` and `convert` name the method"),
            Fault::NoBigInt(v) => {
                let text = format!("Cannot convert {} to a BigInt", self.show(mem, v));
                let of = if text::is_text(v) {
                    Intrinsic::SyntaxErrorPrototype
                } else {
                    Intrinsic::TypeErrorPrototype
                };
                return Ok(self.error(mem, of, &text));
            }
            Fault::Fraction(v) => {
                let v = crate::number::text(v);
                let text = format!(
                    "The number {v} cannot be converted to a BigInt because it is not an integer"
                );
                return Ok(self.error(mem, Intrinsic::RangeErrorPrototype, &text));
            }
            Fault::Unknown => return Err("a built-in function converts an unknown"),
            Fault::Object => unreachable!("an object is converted by a machine"),
        };
        Ok(self.error(mem, of, text))
    }
}

/// Whether an own property lies where a write of the loop may reach it at once.
pub fn is_plain_place(place: Place) -> bool {
    matches!(place, Place::Cell(_))
}

/// ECMAScript §7.3.14 SetIntegrityLevel ( O, level ) and §7.3.15 TestIntegrityLevel ( O, level ): the object, whether it is
/// about frozen (2) or sealed (1), and whether it is tested. Without a level it is only made to take no more keys.
pub fn integrity(s: &mut Step<'_, '_>) -> Next {
    const KEYS: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let r = s.object(A);
    let (frozen, tests) = (s.at(B) == Value::int(2), s.at(C) == Value::TRUE);
    let proxy = s.mem.get(r).is(Class::Proxy);
    let ordinary = !proxy && !s.mem.get(r).is(Class::Namespace);
    if ordinary && !tests {
        if !Window::may_be_fixed(s.mem, r) || s.interpreter.has_names(s.mem, r) {
            return Next::Return(Value::FALSE);
        }
        s.interpreter.restrict(s.mem, r, frozen);
        return Next::Return(Value::TRUE);
    }
    match s.stage() {
        0 if tests => {
            if proxy {
                return s.run(Machine::ProxyIsExtensible, [s.at(A)], NOW, 1);
            }
            let fixed = s.mem.get(r).has(crate::object::flag::FIXED);
            s.give(NOW, Value::boolean(!fixed), 1)
        }
        0 => s.run(Machine::ProxyPreventExtensions, [s.at(A)], NOW, 1),
        1 if tests && s.at(NOW) == Value::TRUE => Next::Return(Value::FALSE),
        1 if !tests && s.at(NOW) == Value::FALSE => Next::Return(Value::FALSE),
        1 => {
            s.set_number(AT, 0.0);
            let all = Value::int(i32::from(crate::keys::ALL));
            s.run(Machine::Keys, [s.at(A), all], KEYS, 2)
        }
        2 => {
            let (keys, at) = (*s.mem.get(s.row(KEYS)).cells, s.number(AT) as u32);
            let Some(key) = keys.get(s.mem, at) else {
                return Next::Return(Value::TRUE);
            };
            s.work.charge(1);
            if !tests && !frozen {
                let to = Descriptor {
                    configurable: Some(false),
                    ..Descriptor::default()
                };
                let key = Key::from_kept(key);
                s.set_number(AT, f64::from(at + 1));
                return s.define(r, key, to, 2);
            }
            crate::proxy::own_of(s, s.at(A), key, NOW, 3)
        }
        _ => {
            let at = s.number(AT) as u32;
            let key = s
                .mem
                .get(s.row(KEYS))
                .cells
                .get(s.mem, at)
                .expect("just read");
            s.set_number(AT, f64::from(at + 1));
            if s.at(NOW) == Value::UNDEFINED {
                return s.to(2);
            }
            let own = descriptor_of(s.mem, s.at(NOW));
            if tests {
                // §10.4.5.1 has the elements of a typed array configurable; Chrome 159 says such an array is sealed all the same.
                let element = s.mem.get(r).is(Class::TypedArray)
                    && matches!(Key::from_kept(key), Key::Index(_));
                let open = own.configurable == Some(true) && !element
                    || frozen && own.writable == Some(true);
                return if open {
                    Next::Return(Value::FALSE)
                } else {
                    s.to(2)
                };
            }
            let to = Descriptor {
                configurable: Some(false),
                writable: (!own.is_accessor()).then_some(false),
                ..Descriptor::default()
            };
            s.define(r, Key::from_kept(key), to, 2)
        }
    }
}

/// The text of the value `is` that `of` has, whose units say that they came from an unknown if it is one: what the path settled it to be may
/// be no text at all, as the `undefined` of a member that is not there, and a reader is to see that nobody wrote those words.
pub fn said_of(store: &Store, mem: &mut Mem, of: Value, is: Value) -> Result<Value, Fault> {
    let text = operate::text_of(mem, is)?;
    match as_unknown(of) {
        Some(of) if !text::has_parts(store, mem, text) => {
            Ok(text::in_place_of(store, mem, of, text))
        }
        _ => Ok(text),
    }
}
