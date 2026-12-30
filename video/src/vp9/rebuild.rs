//! §6.4.21 the samples of a frame, once all of its blocks are read: §8.5 their prediction, §8.6 what is added to it, and §8.8 the filter behind each row of superblocks.

use super::blocks::{Block, Blocks, Column, EIGHT, Residual, Vector, clip, eights, kind};
use super::filter::Filter;
use super::header::Header;
use super::inter::{self, Room, Source};
use super::intra::{self, Edges};
use super::transform;
use crate::frame::BAND;
use crate::{Budget, Frame, Plane, Taken, Wrong};
use std::sync::Arc;

/// Where a picture is made.
pub struct Desk {
    /// Of whole superblocks.
    size: [usize; 2],
    planes: [Plane; 3],
    /// Of each plane the last row of the superblocks above, as it was before the filter.
    above: [Vec<u8>; 3],
    room: Box<Room>,
    _taken: Taken,
}

impl Desk {
    /// How much of the budget one for a picture of this size has.
    pub fn weight([width, height]: [usize; 2]) -> usize {
        // Its samples and blocks, and coefficients for two of three samples.
        width * height * 5
    }

    /// The first of these that is of this size, or a new one.
    pub fn of(old: &mut Vec<Desk>, size: [usize; 2], budget: &Budget) -> Result<Desk, Wrong> {
        old.retain(|of| of.size == size);
        if let Some(old) = old.pop() {
            return Ok(old);
        }
        let taken = budget.takes(Desk::weight(size)).ok_or(Wrong::Full)?;
        let part = |plane: usize| size.map(|of| of >> usize::from(plane > 0));
        let plane = |plane: usize| Plane {
            samples: vec![0; part(plane).iter().product()],
            stride: part(plane)[0],
        };
        Ok(Desk {
            size,
            planes: [0, 1, 2].map(plane),
            above: [0, 1, 2].map(|plane| vec![0; part(plane)[0]]),
            room: Box::default(),
            _taken: taken,
        })
    }
}

/// A picture that another is made from.
pub struct Reference {
    frame: Arc<Frame>,
    /// RefFrameWidth and RefFrameHeight.
    size: [usize; 2],
    /// "xScale" and "yScale", where its size is another, or none where they go beyond what is allowed.
    scale: Option<Option<[i64; 2]>>,
}

/// The size of a frame without the samples that are not shown.
pub fn shown(frame: &Frame) -> [usize; 2] {
    let [_, right, _, bottom] = frame.crop.map(|of| of as usize);
    [frame.width - right, frame.height - bottom]
}

impl Reference {
    /// One of a frame of this size.
    pub fn new(frame: Arc<Frame>, own: [usize; 2]) -> Reference {
        let size = shown(&frame);
        let scale = (size != own).then(|| {
            let is_fine = |i: usize| 2 * own[i] >= size[i] && own[i] <= 16 * size[i];
            let one = |i: usize| ((size[i] << 14) / own[i]) as i64;
            (is_fine(0) && is_fine(1)).then(|| [one(0), one(1)])
        });
        Reference { frame, size, scale }
    }
}

/// What a picture is made of.
pub struct Making<'a> {
    pub header: &'a Header,
    pub blocks: &'a Blocks,
    pub residuals: &'a [Residual],
    pub references: &'a [Option<Reference>; 3],
    pub filter: Option<Filter>,
    pub frame: &'a Frame,
    pub desk: &'a mut Desk,
}

/// How far the residuals of a column of tiles are used.
struct Next<'a> {
    counts: std::slice::Iter<'a, u16>,
    levels: &'a [u32],
}

impl<'a> Next<'a> {
    fn levels(&mut self) -> &'a [u32] {
        let count = self.counts.next().map_or(0, |of| usize::from(*of));
        let (own, rest) = self.levels.split_at(count);
        self.levels = rest;
        own
    }
}

