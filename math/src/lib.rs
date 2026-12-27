//! ECMAScript §21.3.2 Function Properties of the Math Object: those whose results are approximations. Each gives the double nearest
//! to the true value, a tie to the even one, as Chromium 159 does, and so the same one on every system.
//!
//! `quick` has the functions that are called most, for nearly all their arguments. Behind it a function is written once over a
//! `Real`: it runs in two doubles, and once more in 192 bits where they leave open which double is nearest.

mod functions;
mod quick;
mod real;
mod steps;
mod tables;

use functions as of;
pub use real::power_of_two;
use real::{Real, Two, Wide, split};
use std::f64::consts::{FRAC_PI_2, LN_2, PI};

const DECIDES: &str = "a wide number says which double is nearest";

/// What `$name` gives in either kind: a number and a power of two that it is to be multiplied by.
macro_rules! nearest {
    ($name:ident($($given:expr),*)) => {{
        let (v, by) = of::$name::<Two>($($given),*);
        v.rounded(by).unwrap_or_else(|| {
            let (v, by) = of::$name::<Wide>($($given),*);
            v.rounded(by).expect(DECIDES)
        })
    }};
}

/// Below this x is the double nearest to every function here that begins as x + c x^3.
const SMALL: f64 = power_of_two(-28);
/// The same for those that begin as x + c x^2.
const TINY: f64 = power_of_two(-56);

/// ECMAScript §6.1.6.1.3 Number::exponentiate ( base, exponent ).
pub fn pow(base: f64, exponent: f64) -> f64 {
    if exponent == 0.0 {
        return 1.0;
    }
    if base.is_nan() || exponent.is_nan() || base.abs() == 1.0 && exponent.is_infinite() {
        return f64::NAN;
    }
    let is_whole = exponent.abs() >= power_of_two(53) || exponent as i64 as f64 == exponent;
    let is_odd = exponent.abs() < power_of_two(53) && is_whole && exponent as i64 & 1 == 1;
    let is_negative = is_odd && base.is_sign_negative();
    let signed = |v: f64| if is_negative { -v } else { v };
    let size = base.abs();
    if size == 0.0 || size.is_infinite() || exponent.is_infinite() {
        let grows = (size > 1.0) == (exponent > 0.0);
        return signed(if grows { f64::INFINITY } else { 0.0 });
    }
    if base < 0.0 && !is_whole {
        return f64::NAN;
    }
    if size == 1.0 {
        return signed(1.0);
    }
    // What one operation gives is the nearest double too.
    match exponent {
        1.0 => return base,
        2.0 => return base * base,
        -1.0 => return 1.0 / base,
        0.5 => return base.sqrt(),
        _ => {}
    }
    let (m, e) = split(size);
    if let Some(power) = quick::pow(m, e, exponent) {
        return signed(power);
    }
    let (log, _) = of::log::<Two>(size);
    signed(match log.lead() * exponent {
        710.0.. => f64::INFINITY,
        ..=-746.0 => 0.0,
        _ => {
            let (power, by) = of::power_of_e(log * Two::of(exponent));
            power.rounded(by).unwrap_or_else(|| {
                let (log, _) = of::log::<Wide>(size);
                let (power, by) = of::power_of_e(log * Wide::of(exponent));
                power.rounded(by).expect(DECIDES)
            })
        }
    })
}

pub fn exp(v: f64) -> f64 {
    match v {
        _ if v.is_nan() => v,
        710.0.. => f64::INFINITY,
        ..=-746.0 => 0.0,
        _ if v.abs() < TINY => 1.0,
        _ => quick::exp(v).unwrap_or_else(|| nearest!(exp(v))),
    }
}

/// e^v - 1.
pub fn expm1(v: f64) -> f64 {
    match v {
        _ if v.is_nan() || v.abs() < TINY => v,
        710.0.. => f64::INFINITY,
        ..=-60.0 => -1.0,
        _ => nearest!(expm1(v)),
    }
}

