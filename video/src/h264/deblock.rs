//! §8.7 Deblocking filter process.

use super::frame::{Desk, Motion, NOBODY};
use super::macroblock::Macroblock;
use super::tables::{ALPHA, BETA, CLIP};
use crate::Plane;

/// What the header of a slice says of it: `disable_deblocking_filter_idc`, and what is added to the quantizers for alpha and beta.
#[derive(Clone, Copy, Debug)]
pub struct Filter {
    pub kind: u32,
    pub offsets: [i32; 2],
}

/// Table 8-17 by the strength, with one more in front for none.
const CLIPS: [[u8; 4]; 52] = {
    let mut all = [[0; 4]; 52];
    let mut a = 0;
    while a < 52 {
        all[a] = [0, CLIP[a][0], CLIP[a][1], CLIP[a][2]];
        a += 1;
    }
    all
};

/// The strengths of the four parts of an edge.
type Strengths = [u8; 4];

/// How strong an edge of samples is made smooth: the limits of it and how far the samples of each part may go.
#[derive(Clone, Copy)]
struct Limits {
    alpha: i16,
    beta: i16,
    clips: [i16; 4],
}

/// Table 8-16 for the mean of two quantizers. Nothing passes those of 0.
fn limits(quantizer: i32, filter: Filter, strengths: Strengths) -> Limits {
    let [a, b] = filter
        .offsets
        .map(|of| (quantizer + of).clamp(0, 51) as usize);
    let (alpha, beta) = (i16::from(ALPHA[a]), i16::from(BETA[b]));
    // The strongest edges have no such limit, and 0 is none.
    let clips = strengths.map(|of| i16::from(CLIPS[a][usize::from(of % 4)]));
    Limits { alpha, beta, clips }
}

/// As many places of an edge as are filtered at once, each with one sample.
type Lane = [i16; 16];

/// Those of luma on both sides of an edge, from the farthest before it to the farthest behind.
type Lanes = [Lane; 8];

/// All bits of one that is so, and none of another: what is chosen by it needs no branch, so that eight places are worked on at once.
#[inline(always)]
fn mask(is: bool) -> i16 {
    -i16::from(is)
}

/// Which places are filtered at all: those with a strength whose samples differ by less than the limits.
#[inline(always)]
fn passes(all: &Lanes, limits: Limits, strengths: Strengths) -> Lane {
    let [_, _, p1, p0, q0, q1, _, _] = all;
    let has: Lane = std::array::from_fn(|i| mask(strengths[i / 4] != 0));
    let mut passes = [0; 16];
    for i in 0..16 {
        let is_near = mask((p0[i] - q0[i]).abs() < limits.alpha)
            & mask((p1[i] - p0[i]).abs() < limits.beta)
            & mask((q1[i] - q0[i]).abs() < limits.beta);
        passes[i] = is_near & has[i];
    }
    passes
}

/// §8.7.2.3 Filtering process for edges with bS less than 4, of luma.
#[inline(always)]
fn soft(all: &mut Lanes, passes: &Lane, limits: Limits) {
    let clips: Lane = std::array::from_fn(|i| limits.clips[i / 4]);
    let [_, p2, p1, p0, q0, q1, q2, _] = *all;
    let within = |of: i16, most: i16| of.max(-most).min(most);
    let mut to = [[0i16; 16]; 4];
    for i in 0..16 {
        let (p2, p1, p0, q0, q1, q2) = (p2[i], p1[i], p0[i], q0[i], q1[i], q2[i]);
        let clip = clips[i];
        let ap = mask((p2 - p0).abs() < limits.beta);
        let aq = mask((q2 - q0).abs() < limits.beta);
        let delta = (((q0 - p0) << 2) + (p1 - q1) + 4) >> 3;
        let delta = within(delta, clip - ap - aq) & passes[i];
        let half = (p0 + q0 + 1) >> 1;
        to[0][i] = p1 + (within((p2 + half - 2 * p1) >> 1, clip) & ap & passes[i]);
        to[1][i] = (p0 + delta).clamp(0, 255);
        to[2][i] = (q0 - delta).clamp(0, 255);
        to[3][i] = q1 + (within((q2 + half - 2 * q1) >> 1, clip) & aq & passes[i]);
    }
    [all[2], all[3], all[4], all[5]] = to;
}

