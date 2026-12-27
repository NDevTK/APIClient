//! Web Audio API §1.13 The BiquadFilterNode Interface: blink's biquad.cc and biquad_filter_handler.cc.

use crate::bus::QUANTUM;
use crate::state::State;
use math::{atan2, cos, exp, hypot, log, pow, sin};
use std::f64::consts::{LN_10, PI};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Lowpass,
    Highpass,
    Bandpass,
    Lowshelf,
    Highshelf,
    Peaking,
    Notch,
    Allpass,
}

/// The coefficients of the filter, where that of the output is one: b0, b1, b2, a1, a2.
pub type Weights = [f64; 5];

/// What its parameters say at one moment.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Setting {
    pub frequency: f32,
    pub detune: f32,
    pub q: f32,
    pub gain: f32,
}

/// For how many seconds it may go on behind its input, and below what its output is none.
const LONGEST: f64 = 30.0;
const LEAST: f64 = 1.0 / 32768.0;

/// The filter of one channel: its last two inputs and its last two outputs.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    past: [f64; 4],
}

/// `pow10` of biquad.cc, which goes by single floats.
fn power_of_ten(v: f64) -> f64 {
    f64::from(exp(f64::from((v * LN_10) as f32)) as f32)
}

/// A number with an imaginary part.
pub type Complex = [f64; 2];

pub fn times([a, b]: Complex, [c, d]: Complex) -> Complex {
    [a * c - b * d, a * d + b * c]
}

/// `__divdc3`, by which a compiler divides these.
pub fn over([a, b]: Complex, [mut c, mut d]: Complex) -> Complex {
    let most = c.abs().max(d.abs());
    let mut scale = 1.0;
    if most.is_finite() && most >= f64::MIN_POSITIVE {
        let exponent = (most.to_bits() >> 52) as i32 - 1023;
        scale = math::power_of_two(-exponent);
        (c, d) = (c * scale, d * scale);
    }
    let whole = c * c + d * d;
    let ends = [(a * c + b * d) / whole, (b * c - a * d) / whole];
    ends.map(|end| end * scale)
}

fn by([re, im]: Complex, v: f64) -> Complex {
    [re * v, im * v]
}

fn plus(v: f64, [re, im]: Complex) -> Complex {
    [v + re, im]
}

impl Setting {
    /// `NormalizeFrequency`: of half the sample rate.
    fn place(&self, rate: f32) -> f64 {
        let place = f64::from(self.frequency) / (0.5 * f64::from(rate));
        match self.detune == 0.0 {
            true => place,
            false => place * f64::from(pow(2.0, f64::from(self.detune / 1200.0)) as f32),
        }
    }

    pub fn weights(&self, kind: Kind, rate: f32) -> Weights {
        weights(
            kind,
            self.place(rate),
            f64::from(self.q),
            f64::from(self.gain),
        )
    }
}

