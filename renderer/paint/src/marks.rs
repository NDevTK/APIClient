//! css-counter-styles-3 §6.2 and §6.3: the marks of a list that are drawn and no text, as Chrome 159 draws them (Blink's
//! TextFragmentPainter::PaintSymbol).

use crate::paint::pixels;
use raster::list::Shape;
use raster::path::{self, Path, Rule};
use raster::stroke::{Cap, Join, Pen};
use renderer_css::counter_style::Mark;
use renderer_layout::fragment::Point;
use renderer_layout::unit::LayoutUnit;

fn polygon(points: &[[f32; 2]]) -> Shape {
    let mut path = Path::new();
    let mut points = points.iter().map(|[x, y]| path::Point::new(*x, *y));
    path.move_to(points.next().expect("it has corners"));
    points.for_each(|point| path.line_to(point));
    path.close();
    Shape::Path(path, Rule::NonZero)
}

/// The mark whose box has this corner and size, for a text that goes to the left or the right.
pub fn shape(mark: Mark, at: Point, size: Point, is_rtl: bool) -> Shape {
    let whole = pixels(at, size);
    let round = || {
        let mut path = Path::new();
        path.add_oval(whole);
        path
    };
    let [left, top, side] = [at[0], at[1], size[0]].map(LayoutUnit::float);
    let pointed =
        |points: [[f32; 2]; 3]| polygon(&points.map(|[x, y]| [left + x * side, top + y * side]));
    match mark {
        Mark::Disc => Shape::Path(round(), Rule::NonZero),
        Mark::Circle => Shape::Line(
            round(),
            Pen {
                width: 1.0,
                cap: Cap::Butt,
                join: Join::Miter,
                limit: 4.0,
            },
        ),
        Mark::Square => Shape::Rect(whole),
        Mark::Open => pointed([[0.0, 0.07], [0.5, 0.93], [1.0, 0.07]]),
        Mark::Closed if is_rtl => pointed([[1.0, 0.0], [0.14, 0.5], [1.0, 1.0]]),
        Mark::Closed => pointed([[0.0, 0.0], [0.86, 0.5], [0.0, 1.0]]),
    }
}
