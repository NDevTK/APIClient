//! css-easing-2 §2.2 The linear() easing function.

use crate::calc;
use crate::keywords::{Keyword, kw};
use crate::numeric::Unit;
use crate::value::{Item, Values};

/// The items with each calculation of plain numbers as the number it comes to.
fn resolved(items: &[Item], values: &mut Values) -> Vec<Item> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let behind = crate::value_text::behind(items, at);
        match calc::evaluate(&items[at..behind], values, |_, _| None) {
            Some((value, unit)) if behind > at + 1 => out.push(values.numeric(value, unit)),
            _ => out.extend(&items[at..behind]),
        }
        at = behind;
    }
    out
}

/// A function with its arguments resolved.
pub fn known(function: Keyword, arguments: &[Item], values: &mut Values) -> Option<Vec<Item>> {
    let mut items = resolved(arguments, values);
    items.insert(0, Item::Function(function, items.len() as u32));
    Some(items)
}

/// §2.2.2 Creating linear easing functions: each point with its place, where every argument has as many as it was written with.
pub fn linear(arguments: &[Item], values: &mut Values) -> Option<Vec<Item>> {
    // The number and the place of each point.
    let mut points: Vec<(Item, Option<f64>)> = Vec::new();
    let arguments: Vec<&[Item]> = arguments.split(|item| *item == Item::Comma).collect();
    let mut furthest = f64::NEG_INFINITY;
    for argument in &arguments {
        let argument = resolved(argument, values);
        let (output, places) = argument.split_first()?;
        if places.is_empty() {
            points.push((*output, None));
        }
        for place in places {
            furthest = furthest.max(values.number(*place)?.0);
            points.push((*output, Some(furthest)));
        }
    }
    points.first_mut()?.1.get_or_insert(0.0);
    let last = points.last_mut()?;
    last.1.get_or_insert(furthest.max(100.0));
    // Those without a place stand evenly between the ones that have one.
    let mut before = 0;
    for i in 1..points.len() {
        let Some(place) = points[i].1 else { continue };
        let from = points[before].1.unwrap_or_default();
        let count = (i - before) as f64;
        for (n, point) in points[before + 1..i].iter_mut().enumerate() {
            point.1 = Some(from + (place - from) * (n + 1) as f64 / count);
        }
        before = i;
    }
    let mut items = vec![Item::Function(kw::LINEAR, points.len() as u32 * 3 - 1)];
    for (i, (output, place)) in points.iter().enumerate() {
        if i > 0 {
            items.push(Item::Comma);
        }
        items.extend([
            *output,
            values.numeric(place.unwrap_or_default(), Unit::Percent),
        ]);
    }
    Some(items)
}

/// css-easing-2 §2: what turns how far something went into how far it seems.
#[derive(Clone, PartialEq, Debug)]
pub enum Curve {
    Linear,
    /// The two control points between the corners.
    Bezier([f64; 4]),
    /// So many steps, and whether there is one at the start and at the end.
    Steps(f64, [bool; 2]),
    /// Places and what they come to.
    Points(Vec<[f64; 2]>),
}

impl Curve {
    /// That of one computed `<easing-function>`.
    pub fn of(values: &Values, items: &[Item]) -> Curve {
        let names = &crate::grammar::Grammar::get().keywords;
        let numbers = |items: &[Item]| -> Vec<f64> {
            let numbers = items.iter().filter_map(|item| values.number(*item));
            numbers.map(|(number, _)| number).collect()
        };
        match items {
            [Item::Function(name, _), own @ ..] => match names.name(*name) {
                "cubic-bezier" => {
                    let points = numbers(own).try_into();
                    points.map_or(Curve::Linear, Curve::Bezier)
                }
                "steps" => {
                    let count = numbers(own).first().copied().unwrap_or(1.0);
                    let word = own.iter().find_map(|item| match item {
                        Item::Keyword(word) => Some(names.name(*word)),
                        _ => None,
                    });
                    let jumps = match word {
                        Some("start" | "jump-start") => [true, false],
                        Some("jump-both") => [true, true],
                        Some("jump-none") => [false, false],
                        _ => [false, true],
                    };
                    Curve::Steps(count, jumps)
                }
                _ => {
                    let point = |part: &[Item]| match numbers(part)[..] {
                        [output, place, ..] => Some([place / 100.0, output]),
                        _ => None,
                    };
                    let points = own.split(|item| *item == Item::Comma);
                    Curve::Points(points.filter_map(point).collect())
                }
            },
            [Item::Keyword(word)] => match names.name(*word) {
                "ease" => Curve::Bezier([0.25, 0.1, 0.25, 1.0]),
                "ease-in" => Curve::Bezier([0.42, 0.0, 1.0, 1.0]),
                "ease-out" => Curve::Bezier([0.0, 0.0, 0.58, 1.0]),
                "ease-in-out" => Curve::Bezier([0.42, 0.0, 0.58, 1.0]),
                "step-start" => Curve::Steps(1.0, [true, false]),
                "step-end" => Curve::Steps(1.0, [false, true]),
                _ => Curve::Linear,
            },
            _ => Curve::Linear,
        }
    }

