//! What of a style says in which order its box is painted, and whether it is seen.

use crate::place::Laid;
use crate::style::Position;
use crate::tree::ShownId;
use renderer_content::store::Store;
use renderer_css::grammar::Grammar;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;

/// The numbers of what is asked of a style: see `Facts`.
pub mod fact {
    pub const PLAIN: u32 = 0;
    pub const DECORATED: u32 = 1;
    pub const RINGED: u32 = 2;
    pub const BARE: u32 = 3;
    pub const GROUND: u32 = 4;
    pub const FAR: u32 = 5;
    pub const PLANE: u32 = 6;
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
const PLAIN: [(&str, &str); 14] = [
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
    ("transform-style", "flat"),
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

/// Those beside `PLAIN` that css-will-change-1 §3 has make one as `will-change` names them, in Chrome 159, which leaves out `z-index`.
const CHANGES: [&str; 11] = [
    "contain",
    "mask",
    "offset",
    "offset-position",
    "opacity",
    "position",
    "-webkit-filter",
    "-webkit-mask",
    "-webkit-mask-box-image",
    "-webkit-mask-image",
    "-webkit-transform",
];

/// Whether `will-change` names one that `is` one of these.
pub fn will_change(store: &Store, style: &Style, is: impl Fn(&str) -> bool) -> bool {
    let named = |item: &Item| match item {
        Item::Ident(name) => is(&store.text(*name).to_string().to_ascii_lowercase()),
        _ => false,
    };
    style.named("will-change").items().iter().any(named)
}

fn will_stack(store: &Store, style: &Style) -> bool {
    let is = |name: &str| PLAIN.iter().any(|(of, _)| *of == name) || CHANGES.contains(&name);
    will_change(store, style, is)
}

/// Whether an inline box is painted by itself and not as a part of its lines: CSS 2 §9.9.1, with what else has it in Chrome 159. No
/// transform and no containment applies to one, so what makes a stacking context by these alone makes none here.
pub fn is_apart(store: &Store, style: &Style, position: Position) -> bool {
    const APART: [&str; 7] = [
        "backdrop-filter",
        "clip-path",
        "filter",
        "isolation",
        "mask-image",
        "mix-blend-mode",
        "view-transition-name",
    ];
    let own = PLAIN.iter().filter(|(name, _)| APART.contains(name));
    let mut own = own.map(|(name, none)| !is(style.named(name), none));
    let will = |name: &str| matches!(name, "opacity" | "filter" | "backdrop-filter");
    position != Position::Static
        || opacity(style) < 1.0
        || own.any(|is_one| is_one)
        || will_change(store, style, will)
}

/// css-contain-2 §3.3 Layout Containment and §3.4 Paint Containment.
fn is_contained(style: &Style) -> bool {
    let keywords = &Grammar::get().keywords;
    let contains = |item: &Item| match item {
        Item::Keyword(own) => {
            matches!(
                keywords.name(*own),
                "strict" | "content" | "layout" | "paint"
            )
        }
        _ => false,
    };
    style.named("contain").items().iter().any(contains)
}

/// CSS 2 §9.9.1 Specifying the stack level: the level of the stacking context that a box makes, or none where it makes none.
pub fn stacks(store: &Store, style: &Style, is_positioned: bool, is_fixed: bool) -> Option<i32> {
    let is_plain = style.facts.ask(fact::PLAIN, || {
        PLAIN.iter().all(|(name, none)| is(style.named(name), none))
            && !is_contained(style)
            && !will_stack(store, style)
    });
    let level = level(style).filter(|_| is_positioned);
    // Residual (Web Animations 1 §5.6 "Side effects of animation"). Not covered: an element whose animation sets `opacity` stacks as long as that
    // is in effect, at the moment at which it is 1 too. The next diff builds: a mark on the style for what its animations set. Absence shows as:
    // a box that goes below one beside it for one frame, as its fade turns around.
    let stacks = !is_plain || is_fixed || opacity(style) < 1.0 || level.is_some();
    stacks.then_some(level.unwrap_or(0))
}

/// Whether a position alone makes a stacking context: css-position-3 §2.1.
pub fn is_out(position: Position) -> bool {
    matches!(position, Position::Fixed | Position::Sticky)
}

/// CSS 2 §11.2 `visibility`. What is in a box that is not seen may be.
pub fn is_visible(style: &Style) -> bool {
    is(style.named("visibility"), "visible")
}

/// Whether something of what is shown so may be drawn further from its box than this, in pixels.
fn goes_far(style: &Style) -> bool {
    const FAR: f64 = 1000.0;
    const ALL: [&str; 4] = [
        "box-shadow",
        "outline-offset",
        "outline-width",
        "text-shadow",
    ];
    let is_so = || {
        ALL.iter().any(|name| {
            let of = style.named(name);
            let all = Computed::lengths_of(of.values(), of.items(), 0.0);
            all.into_iter().any(|length| length.abs() > FAR)
        })
    };
    style.facts.ask(fact::FAR, is_so)
}

/// The same of what is in a box as well, for what stands in its lines.
pub(crate) fn shows_far(laid: Laid<'_>, of: ShownId) -> bool {
    let own = laid.boxes.shown(of);
    let kids = own.kids.iter().flatten().map(|kid| laid.boxes.shown(*kid));
    let mut all = std::iter::once(own)
        .chain(kids)
        .filter_map(|of| of.style.as_deref());
    all.any(goes_far)
}

/// Whether the box has a decoration of its own for the texts in it.
pub fn is_decorated(style: &Style) -> bool {
    let is_so = || !is(style.named("text-decoration-line"), "none");
    style.facts.ask(fact::DECORATED, is_so)
}
