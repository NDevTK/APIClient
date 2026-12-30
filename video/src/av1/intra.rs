//! Intra prediction (AV1 §7.11.2 "Intra prediction process"), and that of chroma from luma (§7.11.5).

use super::size::Size;
use crate::{Plane, Sample};

/// The intra modes, by the numbers of §6.10.7 "Intra frame mode info semantics".
pub const DC: u8 = 0;
pub const VERTICAL: u8 = 1;
pub const HORIZONTAL: u8 = 2;
const LAST_DIRECTIONAL: u8 = 8;
pub const SMOOTH: u8 = 9;
pub const SMOOTH_VERTICAL: u8 = 10;
pub const SMOOTH_HORIZONTAL: u8 = 11;
const PAETH: u8 = 12;
pub const FROM_LUMA: u8 = 13;

pub fn is_directional(mode: u8) -> bool {
    (VERTICAL..=LAST_DIRECTIONAL).contains(&mode)
}

pub fn is_smooth(mode: u8) -> bool {
    (SMOOTH..=SMOOTH_HORIZONTAL).contains(&mode)
}

/// Mode_To_Angle, of the directional modes.
const ANGLES: [i32; 8] = [90, 180, 45, 135, 113, 157, 203, 67];

/// Dr_Intra_Derivative, by the angle.
#[rustfmt::skip]
const DERIVATIVES: [u16; 90] = [
    0, 0, 0, 1023, 0, 0, 547, 0, 0, 372, 0, 0, 0, 0, 273, 0, 0, 215, 0, 0, 178, 0, 0, 151, 0, 0, 132, 0, 0, 116, 0, 0, 102, 0,
    0, 0, 90, 0, 0, 80, 0, 0, 71, 0, 0, 64, 0, 0, 57, 0, 0, 51, 0, 0, 45, 0, 0, 0, 40, 0, 0, 35, 0, 0, 31, 0, 0, 27, 0, 0, 23,
    0, 0, 19, 0, 0, 15, 0, 0, 0, 0, 11, 0, 0, 7, 0, 0, 3, 0, 0,
];

/// Sm_Weights_Tx_4x4 to 64x64, one behind the other: those of a side of n begin at n - 4.
#[rustfmt::skip]
const SMOOTH_WEIGHTS: [u8; 124] = [
    255, 149, 85, 64,
    255, 197, 146, 105, 73, 50, 37, 32,
    255, 225, 196, 170, 145, 123, 102, 84, 68, 54, 43, 33, 26, 20, 17, 16,
    255, 240, 225, 210, 196, 182, 169, 157, 145, 133, 122, 111, 101, 92, 83, 74, 66, 59, 52, 45, 39, 34, 29, 25, 21, 17, 14,
    12, 10, 9, 8, 8,
    255, 248, 240, 233, 225, 218, 210, 203, 196, 189, 182, 176, 169, 163, 156, 150, 144, 138, 133, 127, 121, 116, 111, 106,
    101, 96, 91, 86, 82, 77, 73, 69, 65, 61, 57, 54, 50, 47, 44, 41, 38, 35, 32, 29, 27, 25, 22, 20, 18, 16, 15, 13, 12, 10, 9,
    8, 7, 6, 6, 5, 5, 4, 4, 4,
];

/// Intra_Filter_Taps.
#[rustfmt::skip]
const FILTER_TAPS: [[[i8; 7]; 8]; 5] = [
    [
        [-6, 10, 0, 0, 0, 12, 0], [-5, 2, 10, 0, 0, 9, 0], [-3, 1, 1, 10, 0, 7, 0], [-3, 1, 1, 2, 10, 5, 0],
        [-4, 6, 0, 0, 0, 2, 12], [-3, 2, 6, 0, 0, 2, 9], [-3, 2, 2, 6, 0, 2, 7], [-3, 1, 2, 2, 6, 3, 5],
    ],
    [
        [-10, 16, 0, 0, 0, 10, 0], [-6, 0, 16, 0, 0, 6, 0], [-4, 0, 0, 16, 0, 4, 0], [-2, 0, 0, 0, 16, 2, 0],
        [-10, 16, 0, 0, 0, 0, 10], [-6, 0, 16, 0, 0, 0, 6], [-4, 0, 0, 16, 0, 0, 4], [-2, 0, 0, 0, 16, 0, 2],
    ],
    [
        [-8, 8, 0, 0, 0, 16, 0], [-8, 0, 8, 0, 0, 16, 0], [-8, 0, 0, 8, 0, 16, 0], [-8, 0, 0, 0, 8, 16, 0],
        [-4, 4, 0, 0, 0, 0, 16], [-4, 0, 4, 0, 0, 0, 16], [-4, 0, 0, 4, 0, 0, 16], [-4, 0, 0, 0, 4, 0, 16],
    ],
    [
        [-2, 8, 0, 0, 0, 10, 0], [-1, 3, 8, 0, 0, 6, 0], [-1, 2, 3, 8, 0, 4, 0], [0, 1, 2, 3, 8, 2, 0],
        [-1, 4, 0, 0, 0, 3, 10], [-1, 3, 4, 0, 0, 4, 6], [-1, 2, 3, 4, 0, 4, 4], [-1, 2, 2, 3, 4, 3, 3],
    ],
    [
        [-12, 14, 0, 0, 0, 14, 0], [-10, 0, 14, 0, 0, 12, 0], [-9, 0, 0, 14, 0, 11, 0], [-8, 0, 0, 0, 14, 10, 0],
        [-10, 12, 0, 0, 0, 0, 14], [-9, 1, 12, 0, 0, 0, 12], [-8, 0, 0, 12, 0, 1, 11], [-7, 0, 0, 1, 12, 1, 9],
    ],
];

