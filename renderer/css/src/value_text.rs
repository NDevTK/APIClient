//! cssom-1 §6.7.2 Serializing CSS Values, and css-values-4 §10.13 Serialization for calculations.

use crate::color;
use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::numeric::{self, Unit};
use crate::serialize::{identifier, string};
use crate::value::{Item, Values};
use renderer_content::store::Store;

/// What is open: the place behind it, and what stands between what is in it.
#[derive(Clone, Copy)]
struct Open {
    end: usize,
    between: Between,
    close: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
enum Between {
    /// White space, and what the items say.
    Items,
    /// The same, in a colour, whose numbers have more digits.
    Color,
    /// The arguments of a mathematical function.
    Commas,
    /// Those of `anchor()` and `anchor-size()`: a name and a side stand beside each other.
    Anchor,
    Sum,
    Product,
    /// What is subtracted or divided by, whose sign stands before it.
    Nothing,
}

struct Writer<'a> {
    store: &'a Store,
    values: &'a Values,
    items: &'a [Item],
    to: Vec<u16>,
    in_color: bool,
    /// Each number has all its digits.
    is_exact: bool,
}

/// The value as the CSSOM writes it. Its items name what stands in `values`.
pub fn write(store: &Store, values: &Values, items: &[Item]) -> Vec<u16> {
    text(store, values, items, false)
}

/// The same with numbers that say all that they are, for a value that is to be read again.
pub fn write_exactly(store: &Store, values: &Values, items: &[Item]) -> Vec<u16> {
    text(store, values, items, true)
}

fn text(store: &Store, values: &Values, items: &[Item], is_exact: bool) -> Vec<u16> {
    let mut writer = Writer {
        store,
        values,
        items,
        to: Vec::new(),
        in_color: false,
        is_exact,
    };
    writer.write();
    writer.to
}

/// The items that the one at `at` is with all that is in it.
pub fn behind(items: &[Item], at: usize) -> usize {
    // An operator says how many operands it has, a function how many items.
    let mut left = 1;
    let mut at = at;
    while left > 0 {
        left -= 1;
        match items[at] {
            Item::Function(_, len) | Item::Names(len) | Item::Calc(len) => at += len as usize,
            Item::Sum(count) | Item::Product(count) => left += count as usize,
            Item::Negate | Item::Invert => left += 1,
            _ => {}
        }
        at += 1;
    }
    at
}

/// What stands between the commas of a list, or of the arguments of a function; one in a function belongs to that.
pub fn between_commas(items: &[Item]) -> Vec<&[Item]> {
    let (mut all, mut start, mut at) = (Vec::new(), 0, 0);
    while at < items.len() {
        if items[at] == Item::Comma {
            all.push(&items[start..at]);
            start = at + 1;
        }
        at = behind(items, at);
    }
    all.push(&items[start..]);
    all
}

