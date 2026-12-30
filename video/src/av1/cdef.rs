//! The constrained directional enhancement filter (AV1 §7.15 "CDEF process"), over blocks of eight by eight samples of luma.
//!
//! It goes over the frame in its place, by rows of blocks. What a row reads of the samples before they were filtered is copied
//! first: its own rows, and the two before it, which the last row of blocks kept.

use super::blocks::Blocks;
use super::header::Header;
use super::sequence::Sequence;
use crate::{Plane, Sample};

/// Samples a tap reaches beyond a block.
const REACH: usize = 2;
/// A sample that is not there: it is so far from any other that a tap makes nothing of it, less than each, and as a number without a sign more than each.
const NONE: i16 = i16::MIN;

/// What a row of blocks leaves for the next one.
#[derive(Default)]
pub struct Kept<S> {
    /// Each plane's last two rows as they were.
    above: [Vec<S>; 3],
    /// A plane's rows of a row of blocks, as they were, with `REACH` more on each side.
    rows: Vec<i16>,
}

/// Filters the row of blocks that begins at a unit's row.
pub fn row<S: Sample>(
    read: &Blocks,
    of: &Sequence,
    header: &Header,
    planes: &mut [Plane<S>; 3],
    kept: &mut Kept<S>,
    row: usize,
) {
    let Some(cdef) = &header.cdef else {
        return;
    };
    let across = read.across / 2;
    let depth = of.color.depth;
    let more = depth - 8;
    // Each block's strengths and direction, from luma as it was.
    let ways: Vec<Option<(usize, Way)>> = (0..across)
        .map(|block| {
            let which = read.cdef[row / 16 * read.cdef_across + block / 8]?;
            let column = block * 2;
            let units = [[0, 0], [0, 1], [1, 0], [1, 1]];
            let is_skipped = units
                .iter()
                .all(|[y, x]| read.at(row + y, column + x).skips);
            (!is_skipped).then(|| {
                let way = Way::of(&planes[0], more, [block * 8, row * 4]);
                (usize::from(which), way)
            })
        })
        .collect();
    for plane in 0..if of.color.is_mono { 1 } else { 3 } {
        let [x, y] = if plane > 0 {
            of.color.subsampling
        } else {
            [0, 0]
        };
        let (w, h) = (8usize >> x, 8usize >> y);
        let to = &mut planes[plane];
        let width = across * w;
        let first = (row * 4) >> y;
        let end = (read.down * 4) >> y;
        // The rows as they were, from two above the blocks to two below them.
        let stride = width + 2 * REACH;
        let rows = &mut kept.rows;
        rows.clear();
        rows.resize(stride * (h + 2 * REACH), NONE);
        for (i, line) in rows.chunks_mut(stride).enumerate() {
            let line = &mut line[REACH..REACH + width];
            if i < REACH {
                if row > 0 {
                    words(line, &kept.above[plane][i * width..][..width]);
                }
            } else if first + i - REACH < end {
                words(
                    line,
                    &to.samples[(first + i - REACH) * to.stride..][..width],
                );
            }
        }
        let above = &mut kept.above[plane];
        above.clear();
        for i in 0..REACH {
            let row = &rows[(h + i) * stride + REACH..][..width];
            above.extend(row.iter().map(|of| S::of(i32::from(*of))));
        }
        for (block, way) in ways.iter().enumerate() {
            let Some((which, way)) = way else {
                continue;
            };
            let [primary, secondary] =
                cdef.strengths[*which][plane.min(1)].map(|of| i32::from(of) << more);
            let filter = match plane {
                0 => Taps::new(
                    way.luma(primary),
                    secondary,
                    cdef.damping + more,
                    way.direction,
                    primary,
                    more,
                ),
                _ => {
                    let direction = match [x, y] {
                        [1, 0] => [7, 0, 2, 4, 5, 6, 6, 6][way.direction],
                        [0, 1] => [1, 2, 2, 2, 3, 4, 6, 0][way.direction],
                        _ => way.direction,
                    };
                    Taps::new(
                        primary,
                        secondary,
                        cdef.damping + more - 1,
                        direction,
                        primary,
                        more,
                    )
                }
            };
            if filter.primary.strength == 0 && filter.secondary.strength == 0 {
                continue;
            }
            let to = (
                &mut to.samples[(first * to.stride + block * w)..],
                to.stride,
            );
            let from = (&rows[..], REACH * stride + REACH + block * w, stride);
            match w {
                8 => filter.applies::<S, 8>(to, from, h),
                _ => filter.applies::<S, 4>(to, from, h),
            }
        }
    }
}

