//! The page's picture: what of it a renderer drew into the memory that it shares with the zone, and what of it the window shows.

use crate::List;
use crate::field::record;

/// How many pixels a tile has to each side, each four bytes: red, green, blue and what the zone does not read.
pub const TILE: u32 = 256;
/// How many tiles the shared memory holds, which is all of it: a window of 3840 by 2160 pixels shows no more than 160 of them, and one
/// picture is drawn while another is shown.
pub const TILES: usize = 320;
/// The bytes of that memory.
pub const MEMORY: usize = TILES * TILE_BYTES;
pub const TILE_BYTES: usize = (TILE * TILE * 4) as usize;
/// How many pictures a renderer has at most that were not shown.
pub const UNSHOWN: u32 = 2;

record! {
    /// A picture of the page as it is, by its tiles that are drawn. A tile that is not drawn is of the ground's colour.
    pub struct Frame {
        /// Greater by one than that of the frame before.
        pub number: u32,
        /// When the page was so, in milliseconds since it began, by its own clock.
        pub at: u32,
        /// The page's whole size in pixels.
        pub width: u32,
        pub height: u32,
        /// How far its scripts scrolled it, in pixels, wherever the person has it.
        pub left: u32,
        pub top: u32,
        /// Red, green and blue, the last in the least byte.
        pub ground: u32,
        pub tiles: List<Tile, TILES>,
    }
}

record! {
    /// It shows the part of the page that begins so many tiles from its left and its upper edge.
    pub struct Tile {
        /// Its number in the shared memory. The renderer draws there again once a later frame without it was shown.
        pub place: u32,
        pub column: u32,
        pub row: u32,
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
