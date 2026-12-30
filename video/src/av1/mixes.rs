//! The prediction of a block from other frames, and how it is made of several (AV1 §5.11.33 "Compute prediction syntax", §7.11.3 "Inter prediction process").

use super::blocks::{Block, Mix, Moves, Vector};
use super::header::INTRA;
use super::inter::{self, Rounds, Source, To};
use super::intra::{self, How};
use super::masks::{self, WHOLE};
use super::rebuild::{Desk, Rows};
use super::size::Size;
use super::warp::Shear;
use crate::{Plane, Sample, Wrong};

/// A part of a plane that is predicted.
#[derive(Clone, Copy)]
struct Part {
    plane: usize,
    /// Its first column and row, and its sides.
    at: [usize; 2],
    size: [usize; 2],
}

/// Where a prediction from one frame goes.
#[derive(Clone, Copy)]
enum Into {
    Plane,
    /// One of two that are mixed.
    Half(usize),
    /// What lies over an edge.
    Overlap,
}

/// Obmc_Mask_2 to Obmc_Mask_32, one behind the other: those of n begin at n - 2.
#[rustfmt::skip]
const OVERLAPS: [u8; 62] = [
    45, 64,
    39, 50, 59, 64,
    36, 42, 48, 53, 57, 61, 64, 64,
    34, 37, 40, 43, 46, 49, 52, 54, 56, 58, 60, 61, 64, 64, 64, 64,
    33, 35, 36, 38, 40, 41, 43, 44, 45, 47, 48, 50, 51, 52, 53, 55, 56, 57, 58, 59, 60, 60, 61, 62, 64, 64, 64, 64, 64, 64, 64, 64,
];

