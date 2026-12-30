//! ECMAScript §13.15.4 EvaluateStringOrNumericBinaryExpression, §7.2 Testing and Comparison Operations and the
//! conversions they use, on values that are known. An operation matches the kind of its value here, and the match does
//! not compile without the unknown.

use crate::bigint::{self, BigInt};
use crate::number;
use crate::object::{Object, tag};
use crate::store::{Name, Store};
use crate::text::{self, PIECE};
use crate::unknown::{Unknown, as_unknown};
use math::power_of_two;
use renderer_content::code::{Compare, Math};
use renderer_heap::{Mem, Ref, Value};
use std::cmp::Ordering;

/// What a value of script is.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Undefined,
    Null,
    Boolean(bool),
    Number(f64),
    Text(Value),
    Symbol(Name),
    BigInt(Ref<BigInt>),
    Object(Ref<Object>),
    Unknown(Ref<Unknown>),
}

/// Why an operation gives no value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// It converts an object first, which may run the page's code: a machine does.
    Object,
    /// It throws a TypeError or a RangeError with this message.
    Type(&'static str),
    Range(&'static str),
    /// A method is called on undefined or null.
    This,
    /// ECMAScript §7.1.13 ToBigInt ( argument ) of this value throws, and §21.2.1.1.1 NumberToBigInt ( number ) of this one.
    NoBigInt(Value),
    Fraction(f64),
    /// It asks an unknown what nobody asks the path.
    Unknown,
}

impl Fault {
    const SYMBOL_NUMBER: Fault = Fault::Type("Cannot convert a Symbol value to a number");
    const SYMBOL_TEXT: Fault = Fault::Type("Cannot convert a Symbol value to a string");
    const BIGINT_NUMBER: Fault = Fault::Type("Cannot convert a BigInt value to a number");
    const MIXED: Fault = Fault::Type("Cannot mix BigInt and other types, use explicit conversions");
}

pub fn kind(v: Value) -> Kind {
    if let Some(v) = v.as_number() {
        return Kind::Number(v);
    }
    match v {
        Value::UNDEFINED => return Kind::Undefined,
        Value::NULL => return Kind::Null,
        Value::TRUE => return Kind::Boolean(true),
        Value::FALSE => return Kind::Boolean(false),
        _ => {}
    }
    if text::is_text(v) {
        Kind::Text(v)
    } else if let Some(r) = v.as_handle::<{ tag::OBJECT }, _>() {
        Kind::Object(r)
    } else if let Some(name) = v.as_symbol() {
        Kind::Symbol(Name(name))
    } else if let Some(r) = v.as_handle::<{ tag::BIGINT }, _>() {
        Kind::BigInt(r)
    } else if let Some(r) = v.as_handle::<{ tag::UNKNOWN }, _>() {
        Kind::Unknown(r)
    } else {
        panic!("{v:?} is the engine's own and no value of script")
    }
}

pub fn is_callable(mem: &Mem, v: Value) -> bool {
    matches!(kind(v), Kind::Object(r) if mem.get(r).is_callable())
}

/// ECMAScript §7.1.6 ToInt32: modulo 2^32.
pub fn int32(v: f64) -> i32 {
    if v.abs() < power_of_two(63) {
        v as i64 as i32
    } else if v.is_finite() {
        // A double this large is a multiple of 2^11, so its remainder is exact.
        (v % power_of_two(32)) as i64 as i32
    } else {
        0
    }
}

/// ECMAScript §7.1.4 ToNumber ( argument ).
pub fn number(store: &Store, mem: &Mem, v: Value) -> Result<f64, Fault> {
    match kind(v) {
        Kind::Number(v) => Ok(v),
        Kind::Undefined => Ok(f64::NAN),
        Kind::Null | Kind::Boolean(false) => Ok(0.0),
        Kind::Boolean(true) => Ok(1.0),
        Kind::Text(v) => Ok(number::of_text(store, mem, v)),
        Kind::Symbol(_) => Err(Fault::SYMBOL_NUMBER),
        Kind::BigInt(_) => Err(Fault::BIGINT_NUMBER),
        Kind::Object(_) => Err(Fault::Object),
        Kind::Unknown(_) => Err(Fault::Unknown),
    }
}

fn int_text(mem: &mut Mem, v: i32) -> Value {
    let mut units = [0; 11];
    let mut at = units.len();
    let mut left = v.unsigned_abs();
    while left != 0 || at == units.len() {
        at -= 1;
        units[at] = u16::from(b'0') + (left % 10) as u16;
        left /= 10;
    }
    if v < 0 {
        at -= 1;
        units[at] = u16::from(b'-');
    }
    text::short(mem, &units[at..])
}

/// ECMAScript §7.1.17 ToString ( argument ) of what is neither a symbol, an object nor unknown.
pub fn to_text(mem: &mut Mem, v: Value) -> Value {
    text_of(mem, v).expect("a value that has a text")
}

/// ECMAScript §7.1.17 ToString ( argument ).
pub fn text_of(mem: &mut Mem, v: Value) -> Result<Value, Fault> {
    let name = |name: Name| Ok(Value::name(name.0));
    match kind(v) {
        Kind::Text(v) => Ok(v),
        Kind::Undefined => name(Name::UNDEFINED),
        Kind::Null => name(Name::NULL),
        Kind::Boolean(v) => name(if v { Name::TRUE } else { Name::FALSE }),
        Kind::Number(number) => Ok(match v.as_int() {
            Some(int) => int_text(mem, int),
            None => text::row(mem, number::text(number).as_bytes()),
        }),
        Kind::BigInt(r) => {
            let digits = bigint::text(mem, r, 10);
            Ok(text::of_latin1(mem, digits.as_bytes()))
        }
        Kind::Symbol(_) => Err(Fault::SYMBOL_TEXT),
        Kind::Object(_) => Err(Fault::Object),
        Kind::Unknown(_) => Err(Fault::Unknown),
    }
}

/// The operator on two known values: ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator ( lVal, opText, rVal ).
pub fn math(store: &Store, mem: &mut Mem, math: Math, a: Value, b: Value) -> Result<Value, Fault> {
    let is_object = |v| matches!(kind(v), Kind::Object(_));
    if is_object(a) || is_object(b) {
        return Err(Fault::Object);
    }
    if math == Math::Add && (text::is_text(a) || text::is_text(b)) {
        let (a, b) = (text_of(mem, a)?, text_of(mem, b)?);
        return text::join(store, mem, a, b);
    }
    if let (Kind::BigInt(a), Kind::BigInt(b)) = (kind(a), kind(b)) {
        return bigint::math(mem, math, a, b);
    }
    if matches!(kind(a), Kind::BigInt(_)) || matches!(kind(b), Kind::BigInt(_)) {
        // The other operand's own conversion comes before the mixing is seen.
        for v in [a, b] {
            if !matches!(kind(v), Kind::BigInt(_)) {
                number(store, mem, v)?;
            }
        }
        return Err(Fault::MIXED);
    }
    Ok(numbers(
        math,
        number(store, mem, a)?,
        number(store, mem, b)?,
    ))
}

/// The operator on two numbers: ECMAScript §6.1.6.1 The Number Type.
pub fn numbers(math: Math, a: f64, b: f64) -> Value {
    let (x, y) = (int32(a), int32(b));
    match math {
        Math::Add => Value::number(a + b),
        Math::Sub => Value::number(a - b),
        Math::Mul => Value::number(a * b),
        Math::Div => Value::number(a / b),
        Math::Mod => Value::number(a % b),
        Math::Exp => Value::number(math::pow(a, b)),
        Math::And => Value::int(x & y),
        Math::Or => Value::int(x | y),
        Math::Xor => Value::int(x ^ y),
        Math::Shl => Value::int(x.wrapping_shl(y as u32)),
        Math::Sar => Value::int(x.wrapping_shr(y as u32)),
        Math::Shr => Value::number(f64::from((x as u32).wrapping_shr(y as u32))),
    }
}

/// ECMAScript §7.1.3 ToNumeric ( value ).
pub fn numeric(store: &Store, mem: &Mem, v: Value) -> Result<Value, Fault> {
    if v.as_number().is_some() || matches!(kind(v), Kind::BigInt(_)) {
        Ok(v)
    } else {
        number(store, mem, v).map(Value::number)
    }
}

/// ECMAScript §7.1.2 ToBoolean ( argument ). None for an unknown, of which a machine asks with `Step::truth`.
pub fn truthy(store: &Store, mem: &Mem, v: Value) -> Option<bool> {
    Some(match kind(v) {
        Kind::Undefined | Kind::Null => false,
        Kind::Boolean(v) => v,
        Kind::Number(v) => v != 0.0 && !v.is_nan(),
        Kind::Text(v) => v != Value::name(Name::EMPTY.0) && text::len(store, mem, v) != 0,
        Kind::BigInt(r) => !bigint::is_zero(mem, r),
        Kind::Object(r) => !mem.get(r).is_undetectable(),
        Kind::Symbol(_) => true,
        Kind::Unknown(_) => return None,
    })
}

/// Whether two texts are long and may be equal, so that a machine compares them.
pub fn are_long_texts(store: &Store, mem: &Mem, compare: Compare, a: Value, b: Value) -> bool {
    if !text::is_text(a) || !text::is_text(b) || a == b {
        return false;
    }
    let (x, y) = (text::len(store, mem, a), text::len(store, mem, b));
    let order = !matches!(
        compare,
        Compare::Equal | Compare::NotEqual | Compare::StrictEqual | Compare::StrictNotEqual
    );
    (order || x == y) && x.min(y) as usize > PIECE
}

/// How two texts stand to each other, which their first units mostly say. A step asks it of short ones; of long ones the solver does, for an
/// example.
pub fn text_order(store: &Store, mem: &Mem, a: Value, b: Value) -> Ordering {
    if [a, b]
        .iter()
        .any(|v| text::in_pieces(store, mem, *v).is_some())
    {
        let [a, b] = [a, b].map(|v| text::whole(store, mem, v));
        return a.units().cmp(b.units());
    }
    let (x, y) = (text::len(store, mem, a), text::len(store, mem, b));
    let common = x.min(y) as usize;
    let (mut left, mut right) = ([0; PIECE], [0; PIECE]);
    for from in (0..common).step_by(PIECE) {
        let count = PIECE.min(common - from);
        text::read(store, mem, a, from as u32, &mut left[..count]);
        text::read(store, mem, b, from as u32, &mut right[..count]);
        let order = left[..count].cmp(&right[..count]);
        if order != Ordering::Equal {
            return order;
        }
    }
    x.cmp(&y)
}

/// ECMAScript §7.2.15 IsStrictlyEqual ( x, y ).
#[inline]
pub fn strictly_equal(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    if a.tag() == tag::TEXT || b.tag() == tag::TEXT {
        return texts_equal(store, mem, a, b);
    }
    match (a.as_number(), b.as_number()) {
        (Some(a), Some(b)) => a == b,
        _ if a.tag() == tag::BIGINT => match (kind(a), kind(b)) {
            (Kind::BigInt(a), Kind::BigInt(b)) => bigint::order(mem, a, b) == Ordering::Equal,
            _ => false,
        },
        _ => a == b,
    }
}

/// ECMAScript §7.2.9 SameValue ( x, y ).
pub fn same_value(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(a), Some(b)) => a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan(),
        _ => strictly_equal(store, mem, a, b),
    }
}

