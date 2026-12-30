//! §4.6.18.4 "QMF filterbanks": 32 samples as one of each of 32 bands, and those of 64 bands as as many samples again.

use super::tables::WINDOW;
use crate::mdct::{Mdct, Pair, times};

/// The bands that go in, and those that come out at the most.
pub const LOW: usize = 32;
pub const BANDS: usize = 64;

/// What every analysis and synthesis of a decoder goes by.
pub struct Bank {
    low: Mdct,
    high: Mdct,
    turns: [Pair; LOW],
}

/// The sums of `from` by cos(pi / N (n + 1/2) (k + 1/2)), and those of `other` by the sine of that.
fn waves<const N: usize>(by: &Mdct, from: [f32; N], mut other: [f32; N]) -> [Pair; N] {
    let mut all = [[0.0; 2]; N];
    by.fourth(&from, 1.0, |at, of| all[at][0] = of);
    other.reverse();
    by.fourth(&other, 1.0, |at, of| {
        all[at][1] = if at % 2 == 0 { of } else { -of };
    });
    all
}

impl Bank {
    pub fn new() -> Bank {
        let turn = |band: usize| {
            let angle = -std::f64::consts::PI * 0.75 / LOW as f64 * (band as f64 + 0.5);
            [2.0 * math::cos(angle) as f32, 2.0 * math::sin(angle) as f32]
        };
        Bank {
            low: Mdct::new(LOW),
            high: Mdct::new(BANDS),
            turns: std::array::from_fn(turn),
        }
    }
}

/// The last 320 samples, the first of them the newest.
pub struct Analysis([f32; 10 * LOW]);

impl Default for Analysis {
    fn default() -> Analysis {
        Analysis([0.0; 10 * LOW])
    }
}

impl Analysis {
    /// §4.6.18.4.1, for the next 32 samples.
    pub fn splits(&mut self, bank: &Bank, samples: &[f32; LOW]) -> [Pair; LOW] {
        self.0.copy_within(..9 * LOW, LOW);
        for (to, of) in self.0.iter_mut().zip(samples.iter().rev()) {
            *to = *of;
        }
        let sum = |n: usize| {
            let some = (n..10 * LOW).step_by(2 * LOW);
            some.map(|at| self.0[at] * WINDOW[2 * at]).sum::<f32>()
        };
        let all: [f32; 2 * LOW] = std::array::from_fn(sum);
        let less = std::array::from_fn(|n| all[n] - all[2 * LOW - 1 - n]);
        let more = std::array::from_fn(|n| all[n] + all[2 * LOW - 1 - n]);
        let mut bands = waves(&bank.low, less, more);
        for (band, turn) in bands.iter_mut().zip(bank.turns) {
            *band = times(*band, turn);
        }
        bands
    }
}

/// What the last ten steps left, the newest at `at`.
pub struct Synthesis {
    steps: Box<[[f32; 2 * BANDS]; 10]>,
    at: usize,
}

impl Default for Synthesis {
    fn default() -> Synthesis {
        Synthesis {
            steps: Box::new([[0.0; 2 * BANDS]; 10]),
            at: 0,
        }
    }
}

impl Synthesis {
    /// §4.6.18.4.2, and §4.6.18.4.3 where only half as many samples are wanted as the bands are: adds those of the next step.
    pub fn joins(&mut self, bank: &Bank, bands: &[Pair; BANDS], is_half: bool, to: &mut Vec<f32>) {
        self.at = (self.at + 9) % 10;
        let step = &mut self.steps[self.at];
        match is_half {
            true => turned::<LOW>(&bank.low, bands, step),
            false => turned::<BANDS>(&bank.high, bands, step),
        }
        let (count, every) = if is_half { (LOW, 2) } else { (BANDS, 1) };
        to.extend((0..count).map(|n| {
            (0..10)
                .map(|back| {
                    let step = &self.steps[(self.at + back) % 10];
                    let at = if back % 2 == 0 { n } else { count + n };
                    step[at] * WINDOW[(count * back + n) * every]
                })
                .sum::<f32>()
        }));
    }
}

fn turned<const N: usize>(by: &Mdct, bands: &[Pair; BANDS], step: &mut [f32; 2 * BANDS]) {
    const SCALE: f32 = 1.0 / 64.0;
    let part = |of: usize| std::array::from_fn(|band| bands[band][of] * SCALE);
    for (n, [cosine, sine]) in waves::<N>(by, part(0), part(1)).into_iter().enumerate() {
        step[n] = sine - cosine;
        step[2 * N - 1 - n] = cosine + sine;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is split and joined again is the same sound with a sample between each two, 578 later.
    #[test]
    fn the_bands_of_a_sound_are_that_sound() {
        let bank = Bank::new();
        let (mut analysis, mut synthesis) = (Analysis::default(), Synthesis::default());
        let wave = |at: f64| math::sin(0.3 * at) * 0.5 + math::sin(1.7 * at) * 0.3;
        let mut all = Vec::new();
        for step in 0..30 {
            let samples = std::array::from_fn(|at| wave((LOW * step + at) as f64) as f32);
            let mut bands = [[0.0; 2]; BANDS];
            bands[..LOW].copy_from_slice(&analysis.splits(&bank, &samples));
            synthesis.joins(&bank, &bands, false, &mut all);
        }
        for (at, own) in all.iter().enumerate().skip(700) {
            let wanted = wave((at as f64 - 578.0) / 2.0);
            assert!(
                (f64::from(*own) - wanted).abs() < 2e-3,
                "{at}: {own} {wanted}"
            );
        }
    }
}
