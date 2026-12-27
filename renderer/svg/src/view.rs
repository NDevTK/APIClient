//! SVG 2 §8: viewports, and what stands in them.

use crate::length::length;
use crate::tree::Tree;
use raster::matrix::Matrix;
use raster::path::Rect;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_dom::Node;
use renderer_heap::Ref;

/// §8.6 The viewBox attribute, a list of four numbers whose size is not negative.
pub fn view_box(tree: &Tree<'_>, element: Ref<Node>) -> Option<[f64; 4]> {
    let text = tree.attribute(element, "viewBox")?;
    let parts = text.split(|c: char| c == ',' || c.is_ascii_whitespace());
    let parts = parts.filter(|part| !part.is_empty());
    let all: Vec<f64> = parts.map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let of: [f64; 4] = all.try_into().ok()?;
    (of[2] >= 0.0 && of[3] >= 0.0).then_some(of)
}

/// §8.8 The preserveAspectRatio attribute: SVGPreserveAspectRatio::ComputeTransform.
pub fn fitted(tree: &Tree<'_>, element: Ref<Node>, view: [f64; 4], port: [f64; 2]) -> Flat {
    let [x, y, width, height] = view;
    let text = tree.attribute(element, "preserveAspectRatio");
    let text = text.unwrap_or_default();
    let mut words = text.split_ascii_whitespace();
    let align = words.next().unwrap_or("xMidYMid");
    let scales = [port[0] / width, port[1] / height];
    if align == "none" {
        return scaled(scales).after(&Flat::shift([-x, -y]));
    }
    let is_slice = words.next() == Some("slice");
    let is_by_height = (width / height < port[0] / port[1]) != is_slice;
    let scale = scales[usize::from(is_by_height)];
    // How much of the free space is before the picture.
    let share = |min: &str, max: &str| match () {
        () if align.contains(min) => 0.0,
        () if align.contains(max) => 1.0,
        () => 0.5,
    };
    let free = match is_by_height {
        true => [
            (width - port[0] * height / port[1]) * share("xMin", "xMax"),
            0.0,
        ],
        false => [
            0.0,
            (height - port[1] * width / port[0]) * share("YMin", "YMax"),
        ],
    };
    scaled([scale; 2]).after(&Flat::shift([-x - free[0], -y - free[1]]))
}

fn scaled([x, y]: [f64; 2]) -> Flat {
    Flat([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, 1.0]])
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
