//! filter-effects-1 §5 Graphic filters: the filter property, by what each function is in §13.1 Shorthands defined in terms of the filter
//! element.
//!
//! Residual. Not covered: a `filter` element of SVG, by `url()`. The next diff builds: its primitives as steps of the raster. Absence shows
//! as: a picture that such a filter colours and that has its own colours.

use crate::shadow::cast;
use crate::style::Color;
use raster::filter::Filter;
use renderer_css::grammar::Grammar;
use renderer_css::numeric::Unit;
use renderer_css::style::Style;
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;
use renderer_layout::stacking::is;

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

/// §9.6 feColorMatrix, `saturate` and `hueRotate`.
const LIGHT: [f32; 3] = [0.213, 0.715, 0.072];
const COLORFUL: [[f32; 3]; 3] = [
    [0.787, -0.715, -0.072],
    [-0.213, 0.285, -0.072],
    [-0.213, -0.715, 0.928],
];

fn hue(degrees: f32) -> Colors {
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
        "saturate" => Filter::Colors(mixed([LIGHT; 3], COLORFUL, amount?)),
        "sepia" => Filter::Colors(sepia(amount?)),
        _ => return None,
    })
}

/// The steps of a style's filter, or none where it has none. An error is what of it is not built.
pub fn steps(
    style: &Style,
    longhand: &str,
    current: Color,
) -> Result<Option<Vec<Filter>>, &'static str> {
    let value = style.named(longhand);
    if is(value, "none") {
        return Ok(None);
    }
    let (items, values) = (value.items(), value.values());
    let names = &Grammar::get().keywords;
    let mut all = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let end = behind(items, at);
        let own = match items[at] {
            Item::Function(of, _) => step(names.name(of), &items[at + 1..end], values, current),
            _ => None,
        };
        all.push(own.ok_or("a `filter` by `url()`")?);
        at = end;
    }
    Ok(Some(all))
}
