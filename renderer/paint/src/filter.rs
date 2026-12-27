//! filter-effects-1 §5 Graphic filters: the filter property, by what each function is in §13.1 Shorthands defined in terms of the filter
//! element.
//!
use crate::filter_element;
use crate::shadow::cast;
use crate::style::{Color, color};
use raster::filter::Filter;
use raster::path::{Point, Rect};
use renderer_css::grammar::Grammar;
use renderer_css::numeric::Unit;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::stacking::is;
use renderer_svg::tree::Tree;

type Colors = [[f32; 5]; 4];

const ALPHA: [f32; 5] = [0.0, 0.0, 0.0, 1.0, 0.0];

/// Three rows of what each colour takes from the three, by a part of one.
fn mixed(rows: [[f32; 3]; 3], by: [[f32; 3]; 3], part: f32) -> Colors {
    let row = |at: usize| {
        let of = |from: usize| rows[at][from] + by[at][from] * part;
        [of(0), of(1), of(2), 0.0, 0.0]
    };
    [row(0), row(1), row(2), ALPHA]
}

/// The same for each colour, and what is added to it.
fn each(by: f32, more: f32) -> Colors {
    [
        [by, 0.0, 0.0, 0.0, more],
        [0.0, by, 0.0, 0.0, more],
        [0.0, 0.0, by, 0.0, more],
        ALPHA,
    ]
}

fn grayscale(amount: f32) -> Colors {
    let by = [
        [0.7874, -0.7152, -0.0722],
        [-0.2126, 0.2848, -0.0722],
        [-0.2126, -0.7152, 0.9278],
    ];
    mixed([[0.2126, 0.7152, 0.0722]; 3], by, 1.0 - amount)
}

fn sepia(amount: f32) -> Colors {
    let rows = [
        [0.393, 0.769, 0.189],
        [0.349, 0.686, 0.168],
        [0.272, 0.534, 0.131],
    ];
    let by = [
        [0.607, -0.769, -0.189],
        [-0.349, 0.314, -0.168],
        [-0.272, -0.534, 0.869],
    ];
    mixed(rows, by, 1.0 - amount)
}

const LIGHT: [f32; 3] = [0.213, 0.715, 0.072];
const COLORFUL: [[f32; 3]; 3] = [
    [0.787, -0.715, -0.072],
    [-0.213, 0.285, -0.072],
    [-0.213, -0.715, 0.928],
];

/// §9.6 feColorMatrix, `saturate`.
pub fn saturated(by: f32) -> Colors {
    mixed([LIGHT; 3], COLORFUL, by)
}

/// The same, `hueRotate`.
pub fn hue(degrees: f32) -> Colors {
    let turn = f64::from(degrees.to_radians());
    let (sin, cos) = (math::sin(turn) as f32, math::cos(turn) as f32);
    let turned = [
        [-0.213, -0.715, 0.928],
        [0.143, 0.140, -0.283],
        [-0.787, 0.715, 0.072],
    ];
    let mut all = mixed([LIGHT; 3], COLORFUL, cos);
    for (row, by) in all.iter_mut().zip(turned) {
        for (own, by) in row.iter_mut().zip(by) {
            *own += by * sin;
        }
    }
    all
}

fn step(function: &str, items: &[Item], values: &Values, current: Color) -> Option<Filter> {
    let number = items.first().and_then(|item| values.number(*item));
    let amount = |(value, unit): (f64, Unit)| match unit {
        Unit::Percent => value as f32 / 100.0,
        _ => value as f32,
    };
    let amount = number.map(amount);
    Some(match function {
        "blur" => Filter::Blur(amount?),
        "drop-shadow" => {
            let of = cast(items, values, current)?;
            Filter::Shadow(of.at, of.blur, of.color)
        }
        "brightness" => Filter::Colors(each(amount?, 0.0)),
        "contrast" => Filter::Colors(each(amount?, 0.5 - 0.5 * amount?)),
        "grayscale" => Filter::Colors(grayscale(amount?)),
        "hue-rotate" => Filter::Colors(hue(amount?)),
        "invert" => Filter::Colors(each(1.0 - 2.0 * amount?, amount?)),
        "opacity" => {
            let mut all = each(1.0, 0.0);
            all[3][3] = amount?;
            Filter::Colors(all)
        }
        "saturate" => Filter::Colors(saturated(amount?)),
        "sepia" => Filter::Colors(sepia(amount?)),
        _ => return None,
    })
}

/// What is around an area that is mapped.
pub(crate) fn mapped(map: &Flat, area: Rect) -> Rect {
    let [x, y, shift] = map.0;
    let of = |[a, b]: [f32; 2]| {
        let of = |row: usize| x[row] * f64::from(a) + y[row] * f64::from(b) + shift[row];
        let far = of(2);
        Point::new((of(0) / far) as f32, (of(1) / far) as f32)
    };
    let corners = [
        [area.left, area.top],
        [area.right, area.top],
        [area.right, area.bottom],
        [area.left, area.bottom],
    ];
    let [a, b, c, d] = corners.map(of);
    Rect::of(a, b).with(Rect::of(c, d))
}

/// What a filter is of.
pub struct Subject<'a> {
    pub tree: &'a Tree<'a>,
    pub element: Ref<Node>,
    /// Its box, or for an element of a drawing what is around its shapes, and the size that percentages are of.
    pub bounds: &'a mut dyn FnMut() -> Rect,
    /// Where its own coordinates begin.
    pub corner: [f32; 2],
    pub port: [f32; 2],
    /// Whether it is of a drawing.
    pub is_drawn: bool,
}

/// The steps of a style's filter, or none where it has none. An error is what of it is not built.
pub fn steps(
    style: &Style,
    longhand: &str,
    of: &mut Subject<'_>,
) -> Result<Option<Vec<Filter>>, &'static str> {
    let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
    let value = style.named(longhand);
    if is(value, "none") {
        return Ok(None);
    }
    let (items, values) = (value.items(), value.values());
    let names = &Grammar::get().keywords;
    let mut all = Vec::new();
    let mut is_linear = false;
    let mut at = 0;
    while at < items.len() {
        let end = behind(items, at);
        match items[at] {
            Item::Function(of, _) => {
                let own = step(names.name(of), &items[at + 1..end], values, current);
                all.push(own.ok_or("a function of `filter`")?);
            }
            Item::Url(address) => {
                let address = values.texts[address as usize].to_string();
                let steps = filter_element::steps(of, &address, &mut is_linear)?;
                all.extend(steps.map(|steps| Filter::Element(steps.into())));
            }
            _ => return Err("a function of `filter`"),
        }
        at = end;
    }
    if is_linear {
        // As in Chrome 159 a function behind an element has the colours as that left them.
        all.push(Filter::Element(filter_element::to_srgb().into()));
    }
    Ok(Some(all).filter(|all| !all.is_empty()))
}
