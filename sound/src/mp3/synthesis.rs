//! §2.4.3.2 "Synthesis subband filter": 32 samples of each step of the 32 bands.

use super::tables::{SECANTS, WINDOW};
use super::{BANDS, Lines, STEPS};

/// How many steps before one have a part in it.
const BEFORE: usize = 15;

#[derive(Clone)]
pub struct History([f32; BEFORE * BANDS]);

impl Default for History {
    fn default() -> History {
        History([0.0; BEFORE * BANDS])
    }
}

impl History {
    /// Adds the samples of a granule.
    pub fn makes(&mut self, bands: &mut Lines, to: &mut Vec<f32>) {
        for step in 0..STEPS {
            cosines(bands, step);
        }
        let mut all = [0.0; (BEFORE + STEPS) * BANDS];
        all[..self.0.len()].copy_from_slice(&self.0);
        for step in (0..STEPS).step_by(2) {
            let mut samples = [0.0; 2 * BANDS];
            two(bands, step, &mut all[step * BANDS..], &mut samples);
            to.extend(samples.iter().map(|of| of * (1.0 / 32768.0)));
        }
        self.0.copy_from_slice(&all[STEPS * BANDS..]);
    }
}

/// A DCT of the second kind, of a step of all bands.
fn cosines(bands: &mut Lines, step: usize) {
    let mut t = [[0.0f32; 8]; 4];
    for i in 0..8 {
        let at = |band: usize| bands[band * STEPS + step];
        let (x0, x1, x2, x3) = (at(i), at(15 - i), at(16 + i), at(31 - i));
        let [one, two, three] = [SECANTS[3 * i], SECANTS[3 * i + 1], SECANTS[3 * i + 2]];
        let (t0, t1) = (x0 + x3, x1 + x2);
        let (t2, t3) = ((x1 - x2) * one, (x0 - x3) * two);
        t[0][i] = t0 + t1;
        t[1][i] = (t0 - t1) * three;
        t[2][i] = t3 + t2;
        t[3][i] = (t3 - t2) * three;
    }
    for x in &mut t {
        let [x0, x1, x2, x3, x4, x5, x6, x7] = *x;
        let (s0, d0) = (x0 + x7, x0 - x7);
        let (s1, d1) = (x1 + x6, x1 - x6);
        let (s2, d2) = (x2 + x5, x2 - x5);
        let (s3, d3) = (x3 + x4, x3 - x4);
        let (a0, a3) = (s0 + s3, s0 - s3);
        let (a1, a2) = (s1 + s2, s1 - s2);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let b3 = (a2 + a3) * half;
        let mut c5 = d3 + d2;
        let c6 = (d2 + d1) * half;
        let mut c7 = d1 + d0;
        // A turn by an eighth of half a circle.
        c5 -= c7 * 0.198_912_37;
        c7 += c5 * 0.382_683_43;
        c5 -= c7 * 0.198_912_37;
        let (low, high) = (d0 - c6, d0 + c6);
        *x = [
            a0 + a1,
            (high + c7) * 0.509_795_6,
            (a3 + b3) * 0.541_196_1,
            (low - c5) * 0.601_344_9,
            (a0 - a1) * half,
            (low + c5) * 0.899_976_2,
            (a3 - b3) * 1.306_563,
            (high - c7) * 2.562_915_6,
        ];
    }
    let mut put = |band: usize, of: f32| bands[band * STEPS + step] = of;
    for i in 0..7 {
        put(4 * i, t[0][i]);
        put(4 * i + 1, t[2][i] + t[3][i] + t[3][i + 1]);
        put(4 * i + 2, t[1][i] + t[1][i + 1]);
        put(4 * i + 3, t[2][i + 1] + t[3][i] + t[3][i + 1]);
    }
    put(28, t[0][7]);
    put(29, t[2][7] + t[3][7]);
    put(30, t[1][7]);
    put(31, t[3][7]);
}

/// Two steps at once. `all`: what came of the steps before, two samples of each two steps beside each other, and behind that the room for these.
fn two(bands: &Lines, step: usize, all: &mut [f32], to: &mut [f32; 2 * BANDS]) {
    let line = |band: usize, more: usize| bands[band * STEPS + step + more];
    let own = BEFORE * BANDS;
    let mut put = |at: usize, of: f32| all[own + at - BANDS] = of;
    for i in 0..15 {
        put(BANDS + 2 * i, line(31 - i, 0));
        put(BANDS + 2 * i + 1, line(31 - i, 1));
        put(BANDS + 2 * (i + 16), line(1 + i, 1));
        put(2 * i + 1, line(1 + i, 0));
    }
    put(BANDS + 2 * 15, line(16, 0));
    put(BANDS + 2 * 15 + 1, line(0, 0));
    put(BANDS + 2 * 31, line(16, 1));
    put(BANDS + 2 * 31 + 1, line(0, 1));
    for (half, more) in [(0, 0), (BANDS, BANDS)] {
        let [first, middle] = edges(&all[2 * 15 + more..]);
        to[half] = first;
        to[half + 16] = middle;
    }
    let mut window = WINDOW.as_chunks::<2>().0.iter();
    for i in (0..15).rev() {
        let (mut a, mut b) = ([0.0f32; 2], [0.0f32; 2]);
        for k in 0..8 {
            let [w0, w1] = *window.next().expect("eight of each of 15 rows");
            let (new, old) = (own + 2 * i - k * BANDS, own + 2 * i - (15 - k) * BANDS);
            for lane in 0..2 {
                let (new, old) = (all[new + lane], all[old + lane]);
                b[lane] += new * w1 + old * w0;
                a[lane] += match k % 2 {
                    0 => new * w0 - old * w1,
                    _ => old * w1 - new * w0,
                };
            }
        }
        (to[15 - i], to[17 + i]) = (a[0], b[0]);
        (to[47 - i], to[49 + i]) = (a[1], b[1]);
    }
}

/// The first sample of a step and the one in its middle, which the window's symmetry gives fewer numbers than the others.
fn edges(all: &[f32]) -> [f32; 2] {
    let z = |at: usize| all[at * BANDS];
    let mut first = (z(14) - z(0)) * 29.0;
    first += (z(1) + z(13)) * 213.0;
    first += (z(12) - z(2)) * 459.0;
    first += (z(3) + z(11)) * 2037.0;
    first += (z(10) - z(4)) * 5153.0;
    first += (z(5) + z(9)) * 6574.0;
    first += (z(8) - z(6)) * 37489.0;
    first += z(7) * 75038.0;
    let z = |at: usize| all[at * BANDS + 1];
    let mut middle = z(14) * 104.0;
    middle += z(12) * 1567.0;
    middle += z(10) * 9727.0;
    middle += z(8) * 64019.0;
    middle += z(6) * -9975.0;
    middle += z(4) * -45.0;
    middle += z(2) * 146.0;
    middle += z(0) * -5.0;
    [first, middle]
}