    /// `is_before`: css-easing-2 §2 "before flag", at the beginning of what has not begun.
    pub fn at(&self, progress: f64, is_before: bool) -> f64 {
        match self {
            Curve::Linear => progress,
            Curve::Bezier(points) => bezier(*points, progress),
            Curve::Steps(count, [starts, ends]) => {
                let jumps = count + f64::from(*starts) + f64::from(*ends) - 1.0;
                let mut step = (progress * count).floor() + f64::from(*starts);
                if is_before && (progress * count).fract() == 0.0 {
                    step -= 1.0;
                }
                if progress >= 0.0 {
                    step = step.max(0.0);
                }
                if progress <= 1.0 {
                    step = step.min(jumps);
                }
                step / jumps
            }
            Curve::Points(points) => between(points, progress, is_before),
        }
    }
}

/// §2.1.2 Output of a linear easing function.
fn between(points: &[[f64; 2]], progress: f64, is_before: bool) -> f64 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return progress;
    };
    if points.len() == 1 || is_before && first[0] == progress {
        return first[1];
    }
    if let Some(here) = points.iter().rev().find(|point| point[0] == progress) {
        return here[1];
    }
    let (a, b) = match points.iter().position(|point| point[0] > progress) {
        Some(0) => (first, &points[1]),
        Some(behind) => (&points[behind - 1], &points[behind]),
        None => (&points[points.len() - 2], last),
    };
    if a[0] == b[0] {
        return if progress < a[0] { a[1] } else { b[1] };
    }
    a[1] + (b[1] - a[1]) * (progress - a[0]) / (b[0] - a[0])
}

/// §2.2.1 Output of a cubic Bézier easing function, by the steps of Chromium's gfx::CubicBezier.
fn bezier([x1, y1, x2, y2]: [f64; 4], progress: f64) -> f64 {
    const NEAR: f64 = 1e-7;
    if progress < 0.0 {
        let slope = match () {
            () if x1 > 0.0 => y1 / x1,
            () if y1 == 0.0 && x2 > 0.0 => y2 / x2,
            () if y1 == 0.0 && y2 == 0.0 => 1.0,
            () => 0.0,
        };
        return slope * progress;
    }
    if progress > 1.0 {
        let slope = match () {
            () if x2 < 1.0 => (y2 - 1.0) / (x2 - 1.0),
            () if y2 == 1.0 && x1 < 1.0 => (y1 - 1.0) / (x1 - 1.0),
            () if y2 == 1.0 && y1 == 1.0 => 1.0,
            () => 0.0,
        };
        return 1.0 + slope * (progress - 1.0);
    }
    let terms = |one: f64, two: f64| {
        let c = 3.0 * one;
        let b = 3.0 * (two - one) - c;
        [1.0 - c - b, b, c]
    };
    let (across, up) = (terms(x1, x2), terms(y1, y2));
    let at = |[a, b, c]: [f64; 3], t: f64| ((a * t + b) * t + c) * t;
    let slope = |[a, b, c]: [f64; 3], t: f64| (3.0 * a * t + 2.0 * b) * t + c;
    let mut t = progress;
    let mut ends = [0.0, 1.0];
    // Newton's method from the progress itself, held between two ends that are always on both sides of what is sought.
    for _ in 0..64 {
        let off = at(across, t) - progress;
        if off.abs() < NEAR * NEAR {
            break;
        }
        ends[usize::from(off > 0.0)] = t;
        let steep = slope(across, t);
        let next = if steep.abs() > NEAR {
            t - off / steep
        } else {
            -1.0
        };
        t = match ends[0] < next && next < ends[1] {
            true => next,
            false => (ends[0] + ends[1]) / 2.0,
        };
    }
    at(up, t)
}
