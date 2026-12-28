//! What a style says of transitions and of animations: css-transitions-1 §2 and css-animations-1 §4, whose lists go by the names, each
//! repeated as often as there are names.

use crate::block::{self, Block, Of};
use crate::compute::{Computing, Context, Environment};
use crate::easing::Curve;
use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::numeric::Unit;
use crate::properties::{LONGHANDS, Property, longhand};
use crate::style::{Computed, Style};
use crate::value::{Item, Values};
use crate::value_text;
use renderer_base::Text;
use renderer_content::store::{Name, Store};
use renderer_dom::{Node, QName, Tree as _};
use renderer_heap::{Mem, Ref};
use std::sync::OnceLock;

/// How long something takes in milliseconds, and how it goes.
#[derive(Clone, PartialEq, Debug)]
pub struct Timing {
    pub duration: f64,
    pub delay: f64,
    pub easing: Vec<u16>,
}

/// One of the animations that a style names.
#[derive(Clone, PartialEq, Debug)]
pub struct Named {
    pub name: Vec<u16>,
    /// The duration is 0 for `auto`.
    pub timing: Timing,
    pub is_auto: bool,
    pub line: Line,
    /// Which part of the timeline it goes over.
    pub range: [Edge; 2],
    pub iterations: f64,
    pub direction: &'static str,
    pub fill: &'static str,
    pub is_paused: bool,
    pub composite: &'static str,
}

/// `animation-timeline`: css-animations-2 §2.2 "The animation-timeline property" with the notations of scroll-animations-1.
#[derive(Clone, PartialEq, Debug)]
pub enum Line {
    /// The time of the page.
    Document,
    None,
    Named(String),
    Scroll(Scroller, Axis),
    View(Axis, [Option<Offset>; 2]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scroller {
    Root,
    Nearest,
    Own,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    Block,
    Inline,
    X,
    Y,
}

/// So many pixels and percent.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Offset {
    pub pixels: f64,
    pub percent: f64,
}

/// `animation-range-start` or `-end`: a place in the timeline, or in a part of that by its name. Both are none for `normal`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Edge {
    pub part: Option<String>,
    pub at: Option<Offset>,
}

impl Axis {
    fn of(word: &str) -> Option<Axis> {
        Some(match word {
            "block" => Axis::Block,
            "inline" => Axis::Inline,
            "x" => Axis::X,
            "y" => Axis::Y,
            _ => return None,
        })
    }
}

impl Offset {
    /// Of a computed length or percentage.
    ///
    /// Residual. Not covered: one that is both and more than their sum, by `min()` and its like. The next diff builds: the calculation kept as it is,
    /// with the range that it is a share of. Absence shows as: a range that ends at `min(50%, 200px)` and goes to the end.
    fn of(text: &str) -> Option<Offset> {
        let text = text.trim();
        let mut all = Offset::default();
        let sum = text
            .strip_prefix("calc(")
            .and_then(|of| of.strip_suffix(')'));
        let mut sign = 1.0;
        for word in sum.unwrap_or(text).split_whitespace() {
            match word {
                "+" => sign = 1.0,
                "-" => sign = -1.0,
                "0" => {}
                word => {
                    if let Some(percent) = word.strip_suffix('%') {
                        all.percent += sign * percent.parse::<f64>().ok()?;
                    } else {
                        all.pixels += sign * word.strip_suffix("px")?.parse::<f64>().ok()?;
                    }
                }
            }
        }
        Some(all)
    }
}

