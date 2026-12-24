//! The functions over a `Real`, for the arguments whose results no rule of their own gives. Each says a number and the power of two
//! that it is to be multiplied by.

use crate::real::{Constant, Real, Terms, power_of_two, split};
use crate::tables::{
    HALF_PI, INVERSE_FACTORIALS, INVERSES, LN_2, ONE_OVER_LN_2, ONE_OVER_LN_10, PI, TWO_OVER_PI,
};
use std::f64::consts::{FRAC_PI_4, SQRT_2};

/// The sum of a power series in x, whose coefficients are `count` of the table, every `step`th from `first` on.
fn series<R: Real>(x: R, table: &[Constant], first: usize, step: usize, count: usize) -> R {
    let of = Terms {
        table,
        first,
        step,
        count,
    };
    R::sum(x, of)
}

/// How many terms a series needs in two doubles, and in 192 bits.
fn terms<R: Real>(two: usize, wide: usize) -> usize {
    if R::IS_WIDE { wide } else { two }
}

/// The whole number next to `v`.
fn whole(v: f64) -> i32 {
    (v + 0.5f64.copysign(v)) as i32
}

/// e^v for |v| < 800.
pub fn power_of_e<R: Real>(v: R) -> (R, i32) {
    const HALVED: i32 = 5;
    let twos = whole(v.lead() * std::f64::consts::LOG2_E);
    let rest = v - R::constant(&LN_2) * R::of(f64::from(twos));
    let small = rest.scaled(-HALVED);
    let mut power = series(small, &INVERSE_FACTORIALS, 0, 1, terms::<R>(13, 21));
    for _ in 0..HALVED {
        power = power * power;
    }
    (power, twos)
}

/// The logarithm of 1 + v for |v| <= 2^-6.
fn log_near_one<R: Real>(v: R) -> R {
    let s = v / (R::of(2.0) + v);
    (s * series(s * s, &INVERSES, 1, 2, terms::<R>(8, 15))).scaled(1)
}

const NEAR: f64 = power_of_two(-6);

/// The logarithm of m * 2^e, where a double holds m.
fn log_of<R: Real>(m: R, e: i32) -> R {
    let (lead, mut by) = split(m.lead());
    let mut near = lead;
    if lead > SQRT_2 {
        (near, by) = (lead / 2.0, by + 1);
    }
    let (m, e) = (m.scaled(-by), e + by);
    let above = m - R::of(1.0);
    if e == 0 && above.lead().abs() < NEAR {
        return log_near_one(above);
    }
    // A double next to it, and the rest by what e to that power leaves.
    let s = (near - 1.0) / (near + 1.0);
    let sum = (0..14)
        .rev()
        .fold(0.0, |sum, k| sum * (s * s) + 1.0 / f64::from(2 * k + 1));
    let close = 2.0 * s * sum;
    let (inverse, twos) = power_of_e(R::of(-close));
    let rest = m * inverse.scaled(twos) - R::of(1.0);
    let rest = rest * series(-rest, &INVERSES, 1, 1, terms::<R>(3, 5));
    R::of(f64::from(e)) * R::constant(&LN_2) + (R::of(close) + rest)
}

/// The logarithm of 1 + v.
fn log_above<R: Real>(v: R) -> R {
    match v.lead().abs() < NEAR {
        true => log_near_one(v),
        false => log_of(R::of(1.0) + v, 0),
    }
}

pub fn exp<R: Real>(v: f64) -> (R, i32) {
    power_of_e(R::of(v))
}

/// The greatest argument for which the hyperbolic functions and e^v - 1 are taken from their own series.
const OWN_SERIES: f64 = 0.35;

pub fn expm1<R: Real>(v: f64) -> (R, i32) {
    let x = R::of(v);
    if v.abs() <= OWN_SERIES {
        let sum = series(x, &INVERSE_FACTORIALS, 1, 1, terms::<R>(22, 36));
        return (x * sum, 0);
    }
    let (power, twos) = power_of_e(x);
    match twos {
        200.. => (power, twos),
        _ => (power - R::of(1.0).scaled(-twos), twos),
    }
}

pub fn log<R: Real>(v: f64) -> (R, i32) {
    let (m, e) = split(v);
    (log_of(R::of(m), e), 0)
}

pub fn log2<R: Real>(v: f64) -> (R, i32) {
    (log::<R>(v).0 * R::constant(&ONE_OVER_LN_2), 0)
}

