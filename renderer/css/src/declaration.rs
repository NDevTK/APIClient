//! A declaration's value: which longhands it sets, and to what (css-cascade-5 §3 Shorthand Properties).
//!
//! Residual. Not covered: `repeat()` in `column-rule`, `row-rule` and `rule`; the fallback of `attr()` against its type; what a
//! system font's name comes to. The next diff that needs one builds it: the first by lists that repeat together, the second by
//! css-values-5 §7.7's syntaxes, the third with the fonts. Absence shows as: Chrome takes such a rule and this one refuses it, a
//! `content` with an `attr()` whose fallback is of another type is kept, and `font: menu` has the text `menu` in its longhands.

use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::numeric::Unit;
use crate::parser::{Span, Text};
use crate::properties::{Fill, LONGHANDS, Property, Shorthand, longhand};
use crate::reader::{Captured, Found, Reader, Reading};
use crate::token::{Kind, Source, Token};
use crate::tokenizer::Tokens;
use crate::unit::{Unit as CodeUnit, is_ident, is_space};
use crate::value::{Item, Value, Values};
use renderer_base::Work;
use renderer_content::store::Store;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::task::Poll;

/// What a declaration says: a longhand by its place in `LONGHANDS`, and its value.
pub type Set = (u16, Value);

/// The value of a declaration being read: a plain value.
#[derive(Debug)]
pub struct DeclarationReader {
    property: Property,
    span: Span,
    /// Where the search for a substitution is, until it is over.
    search: Option<u32>,
    reader: Option<Reader>,
}

impl DeclarationReader {
    pub fn new(property: Property, span: Span) -> DeclarationReader {
        DeclarationReader {
            property,
            search: Some(span.start),
            span,
            reader: None,
        }
    }

    /// Goes on. Ready with none where the value is none of the property's, and the declaration is invalid.
    pub fn step<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        store: &Store,
        quirks: bool,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<Vec<Set>>> {
        while let Some(at) = self.search {
            if work.is_done() {
                return Poll::Pending;
            }
            work.charge(1);
            let end = self.span.end.min(at + TOKENS);
            let mut tokens = text.tokens[at as usize..end as usize].iter();
            if tokens.any(|token| is_substitution(text, *token)) {
                if !(is_any_value(text, self.span.clone())
                    && is_substitutable(text, self.span.clone()))
                {
                    return Poll::Ready(None);
                }
                let first = text.tokens[self.span.start as usize].start as usize;
                let last = text.tokens[self.span.end as usize - 1].end as usize;
                let tokens = values.text(U::text(&text.source.units[first..last]));
                let tokens = match self.property.shorthand() {
                    Some(_) => Item::Shorthand(self.property.0, tokens),
                    None => Item::Tokens(tokens),
                };
                let value = values.put(&[tokens]);
                return Poll::Ready(Some(self.all(value)));
            }
            self.search = (end < self.span.end).then_some(end);
        }
        let grammar = Grammar::get();
        if self.reader.is_none() {
            if let Some(keyword) = css_wide(text, self.span.clone()) {
                let value = values.put(&[Item::Keyword(keyword)]);
                return Poll::Ready(Some(self.all(value)));
            }
            let place = usize::from(self.property.0);
            let step = match place.checked_sub(LONGHANDS.len()) {
                None => grammar.longhands[place],
                Some(place) => grammar.shorthands[place],
            };
            self.reader = Some(Reader::new(step, self.span.clone()));
        }
        let reader = self.reader.as_mut().expect("it was made above");
        let quirks = quirks && has_quirks(self.property.name());
        let read = reader.step(text, Reading { store, quirks }, values, work);
        let Poll::Ready(found) = read else {
            return Poll::Pending;
        };
        let Some(found) = found else {
            return Poll::Ready(None);
        };
        Poll::Ready(match self.property.shorthand() {
            None => {
                let items = match self.property.name() {
                    "paint-order" => Some(painted(found.items)),
                    "grid-template-areas" => areas(found.items, values),
                    // css-fonts-4 §2.4: an oblique angle of nothing is normal.
                    "font-style" if matches!(found.items[..], [_, Item::Numeric(_, _, 0)]) => {
                        Some(vec![word("normal")])
                    }
                    _ => Some(found.items),
                };
                items.map(|items| vec![(self.property.0, values.put(&items))])
            }
            Some(shorthand) => Filling {
                shorthand,
                found: &found,
                values,
                store,
            }
            .fill(),
        })
    }

