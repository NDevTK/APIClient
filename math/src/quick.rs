//! The functions that pages call most, by tables of steps that leave a small rest, whose series is short. Each gives a result only
//! where what it may be off by leaves no doubt which double is nearest; that is nearly always.

use crate::real::{Two, ordered, power_of_two, product, sum};
use crate::steps::{
    HALVED, INVERSES, LN_2, LOGARITHMS, POWERS, SINES, STEP_OF_POWERS, STEP_OF_SINES,
};

/// The whole number next to v, as a double and as it is.
fn whole(v: f64) -> (f64, i32) {
    let n = (v + 0.5f64.copysign(v)) as i32;
    (f64::from(n), n)
}

/// The double nearest to every number that is off from `of` by less than `error`, if one is.
fn decided(of: Two, error: f64) -> Option<f64> {
    let nearest = of.0 + (of.1 + error);
    (nearest == of.0 + (of.1 - error)).then_some(nearest)
}

/// e^v for a `v` that is itself off by less than `error`.
fn power(v: Two, error: f64) -> Option<f64> {
    let (steps, n) = whole(v.0 * (32.0 * std::f64::consts::LOG2_E));
    let twos = n >> 5;
    // Behind these the result is no normal double.
    if !(-1021..1023).contains(&twos) {
        return None;
    }
    let near = v.0 - steps * STEP_OF_POWERS[0];
    let Two(r, below) = sum(near, -steps * STEP_OF_POWERS[1]);
    let below = below + v.1;
    let square = r * r;
    let above = 1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r / 5040.0));
    let tail = square * (0.5 + r * (1.0 / 6.0 + r * above));
    let Two(step, rest) = POWERS[(n & 31) as usize];
    let first = product(step, r);
    let both = ordered(step, first.0);
    let below =
        both.1 + (first.1 + step * (tail + below * (1.0 + r + square / 2.0)) + rest * (1.0 + r));
    let error = power_of_two(-61) + 2.0 * error;
    decided(Two(both.0, below), error).map(|v| v * power_of_two(twos))
}

pub fn exp(v: f64) -> Option<f64> {
    power(Two(v, 0.0), 0.0)
}

/// The logarithm of m * 2^e, and a number that it is off from it by less than.
fn logarithm(m: f64, e: i32) -> (Two, f64) {
    let step = (m.to_bits() >> 45) as usize & 127;
    let (m, e) = match step < HALVED {
        true => (m, e),
        false => (m / 2.0, e + 1),
    };
    let twos = f64::from(e);
    // m is between 1 / c and that and an eighth of a hundredth more or less.
    let Two(near, below) = product(m, INVERSES[step]);
    let r = near - 1.0;
    let table = LOGARITHMS[step];
    let known = sum(twos * LN_2[0], table.0);
    let square = product(r, r);
    let mut tail = 0.0;
    for n in (3..10).rev() {
        tail = 1.0 / f64::from(n) - tail * r;
    }
    let first = sum(known.0, r);
    let second = sum(first.0, -square.0 / 2.0);
    let below = below - r * below - square.1 / 2.0 + r * square.0 * tail;
    let below = below + (known.1 + table.1 + twos * LN_2[1]) + (first.1 + second.1);
    let log = ordered(second.0, below);
    (log, log.0.abs() * power_of_two(-64) + power_of_two(-1000))
}

pub fn log(m: f64, e: i32) -> Option<f64> {
    let (log, error) = logarithm(m, e);
    decided(log, error)
}

/// (m * 2^e)^exponent for a result that a double's exponent holds.
pub fn pow(m: f64, e: i32, exponent: f64) -> Option<f64> {
    let (log, error) = logarithm(m, e);
    if !(power_of_two(-500)..power_of_two(60)).contains(&exponent.abs()) {
        return None;
    }
    let Two(first, below) = product(log.0, exponent);
    if first.abs() > 750.0 {
        return None;
    }
    let power_of = ordered(first, below + log.1 * exponent);
    power(power_of, (error * exponent).abs() + power_of_two(-62))
}

