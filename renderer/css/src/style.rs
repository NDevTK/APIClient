//! css-cascade-5 §4.4 Computed Values of all longhands of an element: rows of values that elements share. Two rows that say the same are
//! one, so two styles are the same where their rows are.

use crate::cascade::Flow;
use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::properties::{LONGHANDS, longhand};
use crate::value::{Item, Values};
use crate::variables::Variables;
use crate::zoom::Copy;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hash, Hasher};
use std::ops::Deref;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

/// A computed value.
#[derive(Clone, Debug)]
pub enum Computed {
    /// One item that names nothing.
    One(Item),
    /// All items that there are.
    Row(Arc<Values>),
}

impl Computed {
    /// All items of the values.
    pub fn of(values: Values) -> Computed {
        match values.items[..] {
            [Item::Wide(..) | Item::String(_) | Item::Url(_) | Item::Tokens(_)] => {}
            [item] => return Computed::One(item),
            _ => {}
        }
        Computed::Row(Arc::new(values))
    }

    pub fn items(&self) -> &[Item] {
        match self {
            Computed::One(item) => std::slice::from_ref(item),
            Computed::Row(values) => &values.items,
        }
    }

    /// What its items name.
    pub fn values(&self) -> &Values {
        static NONE: OnceLock<Values> = OnceLock::new();
        match self {
            Computed::One(_) => NONE.get_or_init(Values::default),
            Computed::Row(values) => values,
        }
    }

    pub fn is(&self, keyword: crate::keywords::Keyword) -> bool {
        matches!(self, Computed::One(Item::Keyword(own)) if *own == keyword)
    }

    /// The number that it is alone.
    pub fn number(&self) -> Option<(f64, crate::numeric::Unit)> {
        match self.items() {
            [item] => self.values().number(*item),
            _ => None,
        }
    }
}

impl PartialEq for Computed {
    fn eq(&self, other: &Computed) -> bool {
        match (self, other) {
            (Computed::One(a), Computed::One(b)) => a == b,
            (Computed::Row(a), Computed::Row(b)) => {
                let bits = |values: &Values| values.wide.iter().map(|n| n.to_bits()).collect();
                let same = |a: Vec<u64>, b: Vec<u64>| a == b;
                Arc::ptr_eq(a, b)
                    || a.items == b.items && a.texts == b.texts && same(bits(a), bits(b))
            }
            _ => false,
        }
    }
}

impl Eq for Computed {}

impl Hash for Computed {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.items().hash(state);
        if let Computed::Row(values) = self {
            values.wide.iter().for_each(|n| n.to_bits().hash(state));
            values.texts.hash(state);
        }
    }
}

/// The rows, so that what a page sets often together lies together: the inherited ones first.
const ROWS: &[&[&str]] = &[
    &[
        "font-*",
        "line-height",
        "-webkit-font-smoothing",
        "text-rendering",
        "text-size-adjust",
    ],
    &[
        "color",
        "direction",
        "text-*",
        "white-space-*",
        "letter-spacing",
        "word-*",
        "cursor",
        "visibility",
        "list-style-*",
    ],
    &["*"],
    &[
        "display",
        "position",
        "float",
        "clear",
        "top",
        "right",
        "bottom",
        "left",
        "width",
        "height",
        "min-*",
        "max-*",
        "margin-*",
        "padding-*",
        "box-sizing",
        "overflow-*",
        "z-index",
        "vertical-align",
        "opacity",
    ],
    &["border-*", "background-*", "box-shadow", "outline-*"],
    &[
        "align-*",
        "justify-*",
        "flex-*",
        "grid-*",
        "order",
        "row-*",
        "column-*",
        "text-*",
    ],
    &[
        "transition-*",
        "animation-*",
        "transform*",
        "translate",
        "scale",
        "rotate",
        "filter",
        "will-change",
    ],
    &["*"],
];

const INHERITED: usize = 3;
pub const COUNT: usize = ROWS.len();

/// Where a longhand's value stands: its row and its place there.
pub fn places() -> &'static [(u8, u16)] {
    static PLACES: OnceLock<Vec<(u8, u16)>> = OnceLock::new();
    PLACES.get_or_init(|| {
        let mut sizes = [0; COUNT];
        let place = |one: &crate::properties::Longhand| {
            let has = |pattern: &&str| match pattern.strip_suffix('*') {
                Some(start) => one.name.starts_with(start),
                None => one.name == *pattern,
            };
            let first = if one.inherited { 0 } else { INHERITED };
            let row = first
                + ROWS[first..]
                    .iter()
                    .position(|row| row.iter().any(has))
                    .expect("the last takes all");
            sizes[row] += 1;
            (row as u8, sizes[row] - 1)
        };
        LONGHANDS.iter().map(place).collect()
    })
}

/// The row of the font and the height of its lines, that of `color` and what else of a text places nothing, and that of borders and backgrounds.
const FONT: usize = 0;
const TEXT: usize = 1;
const EDGES: usize = 4;

pub fn is_inherited(row: usize) -> bool {
    row < INHERITED
}

