//! css-transforms-2 §7 The Transform Functions and css-transforms-1 §7 as far as they stay in the plane: the matrix of a box.

use raster::matrix::Matrix;
use renderer_css::grammar::Grammar;
use renderer_css::numeric::Unit;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use std::collections::BTreeSet;

/// A number with its unit, or none where it is a calculation.
type Argument = Option<(f64, Unit)>;

/// The functions of a value, each with its arguments. A value that is none is one without a name.
fn functions(value: &Computed) -> Vec<(&'static str, Vec<Argument>)> {
    let names = &Grammar::get().keywords;
    let mut items = value.items().iter();
    let mut found = Vec::new();
    while let Some(item) = items.next() {
        let Item::Function(name, count) = item else {
            continue;
        };
        let own = items.by_ref().take(*count as usize);
        let own = own.filter(|item| !matches!(item, Item::Comma));
        let own = own.map(|item| value.values().number(*item)).collect();
        found.push((names.name(*name), own));
    }
    found
}

/// A length in pixels, of which percentages are of this size.
fn length((number, unit): (f64, Unit), whole: f32) -> f64 {
    match unit {
        Unit::Percent => number / 100.0 * f64::from(whole),
        _ => number,
    }
}

fn part((number, unit): (f64, Unit)) -> f64 {
    match unit {
        Unit::Percent => number / 100.0,
        _ => number,
    }
}

fn matrix([a, b, c, d, e, f]: [f64; 6]) -> Matrix {
    let [a, b, c, d, e, f] = [a, b, c, d, e, f].map(|v| v as f32);
    Matrix { a, b, c, d, e, f }
}

fn shift(x: f64, y: f64) -> Matrix {
    matrix([1.0, 0.0, 0.0, 1.0, x, y])
}

fn turn(degrees: f64) -> Matrix {
    let angle = degrees.to_radians();
    let (sin, cos) = (math::sin(angle), math::cos(angle));
    matrix([cos, sin, -sin, cos, 0.0, 0.0])
}

/// The matrix of one function for a box of this size. None for one that leaves the plane, or whose arguments are not known.
fn function(name: &str, arguments: &[Argument], size: [f32; 2]) -> Option<Matrix> {
    let all: Vec<(f64, Unit)> = arguments.iter().copied().collect::<Option<_>>()?;
    let at = |i: usize| all.get(i).copied();
    let slant = |degrees: f64| math::tan(degrees.to_radians());
    let is_none = |i: usize, none: f64| at(i).is_none_or(|(number, _)| number == none);
    Some(match name {
        "matrix" => {
            let numbers: Vec<f64> = all.iter().map(|of| of.0).collect();
            matrix(numbers.try_into().ok()?)
        }
        "translate" | "translate3d" if is_none(2, 0.0) => {
            let y = at(1).map_or(0.0, |y| length(y, size[1]));
            shift(length(at(0)?, size[0]), y)
        }
        "translateX" => shift(length(at(0)?, size[0]), 0.0),
        "translateY" => shift(0.0, length(at(0)?, size[1])),
        "translateZ" if is_none(0, 0.0) => Matrix::IDENTITY,
        "scale" | "scale3d" if is_none(2, 1.0) => {
            let x = part(at(0)?);
            Matrix::scale(x as f32, at(1).map_or(x, part) as f32)
        }
        "scaleX" => Matrix::scale(part(at(0)?) as f32, 1.0),
        "scaleY" => Matrix::scale(1.0, part(at(0)?) as f32),
        "rotate" | "rotateZ" => turn(at(0)?.0),
        "skew" => {
            let y = at(1).map_or(0.0, |y| slant(y.0));
            matrix([1.0, y, slant(at(0)?.0), 1.0, 0.0, 0.0])
        }
        "skewX" => matrix([1.0, 0.0, slant(at(0)?.0), 1.0, 0.0, 0.0]),
        "skewY" => matrix([1.0, slant(at(0)?.0), 0.0, 1.0, 0.0, 0.0]),
        _ => return None,
    })
}

/// css-transforms-2 §3 The Transform Rendering Model: the map of a box with this upper left corner and size, or none where it stays.
pub fn of(
    style: &Style,
    at: [f32; 2],
    size: [f32; 2],
    gaps: &mut BTreeSet<&'static str>,
) -> Option<Matrix> {
    let numbers = |name: &str| -> Vec<Argument> {
        let value = style.named(name);
        let items = value.items().iter();
        items.map(|item| value.values().number(*item)).collect()
    };
    let is_none = |name: &str| crate::style::is(style.named(name), "none");
    let mut all: Vec<(&str, Vec<Argument>)> = Vec::new();
    for (name, function) in [
        ("translate", "translate3d"),
        ("rotate", "rotate"),
        ("scale", "scale3d"),
    ] {
        if !is_none(name) {
            all.push((function, numbers(name)));
        }
    }
    if !is_none("transform") {
        all.extend(functions(style.named("transform")));
    }
    if all.is_empty() {
        return None;
    }
    let origin = numbers("transform-origin");
    let origin = [0, 1].map(|axis: usize| {
        let of = origin.get(axis).copied().flatten();
        let of = of.map_or(f64::from(size[axis]) / 2.0, |of| length(of, size[axis]));
        f64::from(at[axis]) + of
    });
    let mut whole = shift(origin[0], origin[1]);
    for (name, arguments) in all {
        match function(name, &arguments, size) {
            Some(own) => whole = whole.after(&own),
            None => {
                gaps.insert("a transform out of the plane");
            }
        }
    }
    Some(whole.after(&shift(-origin[0], -origin[1])))
}
