//! css-backgrounds-3 §3 Borders: the four sides of a box, whose widths are whole pixels.
//!
//! Residual. Not covered: dashed, dotted, inset, outset, groove and ridge lines, `double` beside another border, sides that let something
//! through beside others, which Blink draws in layers, and round corners whose inner ones do not fit beside each other. The next diff
//! builds: the rest of BoxBorderPainter. Absence shows as: a `border-style` among the gaps, and corners of translucent borders that are
//! darker or lighter than Chrome's.
//!
//! Residual. Not covered: a ring of one width whose corners are quarters of circles, which GraphicsContext::FillDRRect strokes and does not
//! fill; and at round corners of sides that are not alike the two clips, that by the outer contour and that by the inner, which are one here.
//! The next diff builds: the stroker of `raster`, SkPathStroker, and a clip that leaves a shape out. Absence shows as: a few pixels at such
//! corners that are off Chrome's by up to twenty of 255.

use crate::corners::Rounded;
use crate::style::{Color, Line, color, line};
use raster::list::Shape;
use raster::path::{Path, Point, Rect, Rule};
use renderer_css::style::Style;
use std::collections::BTreeSet;

pub const SIDES: [[&str; 3]; 4] = [
    ["border-top-width", "border-top-style", "border-top-color"],
    [
        "border-right-width",
        "border-right-style",
        "border-right-color",
    ],
    [
        "border-bottom-width",
        "border-bottom-style",
        "border-bottom-color",
    ],
    [
        "border-left-width",
        "border-left-style",
        "border-left-color",
    ],
];

/// A side that has a width. One that is transparent has its corners all the same.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Side {
    width: f32,
    line: Line,
    color: Color,
}

fn side(style: &Style, [width, kind, ink]: [&str; 3]) -> Option<Side> {
    let line = line(style, kind);
    let (width, _) = style.named(width).number()?;
    let width = width as f32;
    let color = color(style, ink)?;
    let is_there = line != Line::None && width > 0.0;
    is_there.then_some(Side { width, line, color })
}

/// How wide a side is that is seen.
pub fn wide(style: &Style, names: [&str; 3]) -> Option<f32> {
    side(style, names).map(|side| side.width)
}

/// How wide the four are, whether or not they are seen.
pub fn widths(style: &Style) -> [f32; 4] {
    SIDES.map(|[width, kind, _]| match line(style, kind) {
        Line::None => 0.0,
        _ => style
            .named(width)
            .number()
            .map_or(0.0, |(width, _)| width as f32),
    })
}

/// The area between two contours, of which one is in the other.
fn ring(outer: Rounded, inner: Rounded) -> Shape {
    let mut path = Path::new();
    outer.add_to(&mut path);
    if !inner.rect.is_empty() {
        inner.add_to(&mut path);
    }
    Shape::Path(path, Rule::EvenOdd)
}

/// What a side covers of its box: all of it to its ends, or up to the line that leads from the outer corner to the inner one where it is
/// mitred with the side before it, and with the one behind it.
fn slice(outer: Rect, inner: Rect, side: usize, [before, behind]: [bool; 2]) -> Shape {
    let mut path = Path::new();
    let (out, own) = (corners(outer), corners(inner));
    let next = (side + 1) % 4;
    if !before && !behind {
        let (a, b) = (out[side], own[next]);
        let (a, b) = match side {
            0 => (a, Point::new(outer.right, b.y)),
            1 => (Point::new(own[side].x, a.y), out[next]),
            2 => (Point::new(outer.left, own[side].y), out[side]),
            _ => (out[next], Point::new(own[side].x, outer.bottom)),
        };
        return Shape::Rect(Rect::new(a.x, a.y, b.x, b.y));
    }
    // Straight on from the outer corner, where there is no mitre.
    let square = |at: usize| match side {
        0 | 2 => Point::new(out[at].x, own[at].y),
        _ => Point::new(own[at].x, out[at].y),
    };
    path.move_to(out[side]);
    path.line_to(out[next]);
    path.line_to(if behind { own[next] } else { square(next) });
    path.line_to(if before { own[side] } else { square(side) });
    path.close();
    Shape::Path(path, Rule::NonZero)
}

fn corners(r: Rect) -> [Point; 4] {
    [
        Point::new(r.left, r.top),
        Point::new(r.right, r.top),
        Point::new(r.right, r.bottom),
        Point::new(r.left, r.bottom),
    ]
}

/// The same where the corners are round, whose inner contour is further into the box than its corners: on along the mitres until they meet.
fn wedge(outer: Rect, inner: Rect, side: usize) -> Shape {
    let (out, own) = (corners(outer), corners(inner));
    let next = (side + 1) % 4;
    let way = |at: usize| Point::new(own[at].x - out[at].x, own[at].y - out[at].y);
    let (a, b) = (way(side), way(next));
    let along =
        |at: usize, way: Point, by: f32| Point::new(out[at].x + way.x * by, out[at].y + way.y * by);
    let mut path = Path::new();
    path.move_to(out[side]);
    path.line_to(out[next]);
    let cross = a.x * b.y - a.y * b.x;
    let from = Point::new(out[next].x - out[side].x, out[next].y - out[side].y);
    let by = (from.x * b.y - from.y * b.x) / cross;
    // What is beyond the middle is the other side's.
    let (width, size) = match side {
        0 | 2 => (a.y.abs(), outer.bottom - outer.top),
        _ => (a.x.abs(), outer.right - outer.left),
    };
    let most = size / 2.0 / width;
    if by > 0.0 && by <= most {
        path.line_to(along(side, a, by));
    } else {
        path.line_to(along(next, b, most));
        path.line_to(along(side, a, most));
    }
    path.close();
    Shape::Path(path, Rule::NonZero)
}

