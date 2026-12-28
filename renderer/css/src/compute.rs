//! css-cascade-5 §4.4 Computed Values: what a specified value comes to on an element, lengths in pixels, angles in degrees, times in
//! seconds, colours as numbers.
//!
//! Residual. Not covered: `ch` and `ic` along vertical lines, and `lh` of a height that is `normal`, which is the font's. The next diffs
//! build: how high a character is; and the height of a font's line beside its shares. Absence shows as: a box of so many `lh` that is off by a
//! pixel.

use crate::calc::{canonical, compute};
use crate::color::{NAMED, SYSTEM};
use crate::color_space::resolved;
use crate::containers::Size;
use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::numeric::{Measure, Unit};
use crate::scheme::Schemes;
use crate::style::Computed;
use crate::value::{Item, Values};
use renderer_base::Text;
use renderer_base::hash::Seeded;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use url::Base;

/// css-values-4 §6.1.1: what the units of a font are of its size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shares {
    pub ex: f64,
    pub cap: f64,
    pub ch: Wide,
    pub ic: Wide,
}

/// How wide a character is, in units of which an em has so many.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wide {
    pub units: u32,
    pub per_em: u32,
}

impl Wide {
    /// Of a font of this size, which FreeType cuts to 1/64 of a pixel, and a unit of it to 1/65536 of that.
    fn of(self, size: f64) -> f64 {
        let unit = ((size * 64.0).trunc() * 65536.0 / f64::from(self.per_em)).round();
        f64::from(self.units) * unit / (64.0 * 65536.0)
    }
}

/// Those of a font that says nothing.
impl Default for Shares {
    fn default() -> Shares {
        Shares {
            ex: 0.5,
            cap: 1.0,
            ch: Wide {
                units: 1,
                per_em: 2,
            },
            ic: Wide {
                units: 1,
                per_em: 1,
            },
        }
    }
}

/// The values by which the first font of a style is chosen, as `FACE` names them.
pub type Face = [Computed; 5];

pub const FACE: [&str; 5] = [
    "font-family",
    "font-weight",
    "font-style",
    "font-stretch",
    "font-variation-settings",
];

/// What is known of fonts, and which of them styles asked for that are not. Who measures them puts another table in its place, by which the
/// styles are made again.
#[derive(Default, Debug)]
pub struct Fonts {
    known: HashMap<Face, Shares, Seeded>,
    asked: Mutex<HashSet<Face, Seeded>>,
    is_old: AtomicBool,
}

impl PartialEq for Fonts {
    fn eq(&self, other: &Fonts) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Fonts {
    fn asks(&self) -> MutexGuard<'_, HashSet<Face, Seeded>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn shares(&self, face: Face) -> Shares {
        match self.known.get(&face) {
            Some(shares) => *shares,
            None => {
                self.asks().insert(face);
                Shares::default()
            }
        }
    }

    pub fn asked(&self) -> Vec<Face> {
        self.asks().iter().cloned().collect()
    }

    /// The table with these, which stands in the place of this one.
    pub fn with(&self, found: Vec<(Face, Shares)>) -> Fonts {
        self.is_old.store(true, Ordering::Relaxed);
        let mut known = self.known.clone();
        known.extend(found);
        Fonts {
            known,
            ..Fonts::default()
        }
    }

    /// Another table stands in its place.
    pub fn is_old(&self) -> bool {
        self.is_old.load(Ordering::Relaxed)
    }
}

/// What values ask outside of the style around.
#[derive(Clone, PartialEq, Debug)]
pub struct Environment {
    /// In CSS pixels.
    pub viewport: [f64; 2],
    /// How many pixels of the screen a CSS pixel is wide, but for what `zoom` says, and the part of that which is the screen's own: what is as
    /// large at any zoom goes by it.
    pub zoom: f64,
    pub scale: f64,
    pub quirks: bool,
    /// The sizes of `medium`, and of that for `monospace` alone.
    pub sizes: [f64; 2],
    /// What an address is relative to.
    pub base: Option<Arc<Base>>,
    pub fonts: Arc<Fonts>,
    pub schemes: Schemes,
}

