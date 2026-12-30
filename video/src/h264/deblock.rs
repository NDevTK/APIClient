//! §8.7 Deblocking filter process, of a whole picture once all of its macroblocks are there.

use super::frame::{Frame, Motion, NOBODY};
use super::macroblock::Macroblock;
use super::tables::{ALPHA, BETA, CLIP};
use crate::Plane;

/// What the header of a slice says of it: `disable_deblocking_filter_idc`, and what is added to the quantizers for alpha and beta.
#[derive(Clone, Copy, Debug)]
pub struct Filter {
    pub kind: u32,
    pub offsets: [i32; 2],
}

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
    let clips = strengths.map(|of| match of {
        1..=3 => i16::from(CLIP[a][usize::from(of) - 1]),
        _ => 0,
    });
    Limits { alpha, beta, clips }
}

/// As many places of an edge as are filtered at once, each with one sample.
type Lane = [i16; 16];

/// Those of luma on both sides of an edge, from the farthest before it to the farthest behind.
type Lanes = [Lane; 8];

fn lane(of: impl Fn(usize) -> i16) -> Lane {
    std::array::from_fn(of)
}

/// Which places are filtered at all: those with a strength whose samples differ by less than the limits.
#[inline(always)]
fn passes([p1, p0, q0, q1]: [&Lane; 4], limits: Limits, strengths: Strengths) -> [bool; 16] {
    let strong = lane(|i| strengths[i / 4].into());
    // Without a branch, so that all are looked at at once.
    std::array::from_fn(|i| {
        ((p0[i] - q0[i]).abs() < limits.alpha)
            & ((p1[i] - p0[i]).abs() < limits.beta)
            & ((q1[i] - q0[i]).abs() < limits.beta)
            & (strong[i] != 0)
    })
}

/// §8.7.2.3 Filtering process for edges with bS less than 4, of luma.
#[inline]
fn soft(all: &mut Lanes, passes: [bool; 16], limits: Limits) {
    let [_, p2, p1, p0, q0, q1, q2, _] = *all;
    let clip = lane(|i| limits.clips[i / 4]);
    let near = |a: &Lane, b: &Lane| lane(|i| i16::from((a[i] - b[i]).abs() < limits.beta));
    let (ap, aq) = (near(&p2, &p0), near(&q2, &q0));
    let delta = lane(|i| {
        let most = clip[i] + ap[i] + aq[i];
        let delta = (((q0[i] - p0[i]) << 2) + (p1[i] - q1[i]) + 4) >> 3;
        delta.max(-most).min(most)
    });
    let half = lane(|i| (p0[i] + q0[i] + 1) >> 1);
    let outer = |one: &Lane, two: &Lane, near: &Lane| {
        lane(|i| {
            let more = (two[i] + half[i] - 2 * one[i]) >> 1;
            let more = more.max(-clip[i]).min(clip[i]);
            one[i] + if passes[i] && near[i] != 0 { more } else { 0 }
        })
    };
    all[2] = outer(&p1, &p2, &ap);
    all[5] = outer(&q1, &q2, &aq);
    all[3] = lane(|i| {
        if passes[i] {
            (p0[i] + delta[i]).clamp(0, 255)
        } else {
            p0[i]
        }
    });
    all[4] = lane(|i| {
        if passes[i] {
            (q0[i] - delta[i]).clamp(0, 255)
        } else {
            q0[i]
        }
    });
}