/// The sine of `quarters` quarter turns and |v| < 2^15.
pub fn sine(v: f64, quarters: i32) -> Option<f64> {
    if v.abs() >= 32_768.0 {
        return None;
    }
    let (steps, n) = whole(v * (64.0 * std::f64::consts::FRAC_1_PI));
    let near = v - steps * STEP_OF_SINES[0];
    let Two(r, below) = sum(near, -steps * STEP_OF_SINES[1]);
    let Two(r, below) = ordered(r, below - steps * STEP_OF_SINES[2]);
    let n = n + 32 * quarters;
    let step = (n & 31) as usize;
    let (sine, cosine) = match n >> 5 & 1 {
        0 => (SINES[step], SINES[32 - step]),
        _ => (SINES[32 - step], -SINES[step]),
    };
    // Next to a multiple of a quarter turn the rest is all there is, and has to be right by itself.
    if sine.0 == 0.0 && r.abs() < power_of_two(-30) {
        return None;
    }
    let square = r * r;
    let first = product(cosine.0, r);
    let of_cosine = cosine.0 * r * square * (-1.0 / 6.0 + square * (1.0 / 120.0 - square / 5040.0));
    let of_sine = sine.0
        * square
        * (-0.5 + square * (1.0 / 24.0 + square * (-1.0 / 720.0 + square / 40320.0)));
    let both = sum(sine.0, first.0);
    let tail = of_sine + of_cosine + cosine.0 * below - sine.0 * r * below;
    let below = both.1 + (first.1 + tail + sine.1 + cosine.1 * r);
    let v = decided(ordered(both.0, below), both.0.abs() * power_of_two(-60))?;
    Some(if n >> 6 & 1 == 0 { v } else { -v })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::functions as of;
    use crate::real::{Real, Wide, split};
    use crate::tables;

    fn off(found: Wide, expected: Wide) -> f64 {
        (found - expected).lead().abs()
    }

    fn wide(v: Two) -> Wide {
        Wide::of(v.0) + Wide::of(v.1)
    }

    #[test]
    fn steps_are_what_192_bits_say() {
        let nearly = power_of_two(-104);
        for (n, step) in POWERS.into_iter().enumerate() {
            let (power, _) =
                of::power_of_e(Wide::constant(&tables::LN_2) * Wide::of(n as f64 / 32.0));
            let power = if n < 16 { power } else { power.scaled(1) };
            assert!(off(wide(step), power) < nearly, "2^({n}/32)");
        }
        for (n, step) in SINES.into_iter().enumerate() {
            // By the double of the angle, whose cosine is that of the other end of the table.
            let angle = Wide::constant(&tables::PI) * Wide::of(n as f64 / 64.0);
            let near = angle.lead();
            let rest = angle - Wide::of(near);
            let (sine, _) = of::sin::<Wide>(near);
            let (cosine, _) = of::cos::<Wide>(near);
            assert!(off(wide(step), sine + cosine * rest) < nearly, "sine {n}");
        }
        for (n, step) in LOGARITHMS.into_iter().enumerate() {
            let m = (1.0 + (n as f64 + 0.5) / 128.0) / if n < HALVED { 1.0 } else { 2.0 };
            assert!((INVERSES[n] * m - 1.0).abs() < 0.004, "the inverse {n}");
            let (log, _) = of::log::<Wide>(INVERSES[n]);
            assert!(off(wide(step), -log) < nearly, "the logarithm {n}");
        }
        let parts = |all: &[f64]| all.iter().fold(Wide::of(0.0), |sum, v| sum + Wide::of(*v));
        let ln_2 = Wide::constant(&tables::LN_2);
        assert!(off(parts(&LN_2), ln_2) < power_of_two(-90));
        assert!(off(parts(&STEP_OF_POWERS), ln_2.scaled(-5)) < power_of_two(-90));
        assert!(
            off(
                parts(&STEP_OF_SINES),
                Wide::constant(&tables::PI).scaled(-6)
            ) < power_of_two(-120)
        );
    }

    /// What may be off is, for each function and over its whole range, less than what `decided` is told; and few are left open.
    #[test]
    fn results_are_those_of_192_bits() {
        let (mut open, mut count) = (0, 0);
        let mut check = |name: &str, found: Option<f64>, expected: (Wide, i32)| {
            count += 1;
            match found {
                None => open += 1,
                _ => assert_eq!(found, expected.0.rounded(expected.1), "{name}"),
            }
        };
        let mut v = 0.371_f64;
        for i in 0..30_000 {
            v = (v * 997.0 + 0.123_456_789).fract();
            let far = (v + 0.5) * power_of_two(i % 40 - 20);
            check(
                &format!("exp {v}"),
                exp(v * 1400.0 - 700.0),
                of::exp(v * 1400.0 - 700.0),
            );
            check(&format!("exp {far}"), exp(-far / 2e3), of::exp(-far / 2e3));
            let (m, e) = split(far);
            check(&format!("log {far}"), log(m, e), of::log(far));
            check(
                &format!("log {v} + 0.5"),
                log(split(v + 0.5).0, split(v + 0.5).1),
                of::log(v + 0.5),
            );
            let angle = far / 4e2 * v;
            check(&format!("sin {angle}"), sine(angle, 0), of::sin(angle));
            check(&format!("cos {angle}"), sine(angle, 1), of::cos(angle));
            let exponent = 600.0 * v / of::log::<Two>(far).0.lead();
            let (log, _) = of::log::<Wide>(far);
            let power = of::power_of_e(log * Wide::of(exponent));
            check(&format!("{far}^{exponent}"), pow(m, e, exponent), power);
        }
        assert!(open < count / 10, "{open} of {count} are left open");
    }
}