impl Default for Environment {
    fn default() -> Environment {
        Environment {
            viewport: [1280.0, 720.0],
            zoom: 1.0,
            scale: 1.0,
            quirks: false,
            sizes: [16.0, 13.0],
            base: None,
            fonts: Arc::default(),
            schemes: Schemes::default(),
        }
    }
}

/// css-inline-3 §5.1: what `normal` is for a unit that asks, until a font says it.
pub const NORMAL_LINE: f64 = 1.15;

/// What relative units are relative to.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub environment: &'a Environment,
    /// Sizes and heights of lines in pixels, of the element and of the root.
    pub size: f64,
    pub line: f64,
    pub root_size: f64,
    pub root_line: f64,
    /// What is known of the fonts of the two.
    pub font: &'a dyn Fn() -> Shares,
    pub root_font: &'a dyn Fn() -> Shares,
    /// The colours are those of the dark scheme.
    pub dark: bool,
    /// The element's `Style::zoom`.
    pub zoom: f64,
    /// The element's place among its siblings from 1, and how many they are.
    pub place: &'a dyn Fn() -> (u32, u32),
    /// The sizes of the containers around it.
    pub containers: &'a dyn Fn() -> Size,
    /// Lines are vertical.
    pub vertical: bool,
    /// What a hundred percent are, where they are computed.
    pub whole: Option<f64>,
}

/// The longest length that Chrome 159 has.
const LONGEST: f64 = 33_554_432.0;

/// css-values-4 §10.13: what is no number is none, and what is endless as much as a single float holds.
fn finite(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(f64::from(f32::MIN), f64::from(f32::MAX))
    }
}

fn bounded(length: f64) -> f64 {
    if length.is_nan() {
        0.0
    } else {
        length.clamp(-LONGEST, LONGEST)
    }
}

impl Context<'_> {
    /// That of a value that stands on no element.
    pub fn outside(environment: &Environment) -> Context<'_> {
        let size = environment.sizes[0];
        Context {
            environment,
            size,
            line: size * NORMAL_LINE,
            root_size: size,
            root_line: size * NORMAL_LINE,
            font: &Shares::default,
            root_font: &Shares::default,
            dark: false,
            zoom: environment.zoom,
            place: &|| (1, 1),
            containers: &|| [None; 2],
            vertical: false,
            whole: None,
        }
    }

    /// css-values-4 §6: the length in pixels.
    pub fn length(&self, value: f64, unit: Unit) -> Option<f64> {
        use Unit::{Cqb, Cqh, Cqi, Cqmax, Cqmin, Cqw};
        if let Cqw | Cqh | Cqi | Cqb | Cqmin | Cqmax = unit {
            // css-conditional-5 §7 Container Relative Lengths: without a container it is the small viewport size.
            let found = (self.containers)();
            let [width, height] =
                [0, 1].map(|axis| found[axis].unwrap_or(self.environment.viewport[axis]));
            let one = match unit {
                Cqw | Cqi => width,
                Cqh | Cqb => height,
                Cqmin => width.min(height),
                _ => width.max(height),
            };
            return Some(value * one / 100.0);
        }
        let [width, height] = self.environment.viewport;
        let (inline, block) = match self.vertical {
            true => (height, width),
            false => (width, height),
        };
        let one = match unit {
            Unit::Em => self.size,
            Unit::Rem => self.root_size,
            Unit::Ex => self.size * (self.font)().ex,
            Unit::Ch => (self.font)().ch.of(self.size),
            Unit::Cap => self.size * (self.font)().cap,
            Unit::Ic => (self.font)().ic.of(self.size),
            Unit::Rex => self.root_size * (self.root_font)().ex,
            Unit::Rch => (self.root_font)().ch.of(self.root_size),
            Unit::Rcap => self.root_size * (self.root_font)().cap,
            Unit::Ric => (self.root_font)().ic.of(self.root_size),
            Unit::Lh => self.line,
            Unit::Rlh => self.root_line,
            Unit::Vw | Unit::Svw | Unit::Lvw | Unit::Dvw => width / 100.0,
            Unit::Vh | Unit::Svh | Unit::Lvh | Unit::Dvh => height / 100.0,
            Unit::Vi | Unit::Svi | Unit::Lvi | Unit::Dvi => inline / 100.0,
            Unit::Vb | Unit::Svb | Unit::Lvb | Unit::Dvb => block / 100.0,
            Unit::Vmin | Unit::Svmin | Unit::Lvmin | Unit::Dvmin => width.min(height) / 100.0,
            Unit::Vmax | Unit::Svmax | Unit::Lvmax | Unit::Dvmax => width.max(height) / 100.0,
            Unit::Percent => self.whole? / 100.0,
            unit => {
                return unit
                    .canonical()
                    .filter(|of| of.0 == Unit::Px)
                    .map(|of| value * of.1);
            }
        };
        Some(value * one)
    }

    fn number(&self, value: f64, unit: Unit) -> (f64, Unit) {
        match self.length(value, unit) {
            Some(value) => (bounded(value), Unit::Px),
            None if unit.canonical().is_some() => canonical(value, unit),
            None => (value, unit),
        }
    }
}