/// How a transform block is predicted.
#[derive(Clone, Copy, Debug)]
pub enum How {
    /// A mode, and AngleDeltaY or AngleDeltaUV.
    Mode(u8, i32),
    /// The recursive filter, by filter_intra_mode.
    Filter(usize),
}

/// What is around a transform block.
#[derive(Clone, Copy, Debug)]
pub struct Around<'a, S> {
    pub has_left: bool,
    /// The whole row above it, where there is one: where a filter went over it since, as it was before that.
    pub above: Option<&'a [S]>,
    pub has_above_right: bool,
    pub has_below_left: bool,
    /// The last column of the plane that there are samples of, and how many rows below the block's first: maxX, and maxY from there.
    pub last: [usize; 2],
    /// enable_intra_edge_filter, with whether a neighbour is predicted by a smooth mode.
    pub edge_filter: Option<bool>,
}

/// AboveRow or LeftCol: the samples along an edge from the corner on, which has the index -1. Upsampled, the corner has -2.
struct Edge([u16; EDGE]);

const CORNER: usize = 16;
const EDGE: usize = CORNER + 2 * 64 + 16;

impl Edge {
    fn from(&self, i: usize) -> &[u16] {
        &self.0[CORNER + i..]
    }

    fn corner(&self) -> i32 {
        i32::from(self.0[CORNER - 1])
    }

    /// The sample between the one at `base` and the next, `shift` 32nds behind it.
    #[inline]
    fn between(&self, base: i32, shift: i32) -> u16 {
        let at = (CORNER as i32 + base) as usize;
        let [a, b] = [self.0[at], self.0[at + 1]].map(i32::from);
        ((a * (32 - shift) + b * shift + 16) >> 5) as u16
    }

    /// The intra edge filter process of §7.11.2.12, over `count` samples from the corner on.
    fn filter(&mut self, count: usize, strength: usize) {
        const KERNELS: [[u32; 5]; 3] = [[0, 4, 8, 4, 0], [0, 5, 6, 5, 0], [2, 4, 4, 4, 2]];
        let Some(kernel) = strength.checked_sub(1).map(|i| KERNELS[i]) else {
            return;
        };
        let edge = self.0;
        for i in 1..count {
            let mut sum = 8;
            for (j, tap) in kernel.into_iter().enumerate() {
                let k = (i + j).saturating_sub(2).min(count - 1);
                sum += tap * u32::from(edge[CORNER - 1 + k]);
            }
            self.0[CORNER - 1 + i] = (sum >> 4) as u16;
        }
    }

    /// The intra edge upsample process of §7.11.2.11, over `count` samples behind the corner.
    fn upsample(&mut self, count: usize, most: i32) {
        let mut dup = [0i32; 64 + 3];
        for (i, to) in dup[..count + 3].iter_mut().enumerate() {
            *to = i32::from(self.0[CORNER - 2 + i.clamp(1, count + 1)]);
        }
        self.0[CORNER - 2] = dup[0] as u16;
        for i in 0..count {
            let sum = 9 * (dup[i + 1] + dup[i + 2]) - dup[i] - dup[i + 3];
            self.0[CORNER + 2 * i - 1] = ((sum + 8) >> 4).clamp(0, most) as u16;
            self.0[CORNER + 2 * i] = dup[i + 2] as u16;
        }
    }
}

