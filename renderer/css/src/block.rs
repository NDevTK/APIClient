//! cssom-1 §6.6 CSS Declaration Blocks: the declarations of a style attribute, each longhand once, as the CSSOM reads, changes and
//! writes them.

use crate::declaration::{DeclarationReader, Set, is_any_value, is_substitutable};
use crate::parser::{Begun, Contents, Declared, Grammar, Parser, Span, Text};
use crate::properties::{LONGHANDS, Property, SHORTHANDS, longhand};
use crate::shorthand_text::Longhands;
use crate::token::Source;
use crate::tokenizer::Tokens;
use crate::unit::Unit;
use crate::value::{Item, Value, Values};
use crate::value_text;
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use std::sync::OnceLock;
use std::task::Poll;

/// What a declaration is of: a longhand by its place in `LONGHANDS`, `all`, which is kept as one, or a custom property.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Of {
    Property(Property),
    Custom(Name),
}

#[derive(Clone, Copy, Debug)]
pub struct Declaration {
    pub of: Of,
    pub value: Value,
    pub important: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Block {
    pub values: Values,
    pub declarations: Vec<Declaration>,
}

/// A shorthand with a `var()` that not all of its longhands wait for.
struct Parted {
    shorthand: Property,
    text: u32,
    important: bool,
    longhands: Vec<u16>,
}

impl Of {
    /// The property of this name, in whatever case where it is not a custom one.
    pub fn named(store: &Store, name: &[u16]) -> Option<Of> {
        if name == [0x2D, 0x2D] {
            return None;
        }
        if name.starts_with(&[0x2D, 0x2D]) {
            return Some(Of::Custom(
                store.intern(renderer_base::Text::from_units(name)),
            ));
        }
        let name = String::from_utf16(name)
            .ok()
            .filter(|name| name.is_ascii())?;
        Property::of(&name.to_ascii_lowercase()).map(Of::Property)
    }

    /// Those that a declaration of it sets.
    fn each(self) -> Vec<Of> {
        match self {
            Of::Property(property) if property != all() => property
                .longhands()
                .into_iter()
                .map(|p| Of::Property(Property(p)))
                .collect(),
            one => vec![one],
        }
    }
}

fn all() -> Property {
    static ALL: OnceLock<Property> = OnceLock::new();
    *ALL.get_or_init(|| Property::of("all").expect("it is in the table"))
}

/// css-cascade-5 §3.2: whether `all` sets it.
fn is_of_all(of: Of) -> bool {
    match of {
        Of::Property(property) => !matches!(property.name(), "direction" | "unicode-bidi"),
        Of::Custom(_) => false,
    }
}

/// The shorthands that a longhand is of, those of more longhands first.
fn shorthands_of(longhand: u16) -> &'static [Property] {
    static OF: OnceLock<Vec<Vec<Property>>> = OnceLock::new();
    let of = OF.get_or_init(|| {
        let mut of = vec![Vec::new(); LONGHANDS.len()];
        let mut order: Vec<usize> = (0..SHORTHANDS.len()).collect();
        order.sort_by_key(|at| std::cmp::Reverse(SHORTHANDS[*at].longhands.len()));
        for at in order {
            for name in SHORTHANDS[at].longhands {
                // The older name writes itself as the other one.
                if SHORTHANDS[at].name != "-webkit-border-radius" {
                    of[usize::from(self::longhand(name))]
                        .push(Property((LONGHANDS.len() + at) as u16));
                }
            }
        }
        of
    });
    &of[usize::from(longhand)]
}

impl Block {
    pub fn find(&self, of: Of) -> Option<&Declaration> {
        self.declarations.iter().find(|d| d.of == of)
    }

