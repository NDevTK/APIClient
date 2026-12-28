//! The constrained directional enhancement filter (AV1 §7.15 "CDEF process"), over blocks of eight by eight samples of luma.
//!
//! It goes over the frame in its place, by rows of blocks. What a row reads of the samples before they were filtered is copied
//! first: its own rows, and the two before it, which the last row of blocks kept.

use super::header::Header;
use super::picture::Picture;
use super::sequence::Sequence;

/// Samples a tap reaches beyond a block.
const REACH: usize = 2;
/// A sample that is not there, which no tap counts.
const NONE: u16 = u16::MAX;

/// What a row of blocks leaves for the next one.
#[derive(Default)]
pub struct Kept {
    /// Each plane's last two rows as they were.
    above: [Vec<u16>; 3],
    /// A plane's rows of a row of blocks, as they were, with `REACH` more on each side.
    rows: Vec<u16>,
}

/// Filters the row of blocks that begins at a unit's row, and gives how many blocks it has.
pub fn row(
    picture: &mut Picture,
    of: &Sequence,
    header: &Header,
    kept: &mut Kept,
    row: usize,
) -> usize {
    let Some(cdef) = &header.cdef else {
        return 0;
    };
    let across = picture.across / 2;
    let depth = of.color.depth;
    let more = depth - 8;
    // Each block's strengths and direction, from luma as it was.
    let ways: Vec<Option<(usize, Way)>> = (0..across)
        .map(|block| {
            let which = picture.cdef[row / 16 * picture.cdef_across + block / 8]?;
            let units = [row, row + 1].map(|row| {
                let units = &picture.units[row * picture.across + block * 2..][..2];
                units.iter().all(|unit| unit.skips)
            });
            (units != [true; 2]).then(|| {
                (
                    usize::from(which),
                    Way::of(picture, more, [block * 8, row * 4]),
                )
            })
        })
        .collect();
    for plane in 0..picture.planes.len() {
        let [x, y] = if plane > 0 {
            of.color.subsampling
        } else {
            [0, 0]
        };
        let (w, h) = (8usize >> x, 8usize >> y);
        let to = &mut picture.planes[plane];
        let width = across * w;
        let first = (row * 4) >> y;
        let end = (picture.down * 4) >> y;
        // The rows as they were, from two above the blocks to two below them.
        let stride = width + 2 * REACH;
        let rows = &mut kept.rows;
        rows.clear();
        rows.resize(stride * (h + 2 * REACH), NONE);
        for (i, line) in rows.chunks_mut(stride).enumerate() {
            let line = &mut line[REACH..REACH + width];
            if i < REACH {
                if row > 0 {
                    line.copy_from_slice(&kept.above[plane][i * width..][..width]);
                }
            } else if first + i - REACH < end {
                line.copy_from_slice(&to.row(first + i - REACH)[..width]);
            }
        }
        let above = &mut kept.above[plane];
        above.clear();
        for i in 0..REACH {
            above.extend_from_slice(&rows[(h + i) * stride + REACH..][..width]);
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
            for i in 0..h {
                let line = &mut to.samples[(first + i) * to.stride + block * w..][..w];
                let at = (REACH + i) * stride + REACH + block * w;
                filter.apply(line, rows, at, stride);
            }
        }
    }
    across
}

/// What luma says of a block: the direction of its lines, and how sure it is.
struct Way {
    direction: usize,
    variance: u32,
}

impl Way {
    /// The CDEF direction process of §7.15.2.
    fn of(picture: &Picture, more: u8, [x, y]: [usize; 2]) -> Way {
        let mut partial = [[0i32; 15]; 8];
        for i in 0..8 {
            let row = &picture.planes[0].row(y + i)[x..x + 8];
            for (j, sample) in row.iter().enumerate() {
                let value = i32::from(sample >> more) - 128;
                partial[0][i + j] += value;
                partial[1][i + j / 2] += value;
                partial[2][i] += value;
                partial[3][3 + i - j / 2] += value;
                partial[4][7 + i - j] += value;
                partial[5][3 - i / 2 + j] += value;
                partial[6][j] += value;
                partial[7][i / 2 + j] += value;
            }
        }
        /// Div_Table: 840 over the samples of a line.
        const SHARES: [u32; 9] = [0, 840, 420, 280, 210, 168, 140, 120, 105];
        let square = |value: i32| (value * value) as u32;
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
    weights: [i32; 2],
}

#[derive(Clone, Copy)]
struct Constraint {
    strength: i32,
    shift: u32,
}

impl Constraint {
    fn new(strength: i32, damping: u8) -> Constraint {
        let shift = match strength {
            0 => 0,
            _ => u32::from(damping).saturating_sub(strength.ilog2()),
        };
        Constraint { strength, shift }
    }

    /// constrain.
    #[inline]
    fn of(self, difference: i32) -> i32 {
        let size = difference.abs();
        let least = (self.strength - (size >> self.shift)).max(0).min(size);
        if difference < 0 { -least } else { least }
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

    /// Filters a line of a block, whose first sample is at `at` of the samples `from`.
    #[inline]
    fn apply(&self, line: &mut [u16], from: &[u16], at: usize, stride: usize) {
        for (j, to) in line.iter_mut().enumerate() {
            let here = i32::from(from[at + j]);
            let (mut sum, mut least, mut most) = (0, here, here);
            let mut tap = |direction: usize, k: usize, by: Constraint, weight: i32| {
                let [down, right] = DIRECTIONS[direction & 7][k];
                let offset = down * stride as isize + right;
                for offset in [offset, -offset] {
                    let sample = from[(at + j).wrapping_add_signed(offset)];
                    if sample == NONE {
                        continue;
                    }
                    let sample = i32::from(sample);
                    sum += weight * by.of(sample - here);
                    least = least.min(sample);
                    most = most.max(sample);
                }
            };
            for k in 0..2 {
                tap(self.direction, k, self.primary, self.weights[k]);
                for side in [2, 6] {
                    tap(self.direction + side, k, self.secondary, 2 - k as i32);
                }
            }
            *to = (here + ((8 + sum - i32::from(sum < 0)) >> 4)).clamp(least, most) as u16;
        }
    }
}
