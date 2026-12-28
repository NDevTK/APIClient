//! The upscaling of a frame that was coded narrower than it is (AV1 §7.16 "Upscaling process").

use super::picture::Plane;

/// Upscale_Filter, by 64ths of a sample.
#[rustfmt::skip]
const FILTER: [[i16; 8]; 64] = [
    [0, 0, 0, 128, 0, 0, 0, 0], [0, 0, -1, 128, 2, -1, 0, 0], [0, 1, -3, 127, 4, -2, 1, 0], [0, 1, -4, 127, 6, -3, 1, 0],
    [0, 2, -6, 126, 8, -3, 1, 0], [0, 2, -7, 125, 11, -4, 1, 0], [-1, 2, -8, 125, 13, -5, 2, 0],
    [-1, 3, -9, 124, 15, -6, 2, 0], [-1, 3, -10, 123, 18, -6, 2, -1], [-1, 3, -11, 122, 20, -7, 3, -1],
    [-1, 4, -12, 121, 22, -8, 3, -1], [-1, 4, -13, 120, 25, -9, 3, -1], [-1, 4, -14, 118, 28, -9, 3, -1],
    [-1, 4, -15, 117, 30, -10, 4, -1], [-1, 5, -16, 116, 32, -11, 4, -1], [-1, 5, -16, 114, 35, -12, 4, -1],
    [-1, 5, -17, 112, 38, -12, 4, -1], [-1, 5, -18, 111, 40, -13, 5, -1], [-1, 5, -18, 109, 43, -14, 5, -1],
    [-1, 6, -19, 107, 45, -14, 5, -1], [-1, 6, -19, 105, 48, -15, 5, -1], [-1, 6, -19, 103, 51, -16, 5, -1],
    [-1, 6, -20, 101, 53, -16, 6, -1], [-1, 6, -20, 99, 56, -17, 6, -1], [-1, 6, -20, 97, 58, -17, 6, -1],
    [-1, 6, -20, 95, 61, -18, 6, -1], [-2, 7, -20, 93, 64, -18, 6, -2], [-2, 7, -20, 91, 66, -19, 6, -1],
    [-2, 7, -20, 88, 69, -19, 6, -1], [-2, 7, -20, 86, 71, -19, 6, -1], [-2, 7, -20, 84, 74, -20, 7, -2],
    [-2, 7, -20, 81, 76, -20, 7, -1], [-2, 7, -20, 79, 79, -20, 7, -2], [-1, 7, -20, 76, 81, -20, 7, -2],
    [-2, 7, -20, 74, 84, -20, 7, -2], [-1, 6, -19, 71, 86, -20, 7, -2], [-1, 6, -19, 69, 88, -20, 7, -2],
    [-1, 6, -19, 66, 91, -20, 7, -2], [-2, 6, -18, 64, 93, -20, 7, -2], [-1, 6, -18, 61, 95, -20, 6, -1],
    [-1, 6, -17, 58, 97, -20, 6, -1], [-1, 6, -17, 56, 99, -20, 6, -1], [-1, 6, -16, 53, 101, -20, 6, -1],
    [-1, 5, -16, 51, 103, -19, 6, -1], [-1, 5, -15, 48, 105, -19, 6, -1], [-1, 5, -14, 45, 107, -19, 6, -1],
    [-1, 5, -14, 43, 109, -18, 5, -1], [-1, 5, -13, 40, 111, -18, 5, -1], [-1, 4, -12, 38, 112, -17, 5, -1],
    [-1, 4, -12, 35, 114, -16, 5, -1], [-1, 4, -11, 32, 116, -16, 5, -1], [-1, 4, -10, 30, 117, -15, 4, -1],
    [-1, 3, -9, 28, 118, -14, 4, -1], [-1, 3, -9, 25, 120, -13, 4, -1], [-1, 3, -8, 22, 121, -12, 4, -1],
    [-1, 3, -7, 20, 122, -11, 3, -1], [-1, 2, -6, 18, 123, -10, 3, -1], [0, 2, -6, 15, 124, -9, 3, -1],
    [0, 2, -5, 13, 125, -8, 2, -1], [0, 1, -4, 11, 125, -7, 2, 0], [0, 1, -3, 8, 126, -6, 2, 0], [0, 1, -3, 6, 127, -4, 1, 0],
    [0, 1, -2, 4, 127, -3, 1, 0], [0, 0, -1, 2, 128, -1, 0, 0],
];

/// Where the samples of a plane are taken from.
#[derive(Clone, Copy)]
pub struct Scale {
    /// The width that is made, and the samples there are of a row: those of the frame's whole units.
    width: usize,
    there: usize,
    /// The first sample's place and the step to the next, in parts of 1 << 14.
    first: i64,
    step: i64,
}

const ONE: i64 = 1 << 14;

impl Scale {
    /// Of a plane from `from` samples to `width`.
    pub fn new(from: usize, width: usize, there: usize) -> Scale {
        let (down, up) = (from as i64, width as i64);
        let step = (down * ONE + up / 2) / up;
        let error = up * step - down * ONE;
        let first = (-(up - down) * (ONE / 2) + up / 2) / up + (1 << 7) - error / 2;
        Scale {
            width,
            there,
            first: (first & (ONE - 1)) - ONE,
            step,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn row(&self, from: &[u16], to: &mut [u16], most: i32) {
        for (x, to) in to[..self.width].iter_mut().enumerate() {
            let at = self.first + x as i64 * self.step;
            let whole = at >> 14;
            let taps = &FILTER[((at & (ONE - 1)) >> 8) as usize];
            let mut sum = 64;
            for (k, tap) in taps.iter().enumerate() {
                let i = (whole + k as i64 - 3).clamp(0, self.there as i64 - 1);
                sum += i32::from(*tap) * i32::from(from[i as usize]);
            }
            *to = (sum >> 7).clamp(0, most) as u16;
        }
    }

    /// A plane of the made width and as many rows.
    pub fn plane(&self, of: &Plane) -> Plane {
        let stride = self.width.next_multiple_of(8);
        Plane {
            samples: vec![0; stride * of.height],
            stride,
            width: self.width,
            height: of.height,
        }
    }
}
