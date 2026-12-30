//! §6.4 the tiles of a frame, as far as they are read: what each block is, its motion, and the coefficients of its transforms. Nothing here looks at a sample.

use super::bits::Reader;
use super::header::{Header, REFERENCE, SEGMENTS, SKIP, SWITCHABLE};
use super::probabilities::*;
use super::scans::{SCANS, TAILS};
use super::tables::{KEY_PARTITION, KEY_UV_MODE, KEY_Y_MODE};
use crate::Wrong;
use std::ops::Range;

/// Clip3, where the first limit goes before the second if they are no range.
pub fn clip(least: i32, most: i32, of: i32) -> i32 {
    if of < least { least } else { of.min(most) }
}

/// In eighths of a sample, first that of the row.
pub type Vector = [i16; 2];

/// §7.4.3 "subsize": some of the sizes of a block, by their numbers there.
pub const EIGHT: u8 = 3;
const LARGEST: u8 = 12;

/// §10.2 b_width_log2_lookup and b_height_log2_lookup: how many blocks of 4x4 lie beside each other in one, and below each other.
pub const SIDES: [[u8; 2]; 13] = [
    [0, 0],
    [0, 1],
    [1, 0],
    [1, 1],
    [1, 2],
    [2, 1],
    [2, 2],
    [2, 3],
    [3, 2],
    [3, 3],
    [3, 4],
    [4, 3],
    [4, 4],
];

/// How many blocks of 8x8 a block is wide and high.
#[inline]
pub fn eights(size: u8) -> [usize; 2] {
    SIDES[usize::from(size)]
        .map(|of| 1 << of >> 1)
        .map(|of: usize| of.max(1))
}

/// §7.4.10 DC_PRED, and §7.4.11 the modes of inter prediction.
pub const DC_PRED: u8 = 0;
pub const NEAREST: u8 = 10;
pub const NEAR: u8 = 11;
pub const ZERO: u8 = 12;
pub const NEW: u8 = 13;

/// What a block is beside its motion.
#[derive(Clone, Copy, Debug)]
pub struct What {
    pub size: u8,
    /// `y_mode`, and `sub_modes` where it is intra.
    pub mode: u8,
    pub modes: [u8; 4],
    pub uv_mode: u8,
    pub transform: u8,
    /// `skip`, which is also so where it could have coefficients and has none.
    pub skips: bool,
    /// `interp_filter`.
    pub filter: u8,
    /// `ref_frame`, where 0 stands for its own samples in the first, and for none in the second.
    pub references: [u8; 2],
    pub segment: u8,
}

impl What {
    #[inline]
    pub fn is_inter(&self) -> bool {
        self.references[0] > 0
    }

    pub fn is_single(&self) -> bool {
        self.references[1] == 0
    }

    fn has(&self, reference: u8) -> bool {
        self.references.contains(&reference)
    }

    /// §6.4.22 Get uv size syntax, for planes of half as many columns and rows.
    #[inline]
    pub fn uv_transform(&self) -> u8 {
        let [w, h] = SIDES[usize::from(self.size)];
        self.transform.min(w.min(h).max(1) - 1)
    }
}

#[derive(Clone, Debug)]
pub struct Block {
    /// MiRow and MiCol.
    pub row: u16,
    pub column: u16,
    pub what: What,
    /// `BlockMvs`, of the four blocks of 4x4 for each reference.
    pub vectors: [[Vector; 4]; 2],
}

/// The blocks of all tiles that lie below each other.
pub struct Column {
    /// Which blocks of 8x8 of a row, and how many rows there are.
    pub columns: Range<usize>,
    pub rows: usize,
    /// For each of them the number of the block that it is in.
    grid: Vec<u32>,
    pub blocks: Vec<Block>,
}

/// What the blocks of such tiles have beside their prediction.
#[derive(Default)]
pub struct Residual {
    /// How many coefficients each transform has, in the order in which they are read, of those that lie in the picture and whose block has some.
    pub counts: Vec<u16>,
    /// Those that are not 0: in the high half their place in the block, and in the low one what is transformed.
    pub levels: Vec<u32>,
    /// How many blocks and of these two there were before each row of superblocks.
    pub begins: Vec<[usize; 3]>,
}

impl Column {
    fn new(columns: Range<usize>, rows: usize) -> Column {
        Column {
            grid: vec![0; columns.len() * rows],
            columns,
            rows,
            blocks: Vec::new(),
        }
    }

    /// The block that is at a place of the picture.
    #[inline]
    pub fn at(&self, row: usize, column: usize) -> &Block {
        let at = row * self.columns.len() + column - self.columns.start;
        &self.blocks[self.grid[at] as usize]
    }
}

/// All blocks of a frame.
pub struct Blocks {
    pub columns: Vec<Column>,
    /// In which of them each superblock of a row lies.
    of: Vec<u8>,
}

impl Blocks {
    #[inline]
    pub fn column(&self, column: usize) -> &Column {
        &self.columns[usize::from(self.of[column / 8])]
    }

    #[inline]
    pub fn at(&self, row: usize, column: usize) -> &Block {
        self.column(column).at(row, column)
    }

    /// `SegmentIds`.
    pub fn segments(&self, [columns, rows]: [usize; 2]) -> Vec<u8> {
        let mut all = vec![0; columns * rows];
        for of in self.columns.iter().flat_map(|of| &of.blocks) {
            let [w, h] = eights(of.what.size);
            let (row, column) = (usize::from(of.row), usize::from(of.column));
            let end = (column + w).min(columns);
            for row in row..(row + h).min(rows) {
                all[row * columns..][column..end].fill(of.what.segment);
            }
        }
        all
    }
}

