//! What painting reads of a style.

use renderer_css::grammar::Grammar;
use renderer_css::keywords::kw;
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_layout::stacking::is;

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

/// Whether a longhand has this keyword among its values.
pub fn has(style: &Style, name: &str, word: &str) -> bool {
    let names = &Grammar::get().keywords;
    let mut items = style.named(name).items().iter();
    items.any(|item| matches!(item, Item::Keyword(own) if names.name(*own) == word))
}
