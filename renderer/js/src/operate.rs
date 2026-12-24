//! ECMAScript §13.15.4 EvaluateStringOrNumericBinaryExpression, §7.2 Testing and Comparison Operations and the
//! conversions they use, on values that are known. An operation matches the kind of its value here, and the match does
//! not compile without the unknown.

use crate::object::{Object, tag};
use crate::store::Name;
use crate::unknown::Unknown;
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
    Text(Name),
    Object(Ref<Object>),
    Unknown(Ref<Unknown>),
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
    if let Some(name) = v.as_name() {
        Kind::Text(Name(name))
    } else if let Some(r) = v.as_handle::<{ tag::OBJECT }, _>() {
        Kind::Object(r)
    } else if let Some(r) = v.as_handle::<{ tag::UNKNOWN }, _>() {
        Kind::Unknown(r)
    } else {
        panic!("{v:?} is the engine's own and no value of script")
    }
}

/// ECMAScript §7.1.6 ToInt32: modulo 2^32.
fn int32(v: f64) -> i32 {
    if v.abs() < 2f64.powi(63) {
        v as i64 as i32
    } else if v.is_finite() {
        // A double this large is a multiple of 2^11, so its remainder is exact.
        (v % 2f64.powi(32)) as i64 as i32
    } else {
        0
    }
}

/// ECMAScript §7.1.4 ToNumber ( argument ).
fn number(v: Value) -> f64 {
    match kind(v) {
        Kind::Number(v) => v,
        Kind::Undefined => f64::NAN,
        Kind::Null | Kind::Boolean(false) => 0.0,
        Kind::Boolean(true) => 1.0,
        Kind::Text(_) => panic!(
            "ECMAScript §7.1.4.1.1 StringToNumber is not built: port Blink's reader of a number"
        ),
        Kind::Object(_) => {
            panic!("ECMAScript §7.1.1 ToPrimitive is not built: a step machine that calls the page")
        }
        Kind::Unknown(_) => unreachable!("an unknown is taken apart before the operation"),
    }
}

/// The operator on two known values.
pub fn math(math: Math, a: Value, b: Value) -> Value {
    if let (Math::Add, Kind::Text(_), _) | (Math::Add, _, Kind::Text(_)) = (math, kind(a), kind(b))
    {
        panic!(
            "ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator on texts is not built: a text record of the heap"
        );
    }
    let (a, b) = (number(a), number(b));
    let (x, y) = (int32(a), int32(b));
    match math {
        Math::Add => Value::number(a + b),
        Math::Sub => Value::number(a - b),
        Math::Mul => Value::number(a * b),
        Math::Div => Value::number(a / b),
        Math::Mod => Value::number(a % b),
        Math::Exp => panic!(
            "ECMAScript §6.1.6.1.3 Number::exponentiate is not built: port the pow that Chromium runs"
        ),
        Math::And => Value::int(x & y),
        Math::Or => Value::int(x | y),
        Math::Xor => Value::int(x ^ y),
        Math::Shl => Value::int(x.wrapping_shl(y as u32)),
        Math::Sar => Value::int(x.wrapping_shr(y as u32)),
        Math::Shr => Value::number(f64::from((x as u32).wrapping_shr(y as u32))),
    }
}

/// ECMAScript §7.1.3 ToNumeric ( value ).
pub fn numeric(v: Value) -> Value {
    if v.as_number().is_some() {
        v
    } else {
        Value::number(number(v))
    }
}

/// ECMAScript §7.1.2 ToBoolean ( argument ).
pub fn truthy(v: Value) -> bool {
    match kind(v) {
        Kind::Undefined | Kind::Null => false,
        Kind::Boolean(v) => v,
        Kind::Number(v) => v != 0.0 && !v.is_nan(),
        Kind::Text(name) => name != Name::EMPTY,
        Kind::Object(_) => true,
        Kind::Unknown(_) => unreachable!("an unknown is taken apart before the operation"),
    }
}

/// ECMAScript §7.2.15 IsStrictlyEqual ( x, y ).
#[inline]
pub fn strictly_equal(a: Value, b: Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

/// ECMAScript §7.2.14 IsLooselyEqual ( x, y ).
fn loosely_equal(a: Value, b: Value) -> bool {
    match (kind(a), kind(b)) {
        (Kind::Undefined | Kind::Null, Kind::Undefined | Kind::Null) => true,
        (Kind::Undefined | Kind::Null, _) | (_, Kind::Undefined | Kind::Null) => false,
        (Kind::Number(_), Kind::Number(_))
        | (Kind::Text(_), Kind::Text(_))
        | (Kind::Boolean(_), Kind::Boolean(_))
        | (Kind::Object(_), Kind::Object(_)) => strictly_equal(a, b),
        _ => number(a) == number(b),
    }
}

/// ECMAScript §7.2.13 IsLessThan ( x, y, LeftFirst ), as the order it asks for; none where a side is NaN.
fn order(a: Value, b: Value) -> Option<Ordering> {
    if let (Kind::Text(_), Kind::Text(_)) = (kind(a), kind(b)) {
        panic!("ECMAScript §7.2.13 IsLessThan of two texts is not built: compare their code units");
    }
    number(a).partial_cmp(&number(b))
}

pub fn compare(compare: Compare, a: Value, b: Value) -> bool {
    match compare {
        Compare::Less => order(a, b) == Some(Ordering::Less),
        Compare::Greater => order(a, b) == Some(Ordering::Greater),
        Compare::LessEqual => matches!(order(a, b), Some(Ordering::Less | Ordering::Equal)),
        Compare::GreaterEqual => matches!(order(a, b), Some(Ordering::Greater | Ordering::Equal)),
        Compare::StrictEqual => strictly_equal(a, b),
        Compare::StrictNotEqual => !strictly_equal(a, b),
        Compare::Equal => loosely_equal(a, b),
        Compare::NotEqual => !loosely_equal(a, b),
    }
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
        assert_eq!(int32(2f64.powi(64) + 2f64.powi(12)), 4096);
        assert_eq!(int32(-(2f64.powi(64) + 2f64.powi(12))), -4096);
        assert_eq!(int32(2f64.powi(84) + 2f64.powi(32) * 3.0), 0);
    }
}
