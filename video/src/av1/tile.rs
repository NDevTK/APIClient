//! A tile's superblocks: how they are divided into blocks, and what is read of each (AV1 §5.11.2 "Decode tile syntax" to §5.11.5 "Decode block syntax").
//!
//! What is read of a stream that does not keep to the specification is None where it would be used as a place or a size.

use std::ops::Range;
use std::sync::Arc;

use super::blocks::{Block, Blocks, Mix, Moves, NOBODY};
use super::cdfs::Cdfs;
use super::header::{Header, INTRA, KEPT};
use super::intra;
use super::motion_field::Field;
use super::palette::Palettes;
use super::sequence::Sequence;
use super::size::Size;
use super::symbols::Symbols;

/// What the coefficients along an edge leave for the next ones, of four samples: AboveLevelContext and AboveDcContext.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context {
    pub level: u8,
    pub dc: u8,
}

pub struct Tile {
    pub symbols: Symbols,
    pub cdfs: Box<Cdfs>,
    /// Its place in the frame, in units of four samples.
    pub columns: Range<usize>,
    pub rows: Range<usize>,
    /// The row and column of its next superblock.
    at: [usize; 2],
    /// Each plane's contexts, above from the tile's left and beside from the superblock's top.
    pub above: [Vec<Context>; 3],
    pub beside: [[Context; 32]; 3],
    /// AboveSegPredContext and LeftSegPredContext.
    pub predicted_above: Vec<bool>,
    pub predicted_beside: [bool; 32],
    pub palettes_above: Vec<Palettes>,
    pub palettes_beside: Vec<Palettes>,
    /// CurrentQIndex and DeltaLF, and whether the next block says how they change.
    pub quantizer: i32,
    pub delta_lf: [i8; 4],
    pub reads_deltas: bool,
    /// RefLrWiener and RefSgrXqd.
    pub wiener: [[[i8; 3]; 2]; 3],
    pub self_guided: [[i8; 2]; 3],
    /// TxTypes, of the units of 128 by 128 samples.
    pub tx_types: [[u8; 32]; 32],
}

impl Tile {
    /// `bytes` are the tile's in `of`, `at` is its column and row of tiles, and `cdfs` are those that the frame begins with.
    pub fn new(
        of: Arc<[u8]>,
        bytes: Range<usize>,
        header: &Header,
        at: [usize; 2],
        cdfs: &Cdfs,
    ) -> Tile {
        let columns = header.tiles.columns[at[0]]..header.tiles.columns[at[0] + 1];
        let rows = header.tiles.rows[at[1]]..header.tiles.rows[at[1] + 1];
        // A block at the frame's side goes beyond it.
        let across = columns.len() + 32;
        let palettes = |count| match header.screen_content_tools {
            true => vec![Palettes::default(); count],
            false => Vec::new(),
        };
        Tile {
            symbols: Symbols::new(of, bytes, !header.disable_cdf_update),
            cdfs: Box::new(cdfs.clone()),
            at: [rows.start, columns.start],
            columns,
            rows,
            above: std::array::from_fn(|_| vec![Context::default(); across]),
            beside: [[Context::default(); 32]; 3],
            predicted_above: vec![false; across],
            predicted_beside: [false; 32],
            palettes_above: palettes(across),
            palettes_beside: palettes(32),
            quantizer: header.quantizer.base,
            delta_lf: [0; 4],
            reads_deltas: false,
            wiener: [[[3, -7, 15]; 2]; 3],
            self_guided: [[-32, 31]; 3],
            tx_types: [[0; 32]; 32],
        }
    }

    pub fn is_inside(&self, row: usize, column: usize) -> bool {
        self.rows.contains(&row) && self.columns.contains(&column)
    }
}

/// A tile that is read.
pub struct Reading<'a> {
    pub sequence: &'a Sequence,
    pub header: &'a Header,
    pub blocks: &'a mut Blocks,
    pub tile: &'a mut Tile,
    /// MotionFieldMvs, where the frame has them, and PrevSegmentIds.
    pub field: Option<&'a Field>,
    pub segments: Option<&'a [u8]>,
    /// Which of the frames that it is made from are of another size, by their names.
    pub scaled: [bool; KEPT],
}

