//! A picture as others are made from it, and the desk that it is made at.

use super::macroblock::Macroblock;
use crate::frame::{BAND, Frame};
use crate::{Budget, Plane, Taken, Wrong};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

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

/// The samples of a picture, and what else others take from it.
pub struct Picture {
    pub frame: Arc<Frame>,
    /// Another for each picture of a decoder, from 1 on.
    pub number: u32,
    /// §8.2.1 PicOrderCnt.
    pub order: i32,
    /// Of each band of one that others are made from, which is there before the band is.
    motions: Box<[OnceLock<Motion>]>,
}

impl Deref for Picture {
    type Target = Frame;

    fn deref(&self) -> &Frame {
        &self.frame
    }
}

impl Picture {
    /// How much of the budget one of this size has.
    pub fn weight([width, height]: [usize; 2]) -> usize {
        // Its motion has 0.7 bytes for each sample of luma.
        Frame::weight([width, height]) + width * height
    }

    pub fn new(frame: Frame, number: u32, order: i32) -> Picture {
        let motions = (0..frame.bands()).map(|_| OnceLock::new()).collect();
        Picture {
            frame: Arc::new(frame),
            number,
            order,
            motions,
        }
    }

    /// Its next band is as these have it.
    pub fn gives(&self, at: usize, planes: &[Plane; 3], motion: Option<&Motion>) {
        if let Some(of) = motion {
            let part = |per: usize| {
                let of = |row: usize| row.min(self.height) / per * (self.width / per);
                of(at * BAND)..of((at + 1) * BAND)
            };
            let (fours, eights) = (part(4), part(8));
            let own = Motion {
                vectors: [0, 1].map(|list| of.vectors[list][fours.clone()].to_vec()),
                indices: [0, 1].map(|list| of.indices[list][eights.clone()].to_vec()),
                pictures: [0, 1].map(|list| of.pictures[list][eights.clone()].to_vec()),
            };
            let is_new = self.motions[at].set(own).is_ok();
            assert!(is_new, "each band is given once");
        }
        self.frame.gives(at, planes);
    }

    /// The motion of the macroblocks beside this row of them, which was waited for, and which row in it that is.
    pub fn motion(&self, row: usize) -> Option<(&Motion, usize)> {
        const ROWS: usize = BAND / 16;
        Some((self.motions[row / ROWS].get()?, row % ROWS))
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
        // Samples and motion as a picture has them, and 130 bytes for each macroblock.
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