impl Writer<'_> {
    fn put(&mut self, text: &str) {
        self.to.extend(text.encode_utf16());
    }

    fn write(&mut self) {
        let mut open: Vec<Open> = Vec::new();
        let mut at = 0;
        // Whether something stands before the item in what is open.
        let mut first = true;
        loop {
            while let Some(last) = open.last().filter(|open| open.end == at) {
                self.put(last.close);
                open.pop();
                first = false;
            }
            let Some(item) = self.items.get(at).copied() else {
                break;
            };
            let between = open.last().map_or(Between::Items, |open| open.between);
            let mut negative = false;
            if !first {
                negative = between == Between::Sum && self.is_negative(at);
                let text = match between {
                    Between::Items | Between::Color
                        if matches!(item, Item::Comma | Item::Slash) =>
                    {
                        ""
                    }
                    Between::Items | Between::Color => " ",
                    Between::Anchor if self.stands_beside(at) => " ",
                    Between::Commas | Between::Anchor => ", ",
                    Between::Sum if negative => " - ",
                    Between::Sum => " + ",
                    Between::Product if item == Item::Invert => " / ",
                    Between::Product => " * ",
                    Between::Nothing => "",
                };
                self.put(text);
            }
            first = false;
            self.in_color = between == Between::Color;
            let within = matches!(between, Between::Sum | Between::Product | Between::Nothing);
            let end = behind(self.items, at);
            at += 1;
            let opened = |between, close| Open {
                end,
                between,
                close,
            };
            match item {
                Item::Function(kw::SRGB, len) => {
                    let end = at + len as usize;
                    let color = color::rounded(&self.items[at..end], self.values);
                    self.one(Item::Color(color), false);
                    at = end;
                }
                Item::Function(name, _) => {
                    let grammar = Grammar::get();
                    self.put(grammar.keywords.name(name));
                    self.put("(");
                    let between = match name {
                        kw::ANCHOR | kw::ANCHOR_SIZE => Between::Anchor,
                        kw::LAB | kw::LCH | kw::OKLAB | kw::OKLCH | kw::COLOR => Between::Color,
                        _ if (kw::CALC..=kw::WEBKIT_CALC).contains(&name) => Between::Commas,
                        _ => Between::Items,
                    };
                    open.push(opened(between, ")"));
                    first = true;
                }
                Item::Names(_) => {
                    self.put("[");
                    open.push(opened(Between::Items, "]"));
                    first = true;
                }
                Item::Calc(_) => {
                    self.put("calc(");
                    open.push(opened(Between::Items, ")"));
                    first = true;
                }
                Item::Sum(_) | Item::Product(_) => {
                    let between = if matches!(item, Item::Sum(_)) {
                        Between::Sum
                    } else {
                        Between::Product
                    };
                    if within {
                        self.put("(");
                    }
                    open.push(opened(between, if within { ")" } else { "" }));
                    first = true;
                }
                Item::Negate | Item::Invert => {
                    if item == Item::Negate && !negative {
                        self.put("-1 * ");
                    }
                    open.push(opened(Between::Nothing, ""));
                    first = true;
                }
                _ => self.one(item, negative),
            }
        }
    }

    /// Whether a term of a sum is written behind a minus.
    fn is_negative(&self, at: usize) -> bool {
        let item = self.items[at];
        item == Item::Negate
            || self
                .values
                .number(item)
                .is_some_and(|(value, _)| value.is_sign_negative() && value.is_finite())
    }

    /// Whether an anchor's name stands before the item, and the item is the side or the size.
    fn stands_beside(&self, at: usize) -> bool {
        let named = matches!(self.items[at - 1], Item::Ident(_));
        named
            && match self.items[at] {
                Item::Keyword(_) => true,
                Item::Numeric(Unit::Percent, ..) | Item::Wide(Unit::Percent, _) => {
                    matches!(self.items[at - 2], Item::Function(kw::ANCHOR, _))
                }
                _ => false,
            }
    }

    /// An item that has none in it.
    fn one(&mut self, item: Item, negated: bool) {
        match item {
            Item::Keyword(keyword) => self.keyword(keyword),
            Item::Ident(name) => identifier(self.store.text(name).units(), &mut self.to),
            Item::String(text) => string(self.values.texts[text as usize].units(), &mut self.to),
            Item::Url(text) => {
                self.put("url(");
                string(self.values.texts[text as usize].units(), &mut self.to);
                self.put(")");
            }
            // cssom-1 §6.7.2: what waits for a shorthand has no text of its own.
            Item::Shorthand(..) => {}
            Item::Tokens(text) => self.to.extend(self.values.texts[text as usize].units()),
            Item::Comma => self.put(","),
            Item::Slash => self.put(" /"),
            Item::Color(bytes) => {
                let mut text = String::new();
                color::write(bytes, &mut text);
                self.put(&text);
            }
            Item::Numeric(..) | Item::Wide(..) => {
                let (value, unit) = self.values.number(item).expect("it is a number");
                self.number(if negated { -value } else { value }, unit);
            }
            _ => unreachable!("{item:?} holds others"),
        }
    }

    fn keyword(&mut self, keyword: Keyword) {
        self.put(Grammar::get().keywords.name(keyword));
    }

    fn number(&mut self, value: f64, unit: Unit) {
        let mut text = String::new();
        if unit == Unit::Integer {
            text = format!("{value}");
        } else if !value.is_finite() {
            // css-values-4 §10.13: a number that is none is written as a product.
            text.push_str(if value.is_nan() {
                "NaN"
            } else if value > 0.0 {
                "infinity"
            } else {
                "-infinity"
            });
            if unit != Unit::Number {
                text.push_str(" * 1");
            }
        } else {
            if self.is_exact {
                text = format!("{value}");
            } else if self.in_color {
                numeric::write_as_script(value, &mut text);
            } else {
                numeric::write(value, &mut text);
            }
        }
        self.put(&text);
        if unit != Unit::Number || value.is_finite() {
            self.put(unit.name());
        }
    }
}
