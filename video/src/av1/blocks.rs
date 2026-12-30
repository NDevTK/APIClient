//! What is read of a frame before any of its samples is made: its blocks, what is added to each, and what the filters behind them are told.

use super::header::{Header, INTRA};
use super::palette::Palettes;
use super::sequence::Sequence;
use super::size::Size;
use super::warp::Local;

/// A row and a column, in eighths of a sample of luma.
pub type Vector = [i16; 2];

/// The modes of a block that is made from other frames, by the numbers of §6.10.22 "Inter block mode info semantics".
pub const NEAREST: u8 = 13;
pub const NEAR: u8 = 14;
pub const GLOBAL: u8 = 15;
pub const NEW: u8 = 16;
/// The first of those of two vectors: for each of eight what the first and the second one are.
pub const PAIRS: u8 = 17;
pub const OF_PAIRS: [[u8; 2]; 8] = [
    [NEAREST, NEAREST],
    [NEAR, NEAR],
    [NEAREST, NEW],
    [NEW, NEAREST],
    [NEAR, NEW],
    [NEW, NEAR],
    [GLOBAL, GLOBAL],
    [NEW, NEW],
];

/// RefFrame's NONE, and that of what no block is at.
pub const NOBODY: i8 = -1;

/// How a block's prediction from one or two frames is made whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mix {
    /// COMPOUND_AVERAGE, or one frame alone.
    Mean,
    /// COMPOUND_DISTANCE: by how far the frames are from this one.
    Distance,
    /// COMPOUND_WEDGE: by one of 16 masks, or by what is left of it.
    Wedge { which: u8, is_turned: bool },
    /// COMPOUND_DIFFWTD: by how far the two are from each other.
    Difference { is_turned: bool },
    /// With an intra prediction by its mode, and by a wedge where there is one.
    Intra { mode: u8, wedge: Option<u8> },
}

/// motion_mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moves {
    Simple,
    /// OBMC: its edges are mixed with what the vectors beside it lead to.
    Overlapped,
    /// LOCALWARP, by its place among `Blocks::warps`, or none where the samples around it say no such thing.
    Warped(Option<u32>),
}

/// What is known of a block.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub row: u16,
    pub column: u16,
    pub size: Size,
    pub has_chroma: bool,
    /// AvailU and AvailL, of luma and of chroma.
    pub has_above: [bool; 2],
    pub has_left: [bool; 2],
    pub segment: u8,
    pub is_lossless: bool,
    pub skips: bool,
    /// is_inter, which a block has that is copied from its own frame, and use_intrabc.
    pub is_inter: bool,
    pub is_copied: bool,
    /// skip_mode, comp_group_idx and compound_idx, which the blocks behind it are read by.
    pub is_skip_mode: bool,
    pub is_masked: bool,
    pub is_even: bool,
    /// YMode and UVMode, with their angles' deltas.
    pub modes: [u8; 2],
    pub angles: [i8; 2],
    /// filter_intra_mode.
    pub filter: Option<u8>,
    pub alphas: [i8; 2],
    /// PaletteSizeY and PaletteSizeUV, and which of `Blocks::palettes` it has.
    pub palettes: [u8; 2],
    pub palette: u32,
    /// TxSize.
    pub tx: Size,
    pub delta_lf: [i8; 4],
    /// RefFrame and Mv.
    pub references: [i8; 2],
    pub vectors: [Vector; 2],
    /// interp_filter: that of the columns, and that of the rows.
    pub filters: [u8; 2],
    pub mix: Mix,
    pub moves: Moves,
    /// How many of `Blocks::transforms` are its own.
    pub transforms: u16,
}

impl Block {
    /// Whether it has two frames that it is made from.
    pub fn is_pair(&self) -> bool {
        self.references[1] > INTRA
    }

    pub fn at(&self) -> [usize; 2] {
        [self.row, self.column].map(usize::from)
    }

    /// Whether it goes as its frame does.
    pub fn is_global(&self) -> bool {
        self.modes[0] == GLOBAL || self.modes[0] == PAIRS + 6
    }
}

/// How a unit of loop restoration is filtered.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Restored {
    #[default]
    Not,
    /// The coefficients of the vertical and the horizontal filter.
    Wiener([[i8; 3]; 2]),
    SelfGuided {
        set: u8,
        weights: [i8; 2],
    },
}

/// Where the things of a superblock begin in the lists of `Blocks`, or where they end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Begins {
    pub blocks: u32,
    pub transforms: u32,
    pub levels: u32,
}

/// A transform block that is not zero, of which so many of `Blocks::levels` are.
#[derive(Clone, Copy, Debug)]
pub struct Transform {
    /// Its column and row in the plane, in units of four samples.
    pub at: [u16; 2],
    pub plane: u8,
    /// The transform's type.
    pub kind: u8,
    pub size: Size,
    pub count: u16,
}

/// A coefficient: where it is in rows of 32 or less, and what it is.
pub fn level(at: usize, value: i32) -> u32 {
    (value as u32) << 10 | at as u32
}

