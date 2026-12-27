//! css-masking-1 §3.5 The clipPath element: what it leaves, as ClipPathClipper::PathBasedClip has it.

use crate::figure::Figure;
use crate::place::{Around, inside, own_map};
use crate::stroke::rule;
use crate::tree::Tree;
use crate::view::{matrix, onto};
use raster::path::{Path, Rect, Rule};
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_css::value::Item;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::stacking::is_visible;
use std::sync::Arc;

/// The element of SVG that a property names.
pub fn named(tree: &Tree<'_>, r: Ref<Node>, style: &Style, name: &str) -> Option<Ref<Node>> {
    let value = style.named(name);
    match value.items() {
        [Item::Url(at), ..] => tree.named(r, &value.values().texts[*at as usize].to_string()),
        _ => None,
    }
}

/// The shapes in an element that clips, as one, and those of the elements that clip it in turn: what is in all of them is left. None where
/// nothing is, and all for an element that is no `clipPath`. `bounds` and `port` are those of what is clipped, whose coordinates the shapes are in.
///
/// Residual. Not covered: a text in one. The next diff builds: its letters as a path. Absence shows as: a picture cut by a word that is whole,
/// with the gap told.
pub fn of(
    tree: &Tree<'_>,
    of: Ref<Node>,
    (bounds, port): (Option<Rect>, [f32; 2]),
    gap: &mut dyn FnMut(&'static str),
) -> Option<Vec<(Path, Rule)>> {
    let (mut all, mut seen, mut next) = (Vec::new(), Vec::new(), Some(of));
    while let Some(of) = next.filter(|of| !seen.contains(of)) {
        if tree.tag(of).as_deref() != Some("clipPath") {
            break;
        }
        seen.push(of);
        let style = tree.style(of);
        all.push(shapes(tree, (of, &style), (bounds, port), gap)?);
        next = named(tree, of, &style, "clip-path");
    }
    Some(all)
}

fn shapes(
    tree: &Tree<'_>,
    (of, own): (Ref<Node>, &Style),
    (bounds, mut port): (Option<Rect>, [f32; 2]),
    gap: &mut dyn FnMut(&'static str),
) -> Option<(Path, Rule)> {
    let mut map = own_map(tree, of, own, port).unwrap_or(Flat::IDENTITY);
    if tree.attribute(of, "clipPathUnits").as_deref() == Some("objectBoundingBox") {
        port = [1.0; 2];
        map = onto(bounds?).after(&map);
    }
    let (mut whole, mut own_rule, mut count) = (Path::new(), Rule::NonZero, 0);
    for child in tree.children(of) {
        if !tree.is_seen(child, false) {
            continue;
        }
        let style = tree.style(child);
        if style.hides() {
            continue;
        }
        let Some((figure, map, style)) = figure(tree, child, style, port, gap) else {
            continue;
        };
        if !is_visible(&style) {
            continue;
        }
        whole.add(&figure.path().mapped(&matrix(&map)));
        (own_rule, count) = (rule(&style, "clip-rule"), count + 1);
    }
    if count > 1 {
        own_rule = Rule::NonZero;
    }
    (count > 0).then(|| (whole.mapped(&matrix(&map)), own_rule))
}

/// The shape of a child, or the one that a `use` stands for, with the map to it.
fn figure(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: Arc<Style>,
    port: [f32; 2],
    gap: &mut dyn FnMut(&'static str),
) -> Option<(Figure, Flat, Arc<Style>)> {
    let (mut r, mut style) = (r, style);
    let mut map = own_map(tree, r, &style, port).unwrap_or(Flat::IDENTITY);
    if tree.tag(r).as_deref() == Some("use") {
        let around = Around { used: None, port };
        let inside = inside(tree, (r, "use"), &style, around).ok()??;
        // Only what is a shape itself counts there.
        r = inside.first.filter(|_| !inside.has_others)?;
        style = inside.around.style(tree, r);
        if style.hides() {
            return None;
        }
        map = map.after(&Flat::shift(inside.shift));
        map = map.after(&own_map(tree, r, &style, port).unwrap_or(Flat::IDENTITY));
    }
    if tree.tag(r).as_deref() == Some("text") {
        gap("text in a `clipPath`");
    }
    Some((Figure::of(tree, r, &style, port)?, map, style))
}
