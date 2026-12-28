//! The frame that is decoded: its samples, and what its blocks leave for the filters behind them.

use super::header::Header;
use super::sequence::Sequence;
use super::size::Size;

/// One of a frame's planes, CurrFrame of the specification. A sample is a number of the sequence's bit depth.
#[derive(Clone, Debug, Default)]
pub struct Plane {
    pub samples: Vec<u16>,
    pub stride: usize,
    /// The sides of what the frame shows of it.
    pub width: usize,
    pub height: usize,
}

impl Plane {
    pub fn row(&self, y: usize) -> &[u16] {
        &self.samples[y * self.stride..][..self.stride]
    }
}

/// What is known of four by four samples of luma, by the block they are of.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    pub is_decoded: bool,
    pub size: Size,
    pub tx: Size,
    pub mode: u8,
    pub uv_mode: u8,
    pub segment: u8,
    pub skips: bool,
    /// Copied from elsewhere in the frame by `mv`, a row and a column in eighths of a sample.
    pub is_copied: bool,
    pub mv: [i16; 2],
    pub delta_lf: [i8; 4],
}

const NONE: Unit = Unit {
    is_decoded: false,
    size: Size::new(0, 0),
    tx: Size::new(0, 0),
    mode: 0,
    uv_mode: 0,
    segment: 0,
    skips: false,
    is_copied: false,
    mv: [0; 2],
    delta_lf: [0; 4],
};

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

#[derive(Clone, Debug, Default)]
pub struct Picture {
    /// Luma, and the two chroma planes where the sequence has them.
    pub planes: Vec<Plane>,
    pub units: Vec<Unit>,
    /// MiCols and MiRows.
    pub across: usize,
    pub down: usize,
    /// cdef_idx of each 64 by 64 samples of luma, `cdef_across` of them in a row.
    pub cdef: Vec<Option<u8>>,
    pub cdef_across: usize,
    /// Each plane's units of loop restoration, and how many are in a row and in a column.
    pub restored: [Vec<Restored>; 3],
    pub restored_across: [[usize; 2]; 3],
}

impl Picture {
    pub fn new(of: &Sequence, header: &Header) -> Picture {
        let [across, down] = header.units();
        // Blocks go beyond the frame, up to the end of their superblock.
        let whole = |units: usize| (units * 4).next_multiple_of(128);
        let mut picture = Picture {
            units: vec![NONE; across * down],
            across,
            down,
            cdef: vec![None; across.div_ceil(16) * down.div_ceil(16)],
            cdef_across: across.div_ceil(16),
            ..Picture::default()
        };
        for plane in 0..if of.color.is_mono { 1 } else { 3 } {
            let [x, y] = if plane > 0 {
                of.color.subsampling
            } else {
                [0, 0]
            };
            let stride = whole(across) >> x;
            picture.planes.push(Plane {
                samples: vec![0; stride * (whole(down) >> y)],
                stride,
                width: header.width.div_ceil(1 << x),
                height: header.height.div_ceil(1 << y),
            });
            if let Some(restoration) = header.restoration[plane] {
                // count_units_in_frame.
                let count = |side: usize| ((side + restoration.unit / 2) / restoration.unit).max(1);
                let counts = [
                    count(header.upscaled_width.div_ceil(1 << x)),
                    count(header.height.div_ceil(1 << y)),
                ];
                picture.restored_across[plane] = counts;
                picture.restored[plane] = vec![Restored::Not; counts[0] * counts[1]];
            }
        }
        picture
    }

    pub fn unit(&self, row: usize, column: usize) -> &Unit {
        &self.units[row * self.across + column]
    }

    /// Changes the units of a block, as far as they are in the frame.
    pub fn each_unit(&mut self, [row, column]: [usize; 2], size: Size, change: impl Fn(&mut Unit)) {
        let [across, down] = size.units();
        let across = across.min(self.across - column);
        for row in row..(row + down).min(self.down) {
            let units = &mut self.units[row * self.across + column..][..across];
            units.iter_mut().for_each(&change);
        }
    }
}