/// §8.7.2.4 Filtering process for edges for bS equal to 4, of luma.
#[inline(always)]
fn strong(all: &mut Lanes, passes: &Lane, limits: Limits) {
    let [p3, p2, p1, p0, q0, q1, q2, q3] = *all;
    let mut flat = [0; 16];
    for i in 0..16 {
        flat[i] = mask((p0[i] - q0[i]).abs() < (limits.alpha >> 2) + 2) & passes[i];
    }
    // The three samples of a side, by those of the other: a side is made smooth far where it is flat itself.
    let side = |p3: &Lane, p2: &Lane, p1: &Lane, p0: &Lane, q0: &Lane, q1: &Lane| {
        let mut to = [[0i16; 16]; 3];
        for i in 0..16 {
            let far = flat[i] & mask((p2[i] - p0[i]).abs() < limits.beta);
            let (p3, p2, p1, p0, q0, q1) = (p3[i], p2[i], p1[i], p0[i], q0[i], q1[i]);
            let choose = |is: i16, one: i16, other: i16| one & is | other & !is;
            let middle = p1 + p0 + q0;
            let near = choose(passes[i], (2 * p1 + p0 + q1 + 2) >> 2, p0);
            to[0][i] = choose(far, (p2 + 2 * middle + q1 + 4) >> 3, near);
            to[1][i] = choose(far, (p2 + middle + 2) >> 2, p1);
            to[2][i] = choose(far, (2 * p3 + 3 * p2 + middle + 4) >> 3, p2);
        }
        to
    };
    [all[3], all[2], all[1]] = side(&p3, &p2, &p1, &p0, &q0, &q1);
    [all[4], all[5], all[6]] = side(&q3, &q2, &q1, &q0, &p0, &p1);
}

/// Rows of a plane, which are its places on both sides of an edge.
fn rows<const N: usize>(plane: &Plane, at: usize) -> [&[u8; N]; 8] {
    std::array::from_fn(|i| {
        let row = plane.samples[at + i * plane.stride..].first_chunk();
        row.expect("samples of the plane")
    })
}

/// Eight rows of eight samples, each as one number from the lowest byte on, by their columns.
#[inline(always)]
fn turned(mut rows: [u64; 8]) -> [u64; 8] {
    #[inline(always)]
    fn swaps<const BITS: u32>(rows: &mut [u64; 8], mask: u64, pairs: [[usize; 2]; 4]) {
        for [one, other] in pairs {
            let both = (rows[one] >> BITS ^ rows[other]) & mask;
            rows[other] ^= both;
            rows[one] ^= both << BITS;
        }
    }
    swaps::<32>(
        &mut rows,
        0x0000_0000_FFFF_FFFF,
        [[0, 4], [1, 5], [2, 6], [3, 7]],
    );
    swaps::<16>(
        &mut rows,
        0x0000_FFFF_0000_FFFF,
        [[0, 2], [1, 3], [4, 6], [5, 7]],
    );
    swaps::<8>(
        &mut rows,
        0x00FF_00FF_00FF_00FF,
        [[0, 1], [2, 3], [4, 5], [6, 7]],
    );
    rows
}

/// Makes 16 places of an edge of luma smooth: the edge above or at the left of the sample at `at`.
fn luma(plane: &mut Plane, at: usize, is_down: bool, strengths: Strengths, limits: Limits) {
    let stride = plane.stride;
    let mut all: Lanes = [[0; 16]; 8];
    let from = if is_down { at - 4 * stride } else { at - 4 };
    if is_down {
        for (lane, row) in all.iter_mut().zip(rows::<16>(plane, from)) {
            *lane = row.map(i16::from);
        }
    } else {
        for half in 0..2 {
            let rows = rows::<8>(plane, from + 8 * half * stride);
            let columns = turned(rows.map(|row| u64::from_le_bytes(*row)));
            for (lane, column) in all.iter_mut().zip(columns) {
                let to: &mut [i16; 8] = &mut lane.as_chunks_mut().0[half];
                *to = column.to_le_bytes().map(i16::from);
            }
        }
    }
    let passes = passes(&all, limits, strengths);
    if passes == [0; 16] {
        return;
    }
    match strengths {
        [4, ..] => strong(&mut all, &passes, limits),
        _ => soft(&mut all, &passes, limits),
    }
    if is_down {
        for (i, lane) in all.iter().enumerate().skip(1).take(6) {
            let row = plane.samples[from + i * stride..].first_chunk_mut::<16>();
            *row.expect("samples of the plane") = lane.map(|of| of as u8);
        }
    } else {
        for half in 0..2 {
            let columns = all.each_ref().map(|lane| {
                let of: &[i16; 8] = &lane.as_chunks().0[half];
                u64::from_le_bytes(of.map(|of| of as u8))
            });
            for (y, row) in turned(columns).into_iter().enumerate() {
                let to = plane.samples[from + (8 * half + y) * stride..].first_chunk_mut();
                *to.expect("samples of the plane") = row.to_le_bytes();
            }
        }
    }
}

