//! A sound between its samples: Chromium's SincResampler (media/base/sinc_resampler.cc, 159.0.8154.112), by the places that are asked for and not by a stream of them.

use crate::Pair;

/// How many samples have a part in one, and between how many places of a table the rest is told.
const TAPS: usize = 32;
const PLACES: usize = 32;

pub struct Resampler {
    /// For how many samples of the source to one it is.
    step: f64,
    table: Vec<[f32; TAPS]>,
}

impl Resampler {
    pub fn new(step: f64) -> Resampler {
        use std::f64::consts::PI;
        // What the other pace has no room for is left out, and a tenth for the way down.
        let scale = 0.9 * if step > 1.0 { 1.0 / step } else { 1.0 };
        let tap = |place: usize, tap: usize| {
            let between = place as f64 / PLACES as f64;
            let at = PI * scale * (tap as f64 - (TAPS / 2) as f64 - between);
            let wave = if at == 0.0 {
                scale
            } else {
                scale * math::sin(at) / at
            };
            let part = (tap as f64 - between) / TAPS as f64;
            // Blackman's window.
            let window =
                0.42 - 0.5 * math::cos(2.0 * PI * part) + 0.08 * math::cos(4.0 * PI * part);
            (window * wave) as f32
        };
        let row = |place| std::array::from_fn(|at| tap(place, at));
        Resampler {
            step,
            table: (0..=PLACES).map(row).collect(),
        }
    }

    pub fn step(&self) -> f64 {
        self.step
    }

    /// The samples from this place of the source on, each `step` behind the one before, which is that of `new` or near to it. `reads` gives those of the source.
    pub fn makes(
        &self,
        (place, step): (f64, f64),
        to: &mut [Pair],
        reads: impl FnOnce(i64, &mut [Pair]),
    ) {
        if step == 1.0 && place.fract() == 0.0 {
            // Each is one of the source.
            return reads(place as i64, to);
        }
        let first = place.floor();
        let last = place - first + step * to.len() as f64;
        let mut source = vec![Pair::default(); last as usize + TAPS + 1];
        // The tap of a sample itself is the middle one.
        reads(first as i64 - (TAPS / 2) as i64, &mut source);
        for (count, to) in to.iter_mut().enumerate() {
            let at = place - first + step * count as f64;
            let whole = at as usize;
            let part = (at - whole as f64) * PLACES as f64;
            let row = part as usize;
            let (one, two) = (&self.table[row], &self.table[row + 1]);
            let share = (part - row as f64) as f32;
            let mut sum = Pair::default();
            for ((one, two), sample) in one.iter().zip(two).zip(&source[whole..]) {
                let by = one + (two - one) * share;
                sum = [sum[0] + sample[0] * by, sum[1] + sample[1] * by];
            }
            *to = sum;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_is_the_same_wave_at_another_pace() {
        let wave = |at: f64| (math::sin(0.05 * at) * 0.5) as f32;
        for step in [44100.0 / 48000.0, 0.5, 2.0, 1.0] {
            let mut to = [Pair::default(); 200];
            let place = if step == 1.0 { 100.0 } else { 100.3 };
            Resampler::new(step).makes((place, step), &mut to, |from, source| {
                for (at, of) in (from..).zip(source) {
                    *of = [wave(at as f64), 0.0];
                }
            });
            for (count, own) in to.iter().enumerate() {
                let wanted = wave(place + step * count as f64);
                assert!(
                    (own[0] - wanted).abs() < 2e-3 && own[1] == 0.0,
                    "{step} {count}"
                );
            }
        }
    }
}