/// What the computed values of a longhand are, by its syntax and by its name.
#[derive(Clone, Copy, Default)]
struct Holds {
    /// The names of colours are colours.
    colors: bool,
    /// A calculation is no less than zero, and no more than one.
    positive: bool,
    share: bool,
    /// A calculation is rounded.
    whole: bool,
    /// Each calculation in it is within that, and not one alone which is the whole value.
    each: bool,
    /// SVG 2 §2.1: a number is one of pixels.
    pixels: bool,
}

const PIXELS: [&str; 11] = [
    "baseline-shift",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-width",
    "x",
    "y",
];

fn holds(longhand: u16) -> Holds {
    static ALL: OnceLock<Vec<Holds>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        const POSITIVE: &str = "[0,";
        let types = crate::types::TYPES.iter();
        let types = types.filter(|(_, syntax)| syntax.contains(POSITIVE));
        let types: Vec<String> = types.map(|(name, _)| format!("<{name}>")).collect();
        let of = |one: &crate::properties::Longhand| Holds {
            positive: one.syntax.contains(POSITIVE)
                || one.name.starts_with("grid-auto-")
                || one.name.starts_with("grid-template-")
                || types.iter().any(|name| one.syntax.contains(name)),
            share: one.syntax.contains("alpha-value")
                || matches!(
                    one.name,
                    "fill-opacity"
                        | "flood-opacity"
                        | "opacity"
                        | "shape-image-threshold"
                        | "stop-opacity"
                        | "stroke-opacity"
                ),
            whole: ["<integer", "<grid-line>"]
                .iter()
                .any(|own| one.syntax.contains(own)),
            each: one.name.starts_with("grid-"),
            pixels: PIXELS.contains(&one.name),
            colors: [
                "color", "image", "shadow", "paint", "filter", "mask", "reflect",
            ]
            .iter()
            .any(|word| one.syntax.contains(word)),
        };
        crate::properties::LONGHANDS.iter().map(of).collect()
    });
    all[usize::from(longhand)]
}

impl Holds {
    fn within(self, value: f64) -> f64 {
        let value = if self.whole {
            (value + 0.5)
                .floor()
                .clamp(f64::from(i32::MIN), f64::from(i32::MAX))
        } else {
            value
        };
        let value = if self.positive { value.max(0.0) } else { value };
        if self.share {
            value.clamp(0.0, 1.0)
        } else {
            value
        }
    }
}

