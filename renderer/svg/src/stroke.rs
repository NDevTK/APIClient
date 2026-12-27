//! SVG 2 §13.7 Stroke properties: the line along a figure.

use crate::length::{diagonal, length};
use crate::tree::Tree;
use raster::path::{Path, Rule};
use raster::stroke::{Cap, Join, Pen};
use renderer_css::keywords::kw;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use renderer_dom::Node;
use renderer_heap::Ref;

pub fn rule(style: &Style, name: &str) -> Rule {
    match style.has(name, "evenodd") {
        true => Rule::EvenOdd,
        false => Rule::NonZero,
    }
}

/// §13.7.6 Dashing strokes: the lengths, and from where on they go. None for a line without dashes.
pub fn dashes(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Style,
    (path, port): (&Path, [f32; 2]),
) -> Option<(Vec<f32>, f32)> {
    let whole = diagonal(port);
    let value = style.named("stroke-dasharray");
    if value.is(kw::NONE) {
        return None;
    }
    let all = value.items().split(|item| *item == Item::Comma);
    let all = all.map(|item| Computed::length_of(value.values(), item, f64::from(whole)));
    // §9.6.1 The pathLength attribute.
    let said = tree.attribute(r, "pathLength");
    let said = said.and_then(|text| text.trim_ascii().parse::<f32>().ok());
    let by = said.filter(|said| *said >= 0.0).map_or(1.0, |said| {
        let length = path.length(1.0);
        match length > 0.0 {
            true => (length / said).min(f32::MAX),
            false => 0.0,
        }
    });
    let mut all: Vec<f32> = all.map(|v| v as f32 * by).collect();
    if all.len() % 2 == 1 {
        all.extend_from_within(..);
    }
    let shift = length(style, "stroke-dashoffset", whole).unwrap_or(0.0) * by;
    Some((all, shift))
}

/// §13.7 Stroke properties.
pub fn pen(style: &Style, port: [f32; 2]) -> Option<Pen> {
    let width = length(style, "stroke-width", diagonal(port)).unwrap_or(1.0);
    let limit = style.named("stroke-miterlimit").number();
    let pen = Pen {
        width,
        cap: match () {
            () if style.has("stroke-linecap", "round") => Cap::Round,
            () if style.has("stroke-linecap", "square") => Cap::Square,
            () => Cap::Butt,
        },
        join: match () {
            () if style.has("stroke-linejoin", "round") => Join::Round,
            () if style.has("stroke-linejoin", "bevel") => Join::Bevel,
            () => Join::Miter,
        },
        limit: limit.map_or(4.0, |(limit, _)| limit as f32),
    };
    (width > 0.0).then_some(pen)
}