fn words<S: Sample>(to: &mut [i16], from: &[S]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to = from.get() as i16;
    }
}

/// What luma says of a block: the direction of its lines, and how sure it is.
struct Way {
    direction: usize,
    variance: u32,
}

impl Way {
    /// The CDEF direction process of §7.15.2.
    fn of<S: Sample>(luma: &Plane<S>, more: u8, [x, y]: [usize; 2]) -> Way {
        let mut partial = [[0i16; 16]; 8];
        // Eight samples go to as many lines of a direction at once, or each pair of them to one of four.
        #[inline(always)]
        fn adds<const N: usize>(to: &mut [i16; 16], at: usize, of: [i16; N]) {
            let to: &mut [i16; N] = to[at..].first_chunk_mut().expect("lines of a block");
            for (to, of) in to.iter_mut().zip(of) {
                *to += of;
            }
        }
        for i in 0..8 {
            let samples = &luma.samples[(y + i) * luma.stride + x..];
            let samples: &[S; 8] = samples.first_chunk().expect("a block's row");
            let (mut row, mut back) = ([0; 8], [0; 8]);
            for (to, of) in row.iter_mut().zip(samples) {
                *to = (of.get() >> more) as i16 - 128;
            }
            for (to, of) in back.iter_mut().zip(row.iter().rev()) {
                *to = *of;
            }
            let pairs = |of: &[i16; 8]| [0, 2, 4, 6].map(|j| of[j] + of[j + 1]);
            adds(&mut partial[0], i, row);
            adds(&mut partial[1], i, pairs(&row));
            partial[2][i] = row.iter().sum();
            adds(&mut partial[3], i, pairs(&back));
            adds(&mut partial[4], i, back);
            adds(&mut partial[5], 3 - i / 2, row);
            adds(&mut partial[6], 0, row);
            adds(&mut partial[7], i / 2, row);
        }
        /// Div_Table: 840 over the samples of a line.
        const SHARES: [u32; 9] = [0, 840, 420, 280, 210, 168, 140, 120, 105];
        let square = |value: i16| (i32::from(value) * i32::from(value)) as u32;
        let costs: [u32; 8] = std::array::from_fn(|way| {
            let of = &partial[way];
            match way {
                2 | 6 => of[..8].iter().map(|v| square(*v)).sum::<u32>() * SHARES[8],
                0 | 4 => {
                    let pairs =
                        (0..7).map(|i| (square(of[i]) + square(of[14 - i])) * SHARES[i + 1]);
                    pairs.sum::<u32>() + square(of[7]) * SHARES[8]
                }
                _ => {
                    let whole = of[3..8].iter().map(|v| square(*v)).sum::<u32>() * SHARES[8];
                    let pairs =
                        (0..3).map(|j| (square(of[j]) + square(of[10 - j])) * SHARES[2 * j + 2]);
                    whole + pairs.sum::<u32>()
                }
            }
        });
        let mut direction = 0;
        for (way, cost) in costs.iter().enumerate() {
            if *cost > costs[direction] {
                direction = way;
            }
        }
        Way {
            direction,
            variance: (costs[direction] - costs[(direction + 4) & 7]) >> 10,
        }
    }

    /// Luma's primary strength, which is less where the direction is less sure.
    fn luma(&self, primary: i32) -> i32 {
        match (self.variance, self.variance >> 6) {
            (0, _) => 0,
            (_, 0) => (primary * 4 + 8) >> 4,
            (_, sure) => (primary * (4 + sure.ilog2().min(12) as i32) + 8) >> 4,
        }
    }
}

/// Cdef_Directions: the rows and columns of the two taps along a direction.
const DIRECTIONS: [[[isize; 2]; 2]; 8] = [
    [[-1, 1], [-2, 2]],
    [[0, 1], [-1, 2]],
    [[0, 1], [0, 2]],
    [[0, 1], [1, 2]],
    [[1, 1], [2, 2]],
    [[1, 0], [2, 1]],
    [[1, 0], [2, 0]],
    [[1, 0], [2, -1]],
];

/// The CDEF filter process of §7.15.3, of a block.
struct Taps {
    primary: Constraint,
    secondary: Constraint,
    direction: usize,
    weights: [i16; 2],
}