impl<S: Sample> Rows<'_, S> {
    /// compute_prediction, of a block that is made from other frames.
    pub fn predicts(&mut self, block: &Block, number: usize) -> Result<(), Wrong> {
        let [row, column] = block.at();
        let [w, h] = block.size.samples();
        for plane in 0..if block.has_chroma { 3 } else { 1 } {
            let [x, y] = self.halves(plane);
            let whole = Part {
                plane,
                at: [(column >> x) * 4, (row >> y) * 4],
                size: [(w >> x).max(4), (h >> y).max(4)],
            };
            if let Mix::Intra { mode, .. } = block.mix {
                self.beside_intra(block, whole, mode);
            }
            // Chroma of blocks with a side of four samples has two or four samples of each, where all of them are made from others.
            let (first_row, first_column) = (row >> y << y, column >> x << x);
            let rows = first_row..first_row + ((whole.size[1] / 4) << y);
            let columns = || first_column..first_column + ((whole.size[0] / 4) << x);
            let size = [w >> x, h >> y];
            let blocks = &self.desk.blocks;
            let is_moved = |row: usize, column: usize| blocks.at(row, column).references[0] > INTRA;
            let is_parted = size != whole.size
                && rows
                    .clone()
                    .all(|row| columns().all(|column| is_moved(row, column)));
            if !is_parted {
                self.predict(block, number, whole)?;
                continue;
            }
            for (i, top) in (0..whole.size[1]).step_by(size[1]).enumerate() {
                for (j, left) in (0..whole.size[0]).step_by(size[0]).enumerate() {
                    let number = self.desk.blocks.number(first_row + i, first_column + j);
                    let of = self.desk.blocks.all[number];
                    let at = [whole.at[0] + left, whole.at[1] + top];
                    let part = Part { plane, at, size };
                    // How it is turned or mixed is this block's, and none of these is.
                    let of = Block {
                        mix: Mix::Mean,
                        moves: Moves::Simple,
                        ..of
                    };
                    self.predict(&of, number, part)?;
                }
            }
        }
        Ok(())
    }

    /// The intra prediction that is mixed with one from another frame.
    fn beside_intra(&mut self, block: &Block, whole: Part, mode: u8) {
        const MODES: [u8; 4] = [intra::DC, intra::VERTICAL, intra::HORIZONTAL, intra::SMOOTH];
        let kind = usize::from(whole.plane > 0);
        let log = |of: usize| of.ilog2() as u8 - 2;
        let size = Size::new(log(whole.size[0]), log(whole.size[1]));
        let has = [block.has_above[kind], block.has_left[kind]];
        let how = How::Mode(MODES[usize::from(mode)], 0);
        self.predict_intra(
            block,
            whole.plane,
            size,
            whole.at.map(|of| of / 4),
            how,
            has,
        );
    }

    /// §7.11.3.1, of a part of a block of `Blocks`.
    fn predict(&mut self, block: &Block, number: usize, part: Part) -> Result<(), Wrong> {
        let depth = self.sequence.color.depth;
        if !block.is_pair() {
            let into = match block.mix {
                Mix::Intra { .. } => Into::Overlap,
                _ => Into::Plane,
            };
            self.takes_one(block, 0, part, part.at, part.size, into)?;
            if let Mix::Intra { mode, wedge } = block.mix {
                self.mixes_intra(block, part, mode, wedge);
            }
            if block.moves == Moves::Overlapped {
                self.overlaps(number, part)?;
            }
            return Ok(());
        }
        for list in 0..2 {
            self.takes_one(block, list, part, part.at, part.size, Into::Half(list))?;
        }
        let rest = Rounds::rest(depth);
        let most = (1 << depth) - 1;
        let [w, h] = part.size;
        let by = self.halves(part.plane);
        let weights = match block.mix {
            Mix::Distance => {
                let known = &self.header.known;
                let apart = block.references.map(|name| {
                    let hint = known.order_hints[name as usize];
                    self.sequence.apart(hint, known.order_hint).abs()
                });
                Some(masks::by_distance(apart))
            }
            _ => None,
        };
        let Desk {
            planes,
            halves,
            mask,
            ..
        } = &mut *self.desk;
        let Plane { samples, stride } = &mut planes[part.plane];
        let to = samples[part.at[1] * *stride + part.at[0]..].chunks_mut(*stride);
        let [one, other] = halves.each_ref().map(|of| of.chunks_exact(w));
        let rows = to.zip(one.zip(other)).take(h);
        match block.mix {
            Mix::Mean | Mix::Intra { .. } => {
                for (to, (one, other)) in rows {
                    mean(&mut to[..w], one, other, 1 + rest, most);
                }
                return Ok(());
            }
            Mix::Distance => {
                let by = weights.expect("just made");
                for (to, (one, other)) in rows {
                    weighed(&mut to[..w], one, other, by, 4 + rest, most);
                }
                return Ok(());
            }
            Mix::Wedge { which, is_turned } if part.plane == 0 => {
                let from = masks::wedge(block.size, which, is_turned);
                mask[..from.len()].copy_from_slice(from);
            }
            // §7.11.3.12 "Difference weight mask process".
            Mix::Difference { is_turned } if part.plane == 0 => {
                let down = u32::from(depth) - 8 + rest;
                let [one, other] = &*halves;
                let both = one.iter().zip(other).take(w * h);
                for (to, (one, other)) in mask.iter_mut().zip(both) {
                    let apart = (i32::from(*one) - i32::from(*other)).abs();
                    let apart = (apart + ((1 << down) >> 1)) >> down;
                    let by = (38 + apart / 16).min(WHOLE);
                    *to = if is_turned { WHOLE - by } else { by } as u8;
                }
            }
            _ => {}
        }
        // §7.11.3.14 "Mask blend process".
        let wide = w << by[0];
        for (y, (to, (one, other))) in rows.enumerate() {
            for (x, (to, (one, other))) in to[..w].iter_mut().zip(one.iter().zip(other)).enumerate()
            {
                let m = masked(mask, wide, by, [x, y]);
                let sum = m * i32::from(*one) + (WHOLE - m) * i32::from(*other);
                let value = (sum + ((1 << (6 + rest)) >> 1)) >> (6 + rest);
                *to = S::of(value.clamp(0, most));
            }
        }
        Ok(())
    }

    /// The end of the mask blend process, of an intra prediction that stands there and of one from another frame in `overlap`.
    fn mixes_intra(&mut self, block: &Block, part: Part, mode: u8, wedge: Option<u8>) {
        let by = self.halves(part.plane);
        let Desk {
            planes, overlap, ..
        } = &mut *self.desk;
        let [w, h] = part.size;
        let Plane { samples, stride } = &mut planes[part.plane];
        let to = samples[part.at[1] * *stride + part.at[0]..].chunks_mut(*stride);
        let mask = wedge.map(|wedge| masks::wedge(block.size, wedge, false));
        for (y, (to, from)) in to.zip(overlap.chunks_exact(w)).take(h).enumerate() {
            for (x, (to, from)) in to[..w].iter_mut().zip(from).enumerate() {
                let m = match mask {
                    Some(mask) => masked(mask, w << by[0], by, [x, y]),
                    None => masks::beside_intra(mode, part.size, [x, y]).into(),
                };
                *to = S::of((m * to.get() + (WHOLE - m) * from.get() + 32) >> 6);
            }
        }
    }

    /// The overlapped motion compensation process of §7.11.3.9.
    fn overlaps(&mut self, number: usize, part: Part) -> Result<(), Wrong> {
        let block = self.desk.blocks.all[number];
        let [x_by, y_by] = self.halves(part.plane);
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        let frame = [self.desk.blocks.across, self.desk.blocks.down];
        let [w, h] = part.size;
        let limit = |log: u8| usize::from(log.min(4));
        // get_plane_residual_size of at least 8 by 8 samples, by its number.
        let own = block.size.subsampled([x_by as u8, y_by as u8]);
        let is_large = own.is_some_and(|of| of.block_number() >= 3);
        if block.has_above[0] && is_large {
            let (mut at, mut count) = (column, 0);
            while count < limit(block.size.w) && at < frame[0].min(column + across) {
                let of = self.desk.blocks.number(row - 1, at | 1);
                let other = self.desk.blocks.all[of];
                let step = other.size.units()[0].clamp(2, 16);
                if other.references[0] > INTRA {
                    count += 1;
                    let size = [w.min((step * 4) >> x_by), (h >> 1).min(32 >> y_by)];
                    let place = [(at * 4) >> x_by, (row * 4) >> y_by];
                    self.overlap(&other, part, place, size, false)?;
                }
                at += step;
            }
        }
        if block.has_left[0] {
            let (mut at, mut count) = (row, 0);
            while count < limit(block.size.h) && at < frame[1].min(row + down) {
                let of = self.desk.blocks.number(at | 1, column - 1);
                let other = self.desk.blocks.all[of];
                let step = other.size.units()[1].clamp(2, 16);
                if other.references[0] > INTRA {
                    count += 1;
                    let size = [(w >> 1).min(32 >> x_by), h.min((step * 4) >> y_by)];
                    let place = [(column * 4) >> x_by, (at * 4) >> y_by];
                    self.overlap(&other, part, place, size, true)?;
                }
                at += step;
            }
        }
        Ok(())
    }

    /// predict_overlap, and the overlap blending process of §7.11.3.10.
    fn overlap(
        &mut self,
        other: &Block,
        part: Part,
        at: [usize; 2],
        size: [usize; 2],
        is_left: bool,
    ) -> Result<(), Wrong> {
        let of = Block {
            modes: [0; 2],
            moves: Moves::Simple,
            ..*other
        };
        self.takes_one(&of, 0, part, at, size, Into::Overlap)?;
        let Desk {
            planes, overlap, ..
        } = &mut *self.desk;
        let [w, h] = size;
        let Plane { samples, stride } = &mut planes[part.plane];
        let to = samples[at[1] * *stride + at[0]..].chunks_mut(*stride);
        let side = if is_left { w } else { h };
        let weights = &OVERLAPS[side - 2..][..side];
        for (y, (to, from)) in to.zip(overlap.chunks_exact(w)).take(h).enumerate() {
            for (x, (to, from)) in to[..w].iter_mut().zip(from).enumerate() {
                let m = i32::from(weights[if is_left { x } else { y }]);
                *to = S::of((m * to.get() + (WHOLE - m) * from.get() + 32) >> 6);
            }
        }
        Ok(())
    }

    /// The steps of §7.11.3.1 for one of a block's frames, of a place of a plane.
    fn takes_one(
        &mut self,
        block: &Block,
        list: usize,
        part: Part,
        at: [usize; 2],
        size: [usize; 2],
        into: Into,
    ) -> Result<(), Wrong> {
        let plane = part.plane;
        let depth = self.sequence.color.depth;
        let by = self.halves(plane);
        let name = block.references[list] as usize;
        let reference = self.references[name].as_ref().ok_or(Wrong::Broken)?;
        let last = [0, 1].map(|i| reference.size[i].div_ceil(1 << by[i]) as i32 - 1);
        let source = Source {
            frame: &reference.frame,
            plane,
            last,
        };
        let is_there = |row: i64| {
            let row = row.clamp(0, i64::from(last[1])) as usize;
            let is = reference.frame.has(row << by[1]);
            is.then_some(()).ok_or(Wrong::Broken)
        };
        let Desk {
            blocks,
            planes,
            halves,
            overlap,
            room,
            ..
        } = &mut *self.desk;
        let rounds = Rounds::new(depth, matches!(into, Into::Half(_)));
        let to = match into {
            Into::Plane => {
                let Plane { samples, stride } = &mut planes[plane];
                To::Samples(&mut samples[at[1] * *stride + at[0]..], *stride)
            }
            Into::Half(which) => To::Half(&mut halves[which]),
            Into::Overlap => To::Samples(overlap, size[0]),
        };
        let motion = &self.header.known.motions[name];
        let warp = match block.moves {
            _ if size[0] < 8 || size[1] < 8 || self.header.whole_vectors => None,
            Moves::Warped(Some(which)) => Some(&blocks.warps[which as usize]),
            _ if block.is_global() && motion.is_warp() && !reference.is_scaled() => {
                Some(&motion.by)
            }
            _ => None,
        };
        if let Some((warp, shear)) = warp.and_then(|warp| Some((warp, Shear::of(warp)?))) {
            is_there(inter::lowest(warp, by, at, size))?;
            inter::warped(source, (warp, shear), by, at, size, rounds, to);
            return Ok(());
        }
        let vector: Vector = block.vectors[list];
        // §7.11.3.3 "Motion vector scaling process", in 16ths of a sample.
        let place =
            [0, 1].map(|i| ((at[i] as i32) << 4) + ((2 * i32::from(vector[1 - i])) >> by[i]));
        let Some(scale) = reference.scale else {
            is_there(i64::from(place[1] >> 4) + size[1] as i64 + 4)?;
            inter::predict(source, block.filters, place, size, rounds, to, room);
            return Ok(());
        };
        let round = |of: i64, down: u32| ((of.abs() + (1 << (down - 1))) >> down) * of.signum();
        let first = [0, 1].map(|i| {
            let base = (i64::from(place[i]) + 8) * scale[i] - (8 << 14);
            (round(base, 8) + 32) as i32
        });
        let step = scale.map(|of| round(of, 4) as i32);
        let lowest = (i64::from(first[1]) + i64::from(step[1]) * (size[1] as i64 - 1)) >> 10;
        is_there(lowest + 5)?;
        inter::scaled(source, block.filters, first, step, size, rounds, to);
        Ok(())
    }
}