/// §8.7.2.4 Filtering process for edges for bS equal to 4, of luma.
#[inline]
fn strong(all: &mut Lanes, passes: [bool; 16], limits: Limits) {
    let [p3, p2, p1, p0, q0, q1, q2, q3] = *all;
    let is_flat: [bool; 16] =
        std::array::from_fn(|i| (p0[i] - q0[i]).abs() < (limits.alpha >> 2) + 2);
    // The three samples of a side, by those of the other: a side is made smooth far where it is flat itself.
    let side = |p3: &Lane, p2: &Lane, p1: &Lane, p0: &Lane, q0: &Lane, q1: &Lane| {
        let far: [bool; 16] =
            std::array::from_fn(|i| is_flat[i] && (p2[i] - p0[i]).abs() < limits.beta);
        [
            lane(|i| match (passes[i], far[i]) {
                (true, true) => (p2[i] + 2 * p1[i] + 2 * p0[i] + 2 * q0[i] + q1[i] + 4) >> 3,
                (true, false) => (2 * p1[i] + p0[i] + q1[i] + 2) >> 2,
                _ => p0[i],
            }),
            lane(|i| match passes[i] && far[i] {
                true => (p2[i] + p1[i] + p0[i] + q0[i] + 2) >> 2,
                false => p1[i],
            }),
            lane(|i| match passes[i] && far[i] {
                true => (2 * p3[i] + 3 * p2[i] + p1[i] + p0[i] + q0[i] + 4) >> 3,
                false => p2[i],
            }),
        ]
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
            for (x, lane) in all.iter_mut().enumerate() {
                for (y, row) in rows.iter().enumerate() {
                    lane[8 * half + y] = i16::from(row[x]);
                }
            }
        }
    }
    let passes = passes([&all[2], &all[3], &all[4], &all[5]], limits, strengths);
    if passes == [false; 16] {
        return;
    }
    match strengths {
        [4, ..] => strong(&mut all, passes, limits),
        _ => soft(&mut all, passes, limits),
    }
    if is_down {
        for (i, lane) in all.iter().enumerate().skip(1).take(6) {
            let row = plane.samples[from + i * stride..].first_chunk_mut::<16>();
            *row.expect("samples of the plane") = lane.map(|of| of as u8);
        }
    } else {
        for y in 0..16 {
            let row = plane.samples[from + y * stride..].first_chunk_mut::<8>();
            *row.expect("samples of the plane") = std::array::from_fn(|x| all[x][y] as u8);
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
        let strength: [i16; 8] = std::array::from_fn(|i| strengths[i / 2].into());
        let clip: [i16; 8] = std::array::from_fn(|i| limits.clips[i / 2] + 1);
        let both: [[i16; 2]; 8] = std::array::from_fn(|i| {
            let [p1, p0, q0, q1] = [p1[i], p0[i], q0[i], q1[i]];
            let passes = ((p0 - q0).abs() < limits.alpha)
                & ((p1 - p0).abs() < limits.beta)
                & ((q1 - q0).abs() < limits.beta)
                & (strength[i] != 0);
            let delta = (((q0 - p0) << 2) + (p1 - q1) + 4) >> 3;
            let delta = delta.max(-clip[i]).min(clip[i]);
            let soft = [(p0 + delta).clamp(0, 255), (q0 - delta).clamp(0, 255)];
            let strong = [(2 * p1 + p0 + q1 + 2) >> 2, (2 * q1 + q0 + p1 + 2) >> 2];
            match (passes, strength[i] == 4) {
                (false, _) => [p0, q0],
                (true, false) => soft,
                (true, true) => strong,
            }
        });
        for (y, of) in both.into_iter().enumerate() {
            let place = from + if is_down { y } else { y * stride };
            let step = if is_down { stride } else { 1 };
            plane.samples[place + step] = of[0] as u8;
            plane.samples[place + 2 * step] = of[1] as u8;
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

/// Filters all of a picture, each slice as its own header says, by its number.
pub fn all(frame: &mut Frame, macroblocks: &[Macroblock], filters: &[Filter]) {
    let width = frame.width / 16;
    for at in 0..macroblocks.len() {
        one(frame, macroblocks, filters, [at % width, at / width]);
    }
}

fn one(frame: &mut Frame, all: &[Macroblock], filters: &[Filter], [x, y]: [usize; 2]) {
    let width = frame.width / 16;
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
    let is_whole = !own.is_intra() && !has_parts(&frame.motion, 4 * width, [x, y]);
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
            let motion = (edge == 0 || !is_whole).then_some(&frame.motion);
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
            let limits = [0, 1, 2].map(|plane| limits(mean(plane), filter, strengths));
            if limits[0].alpha != 0 && limits[0].beta != 0 {
                let at = place(&frame.planes[0], 16, 4 * edge);
                luma(&mut frame.planes[0], at, is_down, strengths, limits[0]);
            }
            // The edges of chroma are those of its own blocks of 4x4, whatever size luma has.
            if edge % 2 == 0 {
                let [_, cb, cr] = &mut frame.planes;
                let at = place(cb, 8, 2 * edge);
                chroma([cb, cr], at, is_down, strengths, [limits[1], limits[2]]);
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
    std::array::from_fn(|i| {
        // The block of 4x4 at this side of the edge, and that at the other.
        let (q, p) = match (is_down, edge) {
            (false, 0) => (4 * i, 4 * i + 3),
            (false, edge) => (4 * i + edge, 4 * i + edge - 1),
            (true, 0) => (i, 12 + i),
            (true, edge) => (4 * edge + i, 4 * edge + i - 4),
        };
        if own.coded >> q & 1 != 0 || other.coded >> p & 1 != 0 {
            return 2;
        }
        let one = [4 * x + q % 4, 4 * y + q / 4];
        let back = match is_down {
            false => [one[0] - 1, one[1]],
            true => [one[0], one[1] - 1],
        };
        u8::from(motion.is_some_and(|motion| differs(motion, width, one, back)))
    })
}

/// Whether the vectors or the pictures of a macroblock are not the same all over.
fn has_parts(motion: &Motion, width: usize, [x, y]: [usize; 2]) -> bool {
    (0..2).any(|list| {
        let eights = [0, 1].map(|row| {
            let from = (2 * y + row) * (width / 2) + 2 * x;
            [motion.pictures[list][from], motion.pictures[list][from + 1]]
        });
        let first = eights[0][0];
        let fours = |row: usize| &motion.vectors[list][(4 * y + row) * width + 4 * x..][..4];
        let vector = fours(0)[0];
        eights != [[first; 2]; 2]
            || first != NOBODY && (0..4).any(|row| fours(row).iter().any(|of| *of != vector))
    })
}
