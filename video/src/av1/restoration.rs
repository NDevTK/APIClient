//! Loop restoration (AV1 §7.17 "Loop restoration process"): the Wiener and the self guided filter, over stripes of a plane.
//!
//! A stripe is 64 rows of luma, the first one 56, and reads two rows of the ones around it as they were before CDEF: `Edges`
//! keeps those. The planes are filtered in their place.

use super::blocks::{Blocks, Restored};
use super::header::Header;
use super::superres::Scale;
use crate::{Plane, Sample};

/// How far a filter reads beyond a sample.
const REACH: usize = 3;

/// The rows of a plane's stripes that lie at the bounds between them, before CDEF and as wide as the frame is shown.
#[derive(Default)]
pub struct Edges<S> {
    /// Two rows before each bound and two behind it.
    rows: Vec<S>,
    width: usize,
    count: usize,
}

/// Where the first bound between a plane's stripes is, and how far one is from the next.
fn stripes(halves: u8) -> (usize, usize) {
    (56 >> halves, 64 >> halves)
}

impl<S: Sample> Edges<S> {
    pub fn begins(&mut self) {
        self.rows.clear();
        self.count = 0;
    }

    /// Those of a plane of this width and height, whose rows change no more but for CDEF up to one behind `ready`.
    pub fn goes_on(
        &mut self,
        plane: &Plane<S>,
        [width, height]: [usize; 2],
        halves: u8,
        ready: usize,
        scale: Option<Scale>,
        most: i32,
    ) {
        let (first, every) = stripes(halves);
        self.width = width;
        loop {
            let bound = first + self.count * every;
            if bound >= height || bound > ready {
                return;
            }
            for y in bound - 2..bound + 2 {
                let from = &plane.samples[y.min(height - 1) * plane.stride..][..plane.stride];
                let at = self.rows.len();
                self.rows.resize(at + width, S::default());
                match &scale {
                    Some(scale) => scale.row(from, &mut self.rows[at..], most),
                    None => self.rows[at..].copy_from_slice(&from[..width]),
                }
            }
            self.count += 1;
        }
    }

    /// The row `i` of the four at a bound.
    fn row(&self, bound: usize, i: usize) -> &[S] {
        &self.rows[(bound * 4 + i) * self.width..][..self.width]
    }
}

/// A stripe at work: its rows with `REACH` more on each side, as the filters read them.
#[derive(Default)]
pub struct Stripe<S> {
    samples: Vec<S>,
    stride: usize,
    /// Its rows in the plane.
    first: usize,
    count: usize,
    scratch: Box<SelfGuided>,
}

impl<S: Sample> Stripe<S> {
    /// How many a plane of a height has.
    pub fn count(height: usize, halves: u8) -> usize {
        let (first, every) = stripes(halves);
        1 + height.saturating_sub(first).div_ceil(every)
    }

    /// Reads the stripe of a number, of a plane of this width and height.
    pub fn read(
        &mut self,
        plane: &Plane<S>,
        [width, height]: [usize; 2],
        edges: &Edges<S>,
        halves: u8,
        number: usize,
    ) {
        let (first, every) = stripes(halves);
        let end = (first + number * every).min(height);
        self.first = (first + number * every).saturating_sub(every);
        self.count = end - self.first;
        self.stride = width + 2 * REACH;
        self.samples.clear();
        for i in 0..self.count + 2 * REACH {
            let row = if i < REACH && number > 0 {
                edges.row(number - 1, i.saturating_sub(1))
            } else if i >= REACH + self.count && end < height {
                edges.row(
                    number,
                    2 + (i - REACH - self.count).min(1).min(height - 1 - end),
                )
            } else {
                let y = (self.first + i)
                    .saturating_sub(REACH)
                    .clamp(self.first, end - 1);
                &plane.samples[y * plane.stride..][..width]
            };
            self.samples.extend([row[0]; REACH]);
            self.samples.extend_from_slice(row);
            self.samples.extend([row[width - 1]; REACH]);
        }
    }

