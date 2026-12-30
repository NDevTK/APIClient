//! §8.8 Loop filter process.

use super::blocks::{Blocks, NEAREST, What, ZERO, eights};
use super::header::{Header, Kept, LEVEL, SEGMENTS};
use crate::Plane;
use crate::lanes::{mask, turned};

/// "limit", "blimit" and "thresh".
#[derive(Clone, Copy, Default)]
struct Limits {
    inner: i16,
    edge: i16,
    thresh: i16,
}

/// What the header says of the filter.
pub struct Filter {
    /// LvlLookup, by the segment, the frame that a block is made from and whether its vector is not 0.
    levels: [[[u8; 2]; 4]; SEGMENTS],
    /// §8.8.4 Adaptive filter strength process, of each level.
    limits: [Limits; 64],
    /// MiCols and MiRows.
    eights: [usize; 2],
}

impl Filter {
    /// §8.8.1 Loop filter frame init process, or none where no edge is filtered.
    pub fn new(header: &Header, kept: &Kept) -> Option<Filter> {
        if header.level == 0 {
            return None;
        }
        let shift = header.level >> 5;
        let mut levels = [[[0; 2]; 4]; SEGMENTS];
        for (levels, features) in levels.iter_mut().zip(&kept.features) {
            let own = features[LEVEL].filter(|_| header.segments.is_some());
            let own = match own {
                Some(own) if kept.is_absolute => own,
                Some(own) => header.level + own,
                None => header.level,
            };
            let own = own.clamp(0, 63);
            for (reference, levels) in levels.iter_mut().enumerate() {
                for (mode, level) in levels.iter_mut().enumerate() {
                    let mode = if reference > 0 { kept.modes[mode] } else { 0 };
                    let more = (kept.references[reference] + mode) << shift;
                    let more = if header.has_deltas { more } else { 0 };
                    *level = (own + more).clamp(0, 63) as u8;
                }
            }
        }
        let shift = match header.sharpness {
            0 => 0,
            1..=4 => 1,
            _ => 2,
        };
        let limits = std::array::from_fn(|level| {
            let level = level as i32;
            let mut inner = level >> shift;
            if header.sharpness > 0 {
                inner = inner.min(9 - header.sharpness);
            }
            let inner = inner.max(1);
            Limits {
                inner: inner as i16,
                edge: (2 * (level + 2) + inner) as i16,
                thresh: (level >> 4) as i16,
            }
        });
        Some(Filter {
            levels,
            limits,
            eights: header.eights(),
        })
    }

    fn level(&self, what: &What) -> u8 {
        let is_moved = what.mode >= NEAREST && what.mode != ZERO;
        let levels = &self.levels[usize::from(what.segment)];
        levels[usize::from(what.references[0])][usize::from(is_moved)]
    }

    /// §8.8.2 Superblock loop filter process, of those of a row of them.
    pub fn row(&self, blocks: &Blocks, planes: &mut [Plane; 3], row: usize) {
        for column in (0..self.eights[0]).step_by(8) {
            for (number, plane) in planes.iter_mut().enumerate() {
                let sub = usize::from(number > 0);
                let ends = 16 >> sub;
                for at in 0..8 >> sub {
                    for edge in 0..ends {
                        self.edge(blocks, plane, sub, [column, row], [edge, at], false);
                    }
                }
                for edge in 0..ends {
                    for at in 0..8 >> sub {
                        self.edge(blocks, plane, sub, [column, row], [at, edge], true);
                    }
                }
            }
        }
    }

