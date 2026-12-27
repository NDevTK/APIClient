//! SVG 2 §14 Paint Servers: gradients and patterns, as LayoutSVGResourceGradient and LayoutSVGResourcePattern have them.
//!
//! Residual. Not covered: a radial gradient whose focus is not its centre. The next diff builds: raster's gradient between two circles.
//! Absence shows as: `a gradient with a focus` among the gaps, and one that is even around its centre.

use crate::style::color;
use crate::svg::{Aside, Canvas};
use raster::gradient::{Gradient, Line, Spread};
use raster::list::Paint;
use raster::matrix::Matrix;
use raster::path::{Point, Rect};
use raster::pattern::Pattern;
use renderer_css::transform::{self, Flat};
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::drawing;
use renderer_svg::length::{diagonal, measured};
use renderer_svg::place::Used;
use renderer_svg::tree::Tree;
use renderer_svg::view::{fitted_as, matrix, onto};
use std::sync::Arc;

pub enum Served {
    Paint(Paint),
    /// The shape is painted with nothing.
    Nothing,
    /// The address names no paint server.
    Unknown,
}

/// §14.2 and §14.3: what a gradient or a pattern does not say itself, the one says that its `href` names.
fn chain(tree: &Tree<'_>, of: Ref<Node>, kind: &str) -> Vec<Ref<Node>> {
    let mut all = vec![of];
    while let Some(address) = tree.attribute(all[all.len() - 1], "href")
        && let Some(next) = tree.named(of, &address)
        && !all.contains(&next)
        && tree.tag(next).is_some_and(|tag| tag.ends_with(kind))
    {
        all.push(next);
    }
    all
}

/// The area that an element says for what has these bounds, by its size or in its coordinates, in which percentages are of `port`: its corner and
/// its size. `others`: what it is where the element says nothing, in shares.
pub fn area(
    say: &dyn Fn(&str) -> Option<String>,
    (is_by_size, bounds): (bool, Rect),
    port: [f32; 2],
    others: [f32; 4],
) -> [[f32; 2]; 2] {
    let size = [bounds.right - bounds.left, bounds.bottom - bounds.top];
    let (corner, whole) = match is_by_size {
        true => ([bounds.left, bounds.top], [1.0; 2]),
        false => ([0.0; 2], port),
    };
    let side = |name: &str, axis: usize, other: f32| {
        let said = say(name).and_then(|text| measured(&text, whole[axis]));
        let said = said.unwrap_or(other * whole[axis]);
        if is_by_size { said * size[axis] } else { said }
    };
    let [x, y, width, height] = others;
    [
        [corner[0] + side("x", 0, x), corner[1] + side("y", 1, y)],
        [side("width", 0, width), side("height", 1, height)],
    ]
}

/// What a paint server paints a shape with that has these bounds. `within`: what the shape is a part of, of which none is painted again.
pub fn paint(
    tree: &Tree<'_>,
    of: Ref<Node>,
    bounds: Rect,
    port: [f32; 2],
    (alpha, within): (f32, &Option<Arc<Used>>),
    canvas: &mut dyn Canvas,
) -> Served {
    match tree.tag(of).as_deref() {
        Some("pattern") => {
            let new = pattern(tree, of, bounds, (port, within), canvas);
            new.map_or(Served::Unknown, |new| {
                let alpha = rounded(alpha);
                Served::Paint(Paint::Pattern(Box::new(Pattern { alpha, ..new })))
            })
        }
        _ => gradient(tree, of, bounds, port, alpha, canvas),
    }
}

/// A share in whole parts of 255, as Blink has it.
pub fn rounded(alpha: f32) -> f32 {
    (alpha * 255.0 + 0.5).floor() / 255.0
}

/// §14.3: LayoutSVGResourcePattern::BuildPatternData. None where it paints nothing.
fn pattern(
    tree: &Tree<'_>,
    of: Ref<Node>,
    bounds: Rect,
    (port, within): ([f32; 2], &Option<Arc<Used>>),
    canvas: &mut dyn Canvas,
) -> Option<Pattern> {
    let mut all = std::iter::successors(within.as_ref(), |used| used.outer.as_ref());
    if all.any(|used| used.of == of) {
        return None;
    }
    let all = chain(tree, of, "pattern");
    let say = |name: &str| all.iter().find_map(|r| tree.attribute(*r, name));
    let shows = all
        .iter()
        .find(|r| tree.children(**r).any(|r| tree.tag(r).is_some()))?;
    let is_own = say("patternUnits").as_deref() != Some("userSpaceOnUse");
    if is_own && bounds.is_empty() {
        return None;
    }
    let [corner, size] = area(&say, (is_own, bounds), port, [0.0; 4]);
    if !size.iter().all(|side| *side > 0.0) {
        return None;
    }
    let (store, mem) = (tree.laid.store, tree.laid.mem);
    let view = all.iter().find_map(|r| drawing::view_box(store, mem, *r));
    let map = match view {
        Some([_, _, width, height]) if width == 0.0 || height == 0.0 => return None,
        Some(view) => fitted_as(say("preserveAspectRatio"), view, size.map(f64::from)),
        None if say("patternContentUnits").as_deref() == Some("objectBoundingBox") => {
            let sides = [bounds.right - bounds.left, bounds.bottom - bounds.top];
            onto(Rect::new(0.0, 0.0, sides[0], sides[1]))
        }
        None => Flat::IDENTITY,
    };
    let own = all
        .iter()
        .find(|r| tree.attribute(**r, "patternTransform").is_some());
    let own = own.and_then(|r| transform::of(&tree.style(*r), [0.0; 2]));
    let own = matrix(&own.map_or(Flat::IDENTITY, |map| map.flat()));
    own.inverse()?;
    let within = Some(Arc::new(Used {
        of,
        outer: within.clone(),
    }));
    let swatch = canvas.swatch(Aside {
        of: *shows,
        within,
        map,
        port,
        size,
    });
    Some(Pattern {
        swatch,
        size,
        matrix: own.after(&Matrix::shift(corner[0], corner[1])),
        alpha: 1.0,
    })
}

/// What a gradient paints a shape with that has these bounds.
fn gradient(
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
        _ => return Served::Unknown,
    };
    let all = chain(tree, of, "Gradient");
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
    let alpha = rounded(alpha);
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
