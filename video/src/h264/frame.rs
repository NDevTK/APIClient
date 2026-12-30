//! A decoded picture, and what others take from it while it is still made: its rows come from the top down, in bands, and who wants one waits for it. So pictures are made
//! beside each other, each as far behind those that it takes samples from as its motion reaches down.

use super::macroblock::Macroblock;
use crate::{Budget, Color, Plane, Taken, Wrong};
use std::sync::OnceLock;

/// Stands for no reference.
pub const NOBODY: u32 = 0;

/// The motion that a picture was predicted by, for each list.
#[derive(Clone, Default)]
pub struct Motion {
    /// Of each block of 4x4, in quarters of a sample.
    pub vectors: [Vec<[i16; 2]>; 2],
    /// Of each block of 8x8 `refIdxL0` or `refIdxL1`, and the number of the picture that it stands for.
    pub indices: [Vec<i8>; 2],
    pub pictures: [Vec<u32>; 2],
}

/// Rows of luma that are given to others at once, which are whole macroblocks.
pub const BAND: usize = 64;

/// Some rows of a picture that change no more.
struct Band {
    planes: [Box<[u8]>; 3],
    /// Of a picture that others are made from.
    motion: Option<Motion>,
}

pub struct Frame {
    /// Another for each picture of a decoder, from 1 on.
    pub number: u32,
    /// In samples, which are whole macroblocks.
    pub width: usize,
    pub height: usize,
    /// The columns and rows that are not shown, at the left, the right, the top and the bottom.
    pub crop: [u32; 4],
    pub color: Color,
    /// §8.2.1 PicOrderCnt.
    pub order: i32,
    /// From the top down, each once it is there, or none where the picture is broken before its end.
    bands: Box<[OnceLock<Option<Band>>]>,
    _taken: Option<Taken>,
}

impl Frame {
    /// How much of the budget one of this size has.
    pub fn weight([width, height]: [usize; 2]) -> usize {
        // Its samples and motion have 2.2 bytes for each of luma.
        width * height / 2 * 5
    }

    /// One of which nothing is there yet.
    pub fn new([width, height]: [usize; 2], taken: Option<Taken>) -> Frame {
        Frame {
            number: NOBODY,
            width,
            height,
            crop: [0; 4],
            color: Color {
                is_full: false,
                primaries: 2,
                transfer: 2,
                matrix: 2,
            },
            order: 0,
            bands: (0..height.div_ceil(BAND))
                .map(|_| OnceLock::new())
                .collect(),
            _taken: taken,
        }
    }

    /// One with these samples: luma, and the two of chroma, in half as many columns and rows.
    pub fn of(size: [usize; 2], planes: &[Plane; 3]) -> Frame {
        let frame = Frame::new(size, None);
        for at in 0..frame.bands.len() {
            frame.gives(at, planes, None);
        }
        frame
    }

    pub(super) fn bands(&self) -> usize {
        self.bands.len()
    }

    /// Its next band is as these have it.
    pub(super) fn gives(&self, at: usize, planes: &[Plane; 3], motion: Option<&Motion>) {
        let part = |per: usize| {
            let rows = BAND / per;
            let end = (at + 1) * rows;
            at * rows..end.min(self.height / per)
        };
        let samples = |plane: usize| {
            let (of, rows) = (&planes[plane], part(if plane == 0 { 1 } else { 2 }));
            of.samples[rows.start * of.stride..rows.end * of.stride].into()
        };
        let motion = motion.map(|of| {
            let (fours, eights) = (part(4), part(8));
            let four = |i: usize| i * self.width / 4;
            let eight = |i: usize| i * self.width / 8;
            let (fours, eights) = (
                four(fours.start)..four(fours.end),
                eight(eights.start)..eight(eights.end),
            );
            Motion {
                vectors: [0, 1].map(|list| of.vectors[list][fours.clone()].to_vec()),
                indices: [0, 1].map(|list| of.indices[list][eights.clone()].to_vec()),
                pictures: [0, 1].map(|list| of.pictures[list][eights.clone()].to_vec()),
            }
        });
        let band = Band {
            planes: [0, 1, 2].map(samples),
            motion,
        };
        let is_new = self.bands[at].set(Some(band)).is_ok();
        assert!(is_new, "each band is given once");
    }

