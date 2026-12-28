//! ECMAScript Math.sumPrecise ( items ): the sum of doubles without a rounding but the last.

use crate::assumed::Assumed;
use crate::builtins::{Native, steps};
use crate::bytes::Bytes;
use crate::machine::native::{A, OWN};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::tag::STATE;
use crate::operate;
use crate::realm::Intrinsic::Math;
use crate::store::Name;
use renderer_heap::{Mem, Ref, Value};

pub const NATIVES: &[Native] = &[steps(Math, "sumPrecise", 1, 6, run)];

/// The words of the sum: a number in two's complement whose lowest bit is worth 2^-1074, wide enough for 2^64 of the largest
/// doubles.
const WORDS: u32 = 35;
const LOWEST: i32 = -1074;

/// What was there beside finite numbers.
const NOTHING: i32 = 0;
const FINITE: i32 = 1;
const INFINITE: i32 = 2;
const NEGATIVE_INFINITE: i32 = 3;
const NAN: i32 = 4;

fn run(s: &mut Step<'_, '_>) -> Next {
    const ITERATOR: usize = OWN;
    const NEXT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const SUM: usize = OWN + 3;
    const STATE_OF: usize = OWN + 4;
    const ERROR: usize = OWN + 5;
    let sum = |s: &Step<'_, '_>| {
        let bytes = s.at(SUM).as_handle::<STATE, Bytes>();
        bytes.expect("the words of the sum")
    };
    match s.stage() {
        0 => {
            if s.at(A) == Value::UNDEFINED || s.at(A) == Value::NULL {
                return s.type_error("Math.sumPrecise called on null or undefined");
            }
            let words = Bytes::of(s.mem, WORDS * 8, None);
            s.set(SUM, Value::handle::<STATE, _>(words));
            s.set(STATE_OF, Value::int(NOTHING));
            let given = [s.at(A), Value::FALSE, Value::TRUE];
            s.run(Machine::GetIterator, given, ITERATOR, 1)
        }
        1 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 2),
        2 => s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], NOW, 3),
        3 => {
            let v = s.at(NOW);
            let state = s.at(STATE_OF).as_int().expect("a state");
            if v == Value::HOLE {
                return Next::Return(Value::number(match state {
                    NOTHING => -0.0,
                    FINITE => rounded(s.mem, sum(s)),
                    INFINITE => f64::INFINITY,
                    NEGATIVE_INFINITE => f64::NEG_INFINITY,
                    _ => f64::NAN,
                }));
            }
            let v = need!(s.assume(v, Assumed::Looked));
            let Some(v) = v.as_number() else {
                let kind = operate::type_of(s.mem, v);
                let kind = s.show(kind);
                let text = format!("Type of 'Iterator value' must be 'number', found '{kind}'");
                let error = s.interpreter.type_error(s.mem, &text);
                s.set(ERROR, error);
                return s.run(
                    Machine::CloseIterator,
                    [s.at(ITERATOR), Value::TRUE],
                    NOW,
                    4,
                );
            };
            let state = match (state, v) {
                (NAN, _) => NAN,
                (_, v) if v.is_nan() => NAN,
                (NEGATIVE_INFINITE, f64::INFINITY) | (INFINITE, f64::NEG_INFINITY) => NAN,
                (_, f64::INFINITY) => INFINITE,
                (_, f64::NEG_INFINITY) => NEGATIVE_INFINITE,
                (NOTHING, v) if v == 0.0 && v.is_sign_negative() => NOTHING,
                (NOTHING | FINITE, v) => {
                    let sum = sum(s);
                    add(s.mem, sum, v);
                    FINITE
                }
                (state, _) => state,
            };
            s.set(STATE_OF, Value::int(state));
            s.to(2)
        }
        _ => Next::Throw(s.at(ERROR)),
    }
}

fn word(mem: &Mem, sum: Ref<Bytes>, i: u32) -> u64 {
    Bytes::read(mem, sum, i * 8, 8)
}

fn add(mem: &mut Mem, sum: Ref<Bytes>, v: f64) {
    let bits = v.to_bits();
    let (exponent, fraction) = ((bits >> 52 & 0x7FF) as u32, bits & ((1 << 52) - 1));
    let (place, digits) = match exponent {
        0 => (0, fraction),
        _ => (exponent - 1, fraction | 1 << 52),
    };
    let shifted = u128::from(digits) << (place % 64);
    let parts = [shifted as u64, (shifted >> 64) as u64];
    let mut carry = false;
    for i in place / 64..WORDS {
        let part = parts.get((i - place / 64) as usize).copied().unwrap_or(0);
        if part == 0 && !carry && i > place / 64 {
            return;
        }
        let old = word(mem, sum, i);
        let (new, first, second);
        if v < 0.0 {
            let taken = old.overflowing_sub(part);
            first = taken.1;
            (new, second) = taken.0.overflowing_sub(u64::from(carry));
        } else {
            let added = old.overflowing_add(part);
            first = added.1;
            (new, second) = added.0.overflowing_add(u64::from(carry));
        }
        carry = first || second;
        Bytes::write(mem, sum, i * 8, 8, new);
    }
}

/// The double nearest to the sum, the even one of two that are as near.
fn rounded(mem: &Mem, sum: Ref<Bytes>) -> f64 {
    let mut words: Vec<u64> = (0..WORDS).map(|i| word(mem, sum, i)).collect();
    let negative = words[WORDS as usize - 1] >> 63 == 1;
    if negative {
        let mut carry = true;
        for word in &mut words {
            (*word, carry) = (!*word).overflowing_add(u64::from(carry));
        }
    }
    let bit = |i: i32| i >= 0 && words[i as usize / 64] >> (i % 64) & 1 == 1;
    let Some(top) = (0..WORDS as i32 * 64).rev().find(|i| bit(*i)) else {
        return 0.0;
    };
    // The lowest bit that a double of this size has: those below the first 53, and none below its smallest.
    let low = (top - 52).max(0);
    let digits = (low..=top)
        .rev()
        .fold(0_u64, |sum, i| sum << 1 | u64::from(bit(i)));
    let half = bit(low - 1);
    let more = (0..low - 1).any(bit);
    let digits = digits + u64::from(half && (more || digits & 1 == 1));
    let sum = scaled(digits, low);
    if negative { -sum } else { sum }
}

/// `digits` times 2^(`low` - 1074), which is a double or lies beyond all of them.
fn scaled(digits: u64, low: i32) -> f64 {
    debug_assert!(digits <= 1 << 53, "no more digits than a double has");
    let v = digits as f64;
    let exponent = low + LOWEST;
    if exponent > 971 {
        return f64::INFINITY;
    }
    // In two factors that are doubles both, so that neither product is rounded.
    if exponent < -1022 {
        v * f64::from_bits(1) * f64::from_bits(((exponent - LOWEST) as u64 + 1023) << 52)
    } else {
        v * f64::from_bits(((exponent + 1023) as u64) << 52)
    }
}
