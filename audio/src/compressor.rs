//! Web Audio API §1.19 The DynamicsCompressorNode Interface, as blink's platform/audio/dynamics_compressor.cc computes it.

use crate::state::State;
use math::{asin, exp, log10, pow, sin};
use std::f32::consts::FRAC_PI_2;

const FRAMES: usize = 1024;
/// How long the signal waits, by which the gain knows what comes: seconds.
const AHEAD: f32 = 0.006;
/// The rate of the gain is chosen once for so many frames.
const DIVISION: usize = 32;
const METER: f64 = 0.325_f32 as f64;
const SATURATED: f32 = 0.0025;

/// The parameters as they are at a quantum.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub threshold: f32,
    pub knee: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Compressor {
    sample_rate: f32,
    detector: f32,
    gain: f32,
    /// "Reduction", in decibels.
    pub metering: f32,
    most_attack: f32,
    read: usize,
    write: usize,
    delayed: [Vec<f32>; 2],
}

pub fn from_decibels(of: f32) -> f32 {
    pow(10.0, f64::from(0.05 * of)) as f32
}

pub fn to_decibels(of: f32) -> f32 {
    20.0 * log10(f64::from(of)) as f32
}

/// `DiscreteTimeConstantForSampleRate`.
pub fn smoothing(time: f64, sample_rate: f64) -> f64 {
    1.0 - exp(-1.0 / (sample_rate * time))
}

fn power(base: f32, exponent: f32) -> f32 {
    pow(f64::from(base), f64::from(exponent)) as f32
}

/// The curve that a level goes through: straight to the threshold, bent in the knee, and with the ratio behind it.
#[derive(Clone, Copy, Debug)]
struct Curve {
    linear_threshold: f32,
    slope: f32,
    knee_threshold: f32,
    db_knee_threshold: f32,
    db_yknee_threshold: f32,
    k: f32,
}

impl Curve {
    /// `UpdateStaticCurveParameters`.
    fn new(of: Settings) -> Curve {
        let mut curve = Curve {
            linear_threshold: from_decibels(of.threshold),
            slope: 1.0 / of.ratio,
            knee_threshold: 0.0,
            db_knee_threshold: of.threshold + of.knee,
            db_yknee_threshold: 0.0,
            k: 0.0,
        };
        curve.k = curve.steepness(of);
        curve.knee_threshold = from_decibels(curve.db_knee_threshold);
        curve.db_yknee_threshold = to_decibels(curve.knee(curve.knee_threshold, curve.k));
        curve
    }

    fn knee(&self, x: f32, k: f32) -> f32 {
        let threshold = self.linear_threshold;
        if x < threshold {
            return x;
        }
        threshold + (1.0 - exp(f64::from(-k * (x - threshold))) as f32) / k
    }

    fn saturate(&self, x: f32) -> f32 {
        if x < self.knee_threshold {
            return self.knee(x, self.k);
        }
        let by = self.slope * (to_decibels(x) - self.db_knee_threshold);
        from_decibels(self.db_yknee_threshold + by)
    }

    /// `KAtSlope`: how bent the knee is, so that it goes over into the ratio.
    fn steepness(&self, of: Settings) -> f32 {
        let db_x = of.threshold + of.knee;
        let x = from_decibels(db_x);
        let is_above = x >= self.linear_threshold;
        let (x2, db_x2) = match is_above {
            true => {
                let x2 = (f64::from(x) * 1.001) as f32;
                (x2, to_decibels(x2))
            }
            false => (1.0, 0.0),
        };
        let (mut least, mut most, mut k, mut slope) = (0.1_f32, 10000.0_f32, 5.0_f32, 1.0);
        for _ in 0..15 {
            if is_above {
                let [y, y2] = [x, x2].map(|x| to_decibels(self.knee(x, k)));
                slope = (y2 - y) / (db_x2 - db_x);
            }
            if slope < self.slope {
                most = k;
            } else {
                least = k;
            }
            k = (least * most).sqrt();
        }
        k
    }
}

/// The polynomial through the four zones of the release: their frames at each fourth of its range.
fn release(frames: f32) -> [f32; 5] {
    const ZONES: [f32; 4] = [0.09, 0.16, 0.42, 0.98];
    const BY: [[f32; 4]; 5] = [
        [
            0.999_999_999_999_999_8,
            1.843_221_9e-16,
            -1.937_339_4e-16,
            8.824_516e-18,
        ],
        [-1.578_832, 2.330_583_8, -0.914_119_4, 0.162_367_75],
        [0.533_414_3, -1.272_736_8, 0.925_885_6, -0.186_563_1],
        [0.087_834_634, -0.169_416_3, 0.085_880_58, -0.004_298_914],
        [-0.042_416_88, 0.111_569_38, -0.097_646_765, 0.028_494_263],
    ];
    BY.map(|by| {
        let sum = by[0] * ZONES[0] + by[1] * ZONES[1] + by[2] * ZONES[2] + by[3] * ZONES[3];
        frames * sum
    })
}

fn finite(of: f32, or: f32) -> f32 {
    if of.is_finite() { of } else { or }
}

fn no_denormal(of: f32) -> f32 {
    if of.is_subnormal() { 0.0 } else { of }
}

