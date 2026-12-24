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