/// The values of some longhands, which another in one place makes another row at the cost of that one.
#[derive(Clone, Default, Debug)]
pub struct Row {
    values: Vec<Computed>,
    /// What it is found by: the numbers of its values, each with its place, together.
    sum: u64,
    pub(crate) copy: Copy<Row>,
}

impl Row {
    fn number(place: usize, value: &Computed) -> u64 {
        static SEED: OnceLock<Seeded> = OnceLock::new();
        SEED.get_or_init(Seeded::default).hash_one((place, value))
    }

    pub(crate) fn set(&mut self, place: usize, value: Computed) {
        let was = std::mem::replace(&mut self.values[place], value);
        let now = Row::number(place, &self.values[place]);
        self.sum = (self.sum)
            .wrapping_sub(Row::number(place, &was))
            .wrapping_add(now);
        self.copy = Copy::default();
    }
}

impl From<Vec<Computed>> for Row {
    fn from(values: Vec<Computed>) -> Row {
        let numbers = values.iter().enumerate();
        let numbers = numbers.map(|(place, value)| Row::number(place, value));
        Row {
            sum: numbers.fold(0, u64::wrapping_add),
            values,
            copy: Copy::default(),
        }
    }
}

impl Deref for Row {
    type Target = [Computed];

    fn deref(&self) -> &[Computed] {
        &self.values
    }
}

impl PartialEq for Row {
    fn eq(&self, other: &Row) -> bool {
        self.sum == other.sum && self.values == other.values
    }
}

impl Eq for Row {}

impl Hash for Row {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.sum);
    }
}

/// The computed values of an element.
#[derive(Clone, Debug)]
pub struct Style {
    pub rows: [Arc<Row>; COUNT],
    pub variables: Arc<Variables>,
    /// Those that are registered as not inherited.
    pub alone: Arc<Variables>,
    /// css-fonts-4 §2.5: the keyword that the size comes from, from 1 on, or 0: another generic family makes another size of it.
    pub size_keyword: u8,
    /// The size comes from a length and not from a keyword alone, so that no family makes another of it.
    pub is_sized: bool,
    /// css-display-3 §2.7: boxes in its own are block-level: it is a flex or a grid container, or `contents` in such a one.
    pub blockifies: bool,
    /// It was inline-level before §2.7 made it block-level.
    pub was_inline: bool,
    /// Its lines are counted by `-webkit-line-clamp`, for which it was a box of the old kind that goes down.
    pub is_clamped: bool,
    /// The page set its background, its borders or their corners, by which Chrome 159 draws no control for it.
    pub is_styled: bool,
    /// A property that is not inherited was told to be, custom ones too, so more of the style around says it than its `Heritage`: Blink's
    /// ChildHasExplicitInheritance.
    pub takes: bool,
    /// css-color-adjust-1 §2.3: its used colour scheme is the dark one.
    pub is_dark: bool,
    /// css-viewport-1 §6 "used zoom": that of the document times its own and those of all around it, or 1 in a drawing, whose root has it.
    pub zoom: f64,
    /// `Environment::scale`.
    pub scale: f64,
    /// For one that `laid` made: what it is of.
    pub(crate) own: Option<Arc<Style>>,
    pub(crate) copy: Copy<Style>,
    pub facts: Facts,
}

/// css-cascade-5 §7.2 Inheritance: all that a style has from the one around it, as long as it does not have `Style::takes`. The rows and the
/// custom properties go by their places in memory, so it holds as long as one of the styles does.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Heritage {
    rows: [usize; INHERITED],
    variables: usize,
    size_keyword: u8,
    is_sized: bool,
    is_dark: bool,
    blockifies: bool,
    zoom: u64,
    /// css-align-3 §7.1: `justify-items` where it has `legacy` and a side, which one that says `legacy` alone has too.
    legacy: Option<Computed>,
}

/// What was found of a style, once for all elements that have it: whether each of some things is so. A copy is one to be changed, of which
/// nothing is known.
#[derive(Default, Debug)]
pub struct Facts(AtomicU32);

impl Clone for Facts {
    fn clone(&self) -> Facts {
        Facts::default()
    }
}

impl Facts {
    /// The answer to a question of this number, below 16, which `find` has where nobody asked yet.
    pub fn ask(&self, number: u32, find: impl FnOnce() -> bool) -> bool {
        let (known, is) = (1 << (2 * number), 2 << (2 * number));
        let was = self.0.load(Ordering::Relaxed);
        if was & known != 0 {
            return was & is != 0;
        }
        let found = find();
        let new = known | if found { is } else { 0 };
        self.0.fetch_or(new, Ordering::Relaxed);
        found
    }
}

fn word(name: &str) -> Keyword {
    let word = Grammar::get().keywords.find(name);
    word.expect("it is in a syntax")
}

impl Style {
    pub fn get(&self, longhand: u16) -> &Computed {
        let (row, place) = places()[usize::from(longhand)];
        &self.rows[usize::from(row)][usize::from(place)]
    }

    /// Whether a longhand has this keyword among its values.
    pub fn has(&self, name: &str, word: &str) -> bool {
        let names = &Grammar::get().keywords;
        let mut items = self.named(name).items().iter();
        items.any(|item| matches!(item, Item::Keyword(own) if names.name(*own) == word))
    }

