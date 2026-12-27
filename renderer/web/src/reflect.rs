//! HTML §2.6.1 Reflecting content attributes in IDL attributes, by what the tables of `renderer_idl` say of each.

use crate::address::{self, Resolved};
use crate::element::change;
use crate::state::States;
use crate::tokens;
use renderer_dom::{QName, Tree, attributes, node};
use renderer_heap::Value;
use renderer_idl::{How, Known, Positive, Reflect};
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::ObjectValue;
use renderer_js::operate;
use renderer_js::store::Name;
use renderer_js::text;

/// Whether attributes that reflect this way are built.
///
/// Residual. Not covered: the attributes that name several elements, as `ariaLabelledByElements`. The next diff builds: their lists, beside
/// `node::named`. Absence shows as: a page that finds no such member.
pub fn is_built(of: &Reflect) -> bool {
    !matches!(of.how, How::Elements)
}

fn content(call: &Call<'_, '_>, of: &Reflect) -> Option<Value> {
    let element = call.this.as_object().expect("checked by who calls");
    let name = QName::plain(call.store().name(of.content));
    attributes::get(call.mem, element, name)
}

/// The getter steps.
pub fn get(call: &mut Call<'_, '_>, of: &Reflect) -> Result<Value, Stop> {
    let value = content(call, of);
    let empty = Value::name(Name::EMPTY.0);
    let units = |call: &Call<'_, '_>| match value {
        Some(value) => text::units(call.store(), call.mem, value),
        None => Vec::new(),
    };
    Ok(match of.how {
        How::Text => value.unwrap_or(empty),
        How::MaybeText => value.unwrap_or(Value::NULL),
        How::Boolean => Value::boolean(value.is_some()),
        How::Known(known, nullable) => {
            let state = state(call, known, value);
            state.map_or(if nullable { Value::NULL } else { empty }, |word| {
                Value::name(call.store().name(word).0)
            })
        }
        How::Long {
            only_natural,
            default,
        } => {
            let read = parse_integer(&units(call)).filter(|v| {
                (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(v)
                    && (!only_natural || *v >= 0.0)
            });
            Value::number(read.unwrap_or(f64::from(default)))
        }
        How::Unsigned {
            clamped,
            least,
            most,
            default,
            ..
        } => {
            let (least, most) = (f64::from(least), f64::from(most));
            let read = parse_integer(&units(call)).filter(|v| *v >= 0.0);
            Value::number(match read {
                Some(v) if (least..=most).contains(&v) => v,
                Some(v) if clamped => v.clamp(least, most),
                _ => f64::from(default),
            })
        }
        How::Double {
            only_positive,
            default,
        } => {
            let read = parse_float(&units(call)).filter(|v| *v > 0.0 || !only_positive);
            Value::number(read.unwrap_or(default))
        }
        How::Url => match value {
            None => empty,
            Some(value) => {
                let element = call.this.as_object().expect("checked by who calls");
                let document = call.mem.get(element).owner();
                match address::resolve(call.interpreter, call.mem, document, value) {
                    Resolved::Is(url) => url,
                    Resolved::Bad => value,
                }
            }
        },
        How::Tokens => return tokens::of_attribute(call, of.content),
        How::Element => {
            let states = States {
                store: call.interpreter.store,
                mem: call.mem,
            };
            let element = call.this.as_object().expect("checked by who calls");
            let found = states.associated(element, of.content);
            found.map_or(Value::NULL, Value::object)
        }
        How::Elements => {
            unreachable!("{} reflects in a way that is not built", of.content)
        }
    })
}

/// The setter steps, for a value of the attribute's type.
pub fn set(call: &mut Call<'_, '_>, of: &Reflect) -> Result<Value, Stop> {
    let given = call.argument(0);
    let number = |call: &Call<'_, '_>| call.number(0);
    let too_small =
        |call: &mut Call<'_, '_>, why| Err(crate::exception::throw(call, "IndexSizeError", why));
    let value = match of.how {
        How::Boolean if given == Value::FALSE => None,
        How::Boolean => Some(Value::name(Name::EMPTY.0)),
        How::MaybeText | How::Known(_, true) if given == Value::NULL => None,
        How::Long { only_natural, .. } if only_natural && number(call) < 0.0 => {
            return too_small(call, "The value provided is negative.");
        }
        How::Unsigned { positive, .. } if positive == Positive::Only && number(call) == 0.0 => {
            return too_small(call, "The value provided is 0, which is an invalid size.");
        }
        How::Unsigned {
            positive, default, ..
        } => {
            let least = if positive == Positive::No { 0.0 } else { 1.0 };
            let v = number(call);
            let fits = (least..=2147483647.0).contains(&v);
            let v = if fits { v } else { f64::from(default) };
            Some(operate::to_text(call.mem, Value::number(v)))
        }
        How::Double { only_positive, .. } if only_positive && number(call) <= 0.0 => {
            return Ok(Value::UNDEFINED);
        }
        How::Long { .. } | How::Double { .. } => Some(operate::to_text(call.mem, given)),
        How::Text | How::MaybeText | How::Known(..) | How::Url => Some(given),
        How::Element if given == Value::NULL => None,
        How::Element => Some(Value::name(Name::EMPTY.0)),
        How::Tokens | How::Elements => {
            unreachable!("{} reflects in a way that is not built", of.content)
        }
    };
    let element = call.this.as_object().expect("checked by who calls");
    let name = QName::plain(call.store().name(of.content));
    change(call, element, name, value);
    if matches!(of.how, How::Element) && given != Value::NULL {
        node::set_named(call.mem, element, name.local(), node::of_value(given));
    }
    Ok(Value::UNDEFINED)
}

/// HTML §2.3.3 "determine the state" of an attribute with this value, as its keyword.
fn state(call: &Call<'_, '_>, known: &Known, value: Option<Value>) -> Option<&'static str> {
    let Some(value) = value else {
        return known.missing;
    };
    let units = text::units(call.store(), call.mem, value);
    let is = |word: &&&'static str| {
        word.len() == units.len()
            && word
                .bytes()
                .zip(&units)
                .all(|(byte, unit)| u16::from(byte) == lower(*unit))
    };
    if let Some(word) = known.words.iter().find(is) {
        return Some(word);
    }
    if units.is_empty() {
        known.empty
    } else {
        known.invalid
    }
}

