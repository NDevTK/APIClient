//! Web Audio API §1.26 The OscillatorNode Interface: what blink's oscillator_handler.cc and its kernel for SSE2 read of a wave.

use crate::wave::{Tables, Wave};
use math::pow;

/// The steps through a table from which on two of its points are enough, and three.
const TWO: f32 = 0.3;
const THREE: f32 = 0.16;

/// `DetuneToFrequencyMultiplier`.
pub fn detuned(cents: f32) -> f32 {
    pow(2.0, f64::from(cents / 1200.0)) as f32
}

/// The place in a table within its size, in floats and in doubles.
fn wrapped(at: f32, size: f32, inverse: f32) -> f32 {
    at - (at * inverse).floor() * size
}

fn within(at: f64, size: usize) -> f64 {
    at - (at * (1.0 / size as f64)).floor() * size as f64
}

/// `DoInterpolation`.
fn between(at: f64, step: f32, size: usize, tables: Tables<'_>) -> f32 {
    let mask = size - 1;
    let first = at as usize;
    let (mut lower, mut higher) = (0.0, 0.0);
    let mut add = |place: usize, weight: f64| {
        lower += weight * f64::from(tables.lower[place & mask]);
        higher += weight * f64::from(tables.higher[place & mask]);
    };
    if step >= TWO {
        let part = f64::from(at as f32 - first as f32);
        add(first, 1.0 - part);
        add(first + 1, part);
    } else {
        let t = at - first as f64;
        if step >= THREE {
            let weights = [0.5 * t * (t - 1.0), 1.0 - t * t, 0.5 * t * (t + 1.0)];
            for (k, weight) in weights.into_iter().enumerate() {
                add(first + size + k - 1, weight);
            }
        } else {
            let square = t * t;
            let weights = [
                t * (square - 1.0) * (t - 2.0) / 24.0,
                -t * (t - 1.0) * (square - 4.0) / 6.0,
                (square - 1.0) * (square - 4.0) / 4.0,
                -t * (t + 1.0) * (square - 4.0) / 6.0,
                t * (square - 1.0) * (t + 2.0) / 24.0,
            ];
            for (k, weight) in weights.into_iter().enumerate() {
                add(first + size + k - 2, weight);
            }
        }
    }
    let factor = tables.factor;
    (f64::from(1.0 - factor) * higher + f64::from(factor) * lower) as f32
}

/// `ProcessKRate`: a part of a quantum at one frequency, from a place in the wave on. The place behind it.
pub fn steady(wave: &Wave, frequency: f32, mut at: f64, out: &mut [f32]) -> f64 {
    let size = wave.size();
    let tables = wave.tables(frequency);
    let step = frequency * wave.rate_scale;
    if step < TWO {
        for out in out {
            *out = between(at, step.abs(), size, tables);
            at = within(at + f64::from(step), size);
        }
        return at;
    }
    let count = out.len();
    let (whole, inverse) = (size as f32, 1.0 / size as f32);
    let start = |i: u8| wrapped((at + f64::from(f32::from(i) * step)) as f32, whole, inverse);
    let mut places: [f32; 4] = [start(0), start(1), start(2), start(3)];
    let (fours, rest) = out.as_chunks_mut::<4>();
    let read = |place: usize, part: f32| {
        let next = (place + 1) & (size - 1);
        let of = |table: &[f32]| table[place] + part * (table[next] - table[place]);
        let (higher, lower) = (of(tables.higher), of(tables.lower));
        higher + tables.factor * (lower - higher)
    };
    for four in fours {
        for (out, at) in four.iter_mut().zip(&mut places) {
            let place = *at as usize & (size - 1);
            *out = read(place, *at - place as f32);
            *at = wrapped(*at + 4.0 * step, whole, inverse);
        }
    }
    let mut last = within(at + f64::from((count / 4 * 4) as f32 * step), size);
    for out in rest {
        let place = last as usize;
        *out = read(place & (size - 1), last as f32 - place as f32);
        last = within(last + f64::from(step), size);
    }
    within(at + f64::from(count as f32 * step), size)
}

/// `ProcessARate`: the same with a step of its own for each frame.
pub fn moving(wave: &Wave, steps: &[f32], mut at: f64, out: &mut [f32]) -> f64 {
    let size = wave.size();
    let inverse = 1.0 / wave.rate_scale;
    let (fours, rest) = steps.as_chunks::<4>();
    let (whole, tail) = out.split_at_mut(fours.len() * 4);
    for (steps, out) in fours.iter().zip(whole.as_chunks_mut::<4>().0) {
        let tables = steps.map(|step| wave.tables(inverse * step));
        if steps.iter().any(|step| step.abs() < TWO) {
            for i in 0..4 {
                out[i] = between(at, steps[i].abs(), size, tables[i]);
                at = within(at + f64::from(steps[i]), size);
            }
            continue;
        }
        let mut sum = 0.0;
        for i in 0..4 {
            let of = within(at + sum, size);
            let place = of as usize;
            let part = of as f32 - place as f32;
            let (place, next) = (place & (size - 1), (place + 1) & (size - 1));
            let read = |table: &[f32]| table[place] + part * (table[next] - table[place]);
            let (higher, lower) = (read(tables[i].higher), read(tables[i].lower));
            out[i] = higher + tables[i].factor * (lower - higher);
            sum += f64::from(steps[i]);
        }
        at = within(at + sum, size);
    }
    for (step, out) in rest.iter().zip(tail) {
        *out = between(at, step.abs(), size, wave.tables(inverse * step));
        at = within(at + f64::from(*step), size);
    }
    at
}