    /// Nothing more comes of it: those that wait for the rest hear so.
    pub(super) fn breaks(&self) {
        for band in &self.bands {
            _ = band.set(None);
        }
    }

    /// Waits until the rows of luma down to this one are there. Whether they come.
    pub(super) fn has(&self, row: usize) -> bool {
        self.bands[row / BAND].wait().is_some()
    }

    /// Whether all of it is there, or nothing more will come.
    pub fn is_over(&self) -> bool {
        self.bands.last().is_none_or(|of| of.get().is_some())
    }

    /// Waits until that is so. Whether the picture is whole.
    pub fn is_whole(&self) -> bool {
        self.bands.iter().all(|of| of.wait().is_some())
    }

    fn band(&self, at: usize) -> &Band {
        let band = self.bands[at].get().and_then(Option::as_ref);
        band.expect("who takes a row has waited for it")
    }

    /// The rows of a plane from the band of this one on, which is there, and which of them it is.
    #[inline]
    pub(super) fn rows(&self, plane: usize, row: usize) -> (&[u8], usize) {
        let rows = if plane == 0 { BAND } else { BAND / 2 };
        (&self.band(row / rows).planes[plane], row % rows)
    }

    /// A row of a plane of a picture that is whole.
    #[inline]
    pub fn row(&self, plane: usize, row: usize) -> &[u8] {
        let stride = self.stride(plane);
        let (rows, at) = self.rows(plane, row);
        &rows[at * stride..][..stride]
    }

    #[inline]
    pub(super) fn stride(&self, plane: usize) -> usize {
        self.width >> usize::from(plane > 0)
    }

    /// The motion of the macroblocks beside this row of them, and which row in it that is.
    pub(super) fn motion(&self, row: usize) -> Option<(&Motion, usize)> {
        const ROWS: usize = BAND / 16;
        let motion = self.band(row / ROWS).motion.as_ref()?;
        Some((motion, row % ROWS))
    }
}

/// Where a picture is made: all that changes until it is done.
pub struct Desk {
    size: [usize; 2],
    /// Luma, and the two of chroma, in half as many columns and rows: the middle of the range where the film has no colour.
    pub planes: [Plane; 3],
    pub motion: Motion,
    pub all: Vec<Macroblock>,
    /// Of each block of 4x4 for each list the difference of its vector, as far as the contexts tell it.
    pub differences: [Vec<[u8; 2]>; 2],
    _taken: Taken,
}

impl Desk {
    /// How much of the budget one for a picture of this size has.
    pub fn weight([width, height]: [usize; 2]) -> usize {
        // Samples and motion as a frame has them, and 130 bytes for each macroblock.
        width * height * 3
    }

    /// One for a picture of this size: the first of these that is, or a new one.
    pub fn of(old: &mut Vec<Desk>, size: [usize; 2], budget: &Budget) -> Result<Desk, Wrong> {
        old.retain(|of| of.size == size);
        if let Some(mut old) = old.pop() {
            old.all.fill(Macroblock::NEW);
            return Ok(old);
        }
        let [width, height] = size;
        let taken = budget.takes(Desk::weight(size)).ok_or(Wrong::Full)?;
        let plane = |width: usize, height: usize| Plane {
            samples: vec![128; width * height],
            stride: width,
        };
        let (fours, eights) = (width * height / 16, width * height / 64);
        Ok(Desk {
            size,
            planes: [
                plane(width, height),
                plane(width / 2, height / 2),
                plane(width / 2, height / 2),
            ],
            motion: Motion {
                vectors: [vec![[0; 2]; fours], vec![[0; 2]; fours]],
                indices: [vec![-1; eights], vec![-1; eights]],
                pictures: [vec![NOBODY; eights], vec![NOBODY; eights]],
            },
            all: vec![Macroblock::NEW; fours / 16],
            differences: [vec![[0; 2]; fours], vec![[0; 2]; fours]],
            _taken: taken,
        })
    }
}