/// What the logarithms give where they have no number to give.
fn without_logarithm(v: f64) -> Option<f64> {
    match v {
        0.0 => Some(f64::NEG_INFINITY),
        _ if v.is_nan() || v < 0.0 => Some(f64::NAN),
        f64::INFINITY => Some(v),
        _ => None,
    }
}

pub fn log(v: f64) -> f64 {
    without_logarithm(v).unwrap_or_else(|| {
        let (m, e) = split(v);
        quick::log(m, e).unwrap_or_else(|| nearest!(log(v)))
    })
}

pub fn log2(v: f64) -> f64 {
    without_logarithm(v).unwrap_or_else(|| nearest!(log2(v)))
}

pub fn log10(v: f64) -> f64 {
    without_logarithm(v).unwrap_or_else(|| nearest!(log10(v)))
}

/// The logarithm of 1 + v.
pub fn log1p(v: f64) -> f64 {
    if v.abs() < TINY {
        return v;
    }
    match v {
        -1.0 => f64::NEG_INFINITY,
        _ if v.is_nan() || v < -1.0 => f64::NAN,
        f64::INFINITY => v,
        _ => nearest!(log1p(v)),
    }
}

pub fn cbrt(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    nearest!(cbrt(v))
}

/// The root of a^2 + b^2.
pub fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    if a.is_infinite() || b.is_infinite() {
        return f64::INFINITY;
    }
    if a == 0.0 || b == 0.0 || a.is_nan() || b.is_nan() {
        return a + b;
    }
    let (long, short) = if a < b { (b, a) } else { (a, b) };
    if split(long).1 - split(short).1 > 60 {
        return long;
    }
    nearest!(hypot(long, short))
}

pub fn sin(v: f64) -> f64 {
    match v {
        _ if v.abs() < SMALL => v,
        _ if !v.is_finite() => f64::NAN,
        _ => quick::sine(v, 0).unwrap_or_else(|| nearest!(sin(v))),
    }
}

pub fn cos(v: f64) -> f64 {
    match v {
        _ if v.abs() < SMALL => 1.0,
        _ if !v.is_finite() => f64::NAN,
        _ => quick::sine(v, 1).unwrap_or_else(|| nearest!(cos(v))),
    }
}

pub fn tan(v: f64) -> f64 {
    match v {
        _ if v.abs() < SMALL => v,
        _ if !v.is_finite() => f64::NAN,
        _ => nearest!(tan(v)),
    }
}

pub fn asin(v: f64) -> f64 {
    match v.abs() {
        size if size < SMALL => v,
        1.0 => FRAC_PI_2.copysign(v),
        size if size < 1.0 => nearest!(asin(v)),
        _ => f64::NAN,
    }
}

pub fn acos(v: f64) -> f64 {
    match v {
        1.0 => 0.0,
        -1.0 => PI,
        _ if v.abs() < TINY => FRAC_PI_2,
        _ if v.abs() < 1.0 => nearest!(acos(v)),
        _ => f64::NAN,
    }
}

pub fn atan(v: f64) -> f64 {
    // Chromium's is v itself up to here, which from 2^-27 on is not always the nearest.
    if v.abs() < power_of_two(-26) {
        return v;
    }
    atan2(v, 1.0)
}

/// The angle from the direction of x to the point ( x, y ).
pub fn atan2(y: f64, x: f64) -> f64 {
    if y.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    let is_left = x.is_sign_negative();
    if y.is_infinite() && x.is_infinite() {
        let eighths = if is_left { 3.0 } else { 1.0 };
        // The nearest double to three quarters of pi is this one; the product is it too.
        return (eighths * std::f64::consts::FRAC_PI_4).copysign(y);
    }
    if y == 0.0 || x.is_infinite() {
        return if is_left { PI } else { 0.0 }.copysign(y);
    }
    if x == 0.0 || y.is_infinite() {
        return FRAC_PI_2.copysign(y);
    }
    let angle = nearest!(atan2(y.abs(), x));
    // One too small for a double has no sign in Chromium.
    if angle == 0.0 {
        angle
    } else {
        angle.copysign(y)
    }
}

