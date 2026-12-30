//! §8.5 Transform coefficient decoding process and picture construction: blocks of numbers made large again, and added to what was predicted.

use super::sets::Scales;
use super::tables::{ADJUST, ADJUST_8X8};

type Factors = (Box<[[[i32; 16]; 52]; 6]>, Box<[[[i32; 64]; 52]; 2]>);

/// §8.5.9 LevelScale4x4 and LevelScale8x8 for each quantizer, with the shift to the left by `qP / 6` in them: what comes behind is the same shift to
/// the right for all.
pub fn factors(of: &Scales) -> Factors {
    let mut four = Box::new([[[0; 16]; 52]; 6]);
    for (all, scale) in four.iter_mut().zip(&of.four) {
        for (qp, all) in all.iter_mut().enumerate() {
            for (i, to) in all.iter_mut().enumerate() {
                let kind = match (i % 2, i / 4 % 2) {
                    (0, 0) => 0,
                    (1, 1) => 1,
                    _ => 2,
                };
                let factor = i32::from(scale[i]) * i32::from(ADJUST[qp % 6][kind]);
                *to = factor << (qp / 6);
            }
        }
    }
    let mut eight = Box::new([[[0; 64]; 52]; 2]);
    for (all, scale) in eight.iter_mut().zip(&of.eight) {
        for (qp, all) in all.iter_mut().enumerate() {
            for (i, to) in all.iter_mut().enumerate() {
                let factor = i32::from(scale[i]) * i32::from(ADJUST_8X8[qp % 6][i / 8][i % 8]);
                *to = factor << (qp / 6);
            }
        }
    }
    (four, eight)
}

#[inline(always)]
fn clip(of: i32) -> u8 {
    of.clamp(0, 255) as u8
}

/// The rows of a block in a plane.
#[inline(always)]
fn rows<const N: usize>(to: &mut [u8], stride: usize) -> impl Iterator<Item = &mut [u8; N]> {
    let rows = to.chunks_mut(stride).take(N);
    rows.map(|row| row.first_chunk_mut().expect("a block lies in its plane"))
}

/// §8.5.12.2 Transformation process for residual 4x4 blocks, added to the plane from there on. The block is nothing but zeros then.
#[inline]
pub fn adds_four(block: &mut [i32; 16], to: &mut [u8], stride: usize) {
    let pass = |of: [i32; 4]| {
        let [a, b, c, d] = of;
        let (e, f) = (a.wrapping_add(c), a.wrapping_sub(c));
        let (g, h) = ((b >> 1).wrapping_sub(d), b.wrapping_add(d >> 1));
        [
            e.wrapping_add(h),
            f.wrapping_add(g),
            f.wrapping_sub(g),
            e.wrapping_sub(h),
        ]
    };
    // The rows first, which the shifts tell from the columns first.
    let half: [[i32; 4]; 4] =
        std::array::from_fn(|y| pass(std::array::from_fn(|x| block[4 * y + x])));
    let columns: [[i32; 4]; 4] = std::array::from_fn(|x| pass(half.map(|row| row[x])));
    for (y, row) in rows::<4>(to, stride).enumerate() {
        for (to, column) in row.iter_mut().zip(&columns) {
            *to = clip(i32::from(*to) + (column[y].wrapping_add(32) >> 6));
        }
    }
    *block = [0; 16];
}

/// The same of a block that has nothing but its first number.
#[inline]
pub fn adds_flat<const N: usize>(first: i32, to: &mut [u8], stride: usize) {
    let more = first.wrapping_add(32) >> 6;
    for row in rows::<N>(to, stride) {
        for to in row {
            *to = clip(i32::from(*to) + more);
        }
    }
}

/// §8.5.13 Transformation process for residual 8x8 blocks, the same way.
pub fn adds_eight(block: &mut [i32; 64], to: &mut [u8], stride: usize) {
    #[inline(always)]
    fn pass(of: [[i32; 8]; 8]) -> [[i32; 8]; 8] {
        let add = |a: [i32; 8], b: [i32; 8]| -> [i32; 8] {
            std::array::from_fn(|i| a[i].wrapping_add(b[i]))
        };
        let sub = |a: [i32; 8], b: [i32; 8]| -> [i32; 8] {
            std::array::from_fn(|i| a[i].wrapping_sub(b[i]))
        };
        let half = |a: [i32; 8]| a.map(|a| a >> 1);
        let quarter = |a: [i32; 8]| a.map(|a| a >> 2);
        let [i0, i1, i2, i3, i4, i5, i6, i7] = of;
        let (a0, a2) = (add(i0, i4), sub(i0, i4));
        let (a4, a6) = (sub(half(i2), i6), add(i2, half(i6)));
        let (b0, b2, b4, b6) = (add(a0, a6), add(a2, a4), sub(a2, a4), sub(a0, a6));
        let a1 = sub(sub(sub(i5, i3), i7), half(i7));
        let a3 = sub(sub(add(i1, i7), i3), half(i3));
        let a5 = add(add(sub(i7, i1), i5), half(i5));
        let a7 = add(add(add(i3, i5), i1), half(i1));
        let (b1, b7) = (add(a1, quarter(a7)), sub(a7, quarter(a1)));
        let (b3, b5) = (add(a3, quarter(a5)), sub(quarter(a3), a5));
        [
            add(b0, b7),
            add(b2, b5),
            add(b4, b3),
            add(b6, b1),
            sub(b6, b1),
            sub(b4, b3),
            sub(b2, b5),
            sub(b0, b7),
        ]
    }
    #[inline(always)]
    fn turned(of: [[i32; 8]; 8]) -> [[i32; 8]; 8] {
        std::array::from_fn(|y| std::array::from_fn(|x| of[x][y]))
    }
    let all: [[i32; 8]; 8] = std::array::from_fn(|y| std::array::from_fn(|x| block[8 * y + x]));
    // The rows first.
    let all = pass(turned(pass(turned(all))));
    for (row, of) in rows::<8>(to, stride).zip(all) {
        for (to, of) in row.iter_mut().zip(of) {
            *to = clip(i32::from(*to) + (of.wrapping_add(32) >> 6));
        }
    }
    *block = [0; 64];
}

/// §8.5.10 Scaling and transformation process for DC transform coefficients for Intra_16x16: as rows of columns.
pub fn luma_dc(of: [i32; 16], factor: i32) -> [i32; 16] {
    let pass = |[a, b, c, d]: [i32; 4]| {
        let (e, f, g, h) = (a + b, a - b, c + d, c - d);
        [e + g, e - g, f - h, f + h]
    };
    let rows: [[i32; 4]; 4] = std::array::from_fn(|y| pass(std::array::from_fn(|x| of[4 * y + x])));
    let columns: [[i32; 4]; 4] = std::array::from_fn(|x| pass(rows.map(|row| row[x])));
    std::array::from_fn(|i| {
        let of = columns[i % 4][i / 4].wrapping_mul(factor);
        of.wrapping_add(32) >> 6
    })
}

/// §8.5.11 The same of a chroma block of 4:2:0.
pub fn chroma_dc([a, b, c, d]: [i32; 4], factor: i32) -> [i32; 4] {
    let all = [a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d];
    all.map(|of| of.wrapping_mul(factor) >> 5)
}