/// What is taken from the frame before.
pub struct Before<'a> {
    /// `PrevMvs` and `PrevRefFrames`, where UsePrevFrameMvs.
    pub blocks: Option<&'a Blocks>,
    /// `PrevSegmentIds`.
    pub segments: &'a [u8],
}

/// §8.6.1 get_dc_quant and get_ac_quant: for luma and for chroma, by the segment.
pub type Quantizers = [[[i32; 2]; 2]; SEGMENTS];

/// What the tiles of a frame are read by.
pub struct Frame<'a> {
    pub header: &'a Header,
    pub modes: &'a Modes,
    pub features: &'a [[Option<i32>; 4]; SEGMENTS],
    pub probabilities: &'a Probabilities,
    pub quantizers: &'a Quantizers,
    pub before: Before<'a>,
}

/// §6.4.1 Get tile offset syntax: where the tiles begin and end.
fn offsets(eights: usize, log2: usize) -> Vec<usize> {
    let all = eights.div_ceil(8);
    let one = |i: usize| (((i * all) >> log2) * 8).min(eights);
    (0..=1 << log2).map(one).collect()
}

/// §6.4 Decode tiles syntax.
pub fn read(frame: &Frame<'_>, bytes: &[u8]) -> Result<(Blocks, Vec<Residual>, Counts), Wrong> {
    let [columns, rows] = frame.header.eights();
    let ([wide, high], mut rest) = (frame.header.tiles, bytes);
    let (columns, rows) = (offsets(columns, wide), offsets(rows, high));
    let count = (columns.len() - 1) * (rows.len() - 1);
    let mut tiles = Vec::with_capacity(count);
    for i in 0..count {
        let mut long = rest.len();
        if i + 1 < count {
            let (size, more) = rest.split_first_chunk().ok_or(Wrong::Broken)?;
            (long, rest) = (u32::from_be_bytes(*size) as usize, more);
        }
        let (own, more) = rest.split_at_checked(long).ok_or(Wrong::Broken)?;
        tiles.push(own);
        rest = more;
    }
    let mut counts = Counts::default();
    let (mut all, mut residuals) = (Vec::new(), Vec::new());
    for (i, part) in columns.windows(2).enumerate() {
        let mut worker = Worker::new(frame, part[0]..part[1], &mut counts);
        for (row, part) in rows.windows(2).enumerate() {
            worker.tile(tiles[row * (columns.len() - 1) + i], part[0]..part[1])?;
        }
        all.push(worker.column);
        residuals.push(worker.residual);
    }
    let mut of = Vec::new();
    for (i, one) in all.iter().enumerate() {
        of.resize(one.columns.end.div_ceil(8), i as u8);
    }
    Ok((Blocks { columns: all, of }, residuals, counts))
}

/// §7.4.1 clear_above_context and §7.4.2 clear_left_context: what the blocks above or at the left leave to the contexts.
struct Beside {
    /// AboveNonzeroContext, of each plane, by blocks of 4x4. None is set beyond the edge of the picture.
    nonzero: [Vec<bool>; 3],
    partition: Vec<u8>,
    is_predicted: Vec<bool>,
}

impl Beside {
    fn new(eights: usize) -> Beside {
        Beside {
            nonzero: [0; 3].map(|_| vec![false; 2 * eights + 16]),
            partition: vec![0; eights + 8],
            is_predicted: vec![false; eights + 8],
        }
    }

    fn clears(&mut self) {
        self.nonzero.iter_mut().for_each(|of| of.fill(false));
        self.partition.fill(0);
        self.is_predicted.fill(false);
    }
}

struct Worker<'a, 'b> {
    frame: &'b Frame<'a>,
    reader: Reader<'b>,
    counts: &'b mut Counts,
    column: Column,
    residual: Residual,
    above: Beside,
    left: Beside,
    /// Of each coefficient of the block that is read the class of its size, `TokenCache`.
    classes: [u8; 1024],
}

/// A block that is read, and those beside it.
#[derive(Clone, Copy)]
struct Place {
    row: usize,
    column: usize,
    size: u8,
    above: Option<What>,
    left: Option<What>,
}

impl<'a, 'b> Worker<'a, 'b> {
    fn new(frame: &'b Frame<'a>, columns: Range<usize>, counts: &'b mut Counts) -> Worker<'a, 'b> {
        Worker {
            above: Beside::new(columns.len()),
            left: Beside::new(8),
            column: Column::new(columns, frame.header.eights()[1]),
            // Each tile has its own.
            reader: Reader::new(&[0]).expect("a byte"),
            residual: Residual::default(),
            frame,
            counts,
            classes: [0; 1024],
        }
    }

    /// §6.4.2 Decode tile syntax.
    fn tile(&mut self, bytes: &'b [u8], rows: Range<usize>) -> Result<(), Wrong> {
        self.reader = Reader::new(bytes)?;
        for row in rows.step_by(8) {
            self.left.clears();
            let of = &mut self.residual;
            let begin = [self.column.blocks.len(), of.counts.len(), of.levels.len()];
            of.begins.push(begin);
            for column in self.column.columns.clone().step_by(8) {
                self.partition(row, column, LARGEST)?;
            }
        }
        Ok(())
    }