pub fn sinh(v: f64) -> f64 {
    match v.abs() {
        size if size < SMALL || v.is_nan() => v,
        711.0.. => f64::INFINITY.copysign(v),
        size => nearest!(sinh(size)).copysign(v),
    }
}

pub fn cosh(v: f64) -> f64 {
    match v.abs() {
        _ if v.is_nan() => v,
        size if size < SMALL => 1.0,
        711.0.. => f64::INFINITY,
        size => nearest!(cosh(size)),
    }
}

pub fn tanh(v: f64) -> f64 {
    match v.abs() {
        size if size < SMALL || v.is_nan() => v,
        20.0.. => 1f64.copysign(v),
        size => nearest!(tanh(size)).copysign(v),
    }
}

/// These three are V8's own, fdlibm's formulas in doubles over the logarithms above, and so may be off by a few of the last bits.
pub fn asinh(v: f64) -> f64 {
    let size = v.abs();
    let of = match size {
        _ if size < SMALL || !v.is_finite() => return v,
        _ if size > power_of_two(28) => log(size) + LN_2,
        _ if size > 2.0 => log(2.0 * size + 1.0 / ((v * v + 1.0).sqrt() + size)),
        _ => {
            let square = v * v;
            log1p(size + square / (1.0 + (1.0 + square).sqrt()))
        }
    };
    of.copysign(v)
}

pub fn acosh(v: f64) -> f64 {
    match v {
        1.0 => 0.0,
        f64::INFINITY => v,
        _ if v >= power_of_two(28) => log(v) + LN_2,
        _ if v > 2.0 => log(2.0 * v - 1.0 / (v + (v * v - 1.0).sqrt())),
        _ if v > 1.0 => {
            let above = v - 1.0;
            log1p(above + (2.0 * above + above * above).sqrt())
        }
        _ => f64::NAN,
    }
}

pub fn atanh(v: f64) -> f64 {
    let size = v.abs();
    let twice = size + size;
    let of = match size {
        _ if size < SMALL => return v,
        1.0 => f64::INFINITY,
        _ if size < 0.5 => 0.5 * log1p(twice + twice * size / (1.0 - size)),
        _ if size < 1.0 => 0.5 * log1p(twice / (1.0 - size)),
        _ => return f64::NAN,
    };
    of.copysign(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both kinds say the same where the quick one says anything, which it nearly always does.
    #[test]
    fn two_doubles_are_as_right_as_192_bits() {
        let mut undecided = 0;
        let mut check = |name: &str, two: (Two, i32), wide: (Wide, i32)| {
            let wide = wide.0.rounded(wide.1);
            match two.0.rounded(two.1) {
                None => undecided += 1,
                two => assert_eq!(two, wide, "{name}"),
            }
        };
        macro_rules! both {
            ($($name:ident($($given:expr),*);)*) => {$(
                let name = format!("{}{:?}", stringify!($name), ($($given,)*));
                check(&name, of::$name($($given),*), of::$name($($given),*));
            )*};
        }
        let mut v = 0.437_521_f64;
        for i in 0..2000 {
            v = (v * 997.0 + 0.123_456_789).fract();
            let far = (v + 1.0) * power_of_two(i % 1000);
            let near = (v + 1.0) * power_of_two(-1 - i % 25);
            both! {
                exp(v * 1400.0 - 700.0); expm1(v * 60.0 - 30.0); expm1(near / 3.0);
                log(far); log2(far); log10(far); log1p(near / 2.0); log1p(-v);
                cbrt(far); hypot(v + 1.0, near);
                sin(far); cos(far); tan(far); sin(near / 2.0); tan(near / 2.0);
                asin(v); acos(v); asin(near / 2.0); acos(-v); atan2(v, near); atan2(near, -v);
                sinh(v * 700.0); sinh(near / 3.0); cosh(v * 700.0); tanh(v * 20.0); tanh(near / 3.0);
            }
        }
        assert!(undecided < 3, "{undecided} took both");
    }
}
