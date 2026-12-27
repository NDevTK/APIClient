//! css-images-3 §3 Gradients: one of a style in a box of a size, as the gradient that `raster` draws.
//!
//! Residual. Not covered: a gradient that goes through another space than sRGB, colours that are no sRGB ones of eight bits, and the forms
//! with a prefix, whose lines go the other way. The next diff builds: the space as steps between the stops, and the prefixed forms turned
//! into the others where they are computed. Absence shows as: `a gradient ...` among the gaps, and a background that is not there.

use crate::style::Color;
use raster::gradient::{self, Gradient, Line, Spread};
use raster::matrix::Matrix;
use raster::path::Point;
use renderer_css::grammar::Grammar;
use renderer_css::keywords::{Keyword, kw};
use renderer_css::style::Computed;
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;

fn name(keyword: Keyword) -> &'static str {
    Grammar::get().keywords.name(keyword)
}

/// The values of a list that stand between its commas.
pub fn between_commas(items: &[Item]) -> Vec<&[Item]> {
    let (mut all, mut start, mut at) = (Vec::new(), 0, 0);
    while at < items.len() {
        if items[at] == Item::Comma {
            all.push(&items[start..at]);
            start = at + 1;
        }
        at = behind(items, at);
    }
    all.push(&items[start..]);
    all
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn has(items: &[Item], word: &str) -> bool {
    let is = |item: &Item| matches!(item, Item::Keyword(own) if name(*own) == word);
    items.iter().any(is)
}

/// §3.1.1 linear-gradient(): from where to where the line of a direction goes in a box.
fn ends(direction: Option<f32>, corner: [i8; 2], [width, height]: [f32; 2]) -> [Point; 2] {
    let angle = direction.unwrap_or_else(|| {
        // The line whose middle has the colour of the two other corners is at a right angle to that between them.
        let slope = (math::atan2(f64::from(height), f64::from(width)) as f32).to_degrees();
        match corner {
            [0, -1] => 0.0,
            [1, 0] => 90.0,
            [0, 1] => 180.0,
            [-1, 0] => 270.0,
            [1, -1] => slope,
            [1, 1] => 180.0 - slope,
            [-1, 1] => 180.0 + slope,
            _ => 360.0 - slope,
        }
    });
    let angle = angle.rem_euclid(360.0);
    let at = |x: f32, y: f32| Point::new(x, y);
    match angle {
        0.0 => return [at(0.0, height), at(0.0, 0.0)],
        90.0 => return [at(0.0, 0.0), at(width, 0.0)],
        180.0 => return [at(0.0, 0.0), at(0.0, height)],
        270.0 => return [at(width, 0.0), at(0.0, 0.0)],
        _ => {}
    }
    // EndPointsFromAngle: where the line meets another that is at a right angle to it and goes through the corner.
    let slope = math::tan(f64::from((90.0 - angle).to_radians())) as f32;
    let across = -1.0 / slope;
    let half = [width / 2.0, height / 2.0];
    let end = match angle {
        ..90.0 => [half[0], half[1]],
        ..180.0 => [half[0], -half[1]],
        ..270.0 => [-half[0], -half[1]],
        _ => [-half[0], half[1]],
    };
    let c = end[1] - across * end[0];
    let x = c / (slope - across);
    let y = across * x + c;
    [at(half[0] - x, half[1] + y), at(half[0] + x, half[1] - y)]
}

/// §3.2.1: the two radii of an ending shape.
fn radii(items: &[Item], values: &Values, middle: [f32; 2], size: [f32; 2]) -> [f32; 2] {
    let is_said = |item: &&Item| !matches!(item, Item::Keyword(_));
    if let Some(from) = items.iter().position(|item| is_said(&item)) {
        let of = |axis: usize| Computed::lengths_of(values, &items[from..], f64::from(size[axis]));
        let across = of(0)[0] as f32;
        return [across, of(1).get(1).map_or(across, |v| *v as f32)];
    }
    let to_side = [0, 1].map(|axis| {
        let (one, other) = (middle[axis].abs(), (size[axis] - middle[axis]).abs());
        [one.min(other), one.max(other)]
    });
    let is_circle = has(items, "circle");
    let is_far = !has(items, "closest-side") && !has(items, "closest-corner");
    let by_side = to_side.map(|of| of[usize::from(is_far)]);
    if has(items, "closest-side") || has(items, "farthest-side") {
        return match (is_circle, is_far) {
            (true, false) => [by_side[0].min(by_side[1]); 2],
            (true, true) => [by_side[0].max(by_side[1]); 2],
            _ => by_side,
        };
    }
    if is_circle {
        return [length(by_side[0], by_side[1]); 2];
    }
    // An ellipse to a corner has the shape of that to its sides.
    by_side.map(|side| side * std::f32::consts::SQRT_2)
}

/// A stop as it is written: its place, if it says one, and its colour, which a hint has none of.
struct Stop {
    at: Option<f32>,
    color: Option<Color>,
}

/// `place` has the share of the line that an item stands for.
fn stops(lists: &[&[Item]], values: &Values, current: Color, whole: f32) -> Option<Vec<Stop>> {
    let mut stops = Vec::new();
    for items in lists {
        let first = items.first()?;
        let (color, places) = match first {
            Item::Color(color) => (Some(*color), &items[1..]),
            Item::Keyword(kw::CURRENTCOLOR) => (Some(current), &items[1..]),
            Item::Function(of, _) if !name(*of).ends_with("calc") => return None,
            Item::Keyword(_) => return None,
            _ => (None, *items),
        };
        let places = Computed::lengths_of(values, places, f64::from(whole));
        let share = |at: &f64| {
            Some(if whole == 0.0 {
                0.0
            } else {
                *at as f32 / whole
            })
        };
        if places.is_empty() {
            stops.push(Stop { at: None, color });
        }
        let places = places.iter().map(|at| Stop {
            at: share(at),
            color,
        });
        stops.extend(places);
    }
    Some(stops)
}

/// A share of the way from one colour to another, each multiplied by its alpha.
fn mixed(own: gradient::Color, other: gradient::Color, share: f32) -> gradient::Color {
    let alpha = own[3] + (other[3] - own[3]) * share;
    std::array::from_fn(|i| match i {
        3 => alpha,
        _ if alpha == 0.0 => 0.0,
        _ => (own[i] * own[3] * (1.0 - share) + other[i] * other[3] * share) / alpha,
    })
}

fn share_of(color: Color) -> gradient::Color {
    color.map(|v| f32::from(v) / 255.0)
}

/// §3.4.3 Color Stop “Fixup”, and css-images-4 §3.5.3: what a hint does to the colours between those beside it, by nine stops.
fn fixed(mut stops: Vec<Stop>) -> Vec<(f32, gradient::Color)> {
    let last = stops.len() - 1;
    stops[0].at.get_or_insert(0.0);
    stops[last].at.get_or_insert(1.0);
    let mut most = f32::NEG_INFINITY;
    for at in stops.iter_mut().filter_map(|stop| stop.at.as_mut()) {
        *at = at.max(most);
        most = *at;
    }
    let mut from = 0;
    for next in 1..stops.len() {
        let Some(to) = stops[next].at else {
            continue;
        };
        let start = stops[from].at.expect("it has a place");
        let step = (to - start) / (next - from) as f32;
        for (i, stop) in stops[from + 1..next].iter_mut().enumerate() {
            stop.at = Some(start + step * (i + 1) as f32);
        }
        from = next;
    }
    let mut all: Vec<(f32, gradient::Color)> = Vec::new();
    for (i, stop) in stops.iter().enumerate() {
        let at = stop.at.expect("each has a place now");
        if let Some(color) = stop.color {
            all.push((at, share_of(color)));
            continue;
        }
        let (Some(&(left, own)), Some(next)) = (all.last(), stops.get(i + 1)) else {
            continue;
        };
        let (right, Some(other)) = (next.at.expect("each has a place now"), next.color) else {
            continue;
        };
        let other = share_of(other);
        let (before, behind) = (at - left, right - at);
        if before == behind {
            continue;
        }
        if before <= 0.0 {
            all.push((at, other));
            continue;
        }
        if behind <= 0.0 {
            all.push((at, own));
            continue;
        }
        let thirteenth = |by: usize| by as f32 / 13.0;
        let places: [f32; 9] = match before > behind {
            true => std::array::from_fn(|i| match i {
                0..7 => left + before * thirteenth(7 + i),
                _ => at + behind * (i - 6) as f32 / 3.0,
            }),
            false => std::array::from_fn(|i| match i {
                0..2 => left + before * (i + 1) as f32 / 3.0,
                _ => at + behind * thirteenth(i - 2),
            }),
        };
        let log = |v: f32| math::log(f64::from(v));
        let power = log(0.5) / log(before / (right - left));
        for place in places {
            let share = f64::from((place - left) / (right - left));
            let share = math::pow(share, power) as f32;
            all.push((place, mixed(own, other, share)));
        }
    }
    all
}

/// Stops that are all at one place, as NormalizeAndAddStops has them: an edge between the first colour and the last, and nothing but the
/// last where the gradient repeats.
fn at_one_place(stops: &mut Vec<(f32, gradient::Color)>, repeats: bool) -> bool {
    let (first, last) = (stops[0], stops[stops.len() - 1]);
    let is_one = last.0 - first.0 <= f32::EPSILON;
    if is_one {
        let at = first.0.clamp(0.0, 1.0);
        let before = if repeats { last.1 } else { first.1 };
        *stops = vec![(at, before), (at, last.1)];
    }
    is_one
}

/// The same colours along a line whose places go from 0 to 1, and which two places of the first are these.
fn along(stops: &mut Vec<(f32, gradient::Color)>, repeats: bool) -> [f32; 2] {
    let (first, last) = (stops[0].0, stops[stops.len() - 1].0);
    if at_one_place(stops, repeats) {
        return [0.0, 1.0];
    }
    for (at, _) in stops {
        *at = (*at - first) / (last - first);
    }
    [first, last]
}

/// The stops of a repeating gradient from the middle on, whose first is somewhere else: a whole turn of them that begins at 0.
fn turned(stops: &[(f32, gradient::Color)], period: f32) -> Vec<(f32, gradient::Color)> {
    let first = stops[0].0;
    let back = (first / period).ceil() * period;
    let turns = [0.0, period];
    let all: Vec<(f32, gradient::Color)> = turns
        .iter()
        .flat_map(|by| {
            stops
                .iter()
                .map(move |(at, color)| (at - back + by, *color))
        })
        .collect();
    let between = |at: f32| {
        let next = all
            .iter()
            .position(|(place, _)| *place >= at)
            .unwrap_or(all.len() - 1);
        let (own, other) = (all[next.max(1) - 1], all[next.max(1)]);
        let share = match other.0 - own.0 {
            0.0 => 1.0,
            whole => ((at - own.0) / whole).clamp(0.0, 1.0),
        };
        mixed(own.1, other.1, share)
    };
    let mut turn = vec![(0.0, between(0.0))];
    turn.extend(all.iter().filter(|(at, _)| (0.0..=period).contains(at)));
    turn.push((period, between(period)));
    turn
}

/// The gradient that the items are, in a box of this size. None for one that is not built.
pub fn of(items: &[Item], values: &Values, current: Color, size: [f32; 2]) -> Option<Gradient> {
    let [Item::Function(function, _), arguments @ ..] = items else {
        return None;
    };
    let function = name(*function);
    let (repeats, function) = match function.strip_prefix("repeating-") {
        Some(rest) => (true, rest),
        None => (false, function),
    };
    let lists = between_commas(arguments);
    let is_stop = |items: &[Item]| match items.first() {
        Some(Item::Color(_) | Item::Keyword(kw::CURRENTCOLOR)) => true,
        Some(Item::Function(of, _)) => !name(*of).ends_with("calc"),
        _ => false,
    };
    // What stands before the first comma is the first stop where nothing is said of the line.
    let (said, lists) = match is_stop(lists[0]) {
        true => (&[][..], &lists[..]),
        false => (lists[0], &lists[1..]),
    };
    if has(said, "in") {
        return None;
    }
    let split = |word: &str| {
        let is = |item: &Item| matches!(item, Item::Keyword(own) if name(*own) == word);
        said.iter().position(is)
    };
    let place = split("at");
    let before = &said[..place.unwrap_or(said.len())];
    let middle = [0, 1].map(|axis| {
        let whole = f64::from(size[axis]);
        let of = place.map(|at| Computed::lengths_of(values, &said[at + 1..], whole));
        of.and_then(|of| of.get(axis).copied())
            .unwrap_or(whole / 2.0) as f32
    });
    let angle = || {
        let number = before.iter().find_map(|item| values.number(*item));
        number.map(|(angle, _)| angle as f32)
    };
    let spread = if repeats {
        Spread::Repeat
    } else {
        Spread::Clamp
    };
    let gradient = |line, stops, matrix| Gradient {
        line,
        stops,
        spread,
        premultiplied: true,
        matrix,
    };
    let center = Point::new(middle[0], middle[1]);
    Some(match function {
        "linear-gradient" => {
            let side =
                |less: &str, more: &str| i8::from(has(before, more)) - i8::from(has(before, less));
            let corner = match has(before, "to") {
                true => [side("left", "right"), side("top", "bottom")],
                false => [0, 1],
            };
            let [from, to] = ends(angle(), corner, size);
            let [x, y] = [to.x - from.x, to.y - from.y];
            let mut stops = fixed(self::stops(lists, values, current, length(x, y))?);
            let [first, last] = along(&mut stops, repeats);
            let at = |share: f32| Point::new(from.x + x * share, from.y + y * share);
            gradient(Line::Linear(at(first), at(last)), stops, Matrix::IDENTITY)
        }
        "radial-gradient" => {
            let [across, down] = radii(before, values, middle, size);
            let mut stops = fixed(self::stops(lists, values, current, across)?);
            let (first, last) = (stops[0].0, stops[stops.len() - 1].0);
            let whole = match repeats && !at_one_place(&mut stops, repeats) {
                true => {
                    stops = turned(&stops, last - first);
                    last - first
                }
                false => last.max(1.0),
            };
            // Nothing is nearer than the middle.
            let inner = stops.iter().rposition(|(at, _)| *at <= 0.0).unwrap_or(0);
            if !repeats && inner > 0 && inner + 1 < stops.len() {
                let (own, other) = (stops[inner], stops[inner + 1]);
                let share = -own.0 / (other.0 - own.0);
                stops[inner] = (0.0, mixed(own.1, other.1, share));
                stops.drain(..inner);
            }
            for (at, _) in &mut stops {
                *at = (*at / whole).clamp(0.0, 1.0);
            }
            let shape = match across > 0.0 {
                true => Matrix::scale(1.0, down / across),
                false => Matrix::IDENTITY,
            };
            let matrix = Matrix::shift(middle[0], middle[1]).after(&shape);
            gradient(
                Line::Radial(Point::new(0.0, 0.0), across * whole),
                stops,
                matrix,
            )
        }
        "conic-gradient" => {
            let mut stops = fixed(self::stops(lists, values, current, 360.0)?);
            let part = along(&mut stops, repeats);
            // Its places begin at the top, and those of the other at the right.
            let turn = (angle().unwrap_or(0.0) - 90.0).to_radians();
            let turn = f64::from(turn);
            let (sin, cos) = (math::sin(turn) as f32, math::cos(turn) as f32);
            let turn = Matrix {
                a: cos,
                b: sin,
                c: -sin,
                d: cos,
                ..Matrix::IDENTITY
            };
            let matrix = Matrix::shift(center.x, center.y).after(&turn);
            gradient(Line::Conic(Point::new(0.0, 0.0), part), stops, matrix)
        }
        _ => return None,
    })
}