fn weights(kind: Kind, place: f64, q: f64, gain: f64) -> Weights {
    let only = |v: f64| [v, 0.0, 0.0, 0.0, 0.0];
    let whole = |[b0, b1, b2, a0, a1, a2]: [f64; 6]| {
        let one = 1.0 / a0;
        [b0 * one, b1 * one, b2 * one, a1 * one, a2 * one]
    };
    let place = place.clamp(0.0, 1.0);
    let is_within = place > 0.0 && place < 1.0;
    let angle = PI * place;
    match kind {
        Kind::Lowpass | Kind::Highpass => {
            let is_low = kind == Kind::Lowpass;
            if !is_within {
                // One lets all through at the end of its side, and nothing at the other.
                return only(if is_low == (place == 1.0) { 1.0 } else { 0.0 });
            }
            let alpha = sin(angle) / (2.0 * power_of_ten(q / 20.0));
            let cos = cos(angle);
            let (beta, middle) = match is_low {
                true => ((1.0 - cos) / 2.0, 2.0),
                false => ((1.0 + cos) / 2.0, -2.0),
            };
            whole([
                beta,
                middle * beta,
                beta,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ])
        }
        Kind::Lowshelf | Kind::Highshelf => {
            let is_low = kind == Kind::Lowshelf;
            let a = power_of_ten(gain / 40.0);
            if !is_within {
                return only(if is_low == (place == 1.0) { a * a } else { 1.0 });
            }
            // For a slope of one.
            let alpha = 0.5 * sin(angle) * 2f64.sqrt();
            let k = cos(angle);
            let k2 = 2.0 * a.sqrt() * alpha;
            let (more, less) = (a + 1.0, a - 1.0);
            whole(match is_low {
                true => [
                    a * (more - less * k + k2),
                    2.0 * a * (less - more * k),
                    a * (more - less * k - k2),
                    more + less * k + k2,
                    -2.0 * (less + more * k),
                    more + less * k - k2,
                ],
                false => [
                    a * (more + less * k + k2),
                    -2.0 * a * (less + more * k),
                    a * (more + less * k - k2),
                    more - less * k + k2,
                    2.0 * (less - more * k),
                    more - less * k - k2,
                ],
            })
        }
        _ => {
            let q = q.max(0.0);
            let a = match kind {
                Kind::Peaking => power_of_ten(gain / 40.0),
                _ => 1.0,
            };
            if !is_within {
                return only(if kind == Kind::Bandpass { 0.0 } else { 1.0 });
            }
            if q == 0.0 {
                return only(match kind {
                    Kind::Peaking => a * a,
                    Kind::Allpass => -1.0,
                    Kind::Notch => 0.0,
                    _ => 1.0,
                });
            }
            let alpha = sin(angle) / (2.0 * q);
            let k = cos(angle);
            let [b0, b1, b2] = match kind {
                Kind::Peaking => [1.0 + alpha * a, -2.0 * k, 1.0 - alpha * a],
                Kind::Allpass => [1.0 - alpha, -2.0 * k, 1.0 + alpha],
                Kind::Notch => [1.0, -2.0 * k, 1.0],
                _ => [alpha, 0.0, -alpha],
            };
            let around = alpha / a;
            whole([b0, b1, b2, 1.0 + around, -2.0 * k, 1.0 - around])
        }
    }
}

/// `GetFrequencyResponse` at one frequency: how loud it leaves, and how far its phase is moved.
pub fn response([b0, b1, b2, a1, a2]: Weights, frequency: f32, rate: f32) -> [f32; 2] {
    let place = (f64::from(frequency) / (0.5 * f64::from(rate))) as f32;
    if place < 0.0 || place > 1.0 {
        return [f32::NAN; 2];
    }
    let angle = -PI * f64::from(place);
    let z = [cos(angle), sin(angle)];
    let above = plus(b0, times(plus(b1, by(z, b2)), z));
    let below = plus(1.0, times(plus(a1, by(z, a2)), z));
    let [re, im] = over(above, below);
    [hypot(re, im) as f32, atan2(im, re) as f32]
}

/// `RepeatedRootResponse`.
fn repeated(n: f64, [c1, c2]: [f64; 2], r: f64, least: f64) -> f64 {
    (n - 2.0) * log(r.abs()) + log((c1 * (n + 1.0) * r * r + c2).abs()) - least
}

/// `RootFinder`, by the Illinois method.
fn root(ends: [f64; 2], values: [f64; 2], value_at: impl Fn(f64) -> f64) -> f64 {
    let ([mut low, mut high], [mut below, mut above]) = (ends, values);
    let mut root = 0.0;
    let mut was_low = false;
    for _ in 0..10 {
        root = (below * high - above * low) / (below - above);
        if (high - low).abs() < 0.5 * (high + low).abs() {
            break;
        }
        let value = value_at(root);
        if value * above > 0.0 {
            (high, above, was_low) = (root, value, false);
        } else if below * value > 0.0 {
            (low, below) = (root, value);
            if was_low {
                above /= 2.0;
            }
            was_low = true;
        } else {
            break;
        }
    }
    root
}

