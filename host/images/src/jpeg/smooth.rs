//! §K.8.2's guess of the low AC coefficients a progressive image has not brought yet, from the DC of the blocks around, as
//! jdcoefct.c's decompress_smooth_data makes it from five by five.

use super::entropy::Block;
use super::frame::Plane;
use super::idct;

/// How far a component's first ten coefficients are known in the scan shown, and were before it.
pub struct Known {
    now: [i32; 10],
    before: [i32; 10],
}

/// The coefficients guessed, where they stand in a block.
const GUESSED: [usize; 9] = [1, 8, 16, 9, 2, 3, 10, 17, 24];

/// smoothing_ok: None where every coefficient is known, or a component is not there yet.
pub fn known(planes: &[Plane], scans: u32) -> Option<Vec<Known>> {
    let of = planes.iter().map(|p| {
        let quant = p.quant()?;
        if quant[0] == 0 || GUESSED.iter().any(|k| quant[*k] == 0) || p.known[0] < 0 {
            return None;
        }
        let first = |from: &[i32; 64]| std::array::from_fn(|k| from[k]);
        let before = if scans > 1 {
            first(&p.known_before)
        } else {
            [-1; 10]
        };
        Some(Known {
            now: first(&p.known),
            before,
        })
    });
    let known: Vec<Known> = of.collect::<Option<_>>()?;
    let useful = known.iter().any(|k| k.now[1..].iter().any(|b| *b != 0));
    useful.then_some(known)
}

/// What the DC values of the blocks around weigh for each of `GUESSED`, row by row, where the image has DC alone.
#[rustfmt::skip]
const FROM_DC: [[i64; 25]; 10] = [
    [-1, -1, 0, 1, 1,  -3, 13, 0, -13, 3,  -3, 38, 0, -38, 3,  -3, 13, 0, -13, 3,  -1, -1, 0, 1, 1],
    [-1, -3, -3, -3, -1,  -1, 13, 38, 13, -1,  0, 0, 0, 0, 0,  1, -13, -38, -13, 1,  1, 3, 3, 3, 1],
    [0, 0, 1, 0, 0,  0, 2, 7, 2, 0,  0, -5, -14, -5, 0,  0, 2, 7, 2, 0,  0, 0, 1, 0, 0],
    [-1, 0, 0, 0, 1,  0, 9, 0, -9, 0,  0, 0, 0, 0, 0,  0, -9, 0, 9, 0,  1, 0, 0, 0, -1],
    [0, 0, 0, 0, 0,  0, 2, -5, 2, 0,  1, 7, -14, 7, 1,  0, 2, -5, 2, 0,  0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0,  0, 1, 0, -1, 0,  0, 2, 0, -2, 0,  0, 1, 0, -1, 0,  0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0,  0, 1, -3, 1, 0,  0, 0, 0, 0, 0,  0, -1, 3, -1, 0,  0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0,  0, 1, 0, -1, 0,  0, -3, 0, 3, 0,  0, 1, 0, -1, 0,  0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0,  0, 1, 2, 1, 0,  0, 0, 0, 0, 0,  0, -1, -2, -1, 0,  0, 0, 0, 0, 0],
    [-2, -6, -8, -6, -2,  -6, 6, 42, 6, -6,  -8, 42, 152, 42, -8,  -6, 6, 42, 6, -6,  -2, -6, -8, -6, -2],
];

/// The same where some of the coefficients came, of the first five.
#[rustfmt::skip]
const FROM_MORE: [[i64; 25]; 5] = [
    [0, 0, 0, 0, 0,  0, 0, 0, 0, 0,  -7, 50, 0, -50, 7,  0, 0, 0, 0, 0,  0, 0, 0, 0, 0],
    [0, 0, -7, 0, 0,  0, 0, 50, 0, 0,  0, 0, 0, 0, 0,  0, 0, -50, 0, 0,  0, 0, 7, 0, 0],
    [0, 0, -1, 0, 0,  0, 0, 13, 0, 0,  0, 0, -24, 0, 0,  0, 0, 13, 0, 0,  0, 0, -1, 0, 0],
    [0, -1, 0, 1, 0,  -1, 10, 0, -10, 1,  0, 0, 0, 0, 0,  1, -10, 0, 10, -1,  0, 1, 0, -1, 0],
    [0, 0, 0, 0, 0,  0, 0, 0, 0, 0,  -1, 13, -24, 13, -1,  0, 0, 0, 0, 0,  0, 0, 0, 0, 0],
];

/// A sum of DC values in steps of `quant`, no larger than the `bits` still to come would have shown.
fn guess(sum: i64, quant: i64, bits: Option<i32>) -> i16 {
    let mut of = ((quant << 7) + sum.abs()) / (quant << 8);
    if let Some(bits) = bits.filter(|b| *b > 0) {
        of = of.min((1 << bits) - 1);
    }
    (if sum >= 0 { of } else { -of }) as i16
}

/// The samples of `at`'s row of MCUs, of so many, with its component's blocks down in it. `latest` where the scan shown reached it.
pub fn row(
    p: &Plane,
    known: &Known,
    latest: bool,
    at: (usize, usize, usize),
    quant: &[u16; 64],
    to: &mut [u8],
) {
    let (mcu_row, mcus, rows) = at;
    let bits = if latest { &known.now } else { &known.before };
    let from_dc = bits[1..].iter().all(|b| *b == -1);
    let own = p.quant().expect("a component that was scanned");
    let q = |k: usize| i64::from(own[k]);
    for y in 0..rows {
        let row = mcu_row * p.v + y;
        /* As libjpeg counts them, which for the last row of MCUs is not where the blocks stand. */
        let (nth, all) = (mcu_row * rows + y, rows * mcus);
        let above = |n: usize| row - n.min(nth);
        let below = |n: usize| row + n.min(all.saturating_sub(nth + 1));
        let around = [above(2), above(1), row, below(1), below(2)];
        let dc = |r: usize, x: usize| p.block(around[r], x).map_or(0, |b| i64::from(b[0]));
        let mut near: [[i64; 5]; 5] = std::array::from_fn(|r| [dc(r, 0); 5]);
        let end = p.across - 1;
        for x in 0..p.across {
            if x == 0 && x < end {
                for (r, near) in near.iter_mut().enumerate() {
                    near[3] = dc(r, 1);
                    near[4] = near[3];
                }
            }
            if x + 1 < end {
                for (r, near) in near.iter_mut().enumerate() {
                    near[4] = dc(r, x + 2);
                }
            }
            let mut block: Block = *p.block(row, x).unwrap_or(&[0; 64]);
            let sum = |weights: &[i64; 25]| -> i64 {
                let near = near.as_flattened().iter();
                q(0) * near.zip(weights).map(|(d, w)| d * w).sum::<i64>()
            };
            let guesses = if from_dc {
                &FROM_DC[..9]
            } else {
                &FROM_MORE[..]
            };
            for (i, weights) in guesses.iter().enumerate() {
                let (at, bits) = (GUESSED[i], bits[1 + i]);
                if bits != 0 && block[at] == 0 {
                    block[at] = guess(sum(weights), q(at), Some(bits));
                }
            }
            if from_dc {
                block[0] = guess(sum(&FROM_DC[9]), q(0), None);
            }
            idct::block(&block, quant, &mut to[8 * (y * p.stride + x)..], p.stride);
            for near in &mut near {
                near.rotate_left(1);
                near[4] = near[3];
            }
        }
    }
}