    /// Filters the part of the stripe that is in a column of the plane's units.
    pub fn filter(
        &mut self,
        to: &mut Plane<S>,
        (width, depth): (usize, u8),
        blocks: &Blocks,
        header: &Header,
        [plane, column]: [usize; 2],
        halves: u8,
    ) {
        let Some(restoration) = &header.restoration[plane] else {
            return;
        };
        let [across, down] = blocks.restored_across[plane];
        let row = ((self.first + (8 >> halves)) / restoration.unit).min(down - 1);
        let from = column * restoration.unit;
        let end = if column + 1 == across {
            width
        } else {
            from + restoration.unit
        };
        let part = Part {
            samples: &self.samples[from..],
            stride: self.stride,
            w: end - from,
            h: self.count,
            depth,
        };
        let stride = to.stride;
        let to = &mut to.samples[self.first * stride + from..];
        match blocks.restored[plane][row * across + column] {
            Restored::Not => (),
            Restored::Wiener(coefficients) => part.wiener(to, stride, coefficients),
            Restored::SelfGuided { set, weights } => {
                self.scratch
                    .filter(&part, to, stride, usize::from(set), weights);
            }
        }
    }
}

/// The samples of a unit in a stripe, which begin `REACH` before the unit's own on both sides.
struct Part<'a, S> {
    samples: &'a [S],
    stride: usize,
    w: usize,
    h: usize,
    depth: u8,
}

impl<S: Sample> Part<'_, S> {
    /// The Wiener filter process of §7.17.4.
    fn wiener(&self, to: &mut [S], stride: usize, coefficients: [[i8; 3]; 2]) {
        // The Wiener coefficient process of §7.17.5.
        let [down, across] = coefficients.map(|of| {
            let [a, b, c] = of.map(i32::from);
            [a, b, c, 128 - 2 * (a + b + c), c, b, a]
        });
        let depth = u32::from(self.depth);
        let first = if depth == 12 { 5 } else { 3 };
        let last = 14 - first;
        let offset = 1 << (depth + 7 - first - 1);
        let limit = (1 << (depth + 8 - first)) - 1;
        let most = (1 << depth) - 1;
        let mut lines: Vec<i32> = Vec::with_capacity(self.w * (self.h + 6));
        for row in self.samples.chunks(self.stride).take(self.h + 6) {
            lines.extend(row.windows(7).take(self.w).map(|from| {
                let sum: i32 = from.iter().zip(across).map(|(s, tap)| s.get() * tap).sum();
                ((sum + (1 << (first - 1))) >> first).clamp(-offset, limit - offset)
            }));
        }
        for (y, to) in to.chunks_mut(stride).take(self.h).enumerate() {
            let lines = &lines[y * self.w..];
            for (x, to) in to[..self.w].iter_mut().enumerate() {
                let sum: i32 = down
                    .iter()
                    .enumerate()
                    .map(|(t, tap)| lines[t * self.w + x] * tap)
                    .sum();
                *to = S::of(((sum + (1 << (last - 1))) >> last).clamp(0, most));
            }
        }
    }
}

/// Sgr_Params: the reach and the strength of the two passes.
#[rustfmt::skip]
const SETS: [[u32; 4]; 16] = [
    [2, 12, 1, 4], [2, 15, 1, 6], [2, 18, 1, 8], [2, 21, 1, 9], [2, 24, 1, 10], [2, 29, 1, 11], [2, 36, 1, 12], [2, 45, 1, 13],
    [2, 56, 1, 14], [2, 68, 1, 15], [0, 0, 1, 5], [0, 0, 1, 8], [0, 0, 1, 11], [0, 0, 1, 14], [2, 30, 0, 0], [2, 75, 0, 0],
];

/// The self guided filter process of §7.17.2, with what its passes make.
#[derive(Default)]
struct SelfGuided {
    /// The sums of samples and of their squares along the rows, then A and B, each with one more on every side.
    sums: Vec<[u32; 2]>,
    boxes: Vec<[u32; 2]>,
    filtered: [Vec<i32>; 2],
}