/// ECMAScript §7.2.10 SameValueZero ( x, y ).
pub fn same_value_zero(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(a), Some(b)) => a == b || a.is_nan() && b.is_nan(),
        _ => strictly_equal(store, mem, a, b),
    }
}

#[inline(never)]
fn texts_equal(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    if let Some(same) = text::same_rows(store, mem, a, b) {
        return same;
    }
    text::is_text(a)
        && text::is_text(b)
        && text::len(store, mem, a) == text::len(store, mem, b)
        && text_order(store, mem, a, b) == Ordering::Equal
}

/// ECMAScript §7.2.14 IsLooselyEqual ( x, y ).
fn loosely_equal(store: &Store, mem: &Mem, a: Value, b: Value) -> Result<bool, Fault> {
    Ok(match (kind(a), kind(b)) {
        (Kind::Undefined | Kind::Null, Kind::Undefined | Kind::Null) => true,
        (Kind::Undefined | Kind::Null, Kind::Object(r))
        | (Kind::Object(r), Kind::Undefined | Kind::Null) => mem.get(r).is_undetectable(),
        (Kind::Undefined | Kind::Null, _) | (_, Kind::Undefined | Kind::Null) => false,
        (Kind::Number(_), Kind::Number(_))
        | (Kind::Text(_), Kind::Text(_))
        | (Kind::Boolean(_), Kind::Boolean(_))
        | (Kind::Symbol(_), Kind::Symbol(_))
        | (Kind::BigInt(_), Kind::BigInt(_))
        | (Kind::Object(_), Kind::Object(_)) => strictly_equal(store, mem, a, b),
        (Kind::Object(_), _) | (_, Kind::Object(_)) => return Err(Fault::Object),
        (Kind::Symbol(_), _) | (_, Kind::Symbol(_)) => false,
        (Kind::BigInt(r), _) => bigint::order_with(store, mem, r, b) == Some(Ordering::Equal),
        (_, Kind::BigInt(r)) => bigint::order_with(store, mem, r, a) == Some(Ordering::Equal),
        _ => number(store, mem, a)? == number(store, mem, b)?,
    })
}

