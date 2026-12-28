//! What Chrome 159 draws for a scroll bar on Linux and Windows, NativeThemeFluent, for who draws a page and for who draws the window.
//!
//! Residual. Not covered: a narrow bar, the look under the pointer, and a bar shorter than 53 pixels, whose arrows and thumb are smaller in
//! Chrome. The next diff builds: the state as an argument, and the sizes of a short bar. Absence shows as: a tiny bar without a thumb.
//!
//! The round ends of a thumb that goes across are off by up to 5 of 255.

use crate::list::{Item, Paint, Shape};
use crate::mode::Mode;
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

/// How wide a bar is for the numbers below. One that is wider is that of a screen whose own pixels are so many times as large.
pub const WIDTH: f32 = 15.0;
/// What the arrow at each end has of the length, and the least that is left for the thumb.
const END: f32 = 18.0;
const LEAST: f32 = 17.0;

/// How many times as large as here the parts of a bar are that is so wide.
fn scale(width: f32) -> f32 {
    (width / WIDTH).max(1.0)
}

/// How long the part at each end is that has the arrow, of a bar that is so wide.
pub fn end(width: f32) -> f32 {
    (END * scale(width)).round()
}

/// A box as its bar sees it along one axis.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Range {
    /// How much of it is seen, how much there is, and how far it is scrolled.
    pub seen: f32,
    pub whole: f32,
    pub at: f32,
}

/// Where the thumb is along a bar of this length and width, if there is room for one and something to scroll.
pub fn thumb([length, width]: [f32; 2], range: Range) -> Option<[f32; 2]> {
    let (end, least) = (end(width), (LEAST * scale(width)).round());
    let room = length - 2.0 * end;
    if range.whole <= range.seen || room < least {
        return None;
    }
    let size = (range.seen / range.whole * room).round().max(least);
    let most = range.whole - range.seen;
    let at = ((room - size) * (range.at / most).clamp(0.0, 1.0)).floor();
    Some([end + at, end + at + size])
}

/// How long and how wide a bar is, and what is so far along it and over it: as if it went across, where one that goes down has the two sides the other
/// way round.
fn laid(area: Rect, is_down: bool) -> ([f32; 2], impl Fn(f32, f32) -> Point) {
    let [wide, high] = [area.right - area.left, area.bottom - area.top];
    let (size, corner) = match is_down {
        true => ([high, wide], [area.top, area.left]),
        false => ([wide, high], [area.left, area.top]),
    };
    let place = move |along: f32, over: f32| {
        let (along, over) = (corner[0] + along, corner[1] + over);
        match is_down {
            true => Point::new(over, along),
            false => Point::new(along, over),
        }
    };
    (size, place)
}

/// The thumb of a bar at this place, if it has one.
pub fn thumb_shape(area: Rect, is_down: bool, range: Range) -> Option<Shape> {
    let (size, place) = laid(area, is_down);
    let ([from, to], by) = (thumb(size, range)?, scale(size[1]));
    let (start, end) = (place(from, 3.0 * by), place(to, 12.0 * by));
    let mut path = Path::new();
    path.add_rounded(
        Rect::new(start.x, start.y, end.x, end.y),
        [[4.5 * by; 2]; 4],
    );
    Some(Shape::Path(path, Rule::NonZero))
}

/// A bar at this place, down where `is_down`.
pub fn shapes(area: Rect, is_down: bool, range: Range, colors: Colors) -> Vec<(Shape, [u8; 4])> {
    let mut all = below(area, is_down, colors);
    all.extend(thumb_shape(area, is_down, range).map(|shape| (shape, colors.thumb)));
    all
}

/// The bars of a window and the corner between them, by how large it is, how much of that shows its page, how large the page is and how far it is
/// scrolled.
pub fn of_window([size, seen, whole, scrolled]: [[u32; 2]; 4], colors: Colors) -> Vec<Item> {
    let range = |axis: usize| Range {
        seen: seen[axis] as f32,
        whole: whole[axis] as f32,
        at: scrolled[axis] as f32,
    };
    let rect = |[left, top]: [u32; 2], [right, bottom]: [u32; 2]| {
        Rect::new(left as f32, top as f32, right as f32, bottom as f32)
    };
    let ([width, height], [wide, high]) = (size, seen);
    let mut all = Vec::new();
    if wide < width {
        let area = rect([wide, 0], [width, high]);
        all.extend(shapes(area, true, range(1), colors));
    }
    if high < height {
        let area = rect([0, high], [wide, height]);
        all.extend(shapes(area, false, range(0), colors));
    }
    if wide < width && high < height {
        let corner = Shape::Rect(rect(seen, size));
        all.push((corner, colors.track));
    }
    let item = |(shape, color)| Item {
        shape,
        paint: Paint::Color(color),
        mode: Mode::SrcOver,
    };
    all.into_iter().map(item).collect()
}

/// The same without its thumb, which is above it.
pub fn below(
    area: Rect,
    is_down: bool,
    Colors { thumb: ink, track }: Colors,
) -> Vec<(Shape, [u8; 4])> {
    let ([length, width], place) = laid(area, is_down);
    let mut all = vec![(Shape::Rect(area), track)];
    // The part at each end that has an arrow, and where that begins in it.
    let by = scale(width);
    let end = end(width).min(length / 2.0);
    // So many rows of whole pixels, each a pixel longer at both ends than the one before.
    let high = (5.0 * by).round();
    let begin = (end - high) / 2.0;
    let starts = match is_down {
        true => [begin.floor(), (length - end + begin).floor()],
        false => [begin.floor() - 1.0, (length - end + begin).floor() + 1.0],
    };
    let rows = if end < 13.0 * by { 0 } else { high as u8 };
    let middle = (width.max(WIDTH) / 2.0).floor();
    for row in (0..rows).map(f32::from) {
        // Chrome draws them without smooth edges: rows of whole pixels, the shortest at the end of the bar.
        for along in [starts[0] + row, starts[1] + high - 1.0 - row] {
            let (start, end) = (
                place(along, middle - row),
                place(along + 1.0, middle + 1.0 + row),
            );
            let row = Rect::new(start.x, start.y, end.x, end.y);
            all.push((Shape::Rect(row), ink));
        }
    }
    all
}