    /// Eight samples of an edge: `at` is where in the superblock, in fours across it and in eights along it.
    fn edge(
        &self,
        blocks: &Blocks,
        plane: &mut Plane,
        sub: usize,
        [column, row]: [usize; 2],
        [x, y]: [usize; 2],
        is_down: bool,
    ) {
        let (edge, along) = if is_down { (y, x) } else { (x, y) };
        // In blocks of 8x8 of luma, and whether the edge is in the middle of one.
        let (across, is_inner) = match sub {
            0 => (edge / 2, edge % 2 == 1),
            _ => (edge, false),
        };
        let along = along << sub;
        let place = match is_down {
            false => [column + across, row + along],
            true => [column + along, row + across],
        };
        let [columns, rows] = self.eights;
        let which = usize::from(is_down);
        if place[0] >= columns || place[1] >= rows || place[which] == 0 && !is_inner {
            return;
        }
        let [at_column, at_row] = place.map(|of| of >> sub << sub);
        let what = &blocks.at(at_row, at_column).what;
        let level = self.level(what);
        if level == 0 {
            return;
        }
        let transform = if sub > 0 {
            what.uv_transform()
        } else {
            what.transform
        };
        let size = if sub > 0 { what.size.max(6) } else { what.size };
        let is_block = !is_inner && place[which] % eights(size)[which] == 0;
        let ends_with_half = |which: usize| place[which] + 1 == self.eights[which];
        let is_beyond =
            is_down && sub == 1 && columns % 2 == 1 && edge % 2 == 1 && ends_with_half(0);
        let is_transform = !is_beyond && edge % (1 << transform) == 0;
        if !is_block && !(is_transform && (!what.is_inter() || !what.skips)) {
            return;
        }
        // §8.8.3 Filter size process.
        let mut wide = transform.min(2);
        if wide == 0 && edge % 8 == 0 {
            wide = 1;
        }
        if wide == 2 && sub == 1 && ends_with_half(which) {
            wide = 1;
        }
        // Of an edge of chroma the half may lie beyond the picture.
        let is_half = sub == 1 && ends_with_half(1 - which);
        let limits = self.limits[usize::from(level)];
        let stride = plane.stride;
        let from = match is_down {
            false => ((row * 8 + along * 8) >> sub) * stride + ((column * 8) >> sub) + 4 * edge,
            true => (((row * 8) >> sub) + 4 * edge) * stride + ((column * 8 + along * 8) >> sub),
        };
        let count = if is_half { 4 } else { 8 };
        let own = Edge {
            plane,
            from,
            is_down,
            count,
        };
        own.filters(limits, wide);
    }
}

/// Eight places of an edge, each with one sample.
type Lane = [i16; 8];

/// So many places of an edge, beside the sample at `from` and those behind it.
struct Edge<'a> {
    plane: &'a mut Plane,
    from: usize,
    is_down: bool,
    count: usize,
}

impl Edge<'_> {
    /// §8.8.5 Sample filtering process. `wide`: filterSize.
    fn filters(mut self, limits: Limits, wide: u8) {
        let mut all = self.eight(-4);
        let masks = masks(&all, limits);
        if masks[1] == [0; 8] {
            return;
        }
        let [_, _, p1, p0, q0, q1, ..] = &all;
        let near = narrow([p1, p0, q0, q1], &masks);
        let flat = chosen(&masks[1], &masks[2], &[0; 8]);
        if wide == 0 || flat == [0; 8] {
            all[2..6].copy_from_slice(&near);
            return self.puts(-4, &all);
        }
        let mut far = smooth(&all, 3);
        for (i, own) in near.iter().enumerate() {
            far[2 + i] = chosen(&flat, &far[2 + i], own);
        }
        for i in [1, 6] {
            far[i] = chosen(&flat, &far[i], &all[i]);
        }
        if wide < 2 {
            return self.puts(-4, &far);
        }
        let mut large = [[0; 8]; 16];
        large[..4].copy_from_slice(&self.eight(-8)[..4]);
        large[4..12].copy_from_slice(&all);
        large[12..].copy_from_slice(&self.eight(0)[4..]);
        // flatMask2.
        let mut most = [0i16; 8];
        for (lanes, by) in [(&large[..4], 7), (&large[12..], 8)] {
            for lane in lanes {
                for i in 0..8 {
                    most[i] = most[i].max((lane[i] - large[by][i]).abs());
                }
            }
        }
        let mut is = flat;
        for (is, most) in is.iter_mut().zip(most) {
            *is &= mask(most <= 1);
        }
        if is == [0; 8] {
            return self.puts(-4, &far);
        }
        let mut all = smooth(&large, 4);
        for (i, to) in all.iter_mut().enumerate() {
            let own = i.checked_sub(4).and_then(|i| far.get(i));
            *to = chosen(&is, to, own.unwrap_or(&large[i]));
        }
        let (one, other) = all.split_at(8);
        self.puts(-8, one.try_into().expect("half of them"));
        self.puts(0, other.try_into().expect("half of them"));
    }

    /// Eight samples across the edge of each place, from so far beside it on.
    #[inline(always)]
    fn eight(&self, beside: isize) -> [Lane; 8] {
        let (from, stride) = (self.at(beside), self.plane.stride);
        let mut rows = [0; 8];
        for (i, to) in rows.iter_mut().enumerate() {
            let row = self.plane.samples[from + i * stride..].first_chunk();
            *to = u64::from_le_bytes(*row.expect("samples of the plane"));
        }
        if !self.is_down {
            rows = turned(rows);
        }
        let mut all = [[0; 8]; 8];
        for (to, row) in all.iter_mut().zip(rows) {
            for (to, of) in to.iter_mut().zip(row.to_le_bytes()) {
                *to = i16::from(of);
            }
        }
        all
    }

    #[inline(always)]
    fn at(&self, beside: isize) -> usize {
        let step = if self.is_down { self.plane.stride } else { 1 };
        self.from.wrapping_add_signed(beside * step as isize)
    }

    /// They are these from now on.
    #[inline(always)]
    fn puts(&mut self, beside: isize, all: &[Lane; 8]) {
        let (from, stride) = (self.at(beside), self.plane.stride);
        let mut rows = [0; 8];
        for (to, lane) in rows.iter_mut().zip(all) {
            let mut row = [0; 8];
            for (to, of) in row.iter_mut().zip(lane) {
                *to = *of as u8;
            }
            *to = u64::from_le_bytes(row);
        }
        let (mut wide, mut high) = (self.count, 8);
        if !self.is_down {
            (wide, high) = (high, wide);
            rows = turned(rows);
        }
        for (i, row) in rows.iter().enumerate().take(high) {
            let row = row.to_le_bytes();
            let to = self.plane.samples[from + i * stride..].first_chunk_mut::<8>();
            let to = to.expect("samples of the plane");
            match wide {
                8 => *to = row,
                _ => to[..4].copy_from_slice(&row[..4]),
            }
        }
    }
}