impl Reading<'_> {
    /// Reads the tile's next superblock, and says whether it was its last.
    pub fn superblock(&mut self) -> Option<bool> {
        let log = if self.sequence.is_large { 5 } else { 4 };
        let [row, column] = self.tile.at;
        if column == self.tile.columns.start {
            self.tile.beside = [[Context::default(); 32]; 3];
            self.tile.predicted_beside = [false; 32];
        }
        let number = (row >> log) * self.blocks.superblocks_across + (column >> log);
        let begins = self.blocks.ends();
        self.tile.reads_deltas = self.header.delta_q.is_some();
        self.read_restoration(row, column, 1 << log);
        self.partition(row, column, Size::new(log, log))?;
        self.blocks.parts[number] = [begins, self.blocks.ends()];
        let [across, down] = [self.tile.columns.end, self.tile.rows.end];
        self.tile.at = match column + (1 << log) {
            next if next < across => [row, next],
            _ => [row + (1 << log), self.tile.columns.start],
        };
        Some(self.tile.at[0] >= down)
    }

    pub fn subsampling(&self, plane: usize) -> [usize; 2] {
        self.sequence.color.halves(plane).map(usize::from)
    }

    /// decode_partition.
    fn partition(&mut self, row: usize, column: usize, size: Size) -> Option<()> {
        let [across, down] = [self.blocks.across, self.blocks.down];
        if row >= down || column >= across {
            return Some(());
        }
        let half = size.units()[0] / 2;
        let (has_rows, has_columns) = (row + half < down, column + half < across);
        if size.is_4x4() {
            return self.block(row, column, size);
        }
        let above = self.tile.is_inside(row.wrapping_sub(1), column)
            && self.blocks.at(row - 1, column).size.w < size.w;
        let left = self.tile.is_inside(row, column.wrapping_sub(1))
            && self.blocks.at(row, column - 1).size.h < size.w;
        let context = usize::from(left) * 2 + usize::from(above);
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        // Those of which a side of the frame leaves only two are read by what they add up to.
        let sum = |cdf: &[u16], of: &[usize]| {
            let up_to = |i: usize| match i {
                0 => 0,
                _ if i == cdf.len() => 1 << 15,
                _ => u32::from(cdf[i - 1]),
            };
            let sum = of.iter().filter(|i| **i < cdf.len());
            let sum: u32 = sum.map(|i| up_to(i + 1) - up_to(*i)).sum();
            (1 << 15) - sum as u16
        };
        let partition = match (has_rows, has_columns) {
            (false, false) => SPLIT,
            (true, true) => match size.w {
                1 => symbols.symbol(&mut cdfs.partition_8[context]),
                5 => symbols.symbol(&mut cdfs.partition_128[context]),
                w => symbols.symbol(&mut cdfs.partition[usize::from(w) - 2][context]),
            },
            _ => {
                let cdf: &[u16] = match size.w {
                    1 => &cdfs.partition_8[context],
                    5 => &cdfs.partition_128[context],
                    w => &cdfs.partition[usize::from(w) - 2][context],
                };
                let (of, else_) = match has_columns {
                    true => (
                        [
                            VERTICAL,
                            SPLIT,
                            HORIZONTAL_A,
                            VERTICAL_A,
                            VERTICAL_B,
                            VERTICAL_4,
                        ],
                        HORIZONTAL,
                    ),
                    false => (
                        [
                            HORIZONTAL,
                            SPLIT,
                            HORIZONTAL_A,
                            HORIZONTAL_B,
                            VERTICAL_A,
                            HORIZONTAL_4,
                        ],
                        VERTICAL,
                    ),
                };
                match symbols.flag_of(sum(cdf, &of)) {
                    true => SPLIT,
                    false => else_,
                }
            }
        };
        let quarter = half / 2;
        let split = Size::new(size.w - 1, size.h - 1);
        let wide = Size::new(size.w, size.h - 1);
        let tall = Size::new(size.w - 1, size.h);
        let of = match partition {
            HORIZONTAL | HORIZONTAL_A | HORIZONTAL_B => wide,
            VERTICAL | VERTICAL_A | VERTICAL_B => tall,
            HORIZONTAL_4 => Size::new(size.w, size.h.checked_sub(2)?),
            VERTICAL_4 => Size::new(size.w.checked_sub(2)?, size.h),
            SPLIT => split,
            _ => size,
        };
        of.subsampled(self.sequence.color.subsampling)?;
        let (below, right) = (row + half, column + half);
        match partition {
            HORIZONTAL => {
                self.block(row, column, of)?;
                if has_rows {
                    self.block(below, column, of)?;
                }
            }
            VERTICAL => {
                self.block(row, column, of)?;
                if has_columns {
                    self.block(row, right, of)?;
                }
            }
            SPLIT => {
                self.partition(row, column, of)?;
                self.partition(row, right, of)?;
                self.partition(below, column, of)?;
                self.partition(below, right, of)?;
            }
            HORIZONTAL_A => {
                self.block(row, column, split)?;
                self.block(row, right, split)?;
                self.block(below, column, of)?;
            }
            HORIZONTAL_B => {
                self.block(row, column, of)?;
                self.block(below, column, split)?;
                self.block(below, right, split)?;
            }
            VERTICAL_A => {
                self.block(row, column, split)?;
                self.block(below, column, split)?;
                self.block(row, right, of)?;
            }
            VERTICAL_B => {
                self.block(row, column, of)?;
                self.block(row, right, split)?;
                self.block(below, right, split)?;
            }
            HORIZONTAL_4 => {
                for row in (row..down).step_by(quarter).take(4) {
                    self.block(row, column, of)?;
                }
            }
            VERTICAL_4 => {
                for column in (column..across).step_by(quarter).take(4) {
                    self.block(row, column, of)?;
                }
            }
            _ => self.block(row, column, of)?,
        }
        Some(())
    }

    /// decode_block.
    fn block(&mut self, row: usize, column: usize, size: Size) -> Option<()> {
        let [halves_x, halves_y] = self.subsampling(1);
        // The chroma of blocks with a side of four samples is the last one's.
        let is_part_y = size.h == 0 && halves_y == 1;
        let is_part_x = size.w == 0 && halves_x == 1;
        let has_chroma = !self.sequence.color.is_mono
            && !(is_part_y && row & 1 == 0)
            && !(is_part_x && column & 1 == 0);
        let is_inside = |up: usize, left: usize| {
            self.tile
                .is_inside(row.wrapping_sub(up), column.wrapping_sub(left))
        };
        let mut block = Block {
            row: row as u16,
            column: column as u16,
            size,
            has_chroma,
            has_above: [
                is_inside(1, 0),
                has_chroma && is_inside(1 + usize::from(is_part_y), 0),
            ],
            has_left: [
                is_inside(0, 1),
                has_chroma && is_inside(0, 1 + usize::from(is_part_x)),
            ],
            segment: 0,
            is_lossless: false,
            skips: false,
            is_inter: false,
            is_copied: false,
            is_skip_mode: false,
            is_masked: false,
            is_even: false,
            modes: [intra::DC; 2],
            angles: [0; 2],
            filter: None,
            alphas: [0; 2],
            palettes: [0; 2],
            palette: 0,
            tx: size.largest_transform(),
            delta_lf: [0; 4],
            references: [INTRA, NOBODY],
            vectors: [[0; 2]; 2],
            filters: [0; 2],
            mix: Mix::Mean,
            moves: Moves::Simple,
            transforms: 0,
        };
        let palettes = match self.header.known.is_intra {
            true => self.intra_frame_modes(&mut block)?,
            false => self.inter_frame_modes(&mut block)?,
        };
        if self.header.screen_content_tools {
            self.color_indices(&mut block, &palettes);
            self.keeps_palettes(&block, &palettes);
        }
        block.delta_lf = self.tile.delta_lf;
        self.transform_sizes(&mut block);
        if block.skips {
            self.clear_contexts(&block);
        } else {
            let first = self.blocks.transforms.len();
            self.residual(&block)?;
            block.transforms = (self.blocks.transforms.len() - first) as u16;
        }
        self.blocks.begins(block);
        Some(())
    }

    /// reset_block_context.
    fn clear_contexts(&mut self, block: &Block) {
        let [across, down] = block.size.units();
        let [row, column] = block.at();
        for plane in 0..if block.has_chroma { 3 } else { 1 } {
            let [x, y] = self.subsampling(plane);
            let column = column - self.tile.columns.start;
            self.tile.above[plane][column >> x..(column + across) >> x].fill(Context::default());
            let row = row & 31;
            self.tile.beside[plane][row >> y..(row + down) >> y].fill(Context::default());
        }
    }
}

/// The partitions, by the numbers of §6.10.4 "Decode partition semantics".
const HORIZONTAL: usize = 1;
const VERTICAL: usize = 2;
const SPLIT: usize = 3;
const HORIZONTAL_A: usize = 4;
const HORIZONTAL_B: usize = 5;
const VERTICAL_A: usize = 6;
const VERTICAL_B: usize = 7;
const HORIZONTAL_4: usize = 8;
const VERTICAL_4: usize = 9;