pub fn log10<R: Real>(v: f64) -> (R, i32) {
    (log::<R>(v).0 * R::constant(&ONE_OVER_LN_10), 0)
}

pub fn log1p<R: Real>(v: f64) -> (R, i32) {
    (log_above(R::of(v)), 0)
}

pub fn cbrt<R: Real>(v: f64) -> (R, i32) {
    let (m, e) = split(v);
    let (of, thirds) = (m * power_of_two(e.rem_euclid(3)), e.div_euclid(3));
    // Newton's iteration, first in doubles.
    let mut near = (of.abs() + 6.0) / 7.0;
    for _ in 0..7 {
        near = (2.0 * near + of.abs() / (near * near)) / 3.0;
    }
    let of = R::of(of);
    let mut near = R::of(near.copysign(m));
    for _ in 0..terms::<R>(1, 2) {
        let square = near * near;
        near = near - (square * near - of) / (square * R::of(3.0));
    }
    (near, thirds)
}

pub fn hypot<R: Real>(long: f64, short: f64) -> (R, i32) {
    let ((long, by), (short, of)) = (split(long), split(short));
    let (long, short) = (R::of(long), R::of(short).scaled(of - by));
    ((long * long + short * short).root(), by)
}

/// The quarter turns next to v, counted from 0 to 3, and the rest of it.
fn quarters<R: Real>(v: f64) -> (u32, R) {
    if v.abs() <= FRAC_PI_4 {
        return (0, R::of(v));
    }
    // Payne and Hanek: v is a whole number of 53 bits times a power of two, and of 2 / pi only those bits count whose product
    // with it is no multiple of four.
    let (m, e) = split(v);
    let whole = m.to_bits() & ((1 << 52) - 1) | 1 << 52;
    let from = e - 52 - 2;
    let word = |i: i32| -> u64 {
        let at = |i: i32| usize::try_from(i).map_or(0, |i| TWO_OVER_PI[i]);
        let (i, by) = (i + from.div_euclid(64), from.rem_euclid(64));
        match by {
            0 => at(i),
            _ => at(i) << by | at(i + 1) >> (64 - by),
        }
    };
    let (mut turns, mut carry) = ([0u64; 6], 0);
    for (i, to) in turns.iter_mut().enumerate() {
        (*to, carry) = whole.carrying_mul(word(5 - i as i32), carry);
    }
    let mut count = (turns[5] >> 62) as u32;
    for i in (0..6).rev() {
        let below = if i > 0 { turns[i - 1] } else { 0 };
        turns[i] = turns[i] << 2 | below >> 62;
    }
    let is_over = turns[5] >> 63 == 1;
    if is_over {
        count += 1;
        let mut carry = true;
        for word in &mut turns {
            (*word, carry) = (!*word).carrying_add(0, carry);
        }
    }
    let empty = turns.iter().rev().take_while(|word| **word == 0).count();
    assert!(empty < 3, "no double is so near to a multiple of pi / 2");
    let top = 5 - empty;
    let by = turns[top].leading_zeros();
    let bits = |i: usize| match by {
        0 => turns[i],
        _ => turns[i] << by | turns[i - 1] >> (64 - by),
    };
    let exponent = -(64 * empty as i32) - by as i32;
    let rest = R::of_bits(is_over, exponent, [bits(top - 2), bits(top - 1), bits(top)]);
    let rest = rest * R::constant(&HALF_PI);
    match v < 0.0 {
        true => ((4 - count % 4) % 4, -rest),
        false => (count % 4, rest),
    }
}

/// The sine and the cosine of |v| <= pi / 4.
fn sine_near<R: Real>(v: R) -> R {
    v * series(-(v * v), &INVERSE_FACTORIALS, 1, 2, terms::<R>(14, 22))
}

fn cosine_near<R: Real>(v: R) -> R {
    series(-(v * v), &INVERSE_FACTORIALS, 0, 2, terms::<R>(14, 23))
}

fn sine_after<R: Real>(quarters: u32, rest: R) -> R {
    match quarters % 4 {
        0 => sine_near(rest),
        1 => cosine_near(rest),
        2 => -sine_near(rest),
        _ => -cosine_near(rest),
    }
}

pub fn sin<R: Real>(v: f64) -> (R, i32) {
    let (count, rest) = quarters(v);
    (sine_after(count, rest), 0)
}