/// ECMAScript §7.2.13 IsLessThan ( x, y, LeftFirst ), as the order it asks for; none where a side is NaN.
fn order(store: &Store, mem: &Mem, a: Value, b: Value) -> Result<Option<Ordering>, Fault> {
    if text::is_text(a) && text::is_text(b) {
        return Ok(Some(text_order(store, mem, a, b)));
    }
    let is_object = |v| matches!(kind(v), Kind::Object(_));
    if is_object(a) || is_object(b) {
        return Err(Fault::Object);
    }
    let not_symbol = |v| match kind(v) {
        Kind::Symbol(_) => Err(Fault::SYMBOL_NUMBER),
        _ => Ok(()),
    };
    not_symbol(a)?;
    not_symbol(b)?;
    match (kind(a), kind(b)) {
        (Kind::BigInt(r), _) => return Ok(bigint::order_with(store, mem, r, b)),
        (_, Kind::BigInt(r)) => {
            return Ok(bigint::order_with(store, mem, r, a).map(Ordering::reverse));
        }
        _ => {}
    }
    Ok(number(store, mem, a)?.partial_cmp(&number(store, mem, b)?))
}

/// Units of two texts that a comparison looks through at once.
const ALIKE: u32 = 1024;

/// Whether two texts are equal, where their lengths or their last units say that they are not, as they mostly do, or they lie in rows of bytes.
fn equal_by_ends(store: &Store, mem: &Mem, a: Value, b: Value) -> Option<bool> {
    let (x, y) = (text::len(store, mem, a), text::len(store, mem, b));
    if x != y {
        return Some(false);
    }
    let last = x.checked_sub(1)?;
    let both = [a, b];
    let [a, b] = both.map(|v| text::unit(store, mem, v, last));
    if a? != b? {
        return Some(false);
    }
    let is_short = x <= ALIKE;
    is_short
        .then(|| text::are_alike(store, mem, both, 0..x))
        .flatten()
}

