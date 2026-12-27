//! Where a parser stands that rests for more input: which text goes on there, for whoever writes the rest of it.

use crate::reader::State;
use crate::{NUMBERS, Parser, STATE, tree};
use renderer_heap::{Mem, Ref};
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// Where the next character goes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Place {
    /// Between two tags.
    Markup,
    /// In a start tag of this name, as it is written, beside the values of its attributes. None before the name is whole.
    Tag(Option<Name>),
    /// In the value of an attribute of a tag, both by their names, and in this quote.
    Value {
        tag: Name,
        attribute: Name,
        quote: char,
    },
    Comment,
    CData,
    Instruction,
    /// In an end tag, a reference or a declaration.
    Elsewhere,
}

impl Parser {
    pub fn place(store: &Store, mem: &Mem, r: Ref<Parser>) -> Place {
        let of = mem.get(r);
        let numbers: [u32; NUMBERS] =
            std::array::from_fn(|at| of.numbers.get(mem, at as u32).unwrap_or(0));
        let part = |at: u32| match of.texts.get(mem, at) {
            Some(part) => text::whole(store, mem, part).to_string(),
            None => String::new(),
        };
        // `load` says which text is which.
        let name = |at: u32| {
            let (prefix, local) = (part(at), part(at + 1));
            store.name(&match prefix.is_empty() {
                true => local,
                false => format!("{prefix}:{local}"),
            })
        };
        let (tag, attribute) = (3, 5);
        match State::of(numbers[STATE] as u8) {
            State::Content => Place::Markup,
            State::TagName => Place::Tag(None),
            State::InTag | State::AttributeName | State::BehindAttributeValue => {
                Place::Tag(Some(name(tag)))
            }
            State::AttributeValue => match tree::quote_of(numbers[QUOTE]) {
                Some(quote) => Place::Value {
                    tag: name(tag),
                    attribute: name(attribute),
                    quote: if quote == crate::lexer::Token::Single {
                        '\''
                    } else {
                        '"'
                    },
                },
                None => Place::Elsewhere,
            },
            State::Comment => Place::Comment,
            State::CData => Place::CData,
            State::InstructionTarget | State::InstructionData => Place::Instruction,
            _ => Place::Elsewhere,
        }
    }
}

/// Where the quote is among the numbers.
const QUOTE: usize = 15;