    /// §6.6.1 "set a CSS declaration", for each that a declaration of the property sets. One that was important and is so no
    /// longer goes to the end. Whether that changed anything.
    pub fn set(&mut self, store: &Store, of: Of, sets: &[(Of, Value)], important: bool) -> bool {
        debug_assert!(!sets.is_empty(), "{of:?} sets something");
        if of == Of::Property(all()) {
            self.declarations
                .retain(|d| !is_of_all(d.of) || d.important && !important);
        }
        let mut changed = of == Of::Property(all());
        for (of, value) in sets {
            let values = &self.values;
            let is_same = |one: Value, other: Value| match [one, other].map(|of| values.get(of)) {
                [&[Item::Shorthand(of, a)], &[Item::Shorthand(its, b)]] => {
                    of == its && values.texts[a as usize] == values.texts[b as usize]
                }
                [&[Item::Shorthand(..)], _] | [_, &[Item::Shorthand(..)]] => false,
                both => {
                    let [one, other] = both.map(|of| value_text::write_exactly(store, values, of));
                    one == other
                }
            };
            let is_there = |d: &Declaration| {
                d.of == *of && d.important == important && is_same(d.value, *value)
            };
            if self.declarations.iter().any(is_there) {
                continue;
            }
            changed = true;
            let new = Declaration {
                of: *of,
                value: *value,
                important,
            };
            match self.declarations.iter().position(|d| d.of == *of) {
                Some(at) if important || !self.declarations[at].important => {
                    self.declarations[at] = new
                }
                Some(at) => {
                    self.declarations.remove(at);
                    self.declarations.push(new);
                }
                None => self.declarations.push(new),
            }
        }
        changed
    }

    /// MutableCSSPropertyValueSet::MergeAndOverrideOnConflict: each of these takes the place of the one of its property, or comes last.
    pub fn merge(&mut self, values: &Values, declarations: &[Declaration]) {
        for Declaration {
            of,
            value,
            important,
        } in declarations
        {
            let items = self.values.copy(values, values.get(*value));
            let new = Declaration {
                of: *of,
                value: self.values.put(&items),
                important: *important,
            };
            match self.declarations.iter_mut().find(|own| own.of == *of) {
                Some(own) => *own = new,
                None => self.declarations.push(new),
            }
        }
    }

    pub fn takes(&mut self, other: &Block) {
        self.merge(&other.values, &other.declarations);
    }

    /// Whether something was there.
    pub fn remove(&mut self, of: Of) -> bool {
        let each = of.each();
        let before = self.declarations.len();
        self.declarations.retain(|d| !each.contains(&d.of));
        self.declarations.len() < before
    }

    /// §6.6.1 getPropertyValue(): nothing where it is not set, and where a shorthand cannot say what its longhands do.
    pub fn text(&self, store: &Store, of: Of) -> Vec<u16> {
        match of {
            Of::Property(property) if property != all() && property.shorthand().is_some() => {
                let text = self.shorthand(store, property).map(|(text, _)| text);
                text.unwrap_or_default().encode_utf16().collect()
            }
            of => {
                let all = || {
                    self.find(Of::Property(all()))
                        .filter(|_| matches!(of, Of::Property(_)))
                };
                let declaration = self.find(of).or_else(all);
                let items = declaration.map(|d| self.values.get(d.value));
                items
                    .map(|items| value_text::write(store, &self.values, items))
                    .unwrap_or_default()
            }
        }
    }

    pub fn is_important(&self, of: Of) -> bool {
        of.each()
            .into_iter()
            .all(|of| self.find(of).is_some_and(|d| d.important))
    }

    /// The text of a shorthand whose longhands are all there and alike important, and whether they are.
    fn shorthand(&self, store: &Store, property: Property) -> Option<(String, bool)> {
        let shorthand = property.shorthand()?;
        let longhands = property.longhands();
        let declarations: Option<Vec<&Declaration>> = longhands
            .iter()
            .map(|p| self.find(Of::Property(Property(*p))))
            .collect();
        let declarations = declarations?;
        let important = declarations[0].important;
        if declarations.iter().any(|d| d.important != important) {
            return None;
        }
        let items: Vec<&[Item]> = declarations
            .iter()
            .map(|d| self.values.get(d.value))
            .collect();
        // css-variables-1 §3.2: the text that all of them wait to be substituted from.
        if let [Item::Shorthand(of, text)] = *items[0] {
            let whole = of == property.0 && items.iter().all(|other| *other == items[0]);
            return whole.then(|| (self.values.texts[text as usize].to_string(), important));
        }
        let text = Longhands {
            store,
            values: &self.values,
            shorthand,
            items,
            computed: false,
        }
        .text()?;
        Some((text, important))
    }

