//! SVG 2 §8: viewports, and what stands in them.

use crate::length::length;
use crate::tree::Tree;
use raster::matrix::Matrix;
use raster::path::Rect;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::drawing;

/// See `drawing::view_box`.
pub fn view_box(tree: &Tree<'_>, element: Ref<Node>) -> Option<[f64; 4]> {
    drawing::view_box(tree.laid.store, tree.laid.mem, element)
}

/// §8.8 The preserveAspectRatio attribute: which share of the space that is left over is before the picture along each axis, and whether it fills
/// all and is cut. None for `none`.
pub fn aligned(text: &str) -> Option<([f32; 2], bool)> {
    let mut words = text.split_ascii_whitespace();
    let align = words.next().unwrap_or("xMidYMid");
    if align == "none" {
        return None;
    }
    let share = |min: &str, max: &str| match () {
        () if align.contains(min) => 0.0,
        () if align.contains(max) => 1.0,
        () => 0.5,
    };
    let shares = [share("xMin", "xMax"), share("YMin", "YMax")];
    Some((shares, words.next() == Some("slice")))
}

/// The map from a view box to its viewport: SVGPreserveAspectRatio::ComputeTransform.
pub fn fitted(tree: &Tree<'_>, element: Ref<Node>, view: [f64; 4], port: [f64; 2]) -> Flat {
    fitted_as(tree.attribute(element, "preserveAspectRatio"), view, port)
}

/// The same by the text of the attribute.
pub fn fitted_as(text: Option<String>, view: [f64; 4], port: [f64; 2]) -> Flat {
    let [x, y, width, height] = view;
    let scales = [port[0] / width, port[1] / height];
    let Some((shares, is_slice)) = aligned(&text.unwrap_or_default()) else {
        return scaled(scales).after(&Flat::shift([-x, -y]));
    };
    let [across, down] = shares.map(f64::from);
    let is_by_height = (width / height < port[0] / port[1]) != is_slice;
    let scale = scales[usize::from(is_by_height)];
    let free = match is_by_height {
        true => [(width - port[0] * height / port[1]) * across, 0.0],
        false => [0.0, (height - port[1] * width / port[0]) * down],
    };
    scaled([scale; 2]).after(&Flat::shift([-x - free[0], -y - free[1]]))
}

fn scaled([x, y]: [f64; 2]) -> Flat {
    Flat([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, 1.0]])
}

/// SVGLayoutSupport::IsOverflowHidden: whether what is beside its viewport is seen, for any but the outermost `svg`.
pub fn is_open(style: &Style) -> bool {
    ["visible", "auto"]
        .iter()
        .any(|word| style.has("overflow-x", word))
}

/// The size that `width` and `height` say, all of the viewport where they are `auto`.
pub fn sized(style: &Style, port: [f32; 2]) -> [f32; 2] {
    let of = |name: &str, whole: f32| length(style, name, whole).unwrap_or(whole);
    [of("width", port[0]), of("height", port[1])]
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

pub fn flat(of: &Matrix) -> Flat {
    let [a, b, c, d, e, f] = [of.a, of.b, of.c, of.d, of.e, of.f].map(f64::from);
    Flat([[a, b, 0.0], [c, d, 0.0], [e, f, 1.0]])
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