    /// §6.4.3 Decode partition syntax, of a square of blocks.
    fn partition(&mut self, row: usize, column: usize, size: u8) -> Result<(), Wrong> {
        let [columns, rows] = self.frame.header.eights();
        if row >= rows || column >= columns {
            return Ok(());
        }
        let wide = eights(size)[0];
        let half = wide / 2;
        let [has_rows, has_columns] = [row + half < rows, column + half < columns];
        let own = column - self.column.columns.start;
        let bit = 8 / wide as u8;
        let above = usize::from(self.above.partition[own] & bit > 0);
        let left = usize::from(self.left.partition[row % 8] & bit > 0);
        let context = wide.ilog2() as usize * 4 + left * 2 + above;
        let probabilities = match self.frame.header.is_intra {
            true => &KEY_PARTITION[context],
            false => &self.frame.probabilities.partition[context],
        };
        let reader = &mut self.reader;
        let what = match [has_rows, has_columns] {
            [true, true] => reader.tree(&PARTITION, |node| probabilities[node]),
            [false, true] => 1 + 2 * reader.bit(probabilities[1]),
            [true, false] => 2 + reader.bit(probabilities[2]),
            _ => 3,
        };
        self.counts.partition[context][what] += 1;
        // §10.2 subsize_lookup.
        let part = match what {
            0 => size,
            1 => size - 1,
            2 => size - 2,
            _ => size - 3,
        };
        if what == 3 && part >= EIGHT {
            for (row, column) in [
                (row, column),
                (row, column + half),
                (row + half, column),
                (row + half, column + half),
            ] {
                self.partition(row, column, part)?;
            }
            return Ok(());
        }
        self.block(row, column, part)?;
        if part >= EIGHT {
            if what == 1 && has_rows {
                self.block(row + half, column, part)?;
            }
            if what == 2 && has_columns {
                self.block(row, column + half, part)?;
            }
        }
        let [w, h] = SIDES[usize::from(part)].map(|of| 15 >> of);
        self.above.partition[own..own + wide].fill(w);
        self.left.partition[row % 8..][..wide].fill(h);
        Ok(())
    }

    /// §6.4.4 Decode block syntax.
    fn block(&mut self, row: usize, column: usize, size: u8) -> Result<(), Wrong> {
        let place = Place {
            row,
            column,
            size,
            above: (row > 0).then(|| self.column.at(row - 1, column).what),
            left: (column > self.column.columns.start)
                .then(|| self.column.at(row, column - 1).what),
        };
        let mut block = match self.frame.header.is_intra {
            true => self.key(&place),
            false => self.inter(&place)?,
        };
        self.coefficients(&place, &mut block.what);
        let [w, h] = eights(size);
        let wide = self.column.columns.len();
        let from = column - self.column.columns.start;
        let end = (from + w).min(wide);
        let number = self.column.blocks.len() as u32;
        for row in row..(row + h).min(self.column.rows) {
            self.column.grid[row * wide..][from..end].fill(number);
        }
        self.column.blocks.push(block);
        Ok(())
    }

    /// §6.4.9 Segmentation feature active syntax: what the segment says there.
    fn feature(&self, segment: u8, which: usize) -> Option<i32> {
        let features = &self.frame.features[usize::from(segment)];
        features[which].filter(|_| self.frame.header.segments.is_some())
    }

    /// §6.4.8 Skip syntax.
    fn skips(&mut self, place: &Place, segment: u8) -> bool {
        if self.feature(segment, SKIP).is_some() {
            return true;
        }
        let is = |of: Option<What>| usize::from(of.is_some_and(|of| of.skips));
        let context = is(place.above) + is(place.left);
        let is = self.reader.is(self.frame.probabilities.skip[context]);
        self.counts.skip[context][usize::from(is)] += 1;
        is
    }

    /// §6.4.10 Tx size syntax.
    fn transform(&mut self, place: &Place, is_asked: bool) -> u8 {
        let [w, h] = SIDES[usize::from(place.size)];
        let most = w.min(h).min(3);
        if !is_asked || !self.frame.modes.is_selected || place.size < EIGHT {
            return most.min(self.frame.modes.transform as u8);
        }
        let one = |of: Option<What>| {
            of.map(|of| match of.skips {
                true => most,
                false => of.transform,
            })
        };
        let (above, left) = (one(place.above), one(place.left));
        let sum = match (above, left) {
            (Some(above), Some(left)) => above + left,
            (Some(one), None) | (None, Some(one)) => 2 * one,
            _ => 2 * most,
        };
        let (context, most) = (usize::from(sum > most), usize::from(most));
        let probabilities = &self.frame.probabilities.tx[most][context];
        let size = (self.reader).tree(TX_SIZE[most], |node| probabilities[node]);
        self.counts.tx[most][context][size] += 1;
        size as u8
    }

    fn segment(&mut self, probabilities: &[u8; 7]) -> u8 {
        self.reader.tree(&SEGMENT, |node| probabilities[node]) as u8
    }

    /// §6.4.6 Intra frame mode info syntax.
    fn key(&mut self, place: &Place) -> Block {
        let map = self.frame.header.segments.as_ref().and_then(|of| of.map);
        let segment = map.map_or(0, |of| self.segment(&of));
        let skips = self.skips(place, segment);
        let transform = self.transform(place, true);
        let modes = self.modes(place.size, |worker, [x, y], modes| {
            let above = match y {
                0 => place.above.map_or(DC_PRED, |of| of.modes[2 + x]),
                _ => modes[x],
            };
            let left = match x {
                0 => place.left.map_or(DC_PRED, |of| of.modes[1 + 2 * y]),
                _ => modes[2 * y],
            };
            let of = &KEY_Y_MODE[usize::from(above)][usize::from(left)];
            worker.reader.tree(&INTRA_MODE, |node| of[node]) as u8
        });
        let of = &KEY_UV_MODE[usize::from(modes[3])];
        let uv_mode = self.reader.tree(&INTRA_MODE, |node| of[node]) as u8;
        place.intra(modes, uv_mode, transform, skips, segment)
    }