impl Compressor {
    pub fn new(sample_rate: f32) -> Compressor {
        Compressor {
            sample_rate,
            detector: 0.0,
            gain: 1.0,
            metering: 1.0,
            most_attack: -1.0,
            read: 0,
            write: Compressor::ahead(sample_rate),
            delayed: [vec![0.0; FRAMES], vec![0.0; FRAMES]],
        }
    }

    fn ahead(sample_rate: f32) -> usize {
        ((AHEAD * sample_rate) as usize).min(FRAMES - 1)
    }

    /// `TailTime` and `LatencyTime`: for how many seconds it goes on behind its input.
    pub fn tail(sample_rate: f32) -> f64 {
        5.0 * METER + Compressor::ahead(sample_rate) as f64 / f64::from(sample_rate)
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        for v in [
            &mut self.sample_rate,
            &mut self.detector,
            &mut self.gain,
            &mut self.metering,
            &mut self.most_attack,
        ] {
            state.float(v);
        }
        state.size(&mut self.read);
        state.size(&mut self.write);
        self.delayed.iter_mut().for_each(|own| state.floats(own));
    }

    pub fn process(&mut self, settings: Settings, source: [&[f32]; 2], out: [&mut [f32]; 2]) {
        let curve = Curve::new(settings);
        let after = power(1.0 / curve.saturate(1.0), 0.6);
        let attack = settings.attack.max(0.001) * self.sample_rate;
        let [a, b, c, d, e] = release(self.sample_rate * settings.release);
        let saturated = SATURATED * self.sample_rate;
        let meter = smoothing(METER, f64::from(self.sample_rate)) as f32;
        let [left, right] = out;
        let count = left.len();
        let mut start = 0;
        while start < count {
            self.detector = finite(self.detector, 1.0);
            let wanted = asin(f64::from(self.detector)) as f32 / FRAC_PI_2;
            let is_releasing = wanted > self.gain;
            let away = match wanted == 0.0 {
                true if is_releasing => -1.0,
                true => 1.0,
                false => to_decibels(self.gain / wanted),
            };
            let rate = if is_releasing {
                self.most_attack = -1.0;
                let x = 0.25 * (finite(away, -1.0).clamp(-12.0, 0.0) + 12.0);
                let square = x * x;
                let (cube, fourth) = (square * x, square * square);
                let frames = a + b * x + c * square + d * cube + e * fourth;
                from_decibels(5.0 / frames)
            } else {
                let away = finite(away, 1.0);
                if self.most_attack == -1.0 || self.most_attack < away {
                    self.most_attack = away;
                }
                let x = 0.25 / self.most_attack.max(0.5);
                1.0 - power(x, 1.0 / attack)
            };
            let end = (start + DIVISION).min(count);
            for i in start..end {
                let mut level = 0.0_f32;
                for (kept, source) in self.delayed.iter_mut().zip(source) {
                    kept[self.write] = source[i];
                    let own = source[i].abs();
                    if level < own {
                        level = own;
                    }
                }
                let shaped = curve.saturate(level);
                let attenuation = if level <= 0.0001 { 1.0 } else { shaped / level };
                let db = (-to_decibels(attenuation)).max(2.0);
                let slow = from_decibels(db / saturated) - 1.0;
                let by = if attenuation > self.detector {
                    slow
                } else {
                    1.0
                };
                self.detector += (attenuation - self.detector) * by;
                self.detector = finite(self.detector.min(1.0), 1.0);
                if rate < 1.0 {
                    self.gain += (wanted - self.gain) * rate;
                } else {
                    self.gain = (self.gain * rate).min(1.0);
                }
                let warped = sin(f64::from(FRAC_PI_2 * self.gain)) as f32;
                let total = after * warped;
                let real = to_decibels(warped);
                if real < self.metering {
                    self.metering = real;
                } else {
                    self.metering += (real - self.metering) * meter;
                }
                left[i] = self.delayed[0][self.read] * total;
                right[i] = self.delayed[1][self.read] * total;
                self.read = (self.read + 1) % FRAMES;
                self.write = (self.write + 1) % FRAMES;
            }
            self.detector = no_denormal(self.detector);
            self.gain = no_denormal(self.gain);
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oscillator::{moving, steady};
    use crate::wave::{Making, Shape};

    /// The sound that pages know a browser by: a triangle of 10 kHz through a compressor, and the sum of 500 of its samples.
    #[test]
    fn a_triangle_sounds_as_in_chrome() {
        let rate = 44100.0;
        let mut making = Making::of(rate, Shape::Triangle);
        let wave = loop {
            if let Some(wave) = making.step() {
                break wave;
            }
        };
        let settings = Settings {
            threshold: -50.0,
            knee: 40.0,
            ratio: 12.0,
            attack: 0.0,
            release: 0.25,
        };
        let mut compressor = Compressor::new(rate);
        let (mut at, mut all) = (0.0, Vec::new());
        while all.len() < 5000 {
            let mut quantum = [0.0; 128];
            at = match all.is_empty() {
                // A parameter that a script sets is one that is scheduled, in its first quantum.
                true => moving(&wave, &[10000.0 * wave.rate_scale; 128], at, &mut quantum),
                false => steady(&wave, 10000.0, at, &mut quantum),
            };
            let [mut left, mut right] = [[0.0; 128]; 2];
            compressor.process(settings, [&quantum; 2], [&mut left, &mut right]);
            all.extend(left);
        }
        let sum: f64 = all[4500..5000].iter().map(|v| f64::from(v.abs())).sum();
        assert_eq!(sum, 124.04347776696522);
    }
}
