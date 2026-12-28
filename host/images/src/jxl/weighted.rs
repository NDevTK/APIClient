//! ISO/IEC 18181-1 "Weighted predictor": four predictions of a number, each counted by how well it did around it.

use super::Fault;
use super::bits::Bits;
use super::modular::Around;

#[derive(Clone, Copy, Debug)]
pub struct Weights {
    /// How much each of the four is worth.
    of: [u32; 4],
    first: i64,
    second: i64,
    third: [i64; 5],
}

impl Weights {
    pub fn next(bits: &mut Bits) -> Result<Weights, Fault> {
        let mut weights = Weights {
            of: [13, 12, 12, 12],
            first: 16,
            second: 10,
            third: [7, 7, 7, 0, 0],
        };
        if !bits.flag()? {
            weights.first = bits.read(5)?.into();
            weights.second = bits.read(5)?.into();
            for of in &mut weights.third {
                *of = bits.read(5)?.into();
            }
            for of in &mut weights.of {
                *of = bits.read(4)?;
            }
        }
        Ok(weights)
    }
}

/// So many bits of a prediction are behind the point.
const PART: u32 = 3;
const HALF: i64 = (1 << PART >> 1) - 1;

/// 2^24 divided by each number up to 64.
const fn shares() -> [u32; 64] {
    let mut all = [0; 64];
    let mut i = 0;
    while i < 64 {
        all[i] = (1 << 24) / (i as u32 + 1);
        i += 1;
    }
    all
}
static SHARES: [u32; 64] = shares();

pub struct Weighted {
    by: Weights,
    width: usize,
    /// How far each of the four was off in the row above and in this one, with one more place at the end.
    off: [Vec<[u32; 4]>; 2],
    /// By how much what was predicted was off, there and here, with one more place at the begin.
    errors: [Vec<i32>; 2],
    four: [i64; 4],
    predicted: i64,
}

impl Weighted {
    pub fn new(by: Weights, width: usize) -> Weighted {
        Weighted {
            by,
            width,
            off: [vec![[0; 4]; width + 1], vec![[0; 4]; width + 1]],
            errors: [vec![0; width + 1], vec![0; width + 1]],
            four: [0; 4],
            predicted: 0,
        }
    }

    /// The prediction, and the largest of the errors around it.
    pub fn predict(&mut self, x: usize, of: &Around) -> (i64, i32) {
        let right = if x + 1 < self.width { x + 1 } else { x };
        let left = x.saturating_sub(1);
        let [above, _] = &self.off;
        let mut worth: [u32; 4] = std::array::from_fn(|i| {
            let off = above[x][i]
                .wrapping_add(above[right][i])
                .wrapping_add(above[left][i]);
            let shift = (u64::from(off) + 1).ilog2().saturating_sub(5);
            4 + ((self.by.of[i] * SHARES[(off >> shift) as usize]) >> shift)
        });
        let [above, here] = &self.errors;
        let w = i64::from(here[x]);
        let [n, nw, ne] = [x, left, right].map(|x| i64::from(above[x + 1]));
        let mut most = w;
        for of in [n, nw, ne] {
            if of.abs() > most.abs() {
                most = of;
            }
        }
        let at = |of: i32| i64::from(of) << PART;
        let (vn, vw, vne, vnw, vnn) = (at(of.n), at(of.w), at(of.ne), at(of.nw), at(of.nn));
        let third = self.by.third;
        let four = [
            vw + vne - vn,
            vn - (((w + n + ne) * self.by.first) >> 5),
            vw - (((w + n + nw) * self.by.second) >> 5),
            vn - ((nw * third[0]
                + n * third[1]
                + ne * third[2]
                + (vnn - vn) * third[3]
                + (vnw - vw) * third[4])
                >> 5),
        ];
        let sum: u32 = worth.iter().sum();
        let shift = sum.ilog2() - 4;
        worth.iter_mut().for_each(|of| *of >>= shift);
        let sum: u32 = worth.iter().sum();
        let all: i64 = four
            .iter()
            .zip(worth)
            .map(|(of, worth)| of * i64::from(worth))
            .sum();
        let all = all + i64::from(sum >> 1) - 1;
        let mut predicted = (all * i64::from(SHARES[sum as usize - 1])) >> 24;
        // Where the errors around go both ways it is no further than what stands around.
        if (n ^ w) | (n ^ nw) <= 0 {
            predicted = predicted.clamp(vw.min(vne).min(vn), vw.max(vne).max(vn));
        }
        (self.four, self.predicted) = (four, predicted);
        ((predicted + HALF) >> PART, most as i32)
    }

    /// The number that stood there.
    pub fn learn(&mut self, x: usize, value: i32) {
        let value = i64::from(value) << PART;
        self.errors[1][x + 1] = (self.predicted - value) as i32;
        let off = self
            .four
            .map(|of| (((of - value).abs() + HALF) >> PART) as u32);
        let [above, here] = &mut self.off;
        here[x] = off;
        for (sum, off) in above[x + 1].iter_mut().zip(off) {
            *sum = sum.wrapping_add(off);
        }
    }

    pub fn ends_row(&mut self) {
        self.off.swap(0, 1);
        self.errors.swap(0, 1);
    }
}
