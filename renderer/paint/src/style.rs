//! What painting reads of a style.

use renderer_css::grammar::Grammar;
use renderer_css::keywords::kw;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use renderer_layout::style::Position;

/// Red, green, blue and alpha.
pub type Color = [u8; 4];

/// css-color-4 §4.4 Resolving sRGB values: the colour that a longhand has, with `currentcolor` as the element's own. None for one
/// that no sRGB colour of eight bits stands for yet.
///
/// Residual. Not covered: colours of other spaces and mixes, for which nothing is painted. The next diff builds: raster's colours in
/// floating point, which take them as they are. Absence shows as: `the colour of ...` among the gaps, and a background that is not there.
pub fn color(style: &Style, name: &str) -> Option<Color> {
    let of = |name: &str| match style.named(name).items() {
        [Item::Color(color)] => Some(*color),
        _ => None,
    };
    match style.named(name).is(kw::CURRENTCOLOR) {
        true => of("color"),
        false => of(name),
    }
}

/// CSS 2 §9.9.1 `z-index`: none for `auto`.
fn level(style: &Style) -> Option<i32> {
    let (number, _) = style.named("z-index").number()?;
    Some(number as i32)
}

pub fn opacity(style: &Style) -> f64 {
    let number = style.named("opacity").number();
    number.map_or(1.0, |(number, _)| number)
}

/// The properties that make a stacking context by any value but this one: css-transforms-1 §3, css-transforms-2 §8, filter-effects-1 §5,
/// css-masking-1 §4 and §5, compositing-1 §3.4.
const PLAIN: [(&str, &str); 13] = [
    ("backdrop-filter", "none"),
    ("clip-path", "none"),
    ("filter", "none"),
    ("isolation", "auto"),
    ("mask-image", "none"),
    ("mix-blend-mode", "normal"),
    ("offset-path", "none"),
    ("perspective", "none"),
    ("rotate", "none"),
    ("scale", "none"),
    ("transform", "none"),
    ("translate", "none"),
    ("view-transition-name", "none"),
];

/// Whether a longhand is this keyword alone.
pub fn is(value: &Computed, word: &str) -> bool {
    match value.items() {
        [Item::Keyword(own)] => Grammar::get().keywords.name(*own) == word,
        _ => false,
    }
}

/// CSS 2 §9.9.1 Specifying the stack level: the level of the stacking context that a box makes, or none where it makes none.
///
/// Residual. Not covered: `will-change` and `contain`, which make one as well. The next diff builds: the lists of css-will-change-1 §3
/// and css-contain-2 §3.4. Absence shows as: a box under another that Chrome has above it.
pub fn stacks(style: &Style, is_positioned: bool, is_fixed: bool) -> Option<i32> {
    let is_plain = PLAIN.iter().all(|(name, none)| is(style.named(name), none));
    let level = level(style).filter(|_| is_positioned);
    let stacks = !is_plain || is_fixed || opacity(style) < 1.0 || level.is_some();
    stacks.then_some(level.unwrap_or(0))
}

/// What the style asks of its box's own picture that painting does not do yet, by the longhands that ask it.
pub fn unpainted(style: &Style, gaps: &mut std::collections::BTreeSet<&'static str>) {
    const ELSE: [(&str, &str, &str); 9] = [
        ("backdrop-filter", "none", "`backdrop-filter`"),
        ("background-image", "none", "`background-image`"),
        ("border-image-source", "none", "`border-image`"),
        ("box-shadow", "none", "`box-shadow`"),
        ("clip-path", "none", "`clip-path`"),
        ("filter", "none", "`filter`"),
        ("mix-blend-mode", "normal", "`mix-blend-mode`"),
        ("offset-path", "none", "`offset-path`"),
        ("outline-style", "none", "`outline`"),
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
    Solid,
    Double,
    /// One of the others, which is drawn as a solid line until it is built.
    Other,
}

pub fn line(style: &Style, name: &str) -> Line {
    let of = style.named(name);
    let is = |word: &str| is(of, word);
    match () {
        () if is("none") || is("hidden") => Line::None,
        () if is("solid") => Line::Solid,
        () if is("double") => Line::Double,
        () => Line::Other,
    }
}

/// Whether a position alone makes a stacking context: css-position-3 §2.1.
pub fn is_out(position: Position) -> bool {
    matches!(position, Position::Fixed | Position::Sticky)
}

/// CSS 2 §11.2 `visibility`. What is in a box that is not seen may be.
pub fn is_visible(style: &Style) -> bool {
    is(style.named("visibility"), "visible")
}

/// Whether the box has a decoration of its own for the texts in it.
pub fn is_decorated(style: &Style) -> bool {
    !is(style.named("text-decoration-line"), "none")
}

/// Whether a longhand has this keyword among its values.
pub fn has(style: &Style, name: &str, word: &str) -> bool {
    let names = &Grammar::get().keywords;
    let mut items = style.named(name).items().iter();
    items.any(|item| matches!(item, Item::Keyword(own) if names.name(*own) == word))
}