    /// Each of the property's longhands with one value.
    fn all(&self, value: Value) -> Vec<Set> {
        self.property
            .longhands()
            .into_iter()
            .map(|at| (at, value))
            .collect()
    }
}

/// Tokens looked at in one piece.
const TOKENS: u32 = 32;

/// css-cascade-5 §7.3 Explicit Defaulting, and §7.3.4, §7.3.5.
pub(crate) fn css_wide<U: CodeUnit>(text: Text<'_, U>, span: Span) -> Option<Keyword> {
    if span.len() != 1 {
        return None;
    }
    let token = text.get(span.start).filter(|t| t.kind == Kind::Ident)?;
    crate::calc::keyword_of(text, token).filter(|k| *k < kw::DEFAULT)
}

/// css-values-5 §7 Arbitrary Substitution Functions, which Chrome 159 has.
pub(crate) fn is_substitution<U: CodeUnit>(text: Text<'_, U>, token: Token) -> bool {
    token.kind == Kind::Function
        && (["var", "env", "attr", "if"]
            .iter()
            .any(|name| text.source.is(token, name))
            || text.source.name(token).starts_with(&[0x2D, 0x2D]))
}

/// css-syntax-3 §8.2 Defining Arbitrary Contents: the `<declaration-value>` production.
pub(crate) fn is_any_value<U: CodeUnit>(text: Text<'_, U>, span: Span) -> bool {
    is_value(text, span, false)
}

/// The same, or several with a semicolon between them.
fn is_value<U: CodeUnit>(text: Text<'_, U>, span: Span, are_many: bool) -> bool {
    // Where the open blocks end.
    let mut open: Vec<u32> = Vec::new();
    span.into_iter().all(|at| {
        let token = text.tokens[at as usize];
        match token.kind {
            Kind::BadString | Kind::BadUrl => return false,
            Kind::CloseRound | Kind::CloseSquare | Kind::CloseCurly => {
                return open.pop() == Some(at);
            }
            Kind::Semicolon if open.is_empty() => return are_many,
            _ if token.opens() => open.push(token.link),
            _ => {}
        }
        !open.is_empty() || !text.source.is_delim(token, b'!')
    })
}

/// Whether each substitution in the span has the arguments that its function takes. What they come to is known later.
pub(crate) fn is_substitutable<U: CodeUnit>(text: Text<'_, U>, span: Span) -> bool {
    (span.start..span.end).all(|at| {
        let token = text.tokens[at as usize];
        if !is_substitution(text, token) {
            return !matches!(token.kind, Kind::BadString | Kind::BadUrl);
        }
        let end = token.link.min(span.end);
        if !is_value(text, at + 1..end, text.source.is(token, "if")) {
            return false;
        }
        let at = text.skip_spaces(at + 1);
        let is = |at: u32, kind: Kind| at < end && text.tokens[at as usize].kind == kind;
        let behind = |at: u32| {
            let at = text.skip_spaces(at);
            at >= end || is(at, Kind::Comma)
        };
        if text.source.is(token, "var") {
            // css-variables-1 §3 Using Cascading Variables: a custom property's name, and a fallback behind a comma.
            return is(at, Kind::Ident)
                && text.is_custom(text.tokens[at as usize])
                && behind(at + 1);
        }
        if text.source.is(token, "attr") {
            // css-values-5 §7.7: a name, and a type or a unit.
            let typed = text.skip_spaces(at + 1);
            let other = typed < end && {
                let token = text.tokens[typed as usize];
                match token.kind {
                    Kind::Ident => true,
                    Kind::Function => {
                        let mut within =
                            text.tokens[typed as usize..token.link.min(end) as usize].iter();
                        text.source.is(token, "type") && !within.any(|t| t.kind == Kind::String)
                    }
                    _ => text.source.is_delim(token, b'%'),
                }
            };
            return is(at, Kind::Ident) && (behind(at + 1) || other && behind(text.behind(typed)));
        }
        if text.source.is(token, "if") {
            return text.find(at..end, |kind| kind == Kind::Colon) < end;
        }
        if text.source.is(token, "env") {
            // css-env-1 §3: integers may stand behind the name.
            let mut last = at + 1;
            while is(text.skip_spaces(last), Kind::Number) {
                last = text.skip_spaces(last) + 1;
            }
            return is(at, Kind::Ident) && behind(last);
        }
        true
    })
}

