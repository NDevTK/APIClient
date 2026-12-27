//! The page's picture: what of it a renderer drew into the memory that it shares with the zone, and what of it the window shows.

use crate::List;
use crate::field::record;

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
        /// Where a turn may be for something else than the page: a box that scrolls, or all of it where a script may cancel one.
        pub holds: List<Area, HOLDS>,
        /// Red, green and blue, the last in the least byte.
        pub ground: u32,
        /// The layers that stand still in the window as the page goes by, a bit for each, the least for the first.
        pub stills: u32,
        pub tiles: List<Tile, TILES>,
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
    /// A part of the page, in its pixels.
    pub struct Area {
        pub left: u32,
        pub top: u32,
        pub right: u32,
        pub bottom: u32,
    }
}