/// The colour that a keyword names, but for `currentcolor`, in the light scheme or in the dark one.
pub fn color_of(keyword: Keyword, is_dark: bool) -> Option<[u8; 4]> {
    static ALL: OnceLock<[Vec<Option<[u8; 4]>>; 2]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        [0, 1].map(|scheme| {
            let keywords = &Grammar::get().keywords;
            let mut all = Vec::new();
            let mut put = |name: &str, color: u32| {
                if let Some(keyword) = keywords.find(name) {
                    let at = usize::from(keyword.0);
                    if all.len() <= at {
                        all.resize(at + 1, None);
                    }
                    all[at] = Some(color.to_be_bytes());
                }
            };
            for (name, color) in NAMED {
                put(name, *color);
            }
            put(
                "-webkit-focus-ring-color",
                [0x1010_10FF, 0xEEEE_EEFF][scheme],
            );
            for name in SYSTEM {
                if let Some(both) = system(name) {
                    put(name, both[scheme]);
                }
            }
            all
        })
    });
    let own = &all[usize::from(is_dark)];
    own.get(usize::from(keyword.0)).copied().flatten()
}

/// css-color-4 §6.2 System Colors, as Chrome 159 has them on Linux in the light scheme and in the dark one: css-color-adjust-1 §2.4.
fn system(name: &str) -> Option<[u32; 2]> {
    Some(match name {
        "transparent" => [0; 2],
        "accentcolor" => [0x0075_FFFF; 2],
        "accentcolortext" | "highlighttext" => [0xFFFF_FFFF; 2],
        "activetext" => [0xFF00_00FF; 2],
        "-webkit-activelink" => [0xFF00_00FF, 0xFF9E_9EFF],
        "linktext" | "-webkit-link" => [0x0000_EEFF, 0x9E9E_FFFF],
        "visitedtext" => [0x551A_8BFF, 0xD0AD_F0FF],
        "buttonborder" | "buttontext" | "canvastext" | "fieldtext" | "captiontext" | "infotext"
        | "menutext" | "windowtext" | "activeborder" | "inactiveborder" | "threeddarkshadow"
        | "threedhighlight" | "threedlightshadow" | "threedshadow" | "windowframe" => {
            [0x0000_00FF, 0xFFFF_FFFF]
        }
        "canvas" | "activecaption" | "appworkspace" | "background" | "inactivecaption"
        | "infobackground" | "menu" | "scrollbar" | "window" => [0xFFFF_FFFF, 0x1212_12FF],
        "field" => [0xFFFF_FFFF, 0x3B3B_3BFF],
        "buttonface" | "buttonhighlight" | "buttonshadow" | "threedface" => {
            [0xEFEF_EFFF, 0x6B6B_6BFF]
        }
        "graytext" | "inactivecaptiontext" => [0x8080_80FF; 2],
        "highlight" => [0x0041_C6CC; 2],
        "selecteditem" => [0x1967_D2FF, 0x99C8_FFFF],
        "selecteditemtext" => [0xFFFF_FFFF, 0x3B3B_3BFF],
        "mark" => [0xFFFF_00FF; 2],
        "marktext" => [0x0000_00FF; 2],
        _ => return None,
    })
}

/// A part of a calculation: sums of one number for each unit, or what holds a function that waits for layout.
enum Part {
    Sum(Vec<(Unit, f64)>),
    Items(Vec<Item>),
    /// What is divided by, a number of a unit, as one over it.
    Over(Unit, f64),
    Word(Keyword),
}

impl Part {
    fn plain(&self) -> Option<f64> {
        match self {
            Part::Sum(terms) => match terms[..] {
                [(Unit::Number, value)] => Some(value),
                _ => None,
            },
            _ => None,
        }
    }

    /// The items as an operand.
    fn items(self, to: &mut Values) -> Vec<Item> {
        match self {
            Part::Sum(terms) => {
                let mut items = Vec::new();
                if terms.len() > 1 {
                    items.push(Item::Sum(terms.len() as u32));
                }
                items.extend(terms.iter().map(|(unit, value)| to.numeric(*value, *unit)));
                items
            }
            Part::Items(items) => items,
            Part::Over(unit, value) => vec![Item::Invert, to.numeric(1.0 / value, unit)],
            Part::Word(word) => vec![Item::Keyword(word)],
        }
    }
}