pub fn of_level(level: u32) -> (usize, i32) {
    ((level & 1023) as usize, level as i32 >> 10)
}

#[derive(Default)]
pub struct Blocks {
    /// MiCols and MiRows.
    pub across: usize,
    pub down: usize,
    /// Of each unit of four samples its block's place in `all`, or `NONE`.
    grid: Vec<u32>,
    pub all: Vec<Block>,
    /// InterTxSizes, of those units.
    pub transform_sizes: Vec<Size>,
    /// By superblock, in rows of so many.
    pub parts: Vec<[Begins; 2]>,
    pub superblocks_across: usize,
    pub transforms: Vec<Transform>,
    pub levels: Vec<u32>,
    pub palettes: Vec<Palettes>,
    /// The indices of all palettes' samples, one map behind the other.
    pub maps: Vec<u8>,
    pub warps: Vec<Local>,
    /// cdef_idx of each 64 by 64 samples of luma, `cdef_across` of them in a row.
    pub cdef: Vec<Option<u8>>,
    pub cdef_across: usize,
    /// Each plane's units of loop restoration, and how many are in a row and in a column.
    pub restored: [Vec<Restored>; 3],
    pub restored_across: [[usize; 2]; 3],
}

const NONE: u32 = u32::MAX;

/// To hold as many of these as before, each as this one.
fn again<T: Clone>(of: &mut Vec<T>, count: usize, as_: T) {
    of.clear();
    of.resize(count, as_);
}

impl Blocks {
    /// Those of a frame that nothing is read of.
    pub fn begin(&mut self, of: &Sequence, header: &Header) {
        let [across, down] = header.units();
        (self.across, self.down) = (across, down);
        again(&mut self.grid, across * down, NONE);
        again(&mut self.transform_sizes, across * down, Size::new(0, 0));
        self.all.clear();
        let side = if of.is_large { 32 } else { 16 };
        self.superblocks_across = across.div_ceil(side);
        let superblocks = self.superblocks_across * down.div_ceil(side);
        again(&mut self.parts, superblocks, [Begins::default(); 2]);
        self.transforms.clear();
        self.levels.clear();
        self.palettes.clear();
        self.maps.clear();
        self.warps.clear();
        self.cdef_across = across.div_ceil(16);
        again(&mut self.cdef, self.cdef_across * down.div_ceil(16), None);
        for plane in 0..3 {
            let mut counts = [0; 2];
            if let Some(restoration) = header.restoration[plane] {
                // count_units_in_frame.
                let count = |side: usize, by: u8| {
                    let side = side.div_ceil(1 << by);
                    ((side + restoration.unit / 2) / restoration.unit).max(1)
                };
                let [x, y] = of.color.halves(plane);
                counts = [count(header.upscaled_width, x), count(header.height, y)];
            }
            self.restored_across[plane] = counts;
            let count = counts[0] * counts[1];
            again(&mut self.restored[plane], count, Restored::Not);
        }
    }

    /// Where the lists end.
    pub fn ends(&self) -> Begins {
        Begins {
            blocks: self.all.len() as u32,
            transforms: self.transforms.len() as u32,
            levels: self.levels.len() as u32,
        }
    }

    /// The block at a unit, which is there.
    #[inline]
    pub fn at(&self, row: usize, column: usize) -> &Block {
        &self.all[self.grid[row * self.across + column] as usize]
    }

    /// Its place in `all`.
    pub fn number(&self, row: usize, column: usize) -> usize {
        self.grid[row * self.across + column] as usize
    }

    /// The same of one that may not be read yet.
    #[inline]
    pub fn get(&self, row: usize, column: usize) -> Option<&Block> {
        self.all.get(self.grid[row * self.across + column] as usize)
    }

    #[inline]
    pub fn transform_size(&self, row: usize, column: usize) -> Size {
        self.transform_sizes[row * self.across + column]
    }

    /// The segment of each unit's block.
    pub fn segments(&self) -> Vec<u8> {
        let segment = |number: &u32| self.all[*number as usize].segment;
        self.grid.iter().map(segment).collect()
    }

    /// Changes a unit's number for a block of this size, as far as it is in the frame.
    fn fills<T: Copy>(
        to: &mut [T],
        [across, down]: [usize; 2],
        [row, column]: [usize; 2],
        size: Size,
        of: T,
    ) {
        let [w, h] = size.units();
        let w = w.min(across - column);
        for row in row..(row + h).min(down) {
            to[row * across + column..][..w].fill(of);
        }
    }

    /// The next one, whose place is that of its units from here on.
    pub fn begins(&mut self, block: Block) -> usize {
        let number = self.all.len();
        let sides = [self.across, self.down];
        Self::fills(&mut self.grid, sides, block.at(), block.size, number as u32);
        self.all.push(block);
        number
    }

    pub fn sets_transform(&mut self, at: [usize; 2], block: Size, of: Size) {
        let sides = [self.across, self.down];
        Self::fills(&mut self.transform_sizes, sides, at, block, of);
    }
}