/// Infra §4.6 "ASCII lowercase".
pub fn lower(unit: u16) -> u16 {
    if (0x41..=0x5A).contains(&unit) {
        unit + 0x20
    } else {
        unit
    }
}

/// Infra §4.6 "ASCII whitespace".
pub fn is_space(unit: u16) -> bool {
    matches!(unit, 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

fn digits(units: &[u16]) -> usize {
    units
        .iter()
        .take_while(|unit| (0x30..=0x39).contains(*unit))
        .count()
}

/// The sign and what follows it, behind the spaces.
fn signed(units: &[u16]) -> (bool, &[u16]) {
    let from = units.iter().take_while(|unit| is_space(**unit)).count();
    match units[from..] {
        [0x2D, ref rest @ ..] => (true, rest),
        [0x2B, ref rest @ ..] => (false, rest),
        ref rest => (false, rest),
    }
}

/// HTML §2.3.4.1 "rules for parsing integers".
pub fn parse_integer(units: &[u16]) -> Option<f64> {
    let (negative, rest) = signed(units);
    let count = digits(rest);
    if count == 0 {
        return None;
    }
    let value = rest[..count]
        .iter()
        .fold(0.0, |v, unit| v * 10.0 + f64::from(unit - 0x30));
    Some(if negative { 0.0 - value } else { value })
}

/// HTML §2.3.4.3 "rules for parsing floating-point number values".
pub fn parse_float(units: &[u16]) -> Option<f64> {
    let (negative, rest) = signed(units);
    let whole = digits(rest);
    let mut end = whole;
    if rest.get(end) == Some(&0x2E) {
        let more = digits(&rest[end + 1..]);
        if whole == 0 && more == 0 {
            return None;
        }
        end += 1 + more;
    } else if whole == 0 {
        return None;
    }
    if matches!(rest.get(end), Some(0x65 | 0x45)) {
        let sign = usize::from(matches!(rest.get(end + 1), Some(0x2B | 0x2D)));
        let more = rest.get(end + 1 + sign..).map_or(0, digits);
        if more > 0 {
            end += 1 + sign + more;
        }
    }
    let written: String = rest[..end].iter().map(|unit| *unit as u8 as char).collect();
    let value: f64 = written
        .parse()
        .expect("digits, a point and an exponent are a number");
    let value = if negative { -value } else { value };
    value.is_finite().then_some(value + 0.0)
}