impl SelfGuided {
    fn filter<S: Sample>(
        &mut self,
        of: &Part<S>,
        to: &mut [S],
        stride: usize,
        set: usize,
        weights: [i8; 2],
    ) {
        for pass in 0..2 {
            let [reach, strength] = [SETS[set][pass * 2], SETS[set][pass * 2 + 1]];
            if reach > 0 {
                self.boxes(of, reach as usize, strength, pass);
                self.pass(of, pass);
            }
        }
        let [first, own] = weights.map(i32::from);
        let second = 128 - first - own;
        let most = (1 << of.depth) - 1;
        for (y, to) in to.chunks_mut(stride).take(of.h).enumerate() {
            let from = &of.samples[(y + REACH) * of.stride + REACH..];
            for (x, to) in to[..of.w].iter_mut().enumerate() {
                let sample = from[x].get() << 4;
                let of_pass = |pass: usize| match SETS[set][pass * 2] {
                    0 => sample,
                    _ => self.filtered[pass][y * of.w + x],
                };
                let sum = own * sample + first * of_pass(0) + second * of_pass(1);
                *to = S::of(((sum + (1 << 10)) >> 11).clamp(0, most));
            }
        }
    }

    /// The first part of the box filter process of §7.17.3: A and B.
    fn boxes<S: Sample>(&mut self, of: &Part<S>, reach: usize, strength: u32, pass: usize) {
        let side = 2 * reach + 1;
        let n = (side * side) as u32;
        let scale = ((1 << 20) + n * n * strength / 2) / (n * n * strength);
        let share = ((1 << 12) + n / 2) / n;
        let more = u32::from(of.depth) - 8;
        let round = |value: u32, by: u32| (value + ((1 << by) >> 1)) >> by;
        let across = of.w + 2;
        self.sums.clear();
        let from = REACH - 1 - reach;
        for row in of
            .samples
            .chunks(of.stride)
            .skip(from)
            .take(of.h + 2 + 2 * reach)
        {
            self.sums
                .extend(row[from..].windows(side).take(across).map(|samples| {
                    samples.iter().fold([0; 2], |[sum, squares], sample| {
                        let sample = sample.get() as u32;
                        [sum + sample, squares + sample * sample]
                    })
                }));
        }
        self.boxes.clear();
        self.boxes.resize(across * (of.h + 2), [0; 2]);
        for (y, to) in self.boxes.chunks_mut(across).enumerate() {
            // The first pass reads every other row, from the one before the first on.
            if pass == 0 && y % 2 == 1 {
                continue;
            }
            for (x, to) in to.iter_mut().enumerate() {
                let (mut b, mut a) = (0, 0);
                for row in 0..side {
                    let [sum, squares] = self.sums[(y + row) * across + x];
                    b += sum;
                    a += squares;
                }
                let d = round(b, more);
                let p = (round(a, 2 * more) * n).saturating_sub(d * d);
                let z = (u64::from(p) * u64::from(scale) + (1 << 19)) >> 20;
                let a2 = match z as u32 {
                    0 => 1,
                    255.. => 256,
                    z => ((z << 8) + z / 2) / (z + 1),
                };
                *to = [a2, round((256 - a2) * b * share, 12)];
            }
        }
    }

    /// Its second part: a pass's samples, with four more bits.
    fn pass<S: Sample>(&mut self, of: &Part<S>, pass: usize) {
        let across = of.w + 2;
        let made = &mut self.filtered[pass];
        made.clear();
        for y in 0..of.h {
            let samples = &of.samples[(y + REACH) * of.stride + REACH..][..of.w];
            let rows: [&[[u32; 2]]; 3] =
                std::array::from_fn(|i| &self.boxes[(y + i) * across..][..across]);
            let shift = if pass == 0 && y % 2 == 1 { 8 } else { 9 };
            made.extend(samples.iter().enumerate().map(|(x, sample)| {
                let sum = |row: &[[u32; 2]], side: u32, middle: u32| {
                    let of = &row[x..x + 3];
                    std::array::from_fn(|i| (of[0][i] + of[2][i]) * side + of[1][i] * middle)
                };
                let sums: [[u32; 2]; 3] = match (pass, y % 2) {
                    (0, 0) => [sum(rows[0], 5, 6), [0; 2], sum(rows[2], 5, 6)],
                    (0, _) => [[0; 2], sum(rows[1], 5, 6), [0; 2]],
                    _ => [sum(rows[0], 3, 4), sum(rows[1], 4, 4), sum(rows[2], 3, 4)],
                };
                let [a, b]: [u32; 2] = std::array::from_fn(|i| sums.iter().map(|sum| sum[i]).sum());
                let value = a * sample.get() as u32 + b;
                ((value + (1 << (shift - 1))) >> shift) as i32
            }));
        }
    }
}
