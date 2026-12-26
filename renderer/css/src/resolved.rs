//! cssom-1 §9 Resolved Values: what `getComputedStyle` says of a style, and of the box that layout gave the element.

use crate::cascade::{is_logical, logical};
use crate::compute::{Computing, Context, Environment};
use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::numeric::Unit;
use crate::properties::{LONGHANDS, Property};
use crate::shorthand_text::Longhands;
use crate::style::{Computed, Style};
use crate::styles::{Registry, variable};
use crate::transform::{Matrix, arguments};
use crate::value::{Item, Values};
use crate::value_text;
use renderer_content::store::Store;
use std::sync::{Arc, OnceLock};

/// What the style of an element has in the order in which Chrome 159 counts it: longhands, and a few shorthands that its table has as
/// one. Those that begin with a dash stand last.
pub fn names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let whole = [
            "-webkit-mask-box-image",
            "background-position",
            "contain-intrinsic-size",
            "font-variant",
            "mask-position",
            "text-decoration",
        ];
        let parts = ["background-position-x", "background-position-y", "page"];
        let longhands = LONGHANDS.iter().map(|longhand| longhand.name);
        let longhands = longhands.filter(|name| !SILENT.contains(name) && !parts.contains(name));
        let mut all: Vec<&str> = longhands.chain(whole).collect();
        all.sort_unstable_by_key(|name| (name.starts_with('-'), *name));
        all
    })
}

/// Those of which Chrome 159 says nothing.
const SILENT: [&str; 9] = [
    "-webkit-perspective-origin-x",
    "-webkit-perspective-origin-y",
    "-webkit-transform-origin-x",
    "-webkit-transform-origin-y",
    "-webkit-transform-origin-z",
    "all",
    "page-margin-safety",
    "page-orientation",
    "size",
];

/// §9: whether the value of the property is another one where the element has a box.
pub fn asks_for_box(name: &str) -> bool {
    let sizes = ["block-size", "height", "inline-size", "width"];
    let others = [
        "bottom",
        "grid",
        "grid-template",
        "grid-template-columns",
        "grid-template-rows",
        "left",
        "perspective-origin",
        "right",
        "top",
        "transform",
        "transform-origin",
    ];
    let begins = ["inset", "margin", "padding"];
    sizes.contains(&name)
        || others.contains(&name)
        || begins.iter().any(|begin| name.starts_with(begin)) && name != "margin-trim"
}

/// What layout found of an element's box, in pixels and from the top on.
#[derive(Clone, Debug)]
pub struct Used {
    /// Width and height, of what `box-sizing` says.
    pub size: [f64; 2],
    /// Those of the border box, which origins are shares of.
    pub whole: [f64; 2],
    pub margin: [f64; 4],
    pub padding: [f64; 4],
    /// None for one that stays `auto`.
    pub inset: Option<[Option<f64>; 4]>,
    /// The columns and the rows of a grid.
    pub tracks: Option<[Vec<Listed>; 2]>,
}

/// The names of a grid's line, and the size of the track behind it where there is one.
pub type Listed = (Vec<Arc<str>>, Option<f64>);

impl Used {
    /// The value of a longhand that a box decides.
    fn side(&self, name: &str) -> Option<f64> {
        let sides = ["top", "right", "bottom", "left"];
        let place = |of: &str| sides.iter().position(|side| *side == of);
        match name {
            "width" => Some(self.size[0]),
            "height" => Some(self.size[1]),
            _ => match name.split_once('-') {
                Some(("margin", side)) => Some(self.margin[place(side)?]),
                Some(("padding", side)) => Some(self.padding[place(side)?]),
                _ => self.inset?[place(name)?],
            },
        }
    }
}

/// A style that is asked by names.
pub struct Resolved<'a> {
    pub store: &'a Store,
    pub style: &'a Style,
    pub registered: &'a Registry,
    /// It is a flex or a grid item.
    pub is_item: bool,
    pub has_box: bool,
    /// None for a box in lines, for which `in_lines` is set, and where nothing was laid out.
    pub used: Option<Used>,
    pub in_lines: bool,
}