    /// §6.7.2 "serialize a CSS declaration block".
    pub fn css_text(&self, store: &Store) -> Vec<u16> {
        self.whole(store, false)
    }

    /// The text of the block for a sheet, which it is read from again.
    pub fn kept_text(&self, store: &Store) -> Vec<u16> {
        self.whole(store, self.says_more(store))
    }

    /// Whether the block is more than its text: a number has more digits, or a longhand waits for a shorthand that others are not of any
    /// longer.
    pub fn says_more(&self, store: &Store) -> bool {
        let is_long = |item: &Item| match *item {
            Item::Numeric(_, _, digits) => digits.unsigned_abs() > 999_999,
            Item::Wide(..) => true,
            _ => false,
        };
        self.values.items.iter().any(is_long) || !self.parted(store).is_empty()
    }

    /// The shorthands with a `var()` that some of their longhands were taken from, each behind those that it was set after: one that has a
    /// longhand of another's was.
    fn parted(&self, store: &Store) -> Vec<Parted> {
        let mut all: Vec<Parted> = Vec::new();
        for declaration in &self.declarations {
            let ([Item::Shorthand(shorthand, text)], Of::Property(property)) =
                (self.values.get(declaration.value), declaration.of)
            else {
                continue;
            };
            let important = declaration.important;
            let is_it = |one: &&mut Parted| {
                let texts = &self.values.texts;
                let is_same = texts[one.text as usize] == texts[*text as usize];
                one.shorthand.0 == *shorthand && is_same && one.important == important
            };
            match all.iter_mut().find(is_it) {
                Some(one) => one.longhands.push(property.0),
                None => all.push(Parted {
                    shorthand: Property(*shorthand),
                    text: *text,
                    important,
                    longhands: vec![property.0],
                }),
            }
        }
        all.retain(|one| self.shorthand(store, one.shorthand).is_none());
        let mut ordered = Vec::new();
        while !all.is_empty() {
            let is_next = |one: &Parted| {
                let mut others = all.iter().filter(|other| other.shorthand != one.shorthand);
                !others.any(|other| {
                    let range = other.shorthand.longhands();
                    one.longhands.iter().any(|own| range.contains(own))
                })
            };
            let at = all.iter().position(is_next).unwrap_or_default();
            ordered.push(all.remove(at));
        }
        ordered
    }

    /// The same with numbers that say all that they are, for a block that is to be read again. A shorthand that some longhands were taken
    /// from stands before all else, so those that it still has are the last ones in `cssText`.
    ///
    /// Residual. Not covered: a value that ends within an open block or string, which takes what is written behind it with it; and of a shorthand
    /// with a `var()` a longhand that was removed, or is important where the others are not. The next diff builds: the ends of what is
    /// open, and a form of the longhands by themselves. Absence shows as: a custom property set by a script to `(a` reads as `(a;`, and
    /// `margin: var(--m)` keeps its `margin-left` once a script removes that alone.
    pub fn exact_text(&self, store: &Store) -> Vec<u16> {
        self.whole(store, true)
    }

