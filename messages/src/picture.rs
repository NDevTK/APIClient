//! The page's picture: what of it a renderer drew into the memory that it shares with the zone, and what of it the window shows.

use crate::field::{choice, record};
use crate::films::Film;
use crate::windows::Navigable;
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
/// How many texts a page of the browser's own shows for the window to put elsewhere, and of how many characters it says
/// where they are.
pub const LINES: usize = 128;
pub const LETTERS: usize = 1 << 10;
/// How many layers a frame has at most.
pub const LAYERS: u32 = 32;
/// How many boxes that scroll a frame has layers for at most. A placeholder, measured on no real site: what a page has beyond them is drawn
/// with what is around it, so that a scroll of it takes longer and nothing of it is missing.
pub const SCROLLERS: usize = 16;
/// The same of boxes that stick.
pub const STICKIES: usize = 16;
/// How many parts the scroll bars of a window have that the page says something of: what is below the thumb of each, the thumbs, and the corner.
pub const BARS: usize = 5;
/// How much the window puts together for a picture at most, so many times the pixels that it shows of the page: the thread that does it has
/// the close button too. Both sides count by `covers`: a renderer has fewer layers before a page would go beyond it, by which that page is
/// slower and shows the same, and the zone leaves out what one that lies has above it. A placeholder as `SCROLLERS` is.
pub const COVERED: u64 = 8;

/// How many pixels a layer of so many tiles covers at most, wherever it is scrolled to: no more than the window has, nor than the box that
/// scrolls it leaves of it.
pub fn covers(tiles: usize, cut: Option<&Area>, window: [u32; 2]) -> u64 {
    let product = |[a, b]: [u32; 2]| u64::from(a) * u64::from(b);
    let left = cut.map(|of| {
        product([
            of.right.saturating_sub(of.left),
            of.bottom.saturating_sub(of.top),
        ])
    });
    let own = (tiles as u64).saturating_mul(product([TILE; 2]));
    own.min(product(window)).min(left.unwrap_or(u64::MAX))
}
/// So many times the window's pixels a group of layers costs as well: those below it are kept, and mixed with those of the group.
pub const GROUP: u64 = 2;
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
        /// The map that its tiles are drawn by, as `Wanted` has it. Its layers and frames stand in what comes of that then, which begins at nothing and
        /// has the scroll bars in it.
        pub map: Option<[Number; 6]>,
        /// How wide the window's scroll bar at its right is, and how high the one below. The window draws them over the page.
        pub across: u32,
        pub down: u32,
        /// Their colours, that of the thumb and the arrows and that of the track, as `ground` has it.
        pub thumb: u32,
        pub track: u32,
        /// What the page has for them instead of these.
        pub bars: Option<Bars>,
        /// Where a turn may be for something else than the page: a box that scrolls, or all of it where a script may cancel one.
        pub holds: List<Area, HOLDS>,
        /// Where the next text goes that the person writes, if they write in the document.
        pub writes: Option<Writes>,
        /// Of a page of the browser's own where the elements of its body stand that have a number as their id.
        pub lines: List<Line, LINES>,
        /// Of those of them that are written in, a `pre` with one text each, each character, one line's behind the other's.
        pub letters: List<Letter, LETTERS>,
        /// Red, green and blue, the last in the least byte.
        pub ground: u32,
        /// The boxes that have layers of their own, each behind the one that it is in.
        pub scrollers: List<Scroller, SCROLLERS>,
        /// What sticks and has layers of its own.
        pub stickies: List<Sticky, STICKIES>,
        /// From below. The window puts them together, each from its own tiles.
        pub layers: List<Layer, { LAYERS as usize }>,
        /// Those that are seen as one thing, none of which has another in it.
        pub groups: List<Group, { LAYERS as usize }>,
        pub tiles: List<Tile, TILES>,
        /// The layers that are no picture, but a filter of what is below them.
        pub backdrops: List<Backdrop, { LAYERS as usize }>,
        /// The layers that show documents of other renderers, or films, each in one of its own.
        pub embeds: List<Embed, { LAYERS as usize }>,
    }
}