/// The same of both planes of chroma, 8 places of each, of which no more than the sample beside the edge changes.
fn chroma(
    planes: [&mut Plane; 2],
    at: usize,
    is_down: bool,
    strengths: Strengths,
    limits: [Limits; 2],
) {
    for (plane, limits) in planes.into_iter().zip(limits) {
        let stride = plane.stride;
        let from = if is_down { at - 2 * stride } else { at - 2 };
        let mut all = [[0i16; 8]; 4];
        if is_down {
            for (i, lane) in all.iter_mut().enumerate() {
                let row = plane.samples[from + i * stride..].first_chunk::<8>();
                *lane = row.expect("samples of the plane").map(i16::from);
            }
        } else {
            for y in 0..8 {
                let row = plane.samples[from + y * stride..].first_chunk::<4>();
                for (lane, of) in all.iter_mut().zip(row.expect("samples of the plane")) {
                    lane[y] = i16::from(*of);
                }
            }
        }
        let [p1, p0, q0, q1] = &all;
        let has: [i16; 8] = std::array::from_fn(|i| mask(strengths[i / 2] != 0));
        let is_strong: [i16; 8] = std::array::from_fn(|i| mask(strengths[i / 2] == 4));
        let clip: [i16; 8] = std::array::from_fn(|i| limits.clips[i / 2] + 1);
        let mut both = [[0i16; 8]; 2];
        for i in 0..8 {
            let [p1, p0, q0, q1] = [p1[i], p0[i], q0[i], q1[i]];
            let passes = mask((p0 - q0).abs() < limits.alpha)
                & mask((p1 - p0).abs() < limits.beta)
                & mask((q1 - q0).abs() < limits.beta)
                & has[i];
            let delta = (((q0 - p0) << 2) + (p1 - q1) + 4) >> 3;
            let delta = delta.max(-clip[i]).min(clip[i]);
            let choose = |own: i16, soft: i16, strong: i16| {
                let to = strong & is_strong[i] | soft & !is_strong[i];
                to & passes | own & !passes
            };
            both[0][i] = choose(p0, (p0 + delta).clamp(0, 255), (2 * p1 + p0 + q1 + 2) >> 2);
            both[1][i] = choose(q0, (q0 - delta).clamp(0, 255), (2 * q1 + q0 + p1 + 2) >> 2);
        }
        if is_down {
            for (i, of) in both.iter().enumerate() {
                let row = plane.samples[from + (i + 1) * stride..].first_chunk_mut::<8>();
                *row.expect("samples of the plane") = of.map(|of| of as u8);
            }
        } else {
            for y in 0..8 {
                let row = plane.samples[from + 1 + y * stride..].first_chunk_mut::<2>();
                *row.expect("samples of the plane") = [both[0][y] as u8, both[1][y] as u8];
            }
        }
    }
}

/// §8.7.2.1 the strength between two blocks of 4x4 that no intra macroblock has a part in: whether they were predicted from other pictures or by
/// vectors that differ by a whole sample.
fn differs(motion: &Motion, width: usize, one: [usize; 2], other: [usize; 2]) -> bool {
    let of = |[x, y]: [usize; 2]| {
        let (eight, four) = (y / 2 * (width / 2) + x / 2, y * width + x);
        [0, 1].map(|list| {
            let picture = motion.pictures[list][eight];
            let vector = match picture {
                NOBODY => [0; 2],
                _ => motion.vectors[list][four],
            };
            (picture, vector)
        })
    };
    let [a, b] = [of(one), of(other)];
    let is_far = |one: [i16; 2], other: [i16; 2]| {
        let far = |i: usize| (i32::from(one[i]) - i32::from(other[i])).abs() >= 4;
        far(0) || far(1)
    };
    let straight = a[0].0 == b[0].0 && a[1].0 == b[1].0;
    let crossed = a[0].0 == b[1].0 && a[1].0 == b[0].0;
    let straight_far = is_far(a[0].1, b[0].1) || is_far(a[1].1, b[1].1);
    let crossed_far = is_far(a[0].1, b[1].1) || is_far(a[1].1, b[0].1);
    match (straight, crossed) {
        (false, false) => true,
        (true, false) => straight_far,
        (false, true) => crossed_far,
        (true, true) => straight_far && crossed_far,
    }
}