/// The words of a text, each function with what is in it as one.
fn words(text: &str) -> Vec<&str> {
    let (mut all, mut from, mut depth) = (Vec::new(), 0, 0);
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ' ' if depth == 0 => {
                all.push(&text[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    all.push(&text[from..]);
    all.retain(|word| !word.is_empty());
    all
}

fn line(text: &str) -> Line {
    let inside = |name: &str| text.strip_prefix(name)?.strip_suffix(')');
    if let Some(inside) = inside("scroll(") {
        let (mut scroller, mut axis) = (Scroller::Nearest, Axis::Block);
        for word in words(inside) {
            match word {
                "root" => scroller = Scroller::Root,
                "self" => scroller = Scroller::Own,
                word => axis = Axis::of(word).unwrap_or(axis),
            }
        }
        return Line::Scroll(scroller, axis);
    }
    if let Some(inside) = inside("view(") {
        let mut axis = Axis::Block;
        let mut insets = String::new();
        for word in words(inside) {
            match Axis::of(word) {
                Some(own) => axis = own,
                None => insets = format!("{insets} {word}"),
            }
        }
        return Line::View(axis, inset(&insets));
    }
    match text {
        "auto" | "" => Line::Document,
        "none" => Line::None,
        name => Line::Named(name.to_owned()),
    }
}

/// `view-timeline-inset`: from the start and from the end, none of `auto`.
fn inset(text: &str) -> [Option<Offset>; 2] {
    let all: Vec<Option<Offset>> = words(text).into_iter().map(Offset::of).collect();
    match all[..] {
        [] => [None; 2],
        [one] => [one; 2],
        [first, last, ..] => [first, last],
    }
}

fn edge(text: &str) -> Edge {
    let mut edge = Edge::default();
    for word in words(text) {
        match Offset::of(word) {
            Some(at) => edge.at = Some(at),
            None if word != "normal" => edge.part = Some(word.to_owned()),
            None => {}
        }
    }
    edge
}

/// A timeline that an element declares: scroll-animations-1 §2.3 "Named Scroll Progress Timelines" and §3.4 "Named View Progress Timelines".
#[derive(Clone, PartialEq, Debug)]
pub enum Declared {
    Scroll(Axis),
    View(Axis, [Option<Offset>; 2]),
}

/// What an element declares by this name, a view before a scroll timeline.
pub fn declared(store: &Store, style: &Style, name: &str) -> Option<Declared> {
    let place = |property: &str| {
        let value = style.named(property);
        let is_it = |items: &&[Item]| written_part(store, value, items) == name;
        parts(value).iter().rposition(is_it)
    };
    let axis = |property: &str, at| Axis::of(word(style, property, at)).unwrap_or(Axis::Block);
    if let Some(at) = place("view-timeline-name") {
        let (value, items) = part(style, "view-timeline-inset", at);
        let insets = inset(&written_part(store, value, items));
        return Some(Declared::View(axis("view-timeline-axis", at), insets));
    }
    let at = place("scroll-timeline-name")?;
    Some(Declared::Scroll(axis("scroll-timeline-axis", at)))
}

/// Whether `timeline-scope` has what is in an element bring a name to all that is in it.
pub fn scopes(store: &Store, style: &Style, name: &str) -> bool {
    let value = style.named("timeline-scope");
    parts(value)
        .iter()
        .any(|items| written_part(store, value, items) == name)
}

fn written_part(store: &Store, value: &Computed, items: &[Item]) -> String {
    String::from_utf16_lossy(&value_text::write_exactly(store, value.values(), items))
}

/// The parts of a list, one behind each comma.
fn parts(value: &Computed) -> Vec<&[Item]> {
    let items = value.items();
    let (mut all, mut from, mut at) = (Vec::new(), 0, 0);
    while at < items.len() {
        if items[at] == Item::Comma {
            all.push(&items[from..at]);
            from = at + 1;
        }
        at = value_text::behind(items, at);
    }
    all.push(&items[from..]);
    all
}

fn part<'a>(style: &'a Style, name: &str, at: usize) -> (&'a Computed, &'a [Item]) {
    let value = style.named(name);
    let all = parts(value);
    (value, all[at % all.len()])
}

/// Seconds as milliseconds.
fn time(style: &Style, name: &str, at: usize) -> f64 {
    let (value, items) = part(style, name, at);
    let number = items.first().and_then(|item| value.values().number(*item));
    number.map_or(0.0, |(seconds, _)| seconds * 1000.0)
}

fn word(style: &Style, name: &str, at: usize) -> &'static str {
    match part(style, name, at).1 {
        [Item::Keyword(word)] => Grammar::get().keywords.name(*word),
        _ => "",
    }
}

fn timing(store: &Store, style: &Style, kind: &str, at: usize) -> Timing {
    let (value, items) = part(style, &format!("{kind}-timing-function"), at);
    Timing {
        duration: time(style, &format!("{kind}-duration"), at),
        delay: time(style, &format!("{kind}-delay"), at),
        easing: value_text::write_exactly(store, value.values(), items),
    }
}

/// The curve of an easing function that was written by the CSSOM.
pub fn curve(value: &Computed) -> Curve {
    Curve::of(value.values(), parts(value)[0])
}

pub(crate) fn is_name(of: Of) -> bool {
    static NAME: OnceLock<u16> = OnceLock::new();
    of == Of::Property(Property(*NAME.get_or_init(|| longhand("animation-name"))))
}

/// Whether a declaration of it may have something move.
pub(crate) fn is_of(of: Of) -> bool {
    static ALL: OnceLock<[Property; 3]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let names = ["animation-name", "transition-duration", "transition-delay"];
        names.map(|name| Property(longhand(name)))
    });
    matches!(of, Of::Property(property) if all.contains(&property))
}