    /// Reads the mode of each of its blocks of 4x4, those that have one together once.
    fn modes(
        &mut self,
        size: u8,
        mut one: impl FnMut(&mut Self, [usize; 2], &[u8; 4]) -> u8,
    ) -> [u8; 4] {
        let mut modes = [0; 4];
        if size >= EIGHT {
            return [one(self, [0, 0], &modes); 4];
        }
        let [w, h] = SIDES[usize::from(size)].map(|of| 1 << of);
        for y in (0..2).step_by(h) {
            for x in (0..2).step_by(w) {
                let mode = one(self, [x, y], &modes);
                for i in 0..w * h {
                    modes[(y + i / w) * 2 + x + i % w] = mode;
                }
            }
        }
        modes
    }

    /// §6.4.11 Inter frame mode info syntax.
    fn inter(&mut self, place: &Place) -> Result<Block, Wrong> {
        let segment = self.inter_segment(place);
        let skips = self.skips(place, segment);
        // §6.4.13 Is inter syntax.
        let said = self.feature(segment, REFERENCE);
        let is_inter = match said {
            Some(reference) => reference > 0,
            None => {
                let is = |of: Option<What>| of.map(|of| !of.is_inter());
                let context = match (is(place.above), is(place.left)) {
                    (Some(true), Some(true)) => 3,
                    (Some(above), Some(left)) => usize::from(above || left),
                    (Some(one), None) | (None, Some(one)) => 2 * usize::from(one),
                    _ => 0,
                };
                let is = self.reader.is(self.frame.probabilities.is_inter[context]);
                self.counts.is_inter[context][usize::from(is)] += 1;
                is
            }
        };
        let transform = self.transform(place, !skips || !is_inter);
        if !is_inter {
            // §6.4.15 Intra block mode info syntax.
            let probabilities = self.frame.probabilities;
            // §10.2 size_group_lookup.
            let [w, h] = SIDES[usize::from(place.size)];
            let context = usize::from(w.min(h).min(3));
            let modes = self.modes(place.size, |worker, _, _| {
                let of = &probabilities.y_mode[context];
                let mode = worker.reader.tree(&INTRA_MODE, |node| of[node]);
                worker.counts.y_mode[context][mode] += 1;
                mode as u8
            });
            let own = usize::from(modes[3]);
            let of = &probabilities.uv_mode[own];
            let uv_mode = self.reader.tree(&INTRA_MODE, |node| of[node]);
            self.counts.uv_mode[own][uv_mode] += 1;
            return Ok(place.intra(modes, uv_mode as u8, transform, skips, segment));
        }
        let references = match said {
            Some(one) => [one as u8, 0],
            None => self.references(place)?,
        };
        let what = What {
            size: place.size,
            mode: ZERO,
            modes: [DC_PRED; 4],
            uv_mode: DC_PRED,
            transform,
            skips,
            filter: 0,
            references,
            segment,
        };
        self.motion(place, what)
    }

    /// §6.4.12 Inter segment id syntax.
    fn inter_segment(&mut self, place: &Place) -> u8 {
        let Some(segments) = &self.frame.header.segments else {
            return 0;
        };
        let (map, by) = (segments.map, segments.predicted);
        if let (Some(map), None) = (map, by) {
            return self.segment(&map);
        }
        // §6.4.14 Get segment id syntax.
        let [columns, rows] = self.frame.header.eights();
        let [w, h] = eights(place.size);
        let end = (place.column + w).min(columns);
        let of = place.row..(place.row + h).min(rows);
        let all = self.frame.before.segments;
        let all = of.flat_map(|row| &all[row * columns..][place.column..end]);
        let before = all.min().map_or(0, |of| *of);
        let (Some(map), Some(by)) = (map, by) else {
            return before;
        };
        let (column, row) = (place.column - self.column.columns.start, place.row % 8);
        let context = [self.above.is_predicted[column], self.left.is_predicted[row]];
        let is = self
            .reader
            .is(by[context.map(usize::from).iter().sum::<usize>()]);
        self.above.is_predicted[column..][..w].fill(is);
        self.left.is_predicted[row..][..h].fill(is);
        if is { before } else { self.segment(&map) }
    }

    /// §6.4.17 Ref frames syntax.
    fn references(&mut self, place: &Place) -> Result<[u8; 2], Wrong> {
        let probabilities = self.frame.probabilities;
        let compound = self.frame.header.compound();
        let is_compound = match self.frame.modes.references {
            References::Single => false,
            References::Compound => true,
            References::Select => {
                let (fixed, _) = compound.ok_or(Wrong::Broken)?;
                let context = place.compound(fixed);
                let is = self.reader.is(probabilities.comp_mode[context]);
                self.counts.comp_mode[context][usize::from(is)] += 1;
                is
            }
        };
        if is_compound {
            let (fixed, either) = compound.ok_or(Wrong::Broken)?;
            let at = usize::from(self.frame.header.biases[usize::from(fixed)]);
            let context = place.second(fixed, either, 1 - at);
            let which = self.reader.bit(probabilities.comp_ref[context]);
            self.counts.comp_ref[context][which] += 1;
            let mut all = [fixed; 2];
            all[1 - at] = either[which];
            return Ok(all);
        }
        let mut one = |i: usize, context: usize| {
            let is = self.reader.is(probabilities.single_ref[context][i]);
            self.counts.single_ref[context][i][usize::from(is)] += 1;
            is
        };
        let first = match one(0, place.is_other_than_last()) {
            false => 1,
            true => 2 + u8::from(one(1, place.is_other_than_golden())),
        };
        Ok([first, 0])
    }