/// Filters a row of macroblocks behind all that are above it, each slice as its own header says, by its number. What is below it changes three rows of it
/// yet.
pub fn row(desk: &mut Desk, filters: &[Filter], y: usize) {
    let width = desk.planes[0].stride / 16;
    for x in 0..width {
        one(desk, filters, [x, y], width);
    }
}

fn one(desk: &mut Desk, filters: &[Filter], [x, y]: [usize; 2], width: usize) {
    let Desk {
        planes,
        motion,
        all,
        ..
    } = desk;
    let own = &all[y * width + x];
    let Some(filter) = filters.get(usize::from(own.slice)).copied() else {
        return;
    };
    if filter.kind == 1 {
        return;
    }
    let beside = |is_in: bool, back: usize| {
        let of = is_in.then(|| &all[y * width + x - back])?;
        let is_there = usize::from(of.slice) < filters.len();
        (is_there && (filter.kind != 2 || of.slice == own.slice)).then_some(of)
    };
    // No edge in it has a strength by its motion.
    let is_whole = own.is_plain;
    for is_down in [false, true] {
        let near = match is_down {
            false => beside(x > 0, 1),
            true => beside(y > 0, width),
        };
        for edge in 0..4 {
            if edge > 0 && own.has_eight && edge % 2 == 1 {
                continue;
            }
            let other = match edge {
                0 => match near {
                    Some(near) => near,
                    None => continue,
                },
                _ => own,
            };
            if edge > 0 && is_whole && own.coded == 0 {
                break;
            }
            let motion = (edge == 0 || !is_whole).then_some(&*motion);
            let strengths = strengths(motion, 4 * width, [x, y], [own, other], edge, is_down);
            if strengths == [0; 4] {
                continue;
            }
            let mean = |plane: usize| {
                let [one, other] = [own, other].map(|of| i32::from(of.quantizers[plane]));
                (one + other + 1) >> 1
            };
            let place = |plane: &Plane, side: usize, far: usize| {
                let corner = y * side * plane.stride + x * side;
                corner + if is_down { far * plane.stride } else { far }
            };
            let limits = |plane: usize| limits(mean(plane), filter, strengths);
            let own = limits(0);
            if own.alpha != 0 && own.beta != 0 {
                let at = place(&planes[0], 16, 4 * edge);
                luma(&mut planes[0], at, is_down, strengths, own);
            }
            // The edges of chroma are those of its own blocks of 4x4, whatever size luma has.
            if edge % 2 == 0 {
                let [_, cb, cr] = planes;
                let at = place(cb, 8, 2 * edge);
                chroma([cb, cr], at, is_down, strengths, [1, 2].map(limits));
            }
        }
    }
}

/// `motion`: none where the edge has no strength by it.
fn strengths(
    motion: Option<&Motion>,
    width: usize,
    [x, y]: [usize; 2],
    [own, other]: [&Macroblock; 2],
    edge: usize,
    is_down: bool,
) -> Strengths {
    if own.is_intra() || other.is_intra() {
        return [if edge == 0 { 4 } else { 3 }; 4];
    }
    // The blocks of 4x4 at this side of the edge, and those at the other.
    let places: [(usize, usize); 4] = std::array::from_fn(|i| match (is_down, edge) {
        (false, 0) => (4 * i, 4 * i + 3),
        (false, edge) => (4 * i + edge, 4 * i + edge - 1),
        (true, 0) => (i, 12 + i),
        (true, edge) => (4 * edge + i, 4 * edge + i - 4),
    });
    let by_motion = |i: usize| {
        let Some(motion) = motion else { return 0 };
        let q = places[i].0;
        let one = [4 * x + q % 4, 4 * y + q / 4];
        let back = match is_down {
            false => [one[0] - 1, one[1]],
            true => [one[0], one[1] - 1],
        };
        u8::from(differs(motion, width, one, back))
    };
    // Where both have one motion all over, the first says it for all.
    let is_one = motion.is_none() || own.is_plain && other.is_plain;
    let all = if is_one { by_motion(0) } else { 0 };
    std::array::from_fn(|i| {
        let (q, p) = places[i];
        if (own.coded >> q | other.coded >> p) & 1 != 0 {
            2
        } else if is_one {
            all
        } else {
            by_motion(i)
        }
    })
}
