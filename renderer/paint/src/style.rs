//! What painting reads of a style.

use renderer_css::color_space;
use renderer_css::grammar::Grammar;
use renderer_css::keywords::kw;
use renderer_css::style::Style;
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;
use renderer_layout::stacking::is;

/// Red, green, blue and alpha.
pub type Color = [u8; 4];

/// The colour that items are, with `currentcolor` as this one. css-color-4 §14: what sRGB has not is cut to it, each component by itself,
/// as Chrome 159 has it on such a screen.
///
/// Residual. Not covered: a colour of another space keeps no more than eight bits until it is laid over another. The next diff builds:
/// raster's colours in floating point. Absence shows as: a colour with an alpha that is off by one.
pub fn color_of(items: &[Item], values: &Values, current: Option<Color>) -> Option<Color> {
    match items.first()? {
        Item::Color(color) => Some(*color),
        Item::Keyword(kw::CURRENTCOLOR) => current,
        _ => color_space::bytes(&items[..behind(items, 0)], values),
    }
}

/// css-color-4 §4.4 Resolving sRGB values: the colour that a longhand has, with `currentcolor` as the element's own.
pub fn color(style: &Style, name: &str) -> Option<Color> {
    let of = |name: &str| {
        let value = style.named(name);
        color_of(value.items(), value.values(), None)
    };
    match style.named(name).is(kw::CURRENTCOLOR) {
        true => of("color"),
        false => of(name),
    }
}

/// The colour of the glyphs of a text and that of the lines around them, if they are seen, and how wide those are, if there are any: compat
/// §4.3.
pub fn inks(style: &Style) -> (Option<Color>, Option<(Color, f32)>, Option<f32>) {
    let seen = |name| color(style, name).filter(|color| color[3] > 0);
    let width = style.named("-webkit-text-stroke-width").number();
    let width = width.map(|(width, _)| width as f32);
    let width = width.filter(|width| *width > 0.0);
    let line = seen("-webkit-text-stroke-color").zip(width);
    (seen("-webkit-text-fill-color"), line, width)
}

/// That of the lines along the texts in a box: ComputedStyle::DecorationColorIncludingFallback has `currentcolor` as what is seen of these.
pub fn of_decoration(style: &Style) -> Option<Color> {
    match style.named("text-decoration-color").is(kw::CURRENTCOLOR) {
        true => match inks(style) {
            (_, Some((line, _)), _) => Some(line),
            _ => color(style, "-webkit-text-fill-color"),
        },
        false => color(style, "text-decoration-color"),
    }
}

/// What the style asks of its box's own picture that painting does not do yet, by the longhands that ask it.
pub fn unpainted(style: &Style, gaps: &mut std::collections::BTreeSet<&'static str>) {
    const ELSE: [(&str, &str, &str); 2] = [
        ("border-image-source", "none", "`border-image`"),
        ("offset-path", "none", "`offset-path`"),
    ];
    let asked = ELSE
        .iter()
        .filter(|(name, none, _)| !is(style.named(name), none));
    gaps.extend(asked.map(|(.., gap)| *gap));
}

/// How a side of a border is drawn: css-backgrounds-3 §3.2 Line Patterns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Line {
    None,
    Inset,
    Groove,
    Outset,
    Ridge,
    Dotted,
    Dashed,
    Solid,
    Double,
}

pub fn line(style: &Style, name: &str) -> Line {
    let of = style.named(name);
    let is = |word: &str| is(of, word);
    match () {
        () if is("none") || is("hidden") => Line::None,
        () if is("inset") => Line::Inset,
        () if is("groove") => Line::Groove,
        () if is("outset") => Line::Outset,
        () if is("ridge") => Line::Ridge,
        () if is("dotted") => Line::Dotted,
        () if is("dashed") => Line::Dashed,
        () if is("double") => Line::Double,
        () => Line::Solid,
    }
}

/// Whether a longhand has this keyword among its values.
pub fn has(style: &Style, name: &str, word: &str) -> bool {
    style.has(name, word)
}

/// The first keyword of a longhand, or nothing.
pub fn word(style: &Style, name: &str) -> &'static str {
    let names = &Grammar::get().keywords;
    match style.named(name).items().first() {
        Some(Item::Keyword(word)) => names.name(*word),
        _ => "",
    }
}