/// Whether an element with the style may have a transition or an animation.
pub fn moves(style: &Style) -> bool {
    let is_none = |name: &str| style.named(name).is(kw::NONE);
    animates(style) || !is_none("transition-property") && lasts(style)
}

/// `display: none`.
pub fn is_none(style: &Style) -> bool {
    style.named("display").is(kw::NONE)
}

/// Whether what is in an element of this style has none itself. As in Chrome 159 a `g` that is not rendered keeps the styles of what is in it
/// (svg_g_element.cc, `SVGGElement::CreateLayoutObject`), and no other element does.
pub fn hides(store: &Store, mem: &Mem, r: Ref<Node>, style: &Style) -> bool {
    is_none(style) && mem.get(r).name() != QName::svg(store.name("g"))
}

pub fn animates(style: &Style) -> bool {
    !style.named("animation-name").is(kw::NONE)
}

/// css-transitions-1 §3 "combined duration", of any that it names.
fn lasts(style: &Style) -> bool {
    let is_zero = |name: &str| {
        let value = style.named(name);
        let numbers = value
            .items()
            .iter()
            .filter_map(|item| value.values().number(*item));
        numbers.into_iter().all(|(seconds, _)| seconds <= 0.0)
    };
    !is_zero("transition-duration") || !is_zero("transition-delay")
}

impl Timing {
    /// css-transitions-1 §3 "combined duration".
    pub fn combined(&self) -> f64 {
        self.duration.max(0.0) + self.delay
    }
}

/// An easing function as a script writes one, and its text as Chrome 159 has it computed, with all that its numbers say. None for what is
/// no such, or more than one.
pub fn read_easing(store: &Store, text: &Text) -> Option<(Curve, Vec<u16>)> {
    let text = Text::from(format!("animation-timing-function:{text}").as_str());
    let block = block::read(store, &text, false);
    let [declaration] = &block.declarations[..] else {
        return None;
    };
    let items = block.values.get(declaration.value);
    let is_one = !declaration.important
        && value_text::behind(items, 0) == items.len()
        && !matches!(items[0], Item::Tokens(_))
        && !matches!(items[0], Item::Keyword(word) if word < kw::DEFAULT);
    is_one.then(|| {
        let curve = Curve::of(&block.values, items);
        // As Chrome 159 has them computed.
        let text = match items {
            [Item::Keyword(word)] if name_of(*word) == "step-start" => written("steps(1, start)"),
            [Item::Keyword(word)] if name_of(*word) == "step-end" => written("steps(1)"),
            items => value_text::write_exactly(store, &block.values, items),
        };
        (curve, text)
    })
}

/// Such a text as the CSSOM writes it.
pub fn short_easing(store: &Store, text: &Text) -> Vec<u16> {
    let text = Text::from(format!("animation-timing-function:{text}").as_str());
    let block = block::read(store, &text, false);
    let declaration = block.declarations.first().expect("it was read before");
    value_text::write(store, &block.values, block.values.get(declaration.value))
}

fn name_of(word: Keyword) -> &'static str {
    Grammar::get().keywords.name(word)
}

