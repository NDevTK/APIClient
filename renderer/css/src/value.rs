//! What a value is kept as: a row of items of eight bytes, in the order in which the CSSOM writes them. A function's item stands
//! before its arguments and says how many items they are, so a value of any depth is one flat row, and what reads it holds no
//! stack that the page chooses.

use crate::keywords::Keyword;
use crate::numeric::{Digits, Unit};
use renderer_base::Text;
use renderer_content::store::Name;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Keyword(Keyword),
    /// A number: digits and a power of ten.
    Numeric(Unit, i16, i32),
    /// One that takes more digits, by its index in `Values::wide`.
    Wide(Unit, u32),
    /// An sRGB colour that has been written in one of its old forms: red, green, blue and alpha.
    Color([u8; 4]),
    /// A name that the author chose.
    Ident(Name),
    /// By their index in `Values::texts`.
    String(u32),
    Url(u32),
    /// Tokens as they stand in the text, likewise.
    Tokens(u32),
    /// The tokens of a shorthand, by its place among the properties, that hold a substitution. Its longhands wait for it.
    Shorthand(u16, u32),
    Comma,
    Slash,
    /// A function and the number of items in it.
    Function(Keyword, u32),
    /// `[ ]` and the number of items in it.
    Names(u32),
    /// A calculation that is no function by itself, and the number of items in it: one node of a tree, each before what it is of.
    Calc(u32),
    /// css-values-4 §10.10.1's operator nodes: a sum and a product of so many, and what is subtracted and divided by.
    Sum(u32),
    Product(u32),
    Negate,
    Invert,
}

/// Where a value stands in `Values::items`.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Value {
    pub start: u32,
    pub len: u32,
}

/// A row of values, and what their items name.
#[derive(Clone, Default, Debug)]
pub struct Values {
    pub items: Vec<Item>,
    pub wide: Vec<f64>,
    pub texts: Vec<Text>,
}

impl Values {
    pub fn get(&self, value: Value) -> &[Item] {
        &self.items[value.start as usize..][..value.len as usize]
    }

    /// The item of a number.
    pub fn numeric(&mut self, value: f64, unit: Unit) -> Item {
        if value.is_finite()
            && let Some(Digits { digits, scale }) = Digits::of(value)
        {
            return Item::Numeric(unit, scale, digits);
        }
        self.wide(value, unit)
    }

    pub fn wide(&mut self, value: f64, unit: Unit) -> Item {
        self.wide.push(value);
        Item::Wide(unit, self.wide.len() as u32 - 1)
    }

    /// The number that an item is.
    pub fn number(&self, item: Item) -> Option<(f64, Unit)> {
        match item {
            Item::Numeric(unit, scale, digits) => Some((Digits { digits, scale }.value(), unit)),
            Item::Wide(unit, at) => Some((self.wide[at as usize], unit)),
            _ => None,
        }
    }

    pub fn text(&mut self, text: Text) -> u32 {
        self.texts.push(text);
        self.texts.len() as u32 - 1
    }

    pub fn put(&mut self, items: &[Item]) -> Value {
        let start = self.items.len() as u32;
        self.items.extend_from_slice(items);
        Value {
            start,
            len: items.len() as u32,
        }
    }

    /// The items with what they name, which stands in `from`, put here.
    pub fn copy(&mut self, from: &Values, items: &[Item]) -> Vec<Item> {
        let copied = items.iter().map(|item| match *item {
            Item::Wide(unit, at) => {
                self.wide.push(from.wide[at as usize]);
                Item::Wide(unit, self.wide.len() as u32 - 1)
            }
            Item::String(at) => Item::String(self.text(from.texts[at as usize].clone())),
            Item::Url(at) => Item::Url(self.text(from.texts[at as usize].clone())),
            Item::Tokens(at) => Item::Tokens(self.text(from.texts[at as usize].clone())),
            Item::Shorthand(of, at) => {
                Item::Shorthand(of, self.text(from.texts[at as usize].clone()))
            }
            item => item,
        });
        copied.collect()
    }
}