impl Frame {
    /// Whether each place among the parts of the frame that it names is one that it has, as is each pixel of a bar: the window looks there without
    /// another look. Every field stands here, so that one more is not forgotten. The others are numbers, of which the window takes any.
    pub fn names_what_it_has(&self) -> bool {
        let Frame {
            scrollers,
            stickies,
            layers,
            tiles,
            backdrops,
            embeds,
            groups,
            bars,
            number: _,
            at: _,
            width: _,
            height: _,
            left: _,
            top: _,
            wheels: _,
            across: _,
            down: _,
            thumb: _,
            track: _,
            holds: _,
            writes: _,
            lines: _,
            letters: _,
            map: _,
            ground: _,
        } = self;
        // Each is moved by one that is before it, or by what sticks in one that is, so that no two move each other.
        let is_scroller = |on: &Ground, before: usize| match on {
            Ground::Page => true,
            Ground::Scroller { at } => (*at as usize) < before,
            Ground::Window | Ground::Sticky { .. } => false,
        };
        let stands = |on: &Ground, before: usize| match on {
            Ground::Window => true,
            Ground::Sticky { at } => {
                let own = stickies.get(*at as usize);
                own.is_some_and(|own| is_scroller(&own.on, before))
            }
            on => is_scroller(on, before),
        };
        let has_bars =
            |of: &Bars| (of.place as usize) < TILES && of.parts.iter().all(Bar::is_whole);
        let is_layer = |of: u32| (of as usize) < layers.len();
        (scrollers.iter().enumerate()).all(|(at, of)| stands(&of.on, at))
            && stickies.iter().all(|of| is_scroller(&of.on, scrollers.len()))
            && layers.iter().all(|of| stands(&of.on, scrollers.len()))
            && (tiles.iter()).all(|of| (of.place as usize) < TILES && is_layer(of.layer))
            && backdrops.iter().all(|of| is_layer(of.layer))
            && embeds.iter().all(|of| is_layer(of.layer))
            && bars.iter().all(has_bars)
            // Each group ends before the next begins.
            && groups.is_sorted_by(|a, b| a.end <= b.first)
            && groups.iter().all(|of| of.first < of.end && of.end as usize <= layers.len())
    }
}

record! {
    /// The scroll bars of the window as the page says how they look, whose pixels are in a place for a tile of the shared memory.
    pub struct Bars {
        pub place: u32,
        /// From below.
        pub parts: List<Bar, BARS>,
    }
}

record! {
    /// A part of one, as lines of pixels across the bar: each is over so many pixels along it as four bytes say, the least first, and has its pixels
    /// behind that, whose colours are multiplied by their alpha.
    pub struct Bar {
        pub is_down: bool,
        /// Where it is in the window, a thumb as nothing is scrolled, and how wide the bar is.
        pub left: u32,
        pub top: u32,
        pub wide: u32,
        /// How far it goes until the page is at its end. Nothing for what stands still.
        pub goes: u32,
        /// Behind how many fours of bytes of the place its lines begin, and how many there are.
        pub first: u32,
        pub lines: u32,
    }
}

impl Bar {
    /// How many fours of bytes its lines are.
    pub fn count(&self) -> u64 {
        u64::from(self.lines) * (u64::from(self.wide) + 1)
    }

    /// Whether all of them are in the place.
    pub fn is_whole(&self) -> bool {
        u64::from(self.first).saturating_add(self.count()) <= u64::from(TILE * TILE)
    }
}

record! {
    pub struct Line {
        /// The id.
        pub number: u32,
        /// In pixels of the page.
        pub at: Area,
        /// How many of the letters are its own.
        pub letters: u32,
    }
}

record! {
    pub struct Letter {
        /// From the left of `at` on. One that is part of the letter before it has no width.
        pub left: Number,
        pub right: Number,
        pub is_rtl: bool,
    }
}

record! {
    pub struct Writes {
        /// In pixels of the page, no wider than a caret.
        pub at: Area,
        /// How often the page left a text that an input method had under way, by which that method begins anew.
        pub left: u32,
        /// It is a password, of which no method hears: what the person writes is of their keys alone.
        pub is_secret: bool,
    }
}

choice! {
    /// What moves a layer or a box that scrolls.
    pub enum Ground {
        /// It stands still as the page goes by.
        Window = 0,
        Page = 1,
        /// By its place among the frame's.
        Scroller { at: u32, } = 2,
        /// The same. What is on it has its places as if it did not stick.
        Sticky { at: u32, } = 3,
    }
}

