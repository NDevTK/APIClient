//! HTML §15.5 Widgets and css-ui-4 §7.1 `appearance: auto`: what Chrome 159 draws for them itself, NativeThemeBase.
//!
//! Residual. Not covered: other looks under the pointer, `accent-color`, a range, a progress, a meter, a colour, and a dark scheme. The
//! next diff builds: the look by the pointer's state, and each of the others as a kind of its own. Absence shows as: a range that is not
//! there, and a button that looks the same while it is pressed.

use crate::corners::Rounded;
use crate::style::{Color, color};
use raster::list::Shape;
use raster::path::{Path, Point, Rect, Rule};
use renderer_css::style::Style;
use renderer_layout::fields::{Drawn, Look};
use renderer_layout::stacking::is;

const WHITE: Color = [255; 4];
const ACCENT: Color = [0, 0x75, 0xff, 255];
const EDGE: Color = [0x76, 0x76, 0x76, 255];
const FACE: Color = [0xef, 0xef, 0xef, 255];
/// What is over the page's own colour where the control is disabled.
const FAINT: u8 = 0x4d;

pub fn polygon(points: &[[f32; 2]]) -> Shape {
    let mut path = Path::new();
    let mut points = points.iter().map(|[x, y]| Point::new(*x, *y));
    path.move_to(points.next().expect("it has corners"));
    points.for_each(|point| path.line_to(point));
    path.close();
    Shape::Path(path, Rule::NonZero)
}

/// Two lines of one width that meet at a right angle, down to the middle point and up again, each at 45 degrees.
fn hook(from: [f32; 2], [x, y]: [f32; 2], to: [f32; 2], width: f32) -> Shape {
    let half = width / 8.0f32.sqrt();
    polygon(&[
        [from[0] - half, from[1] + half],
        [x, y + half * 2.0],
        [to[0] + half, to[1] + half],
        [to[0] - half, to[1] - half],
        [x, y - half * 2.0],
        [from[0] + half, from[1] - half],
    ])
}

fn ring(of: Rounded, width: f32) -> Shape {
    let mut path = Path::new();
    of.add_to(&mut path);
    of.inside([width; 4]).add_to(&mut path);
    Shape::Path(path, Rule::EvenOdd)
}

/// Whether the page left the background and the borders as the browser's sheet has them, without which the control is a box of its style.
fn is_own(kind: Drawn, style: &Style) -> bool {
    let (ground, kinds) = match kind {
        Drawn::Button => (FACE, ["outset"; 2]),
        Drawn::Field => (WHITE, ["inset", "solid"]),
        Drawn::Select => (FACE, ["solid"; 2]),
        Drawn::Checkbox | Drawn::Radio => return true,
    };
    let sides = ["top", "right", "bottom", "left"];
    let is_side = |side: &str| {
        let name = |what: &str| format!("border-{side}-{what}");
        let own = style.named(&name("style"));
        color(style, &name("color")).is_some_and(|of| of == EDGE || of == [0, 0, 0, 255])
            && kinds.iter().any(|kind| is(own, kind))
    };
    let corner = style.named("border-top-left-radius").number();
    color(style, "background-color") == Some(ground)
        && sides.iter().all(|side| is_side(side))
        && corner.is_none_or(|(radius, _)| radius == 0.0)
}

/// GetBorderRadiusForPart: how round the corners of a control are that Chrome draws itself, which its focus ring has as well.
pub fn radius(look: Look, style: &Style, area: Rect) -> Option<f32> {
    let is_drawn = is_own(look.kind, style);
    match look.kind {
        Drawn::Radio => Some((area.right - area.left).min(area.bottom - area.top) / 2.0),
        Drawn::Checkbox => Some(2.0),
        Drawn::Button | Drawn::Field => is_drawn.then_some(2.0),
        Drawn::Select => None,
    }
}

/// What is drawn for the control in its box, and whether that stands for the background and the borders of its style.
pub fn shapes(look: Look, style: &Style, area: Rect) -> (bool, Vec<(Shape, Color)>) {
    let mut shapes = Vec::new();
    let own = is_own(look.kind, style);
    let faint = |mut color: Color| {
        if look.is_disabled {
            color[3] = FAINT;
        }
        color
    };
    let [width, height] = [area.right - area.left, area.bottom - area.top];
    let at = |x: f32, y: f32| [area.left + width * x, area.top + height * y];
    let is_marked = look.is_on || look.is_mixed;
    let filled = if look.is_disabled { EDGE } else { ACCENT };
    match look.kind {
        Drawn::Button | Drawn::Field | Drawn::Select if !own => {}
        Drawn::Button => {
            let whole = Rounded::alike(area, 2.0);
            shapes.push((whole.shape(), faint(FACE)));
            shapes.push((ring(whole, 1.0), faint(EDGE)));
        }
        Drawn::Field | Drawn::Select => {
            shapes.push((Shape::Rect(area), faint(WHITE)));
            // The four corners are left out.
            for side in [
                Rect::new(area.left + 1.0, area.top, area.right - 1.0, area.top + 1.0),
                Rect::new(
                    area.right - 1.0,
                    area.top + 1.0,
                    area.right,
                    area.bottom - 1.0,
                ),
                Rect::new(
                    area.left + 1.0,
                    area.bottom - 1.0,
                    area.right - 1.0,
                    area.bottom,
                ),
                Rect::new(
                    area.left,
                    area.top + 1.0,
                    area.left + 1.0,
                    area.bottom - 1.0,
                ),
            ] {
                shapes.push((Shape::Rect(side), faint(EDGE)));
            }
        }
        Drawn::Checkbox => {
            let whole = Rounded::alike(area, 2.0);
            if !is_marked {
                shapes.push((whole.shape(), faint(WHITE)));
                shapes.push((ring(whole, 1.0), faint(EDGE)));
            } else {
                shapes.push((whole.shape(), faint(filled)));
            }
            if look.is_mixed {
                let [left, top] = at(0.2, 5.5 / 13.0);
                let [right, bottom] = at(0.8, 7.5 / 13.0);
                let dash = Rounded::alike(Rect::new(left, top, right, bottom), 1.0);
                shapes.push((dash.shape(), WHITE));
            } else if look.is_on {
                let mark = hook(at(0.2, 0.5), at(0.4, 0.7), at(0.8, 0.2), height * 0.16);
                shapes.push((mark, WHITE));
            }
        }
        Drawn::Radio => {
            let whole = Rounded::alike(area, width.min(height) / 2.0);
            shapes.push((whole.shape(), faint(WHITE)));
            let edge = if is_marked { filled } else { EDGE };
            shapes.push((ring(whole, 1.0), faint(edge)));
            if is_marked {
                let [left, top] = at(0.2, 0.2);
                let [right, bottom] = at(0.8, 0.8);
                let radius = (right - left).min(bottom - top) / 2.0;
                let dot = Rounded::alike(Rect::new(left, top, right, bottom), radius);
                shapes.push((dot.shape(), faint(filled)));
            }
        }
    }
    if look.kind == Drawn::Select {
        let edge = match own {
            true => 1.0,
            false => style
                .named("border-right-width")
                .number()
                .map_or(0.0, |(width, _)| width as f32),
        };
        let [x, y] = [area.right - edge - 8.0, (area.top + height / 2.0).floor()];
        let arrow = hook([x - 4.0, y - 2.0], [x, y + 2.0], [x + 4.0, y - 2.0], 2.0);
        let ink = color(style, "color").unwrap_or([0, 0, 0, 255]);
        shapes.push((arrow, ink));
    }
    (own, shapes)
}