/// quirks §3.1 and §3.2 name the properties.
fn has_quirks(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "background-color",
        "background-position",
        "border-bottom-color",
        "border-bottom-width",
        "border-color",
        "border-left-color",
        "border-left-width",
        "border-right-color",
        "border-right-width",
        "border-spacing",
        "border-top-color",
        "border-top-width",
        "border-width",
        "bottom",
        "clip",
        "color",
        "font-size",
        "height",
        "left",
        "letter-spacing",
        "margin",
        "margin-bottom",
        "margin-left",
        "margin-right",
        "margin-top",
        "max-height",
        "max-width",
        "min-height",
        "min-width",
        "padding",
        "padding-bottom",
        "padding-left",
        "padding-right",
        "padding-top",
        "right",
        "text-indent",
        "top",
        "vertical-align",
        "width",
        "word-spacing",
    ];
    NAMES.binary_search(&name).is_ok()
}

/// The initial value of each longhand.
#[derive(Debug, Default)]
pub struct Initials {
    pub values: Values,
    pub of: Vec<Value>,
}

impl Initials {
    /// They are read at the first use. None of them holds a name, which another store would not have.
    pub fn get(store: &Store) -> &'static Initials {
        static INITIALS: OnceLock<Initials> = OnceLock::new();
        INITIALS.get_or_init(|| {
            let mut initials = Initials::default();
            for (place, longhand) in LONGHANDS.iter().enumerate() {
                let property = Property(place as u16);
                let sets = read(property, longhand.initial, store, &mut initials.values);
                let sets = sets.unwrap_or_else(|| panic!("{} has no initial value", longhand.name));
                let named = initials
                    .values
                    .get(sets[0].1)
                    .iter()
                    .any(|item| matches!(item, Item::Ident(_)));
                assert!(
                    !named,
                    "the initial value of {} holds a name",
                    longhand.name
                );
                initials.of.push(sets[0].1);
            }
            initials
        })
    }

    pub fn items(&self, longhand: u16) -> &[Item] {
        self.values.get(self.of[usize::from(longhand)])
    }
}

/// A value read whole from a text of this program's own.
fn read(property: Property, text: &str, store: &Store, values: &mut Values) -> Option<Vec<Set>> {
    let units = text.as_bytes();
    let mut tokens = Tokens::default();
    let mut work = Work::new(u32::MAX);
    assert!(tokens.step(units, &mut work), "the text is short");
    let text = Text {
        source: Source { units },
        tokens: &tokens.list,
    };
    match DeclarationReader::new(property, 0..text.end())
        .step(text, store, false, values, &mut work)
    {
        Poll::Ready(sets) => sets,
        Poll::Pending => unreachable!("the text is short"),
    }
}

/// A shorthand's value being given to its longhands.
struct Filling<'a> {
    shorthand: &'static Shorthand,
    found: &'a Found,
    values: &'a mut Values,
    store: &'a Store,
}

/// The place that a value of one to four takes for a side: the top, the right, the bottom, the left.
const SIDES: [[usize; 4]; 4] = [[0, 0, 0, 0], [0, 1, 0, 1], [0, 1, 2, 1], [0, 1, 2, 3]];