record! {
    pub struct Layer {
        pub on: Ground,
        /// How much of it is seen: what is below shows through it by the rest.
        pub opacity: Number,
    }
}

record! {
    /// The layers from the first on to that before `end`, of which so much is seen once they are put together.
    pub struct Group {
        pub first: u32,
        pub end: u32,
        pub opacity: Number,
    }
}

record! {
    /// A box of the page in which some layers move as the person turns the wheel over it: the window moves them at once, and the page hears
    /// of it. What of a layer is outside of `cut` is not seen.
    pub struct Scroller {
        /// The same in each frame.
        pub number: u32,
        pub on: Ground,
        /// Where it shows what is in it, on its ground.
        pub port: Area,
        pub cut: Cut,
        /// How large all of that is, and how far it is scrolled.
        pub width: u32,
        pub height: u32,
        pub left: u32,
        pub top: u32,
    }
}

record! {
    /// css-position-3 §3.4 Scroll Position of Sticky Positioned Boxes: what is moved by as much as the page or the box is scrolled that it is in.
    pub struct Sticky {
        /// The page or a scroller.
        pub on: Ground,
        pub across: Held,
        pub down: Held,
    }
}

record! {
    /// What holds it along an axis: for an inset of its end and of its start how far it would have to be moved to be inside of that, where nothing is
    /// scrolled, and how far it may be. The first is more by as much as is scrolled.
    pub struct Held {
        pub end: Option<[Number; 2]>,
        pub start: Option<[Number; 2]>,
    }
}

impl Held {
    /// How many pixels it is moved, as `renderer_layout::place::Held` has it.
    pub fn moved(&self, scrolled: f64) -> f64 {
        let of = |of: &[Number; 2]| of.map(|of| f64::from(of.0));
        let back = self.end.as_ref().map(of);
        let back = back.map_or(0.0, |[over, room]| {
            (over + scrolled).min(0.0).max(room.min(0.0))
        });
        let on = self.start.as_ref().map(of);
        let on = on.map_or(0.0, |[over, room]| {
            (over + scrolled - back)
                .max(0.0)
                .min((room - back).max(0.0))
        });
        // The nearest, of two the greater.
        (back + on + 0.5).floor()
    }

    /// How far it is moved at the least and at the most.
    pub fn reach(&self) -> [f64; 2] {
        let room = |of: &Option<[Number; 2]>| of.map_or(0.0, |[_, room]| f64::from(room.0));
        [
            room(&self.end).min(0.0).floor(),
            room(&self.start).max(0.0).ceil(),
        ]
    }
}

record! {
    /// A part of a ground whose corners are round by these radii, clockwise from the upper left one.
    pub struct Cut {
        pub area: Area,
        pub corners: [Number; 4],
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

record! {
    /// A layer that shows a picture that another process draws.
    pub struct Embed {
        pub layer: u32,
        pub of: Whose,
        /// How large the picture is, and how it stands on the layer's ground: its two axes, and where it begins, which may be before that. That
        /// is in whole pixels where it is only moved.
        pub width: u32,
        pub height: u32,
        pub map: [Number; 6],
        /// What of the ground it is seen in.
        pub cut: Area,
        /// Whether so much of it is seen as the alpha of the layer's tiles says. It has none where all of it is.
        pub is_masked: bool,
    }
}

choice! {
    /// Whose picture it is.
    #[derive(Copy, PartialOrd, Ord)]
    pub enum Whose {
        /// That of a document whose container is in this one, and has this window.
        Window { window: Navigable, } = 0,
        /// Of the page's own films.
        Film { film: Film, } = 1,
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

record! {
    /// It shows what of that layer begins so many tiles from the left and the upper edge of what moves it: the page, the window where it stands
    /// still, or all that is in a box that scrolls.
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
        /// Of the last frame's boxes that scroll, those that are seen or near to it.
        pub scrollers: List<Within, SCROLLERS>,
        /// Of a document in a frame that is more than moved: where the pixels of its window are in the picture that is wanted, by two axes and an
        /// origin. The parts are of that picture then, and not of the page.
        pub map: Option<[Number; 6]>,
    }
}

record! {
    /// The same of all that is in a box that scrolls, by the number that a `Scroller` has.
    pub struct Within {
        pub scroller: u32,
        pub seen: Area,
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
