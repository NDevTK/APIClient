//! The samples of a frame, once all of its blocks are read: their prediction (AV1 §7.11), what is added to it (§7.12), and the filters behind each row of superblocks
//! (`filters.rs`).

use std::sync::Arc;

use super::blocks::{Block, Blocks, Transform, Vector, of_level};
use super::filters::Filters;
use super::header::{Header, INTRA, KEPT, Known};
use super::inter::Room;
use super::intra::{self, Around, How, Luma};
use super::residual::transform_size;
use super::sequence::Sequence;
use super::size::Size;
use super::transform::{self, Coefficients};
use crate::{Budget, Frame, Plane, Sample, Taken, Wrong};

/// The samples of the largest block.
const LARGEST: usize = 128 * 128;

/// Where a picture is made.
pub struct Desk<S> {
    /// Of whole superblocks of 128 samples.
    size: [usize; 2],
    pub blocks: Blocks,
    pub planes: [Plane<S>; 3],
    /// Of each plane the last row of the superblocks above, as it was before the filters.
    above: [Vec<S>; 3],
    filters: Filters<S>,
    pub room: Box<Room<S>>,
    /// The two predictions of a block that are mixed, by how much each sample is the first one's, and one that lies over another's edge.
    pub halves: [Vec<i16>; 2],
    pub mask: Vec<u8>,
    pub overlap: Vec<S>,
    coefficients: Box<Coefficients>,
    /// BlockDecoded: each plane's units of the superblock that are there, with those around it, by row and column plus one.
    decoded: Box<[[[bool; 34]; 34]; 3]>,
    _taken: Taken,
}

impl<S: Sample> Desk<S> {
    /// How much of the budget one for a picture of this size has.
    pub fn weight([width, height]: [usize; 2]) -> usize {
        // Its samples, those that filters have beside them, its blocks, and coefficients for half of its samples.
        width * height * (5 * size_of::<S>() + 4)
    }

    /// The first of these that is of this size, or a new one.
    pub fn of(old: &mut Vec<Desk<S>>, size: [usize; 2], budget: &Budget) -> Result<Desk<S>, Wrong> {
        old.retain(|of| of.size == size);
        if let Some(old) = old.pop() {
            return Ok(old);
        }
        let taken = budget.takes(Self::weight(size)).ok_or(Wrong::Full)?;
        Ok(Desk {
            size,
            blocks: Blocks::default(),
            planes: Default::default(),
            above: Default::default(),
            filters: Filters::default(),
            room: Room::new(),
            halves: [0, 1].map(|_| vec![0; LARGEST]),
            mask: vec![0; LARGEST],
            overlap: vec![S::default(); LARGEST],
            coefficients: Coefficients::new(),
            decoded: Box::new([[[false; 34]; 34]; 3]),
            _taken: taken,
        })
    }

    /// Makes room for a frame whose rows are so long as `frame` has them, but for those that are upscaled.
    pub fn begins(&mut self, of: &Sequence, header: &Header, frame: &Frame) {
        let half = S::of(1 << (of.color.depth - 1));
        for plane in 0..3 {
            let [x, y] = of.color.halves(plane);
            let stride = self.size[0] >> x;
            let samples = &mut self.planes[plane].samples;
            // Of a frame without colours chroma is the middle for ever.
            samples.clear();
            samples.resize(stride * (self.size[1] >> y), half);
            self.planes[plane].stride = stride;
            self.above[plane].resize(stride, half);
        }
        self.filters.begins(of, header, frame);
    }
}

/// A frame that another is made from.
#[derive(Clone)]
pub struct Reference {
    pub frame: Arc<Frame>,
    /// RefUpscaledWidth and RefFrameHeight.
    pub size: [usize; 2],
    /// xScale and yScale, where its size is another.
    pub scale: Option<[i64; 2]>,
}

impl Reference {
    /// One of a frame of this size, or none where the two are too far from each other.
    pub fn new(frame: Arc<Frame>, known: &Known, own: [usize; 2]) -> Option<Reference> {
        let size = [known.upscaled_width, known.height];
        let is_fine = |i: usize| 2 * own[i] >= size[i] && own[i] <= 16 * size[i];
        if !is_fine(0) || !is_fine(1) {
            return None;
        }
        let scale = [0, 1].map(|i| (((size[i] << 14) + own[i] / 2) / own[i]) as i64);
        let is_same = scale == [1 << 14; 2];
        Some(Reference {
            frame,
            size,
            scale: (!is_same).then_some(scale),
        })
    }

    pub fn is_scaled(&self) -> bool {
        self.scale.is_some()
    }
}