fn written(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The offset of a keyframe that is a text: a number or a percentage, be it calculated.
pub fn read_offset(store: &Store, text: &Text) -> Option<f64> {
    let text = Text::from(format!("scale:{text}").as_str());
    let block = block::read(store, &text, false);
    let [declaration] = &block.declarations[..] else {
        return None;
    };
    let [item] = block.values.get(declaration.value) else {
        let environment = Environment::default();
        return numeric(&block, block.values.get(declaration.value), &environment);
    };
    match block.values.number(*item)? {
        (number, Unit::Percent) => Some(number / 100.0),
        (number, _) => Some(number),
    }
}

/// What a calculation without a length comes to.
fn numeric(block: &Block, items: &[Item], environment: &Environment) -> Option<f64> {
    let context = Context::outside(environment);
    let mut computing = Computing {
        context: &context,
        from: &block.values,
        to: Values::default(),
        current: None,
        is_invalid: false,
        base: None,
    };
    let items = computing.of_a_type(items);
    match items[..] {
        [item] => match computing.to.number(item)? {
            (number, Unit::Percent) => Some(number / 100.0),
            (number, _) => Some(number),
        },
        _ => None,
    }
}

/// css-transitions-1 §3 "matching transition-property value": how a longhand, or a custom property, goes from one value to another, and
/// whether one that turns at once does so as well. The last one that names it counts.
pub fn transition(store: &Store, style: &Style, of: Of) -> Option<(Timing, bool)> {
    let value = style.named("transition-property");
    let names = &Grammar::get().keywords;
    let is_it = |items: &&[Item]| {
        let name = match items {
            [Item::Keyword(word)] => names.name(*word).to_string(),
            [Item::Ident(name)] if of == Of::Custom(*name) => return true,
            [Item::Ident(name)] => store.text(*name).to_string().to_ascii_lowercase(),
            _ => return false,
        };
        if name == "all" {
            return matches!(of, Of::Property(_));
        }
        let property = Property::of(&name);
        matches!(of, Of::Property(at) if property.is_some_and(|of| of.longhands().contains(&at.0)))
    };
    let at = parts(value).iter().rposition(is_it)?;
    let timing = timing(store, style, "transition", at);
    let allows = word(style, "transition-behavior", at) == "allow-discrete";
    Some((timing, allows))
}

/// The custom properties that `transition-property` names. As in Chrome 159 `all` is none of them.
pub fn customs(store: &Store, style: &Style) -> Vec<Name> {
    let value = style.named("transition-property");
    let names = value.items().iter().filter_map(|item| match item {
        Item::Ident(name) if store.text(*name).to_string().starts_with("--") => Some(*name),
        _ => None,
    });
    names.collect()
}

/// Whether a transition may be of the longhand: css-transitions-1 §3, by what Chrome 159 changes over time.
pub fn may_change(longhand: u16) -> bool {
    crate::interpolate::is_animatable(LONGHANDS[usize::from(longhand)].name)
}

/// `animation-play-state`: whether the animation in each place rests.
pub fn rests(style: &Style) -> Vec<bool> {
    let all = parts(style.named("animation-play-state")).len();
    let is_paused = |at| word(style, "animation-play-state", at) == "paused";
    (0..all).map(is_paused).collect()
}

/// The longhands in the order in which Chrome 159 begins their transitions and tells of them. It is that of a table of its own and no
/// order of names, but for those that stand behind these.
pub fn in_order() -> &'static [u16] {
    const FIRST: [&str; 39] = [
        "color-scheme",
        "forced-color-adjust",
        "math-depth",
        "position",
        "vertical-align",
        "accent-color",
        "appearance",
        "color",
        "-webkit-border-horizontal-spacing",
        "font-family",
        "-webkit-border-vertical-spacing",
        "font-kerning",
        "visibility",
        "font-optical-sizing",
        "font-palette",
        "font-size",
        "font-size-adjust",
        "font-stretch",
        "font-style",
        "-webkit-line-clamp",
        "font-variant-caps",
        "-webkit-mask-position-x",
        "-webkit-mask-position-y",
        "-webkit-border-image",
        "font-weight",
        "-webkit-ruby-position",
        "text-rendering",
        "-webkit-text-fill-color",
        "-webkit-font-smoothing",
        "-webkit-locale",
        "-webkit-text-orientation",
        "-webkit-text-stroke-width",
        "-webkit-text-stroke-color",
        "zoom",
        "widows",
        "width",
        "word-spacing",
        "x",
        "z-index",
    ];
    static ALL: OnceLock<Vec<u16>> = OnceLock::new();
    ALL.get_or_init(|| {
        let first: Vec<u16> = FIRST.iter().map(|name| longhand(name)).collect();
        let others = (0..LONGHANDS.len() as u16).filter(|at| !first.contains(at));
        first.iter().copied().chain(others).collect()
    })
}

/// The animations of a style, in the order of `animation-name`, but for `none`.
pub fn animations(store: &Store, style: &Style) -> Vec<Named> {
    let names = style.named("animation-name");
    let one = |(at, items): (usize, &[Item])| {
        let name = match items {
            [Item::Ident(name)] => store.text(*name).units().collect(),
            [Item::String(text)] => names.values().texts[*text as usize].units().collect(),
            [Item::Keyword(word)] if *word != kw::NONE => {
                let name = Grammar::get().keywords.name(*word);
                name.encode_utf16().collect()
            }
            _ => return None,
        };
        let (value, count) = part(style, "animation-iteration-count", at);
        let count = count.first().and_then(|item| value.values().number(*item));
        let written = |name: &str| {
            let (value, items) = part(style, name, at);
            written_part(store, value, items)
        };
        Some(Named {
            name,
            timing: timing(store, style, "animation", at),
            is_auto: word(style, "animation-duration", at) == "auto",
            line: line(&written("animation-timeline")),
            range: ["animation-range-start", "animation-range-end"].map(|of| edge(&written(of))),
            iterations: count.map_or(f64::INFINITY, |(count, _)| count),
            direction: word(style, "animation-direction", at),
            fill: word(style, "animation-fill-mode", at),
            is_paused: word(style, "animation-play-state", at) == "paused",
            composite: word(style, "animation-composition", at),
        })
    };
    parts(names)
        .into_iter()
        .enumerate()
        .filter_map(one)
        .collect()
}