    /// §6.4.16 Inter block mode info syntax, behind the frames that it takes samples from.
    fn motion(&mut self, place: &Place, mut what: What) -> Result<Block, Wrong> {
        let header = self.frame.header;
        let count = if what.is_single() { 1 } else { 2 };
        let (mut near, mut context) = ([[[0; 2]; 2]; 2], 0);
        for i in 0..count {
            let (mut all, mode) = self.candidates(place, what.references[i], None);
            if i == 0 {
                context = mode;
            }
            // §6.5.12 Find best ref mvs syntax.
            for of in &mut all {
                if !header.is_precise || !is_small(*of) {
                    // Those that are odd go nearer to 0.
                    *of = of.map(|of| of - (of & 1) * of.signum());
                }
                *of = place.clamps(header, *of, (160 - 4) << 3);
            }
            near[i] = all;
        }
        let is_split = place.size < EIGHT;
        if self.feature(what.segment, SKIP).is_some() {
            if is_split {
                return Err(Wrong::Broken);
            }
        } else if !is_split {
            what.mode = self.mode(usize::from(context));
        }
        what.filter = header.filter;
        if header.filter == SWITCHABLE {
            // §9.3.2: 3 stands for none.
            let one = |of: Option<What>| of.filter(What::is_inter).map_or(3, |of| of.filter);
            let context = match (one(place.left), one(place.above)) {
                (left, above) if left == above => left,
                (3, one) | (one, 3) => one,
                _ => 3,
            };
            let context = usize::from(context);
            let of = &self.frame.probabilities.interp_filter[context];
            let filter = self.reader.tree(&INTERP_FILTER, |node| of[node]);
            self.counts.interp_filter[context][filter] += 1;
            what.filter = filter as u8;
        }
        let mut vectors = [[[0; 2]; 4]; 2];
        let best = near.map(|of| of[0]);
        if !is_split {
            for i in 0..count {
                vectors[i] = [self.vector(what.mode, near[i], best[i]); 4];
            }
        } else {
            let [w, h] = SIDES[usize::from(place.size)].map(|of| 1 << of);
            for (y, x) in (0..2)
                .step_by(h)
                .flat_map(|y| (0..2).step_by(w).map(move |x| (y, x)))
            {
                what.mode = self.mode(usize::from(context));
                let at = 2 * y + x;
                let mut own = [[0; 2]; 2];
                for i in 0..count {
                    let mut near = [[0; 2]; 2];
                    if matches!(what.mode, NEAREST | NEAR) {
                        let (all, _) = self.candidates(place, what.references[i], Some(at));
                        near = beside(at, &vectors[i], all);
                    }
                    own[i] = near[usize::from(what.mode == NEAR)];
                }
                for i in 0..count {
                    let own = self.vector(what.mode, [own[i]; 2], best[i]);
                    for of in 0..w * h {
                        vectors[i][at + of / w * 2 + of % w] = own;
                    }
                }
            }
        }
        Ok(place.block(what, vectors))
    }

    /// `inter_mode`.
    fn mode(&mut self, context: usize) -> u8 {
        let of = &self.frame.probabilities.inter_mode[context];
        let mode = self.reader.tree(&INTER_MODE, |node| of[node]);
        self.counts.inter_mode[context][mode] += 1;
        NEAREST + mode as u8
    }

    /// §6.4.18 Assign MV syntax.
    fn vector(&mut self, mode: u8, near: [Vector; 2], best: Vector) -> Vector {
        match mode {
            NEAREST => near[0],
            NEAR => near[1],
            NEW => {
                // §6.4.19 MV syntax.
                let is_precise = self.frame.header.is_precise && is_small(best);
                let of = &self.frame.probabilities.mv_joint;
                let joint = self.reader.tree(&MV_JOINT, |node| of[node]);
                self.counts.mv_joint[joint] += 1;
                let mut new = best;
                for (i, of) in new.iter_mut().enumerate() {
                    if joint >> (1 - i) & 1 != 0 {
                        *of = of.wrapping_add(self.component(i, is_precise));
                    }
                }
                new
            }
            _ => [0; 2],
        }
    }

    /// §6.4.20 MV component syntax.
    fn component(&mut self, which: usize, is_precise: bool) -> i16 {
        let of = &self.frame.probabilities.mv[which];
        let (reader, counts) = (&mut self.reader, &mut self.counts.mv[which]);
        let is_less = reader.is(of.sign);
        counts.sign[usize::from(is_less)] += 1;
        let class = reader.tree(&MV_CLASS, |node| of.class[node]);
        counts.class[class] += 1;
        let (whole, first, quarters, count, eighth, eighths);
        if class == 0 {
            whole = reader.bit(of.class0_bit);
            counts.class0_bit[whole] += 1;
            first = 0;
            (quarters, count) = (&of.class0_fr[whole], &mut counts.class0_fr[whole]);
            (eighth, eighths) = (of.class0_hp, &mut counts.class0_hp);
        } else {
            let mut all = 0;
            for (i, of) in of.bits[..class].iter().enumerate() {
                let bit = reader.bit(*of);
                counts.bits[i][bit] += 1;
                all |= bit << i;
            }
            (whole, first) = (all, 2 << (class + 2));
            (quarters, count) = (&of.fr, &mut counts.fr);
            (eighth, eighths) = (of.hp, &mut counts.hp);
        }
        let quarter = reader.tree(&MV_FR, |node| quarters[node]);
        count[quarter] += 1;
        // Of one that is not so precise it is 1, and counted.
        let eighth = if is_precise { reader.bit(eighth) } else { 1 };
        eighths[eighth] += 1;
        let size = (first + (whole << 3 | quarter << 1 | eighth) + 1) as i16;
        if is_less { -size } else { size }
    }