pub fn cos<R: Real>(v: f64) -> (R, i32) {
    let (count, rest) = quarters(v);
    (sine_after(count + 1, rest), 0)
}

pub fn tan<R: Real>(v: f64) -> (R, i32) {
    let (count, rest) = quarters::<R>(v);
    let (sine, cosine) = (sine_near(rest), cosine_near(rest));
    match count % 2 {
        0 => (sine / cosine, 0),
        _ => (-cosine / sine, 0),
    }
}

/// The angle whose tangent is y / x, for y, x >= 0 and not both zero.
fn angle<R: Real>(y: R, x: R) -> R {
    if y.lead() > x.lead() {
        return R::constant(&HALF_PI) - angle_below(x, y);
    }
    angle_below(y, x)
}

/// The same for y <= x.
fn angle_below<R: Real>(y: R, x: R) -> R {
    // A double next to it, from pi / 4 or from zero, and the rest by the tangent of the difference.
    let ratio = y.lead() / x.lead();
    let is_steep = ratio > 0.4;
    let t = if is_steep {
        (ratio - 1.0) / (ratio + 1.0)
    } else {
        ratio
    };
    let sum = (0..24)
        .rev()
        .fold(0.0, |sum, k| 1.0 / f64::from(2 * k + 1) - sum * (t * t));
    let near = R::of(t * sum + if is_steep { FRAC_PI_4 } else { 0.0 });
    let (sine, cosine) = (sine_near(near), cosine_near(near));
    let rest = (y * cosine - x * sine) / (x * cosine + y * sine);
    near + rest * series(-(rest * rest), &INVERSES, 1, 2, 2)
}

pub fn atan2<R: Real>(y: f64, x: f64) -> (R, i32) {
    /// How far apart the exponents are where the angle is its tangent but for a few terms.
    const APART: i32 = 30;
    let ((y, of), (m, by)) = (split(y), split(x));
    let (y, m, by) = (R::of(y), R::of(m.abs()), of - by);
    if x > 0.0 && by < -APART {
        let t = y / m;
        let square = (t * t).scaled((2 * by).max(-400));
        return (t * series(-square, &INVERSES, 1, 2, 4), by);
    }
    // Farther apart, the result is the double next to 0, pi / 2 or pi.
    let v = angle(y.scaled(by.clamp(-200, 200)), m);
    match x > 0.0 {
        true => (v, 0),
        false => (R::constant(&PI) - v, 0),
    }
}

/// The side of the triangle whose others are 1 and v.
fn other_side<R: Real>(v: f64) -> R {
    ((R::of(1.0) - R::of(v)) * (R::of(1.0) + R::of(v))).root()
}

pub fn asin<R: Real>(v: f64) -> (R, i32) {
    let angle = angle(R::of(v.abs()), other_side(v));
    (if v < 0.0 { -angle } else { angle }, 0)
}

pub fn acos<R: Real>(v: f64) -> (R, i32) {
    let angle = angle(other_side(v), R::of(v.abs()));
    match v < 0.0 {
        true => (R::constant(&PI) - angle, 0),
        false => (angle, 0),
    }
}

/// e^v and e^-v for v >= 0, over one power of two.
fn both_powers<R: Real>(v: f64) -> (R, R, i32) {
    let (power, twos) = power_of_e(R::of(v));
    let inverse = R::of(1.0) / power;
    (power, inverse.scaled((-2 * twos).max(-400)), twos)
}

fn own_sinh<R: Real>(v: f64) -> R {
    let x = R::of(v);
    x * series(x * x, &INVERSE_FACTORIALS, 1, 2, terms::<R>(11, 18))
}

pub fn sinh<R: Real>(v: f64) -> (R, i32) {
    if v <= OWN_SERIES {
        return (own_sinh(v), 0);
    }
    let (power, inverse, twos) = both_powers::<R>(v);
    (power - inverse, twos - 1)
}

pub fn cosh<R: Real>(v: f64) -> (R, i32) {
    let (power, inverse, twos) = both_powers::<R>(v);
    (power + inverse, twos - 1)
}

pub fn tanh<R: Real>(v: f64) -> (R, i32) {
    let (power, inverse, twos) = both_powers::<R>(v);
    match v <= OWN_SERIES {
        true => (own_sinh::<R>(v) / (power + inverse).scaled(twos - 1), 0),
        false => ((power - inverse) / (power + inverse), 0),
    }
}
