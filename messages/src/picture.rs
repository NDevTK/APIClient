//! The page's picture: what of it a renderer drew into the memory that it shares with the zone, and what of it the window shows.

use crate::field::{choice, record};
use crate::{Field, List, Piece, Wrong};

/// How many pixels a tile has to each side, each four bytes: red, green, blue and alpha.
pub const TILE: u32 = 256;
/// How many tiles the shared memory holds, which is all of it: a window of 3840 by 2160 pixels shows no more than 160 of them, and one
/// picture is drawn while another is shown.
pub const TILES: usize = 320;
/// The bytes of that memory.
pub const MEMORY: usize = TILES * TILE_BYTES;
pub const TILE_BYTES: usize = (TILE * TILE * 4) as usize;
/// How many parts of a page a frame says that hold the wheel.
pub const HOLDS: usize = 64;
/// How many layers a frame has at most.
pub const LAYERS: u32 = 32;
/// How much of a picture the window filters for a frame, in pixels that go through a step as `raster::filter::Made::cost` counts them: a head
/// or a menu, and not a whole window. It is about 13 ms of the thread that has the toolbar and the close button too, so the zone counts for
/// itself. What is beyond it the renderer draws into its own picture.
pub const FILTERED: u64 = 3 << 18;
/// How many steps a filter of what is below a layer has at most.
pub const STEPS: usize = 8;
/// How many pictures a renderer has at most that were not shown.
pub const UNSHOWN: u32 = 2;

record! {
    /// A picture of the page as it is, by its tiles that are drawn. A tile that is not drawn shows what is below it, which is the ground's
    /// colour below the first layer. The tiles of the first are opaque, and the colours of the others are multiplied by their alpha.
    pub struct Frame {
        /// Greater by one than that of the frame before.
        pub number: u32,
        /// When the page was so, in milliseconds since it began, by its own clock.
        pub at: u32,
        /// The page's whole size in pixels.
        pub width: u32,
        pub height: u32,
        /// How far it is scrolled, in pixels. The person may have it further by the turns of the wheel behind the first so many.
        pub left: u32,
        pub top: u32,
        pub wheels: u32,
        /// How wide the window's scroll bar at its right is, and how high the one below. The window draws them over the page.
        pub across: u32,
        pub down: u32,
        /// Their colours, that of the thumb and the arrows and that of the track, as `ground` has it.
        pub thumb: u32,
        pub track: u32,
        /// Where a turn may be for something else than the page: a box that scrolls, or all of it where a script may cancel one.
        pub holds: List<Area, HOLDS>,
        /// Red, green and blue, the last in the least byte.
        pub ground: u32,
        /// The layers that stand still in the window as the page goes by, a bit for each, the least for the first.
        pub stills: u32,
        pub tiles: List<Tile, TILES>,
        /// The layers that are no picture, but a filter of what is below them.
        pub backdrops: List<Backdrop, { LAYERS as usize }>,
    }
}

record! {
    /// filter-effects-2 §2.1: a part of what is below a layer goes through filters, and is laid there again as far as the alpha of the layer's
    /// tiles says.
    pub struct Backdrop {
        pub layer: u32,
        /// The part, as a tile of the layer has its place, at whose sides what is below is mirrored.
        pub area: Area,
        /// The two axes of the filters' space and its origin, in pixels.
        pub map: [Number; 6],
        pub steps: List<Step, STEPS>,
    }
}

choice! {
    pub enum Step {
        /// Four rows for red, green, blue and alpha of a colour that is not multiplied, each with what is added.
        Colors { by: [Number; 20], } = 0,
        /// By a standard deviation.
        Blur { sigma: Number, } = 1,
        /// Of what is there, so far beside it, by a standard deviation and in a colour, whose alpha is in the least byte.
        Shadow { across: Number, down: Number, sigma: Number, color: u32, } = 2,
    }
}

/// A number that is one.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Number(pub f32);

// None that is read is a NaN.
impl Eq for Number {}

impl Field for Number {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.to_bits().write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Number, Wrong> {
        let number = f32::from_bits(u32::read(from)?);
        number
            .is_finite()
            .then_some(Number(number))
            .ok_or(Wrong::Infinite)
    }
}

impl<const N: usize> Field for [Number; N] {
    const MOST: usize = N * Number::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.iter().for_each(|number| number.write(to));
    }

    fn read(from: &mut Piece<'_>) -> Result<[Number; N], Wrong> {
        let mut all = [Number::default(); N];
        for number in &mut all {
            *number = Number::read(from)?;
        }
        Ok(all)
    }
}

record! {
    /// It shows what of that layer begins so many tiles from the left and the upper edge of the page, or of the window where the layer stands
    /// still.
    pub struct Tile {
        /// Its number in the shared memory. The renderer draws there again once a later frame without it was shown.
        pub place: u32,
        pub column: u32,
        pub row: u32,
        pub layer: u32,
    }
}

record! {
    /// What of a page is to be drawn, in whole tiles.
    pub struct Wanted {
        /// What the window shows, which is drawn first.
        pub seen: Area,
        /// That with what lies around it.
        pub all: Area,
    }
}

record! {
    /// A part of the page, in its pixels.
    pub struct Area {
        pub left: u32,
        pub top: u32,
        pub right: u32,
        pub bottom: u32,
    }
}