/// What a comparison comes to where a look at the two values says it: of numbers, of what is undefined or null, and of texts of one row.
pub fn at_hand(store: &Store, mem: &Mem, compare: Compare, a: Value, b: Value) -> Option<bool> {
    if let (Some(a), Some(b)) = (a.as_number(), b.as_number()) {
        return Some(match compare {
            Compare::Less => a < b,
            Compare::LessEqual => a <= b,
            Compare::Greater => a > b,
            Compare::GreaterEqual => a >= b,
            Compare::Equal | Compare::StrictEqual => a == b,
            Compare::NotEqual | Compare::StrictNotEqual => a != b,
        });
    }
    let (is_loose, says) = match compare {
        Compare::StrictEqual => (false, true),
        Compare::StrictNotEqual => (false, false),
        Compare::Equal => (true, true),
        Compare::NotEqual => (true, false),
        _ => return None,
    };
    if as_unknown(a).is_some() || as_unknown(b).is_some() {
        return None;
    }
    let is_nothing = |v| v == Value::UNDEFINED || v == Value::NULL;
    let is_equal = if a.as_name().is_some() && b.as_name().is_some() {
        a == b
    } else if text::is_text(a) && text::is_text(b) {
        text::same_rows(store, mem, a, b).or_else(|| equal_by_ends(store, mem, a, b))?
    } else if is_loose && (is_nothing(a) || is_nothing(b)) {
        match kind(if is_nothing(a) { b } else { a }) {
            Kind::Undefined | Kind::Null => true,
            Kind::Object(r) => mem.get(r).is_undetectable(),
            _ => false,
        }
    } else if a.tag() == tag::BIGINT || is_loose && a.tag() != b.tag() {
        return None;
    } else {
        // Of two sorts, or one that has a value only once.
        a == b
    };
    Some(is_equal == says)
}