    /// §6.5.1 Find MV refs syntax: `RefListMv` and `ModeContext`, for the whole block or one of 4x4 in it.
    fn candidates(&self, place: &Place, reference: u8, part: Option<usize>) -> ([Vector; 2], u8) {
        let header = self.frame.header;
        let (mut list, mut count, mut modes) = ([[0; 2]; 2], 0, 0);
        // §6.5.6 Add mv ref list syntax.
        let mut adds = |of: Vector| {
            if count == 0 || count == 1 && of != list[0] {
                list[count] = of;
                count += 1;
            }
            count == 2
        };
        let near = &super::tables::NEAR_BLOCKS[usize::from(place.size)];
        // §6.5.2 Is inside syntax.
        let columns = &self.column.columns;
        let one = |[row, column]: [i8; 2]| {
            let row = place.row.checked_add_signed(isize::from(row))?;
            let column = place.column.checked_add_signed(isize::from(column))?;
            let is_in = row < self.column.rows && columns.contains(&column);
            is_in.then(|| self.column.at(row, column))
        };
        let same = |of: &Block| of.what.references.iter().position(|of| *of == reference);
        let mut is_full = false;
        for at in &near[..2] {
            let Some(of) = one(*at) else { continue };
            // "mode_2_counter".
            modes += match of.what.mode {
                NEAREST | NEAR => 0,
                ZERO => 3,
                NEW => 1,
                _ => 9,
            };
            if let Some(i) = same(of).filter(|_| !is_full) {
                // §6.5.11 Get sub block mv syntax.
                let which = part.map_or(3, |part| match at[1] {
                    0 => [2, 3, 2, 3][part],
                    _ => [1, 1, 3, 3][part],
                });
                is_full = adds(of.vectors[i][which]);
            }
        }
        // "counter_to_context".
        let context = match modes {
            0 => 2,
            1 | 4 => 3,
            2 => 4,
            3 => 1,
            6 => 0,
            18 => 6,
            _ => 5,
        };
        let before = self.frame.before.blocks;
        let before = before.map(|of| of.at(place.row, place.column));
        // §6.5.7 If same ref frame add syntax.
        let mut equal = near[2..].iter().filter_map(|at| one(*at)).chain(before);
        is_full = is_full || equal.any(|of| same(of).is_some_and(|i| adds(of.vectors[i][3])));
        // §6.5.8 If diff ref frame add syntax.
        let turns =
            |of: u8| header.biases[usize::from(of)] != header.biases[usize::from(reference)];
        let mut other = near.iter().filter_map(|at| one(*at)).chain(before);
        _ = is_full
            || other.any(|of| {
                let vectors = [0, 1].map(|i| of.vectors[i][3]);
                (0..2).any(|i| {
                    let own = of.what.references[i];
                    let is_new = i == 0 || vectors[0] != vectors[1];
                    // §6.5.9 Scale mv syntax.
                    let vector = match turns(own) {
                        true => vectors[i].map(i16::wrapping_neg),
                        false => vectors[i],
                    };
                    own > 0 && own != reference && is_new && adds(vector)
                })
            });
        (list.map(|of| place.clamps(header, of, 128)), context)
    }

    /// §6.4.21 Residual syntax, but for what is made of it.
    fn coefficients(&mut self, place: &Place, what: &mut What) {
        let [w, h] = eights(place.size);
        let column = place.column - self.column.columns.start;
        if what.skips {
            for plane in 0..3 {
                let by = usize::from(plane > 0);
                let fours = |at: usize, count: usize| (2 * at) >> by..(2 * (at + count)) >> by;
                self.above.nonzero[plane][fours(column, w)].fill(false);
                self.left.nonzero[plane][fours(place.row % 8, h)].fill(false);
            }
            return;
        }
        let is_inter = what.is_inter();
        let header = self.frame.header;
        let (mut has_any, begin) = (false, self.residual.counts.len());
        for plane in 0..3 {
            let by = usize::from(plane > 0);
            let size = if plane > 0 {
                what.uv_transform()
            } else {
                what.transform
            };
            let step = 1 << size;
            let fours = [w, h].map(|of| (2 * of) >> by);
            let first = [(2 * column) >> by, (2 * (place.row % 8)) >> by];
            // Those that are in the picture. "maxx" and "maxy" are whole blocks of 8x8 of luma.
            let [columns, rows] = header.eights();
            let ends = [columns - place.column, rows - place.row].map(|of| (2 * of) >> by);
            let quantizers = &self.frame.quantizers[usize::from(what.segment)][by];
            for y in (0..fours[1]).step_by(step) {
                for x in (0..fours[0]).step_by(step) {
                    let (above, left) = (first[0] + x, first[1] + y);
                    let is_in = x < ends[0] && y < ends[1];
                    let mut is_some = false;
                    if is_in {
                        let has = |all: &[bool], at: usize| all[at..at + step].contains(&true);
                        let context = usize::from(has(&self.above.nonzero[plane], above))
                            + usize::from(has(&self.left.nonzero[plane], left));
                        let kind = match plane {
                            0 => kind(what, header.is_lossless, 2 * y + x),
                            _ => 0,
                        };
                        let steps = SCANS[usize::from(size)][kind];
                        let of = [usize::from(size), by, usize::from(is_inter)];
                        is_some = self.tokens(steps, of, context, quantizers);
                    }
                    has_any |= is_some;
                    let beyond = |at: usize, end: usize| step.min(end.saturating_sub(at));
                    let (wide, high) = (beyond(x, ends[0]), beyond(y, ends[1]));
                    let above = &mut self.above.nonzero[plane][above..][..step];
                    above[..wide].fill(is_some);
                    above[wide..].fill(false);
                    let left = &mut self.left.nonzero[plane][left..][..step];
                    left[..high].fill(is_some);
                    left[high..].fill(false);
                }
            }
        }
        what.skips = is_inter && place.size >= EIGHT && !has_any;
        if what.skips {
            self.residual.counts.truncate(begin);
        }
    }