/// A value being computed.
pub struct Computing<'a> {
    pub context: &'a Context<'a>,
    pub from: &'a Values,
    pub to: Values,
    /// What `currentcolor` is, where it is asked.
    pub current: Option<&'a Computed>,
    /// css-anchor-position-1 §3.3: the value asks an anchor that there is not, and has nothing else.
    pub is_invalid: bool,
    /// What addresses are relative to; none where they stay as they are.
    pub base: Option<&'a Base>,
}

impl Computed {
    /// The value where `currentcolor` is known. A mix that waited for it comes to a colour.
    pub fn with_current(&self, current: &Computed) -> Computed {
        let environment = Environment::default();
        let mut computing = Computing {
            context: &Context::outside(&environment),
            from: self.values(),
            to: Values::default(),
            current: Some(current),
            is_invalid: false,
            base: None,
        };
        let items = computing.of_a_type(self.items());
        let mut values = computing.to;
        values.items = items;
        Computed::of(values)
    }

    /// How long a calculation is where a hundred percent are so many pixels.
    pub fn length_in(&self, whole: f64) -> f64 {
        Computed::length_of(self.values(), self.items(), whole)
    }

    /// The same for a part of a value.
    pub fn length_of(values: &Values, items: &[Item], whole: f64) -> f64 {
        let all = Computed::lengths_of(values, items, whole);
        all.first().copied().unwrap_or(0.0)
    }

    /// The same for each length of a list.
    pub fn lengths_of(values: &Values, items: &[Item], whole: f64) -> Vec<f64> {
        let environment = Environment::default();
        let context = Context {
            whole: Some(whole),
            ..Context::outside(&environment)
        };
        let mut computing = Computing {
            context: &context,
            from: values,
            to: Values::default(),
            current: None,
            is_invalid: false,
            base: None,
        };
        let items = computing.held(Holds::default(), items);
        let numbers = items.iter().map(|item| computing.to.number(*item));
        let length = |number: Option<(f64, Unit)>| match number {
            Some((percent, Unit::Percent)) => percent / 100.0 * whole,
            Some((length, _)) => length,
            None => 0.0,
        };
        numbers.map(length).collect()
    }
}

