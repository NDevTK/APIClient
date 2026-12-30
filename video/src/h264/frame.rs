//! A decoded picture, with what a later one takes from it.

use crate::{Budget, Color, Plane, Taken, Wrong};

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

pub struct Frame {
    /// Another for each picture of a decoder, from 1 on.
    pub number: u32,
    /// In samples, which are whole macroblocks.
    pub width: usize,
    pub height: usize,
    /// The columns and rows that are not shown, at the left, the right, the top and the bottom.
    pub crop: [u32; 4],
    pub color: Color,
    /// Luma, and the two of chroma, in half as many columns and rows: the middle of the range where the film has no colour.
    pub planes: [Plane; 3],
    /// §8.2.1 PicOrderCnt.
    pub order: i32,
    pub motion: Motion,
    _taken: Taken,
}

impl Frame {
    /// One of this size, in the place of another of whose room it makes use.
    pub fn new(
        old: Option<Frame>,
        [width, height]: [usize; 2],
        budget: &Budget,
    ) -> Result<Frame, Wrong> {
        if let Some(old) = old.filter(|old| [old.width, old.height] == [width, height]) {
            return Ok(old);
        }
        // Its samples and motion have 2.2 bytes for each of luma, and the decoder has something for each macroblock too.
        let taken = budget.takes(width * height / 2 * 5).ok_or(Wrong::Full)?;
        let plane = |width: usize, height: usize| Plane {
            samples: vec![128; width * height],
            stride: width,
        };
        let (fours, eights) = (width * height / 16, width * height / 64);
        Ok(Frame {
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
            planes: [
                plane(width, height),
                plane(width / 2, height / 2),
                plane(width / 2, height / 2),
            ],
            order: 0,
            motion: Motion {
                vectors: [vec![[0; 2]; fours], vec![[0; 2]; fours]],
                indices: [vec![-1; eights], vec![-1; eights]],
                pictures: [vec![NOBODY; eights], vec![NOBODY; eights]],
            },
            _taken: taken,
        })
    }
}