impl Filling<'_> {
    fn items(&self, captured: &Captured) -> Vec<Item> {
        self.found.items[captured.items.start as usize..captured.items.end as usize].to_vec()
    }

    fn initial(&mut self, property: u16) -> Vec<Item> {
        let initials = Initials::get(self.store);
        self.values.copy(&initials.values, initials.items(property))
    }

    /// What the parts for the property hold, one behind another, or none.
    fn part(&self, property: u16, layer: Option<u32>) -> Option<Vec<Item>> {
        let mut parts = (self.found.captured.iter())
            .filter(|c| c.property == property && layer.is_none_or(|layer| c.layer == layer));
        let mut items = self.items(parts.next()?);
        parts.for_each(|part| items.extend(self.items(part)));
        Some(items)
    }

    fn fill(mut self) -> Option<Vec<Set>> {
        let shorthand = self.shorthand;
        let all: Vec<u16> = shorthand
            .longhands
            .iter()
            .map(|name| longhand(name))
            .collect();
        let size = match shorthand.fill {
            Fill::Sides | Fill::Insets => 4.min(all.len()),
            Fill::Pair => 2,
            _ if shorthand.times == 1 => all.len(),
            // What a border resets behind its rows is no part of them.
            _ => 3.min(all.len() / usize::from(shorthand.times)),
        };
        let first = &all[..size];
        let row: Vec<Vec<Item>> = match shorthand.fill {
            // css-inline-3 §5.3: an edge alone trims both sides.
            Fill::Parts
                if shorthand.name == "text-box"
                    && self.part(first[0], None).is_none()
                    && !self.found.captured.is_empty() =>
            {
                vec![vec![word("trim-both")], self.part(first[1], None)?]
            }
            Fill::Parts => first
                .iter()
                .map(|p| self.part(*p, None).unwrap_or_else(|| self.initial(*p)))
                .collect(),
            Fill::Sides => {
                let sides = SIDES[self.found.captured.len() - 1];
                (0..size)
                    .map(|i| self.items(&self.found.captured[sides[i]]))
                    .collect()
            }
            Fill::Pair => {
                let one = self.items(&self.found.captured[0]);
                let two = match self.found.captured.get(1) {
                    Some(two) => self.items(two),
                    None => self.paired(one.clone()),
                };
                vec![one, two]
            }
            Fill::Insets => {
                let part = |i: usize| self.part(first[i], None);
                let cap = part(0)?;
                let cap_end = part(1).unwrap_or_else(|| cap.clone());
                let junction = part(2);
                let end = part(3)
                    .or_else(|| junction.clone())
                    .unwrap_or_else(|| cap_end.clone());
                vec![cap.clone(), cap_end, junction.unwrap_or(cap), end]
            }
            Fill::Greedy => first
                .iter()
                .map(|p| {
                    self.part(*p, None)
                        .unwrap_or(vec![Item::Keyword(kw::INITIAL)])
                })
                .collect(),
            Fill::Layers | Fill::Background | Fill::Transition | Fill::Ranges => {
                self.layers(first)?
            }
            Fill::Radius => self.radius(),
            Fill::Flex => self.flex(first),
            Fill::Font => self.font(first),
            Fill::Synthesis => self.synthesis(),
            Fill::Lines => self.lines(first),
            Fill::Grid => return self.grid(&all),
        };
        let row: Vec<Value> = row.iter().map(|items| self.values.put(items)).collect();
        let mut sets = Vec::with_capacity(all.len());
        for (i, property) in all.iter().enumerate() {
            let value = if i < size * usize::from(shorthand.times) {
                row[i % size]
            } else {
                let items = self.initial(*property);
                self.values.put(&items)
            };
            sets.push((*property, value));
        }
        // The sides of a border come together, first their widths.
        if shorthand.fill == Fill::Parts && size == 3 && shorthand.times > 1 {
            let rows = size * usize::from(shorthand.times);
            let reset = sets.split_off(rows);
            let across = (0..size).flat_map(|kind| sets[kind..].iter().step_by(size));
            sets = across.copied().chain(reset).collect();
        }
        Some(sets)
    }

    /// The second of a pair that is not written.
    fn paired(&self, one: Vec<Item>) -> Vec<Item> {
        let is = |name: &str| one.iter().any(|item| *item == word(name));
        match self.shorthand.name {
            // css-align-3 §5.4: a baseline does not distribute content.
            "place-content" if is("baseline") => vec![word("start")],
            _ => one,
        }
    }

    fn layers(&mut self, longhands: &[u16]) -> Option<Vec<Vec<Item>>> {
        let fill = self.shorthand.fill;
        let last = self.found.layers;
        let mut rows = Vec::new();
        for property in longhands {
            let name = LONGHANDS[usize::from(*property)].name;
            // The colour is that of the last layer, and no list.
            if name == "background-color" {
                let color = self.found.captured.iter().find(|c| c.property == *property);
                if color.is_some_and(|c| c.layer != last) {
                    return None;
                }
                let items = color
                    .map(|c| self.items(c))
                    .unwrap_or_else(|| self.initial(*property));
                rows.push(items);
                continue;
            }
            // What the shorthand does not name is reset, to one value.
            let named = self.found.captured.iter().any(|c| c.property == *property);
            if !named && !self.shorthand.syntax.contains(name) && !name.contains("position-") {
                rows.push(self.initial(*property));
                continue;
            }
            let mut row = Vec::new();
            for layer in 0..=last {
                if layer > 0 {
                    row.push(Item::Comma);
                }
                let part = self.part(*property, Some(layer)).or_else(|| match fill {
                    // css-backgrounds-3 §2.10: one box is both the origin and the area.
                    Fill::Background => {
                        let origin = longhand(&name.replace("clip", "origin"));
                        name.ends_with("-clip")
                            .then(|| self.part(origin, Some(layer)))?
                    }
                    Fill::Ranges if name.ends_with("-end") => {
                        let start =
                            self.part(longhand(&name.replace("-end", "-start")), Some(layer))?;
                        let named =
                            matches!(start[..], [Item::Keyword(k), ..] if k != word_of("normal"));
                        named.then(|| start[..1].to_vec())
                    }
                    _ => None,
                });
                row.extend(part.unwrap_or_else(|| match name {
                    "mask-image" => vec![Item::Keyword(kw::INITIAL)],
                    _ => self.initial(*property),
                }));
            }
            // css-transitions-1 §2.6: `none` stands alone.
            if fill == Fill::Transition && last > 0 && row.contains(&Item::Keyword(kw::NONE)) {
                return None;
            }
            rows.push(row);
        }
        Some(rows)
    }

    /// css-backgrounds-3 §4.1: the horizontal radii, and behind the slash the vertical ones.
    fn radius(&self) -> Vec<Vec<Item>> {
        let mut halves = self
            .found
            .items
            .split(|item| *item == Item::Slash)
            .map(|half| {
                let mut radii = Vec::new();
                let mut at = 0;
                while at < half.len() {
                    let behind = crate::value_text::behind(half, at);
                    radii.push(half[at..behind].to_vec());
                    at = behind;
                }
                radii
            });
        let mut across = halves.next().expect("there is a half");
        let mut down = halves.next();
        // The older name had the two radii of every corner.
        if self.shorthand.name == "-webkit-border-radius" && across.len() == 2 && down.is_none() {
            down = Some(vec![across.remove(1)]);
        }
        let side = |radii: &Vec<Vec<Item>>, i: usize| radii[SIDES[radii.len() - 1][i]].clone();
        (0..4)
            .map(|i| {
                let across = side(&across, i);
                let down = down.as_ref().map(|down| side(down, i));
                match down.filter(|down| *down != across) {
                    Some(down) => [across, down].concat(),
                    None => across,
                }
            })
            .collect()
    }

    /// css-flexbox-1 §7.1.1 Basic Values of flex.
    fn flex(&mut self, longhands: &[u16]) -> Vec<Vec<Item>> {
        let number = |n| vec![Item::Numeric(Unit::Number, 0, n)];
        if self.found.captured.is_empty() {
            return vec![number(0), number(0), vec![word("auto")]];
        }
        let part = |i: usize| self.part(longhands[i], None);
        let zero = vec![Item::Numeric(Unit::Percent, 0, 0)];
        vec![
            part(0).unwrap_or(number(1)),
            part(1).unwrap_or(number(1)),
            part(2).unwrap_or(zero),
        ]
    }

    /// css-fonts-4 §2.7: a system font's name stands for each property's value, which computing it finds out.
    fn font(&mut self, longhands: &[u16]) -> Vec<Vec<Item>> {
        let system = self
            .found
            .captured
            .is_empty()
            .then(|| self.found.items.clone());
        (longhands.iter())
            .map(|property| {
                let name = LONGHANDS[usize::from(*property)].name;
                let named = [
                    "font-style",
                    "font-weight",
                    "font-size",
                    "font-family",
                    "line-height",
                ]
                .contains(&name);
                let part = self
                    .part(*property, None)
                    .or_else(|| system.clone().filter(|_| named));
                part.unwrap_or_else(|| self.initial(*property))
            })
            .collect()
    }

    fn synthesis(&self) -> Vec<Vec<Item>> {
        ["weight", "style", "small-caps"]
            .map(|name| {
                if self.found.items.contains(&word(name)) {
                    "auto"
                } else {
                    "none"
                }
            })
            .map(|value| vec![word(value)])
            .to_vec()
    }

    fn lines(&self, longhands: &[u16]) -> Vec<Vec<Item>> {
        let mut lines: Vec<Vec<Item>> = Vec::new();
        for (i, property) in longhands.iter().enumerate() {
            let line = self.part(*property, None).unwrap_or_else(|| {
                // The third is of the first, the fourth of the second.
                let other = if longhands.len() == 4 && i > 1 {
                    i - 2
                } else {
                    0
                };
                match lines[other][..] {
                    [name @ Item::Ident(_)] => vec![name],
                    _ => vec![word("auto")],
                }
            });
            lines.push(line);
        }
        lines
    }

    /// css-grid-2 §7.4 Explicit Grid Shorthand and §7.8 Grid Definition Shorthand.
    fn grid(&mut self, longhands: &[u16]) -> Option<Vec<Set>> {
        let of = longhand("grid-template-rows");
        let rows = self.part(of, None);
        let strings = rows
            .as_ref()
            .is_some_and(|rows| rows.iter().any(|item| matches!(item, Item::String(_))));
        let areas = rows.as_ref().filter(|_| strings).map(|rows| {
            let strings = rows.iter().filter(|item| matches!(item, Item::String(_)));
            strings.copied().collect::<Vec<Item>>()
        });
        let areas = match areas {
            Some(strings) => Some(self::areas(strings, self.values)?),
            None => None,
        };
        let mut sets = Vec::new();
        for property in longhands {
            let name = LONGHANDS[usize::from(*property)].name;
            let items = match name {
                "grid-template-areas" => areas.clone(),
                "grid-template-rows" => rows.as_ref().map(|rows| {
                    if strings {
                        grid_rows(rows)
                    } else {
                        rows.clone()
                    }
                }),
                "grid-auto-flow" => {
                    let flow = self.part(*property, None);
                    // The shortest way to write it.
                    flow.map(|flow| match flow[..] {
                        [_, dense] if flow[0] == word("row") => vec![dense],
                        _ => flow,
                    })
                }
                _ => self.part(*property, None),
            };
            let items = items.unwrap_or_else(|| self.initial(*property));
            sets.push((*property, self.values.put(&items)));
        }
        Some(sets)
    }
}

