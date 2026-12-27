//! SVG 2 §4.1 and §8.9: lengths of styles and of attributes.

use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;

/// A computed length, with shares of this; none where it is a keyword.
pub fn length(style: &Style, name: &str, whole: f32) -> Option<f32> {
    let value = style.named(name);
    if matches!(value.items(), [] | [Item::Keyword(_)]) {
        return None;
    }
    let all = Computed::lengths_of(value.values(), value.items(), f64::from(whole));
    all.first().map(|v| *v as f32)
}

/// SVG 2 §8.9 Units: what percentages are of that are neither of the width nor of the height.
pub fn diagonal([width, height]: [f32; 2]) -> f32 {
    ((width * width + height * height) / 2.0).sqrt()
}

/// SVG 2 §4.1's numbers in an attribute, with a unit or a percentage of `whole`.
pub fn measured(text: &str, whole: f32) -> Option<f32> {
    const UNITS: [(&str, f32); 7] = [
        ("px", 1.0),
        ("in", 96.0),
        ("cm", 96.0 / 2.54),
        ("mm", 96.0 / 25.4),
        ("pt", 96.0 / 72.0),
        ("pc", 16.0),
        ("%", 0.01),
    ];
    let text = text.trim_ascii();
    let unit = UNITS.iter().find(|(name, _)| text.ends_with(name));
    let (number, by) = match unit {
        Some(("%", by)) => (text.trim_end_matches('%'), by * whole),
        Some((name, by)) => (text.trim_end_matches(name), *by),
        None => (text, 1.0),
    };
    let is_number = number
        .bytes()
        .all(|c| c.is_ascii_digit() || b"+-.eE".contains(&c));
    is_number
        .then(|| number.parse::<f32>().ok())
        .flatten()
        .map(|v| v * by)
}

/// The same with the units of a font of this size.
pub fn measured_in(text: &str, whole: f32, size: f32) -> Option<f32> {
    let text = text.trim_ascii();
    let of_font = [("rem", 16.0), ("em", size), ("ex", size / 2.0)];
    match of_font.iter().find(|(name, _)| text.ends_with(name)) {
        Some((name, by)) => measured(text.trim_end_matches(name), whole).map(|v| v * by),
        None => measured(text, whole),
    }
}