/// `TailFrame`: for how many frames it goes on behind its input.
fn tail_frames(weights: Weights, most: f64) -> f64 {
    let [b0, b1, b2, a1, a2] = weights;
    if !weights.iter().all(|v| v.is_finite()) {
        return 0.0;
    }
    let part = a1 * a1 - 4.0 * a2;
    if part > 0.0 {
        let ends = [(-a1 + part.sqrt()) / 2.0, (-a1 - part.sqrt()) / 2.0];
        let r1 = match ends[0].abs() >= ends[1].abs() {
            true => ends[0],
            false => ends[1],
        };
        let r2 = a2 / r1;
        let of = |r: f64| (b0 * r * r + b1 * r + b2) / (r2 - r1);
        let frames = 1.0 + log(LEAST / (of(r1).abs() + of(r2).abs())) / log(r1.abs());
        // `ClampTo` goes by the kind of its limit, a whole number.
        return f64::from((frames as i32).max(0));
    }
    if part < 0.0 {
        let (x, y) = (-a1 / 2.0, (-part).sqrt() / 2.0);
        let r = hypot(x, y);
        if r == 1.0 {
            return most;
        }
        let [c1, c2] = [[x, y], [x, -y]].map(|end| {
            let square = times(by(end, b0), end);
            let sum = [square[0] + end[0] * b1 + b2, square[1] + end[1] * b1];
            let [re, im] = over(sum, [0.0, -y - y]);
            hypot(re, im)
        });
        return match c1 == 0.0 && c2 == 0.0 {
            true => 0.0,
            false => 1.0 + log(LEAST / (c1 + c2)) / log(r),
        };
    }
    let r = -a1 / 2.0;
    if r == 0.0 {
        return 2.0;
    }
    if r.abs() >= 1.0 {
        return f64::INFINITY;
    }
    let c = [(b0 * r * r + b1 * r + b2) / (r * r), b1 * r + 2.0 * b2];
    if c == [0.0; 2] {
        return 0.0;
    }
    let of = log(r.abs());
    let low = (-(1.0 + of) / of).clamp(1.0, most - 1.0);
    let least = log(LEAST);
    let value_at = |n: f64| repeated(n, c, r, least);
    let values = [low, most].map(value_at);
    if values[0] <= 0.0 {
        0.0
    } else if values[1] >= 0.0 {
        most
    } else {
        root([low, most], values, value_at)
    }
}

/// `TailTime`: for how many seconds it goes on behind its input.
pub fn tail(weights: Weights, rate: f32) -> f64 {
    let rate = f64::from(rate);
    (tail_frames(weights, LONGEST * rate) / rate).clamp(0.0, LONGEST)
}

impl Filter {
    /// By one set of weights, or by one for each frame.
    pub fn process(
        &mut self,
        weights: &[Weights],
        source: &[f32; QUANTUM],
        out: &mut [f32; QUANTUM],
    ) {
        let [mut x1, mut x2, mut y1, mut y2] = self.past;
        for (i, (out, source)) in out.iter_mut().zip(source).enumerate() {
            let [b0, b1, b2, a1, a2] = weights[i.min(weights.len() - 1)];
            let x = f64::from(*source);
            *out = flushed((b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) as f32);
            (x2, x1) = (x1, x);
            (y2, y1) = (y1, f64::from(*out));
        }
        self.past = [x1, x2, y1, y2];
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        self.past.iter_mut().for_each(|v| state.double(v));
    }
}

/// Chrome renders where a number too small for its leading one is none, so that what fades ends.
pub fn flushed(v: f32) -> f32 {
    match v.abs() < f32::MIN_POSITIVE {
        true => 0.0_f32.copysign(v),
        false => v,
    }
}