    fn whole(&self, store: &Store, is_exact: bool) -> Vec<u16> {
        let mut to: Vec<u16> = Vec::new();
        let mut done: Vec<Of> = Vec::new();
        let mut put = |name: &str, text: &[u16], important: bool| {
            if !to.is_empty() {
                to.push(0x20);
            }
            to.extend(name.encode_utf16());
            to.extend([0x3A, 0x20]);
            to.extend(text);
            to.extend(if important { " !important;" } else { ";" }.encode_utf16());
        };
        for one in is_exact.then(|| self.parted(store)).into_iter().flatten() {
            let text: Vec<u16> = self.values.texts[one.text as usize].units().collect();
            put(one.shorthand.name(), &text, one.important);
            let longhands = one.longhands.into_iter();
            done.extend(longhands.map(|own| Of::Property(Property(own))));
        }
        for declaration in &self.declarations {
            if done.contains(&declaration.of) {
                continue;
            }
            let shorthands = match declaration.of {
                Of::Property(property) if property.longhand().is_some() => {
                    shorthands_of(property.0)
                }
                _ => &[],
            };
            // A shorthand's text has rounded numbers: where all is to be kept, the longhands say it, but for a text they wait for.
            let waits = matches!(self.values.get(declaration.value), [Item::Shorthand(..)]);
            let written = shorthands
                .iter()
                .filter(|_| waits || !is_exact)
                .find_map(|shorthand| {
                    let fresh = shorthand
                        .longhands()
                        .iter()
                        .all(|p| !done.contains(&Of::Property(Property(*p))));
                    let text = self.shorthand(store, *shorthand).filter(|_| fresh)?;
                    Some((*shorthand, text))
                });
            if let Some((shorthand, (text, important))) = written {
                put(
                    shorthand.name(),
                    &text.encode_utf16().collect::<Vec<u16>>(),
                    important,
                );
                done.extend(
                    shorthand
                        .longhands()
                        .into_iter()
                        .map(|p| Of::Property(Property(p))),
                );
                continue;
            }
            let write = match is_exact {
                true => value_text::write_exactly,
                false => value_text::write,
            };
            let text = write(store, &self.values, self.values.get(declaration.value));
            match declaration.of {
                Of::Property(property) => put(property.name(), &text, declaration.important),
                Of::Custom(name) => {
                    let mut own = Vec::new();
                    crate::serialize::identifier(store.text(name).units(), &mut own);
                    put(
                        &String::from_utf16_lossy(&own),
                        &text,
                        declaration.important,
                    );
                }
            }
        }
        to
    }
}

/// One declaration's value being read: a plain value.
#[derive(Debug)]
pub struct ValueReader {
    of: Of,
    span: Span,
    reader: Option<DeclarationReader>,
}

impl ValueReader {
    pub fn new(of: Of, span: Span) -> ValueReader {
        let reader = match of {
            Of::Property(property) => Some(DeclarationReader::new(property, span.clone())),
            Of::Custom(_) => None,
        };
        ValueReader { of, span, reader }
    }

    /// Goes on. Ready with what it sets, or with none where it is not valid.
    pub fn step<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        store: &Store,
        quirks: bool,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<Vec<(Of, Value)>>> {
        let Some(reader) = &mut self.reader else {
            work.charge(u64::from(self.span.end - self.span.start) / 16 + 1);
            if !(is_any_value(text, self.span.clone()) && is_substitutable(text, self.span.clone()))
            {
                return Poll::Ready(None);
            }
            // css-variables-1 §2: the tokens as they stand, but for a CSS-wide keyword.
            let units = match self.span.is_empty() {
                true => 0..0,
                false => {
                    let last = text.tokens[self.span.end as usize - 1].end;
                    text.tokens[self.span.start as usize].start as usize..last as usize
                }
            };
            let item = match crate::declaration::css_wide(text, self.span.clone()) {
                Some(keyword) => Item::Keyword(keyword),
                None => Item::Tokens(values.text(U::text(&text.source.units[units]))),
            };
            return Poll::Ready(Some(vec![(self.of, values.put(&[item]))]));
        };
        let read = reader.step(text, store, quirks, values, work);
        read.map(|sets| {
            sets.map(|sets: Vec<Set>| {
                if self.of == Of::Property(all()) {
                    return vec![(self.of, sets[0].1)];
                }
                sets.into_iter()
                    .map(|(p, value)| (Of::Property(Property(p)), value))
                    .collect()
            })
        })
    }
}

/// css-style-attr-1 §3: a style attribute's text being read, and what `cssText` is set to: a plain value.
#[derive(Debug)]
pub struct BlockReader {
    tokens: Tokens,
    tokenized: bool,
    parser: Parser<()>,
    making: Making,
    quirks: bool,
}