    /// Whether it has another value of a longhand than that style.
    pub fn has_other(&self, style: &Style, longhand: u16) -> bool {
        let (row, place) = places()[usize::from(longhand)];
        let (own, other) = (&self.rows[usize::from(row)], &style.rows[usize::from(row)]);
        !Arc::ptr_eq(own, other) && own[usize::from(place)] != other[usize::from(place)]
    }

    #[inline(always)]
    pub fn named(&self, name: &str) -> &Computed {
        self.get(longhand(name))
    }

    pub(crate) fn heritage(&self) -> Heritage {
        let sides = self.named("justify-items");
        let is_legacy = |item: &Item| *item == Item::Keyword(word("legacy"));
        let is_legacy = sides.items().len() > 1 && sides.items().iter().any(is_legacy);
        Heritage {
            rows: std::array::from_fn(|row| Arc::as_ptr(&self.rows[row]) as usize),
            variables: Arc::as_ptr(&self.variables) as usize,
            size_keyword: self.size_keyword,
            is_sized: self.is_sized,
            is_dark: self.is_dark,
            blockifies: self.blockifies,
            zoom: self.zoom.to_bits(),
            legacy: is_legacy.then(|| sides.clone()),
        }
    }

    /// The place in memory of the row that `rem` and the other units of the root's font go by.
    pub(crate) fn font(&self) -> usize {
        Arc::as_ptr(&self.rows[FONT]) as usize
    }

    /// Whether two styles of a box that is laid out the same have it painted in the same place among the others, cut and moved the same way: they
    /// may have other colours, borders and backgrounds, but no other corners.
    pub fn is_placed_as(&self, other: &Style) -> bool {
        const CORNERS: [&str; 4] = [
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-right-radius",
            "border-bottom-left-radius",
        ];
        let rows = self.rows.iter().zip(&other.rows).enumerate();
        let mut rows = rows.filter(|(row, _)| ![TEXT, EDGES].contains(row));
        rows.all(|(_, (a, b))| Arc::ptr_eq(a, b) || a == b)
            && (Arc::ptr_eq(&self.rows[EDGES], &other.rows[EDGES])
                || (CORNERS.iter()).all(|name| self.named(name) == other.named(name)))
    }

    /// Whether the two say the same.
    pub fn is(&self, other: &Style) -> bool {
        let mut rows = self.rows.iter().zip(&other.rows);
        rows.all(|(a, b)| Arc::ptr_eq(a, b))
            && Variables::are_same(&self.variables, &other.variables)
            && Variables::are_same(&self.alone, &other.alone)
            && self.size_keyword == other.size_keyword
            && self.is_sized == other.is_sized
            && self.is_dark == other.is_dark
            && self.zoom.to_bits() == other.zoom.to_bits()
            && self.scale.to_bits() == other.scale.to_bits()
            && self.is_styled == other.is_styled
            && self.takes == other.takes
            && self.blockifies == other.blockifies
            && self.was_inline == other.was_inline
            && self.is_clamped == other.is_clamped
    }

    /// The names of the custom properties that it has a value for, each once.
    pub fn custom(&self) -> Vec<Name> {
        let mut names = self.variables.names();
        let alone = self.alone.names().into_iter();
        names.extend(alone.filter(|name| self.variables.get(*name).is_none()));
        names
    }

    /// css-display-3 §2.5: whether the element has a box where those around it have.
    /// The word that the font's size comes from, if it does from a word alone.
    pub fn size_word(&self) -> Option<&'static str> {
        let at = usize::from(self.size_keyword).checked_sub(1)?;
        (!self.is_sized).then(|| crate::styles::SIZES[at])
    }

    pub fn makes_box(&self) -> bool {
        let contents = Item::Keyword(word("contents"));
        !self.hides() && !self.named("display").items().contains(&contents)
    }

    /// Whether neither the element nor anything in it has a box.
    pub fn hides(&self) -> bool {
        self.named("display").is(kw::NONE)
    }

    /// css-writing-modes-4 §3.1: how its box is written.
    pub fn flow(&self) -> Flow {
        let word = |name| match self.named(name).items() {
            [Item::Keyword(word)] => Grammar::get().keywords.name(*word),
            _ => "",
        };
        let mode = word("writing-mode");
        Flow {
            vertical: mode != "horizontal-tb",
            leftward: matches!(mode, "vertical-rl" | "sideways-rl"),
            backward: (word("direction") == "rtl") != (mode == "sideways-lr"),
        }
    }
}

/// The rows that there are.
#[derive(Default, Debug)]
pub struct Rows {
    found: [HashSet<Arc<Row>, Seeded>; COUNT],
}

impl Rows {
    pub fn put(&mut self, row: usize, made: Row) -> Arc<Row> {
        debug_assert_eq!(
            made.sum,
            Row::from(made.values.clone()).sum,
            "a row says the number of what it holds",
        );
        if let Some(found) = self.found[row].get(&made) {
            return found.clone();
        }
        let made = Arc::new(made);
        self.found[row].insert(made.clone());
        made
    }
}