/// svg-2 §13.11 `paint-order`: what is left out follows in the order of fill, stroke and markers, and is not written.
fn painted(items: Vec<Item>) -> Vec<Item> {
    let whole = |items: &[Item]| {
        let rest = ["fill", "stroke", "markers"].map(word);
        let rest = rest.into_iter().filter(|item| !items.contains(item));
        items.iter().copied().chain(rest).collect::<Vec<Item>>()
    };
    let all = whole(&items);
    let len = (1..items.len()).find(|len| whole(&items[..*len]) == all);
    items[..len.unwrap_or(items.len())].to_vec()
}

/// css-grid-2 §7.3 Named Areas: the strings with a space between the names of their cells, if each has as many as the others and
/// each named area is a rectangle.
fn areas(items: Vec<Item>, values: &mut Values) -> Option<Vec<Item>> {
    if !matches!(items[0], Item::String(_)) {
        return Some(items);
    }
    let mut rows: Vec<Vec<Vec<u16>>> = Vec::new();
    for item in &items {
        let Item::String(text) = item else {
            return None;
        };
        let units: Vec<u16> = values.texts[*text as usize].units().collect();
        rows.push(cells(&units)?);
    }
    let width = rows[0].len();
    if width == 0 || rows.iter().any(|row| row.len() != width) {
        return None;
    }
    // Each area by its name: where it begins, how wide it is, and the row behind it.
    let mut known: HashMap<&[u16], (usize, usize, usize)> = HashMap::new();
    for (y, row) in rows.iter().enumerate() {
        let mut x = 0;
        while x < width {
            let name = &row[x][..];
            let len = row[x..].iter().take_while(|cell| **cell == name).count();
            if name != [0x2E] {
                match known.get_mut(name) {
                    None => {
                        known.insert(name, (x, len, y + 1));
                    }
                    Some((from, wide, behind)) if (*from, *wide, *behind) == (x, len, y) => {
                        *behind = y + 1
                    }
                    Some(_) => return None,
                }
            }
            x += len;
        }
    }
    let written = rows.iter().map(|row| row.join(&0x20));
    Some(
        written
            .map(|row| Item::String(values.text(renderer_base::Text::from_units(&row))))
            .collect(),
    )
}

