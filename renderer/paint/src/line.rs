//! Dashed and dotted lines, by which borders and outlines are drawn: Blink's StyledStrokeData, and DrawLineWithStyle of box_border_painter.cc.

use crate::style::Line;
use raster::list::Shape;
use raster::path::{Path, Point, Rect};
use raster::stroke::{Cap, Join, Pen};

/// StyledStrokeData::StrokeIsDashed: a thin dotted line has squares and a thick one has circles.
pub(crate) fn has_squares(line: Line, width: f32) -> bool {
    line == Line::Dashed || width <= 3.0
}

/// SelectBestDashGap.
fn best_gap(length: f32, dash: f32, gap: f32, is_closed: bool) -> f32 {
    let ends = if is_closed { 0.0 } else { 1.0 };
    let least = ((length + ends * gap) / (dash + gap)).floor();
    let of = |dashes: f32| (length - dashes * dash) / (dashes - ends);
    let (long, short) = (of(least), of(least + 1.0));
    match short <= 0.0 || (long - gap).abs() < (short - gap).abs() {
        true => long,
        false => short,
    }
}

/// DashEffectFromStrokeStyle: how long a dash and a gap are for a line so wide and so long, none where it is a whole one.
fn dashes(line: Line, width: f32, length: f32, is_closed: bool) -> Option<[f32; 2]> {
    if !has_squares(line, width) {
        let gap = match length < width * 2.0 {
            true => return Some([0.0, width * 2.0]),
            false => best_gap(length, width, width, is_closed),
        };
        // A little less, so that the last circle is there however the sums are rounded.
        return Some([0.0, gap + width - 0.01]);
    }
    let [dash, gap] = match line {
        Line::Dashed if width >= 3.0 => [width * 2.0, width],
        Line::Dashed => [width * 3.0, width * 2.0],
        _ => [width; 2],
    };
    if length <= dash * 2.0 {
        return None;
    }
    let two = 2.0 * dash + if is_closed { 2.0 } else { 1.0 } * gap;
    if length <= two {
        return Some([dash, gap].map(|part| part * length / two));
    }
    let gap = match line {
        Line::Dashed => best_gap(length, dash, gap, is_closed),
        _ => gap,
    };
    Some([dash, gap])
}

pub(crate) fn pen(width: f32, has_squares: bool) -> Pen {
    Pen {
        width,
        cap: if has_squares { Cap::Butt } else { Cap::Round },
        join: Join::Miter,
        limit: 4.0,
    }
}

/// The line along a path, `width` wide, whose dashes are those of a line as wide as `thick`.
pub fn along(path: &Path, line: Line, [width, thick]: [f32; 2], is_closed: bool) -> Shape {
    let dashes = dashes(line, thick, path.length(1.0).trunc(), is_closed);
    let dashed = dashes.map_or(path.clone(), |dashes| path.dashed(&dashes, 0.0, 1.0));
    Shape::Line(dashed, pen(width, has_squares(line, thick)))
}

/// How the squares of a thin dotted line come to have one at each of its ends: EnforceDotsAtEndpoints.
#[derive(Default)]
struct Ends {
    /// The first is drawn by itself, longer by so much, and the line goes on so much later.
    first: Option<[f32; 2]>,
    /// The last likewise.
    last: Option<f32>,
}

impl Ends {
    fn of(width: i32, length: i32) -> Ends {
        let (four, six) = (length % 4, length % 6);
        let first = match width {
            1 if length % 2 == 0 => Some([1.0, 1.0]),
            2 => match four {
                0 | 1 => Some([0.0, -1.0]),
                3 => Some([0.0, 1.0]),
                _ => None,
            },
            3 => match six {
                0 => Some([1.0, 1.0]),
                1 | 2 => Some([0.0, -1.0]),
                4 | 5 => Some([0.0, 1.0]),
                _ => None,
            },
            _ => None,
        };
        let last = match (width, four, six) {
            (2, 0, _) | (3, _, 1 | 5) => Some(0.0),
            (3, _, 0) => Some(1.0),
            _ => None,
        };
        Ends { first, last }
    }
}

/// A dashed or a dotted line through the middle of a rectangle of whole pixels, down or across it.
pub fn through(area: Rect, is_down: bool, line: Line) -> Vec<Shape> {
    let (width, [mut from, mut to]) = match is_down {
        true => (area.right - area.left, [area.top, area.bottom]),
        false => (area.bottom - area.top, [area.left, area.right]),
    };
    let part = |from: f32, to: f32| match is_down {
        true => Shape::Rect(Rect::new(area.left, from, area.right, to)),
        false => Shape::Rect(Rect::new(from, area.top, to, area.bottom)),
    };
    let dashes = dashes(line, width, to - from, false);
    let is_square = has_squares(line, width);
    let mut all = Vec::new();
    if line == Line::Dotted && is_square {
        let ends = Ends::of(width as i32, (to - from) as i32);
        if let Some([longer, later]) = ends.first {
            all.push(part(from, from + width + longer));
            from += 2.0 * width + later;
        }
        if let Some(longer) = ends.last {
            all.push(part(to - width - longer, to));
            to -= width + longer + 1.0;
        }
    } else if line == Line::Dotted {
        (from, to) = (from + width / 2.0, to - width / 2.0);
    }
    let at = |along: f32| match is_down {
        true => Point::new(area.left + width / 2.0, along),
        false => Point::new(along, area.top + width / 2.0),
    };
    let mut path = Path::new();
    path.move_to(at(from));
    path.line_to(at(to));
    let dashed = dashes.map_or(path.clone(), |dashes| path.dashed(&dashes, 0.0, 1.0));
    all.push(Shape::Line(dashed, pen(width, is_square)));
    all
}
