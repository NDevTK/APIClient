//! ECMAScript §13.15.4 EvaluateStringOrNumericBinaryExpression, §7.2 Testing and Comparison Operations and the
//! conversions they use, on values that are known. An operation matches the kind of its value here, and the match does
//! not compile without the unknown.

use crate::object::{Object, tag};
use crate::store::{Name, Store};
use crate::text::{self, PIECE};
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
    Text(Value),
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
    if text::is_text(v) {
        Kind::Text(v)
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

/// ECMAScript §6.1.6.1.20 Number::toString ( x, radix ) for radix 10: Rust writes the shortest digits that read back as
/// the number, as the section asks, and the form follows from where the point is.
pub fn number_text(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_owned();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if v == 0.0 {
        return "0".to_owned();
    }
    let text = format!("{:e}", v.abs());
    let (digits, exponent) = text.split_once('e').expect("Rust writes an exponent");
    let digits = digits.replace('.', "");
    let (k, n) = (
        digits.len() as i32,
        exponent.parse::<i32>().expect("an exponent") + 1,
    );
    let sign = if v < 0.0 { "-" } else { "" };
    if k <= n && n <= 21 {
        format!("{sign}{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{sign}{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(-n as usize))
    } else {
        let e = n - 1;
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        format!(
            "{sign}{first}{point}{rest}e{}{}",
            if e < 0 { '-' } else { '+' },
            e.abs()
        )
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

/// ECMAScript §7.1.17 ToString ( argument ).
fn to_text(mem: &mut Mem, v: Value) -> Value {
    let name = |name: Name| Value::name(name.0);
    match kind(v) {
        Kind::Text(v) => v,
        Kind::Undefined => name(Name::UNDEFINED),
        Kind::Null => name(Name::NULL),
        Kind::Boolean(v) => name(if v { Name::TRUE } else { Name::FALSE }),
        Kind::Number(number) => match v.as_int() {
            Some(int) => int_text(mem, int),
            None => {
                let units: Vec<u16> = number_text(number).encode_utf16().collect();
                text::short(mem, &units)
            }
        },
        Kind::Object(_) => {
            panic!("ECMAScript §7.1.1 ToPrimitive is not built: a step machine that calls the page")
        }
        Kind::Unknown(_) => unreachable!("an unknown is taken apart before the operation"),
    }
}

/// The operator on two known values: ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator ( lVal, opText, rVal ).
pub fn math(store: &Store, mem: &mut Mem, math: Math, a: Value, b: Value) -> Value {
    if math == Math::Add && (text::is_text(a) || text::is_text(b)) {
        let (a, b) = (to_text(mem, a), to_text(mem, b));
        return text::join(store, mem, a, b);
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
pub fn truthy(store: &Store, mem: &Mem, v: Value) -> bool {
    match kind(v) {
        Kind::Undefined | Kind::Null => false,
        Kind::Boolean(v) => v,
        Kind::Number(v) => v != 0.0 && !v.is_nan(),
        Kind::Text(v) => v != Value::name(Name::EMPTY.0) && text::len(store, mem, v) != 0,
        Kind::Object(_) => true,
        Kind::Unknown(_) => unreachable!("an unknown is taken apart before the operation"),
    }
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

/// How two texts stand to each other. A step asks it of short ones; of long ones the solver does, for an example.
fn text_order(store: &Store, mem: &Mem, a: Value, b: Value) -> Ordering {
    let (x, y) = (
        text::len(store, mem, a) as usize,
        text::len(store, mem, b) as usize,
    );
    if x.max(y) > PIECE {
        return text::whole(store, mem, a)
            .units()
            .cmp(text::whole(store, mem, b).units());
    }
    let (mut left, mut right) = ([0; PIECE], [0; PIECE]);
    text::read(store, mem, a, 0, &mut left[..x]);
    text::read(store, mem, b, 0, &mut right[..y]);
    left[..x].cmp(&right[..y])
}

/// ECMAScript §7.2.15 IsStrictlyEqual ( x, y ).
#[inline]
pub fn strictly_equal(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    if a.tag() == tag::TEXT || b.tag() == tag::TEXT {
        return texts_equal(store, mem, a, b);
    }
    match (a.as_number(), b.as_number()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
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
fn loosely_equal(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    match (kind(a), kind(b)) {
        (Kind::Undefined | Kind::Null, Kind::Undefined | Kind::Null) => true,
        (Kind::Undefined | Kind::Null, _) | (_, Kind::Undefined | Kind::Null) => false,
        (Kind::Number(_), Kind::Number(_))
        | (Kind::Text(_), Kind::Text(_))
        | (Kind::Boolean(_), Kind::Boolean(_))
        | (Kind::Object(_), Kind::Object(_)) => strictly_equal(store, mem, a, b),
        _ => number(a) == number(b),
    }
}

/// ECMAScript §7.2.13 IsLessThan ( x, y, LeftFirst ), as the order it asks for; none where a side is NaN.
fn order(store: &Store, mem: &Mem, a: Value, b: Value) -> Option<Ordering> {
    if text::is_text(a) && text::is_text(b) {
        return Some(text_order(store, mem, a, b));
    }
    number(a).partial_cmp(&number(b))
}

pub fn compare(store: &Store, mem: &Mem, compare: Compare, a: Value, b: Value) -> bool {
    let order = || order(store, mem, a, b);
    match compare {
        Compare::Less => order() == Some(Ordering::Less),
        Compare::Greater => order() == Some(Ordering::Greater),
        Compare::LessEqual => matches!(order(), Some(Ordering::Less | Ordering::Equal)),
        Compare::GreaterEqual => matches!(order(), Some(Ordering::Greater | Ordering::Equal)),
        Compare::StrictEqual => strictly_equal(store, mem, a, b),
        Compare::StrictNotEqual => !strictly_equal(store, mem, a, b),
        Compare::Equal => loosely_equal(store, mem, a, b),
        Compare::NotEqual => !loosely_equal(store, mem, a, b),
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
