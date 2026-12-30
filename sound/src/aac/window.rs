//! ISO/IEC 14496-3 §4.6.11 "Filterbank and block switching": from the lines of a frame to its samples, each half of a frame laid over one of the next.

use super::LINES;
use super::stream::{Info, LITTLE, Windows};
use crate::mdct::Mdct;

/// Where the eight short windows begin and end within a long one's half.
const EDGE: usize = (LINES - LITTLE) / 2;

/// How a window of each length and shape begins: the sine and that of Kaiser and Bessel.
pub struct Shapes {
    long: [Vec<f32>; 2],
    short: [Vec<f32>; 2],
}

impl Shapes {
    pub fn new() -> Shapes {
        let sine = |count: usize| {
            let at = move |n: usize| {
                let angle = std::f64::consts::FRAC_PI_2 * (n as f64 + 0.5) / count as f64;
                math::sin(angle) as f32
            };
            (0..count).map(at).collect()
        };
        Shapes {
            long: [sine(LINES), kaiser(LINES, 4.0)],
            short: [sine(LITTLE), kaiser(LITTLE, 6.0)],
        }
    }
}

/// §4.6.11.3.2 "Kaiser-Bessel derived": the root of how much of the whole comes up to each place.
fn kaiser(count: usize, alpha: f64) -> Vec<f32> {
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..60 {
            term *= (x / 2.0 / f64::from(k)) * (x / 2.0 / f64::from(k));
            sum += term;
        }
        sum
    };
    let at = |n: usize| {
        let place = 2.0 * n as f64 / count as f64 - 1.0;
        bessel(std::f64::consts::PI * alpha * (1.0 - place * place).sqrt())
    };
    let whole: f64 = (0..=count).map(at).sum();
    let mut sum = 0.0;
    let mut next = |n: usize| {
        sum += at(n);
        (sum / whole).sqrt() as f32
    };
    (0..count).map(&mut next).collect()
}

/// The second half of the frame before, which has its window already, and the shape of that.
pub struct Overlap {
    samples: [f32; LINES],
    is_kaiser: bool,
}

impl Default for Overlap {
    fn default() -> Overlap {
        Overlap {
            samples: [0.0; LINES],
            is_kaiser: false,
        }
    }
}

/// Multiplies what begins by a window, or what ends by it the other way around.
fn rises(samples: &mut [f32], shape: &[f32]) {
    for (of, by) in samples.iter_mut().zip(shape) {
        *of *= by;
    }
}

fn falls(samples: &mut [f32], shape: &[f32]) {
    for (of, by) in samples.iter_mut().zip(shape.iter().rev()) {
        *of *= by;
    }
}

impl Overlap {
    /// The samples of a frame, by `scale`.
    pub fn makes(
        &mut self,
        [long, short]: &[Mdct; 2],
        shapes: &Shapes,
        info: &Info,
        lines: &[f32; LINES],
        scale: f32,
    ) -> Vec<f32> {
        let (before, own) = (usize::from(self.is_kaiser), usize::from(info.is_kaiser));
        self.is_kaiser = info.is_kaiser;
        let mut all = [0.0; 2 * LINES];
        if info.windows == Windows::Eight {
            let scale = scale / LITTLE as f32;
            for (at, lines) in lines.as_chunks::<LITTLE>().0.iter().enumerate() {
                let mut some = [0.0; 2 * LITTLE];
                short.inverse(lines, scale, &mut some);
                let (first, second) = some.split_at_mut(LITTLE);
                rises(first, &shapes.short[if at == 0 { before } else { own }]);
                falls(second, &shapes.short[own]);
                let to = &mut all[EDGE + at * LITTLE..];
                to.iter_mut().zip(some).for_each(|(to, of)| *to += of);
            }
        } else {
            long.inverse(lines, scale / LINES as f32, &mut all);
            let (first, second) = all.split_at_mut(LINES);
            match info.windows {
                Windows::Stops => {
                    first[..EDGE].fill(0.0);
                    rises(&mut first[EDGE..EDGE + LITTLE], &shapes.short[before]);
                }
                _ => rises(first, &shapes.long[before]),
            }
            match info.windows {
                Windows::Starts => {
                    falls(&mut second[EDGE..EDGE + LITTLE], &shapes.short[own]);
                    second[EDGE + LITTLE..].fill(0.0);
                }
                _ => falls(second, &shapes.long[own]),
            }
        }
        let (first, second) = all.split_at(LINES);
        let samples = first.iter().zip(&self.samples).map(|(a, b)| a + b);
        let samples = samples.collect();
        self.samples.copy_from_slice(second);
        samples
    }
}