/// Predicts a block of `size` at a column of a plane, whose samples have `depth` bits and whose rows are given from the block's first on.
pub fn predict<S: Sample>(
    samples: &mut [S],
    stride: usize,
    depth: u8,
    x: usize,
    size: Size,
    how: How,
    around: &Around<S>,
) {
    let [w, h] = size.samples();
    let (mut above, mut left) = (Edge([0; EDGE]), Edge([0; EDGE]));
    let half = 1u16 << (depth - 1);
    let word = |of: S| of.get() as u16;
    let to = &mut above.0[CORNER..CORNER + w + h];
    match (around.above, around.has_left) {
        (None, true) => to.fill(word(samples[x - 1])),
        (None, false) => to.fill(half - 1),
        (Some(row), _) => {
            let there = if around.has_above_right { 2 * w } else { w };
            let there = there.min(w + h).min(around.last[0] + 1 - x);
            for (to, from) in to.iter_mut().zip(&row[x..x + there]) {
                *to = word(*from);
            }
            let last = to[there - 1];
            to[there..].fill(last);
        }
    }
    let to = &mut left.0[CORNER..CORNER + w + h];
    match (around.has_left, around.above) {
        (false, Some(row)) => to.fill(word(row[x])),
        (false, None) => to.fill(half + 1),
        (true, _) => {
            let there = if around.has_below_left { 2 * h } else { h };
            let there = there.min(w + h).min(around.last[1] + 1);
            for (i, to) in to[..there].iter_mut().enumerate() {
                *to = word(samples[x - 1 + i * stride]);
            }
            let last = to[there - 1];
            to[there..].fill(last);
        }
    }
    let corner = match (around.above, around.has_left) {
        (Some(row), true) => word(row[x - 1]),
        (Some(row), false) => word(row[x]),
        (None, true) => word(samples[x - 1]),
        (None, false) => half,
    };
    above.0[CORNER - 1] = corner;
    left.0[CORNER - 1] = corner;
    let into = Into {
        samples: &mut samples[x..],
        stride,
        w,
        h,
    };
    let most = (1 << depth) - 1;
    match how {
        How::Filter(mode) => recursive(into, &above, &left, &FILTER_TAPS[mode], most),
        How::Mode(mode, delta) if is_directional(mode) => {
            let angle = ANGLES[usize::from(mode - VERTICAL)] + 3 * delta;
            directional(into, above, left, angle, x, around, most);
        }
        How::Mode(DC, _) => {
            let sum = |of: &Edge, n: usize| -> u32 {
                of.from(0)[..n].iter().map(|s| u32::from(*s)).sum()
            };
            let value = match (around.has_left, around.above.is_some()) {
                (true, true) => {
                    let sum = sum(&left, h) + sum(&above, w);
                    let count = (w + h) as u32;
                    (sum + count / 2) / count
                }
                (true, false) => (sum(&left, h) + h as u32 / 2) / h as u32,
                (false, true) => (sum(&above, w) + w as u32 / 2) / w as u32,
                (false, false) => u32::from(half),
            };
            into.rows()
                .for_each(|(_, row)| row.fill(S::of(value as i32)));
        }
        How::Mode(PAETH, _) => paeth(into, &above, &left),
        How::Mode(mode, _) => smooth(into, &above, &left, mode),
    }
}

/// Where a prediction is written.
struct Into<'a, S> {
    samples: &'a mut [S],
    stride: usize,
    w: usize,
    h: usize,
}

impl<'a, S> Into<'a, S> {
    fn rows(self) -> impl Iterator<Item = (usize, &'a mut [S])> {
        let w = self.w;
        let rows = self.samples.chunks_mut(self.stride).take(self.h);
        rows.map(move |row| &mut row[..w]).enumerate()
    }
}

/// §7.11.2.2 "Basic intra prediction process".
fn paeth<S: Sample>(into: Into<S>, above: &Edge, left: &Edge) {
    let corner = above.corner();
    for (i, row) in into.rows() {
        let beside = i32::from(left.from(0)[i]);
        for (to, over) in row.iter_mut().zip(above.from(0)) {
            let over = i32::from(*over);
            let base = over + beside - corner;
            let [to_left, to_above, to_corner] = [beside, over, corner].map(|of| (base - of).abs());
            let nearest = if to_left <= to_above && to_left <= to_corner {
                beside
            } else if to_above <= to_corner {
                over
            } else {
                corner
            };
            *to = S::of(nearest);
        }
    }
}

