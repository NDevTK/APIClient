//! The deblocking filter (AV1 §7.14 "Loop filter process"), over the edges of a frame's transform blocks.
//!
//! The vertical edges of a plane are filtered before its horizontal ones, and the order within either does not matter.

use super::blocks::{Block, Blocks, NEAREST};
use super::header::Header;
use super::residual::transform_size;
use super::sequence::Sequence;
use super::size::Size;
use crate::{Plane, Sample};

/// Filters the edges of one row of units of a plane, its vertical ones or its horizontal ones.
pub fn row<S: Sample>(
    blocks: &Blocks,
    of: &Sequence,
    header: &Header,
    to: &mut Plane<S>,
    plane: usize,
    is_across: bool,
    row: usize,
) {
    let by = if plane > 0 {
        of.color.subsampling.map(usize::from)
    } else {
        [0, 0]
    };
    let edges = Edges {
        header,
        plane,
        is_across,
        by,
        subsampling: of.color.subsampling,
    };
    let across = header.width.div_ceil(4).div_ceil(1 << by[0]);
    let y = row;
    if y << by[1] >= header.height.div_ceil(4) || is_across && y == 0 {
        return;
    }
    for x in usize::from(!is_across)..across {
        // The block of a plane's unit is the last one there.
        let last = |x: usize, y: usize| {
            let (row, column) = (y << by[1] | by[1], x << by[0] | by[0]);
            let block = blocks.at(row, column);
            (block, edges.transform(blocks, block, [row, column]))
        };
        let (here, tx) = last(x, y);
        let (at, side) = if is_across { (y, tx.h) } else { (x, tx.w) };
        if at & ((1 << side) - 1) != 0 {
            continue;
        }
        let (before, before_tx) = if is_across {
            last(x, y - 1)
        } else {
            last(x - 1, y)
        };
        if here.skips && here.is_inter && !edges.is_beside(here, [x, y]) {
            continue;
        }
        let side = side.min(if is_across { before_tx.h } else { before_tx.w });
        let mut level = edges.level(here);
        if level == 0 {
            level = edges.level(before);
        }
        if level == 0 {
            continue;
        }
        let filter = Filter::new(
            level,
            header.loop_filter.sharpness,
            plane > 0,
            side,
            of.color.depth,
        );
        let at = y * 4 * to.stride + x * 4;
        let (step, along) = if is_across {
            (to.stride, 1)
        } else {
            (1, to.stride)
        };
        for i in 0..4 {
            filter.apply(&mut to.samples, at + i * along, step);
        }
    }
}

struct Edges<'a> {
    header: &'a Header,
    plane: usize,
    is_across: bool,
    by: [usize; 2],
    subsampling: [u8; 2],
}

impl Edges<'_> {
    /// LoopfilterTxSizes.
    fn transform(&self, blocks: &Blocks, block: &Block, [row, column]: [usize; 2]) -> Size {
        match self.plane == 0 && !block.is_lossless {
            true => blocks.transform_size(row, column),
            false => transform_size(block, self.plane, self.subsampling),
        }
    }

    /// isBlockEdge, of a unit of the plane.
    fn is_beside(&self, block: &Block, [x, y]: [usize; 2]) -> bool {
        let (at, log, by) = match self.is_across {
            true => (y, block.size.h, self.by[1]),
            false => (x, block.size.w, self.by[0]),
        };
        let units = (1usize << log >> by).max(1);
        at % units == 0
    }

    /// The adaptive filter strength selection process of §7.14.5.
    fn level(&self, block: &Block) -> i32 {
        let which = if self.plane == 0 {
            usize::from(self.is_across)
        } else {
            self.plane + 1
        };
        let filter = &self.header.loop_filter;
        let delta = block.delta_lf[if self.header.delta_lf_multi { which } else { 0 }];
        let level = (i32::from(filter.levels[which]) + i32::from(delta)).clamp(0, 63);
        let segment = usize::from(block.segment);
        let level = (level + self.header.segmentation.loop_filter(segment, which)).clamp(0, 63);
        if !filter.has_deltas {
            return level;
        }
        let deltas = &self.header.known.deltas;
        let mut delta = deltas.references[block.references[0] as usize];
        if block.references[0] > 0 {
            let is_moved = block.modes[0] >= NEAREST && !block.is_global();
            delta += deltas.modes[usize::from(is_moved)];
        }
        (level + (i32::from(delta) << (level >> 5))).clamp(0, 63)
    }
}