/// What a picture is made of.
pub struct Rows<'a, S> {
    pub sequence: &'a Sequence,
    pub header: &'a Header,
    pub references: &'a [Option<Reference>; KEPT],
    pub frame: &'a Frame,
    pub desk: &'a mut Desk<S>,
}

/// How far the lists of `Blocks` are used.
struct Next {
    transform: usize,
    level: usize,
}

impl<S: Sample> Rows<'_, S> {
    /// The superblocks of a row, and the filters as far as they go behind it.
    pub fn row(&mut self, row: usize) -> Result<(), Wrong> {
        let across = self.desk.blocks.superblocks_across;
        let side = if self.sequence.is_large { 32 } else { 16 };
        for column in 0..across {
            let [begin, end] = self.desk.blocks.parts[row * across + column];
            self.clears_decoded([row * side, column * side], side);
            let mut next = Next {
                transform: begin.transforms as usize,
                level: begin.levels as usize,
            };
            for number in begin.blocks as usize..end.blocks as usize {
                let block = self.desk.blocks.all[number];
                self.block(&block, number, &mut next)?;
            }
        }
        for plane in 0..3 {
            let [_, y] = self.sequence.color.halves(plane);
            let Plane { samples, stride } = &self.desk.planes[plane];
            let last = (((row + 1) * side * 4) >> y) - 1;
            if let Some(from) = samples.get(last * stride..(last + 1) * stride) {
                self.desk.above[plane].copy_from_slice(from);
            }
        }
        let Desk {
            blocks,
            planes,
            filters,
            ..
        } = &mut *self.desk;
        let end = (row + 1) * side;
        filters.goes_on(blocks, self.sequence, self.header, planes, end, self.frame);
        Ok(())
    }

    /// How many rows of superblocks there are.
    pub fn count(&self) -> usize {
        self.desk.blocks.parts.len() / self.desk.blocks.superblocks_across
    }

    pub fn halves(&self, plane: usize) -> [usize; 2] {
        self.sequence.color.halves(plane).map(usize::from)
    }

    /// clear_block_decoded_flags.
    fn clears_decoded(&mut self, [row, column]: [usize; 2], side: usize) {
        let end = |of: &[usize], at: usize| {
            let end = of.iter().find(|end| **end > at);
            *end.expect("the frame ends behind its superblocks")
        };
        let tiles = &self.header.tiles;
        let (right, below) = (end(&tiles.columns, column), end(&tiles.rows, row));
        for plane in 0..if self.sequence.color.is_mono { 1 } else { 3 } {
            let [x, y] = self.halves(plane);
            let (across, down) = ((right - column) >> x, (below - row) >> y);
            let decoded = &mut self.desk.decoded[plane];
            *decoded = [[false; 34]; 34];
            decoded[0][..=across.min(33)].fill(true);
            // The row behind the last of the superblock's stays as it is.
            for row in &mut decoded[1..=down.min(side >> y)] {
                row[0] = true;
            }
        }
    }

    /// Where a unit of a plane is in `decoded`, but for one that is added.
    fn inside(&self, plane: usize, [column, row]: [usize; 2]) -> [usize; 2] {
        let mask = if self.sequence.is_large { 31 } else { 15 };
        let by = self.halves(plane);
        [column & mask >> by[0], row & mask >> by[1]]
    }

    fn block(&mut self, block: &Block, number: usize, next: &mut Next) -> Result<(), Wrong> {
        let end = next.transform + usize::from(block.transforms);
        if block.is_copied {
            self.copies(block);
        } else if block.is_inter {
            self.predicts(block, number)?;
        } else {
            self.intra(block, next);
            debug_assert_eq!(next.transform, end, "each transform was met");
            return Ok(());
        }
        while next.transform < end {
            let of = self.desk.blocks.transforms[next.transform];
            self.adds(block, &of, next);
        }
        self.has_decoded(block);
        Ok(())
    }

    /// All units of a block that was predicted as a whole are there.
    fn has_decoded(&mut self, block: &Block) {
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        for plane in 0..if block.has_chroma { 3 } else { 1 } {
            let [x, y] = self.halves(plane);
            let [left, top] = self.inside(plane, [column >> x, row >> y]);
            let (w, h) = ((across >> x).max(1), (down >> y).max(1));
            for row in &mut self.desk.decoded[plane][top + 1..][..h] {
                row[left + 1..][..w].fill(true);
            }
        }
    }

    /// The reconstruct process of §7.12.3, of the next transform block.
    fn adds(&mut self, block: &Block, of: &Transform, next: &mut Next) {
        let Desk {
            blocks,
            planes,
            coefficients,
            ..
        } = &mut *self.desk;
        let count = usize::from(of.count);
        let width = 4 << of.size.w.min(3);
        for level in &blocks.levels[next.level..][..count] {
            let (at, value) = of_level(*level);
            coefficients.values[at] = value;
            coefficients.rows = coefficients.rows.max(at / width + 1);
        }
        next.level += count;
        next.transform += 1;
        let Plane { samples, stride } = &mut planes[usize::from(of.plane)];
        let [x, y] = of.at.map(|at| usize::from(at) * 4);
        transform::add(
            &mut samples[y * *stride + x..],
            *stride,
            coefficients,
            of.size,
            of.kind,
            block.is_lossless,
            self.sequence.color.depth,
        );
    }

    /// The residual syntax of §5.11.34 but for what is read: a block that is predicted from what is around each of its transform blocks.
    fn intra(&mut self, block: &Block, next: &mut Next) {
        let [first_row, first_column] = block.at();
        let [across, down] = block.size.units();
        let part = Size::new(block.size.w.min(4), block.size.h.min(4));
        let frame = [self.desk.blocks.across, self.desk.blocks.down];
        // MaxLumaW and MaxLumaH.
        let mut there = [0; 2];
        for row in (first_row..first_row + down).step_by(16) {
            for column in (first_column..first_column + across).step_by(16) {
                for plane in 0..if block.has_chroma { 3 } else { 1 } {
                    let [x, y] = self.halves(plane);
                    let [w, h] =
                        [1 << part.w >> x, 1 << part.h >> y].map(|side: usize| side.max(1));
                    let size = transform_size(block, plane, self.sequence.color.subsampling);
                    let [step_x, step_y] = size.units();
                    for top in (row >> y..(row >> y) + h).step_by(step_y) {
                        for left in (column >> x..(column >> x) + w).step_by(step_x) {
                            if left >= frame[0] >> x || top >= frame[1] >> y {
                                continue;
                            }
                            self.transform_block(block, plane, size, [left, top], &mut there, next);
                        }
                    }
                }
            }
        }
    }

    fn transform_block(
        &mut self,
        block: &Block,
        plane: usize,
        size: Size,
        at: [usize; 2],
        there: &mut [usize; 2],
        next: &mut Next,
    ) {
        let kind = usize::from(plane > 0);
        let [x, y] = self.halves(plane);
        let [row, column] = block.at();
        let first = [column >> x, row >> y];
        let units = size.units();
        let depth = self.sequence.color.depth;
        if block.palettes[kind] > 0 {
            self.palette(block, plane, size, at, first);
        } else {
            let is_from_luma = plane > 0 && block.modes[1] == intra::FROM_LUMA;
            let how = match block.filter {
                Some(filter) if plane == 0 => How::Filter(filter.into()),
                _ if is_from_luma => How::Mode(intra::DC, 0),
                _ => How::Mode(block.modes[kind], block.angles[kind].into()),
            };
            let has_above = block.has_above[kind] || at[1] > first[1];
            let has_left = block.has_left[kind] || at[0] > first[0];
            self.predict_intra(block, plane, size, at, how, [has_above, has_left]);
            if is_from_luma {
                let alpha = block.alphas[plane - 1].into();
                let luma = Luma {
                    by: [x, y],
                    there: *there,
                };
                let at = at.map(|of| of * 4);
                intra::from_luma(&mut self.desk.planes, plane, depth, at, size, alpha, luma);
            }
        }
        if plane == 0 {
            *there = [0, 1].map(|i| (at[i] + units[i]) * 4);
        }
        let of = self.desk.blocks.transforms.get(next.transform);
        let of = of.filter(|of| {
            block.transforms > 0 && usize::from(of.plane) == plane && of.at.map(usize::from) == at
        });
        if let Some(of) = of.copied() {
            self.adds(block, &of, next);
        }
        let [left, top] = self.inside(plane, at);
        for row in &mut self.desk.decoded[plane][top + 1..][..units[1]] {
            row[left + 1..][..units[0]].fill(true);
        }
    }

    /// The intra prediction process of §7.11.2, of a block of a plane at a column and a row of units.
    pub fn predict_intra(
        &mut self,
        block: &Block,
        plane: usize,
        size: Size,
        at: [usize; 2],
        how: How,
        [has_above, has_left]: [bool; 2],
    ) {
        let by = self.halves(plane);
        let units = size.units();
        let [left, top] = self.inside(plane, at);
        let decoded = &self.desk.decoded[plane];
        let is_filtered = self.sequence.intra_edge_filter
            && matches!(how, How::Mode(mode, _) if intra::is_directional(mode));
        let edge_filter = is_filtered.then(|| self.is_beside_smooth(block, plane));
        let sides = [self.desk.blocks.across, self.desk.blocks.down];
        let last = [0, 1].map(|i| ((sides[i] * 4) >> by[i]) - 1);
        let (has_above_right, has_below_left) = (
            decoded[top][left + units[0] + 1],
            decoded[top + units[1] + 1][left],
        );
        let superblock = if self.sequence.is_large { 128 } else { 64 } >> by[1];
        let [x, y] = at.map(|of| of * 4);
        let Desk { planes, above, .. } = &mut *self.desk;
        let Plane { samples, stride } = &mut planes[plane];
        let (before, samples) = samples.split_at_mut(y * *stride);
        let around = Around {
            has_left,
            above: has_above.then(|| match y % superblock {
                0 => &above[plane][..],
                _ => &before[(y - 1) * *stride..],
            }),
            has_above_right,
            has_below_left,
            last: [last[0], last[1] - y],
            edge_filter,
        };
        let depth = self.sequence.color.depth;
        intra::predict(samples, *stride, depth, x, size, how, &around);
    }

    /// The intra filter type process of §7.11.2.8: whether the block above or beside is predicted by a smooth mode.
    fn is_beside_smooth(&self, block: &Block, plane: usize) -> bool {
        let kind = usize::from(plane > 0);
        let [x, y] = self.halves(plane);
        let [row, column] = block.at();
        let is_smooth = |row: usize, column: usize| {
            let of = self.desk.blocks.at(row, column);
            of.references[0] <= INTRA && intra::is_smooth(of.modes[kind])
        };
        let (odd_row, odd_column) = (row & 1, column & 1);
        block.has_above[kind] && is_smooth(row - 1 - (y & odd_row), column + (x & !odd_column & 1))
            || block.has_left[kind]
                && is_smooth(row + (y & !odd_row & 1), column - 1 - (x & odd_column))
    }

    /// §7.11.4 "Palette prediction process".
    fn palette(
        &mut self,
        block: &Block,
        plane: usize,
        size: Size,
        at: [usize; 2],
        first: [usize; 2],
    ) {
        let by = self.halves(plane);
        let Desk { blocks, planes, .. } = &mut *self.desk;
        let palettes = &blocks.palettes[block.palette as usize];
        let colors = &palettes.colors[plane];
        let width = (block.size.samples()[0] >> by[0]).max(4);
        let map = &blocks.maps[palettes.maps[plane.min(1)]..];
        let Plane { samples, stride } = &mut planes[plane];
        let [w, h] = size.samples();
        let [x, y] = [0, 1].map(|i| (at[i] - first[i]) * 4);
        for i in 0..h {
            let to = &mut samples[(at[1] * 4 + i) * *stride + at[0] * 4..][..w];
            let from = &map[(y + i) * width + x..][..w];
            for (to, which) in to.iter_mut().zip(from) {
                *to = S::of(colors[usize::from(*which)].into());
            }
        }
    }

    /// A block that is copied by whole samples of luma from the frame itself (§7.11.3 "Inter prediction process"). Chroma that has half as many is a mean where the
    /// vector is odd, and that of several small blocks goes by the last one's.
    fn copies(&mut self, block: &Block) {
        let [w, h] = block.size.samples();
        let [row, column] = block.at();
        for plane in 0..if block.has_chroma { 3 } else { 1 } {
            let [x, y] = self.halves(plane);
            let sides = [(w >> x).max(4), (h >> y).max(4)];
            let at = [(column >> x) * 4, (row >> y) * 4];
            self.copy_part(plane, at, sides, block.vectors[0]);
        }
    }

    fn copy_part(&mut self, plane: usize, [x, y]: [usize; 2], [w, h]: [usize; 2], vector: Vector) {
        let by = self.halves(plane);
        let Plane { samples, stride } = &mut self.desk.planes[plane];
        let stride = *stride;
        // In halves of the plane's samples.
        let [down, across] =
            [(vector[0], by[1]), (vector[1], by[0])].map(|(of, by)| isize::from(of >> 2) >> by);
        let from = (y as isize + (down >> 1)) * stride as isize + x as isize + (across >> 1);
        let from = usize::try_from(from).expect("a vector that is_mv_valid let through");
        let next = usize::from(across & 1 == 1);
        let below = if down & 1 == 1 { stride } else { 0 };
        let mut made = [S::default(); 128];
        for row in 0..h {
            let from = from + row * stride;
            for (i, to) in made[..w].iter_mut().enumerate() {
                let at = |i: usize| samples[from + i].get();
                let sum = at(i) + at(i + next) + at(i + below) + at(i + next + below);
                *to = S::of((sum + 2) >> 2);
            }
            samples[y * stride + x + row * stride..][..w].copy_from_slice(&made[..w]);
        }
    }
}
