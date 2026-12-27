//! SVG 2 §14 Paint Servers: gradients, as LayoutSVGResourceGradient has them.
//!
//! Residual. Not covered: patterns, and a radial gradient whose focus is not its centre. The next diff builds: a picture that is repeated
//! from a list of its own, and raster's gradient between two circles. Absence shows as: `a pattern` or `a gradient with a focus` among the
//! gaps, and a shape that has the colour behind the address or none.

use crate::style::color;
use crate::svg::{Canvas, Tree, diagonal, measured};
use raster::gradient::{Gradient, Line, Spread};
use raster::list::Paint;
use raster::matrix::Matrix;
use raster::path::{Point, Rect};
use renderer_css::transform::{self, Flat};
use renderer_dom::Node;
use renderer_heap::Ref;

pub enum Served {
    Paint(Paint),
    /// The shape is painted with nothing.
    Nothing,
    /// The address names no paint server.
    Unknown,
}

/// The map from the unit square onto a rectangle.
pub fn onto(of: Rect) -> Flat {
    let [left, top, right, bottom] = [of.left, of.top, of.right, of.bottom].map(f64::from);
    Flat([
        [right - left, 0.0, 0.0],
        [0.0, bottom - top, 0.0],
        [left, top, 1.0],
    ])
}

pub fn matrix(of: &Flat) -> Matrix {
    let [x, y, shift] = of.0.map(|column| column.map(|side| side as f32));
    Matrix {
        a: x[0],
        b: x[1],
        c: y[0],
        d: y[1],
        e: shift[0],
        f: shift[1],
    }
}

/// §14.2: what a gradient does not say itself, the one says that its `href` names.
fn chain(tree: &Tree<'_>, of: Ref<Node>) -> Vec<Ref<Node>> {
    let mut all = vec![of];
    while let Some(address) = tree.attribute(all[all.len() - 1], "href")
        && let Some(next) = tree.named(of, &address)
        && !all.contains(&next)
        && tree.tag(next).is_some_and(|tag| tag.ends_with("Gradient"))
    {
        all.push(next);
    }
    all
}

/// What a gradient paints a shape with that has these bounds.
pub fn gradient(
    tree: &Tree<'_>,
    of: Ref<Node>,
    bounds: Rect,
    port: [f32; 2],
    alpha: f32,
    canvas: &mut dyn Canvas,
) -> Served {
    let is_radial = match tree.tag(of).as_deref() {
        Some("linearGradient") => false,
        Some("radialGradient") => true,
        Some("pattern") => {
            canvas.gap("a pattern");
            return Served::Unknown;
        }
        _ => return Served::Unknown,
    };
    let all = chain(tree, of);
    let say = |name: &str| all.iter().find_map(|r| tree.attribute(*r, name));
    let is_own = say("gradientUnits").as_deref() != Some("userSpaceOnUse");
    if is_own && bounds.is_empty() {
        return Served::Unknown;
    }
    let whole = if is_own { [1.0; 2] } else { port };
    let at = |name: &str, whole: f32, other: f32| {
        let text = say(name);
        text.and_then(|text| measured(&text, whole))
            .unwrap_or(other * whole)
    };
    let mut stops: Vec<(f32, [f32; 4])> = Vec::new();
    let has_stops = |r: &&Ref<Node>| {
        tree.children(**r)
            .any(|r| tree.tag(r).as_deref() == Some("stop"))
    };
    let from = all.iter().find(has_stops);
    for stop in from.into_iter().flat_map(|r| tree.children(*r)) {
        if tree.tag(stop).as_deref() != Some("stop") {
            continue;
        }
        let style = tree.style(stop);
        let place = tree.attribute(stop, "offset");
        let place = place.and_then(|text| measured(&text, 1.0)).unwrap_or(0.0);
        // §14.2.4: none is before the one before it.
        let place = stops
            .last()
            .map_or(0.0, |(last, _)| *last)
            .max(place.clamp(0.0, 1.0));
        let Some([r, g, b, a]) = color(&style, "stop-color") else {
            canvas.gap("the colour of `stop-color`");
            return Served::Unknown;
        };
        let share = style.named("stop-opacity").number();
        let share = share.map_or(1.0, |(share, _)| share as f32);
        let [r, g, b, a] = [r, g, b, a].map(|part| f32::from(part) / 255.0);
        stops.push((place, [r, g, b, a * share]));
    }
    let alpha = (alpha * 255.0 + 0.5).floor() / 255.0;
    match stops[..] {
        // §14.2.4: no stop is `none`, and one is its colour.
        [] => return Served::Nothing,
        [(_, [r, g, b, a])] => {
            let color = [r, g, b, a * alpha].map(|part| (part * 255.0 + 0.5) as u8);
            return Served::Paint(Paint::Color(color));
        }
        _ => {}
    }
    let line = if is_radial {
        let center = [at("cx", whole[0], 0.5), at("cy", whole[1], 0.5)];
        let radius = at("r", diagonal(whole), 0.5);
        let has = |name: &str| say(name).is_some();
        let focus = [
            if has("fx") {
                at("fx", whole[0], 0.5)
            } else {
                center[0]
            },
            if has("fy") {
                at("fy", whole[1], 0.5)
            } else {
                center[1]
            },
        ];
        if focus != center || at("fr", diagonal(whole), 0.0) > 0.0 {
            canvas.gap("a gradient with a focus");
        }
        Line::Radial(Point::new(center[0], center[1]), radius)
    } else {
        let from = Point::new(at("x1", whole[0], 0.0), at("y1", whole[1], 0.0));
        let to = Point::new(at("x2", whole[0], 1.0), at("y2", whole[1], 0.0));
        Line::Linear(from, to)
    };
    let own = all
        .iter()
        .find(|r| tree.attribute(**r, "gradientTransform").is_some());
    let own = own.and_then(|r| transform::of(&tree.style(*r), [0.0; 2]));
    let own = own.map_or(Flat::IDENTITY, |map| map.flat());
    let map = match is_own {
        true => onto(bounds).after(&own),
        false => own,
    };
    let gradient = Gradient {
        line,
        stops,
        spread: match say("spreadMethod").as_deref() {
            Some("reflect") => Spread::Mirror,
            Some("repeat") => Spread::Repeat,
            _ => Spread::Clamp,
        },
        premultiplied: false,
        matrix: matrix(&map),
    };
    Served::Paint(Paint::Gradient(Box::new(gradient), alpha))
}