/// The names of a row's cells; a row of dots is one cell without a name.
fn cells(units: &[u16]) -> Option<Vec<Vec<u16>>> {
    let mut cells = Vec::new();
    let mut at = 0;
    while at < units.len() {
        let start = at;
        if is_space(units[at]) {
            at += 1;
        } else if units[at] == 0x2E {
            at += units[at..].iter().take_while(|u| **u == 0x2E).count();
            cells.push(vec![0x2E]);
        } else {
            at += units[at..].iter().take_while(|u| is_ident(**u)).count();
            if at == start {
                return None;
            }
            cells.push(units[start..at].to_vec());
        }
    }
    Some(cells)
}

/// The rows of strings with what stands beside them: a string without a size is a row of `auto`, and the names of lines that
/// stand beside each other are one list.
fn grid_rows(items: &[Item]) -> Vec<Item> {
    let mut rows: Vec<Item> = Vec::new();
    let mut names: Option<usize> = None;
    let mut at = 0;
    let mut sized = true;
    while at < items.len() {
        let behind = crate::value_text::behind(items, at);
        match items[at] {
            Item::Names(len) => {
                if !std::mem::replace(&mut sized, true) {
                    rows.push(word("auto"));
                    names = None;
                }
                if let Some(before) = names
                    && let Item::Names(had) = rows[before]
                {
                    rows[before] = Item::Names(had + len);
                    rows.extend(&items[at + 1..behind]);
                } else {
                    names = Some(rows.len());
                    rows.extend(&items[at..behind]);
                }
            }
            Item::String(_) => {
                if !std::mem::replace(&mut sized, false) {
                    rows.push(word("auto"));
                    names = None;
                }
            }
            _ => {
                sized = true;
                names = None;
                rows.extend(&items[at..behind]);
            }
        }
        at = behind;
    }
    if !sized {
        rows.push(word("auto"));
    }
    rows
}

fn word_of(name: &str) -> Keyword {
    let keyword = Grammar::get().keywords.find(name);
    keyword.unwrap_or_else(|| panic!("no syntax has {name}"))
}

fn word(name: &str) -> Item {
    Item::Keyword(word_of(name))
}

/// What is not built of the property's values, where the text is one that Chrome 159 may take.
pub fn unbuilt(of: crate::block::Of, text: &renderer_base::Text) -> Option<&'static str> {
    let crate::block::Of::Property(property) = of else {
        return None;
    };
    let text = text.to_string().to_ascii_lowercase();
    if text.contains("random(") {
        return Some("css-values-5 §9 random() in the value of a property");
    }
    let rules = matches!(property.name(), "column-rule" | "row-rule" | "rule");
    (rules && text.contains("repeat("))
        .then_some("css-gaps-1 repeat() in the shorthands of the rules between columns and rows")
}