impl Computing<'_> {
    /// The items as they are computed, for a longhand.
    pub fn items(&mut self, longhand: u16, items: &[Item]) -> Vec<Item> {
        self.held(holds(longhand), items)
    }

    /// The items of a value that is of a type and of no longhand.
    pub fn of_a_type(&mut self, items: &[Item]) -> Vec<Item> {
        let holds = Holds {
            colors: true,
            ..Holds::default()
        };
        self.held(holds, items)
    }

    fn held(&mut self, holds: Holds, items: &[Item]) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::with_capacity(items.len());
        // What is open: where it ends here, and its place there.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let span = Grammar::get().keywords.find("span");
        let spans = holds.whole
            && holds.each
            && span.is_some_and(|span| items.contains(&Item::Keyword(span)));
        let mut at = 0;
        loop {
            while let Some((_, place)) = open.pop_if(|(end, _)| *end == at) {
                let len = (out.len() - place - 1) as u32;
                match &mut out[place] {
                    Item::Function(_, own) | Item::Names(own) => *own = len,
                    item => unreachable!("{item:?} holds nothing"),
                }
                if let Item::Function(function, _) = out[place] {
                    let arguments = out.split_off(place + 1);
                    let dark = self.context.dark;
                    let is_color = |(_, place): &(usize, usize)| matches!(out[*place], Item::Function(name, _) if crate::color::is_of_colors(name));
                    let within = open.iter().any(is_color);
                    let to = &mut self.to;
                    let items = crate::color::simplified(function, &arguments, to, within)
                        .or_else(|| resolved(function, &arguments, to, dark));
                    match items.as_deref() {
                        Some([Item::Function(kw::SRGB, _), color @ ..]) if !within => {
                            out[place] = Item::Color(crate::color::rounded(color, to));
                        }
                        Some(items) => {
                            out.truncate(place);
                            out.extend(items);
                        }
                        None => out.extend(arguments),
                    }
                }
            }
            let Some(item) = items.get(at).copied() else {
                debug_assert!(open.is_empty(), "a function holds as many items as it says");
                break;
            };
            let behind = crate::value_text::behind(items, at);
            let of_color = |(_, place): &(usize, usize)| matches!(out[*place], Item::Function(name, _) if crate::color::is_of_colors(name));
            let within =
                matches!(item, Item::Calc(_) | Item::Function(..)) && open.iter().any(of_color);
            match item {
                Item::Calc(_) => {
                    let mut part = self.calculation(&items[at..behind], within);
                    if let Part::Sum(terms) = &mut part {
                        terms
                            .iter_mut()
                            .for_each(|(_, value)| *value = finite(*value));
                        if holds.share
                            && let [(unit @ Unit::Percent, value)] = &mut terms[..]
                        {
                            (*unit, *value) = (Unit::Number, *value / 100.0);
                        }
                        let lengths = terms.iter_mut().filter(|(unit, _)| *unit == Unit::Px);
                        lengths.for_each(|(_, value)| *value = bounded(*value));
                    }
                    if let Part::Sum(terms) = &mut part
                        && let [(_, value)] = &mut terms[..]
                        && (holds.each || behind == items.len() && out.is_empty())
                    {
                        *value = holds.within(*value);
                        // css-grid-2 §8.3: "span <integer [1,∞]>".
                        if spans {
                            *value = value.max(1.0);
                        }
                    }
                    if holds.pixels
                        && let Part::Sum(terms) = &mut part
                        && let [(unit @ Unit::Number, _)] = &mut terms[..]
                    {
                        *unit = Unit::Px;
                    }
                    let part = part.items(&mut self.to);
                    if part.len() > 1 && !matches!(part[0], Item::Function(..)) {
                        out.push(Item::Calc(part.len() as u32));
                    }
                    out.extend(part);
                    at = behind;
                    continue;
                }
                Item::Function(call, _) if (kw::MIN..=kw::ANCHOR_SIZE).contains(&call) => {
                    let mut part = self.calculation(&items[at..behind], within);
                    if let Part::Sum(terms) = &mut part {
                        terms
                            .iter_mut()
                            .for_each(|(_, value)| *value = finite(*value));
                    }
                    out.extend(part.items(&mut self.to));
                    at = behind;
                    continue;
                }
                Item::Function(..) | Item::Names(_) => {
                    open.push((behind, out.len()));
                    out.push(item);
                }
                Item::Numeric(unit, ..) | Item::Wide(unit, _) => {
                    let one = match unit {
                        Unit::Number | Unit::Percent if holds.share && items.len() == 1 => {
                            let (value, _) = self.from.number(item).expect("it is a number");
                            let whole = if unit == Unit::Percent { 100.0 } else { 1.0 };
                            self.to.numeric(holds.within(value / whole), Unit::Number)
                        }
                        Unit::Number | Unit::Integer if holds.pixels => {
                            let (value, _) = self.from.number(item).expect("it is a number");
                            self.to.numeric(value, Unit::Px)
                        }
                        Unit::Px if matches!(item, Item::Wide(..) | Item::Numeric(_, 2.., _)) => {
                            let (value, _) = self.from.number(item).expect("it is a number");
                            self.to.numeric(bounded(value), Unit::Px)
                        }
                        Unit::Number
                        | Unit::Integer
                        | Unit::Px
                        | Unit::Fr
                        | Unit::Deg
                        | Unit::S => self.copy(item),
                        Unit::Percent if self.context.whole.is_none() => self.copy(item),
                        _ => {
                            let (value, unit) = self.from.number(item).expect("it is a number");
                            let (value, unit) = self.context.number(value, unit);
                            self.to.numeric(value, unit)
                        }
                    };
                    out.push(one);
                }
                Item::Keyword(kw::CURRENTCOLOR) if self.current.is_some() => {
                    let current = self.current.expect("it was just seen");
                    out.extend(self.to.copy(current.values(), current.items()));
                }
                Item::Keyword(word) if holds.colors => {
                    let own = color_of(word, self.context.dark);
                    out.push(own.map_or(item, Item::Color));
                }
                Item::Url(text) => {
                    let text = &self.from.texts[text as usize];
                    let whole = self.absolute(text);
                    let text = whole.unwrap_or_else(|| text.clone());
                    out.push(Item::Url(self.to.text(text)));
                }
                item => out.push(self.copy(item)),
            }
            at += 1;
        }
        out
    }

    /// css-values-4 §4.5: the address from its base on. One that is a fragment alone is of the document that it stands in.
    fn absolute(&self, address: &Text) -> Option<Text> {
        let base = self.base?;
        let address = address.to_string();
        if address.starts_with('#') || address.is_empty() {
            return None;
        }
        let url = base.parse(&address)?;
        Some(Text::from(url.as_str()))
    }

    fn copy(&mut self, item: Item) -> Item {
        self.to.copy(self.from, &[item])[0]
    }

    /// css-values-4 §10.10.1 Simplification, with every length known. The parts stand behind what they are of, so from behind they are
    /// there when it is met.
    ///
    /// `within`: it is a part of a colour, whose percentages are shares of something known.
    fn calculation(&mut self, items: &[Item], within: bool) -> Part {
        let mut stack: Vec<Part> = Vec::new();
        for (at, item) in items.iter().enumerate().rev() {
            let mut take = |count: usize| stack.split_off(stack.len() - count);
            let part =
                match *item {
                    Item::Calc(_) => continue,
                    Item::Keyword(word) => Part::Word(word),
                    Item::Sum(count) => {
                        let mut terms: Vec<(Unit, f64)> = Vec::new();
                        let mut others = Vec::new();
                        for part in take(count as usize).into_iter().rev() {
                            match part {
                                Part::Sum(more) => more.into_iter().for_each(|(unit, value)| {
                                    match terms.iter_mut().find(|(own, _)| *own == unit) {
                                        Some(term) => term.1 += value,
                                        None => terms.push((unit, value)),
                                    }
                                }),
                                part => others.push(part.items(&mut self.to)),
                            }
                        }
                        // §10.12: a number, a percentage, and the units by their names.
                        terms.sort_by_key(|(unit, _)| *unit);
                        if others.is_empty() {
                            Part::Sum(terms)
                        } else {
                            let count = terms.len() + others.len();
                            let numbers = terms
                                .iter()
                                .map(|(unit, value)| self.to.numeric(*value, *unit));
                            let mut items: Vec<Item> = numbers.collect();
                            items.extend(others.concat());
                            if count > 1 {
                                items.insert(0, Item::Sum(count as u32));
                            }
                            Part::Items(items)
                        }
                    }
                    Item::Product(count) => {
                        let mut factor = 1.0;
                        let mut others: Vec<Part> = Vec::new();
                        for part in take(count as usize).into_iter().rev() {
                            match part.plain() {
                                Some(value) => factor *= value,
                                None => others.push(part),
                            }
                        }
                        // css-values-4 §10.9: a unit above and below is none.
                        while let Some(at) = others
                            .iter()
                            .position(|part| matches!(part, Part::Over(..)))
                        {
                            let Part::Over(unit, below) = others[at] else {
                                unreachable!("it was just found");
                            };
                            let above = others.iter().position(|part| match part {
                                Part::Sum(terms) => matches!(terms[..], [(own, _)] if own == unit),
                                _ => false,
                            });
                            let Some(above) = above else { break };
                            if let Part::Sum(terms) = &others[above] {
                                factor *= terms[0].1 * below;
                            }
                            others.remove(at.max(above));
                            others.remove(at.min(above));
                        }
                        match (others.pop(), others.is_empty()) {
                            (None, _) => Part::Sum(vec![(Unit::Number, factor)]),
                            (Some(Part::Sum(terms)), true) => Part::Sum(
                                terms.iter().map(|(unit, v)| (*unit, v * factor)).collect(),
                            ),
                            (Some(last), _) => {
                                others.push(last);
                                let mut items = vec![self.to.numeric(factor, Unit::Number)];
                                let count = others.len() + 1;
                                for other in others {
                                    items.extend(other.items(&mut self.to));
                                }
                                items.insert(0, Item::Product(count as u32));
                                Part::Items(items)
                            }
                        }
                    }
                    Item::Negate => match take(1).remove(0) {
                        Part::Sum(terms) => {
                            Part::Sum(terms.iter().map(|(unit, value)| (*unit, -value)).collect())
                        }
                        part => {
                            let mut items = part.items(&mut self.to);
                            items.insert(0, Item::Negate);
                            Part::Items(items)
                        }
                    },
                    Item::Invert => match take(1).remove(0) {
                        Part::Sum(terms) if terms.len() == 1 => match terms[0] {
                            (Unit::Number, value) => Part::Sum(vec![(Unit::Number, 1.0 / value)]),
                            (unit, value) => Part::Over(unit, 1.0 / value),
                        },
                        part => {
                            let mut items = part.items(&mut self.to);
                            items.insert(0, Item::Invert);
                            Part::Items(items)
                        }
                    },
                    Item::Function(call, len) => {
                        let mut count = 0;
                        let mut next = at + 1;
                        while next < at + 1 + len as usize {
                            next = crate::value_text::behind(items, next);
                            count += 1;
                        }
                        let arguments = take(count);
                        self.function(call, arguments, within)
                    }
                    item => {
                        let (value, unit) = match self.from.number(item) {
                            Some((value, unit)) => self.context.number(value, unit),
                            None => {
                                stack.push(Part::Items(vec![self.copy(item)]));
                                continue;
                            }
                        };
                        let unit = if unit == Unit::Integer {
                            Unit::Number
                        } else {
                            unit
                        };
                        Part::Sum(vec![(unit, value)])
                    }
                };
            stack.push(part);
        }
        stack.pop().expect("a calculation comes to something")
    }

    /// The arguments stand from the last to the first.
    fn function(&mut self, call: Keyword, arguments: Vec<Part>, within: bool) -> Part {
        match call {
            kw::SIBLING_INDEX | kw::SIBLING_COUNT => {
                let (index, count) = (self.context.place)();
                let value = if call == kw::SIBLING_INDEX {
                    index
                } else {
                    count
                };
                return Part::Sum(vec![(Unit::Number, value.into())]);
            }
            // The fallback stands behind the comma, which is no part of its own.
            kw::ANCHOR | kw::ANCHOR_SIZE => {
                let last = arguments.into_iter().next();
                let last = last.filter(|part| match part {
                    Part::Sum(_) => true,
                    Part::Items(items) => !matches!(items[..], [Item::Ident(_)]),
                    Part::Word(_) | Part::Over(..) => false,
                });
                self.is_invalid |= last.is_none();
                return last.unwrap_or(Part::Sum(vec![(Unit::Px, 0.0)]));
            }
            _ => {}
        }
        let (mut strategy, mut unit, mut numbers) = (None, None, Vec::new());
        let mut all = true;
        for part in arguments.iter().rev() {
            match part {
                Part::Word(word) if (kw::NEAREST..=kw::TO_ZERO).contains(word) => {
                    strategy = Some(*word);
                }
                Part::Sum(terms) if terms.len() == 1 => {
                    let of = terms[0].0;
                    all &= *unit.get_or_insert(of) == of && (within || of != Unit::Percent);
                    numbers.push(terms[0].1);
                }
                _ => all = false,
            }
        }
        if all
            && let Some(unit) = unit
            && let Some(value) = compute(call, strategy, &numbers, unit)
        {
            return Part::Sum(vec![(crate::calc::unit_after(call, unit), value)]);
        }
        let mut items = vec![Item::Function(call, 0)];
        for part in arguments.into_iter().rev() {
            items.extend(part.items(&mut self.to));
        }
        items[0] = Item::Function(call, items.len() as u32 - 1);
        Part::Items(items)
    }
}

/// Whether the unit is one of lengths.
pub fn is_length(unit: Unit) -> bool {
    unit.measure() == Measure::Length
}
