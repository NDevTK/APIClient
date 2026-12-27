//! Web Audio API §1.28 The PeriodicWave Interface, as blink's periodic_wave_handler.cc has it: a period of the wave for each third of an
//! octave, without the partials that would be above half the rate there.

use crate::fft::Fft;
use math::{log2, pow};

/// "Number of octave bands", and how many cents each has.
const BANDS: f32 = 3.0;
const CENTS: f32 = 1200.0 / BANDS;

/// §1.26 OscillatorType, of those that are built in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Sine,
    Square,
    Sawtooth,
    Triangle,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Wave {
    size: usize,
    lowest: f32,
    pub rate_scale: f32,
    /// One behind another, that with the most partials first.
    tables: Vec<f32>,
}

/// The tables for one frequency, and how far it is between them.
#[derive(Clone, Copy, Debug)]
pub struct Tables<'a> {
    pub lower: &'a [f32],
    pub higher: &'a [f32],
    pub factor: f32,
}

/// Where a wave is made: a table at a time.
#[derive(Clone, Debug)]
pub struct Making {
    wave: Wave,
    fft: Fft,
    parts: [Vec<f32>; 2],
    /// None until the first table says it.
    scale: Option<f32>,
}

fn size_for(sample_rate: f32) -> usize {
    match sample_rate {
        ..=24000.0 => 2048,
        ..=88200.0 => 4096,
        _ => 16384,
    }
}

impl Making {
    /// Of the coefficients of the cosines and of the sines, as many of both. `is_kept`: "disableNormalization".
    pub fn new(sample_rate: f32, parts: [&[f32]; 2], is_kept: bool) -> Making {
        let size = size_for(sample_rate);
        let wave = Wave {
            size,
            lowest: sample_rate / size as f32,
            rate_scale: size as f32 / sample_rate,
            tables: Vec::new(),
        };
        Making {
            wave,
            fft: Fft::new(size),
            parts: parts.map(<[f32]>::to_vec),
            scale: is_kept.then_some(0.5),
        }
    }

    pub fn of(sample_rate: f32, shape: Shape) -> Making {
        let half = size_for(sample_rate) / 2;
        let mut sines = vec![0.0; half];
        for (n, sine) in sines.iter_mut().enumerate().skip(1) {
            let factor = 2.0 / (n as f32 * std::f32::consts::PI);
            let is_odd = n % 2 == 1;
            *sine = match shape {
                Shape::Sine => f32::from(u8::from(n == 1)),
                Shape::Square if is_odd => 2.0 * factor,
                Shape::Sawtooth if is_odd => factor,
                Shape::Sawtooth => -factor,
                Shape::Triangle if is_odd => {
                    let sign = if (n - 1) / 2 % 2 == 1 { -1.0 } else { 1.0 };
                    2.0 * (factor * factor) * sign
                }
                _ => 0.0,
            };
        }
        Making::new(sample_rate, [&vec![0.0; half], &sines], false)
    }

    /// The work of a step.
    pub fn cost(&self) -> u64 {
        self.fft.cost()
    }

    /// Makes the next table. The wave where that was the last.
    pub fn step(&mut self) -> Option<Wave> {
        let (size, half) = (self.wave.size, self.wave.size / 2);
        let range = self.wave.tables.len() / size;
        let cents = range as f32 * CENTS;
        let kept = pow(2.0, f64::from(-cents / 1200.0)) as f32;
        let partials = (kept * half as f32) as usize;
        let count = self.parts[0].len().min(half).min(partials + 1);
        let whole = size as f32;
        let [mut real, mut imag] = [vec![0.0; half], vec![0.0; half]];
        for i in 1..count {
            real[i] = self.parts[0][i] * whole;
            imag[i] = self.parts[1][i] * -whole;
        }
        let mut table = self.fft.inverse(&real, &imag);
        let scale = *self.scale.get_or_insert_with(|| {
            let most = table.iter().fold(0.0_f32, |most, v| most.max(v.abs()));
            if most == 0.0 { 0.5 } else { 1.0 / most }
        });
        table.iter_mut().for_each(|v| *v *= scale);
        self.wave.tables.extend(table);
        (range + 1 == self.wave.ranges()).then(|| self.wave.clone())
    }
}

impl Wave {
    pub fn size(&self) -> usize {
        self.size
    }

    fn ranges(&self) -> usize {
        3 * self.size.ilog2() as usize
    }

    fn table(&self, range: usize) -> &[f32] {
        &self.tables[range * self.size..(range + 1) * self.size]
    }

    /// `WaveDataForFundamentalFrequency`.
    pub fn tables(&self, frequency: f32) -> Tables<'_> {
        let frequency = frequency.abs();
        let ratio = match frequency > 0.0 {
            true => frequency / self.lowest,
            false => 0.5,
        };
        let cents = log2(f64::from(ratio)) as f32 * 1200.0;
        let last = self.ranges() - 1;
        let pitch = (1.0 + cents / CENTS).clamp(0.0, last as f32);
        let range = pitch as usize;
        Tables {
            lower: self.table((range + 1).min(last)),
            higher: self.table(range),
            factor: pitch - range as f32,
        }
    }

    /// Its numbers, which `from_parts` reads.
    pub fn parts(&self) -> (f32, &[f32]) {
        (self.lowest, &self.tables)
    }

    pub fn from_parts(sample_rate: f32, tables: Vec<f32>) -> Wave {
        let size = size_for(sample_rate);
        Wave {
            size,
            lowest: sample_rate / size as f32,
            rate_scale: size as f32 / sample_rate,
            tables,
        }
    }
}