#[derive(Debug, Default)]
struct Making {
    block: Block,
    value: Option<ValueReader>,
}

struct Reading<'a> {
    store: &'a Store,
    making: &'a mut Making,
    quirks: bool,
}

impl<U: Unit> Grammar<U> for Reading<'_> {
    type Context = ();

    fn declaration(
        &mut self,
        text: Text<'_, U>,
        (): (),
        declared: Declared,
        _: bool,
        work: &mut Work,
    ) -> Poll<bool> {
        if self.making.value.is_none() {
            let name = text.source.name(text.tokens[declared.name as usize]);
            let Some(of) = Of::named(self.store, &name) else {
                return Poll::Ready(false);
            };
            self.making.value = Some(ValueReader::new(of, declared.value.clone()));
        }
        let Making { block, value } = &mut *self.making;
        let reader = value.as_mut().expect("it was made above");
        let read = reader.step(text, self.store, self.quirks, &mut block.values, work);
        let Poll::Ready(sets) = read else {
            return Poll::Pending;
        };
        *value = None;
        let valid = sets.is_some();
        for (of, value) in sets.into_iter().flatten() {
            block.declarations.push(Declaration {
                of,
                value,
                important: declared.important,
            });
        }
        Poll::Ready(valid)
    }

    fn rule(&mut self, _: Text<'_, U>, (): (), _: Span, _: &mut Work) -> Poll<Begun<()>> {
        unreachable!("a list of declarations holds no rules")
    }

    fn at_rule(
        &mut self,
        _: Text<'_, U>,
        (): (),
        _: u32,
        _: Span,
        _: bool,
        _: &mut Work,
    ) -> Poll<Begun<()>> {
        Poll::Ready(None)
    }

    fn end(&mut self, _: Text<'_, U>, (): (), _: Span) {}
}

impl BlockReader {
    /// `quirks`: the document is in quirks mode.
    pub fn new(quirks: bool) -> BlockReader {
        BlockReader {
            tokens: Tokens::default(),
            tokenized: false,
            parser: Parser::new((), Contents::Declarations),
            making: Making::default(),
            quirks,
        }
    }

    /// Goes on with the text, the same at each step.
    pub fn step<U: Unit>(&mut self, units: &[U], store: &Store, work: &mut Work) -> Poll<Block> {
        if !self.tokenized {
            self.tokenized = self.tokens.step(units, work);
            if !self.tokenized {
                return Poll::Pending;
            }
        }
        let text = Text {
            source: Source { units },
            tokens: &self.tokens.list,
        };
        let mut reading = Reading {
            store,
            making: &mut self.making,
            quirks: self.quirks,
        };
        if !self.parser.step(text, &mut reading, work) {
            return Poll::Pending;
        }
        let mut block = std::mem::take(&mut self.making.block);
        block.declarations = winners(&block.declarations);
        Poll::Ready(block)
    }
}

/// css-cascade-5 §6.1: of each property the last declaration, or the last important one. Chrome 159 has the important ones last.
fn winners(declared: &[Declaration]) -> Vec<Declaration> {
    let mut winners: Vec<Declaration> = Vec::new();
    for important in [true, false] {
        for declaration in declared.iter().rev().filter(|d| d.important == important) {
            let by_all =
                is_of_all(declaration.of) && winners.iter().any(|d| d.of == Of::Property(all()));
            if !by_all && !winners.iter().any(|d| d.of == declaration.of) {
                winners.push(*declaration);
            }
        }
    }
    winners.reverse();
    winners
}

/// The declarations of a text, in one go.
pub fn read(store: &Store, text: &renderer_base::Text, quirks: bool) -> Block {
    let (mut reader, work) = (BlockReader::new(quirks), &mut Work::new(u32::MAX));
    let block = match text {
        renderer_base::Text::Latin1(units) => reader.step(&units[..], store, work),
        renderer_base::Text::Units(units) => reader.step(&units[..], store, work),
    };
    match block {
        Poll::Ready(block) => block,
        Poll::Pending => unreachable!("a text of 2^32 units"),
    }
}