    /// §6.4.24 Token syntax. `of`: which of the coefficients' probabilities. Whether there are any.
    fn tokens(
        &mut self,
        steps: &[super::scans::Step],
        of: [usize; 3],
        mut context: usize,
        quantizers: &[i32; 2],
    ) -> bool {
        let probabilities = &self.frame.probabilities.coef[of[0]][of[1]][of[2]];
        let counts = &mut self.counts.coef[of[0]][of[1]][of[2]];
        let (classes, levels) = (&mut self.classes, &mut self.residual.levels);
        let reader = &mut self.reader;
        let (begin, is_large) = (levels.len(), of[0] == 3);
        let (mut is_open, mut count) = (true, 0);
        for (c, step) in steps.iter().enumerate() {
            if c > 0 {
                let [one, other] = step.near.map(|at| classes[usize::from(at) % 1024]);
                context = usize::from((1 + one + other) >> 1);
            }
            let band = usize::from(step.band);
            let (of, counts) = (&probabilities[band][context], &mut counts[band][context]);
            if is_open {
                if !reader.is(of[0]) {
                    counts[3] += 1;
                    break;
                }
                counts[4] += 1;
            }
            count = c + 1;
            let class = &mut classes[usize::from(step.at) % 1024];
            is_open = reader.is(of[1]);
            if !is_open {
                counts[0] += 1;
                *class = 0;
                continue;
            }
            let size = if !reader.is(of[2]) {
                counts[1] += 1;
                *class = 1;
                1
            } else {
                counts[2] += 1;
                let size;
                (size, *class) = large(reader, of[2]);
                size
            };
            let quantizer = quantizers[usize::from(c > 0)];
            let size = (size * quantizer) >> u8::from(is_large);
            let level = if reader.is(128) { -size } else { size };
            levels.push(u32::from(step.at) << 16 | u32::from(level as i16 as u16));
        }
        (self.residual.counts).push((levels.len() - begin) as u16);
        count > 0
    }
}

/// §9.3.1 token_tree behind its first two nodes, and §6.4.26 Coef syntax: how large it is, and `energy_class`.
#[inline]
fn large(reader: &mut Reader<'_>, probability: u8) -> (i32, u8) {
    let of = &TAILS[usize::from(probability.max(1)) - 1];
    if !reader.is(of[0]) {
        if !reader.is(of[1]) {
            return (2, 2);
        }
        return (3 + i32::from(reader.is(of[2])), 3);
    }
    let (first, class, all): (i32, u8, &[u8]) = if !reader.is(of[3]) {
        match reader.is(of[4]) {
            false => (5, 4, &[159]),
            true => (7, 4, &[165, 145]),
        }
    } else if !reader.is(of[5]) {
        match reader.is(of[6]) {
            false => (11, 5, &[173, 148, 140]),
            true => (19, 5, &[176, 155, 140, 135]),
        }
    } else if !reader.is(of[7]) {
        (35, 5, &[180, 157, 141, 134, 130])
    } else {
        (67, 5, &SIXTH)
    };
    let bits = |sum, of: &u8| sum << 1 | reader.bit(*of) as i32;
    (first + all.iter().fold(0, bits), class)
}

/// `cat_probs` of DCT_VAL_CATEGORY6.
const SIXTH: [u8; 14] = [
    254, 254, 254, 252, 249, 243, 230, 196, 177, 153, 140, 133, 130, 129,
];

/// TxType, by §6.4.25 Get scan syntax and §10.2 mode2txfm_map, of a transform of luma.
#[inline]
pub fn kind(what: &What, is_lossless: bool, part: usize) -> usize {
    let mode = match what.transform {
        3 => return 0,
        0 if is_lossless => return 0,
        0 if what.size < EIGHT => what.modes[part],
        _ => what.mode,
    };
    match mode {
        _ if what.is_inter() => 0,
        1 | 5 | 8 => 1,
        2 | 6 | 7 => 2,
        4 | 9 => 3,
        _ => 0,
    }
}

/// §6.5.13 Use mv hp syntax.
fn is_small(of: Vector) -> bool {
    of.iter().all(|of| of.unsigned_abs() >> 3 < 8)
}

/// §6.5.14 Append sub8x8 mvs syntax, behind the candidates of the block: NearestMv and NearMv of the block of 4x4 `at`, by the vectors of those before it.
fn beside(at: usize, own: &[Vector; 4], all: [Vector; 2]) -> [Vector; 2] {
    let before: &[usize] = match at {
        0 => return all,
        1 | 2 => &[0],
        _ => &[2, 1, 0],
    };
    let mut every = before.iter().map(|i| own[*i]).chain(all);
    let first = every.next().unwrap_or_default();
    [first, every.find(|of| *of != first).unwrap_or_default()]
}

impl Place {
    fn block(&self, what: What, vectors: [[Vector; 4]; 2]) -> Block {
        Block {
            row: self.row as u16,
            column: self.column as u16,
            what,
            vectors,
        }
    }

    fn intra(&self, modes: [u8; 4], uv_mode: u8, transform: u8, skips: bool, segment: u8) -> Block {
        let what = What {
            size: self.size,
            mode: modes[3],
            modes,
            uv_mode,
            transform,
            skips,
            filter: 0,
            references: [0; 2],
            segment,
        };
        self.block(what, [[[0; 2]; 4]; 2])
    }

