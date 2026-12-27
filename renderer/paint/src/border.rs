//! css-backgrounds-3 §3 Borders: the four sides of a box, whose widths are whole pixels.
//!
//! Residual. Not covered: round corners where the sides are not all alike, which are drawn square, and those whose inner ones do not fit
//! beside each other, which BoxBorderPainter draws by its slow path too. The next diff builds: each side cut by the two contours as by
//! clips. Absence shows as: `round corners of different borders` among the gaps.
//!
//! Residual. Not covered: a ring of one width whose corners are quarters of circles, which GraphicsContext::FillDRRect strokes and does not
//! fill. The next diff builds: the stroker of `raster`, SkPathStroker. Absence shows as: a few pixels at such corners that are off Chrome's
//! by up to ten of 255.

use crate::corners::Rounded;
use crate::style::{Color, Line, color, line};
use raster::list::Shape;
use raster::path::{Path, Point, Rect, Rule};
use renderer_css::style::Style;
use std::collections::BTreeSet;

const SIDES: [[&str; 3]; 4] = [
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

/// A side that is seen.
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
    let is_seen = line != Line::None && width > 0.0 && color[3] > 0;
    is_seen.then_some(Side { width, line, color })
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

/// What a side covers: a trapezoid that meets those beside it where the corners of the two rectangles are.
fn slice(outer: Rect, inner: Rect, side: usize) -> Shape {
    let corners = |r: Rect| {
        [
            Point::new(r.left, r.top),
            Point::new(r.right, r.top),
            Point::new(r.right, r.bottom),
            Point::new(r.left, r.bottom),
        ]
    };
    let (out, own) = (corners(outer), corners(inner));
    let next = (side + 1) % 4;
    let mut path = Path::new();
    path.move_to(out[side]);
    for at in [out[next], own[next], own[side]] {
        path.line_to(at);
    }
    path.close();
    Shape::Path(path, Rule::NonZero)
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
        from: usize,
        is_down: bool,
        width: f32,
        gaps: &mut BTreeSet<&'static str>,
    ) -> Borders {
        let own = side(style, SIDES[from]).map(|side| Side { width, ..side });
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

    pub fn shapes(&self, area: Rounded, gaps: &mut BTreeSet<&'static str>) -> Vec<(Shape, Color)> {
        let sides = &self.0;
        let Some(first) = sides.iter().flatten().next().copied() else {
            return Vec::new();
        };
        let whole = self.widths(|side| side.width);
        let inner = area.inside(whole);
        let is_double = |side: &Side| side.line == Line::Double && side.width >= 3.0;
        let is_one =
            |side: &Side| side.color == first.color && is_double(side) == is_double(&first);
        if sides.iter().flatten().all(is_one) {
            let rings = match is_double(&first) {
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
            return rings.into_iter().map(|ring| (ring, first.color)).collect();
        }
        if sides.iter().flatten().any(is_double) {
            gaps.insert("`double` beside another border");
        }
        if !area.is_square() {
            gaps.insert("round corners of different borders");
        }
        let sides = sides.iter().enumerate();
        let sides =
            sides.filter_map(|(at, side)| Some((slice(area.rect, inner.rect, at), (*side)?.color)));
        sides.collect()
    }
}