/// By how much a sample is the first prediction's, where the mask is one of luma in rows of `wide`.
#[inline]
fn masked(mask: &[u8], wide: usize, [x_by, y_by]: [usize; 2], [x, y]: [usize; 2]) -> i32 {
    let at = |x: usize, y: usize| i32::from(mask[y * wide + x]);
    match (x_by, y_by) {
        (0, 0) => at(x, y),
        (_, 0) => (at(2 * x, y) + at(2 * x + 1, y) + 1) >> 1,
        _ => {
            let (x, y) = (2 * x, 2 * y);
            (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1) + 2) >> 2
        }
    }
}

fn mean<S: Sample>(to: &mut [S], one: &[i16], other: &[i16], down: u32, most: i32) {
    let half = (1 << down) >> 1;
    for (to, (one, other)) in to.iter_mut().zip(one.iter().zip(other)) {
        let sum = i32::from(*one) + i32::from(*other);
        *to = S::of(((sum + half) >> down).clamp(0, most));
    }
}

fn weighed<S: Sample>(to: &mut [S], one: &[i16], other: &[i16], by: i32, down: u32, most: i32) {
    let half = (1 << down) >> 1;
    for (to, (one, other)) in to.iter_mut().zip(one.iter().zip(other)) {
        let sum = by * i32::from(*one) + (16 - by) * i32::from(*other);
        *to = S::of(((sum + half) >> down).clamp(0, most));
    }
}