    /// §6.5.4 Clamp mv row syntax and §6.5.5: at most so far beyond the edges of the picture.
    fn clamps(&self, header: &Header, of: Vector, border: i32) -> Vector {
        let [columns, rows] = header.eights().map(|of| of as i32);
        let [w, h] = eights(self.size).map(|of| of as i32);
        let one = |of: i16, at: usize, size: i32, all: i32| {
            let (least, most) = (-(at as i32 * 64), (all - size - at as i32) * 64);
            clip(least - border, most + border, i32::from(of)) as i16
        };
        [
            one(of[0], self.row, h, rows),
            one(of[1], self.column, w, columns),
        ]
    }

    /// §9.3.2 the context of comp_mode.
    fn compound(&self, fixed: u8) -> usize {
        let is = |of: &What| of.references[0] == fixed;
        match (self.above, self.left) {
            (Some(above), Some(left)) => match [above, left].map(|of| of.is_single()) {
                [true, true] => usize::from(is(&above) ^ is(&left)),
                [false, false] => 4,
                [is_above, _] => {
                    let single = if is_above { above } else { left };
                    2 + usize::from(is(&single) || !single.is_inter())
                }
            },
            (Some(one), None) | (None, Some(one)) => match one.is_single() {
                true => usize::from(is(&one)),
                false => 3,
            },
            _ => 1,
        }
    }

    /// The context of comp_ref. `at`: VarRefIdx.
    fn second(&self, fixed: u8, either: [u8; 2], at: usize) -> usize {
        let one = |of: &What| of.references[if of.is_single() { 0 } else { at }];
        let is_other = |of: &What| usize::from(one(of) != either[1]);
        let (Some(above), Some(left)) = (self.above, self.left) else {
            return match self.above.or(self.left) {
                Some(of) if of.is_inter() => (if of.is_single() { 3 } else { 4 }) * is_other(&of),
                _ => 2,
            };
        };
        match [above, left].map(|of| of.is_inter()) {
            [false, false] => return 2,
            [true, false] => return 1 + 2 * is_other(&above),
            [false, true] => return 1 + 2 * is_other(&left),
            _ => {}
        }
        let all = [one(&above), one(&left)];
        if all == [either[1]; 2] {
            return 0;
        }
        match [above, left].map(|of| of.is_single()) {
            [true, true] => match all {
                _ if all == [fixed, either[0]] || all == [either[0], fixed] => 4,
                [a, b] if a == b => 3,
                _ => 1,
            },
            [false, false] => {
                if all[0] == all[1] {
                    4
                } else {
                    2
                }
            }
            [is_above, _] => {
                let [single, compound] = if is_above { all } else { [all[1], all[0]] };
                match [single == either[1], compound == either[1]] {
                    [false, true] => 1,
                    [true, false] => 2,
                    _ => 4,
                }
            }
        }
    }

    /// The context of single_ref_p1.
    fn is_other_than_last(&self) -> usize {
        const LAST: u8 = 1;
        let one = |of: &What| match (of.is_inter(), of.is_single()) {
            (false, _) => 2,
            (_, true) => 4 * usize::from(of.has(LAST)),
            _ => 1 + usize::from(of.has(LAST)),
        };
        match (self.above, self.left) {
            (Some(above), Some(left)) if above.is_inter() && left.is_inter() => {
                let has = |of: &What| usize::from(of.has(LAST));
                match [above, left].map(|of| of.is_single()) {
                    [true, true] => 2 * has(&above) + 2 * has(&left),
                    [false, false] => 1 + (has(&above) | has(&left)),
                    [is_above, _] => {
                        let (single, compound) = match is_above {
                            true => (above, left),
                            false => (left, above),
                        };
                        3 * has(&single) + has(&compound)
                    }
                }
            }
            (Some(of), _) if of.is_inter() => one(&of),
            (_, Some(of)) => one(&of),
            _ => 2,
        }
    }

    /// The context of single_ref_p2.
    fn is_other_than_golden(&self) -> usize {
        const LAST: u8 = 1;
        const GOLDEN: u8 = 2;
        let has = |of: &What| usize::from(of.has(GOLDEN));
        let is_last = |of: &What| of.is_single() && of.has(LAST);
        let (Some(above), Some(left)) = (self.above, self.left) else {
            return match self.above.or(self.left) {
                Some(of) if of.is_inter() && !is_last(&of) => match of.is_single() {
                    true => 4 * has(&of),
                    false => 3 * has(&of),
                },
                _ => 2,
            };
        };
        let one = |of: &What| match of.is_single() {
            true if of.has(LAST) => 3,
            true => 4 * has(of),
            false => 1 + 2 * has(of),
        };
        match [above, left].map(|of| of.is_inter()) {
            [false, false] => return 2,
            [true, false] => return one(&above),
            [false, true] => return one(&left),
            _ => {}
        }
        match [above, left].map(|of| of.is_single()) {
            [true, true] => match [above, left].map(|of| of.has(LAST)) {
                [true, true] => 3,
                [true, false] => 4 * has(&left),
                [false, true] => 4 * has(&above),
                _ => 2 * has(&above) + 2 * has(&left),
            },
            [false, false] => match above.references == left.references {
                true => 3 * has(&above),
                false => 2,
            },
            [is_above, _] => {
                let (single, compound) = match is_above {
                    true => (above, left),
                    false => (left, above),
                };
                match single.references[0] {
                    GOLDEN => 3 + has(&compound),
                    LAST => 1 + 2 * has(&compound),
                    _ => has(&compound),
                }
            }
        }
    }
}