/// The value with each number as a single float, which Chrome 159 keeps: it decides the sixth digit that is written.
fn single(value: Computed) -> Computed {
    let long = |item: &Item| match item {
        Item::Numeric(unit, _, digits) => {
            *unit != Unit::Integer && digits.unsigned_abs() >= 1_000_000
        }
        Item::Wide(unit, _) => *unit != Unit::Integer,
        _ => false,
    };
    if !value.items().iter().any(long) {
        return value;
    }
    let mut values = Values::default();
    let mut items = values.copy(value.values(), value.items());
    for item in items.iter_mut().filter(|item| long(item)) {
        let (number, unit) = values.number(*item).expect("it is a number");
        *item = values.wide(f64::from(number as f32), unit);
    }
    values.items = items;
    Computed::of(values)
}

/// The parts of a list between its commas.
fn layers(items: &[Item]) -> Vec<&[Item]> {
    let (mut layers, mut start, mut at) = (Vec::new(), 0, 0);
    while at < items.len() {
        if items[at] == Item::Comma {
            layers.push(&items[start..at]);
            start = at + 1;
        }
        at = value_text::behind(items, at);
    }
    layers.push(&items[start..]);
    layers
}

impl Resolved<'_> {
    /// The text of a property, empty for one that there is not.
    pub fn text(&self, name: &str) -> Vec<u16> {
        if name.starts_with("--") {
            let style = self.style;
            let name = self.store.name(name);
            let value = variable(self.registered, &style.variables, &style.alone, name);
            return value.map_or(Vec::new(), |value| value.units().collect());
        }
        let Some(property) = Property::of(name) else {
            return Vec::new();
        };
        if SILENT.contains(&property.name()) {
            return Vec::new();
        }
        // The older name says what the newer one does.
        if name == "-webkit-border-image" && self.style.get(property.0).is(kw::NONE) {
            return self.text("border-image");
        }
        if property.longhand().is_some() {
            let value = single(self.value(property.0));
            return value_text::write(self.store, value.values(), value.items());
        }
        // As in Chrome 159: all that it sets, one behind the other.
        if name == "grid" {
            let all = ["template-rows", "template-columns", "template-areas"];
            let all = all
                .iter()
                .chain(&["auto-flow", "auto-rows", "auto-columns"]);
            let all: Vec<Vec<u16>> = all.map(|own| self.text(&format!("grid-{own}"))).collect();
            return all.join(&[0x20, 0x2F, 0x20][..]);
        }
        let mut values = Values::default();
        let mut all: Vec<Vec<Item>> = Vec::new();
        for longhand in property.longhands() {
            // The colour of a decoration is left out where it is the element's.
            let value = match name {
                "text-decoration" | "animation" => self.style.get(longhand).clone(),
                // Chrome 159 says what the box has only where the style says no tracks.
                "grid-template" if !self.style.get(longhand).is(kw::NONE) => {
                    self.style.get(longhand).clone()
                }
                _ => self.value(longhand),
            };
            let value = single(value);
            all.push(values.copy(value.values(), value.items()));
        }
        let items: Vec<&[Item]> = all.iter().map(|items| &items[..]).collect();
        let shorthand = property.shorthand().expect("it is no longhand");
        let text = Longhands {
            store: self.store,
            shorthand,
            values: &values,
            items,
            computed: true,
        };
        text.text().unwrap_or_default().encode_utf16().collect()
    }

    /// Whether what `text` says of an element with a box is not what its box has.
    pub fn needs_box(&self, name: &str) -> bool {
        let Some(property) = Property::of(name) else {
            return false;
        };
        let is_length = |longhand| {
            let value = self.value(longhand);
            matches!(value.items(), [item] if value.values().number(*item).is_some_and(|(_, unit)| unit == Unit::Px))
        };
        let begins = |of: &str| name.starts_with(of);
        if begins("margin") || begins("padding") {
            return self.used.is_none() && !property.longhands().into_iter().all(is_length);
        }
        let is_word = |of: &str, word: &str| {
            *self.style.named(of).items() == [Item::Keyword(self.word(word))]
        };
        if begins("inset") || matches!(name, "bottom" | "left" | "right" | "top") {
            let is_known = self.used.as_ref().is_some_and(|used| used.inset.is_some());
            return !is_known && !is_word("position", "static");
        }
        match name {
            _ if begins("grid") => {
                let is_grid = is_word("display", "grid") || is_word("display", "inline-grid");
                is_grid && self.used.as_ref().is_none_or(|used| used.tracks.is_none())
            }
            _ => self.used.is_none(),
        }
    }

    /// css-grid-2 §7.2.6.1 Resolved Value of a Standalone Track Listing.
    fn tracks(&self, tracks: &[Listed]) -> Computed {
        let mut values = Values::default();
        for (names, size) in tracks {
            if !names.is_empty() {
                values.items.push(Item::Names(names.len() as u32));
                let names = names.iter().map(|name| Item::Ident(self.store.name(name)));
                values.items.extend(names);
            }
            if let Some(size) = size {
                let size = values.numeric(*size, Unit::Px);
                values.items.push(size);
            }
        }
        if values.items.is_empty() {
            values.items.push(Item::Keyword(kw::NONE));
        }
        Computed::of(values)
    }

    /// The value of a longhand, a flow-relative one's that of the physical one that it is here.
    fn value(&self, longhand: u16) -> Computed {
        let mut longhand = longhand;
        if is_logical(longhand) {
            let pairs = logical(self.style.flow());
            let pair = pairs.iter().find(|(own, _)| *own == longhand);
            longhand = pair.expect("each has a physical one").1;
        }
        let value = self.style.get(longhand);
        let name = LONGHANDS[usize::from(longhand)].name;
        let mut values = Values::default();
        let auto = |value: &Computed| *value.items() == [Item::Keyword(self.word("auto"))];
        if let Some(side) = self.used.as_ref().and_then(|used| used.side(name)) {
            // A margin or a padding that says how long it is says so whatever the box has.
            let is_said = value.number().is_some_and(|of| of.1 == Unit::Px);
            if !(is_said && (name.starts_with("margin") || name.starts_with("padding"))) {
                values.items = vec![values.wide(side, Unit::Px)];
                return Computed::of(values);
            }
        }
        let axis = match name {
            "grid-template-columns" => Some(0),
            "grid-template-rows" => Some(1),
            _ => None,
        };
        let tracks = self.used.as_ref().and_then(|used| used.tracks.as_ref());
        if let Some((axis, tracks)) = axis.zip(tracks) {
            return self.tracks(&tracks[axis]);
        }
        match name {
            // css-sizing-3 §5.1: it says so of flex and grid items alone.
            "min-width" | "min-height" if auto(value) && !self.is_item => {
                values.items = vec![values.numeric(0.0, Unit::Px)];
            }
            "line-height" => match value.number() {
                Some((value, Unit::Number)) => {
                    let size = self.style.named("font-size").number();
                    let size = size.expect("a size is one of pixels").0;
                    values.items = vec![values.numeric(value * size, Unit::Px)];
                }
                _ => return value.clone(),
            },
            // web-animations-2: `auto` is written where the timeline is another one than the document's.
            "animation-duration"
                if value.items().contains(&Item::Keyword(self.word("auto")))
                    && auto(self.style.named("animation-timeline")) =>
            {
                let zero = Item::Numeric(Unit::S, 0, 0);
                let auto = Item::Keyword(self.word("auto"));
                values.items = values.copy(value.values(), value.items());
                let each = values.items.iter_mut().filter(|item| **item == auto);
                each.for_each(|item| *item = zero);
            }
            // css-masking-1 §7: there are as many layers as images.
            _ if name.starts_with("mask-") && name != "mask-type"
                || name.starts_with("-webkit-mask-position") =>
            {
                let count = layers(self.style.named("mask-image").items()).len();
                if layers(value.items()).len() == count {
                    return self.colored(value);
                }
                let items = values.copy(value.values(), value.items());
                let all = layers(&items).into_iter().cycle();
                values.items = all.take(count).collect::<Vec<_>>().join(&Item::Comma);
            }
            // css-transforms-1 §8: a matrix of a box, of which there is none here.
            "transform" if !self.has_box && !self.in_lines => {
                values.items = vec![Item::Keyword(kw::NONE)]
            }
            "transform" if self.used.is_some() || self.in_lines => {
                let size = self.used.as_ref().map_or([0.0; 2], |used| used.whole);
                let Some(matrix) = Matrix::of(value, size) else {
                    return value.clone();
                };
                let [x, y, _, shift] = matrix.0;
                let (name, numbers) = match matrix.is_plane() {
                    true => ("matrix", vec![x[0], x[1], y[0], y[1], shift[0], shift[1]]),
                    false => ("matrix3d", matrix.0.concat()),
                };
                values.items = vec![Item::Function(
                    self.word(name),
                    numbers.len() as u32 * 2 - 1,
                )];
                for (at, number) in numbers.into_iter().enumerate() {
                    if at > 0 {
                        values.items.push(Item::Comma);
                    }
                    // No number is written as less than nothing.
                    let number = values.wide(number + 0.0, Unit::Number);
                    values.items.push(number);
                }
            }
            // css-transforms-1 §4 and css-transforms-2 §5: shares are of the border box.
            "transform-origin" | "perspective-origin" if self.used.is_some() || self.in_lines => {
                let whole = self.used.as_ref().map_or([0.0; 2], |used| used.whole);
                let sides = arguments(value.values(), value.items());
                for (at, side) in sides.iter().enumerate() {
                    let mut side = side.length(whole.get(at).copied().unwrap_or_default());
                    // Chrome 159 has the second one in the units of layout.
                    if name == "perspective-origin" {
                        side = f64::from((side as f32 * 64.0).floor() / 64.0);
                    }
                    let side = values.wide(side, Unit::Px);
                    values.items.push(side);
                }
            }
            "caret-color" if auto(value) => return self.style.named("color").clone(),
            "offset-rotate" => {
                values.items = values.copy(value.values(), value.items());
                // The angle is always there, and half a turn in the place of `reverse`.
                let reverse = Item::Keyword(self.word("reverse"));
                let angle = values.items.last().and_then(|item| values.number(*item));
                let mut angle = angle.map_or(0.0, |(angle, _)| angle);
                let mut words = Vec::new();
                if values.items.contains(&reverse) {
                    angle += 180.0;
                }
                if values.items.contains(&reverse)
                    || values.items.contains(&Item::Keyword(self.word("auto")))
                {
                    words.push(Item::Keyword(self.word("auto")));
                }
                words.push(values.numeric(angle, Unit::Deg));
                values.items = words;
            }
            "text-emphasis-position" => {
                let right = Item::Keyword(self.word("right"));
                values.items = value
                    .items()
                    .iter()
                    .copied()
                    .filter(|item| *item != right)
                    .collect();
            }
            _ => return self.colored(value),
        }
        Computed::of(values)
    }

    fn word(&self, name: &str) -> Keyword {
        let word = Grammar::get().keywords.find(name);
        word.expect("it is in a syntax")
    }

    /// §9: a colour is a used value, so `currentcolor` is the colour that the element has.
    fn colored(&self, value: &Computed) -> Computed {
        let current = Item::Keyword(kw::CURRENTCOLOR);
        if !value.items().contains(&current) {
            return value.clone();
        }
        let color = self.style.named("color");
        // A mix that waited for it is known now.
        let environment = Environment::default();
        let context = Context {
            dark: crate::styles::is_dark(self.style.named("color-scheme")),
            ..Context::outside(&environment)
        };
        let mut computing = Computing {
            context: &context,
            from: value.values(),
            to: Values::default(),
            current: Some(color),
            is_invalid: false,
            base: None,
        };
        let items = computing.of_a_type(value.items());
        let mut values = computing.to;
        values.items = items;
        Computed::of(values)
    }
}