impl Making<'_> {
    /// All of it, each band as soon as it changes no more.
    pub fn makes(mut self) -> Result<(), Wrong> {
        let rows = self.header.eights()[1].div_ceil(8);
        for row in 0..rows {
            let blocks = self.blocks;
            for (column, residual) in blocks.columns.iter().zip(self.residuals) {
                self.superblocks(column, residual, row)?;
            }
            for (plane, above) in self.desk.planes.iter().zip(&mut self.desk.above) {
                let side = plane.samples.len() / plane.stride / rows;
                let last = ((row + 1) * side - 1) * plane.stride;
                above.copy_from_slice(&plane.samples[last..][..plane.stride]);
            }
            if let Some(filter) = &self.filter {
                filter.row(self.blocks, &mut self.desk.planes, 8 * row);
            }
            // The filter of the next row changes the last of this one.
            const _: () = assert!(BAND == 64);
            if row > 0 {
                self.frame.gives(row - 1, &self.desk.planes);
            }
        }
        self.frame.gives(rows - 1, &self.desk.planes);
        Ok(())
    }

    fn superblocks(&mut self, column: &Column, of: &Residual, row: usize) -> Result<(), Wrong> {
        let begin = of.begins[row];
        let end = of
            .begins
            .get(row + 1)
            .map_or(column.blocks.len(), |of| of[0]);
        let mut next = Next {
            counts: of.counts[begin[1]..].iter(),
            levels: &of.levels[begin[2]..],
        };
        for block in &column.blocks[begin[0]..end] {
            self.block(block, column.columns.start, &mut next)?;
        }
        Ok(())
    }

    /// §6.4.21 Residual syntax, but for what is read. `first`: where the tile begins.
    fn block(&mut self, block: &Block, first: usize, next: &mut Next<'_>) -> Result<(), Wrong> {
        let what = &block.what;
        if what.is_inter() {
            self.predicts(block)?;
            if what.skips {
                return Ok(());
            }
        }
        let [columns, rows] = self.header.eights();
        let (row, column) = (usize::from(block.row), usize::from(block.column));
        for plane in 0..3 {
            let by = usize::from(plane > 0);
            let size = usize::from(if by > 0 {
                what.uv_transform()
            } else {
                what.transform
            });
            let (step, fours) = (1 << size, eights(what.size).map(|of| (2 * of) >> by));
            let ends = [columns - column, rows - row].map(|of| (2 * of) >> by);
            let [left, top] = [column, row].map(|of| (8 * of) >> by);
            for y in (0..fours[1].min(ends[1])).step_by(step) {
                for x in (0..fours[0].min(ends[0])).step_by(step) {
                    let at = [left + 4 * x, top + 4 * y];
                    if !what.is_inter() {
                        let has = [row > 0 || y > 0, column > first || x > 0];
                        let is_last = x + step >= fours[0];
                        let mode = match plane {
                            0 if what.size < EIGHT => what.modes[2 * y + x],
                            0 => what.mode,
                            _ => what.uv_mode,
                        };
                        self.intra(plane, at, size, mode, has, !is_last);
                        if what.skips {
                            continue;
                        }
                    }
                    let levels = next.levels();
                    if levels.is_empty() {
                        continue;
                    }
                    let plane = &mut self.desk.planes[plane];
                    let to = &mut plane.samples[at[1] * plane.stride + at[0]..];
                    if self.header.is_lossless {
                        transform::lossless(levels, to, plane.stride);
                        continue;
                    }
                    let kind = if by > 0 {
                        0
                    } else {
                        kind(what, false, 2 * y + x)
                    };
                    transform::rebuild(size, kind, levels, to, plane.stride);
                }
            }
        }
        Ok(())
    }

    /// §8.5.1 Intra prediction process. `has`: whether there is something above and at the left. `has_more`: "notOnRight".
    fn intra(
        &mut self,
        plane: usize,
        [x, y]: [usize; 2],
        size: usize,
        mode: u8,
        has: [bool; 2],
        has_more: bool,
    ) {
        let by = usize::from(plane > 0);
        let [width, height] = self.header.eights().map(|of| (8 * of) >> by);
        let side = 4 << size;
        let Plane { samples, stride } = &mut self.desk.planes[plane];
        let stride = *stride;
        let mut edges = Edges {
            above: [127; 65],
            left: [129; 32],
            has,
        };
        if has[0] {
            let row = match y % (64 >> by) {
                0 => &self.desk.above[plane],
                _ => &samples[(y - 1) * stride..][..stride],
            };
            let count = if has_more && size == 0 {
                2 * side
            } else {
                side
            };
            let from = &row[x..width.min(x + count)];
            let (own, beyond) = edges.above[1..=2 * side].split_at_mut(from.len());
            own.copy_from_slice(from);
            beyond.fill(from[from.len() - 1]);
            edges.above[0] = if has[1] { row[x - 1] } else { 129 };
        }
        if has[1] {
            let count = side.min(height - y);
            for (i, to) in edges.left[..side].iter_mut().enumerate() {
                *to = samples[(y + i.min(count - 1)) * stride + x - 1];
            }
        }
        intra::predict(mode, size, &edges, &mut samples[y * stride + x..], stride);
    }

    /// §8.5.2 Inter prediction process, of all planes.
    fn predicts(&mut self, block: &Block) -> Result<(), Wrong> {
        let what = &block.what;
        let [w, h] = eights(what.size).map(|of| 8 * of);
        let is_split = what.size < EIGHT;
        let count = if what.is_single() { 1 } else { 2 };
        for list in 0..count {
            let reference = &self.references[usize::from(what.references[list]) - 1];
            let reference = reference.as_ref().ok_or(Wrong::Broken)?;
            let vectors = &block.vectors[list];
            if is_split {
                for (i, vector) in vectors.iter().enumerate() {
                    let at = [4 * (i % 2), 4 * (i / 2)];
                    self.predict(block, reference, 0, [at, [4, 4]], *vector, list > 0)?;
                }
            } else {
                self.predict(block, reference, 0, [[0, 0], [w, h]], vectors[0], list > 0)?;
            }
            // §8.5.2.1 Motion vector selection process.
            let vector = match is_split {
                false => vectors[0],
                true => [0, 1].map(|i| {
                    let sum: i32 = vectors.iter().map(|of| i32::from(of[i])).sum();
                    ((if sum < 0 { sum - 2 } else { sum + 2 }) / 4) as i16
                }),
            };
            for plane in 1..3 {
                let size = [w / 2, h / 2];
                self.predict(block, reference, plane, [[0, 0], size], vector, list > 0)?;
            }
        }
        Ok(())
    }

    /// A part of a block, by where it begins in it and its size.
    fn predict(
        &mut self,
        block: &Block,
        reference: &Reference,
        plane: usize,
        [part, size]: [[usize; 2]; 2],
        vector: Vector,
        is_second: bool,
    ) -> Result<(), Wrong> {
        let by = u32::from(plane > 0);
        let place = [block.column, block.row].map(usize::from);
        let at = [0, 1].map(|i| ((8 * place[i]) >> by) + part[i]);
        // §8.5.2.2 Motion vector clamping process, the column first.
        let sides = eights(block.what.size);
        let all = self.header.eights();
        let vector = [0, 1].map(|i| {
            let [place, side, all] = [place[i], sides[i], all[i]].map(|of| of as i32);
            let near = -(place * 8 * 16) >> by;
            let far = ((all - side - place) * 8 * 16) >> by;
            let beyond = (4 + ((side * 8) >> by)) << 4;
            let of = (2 * i32::from(vector[1 - i])) >> by;
            clip(near - beyond, far + beyond - 16, of)
        });
        // §8.5.2.3 Motion vector scaling process.
        let (mut from, mut step) = ([0; 2], [16; 2]);
        match reference.scale {
            None => from = [0, 1].map(|i| ((at[i] as i32) << 4) + vector[i]),
            Some(None) => return Err(Wrong::Broken),
            Some(Some(scale)) => {
                for i in 0..2 {
                    let scaled = |of: i64| ((of * scale[i]) >> 14) as i32;
                    let luma = (at[i] << by) as i64;
                    let part = scaled(16 * luma) & 15;
                    from[i] = (scaled(at[i] as i64) << 4) + scaled(i64::from(vector[i])) + part;
                    step[i] = scaled(16);
                }
            }
        }
        let last = reference.size.map(|of| (of.div_ceil(1 << by)) as i32 - 1);
        let lowest = ((from[1] + step[1] * (size[1] as i32 - 1)) >> 4) + 4;
        let row = lowest.clamp(0, last[1]) as usize;
        if !reference.frame.has(row << by) {
            return Err(Wrong::Broken);
        }
        let source = Source {
            frame: &reference.frame,
            plane,
            last,
        };
        let Plane { samples, stride } = &mut self.desk.planes[plane];
        let to = (&mut samples[at[1] * *stride + at[0]..], *stride);
        let filter = block.what.filter;
        match reference.scale {
            None => inter::predict(
                source,
                filter,
                from,
                size,
                to,
                is_second,
                &mut self.desk.room,
            ),
            _ => inter::scaled(source, filter, from, step, size, to, is_second),
        }
        Ok(())
    }
}