/// What is painted of the borders, and what all of it is cut to.
#[derive(Default)]
pub struct Drawn {
    pub clip: Option<Shape>,
    pub shapes: Vec<(Shape, Color)>,
}

/// The borders of a box, from the top one on as the clock goes.
#[derive(Default)]
pub struct Borders([Option<Side>; 4]);

impl Borders {
    /// Without the left or the right one where the box goes on in another line.
    pub fn of(style: &Style, ends: [bool; 2], gaps: &mut BTreeSet<&'static str>) -> Borders {
        let mut sides = SIDES.map(|names| side(style, names));
        if !ends[0] {
            sides[3] = None;
        }
        if !ends[1] {
            sides[1] = None;
        }
        if sides.iter().flatten().any(|side| side.line == Line::Other) {
            gaps.insert("a `border-style` that is neither `solid` nor `double`");
        }
        Borders(sides)
    }

    /// One side of a style and no other, so wide, as if it were the one above or the one at the left: css-tables-3 §5.3.4 has other names
    /// for two of the lines.
    pub fn alone(
        style: &Style,
        names: [&str; 3],
        is_down: bool,
        width: f32,
        gaps: &mut BTreeSet<&'static str>,
    ) -> Borders {
        let own = side(style, names).map(|side| Side { width, ..side });
        if own.is_some_and(|side| side.line == Line::Other) {
            gaps.insert("a `border-style` that is neither `solid` nor `double`");
        }
        let mut sides = [None; 4];
        sides[if is_down { 3 } else { 0 }] = own;
        Borders(sides)
    }

    /// Each side's width, or so much of it.
    fn widths(&self, part: impl Fn(&Side) -> f32) -> [f32; 4] {
        self.0.map(|side| side.map_or(0.0, |side| part(&side)))
    }

    /// The area of the background: BackgroundBleedAvoidance keeps its colour from the round edge of a border that covers it.
    pub fn around(&self, area: Rounded) -> Rounded {
        let covers = |side: &Option<Side>| side.is_some_and(|side| side.color[3] == 255);
        if area.is_square() || !self.0.iter().all(covers) {
            return area;
        }
        area.inside(self.widths(|side| match side.line {
            Line::Double => side.width / 6.0,
            _ => side.width / 2.0,
        }))
    }

    pub fn shapes(&self, area: Rounded, gaps: &mut BTreeSet<&'static str>) -> Drawn {
        let sides = &self.0;
        let is_seen = |side: &Option<Side>| side.is_some_and(|side| side.color[3] > 0);
        let Some(first) = sides.iter().flatten().find(|side| side.color[3] > 0) else {
            return Drawn::default();
        };
        let whole = self.widths(|side| side.width);
        let inner = area.inside(whole);
        let is_double = |side: &Side| side.line == Line::Double && side.width >= 3.0;
        let is_one = |side: &Side| side.color == first.color && is_double(side) == is_double(first);
        if sides.iter().flatten().all(is_one) {
            let rings = match is_double(first) {
                false => vec![ring(area, inner)],
                true => {
                    // BorderEdge::GetDoubleBorderStripeWidth.
                    let third = self.widths(|side| (side.width / 3.0).round());
                    let far = self.widths(|side| (side.width * 2.0 / 3.0).round());
                    vec![
                        ring(area, area.inside(third)),
                        ring(area.inside(far), inner),
                    ]
                }
            };
            let shapes = rings.into_iter().map(|ring| (ring, first.color)).collect();
            return Drawn { clip: None, shapes };
        }
        if sides.iter().flatten().any(is_double) {
            gaps.insert("`double` beside another border");
        }
        /// BoxBorderPainter's kSidePriority: those that do not touch come first, so that the others are painted over their ends.
        const ORDER: [usize; 4] = [0, 2, 1, 3];
        let covers = |side: Option<Side>| side.is_some_and(|side| side.color[3] == 255);
        let mut left = sides.map(covers);
        let mut shapes = Vec::new();
        for at in ORDER.into_iter().filter(|at| is_seen(&sides[*at])) {
            left[at] = false;
            let own = sides[at].expect("it is seen");
            // ComputeMiter.
            let mitre = |other: usize| {
                sides[other].is_some_and(|other| other.color != own.color) && !left[other]
            };
            let shape = match area.is_square() {
                true => slice(
                    area.rect,
                    inner.rect,
                    at,
                    [mitre((at + 3) % 4), mitre((at + 1) % 4)],
                ),
                false => wedge(area.rect, inner.rect, at),
            };
            shapes.push((shape, own.color));
        }
        let clip = (!area.is_square()).then(|| ring(area, inner));
        Drawn { clip, shapes }
    }
}