/// How an edge is filtered.
struct Filter {
    limit: i32,
    block_limit: i32,
    threshold: i32,
    /// How many samples a side has a say in it: 2, 3, 4 or 7.
    reach: usize,
    depth: u8,
}

impl Filter {
    /// The adaptive filter strength process of §7.14.4, for the transforms of a side of 4 << `side` samples.
    fn new(level: i32, sharpness: u8, is_chroma: bool, side: u8, depth: u8) -> Filter {
        let shift = match sharpness {
            0 => 0,
            1..=4 => 1,
            _ => 2,
        };
        let most = if sharpness > 0 {
            9 - i32::from(sharpness)
        } else {
            63
        };
        let limit = (level >> shift).clamp(1, most);
        let more = depth - 8;
        Filter {
            limit: limit << more,
            block_limit: (2 * (level + 2) + limit) << more,
            threshold: (level >> 4) << more,
            reach: match (side, is_chroma) {
                (0, _) => 2,
                (_, true) => 3,
                (1, _) => 4,
                _ => 7,
            },
            depth,
        }
    }

    /// The sample filtering process of §7.14.6, across an edge before the sample `at`, those of a side `step` apart.
    #[inline]
    fn apply<S: Sample>(&self, samples: &mut [S], at: usize, step: usize) {
        let get = |i: isize| samples[at.wrapping_add_signed(i * step as isize)].get();
        // The samples behind the edge and before it, each from the edge on.
        let q = |i: usize| get(i as isize);
        let p = |i: usize| get(-1 - i as isize);
        let (p0, p1, q0, q1) = (p(0), p(1), q(0), q(1));
        let differs = |a: i32, b: i32, by: i32| (a - b).abs() > by;
        if (p0 - q0).abs() * 2 + (p1 - q1).abs() / 2 > self.block_limit {
            return;
        }
        for i in 1..self.reach.min(4) {
            if differs(p(i), p(i - 1), self.limit) || differs(q(i), q(i - 1), self.limit) {
                return;
            }
        }
        let one = 1 << (self.depth - 8);
        let is_flat = |from: usize, to: usize| {
            (from..to).all(|i| !differs(p(i), p0, one) && !differs(q(i), q0, one))
        };
        if self.reach == 2 || !is_flat(1, self.reach.min(4)) {
            let is_steep = differs(p1, p0, self.threshold) || differs(q1, q0, self.threshold);
            return self.narrow(samples, at, step, is_steep, [p1, p0, q0, q1]);
        }
        let reach = if self.reach == 7 && !is_flat(4, 7) {
            4
        } else {
            self.reach
        };
        // The wide filter process of §7.14.6.4, whose sums are of the samples up to `reach` on each side.
        let (n, wide, log): (usize, usize, u32) = match reach {
            3 => (2, 1, 3),
            4 => (3, 0, 3),
            _ => (6, 1, 4),
        };
        let from: [i32; 14] = std::array::from_fn(|i| {
            if i < 2 * reach {
                get(i as isize - reach as isize)
            } else {
                0
            }
        });
        for i in 0..2 * n {
            let mut sum = 0;
            for j in 0..=2 * n {
                let tap = if j.abs_diff(n) <= wide { 2 } else { 1 };
                sum += tap * from[(i + 1 + j).saturating_sub(n).min(2 * n + 1)];
            }
            let to = at.wrapping_add_signed((i as isize - n as isize) * step as isize);
            samples[to] = S::of((sum + (1 << (log - 1))) >> log);
        }
    }

    /// The narrow filter process of §7.14.6.3.
    #[inline]
    fn narrow<S: Sample>(
        &self,
        samples: &mut [S],
        at: usize,
        step: usize,
        is_steep: bool,
        [p1, p0, q0, q1]: [i32; 4],
    ) {
        let half = 1 << (self.depth - 1);
        let clamp = |value: i32| value.clamp(-half, half - 1);
        let to = |value: i32| S::of(clamp(value - half) + half);
        let filter = if is_steep { clamp(p1 - q1) } else { 0 };
        let filter = clamp(filter + 3 * (q0 - p0));
        let (behind, before) = (clamp(filter + 4) >> 3, clamp(filter + 3) >> 3);
        samples[at] = to(q0 - behind);
        samples[at - step] = to(p0 + before);
        if !is_steep {
            let filter = (behind + 1) >> 1;
            samples[at + step] = to(q1 - filter);
            samples[at - 2 * step] = to(p1 + filter);
        }
    }
}