#[inline(always)]
fn choose(is: i16, one: i16, other: i16) -> i16 {
    one & is | other & !is
}

/// Of each place the first where `is` says so.
#[inline(always)]
fn chosen(is: &Lane, one: &Lane, other: &Lane) -> Lane {
    let mut to = [0; 8];
    for i in 0..8 {
        to[i] = choose(is[i], one[i], other[i]);
    }
    to
}

/// §8.8.5.1 Filter mask process: hevMask, filterMask and flatMask, of the four samples on each side.
#[inline(always)]
fn masks(all: &[Lane; 8], limits: Limits) -> [Lane; 3] {
    let [p3, p2, p1, p0, q0, q1, q2, q3] = all;
    let mut to = [[0; 8]; 3];
    for i in 0..8 {
        let far = |one: &Lane, other: &Lane| (one[i] - other[i]).abs();
        let near = far(p1, p0).max(far(q1, q0));
        to[0][i] = mask(near > limits.thresh);
        let most = far(p3, p2).max(far(p2, p1)).max(near);
        let most = most.max(far(q2, q1)).max(far(q3, q2));
        let edge = far(p0, q0) * 2 + far(p1, q1) / 2;
        to[1][i] = mask(most <= limits.inner) & mask(edge <= limits.edge);
        let flat = near.max(far(p2, p0)).max(far(q2, q0));
        to[2][i] = mask(flat.max(far(p3, p0)).max(far(q3, q0)) <= 1);
    }
    to
}

/// §8.8.5.2 Narrow filter process, of the two samples on each side.
#[inline(always)]
fn narrow([p1, p0, q0, q1]: [&Lane; 4], [hev, filter, _]: &[Lane; 3]) -> [Lane; 4] {
    #[inline(always)]
    fn clamp(of: i16) -> i16 {
        of.clamp(-128, 127)
    }
    let mut to = [[0; 8]; 4];
    for i in 0..8 {
        let (p1, p0) = (p1[i] - 128, p0[i] - 128);
        let (q0, q1) = (q0[i] - 128, q1[i] - 128);
        let of = clamp((clamp(p1 - q1) & hev[i]) + 3 * (q0 - p0)) & filter[i];
        let (one, other) = (clamp(of + 4) >> 3, clamp(of + 3) >> 3);
        let outer = (one + 1) >> 1 & !hev[i];
        to[0][i] = clamp(p1 + outer) + 128;
        to[1][i] = clamp(p0 + other) + 128;
        to[2][i] = clamp(q0 - one) + 128;
        to[3][i] = clamp(q1 - outer) + 128;
    }
    to
}

/// §8.8.5.3 Wide filter process: of the samples between the first and the last of these, whose mean has 2^`shift` parts.
#[inline(always)]
fn smooth<const N: usize>(all: &[Lane; N], shift: u32) -> [Lane; N] {
    let (half, mut to) = (N / 2 - 1, *all);
    // "t" without the sample itself, of the first that changes: those before the first are like that.
    let mut sum = all[0];
    for sum in &mut sum {
        *sum *= half as i16;
    }
    for lane in &all[1..=half + 1] {
        for (sum, of) in sum.iter_mut().zip(lane) {
            *sum += of;
        }
    }
    for i in 1..N - 1 {
        let (first, last) = (
            &all[i.saturating_sub(half)],
            &all[(i + half + 1).min(N - 1)],
        );
        for k in 0..8 {
            to[i][k] = (sum[k] + all[i][k] + (1 << shift >> 1)) >> shift;
            sum[k] += last[k] - first[k];
        }
    }
    to
}