pub fn compare(
    store: &Store,
    mem: &Mem,
    compare: Compare,
    a: Value,
    b: Value,
) -> Result<bool, Fault> {
    let order = || order(store, mem, a, b);
    Ok(match compare {
        Compare::Less => order()? == Some(Ordering::Less),
        Compare::Greater => order()? == Some(Ordering::Greater),
        Compare::LessEqual => matches!(order()?, Some(Ordering::Less | Ordering::Equal)),
        Compare::GreaterEqual => matches!(order()?, Some(Ordering::Greater | Ordering::Equal)),
        Compare::StrictEqual => strictly_equal(store, mem, a, b),
        Compare::StrictNotEqual => !strictly_equal(store, mem, a, b),
        Compare::Equal => loosely_equal(store, mem, a, b)?,
        Compare::NotEqual => !loosely_equal(store, mem, a, b)?,
    })
}

/// ECMAScript §13.5.3 The typeof Operator.
pub fn type_of(mem: &Mem, v: Value) -> Value {
    Value::name(
        match kind(v) {
            Kind::Undefined => Name::UNDEFINED,
            Kind::Null => Name::OBJECT,
            Kind::Boolean(_) => Name::BOOLEAN,
            Kind::Number(_) => Name::NUMBER,
            Kind::Text(_) => Name::STRING,
            Kind::Symbol(_) => Name::SYMBOL,
            Kind::BigInt(_) => Name::BIGINT,
            Kind::Object(r) if mem.get(r).is_undetectable() => Name::UNDEFINED,
            Kind::Object(r) if mem.get(r).is_callable() => Name::FUNCTION,
            Kind::Object(_) => Name::OBJECT,
            Kind::Unknown(_) => unreachable!("an unknown is taken apart before the operation"),
        }
        .0,
    )
}

#[cfg(test)]
mod tests {
    use super::int32;
    use math::power_of_two;

    #[test]
    fn to_int32_is_modulo_two_to_the_32() {
        for (v, expected) in [
            (4294967297.0, 1),
            (-4294967297.0, -1),
            (2147483648.0, i32::MIN),
            (1e300, 0),
            (f64::NAN, 0),
            (f64::NEG_INFINITY, 0),
        ] {
            assert_eq!(int32(v), expected, "{v}");
        }
        assert_eq!(int32(power_of_two(64) + power_of_two(12)), 4096);
        assert_eq!(int32(-(power_of_two(64) + power_of_two(12))), -4096);
        assert_eq!(int32(power_of_two(84) + power_of_two(32) * 3.0), 0);
    }
}
