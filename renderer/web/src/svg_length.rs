//! SVG 2 §4.5.3 Interface SVGLength, where a unit is relative: what one of it is in user units, by the styles and the boxes of the element
//! whose attribute the length is of. The numbers are those of Chrome 159: the case `svg-length-units` of renderer/page/tests has them.

use crate::boxes::{View, content_size};
use crate::svg;
use crate::view::asked;
use renderer_css::numeric::Unit;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use renderer_dom::node::is_outer_svg;
use renderer_dom::{Kind, Node, QName, Tree};
use renderer_heap::{Mem, Ref};
use renderer_js::machine::{Early, Step};
use renderer_js::store::Name;

/// The user units that one of the unit is for the attribute of the element, or a hundredth of its viewport for a percentage. None where the
/// element is in no document that is shown.
pub fn basis(
    s: &mut Step<'_, '_>,
    element: Ref<Node>,
    attribute: Name,
    unit: Unit,
) -> Early<Option<f64>> {
    let attribute = s.interpreter.store.text(attribute).to_string();

    let found = asked(s, element, |view| match unit {
        Unit::Percent => {
            let size = viewport(view, element)?;
            Some(side(&attribute, size) / 100.0)
        }
        unit => view.length(element, unit),
    })?;
    Ok(found.flatten())
}

/// §8.9 Units: which part of the viewport a percentage in the attribute is of.
fn side(attribute: &str, [width, height]: [f64; 2]) -> f64 {
    match attribute {
        "x" | "cx" | "dx" | "x1" | "x2" | "fx" | "width" | "refX" | "markerWidth"
        | "textLength" | "startOffset" => width,
        "y" | "cy" | "dy" | "y1" | "y2" | "fy" | "height" | "refY" | "markerHeight" => height,
        _ => ((width * width + height * height) / 2.0).sqrt(),
    }
}

/// Blink's SVGLengthContext::ResolveViewport: the `svg` around counts, and no other element that makes a viewport.
fn viewport(view: &View<'_>, element: Ref<Node>) -> Option<[f64; 2]> {
    let mem = view.mem();
    if mem.get(element).name() == QName::svg(Name::SVG) && is_outer_svg(mem, element) {
        return Some(size(view, element));
    }
    let around = around(mem, element)?;
    let own = svg::view_box(view.laid().store, mem, around);
    Some(own.unwrap_or_else(|| size(view, around)))
}

fn around(mem: &Mem, element: Ref<Node>) -> Option<Ref<Node>> {
    let up = |r: &Ref<Node>| mem.get(*r).parent().some();
    let mut all = std::iter::successors(up(&element), up);
    all.find(|r| mem.get(*r).is_a(Kind::Element) && mem.get(*r).name() == QName::svg(Name::SVG))
}

/// The viewport that an `svg` makes. Nothing is the one of the outermost where it is not shown, and one inside has its size even so.
fn size(view: &View<'_>, mut r: Ref<Node>) -> [f64; 2] {
    let mem = view.mem();
    // Those around that a share of the size is of, the innermost first.
    let mut shares: Vec<[Option<Computed>; 2]> = Vec::new();
    let mut whole = loop {
        if is_outer_svg(mem, r) {
            let own = view.own(r);
            let size = |own| content_size(&own).map(|side| view.own_pixels(r, side));
            break own.map_or([0.0; 2], size);
        }
        let style = view.style(r);
        shares.push(["width", "height"].map(|name| of_style(&style, name)));
        let Some(around) = around(mem, r) else {
            break [0.0; 2];
        };
        if let Some(own) = svg::view_box(view.laid().store, mem, around) {
            break own;
        }
        r = around;
    };
    for sides in shares.iter().rev() {
        whole = [0, 1].map(|axis| match &sides[axis] {
            Some(value) => Computed::length_of(value.values(), value.items(), whole[axis]).max(0.0),
            None => whole[axis],
        });
    }
    whole
}

/// A length of the style, or none for a word.
fn of_style(style: &Style, name: &str) -> Option<Computed> {
    let value = style.named(name);
    let is_word = matches!(value.items(), [] | [Item::Keyword(_)]);
    (!is_word).then(|| value.clone())
}