/// §7.11.2.6 "Smooth intra prediction process".
fn smooth<S: Sample>(into: Into<S>, above: &Edge, left: &Edge, mode: u8) {
    let (w, h) = (into.w, into.h);
    let (across, down) = (&SMOOTH_WEIGHTS[w - 4..][..w], &SMOOTH_WEIGHTS[h - 4..][..h]);
    let (above, left) = (above.from(0), left.from(0));
    let (right, below) = (u32::from(above[w - 1]), u32::from(left[h - 1]));
    let mix = |weight: u8, a: u16, b: u32| {
        let weight = u32::from(weight);
        weight * u32::from(a) + (256 - weight) * b
    };
    for (i, row) in into.rows() {
        for (j, to) in row.iter_mut().enumerate() {
            let of = match mode {
                SMOOTH => {
                    (mix(down[i], above[j], below) + mix(across[j], left[i], right) + 256) >> 9
                }
                SMOOTH_VERTICAL => (mix(down[i], above[j], below) + 128) >> 8,
                _ => (mix(across[j], left[i], right) + 128) >> 8,
            };
            *to = S::of(of as i32);
        }
    }
}

/// §7.11.2.3 "Recursive intra prediction process".
fn recursive<S: Sample>(into: Into<S>, above: &Edge, left: &Edge, taps: &[[i8; 7]; 8], most: i32) {
    // The prediction with the edges around it: a row above it, and a sample before each row.
    let (w, h) = (into.w, into.h);
    let mut made = [[0u16; 33]; 33];
    made[0][..=w].copy_from_slice(&above.0[CORNER - 1..CORNER + w]);
    for (i, row) in made[1..=h].iter_mut().enumerate() {
        row[0] = left.from(0)[i];
    }
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(4) {
            let over = &made[y][x..x + 5];
            let from = [
                over[0],
                over[1],
                over[2],
                over[3],
                over[4],
                made[y + 1][x],
                made[y + 2][x],
            ];
            for (i, taps) in taps.iter().enumerate() {
                let sum: i32 = taps
                    .iter()
                    .zip(from)
                    .map(|(t, s)| i32::from(*t) * i32::from(s))
                    .sum();
                // Round2Signed.
                let value = ((sum.abs() + 8) >> 4) * sum.signum();
                made[y + 1 + i / 4][x + 1 + i % 4] = value.clamp(0, most) as u16;
            }
        }
    }
    for (i, row) in into.rows() {
        copies(row, &made[i + 1][1..=w]);
    }
}

fn copies<S: Sample>(to: &mut [S], from: &[u16]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to = S::of(i32::from(*from));
    }
}

/// §7.11.2.9 "Intra edge filter strength selection process".
fn strength(sides: usize, is_smooth: bool, angle: i32) -> usize {
    let d = angle.abs();
    let over = |bounds: &[(i32, usize)]| {
        let fits = bounds.iter().rev().find(|(least, _)| d >= *least);
        fits.map_or(0, |(_, strength)| *strength)
    };
    match (is_smooth, sides) {
        (false, ..=8) => over(&[(56, 1)]),
        (false, ..=16) => over(&[(40, 1)]),
        (false, ..=24) => over(&[(8, 1), (16, 2), (32, 3)]),
        (false, ..=32) => over(&[(0, 1), (4, 2), (32, 3)]),
        (true, ..=8) => over(&[(40, 1), (64, 2)]),
        (true, ..=16) => over(&[(20, 1), (48, 2)]),
        (true, ..=24) => over(&[(4, 3)]),
        _ => 3,
    }
}

/// §7.11.2.10 "Intra edge upsample selection process".
fn is_upsampled(sides: usize, is_smooth: bool, angle: i32) -> bool {
    angle != 0 && angle.abs() < 40 && sides <= if is_smooth { 8 } else { 16 }
}

