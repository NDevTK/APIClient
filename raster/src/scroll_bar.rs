//! What Chrome 159 draws for a scroll bar on Linux and Windows, NativeThemeFluent, for who draws a page and for who draws the window.
//!
//! Residual. Not covered: a narrow bar, the look under the pointer, and a bar shorter than 53 pixels, whose arrows and thumb are smaller in
//! Chrome. The next diff builds: the state as an argument, and the sizes of a short bar. Absence shows as: a tiny bar without a thumb.
//!
//! The round ends of a thumb that goes across are off by up to 5 of 255.

use crate::list::Shape;
use crate::path::{Path, Point, Rect, Rule};

/// That of the thumb and the arrows, and that of what is below them and of the corner between two bars.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Colors {
    pub thumb: [u8; 4],
    pub track: [u8; 4],
}

impl Colors {
    /// Those of a page that asks for none, in the light scheme and in the dark one.
    pub const LIGHT: Colors = Colors {
        thumb: [0x8b, 0x8b, 0x8b, 255],
        track: [0xfc, 0xfc, 0xfc, 255],
    };
    pub const DARK: Colors = Colors {
        thumb: [0x9f, 0x9f, 0x9f, 255],
        track: [0x2c, 0x2c, 0x2c, 255],
    };
}

/// How wide a bar is for the numbers below.
pub const WIDTH: f32 = 15.0;
/// What the arrow at each end has of the length, and the least that is left for the thumb.
pub const END: f32 = 18.0;
const LEAST: f32 = 17.0;

/// A box as its bar sees it along one axis.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Range {
    /// How much of it is seen, how much there is, and how far it is scrolled.
    pub seen: f32,
    pub whole: f32,
    pub at: f32,
}

/// Where the thumb is along a bar of this length, if there is room for one and something to scroll.
pub fn thumb(length: f32, range: Range) -> Option<[f32; 2]> {
    let room = length - 2.0 * END;
    if range.whole <= range.seen || room < LEAST {
        return None;
    }
    let size = (range.seen / range.whole * room).round().max(LEAST);
    let most = range.whole - range.seen;
    let at = ((room - size) * (range.at / most).clamp(0.0, 1.0)).floor();
    Some([END + at, END + at + size])
}

/// How long a bar is, and what is so far along it and over it: as if it went across, where one that goes down has the two sides the other
/// way round.
fn laid(area: Rect, is_down: bool) -> (f32, impl Fn(f32, f32) -> Point) {
    let (length, corner) = match is_down {
        true => (area.bottom - area.top, [area.top, area.left]),
        false => (area.right - area.left, [area.left, area.top]),
    };
    let place = move |along: f32, over: f32| {
        let (along, over) = (corner[0] + along, corner[1] + over);
        match is_down {
            true => Point::new(over, along),
            false => Point::new(along, over),
        }
    };
    (length, place)
}

/// The thumb of a bar at this place, if it has one.
pub fn thumb_shape(area: Rect, is_down: bool, range: Range) -> Option<Shape> {
    let (length, place) = laid(area, is_down);
    let [from, to] = thumb(length, range)?;
    let (start, end) = (place(from, 3.0), place(to, 12.0));
    let mut path = Path::new();
    path.add_rounded(Rect::new(start.x, start.y, end.x, end.y), [[4.5; 2]; 4]);
    Some(Shape::Path(path, Rule::NonZero))
}

/// A bar at this place, down where `is_down`.
pub fn shapes(area: Rect, is_down: bool, range: Range, colors: Colors) -> Vec<(Shape, [u8; 4])> {
    let mut all = below(area, is_down, colors);
    all.extend(thumb_shape(area, is_down, range).map(|shape| (shape, colors.thumb)));
    all
}

/// The same without its thumb, which is above it.
pub fn below(
    area: Rect,
    is_down: bool,
    Colors { thumb: ink, track }: Colors,
) -> Vec<(Shape, [u8; 4])> {
    let (length, place) = laid(area, is_down);
    let mut all = vec![(Shape::Rect(area), track)];
    // The part at each end that has an arrow, and where that begins in it.
    let end = END.min(length / 2.0);
    let begin = (end - 5.0) / 2.0;
    let starts = match is_down {
        true => [begin.floor(), (length - end + begin).floor()],
        false => [begin.floor() - 1.0, (length - end + begin).floor() + 1.0],
    };
    let rows = if end < 13.0 { 0 } else { 5 };
    for row in (0..rows).map(|row| row as f32) {
        // Chrome draws them without smooth edges: rows of whole pixels, the shortest at the end of the bar.
        for along in [starts[0] + row, starts[1] + 4.0 - row] {
            let (start, end) = (place(along, 7.0 - row), place(along + 1.0, 8.0 + row));
            let row = Rect::new(start.x, start.y, end.x, end.y);
            all.push((Shape::Rect(row), ink));
        }
    }
    all
}