#[derive(Clone, Copy)]
struct Constraint {
    strength: u16,
    shift: u32,
}

impl Constraint {
    fn new(strength: i32, damping: u8) -> Constraint {
        let shift = match strength {
            0 => 0,
            _ => u32::from(damping).saturating_sub(strength.ilog2()),
        };
        let strength = strength as u16;
        Constraint { strength, shift }
    }

    /// constrain.
    #[inline(always)]
    fn of(self, difference: i16) -> i16 {
        let size = difference.unsigned_abs();
        let least = self.strength.saturating_sub(size >> self.shift).min(size) as i16;
        let sign = difference >> 15;
        (least ^ sign) - sign
    }
}

impl Taps {
    /// `stated` is the primary strength before luma's was made less.
    fn new(
        primary: i32,
        secondary: i32,
        damping: u8,
        direction: usize,
        stated: i32,
        more: u8,
    ) -> Taps {
        Taps {
            primary: Constraint::new(primary, damping),
            secondary: Constraint::new(secondary, damping),
            direction: if stated == 0 { 0 } else { direction },
            weights: if (primary >> more) & 1 == 1 {
                [3, 3]
            } else {
                [4, 2]
            },
        }
    }

    /// Filters a block of so many rows, whose first sample is at a place of the samples `from`. Both have a stride.
    fn applies<S: Sample, const W: usize>(
        &self,
        to: (&mut [S], usize),
        from: (&[i16], usize, usize),
        rows: usize,
    ) {
        match (self.primary.strength, self.secondary.strength) {
            (_, 0) => self.goes::<S, W, true, false>(to, from, rows),
            (0, _) => self.goes::<S, W, false, true>(to, from, rows),
            _ => self.goes::<S, W, true, true>(to, from, rows),
        }
    }

    /// What comes of one kind of taps alone is within the samples that it was made of.
    #[inline(never)]
    fn goes<S: Sample, const W: usize, const PRIMARY: bool, const SECONDARY: bool>(
        &self,
        (to, stride): (&mut [S], usize),
        (from, at, across): (&[i16], usize, usize),
        rows: usize,
    ) {
        let offset = |direction: usize, k: usize| {
            let [down, right] = DIRECTIONS[direction & 7][k];
            down * across as isize + right
        };
        let taps = [0, 1].map(|k| [0, 2, 6].map(|side| offset(self.direction + side, k)));
        for row in 0..rows {
            let at = at + row * across;
            let line = |offset: isize| -> &[i16; W] {
                let at = at.wrapping_add_signed(offset);
                from[at..].first_chunk().expect("two more on each side")
            };
            let here = line(0);
            let mut made = Made {
                sum: [0; W],
                least: *here,
                most: *here,
            };
            let is_both = PRIMARY && SECONDARY;
            for (k, [own, before, behind]) in taps.into_iter().enumerate() {
                if PRIMARY {
                    for of in [own, -own] {
                        made.takes(here, line(of), self.primary, self.weights[k], is_both);
                    }
                }
                if SECONDARY {
                    for of in [before, -before, behind, -behind] {
                        made.takes(here, line(of), self.secondary, 2 - k as i16, is_both);
                    }
                }
            }
            let Made { sum, least, most } = made;
            let line = to[row * stride..].first_chunk_mut::<W>();
            let line = line.expect("a row of the block");
            for x in 0..W {
                let mut made = here[x] + ((8 + sum[x] + (sum[x] >> 15)) >> 4);
                if is_both {
                    made = made.max(least[x]).min(most[x]);
                }
                line[x] = S::of(i32::from(made));
            }
        }
    }
}

/// What the taps make of a row, and between which samples that is.
struct Made<const W: usize> {
    sum: [i16; W],
    least: [i16; W],
    most: [i16; W],
}

impl<const W: usize> Made<W> {
    #[inline(always)]
    fn takes(
        &mut self,
        here: &[i16; W],
        of: &[i16; W],
        by: Constraint,
        weight: i16,
        is_both: bool,
    ) {
        for x in 0..W {
            self.sum[x] += weight * by.of(of[x].wrapping_sub(here[x]));
        }
        if is_both {
            for x in 0..W {
                self.least[x] = (self.least[x] as u16).min(of[x] as u16) as i16;
                self.most[x] = self.most[x].max(of[x]);
            }
        }
    }
}