/// §7.11.2.4 "Directional intra prediction process".
fn directional<S: Sample>(
    into: Into<S>,
    mut above: Edge,
    mut left: Edge,
    angle: i32,
    x: usize,
    around: &Around<S>,
    most: i32,
) {
    let (w, h) = (into.w, into.h);
    if angle == 90 {
        return into
            .rows()
            .for_each(|(_, row)| copies(row, &above.from(0)[..w]));
    }
    if angle == 180 {
        let word = |i: usize| S::of(i32::from(left.from(0)[i]));
        return into.rows().for_each(|(i, row)| row.fill(word(i)));
    }
    let (mut up_above, mut up_left) = (0, 0);
    if let Some(is_smooth) = around.edge_filter {
        let sides = w + h;
        if angle > 90 && angle < 180 && sides >= 24 {
            let [a, b] = [left.from(0)[0], above.from(0)[0]].map(i32::from);
            let corner = (a * 5 + above.corner() * 6 + b * 5 + 8) >> 4;
            above.0[CORNER - 1] = corner as u16;
            left.0[CORNER - 1] = corner as u16;
        }
        let (more_above, more_left) = (
            if angle < 90 { h } else { 0 },
            if angle > 180 { w } else { 0 },
        );
        if around.above.is_some() {
            let count = w.min(around.last[0] + 1 - x) + more_above + 1;
            above.filter(count, strength(sides, is_smooth, angle - 90));
        }
        if around.has_left {
            let count = h.min(around.last[1] + 1) + more_left + 1;
            left.filter(count, strength(sides, is_smooth, angle - 180));
        }
        if is_upsampled(sides, is_smooth, angle - 90) {
            above.upsample(w + more_above, most);
            up_above = 1;
        }
        if is_upsampled(sides, is_smooth, angle - 180) {
            left.upsample(h + more_left, most);
            up_left = 1;
        }
    }
    let word = |of: u16| S::of(i32::from(of));
    let derivative = |angle: i32| i32::from(DERIVATIVES[angle as usize]);
    let shift = |at: i32, up: i32| ((at << up) >> 1) & 31;
    if angle < 90 {
        let dx = derivative(angle);
        let last = ((w + h - 1) as i32) << up_above;
        for (i, row) in into.rows() {
            let at = (i as i32 + 1) * dx;
            let (first, shift) = (at >> (6 - up_above), shift(at, up_above));
            for (j, to) in row.iter_mut().enumerate() {
                let base = first + ((j as i32) << up_above);
                *to = word(match base < last {
                    true => above.between(base, shift),
                    false => above.from(last as usize)[0],
                });
            }
        }
    } else if angle < 180 {
        let (dx, dy) = (derivative(180 - angle), derivative(angle - 90));
        for (i, row) in into.rows() {
            for (j, to) in row.iter_mut().enumerate() {
                let (i, j) = (i as i32, j as i32);
                let at = (j << 6) - (i + 1) * dx;
                let base = at >> (6 - up_above);
                *to = word(if base >= -(1 << up_above) {
                    above.between(base, shift(at, up_above))
                } else {
                    let at = (i << 6) - (j + 1) * dy;
                    left.between(at >> (6 - up_left), shift(at, up_left))
                });
            }
        }
    } else {
        let dy = derivative(270 - angle);
        for (i, row) in into.rows() {
            for (j, to) in row.iter_mut().enumerate() {
                let at = (j as i32 + 1) * dy;
                let base = (at >> (6 - up_left)) + ((i as i32) << up_left);
                *to = word(left.between(base, shift(at, up_left)));
            }
        }
    }
}

/// The luma that a block of chroma is predicted from.
#[derive(Clone, Copy, Debug)]
pub struct Luma {
    /// How often its sides are halved in chroma.
    pub by: [usize; 2],
    /// Where what there is of it ends.
    pub there: [usize; 2],
}

/// §7.11.5 "Predict chroma from luma process": adds to a block's prediction what luma differs from its mean, `alpha` times.
pub fn from_luma<S: Sample>(
    planes: &mut [Plane<S>; 3],
    plane: usize,
    depth: u8,
    [x, y]: [usize; 2],
    size: Size,
    alpha: i32,
    of: Luma,
) {
    let ([halves_x, halves_y], there) = (of.by, of.there);
    let (luma, chroma) = planes.split_at_mut(plane);
    let (luma, chroma) = (&luma[0], &mut chroma[0]);
    let [w, h] = size.samples();
    let mut differences = [[0i32; 32]; 32];
    let mut sum = 0;
    for (i, row) in differences[..h].iter_mut().enumerate() {
        let luma_y = ((y + i) << halves_y).min(there[1] - (1 << halves_y));
        for (j, value) in row[..w].iter_mut().enumerate() {
            let luma_x = ((x + j) << halves_x).min(there[0] - (1 << halves_x));
            let mut t = 0;
            for row in luma_y..=luma_y + halves_y {
                for sample in &luma.samples[row * luma.stride..][luma_x..=luma_x + halves_x] {
                    t += sample.get();
                }
            }
            *value = t << (3 - halves_x - halves_y);
            sum += *value;
        }
    }
    let shift = size.w + size.h + 4;
    let mean = (sum + (1 << (shift - 1))) >> shift;
    let most = (1 << depth) - 1;
    for (i, row) in differences[..h].iter().enumerate() {
        let to = &mut chroma.samples[(y + i) * chroma.stride + x..][..w];
        for (to, value) in to.iter_mut().zip(row) {
            let scaled = alpha * (value - mean);
            let scaled = ((scaled.abs() + 32) >> 6) * scaled.signum();
            *to = S::of((to.get() + scaled).clamp(0, most));
        }
    }
}
