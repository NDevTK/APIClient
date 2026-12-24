//! css-syntax-3 §4 Tokenization: what a token is, and what its text says. A token is a place in the text and holds no copy of it.

use crate::unit::{CR, LF, REPLACEMENT, Unit, is_digit, is_hex, is_newline, is_space, lower};
use renderer_base::number::{Decimal, Exponent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Ident,
    Function,
    AtKeyword,
    Hash,
    String,
    BadString,
    Url,
    BadUrl,
    Delim,
    Number,
    Percentage,
    Dimension,
    Whitespace,
    Cdo,
    Cdc,
    Colon,
    Semicolon,
    Comma,
    OpenRound,
    OpenSquare,
    OpenCurly,
    CloseRound,
    CloseSquare,
    CloseCurly,
}

pub mod flag {
    /// The text is not the token's value as it stands: an escape, a U+0000 or a lone surrogate is in it.
    pub const ALTERED: u8 = 1;
    /// On a hash token: its type flag is "id".
    pub const ID: u8 = 2;
    /// On a number, a percentage and a dimension: the type flag is "integer", and the number has a sign written.
    pub const INTEGER: u8 = 4;
    pub const SIGNED: u8 = 8;
    /// On a string and a url: the text ended first.
    pub const UNCLOSED: u8 = 16;
}

/// A token. A comment is none: between two tokens it lies where one ends before the next begins.
#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub start: u32,
    pub end: u32,
    /// Of what opens a block or a function, the index of the token that closes it, or the number of tokens where none does.
    /// Of a number, a percentage and a dimension, where the number ends, and of a url, where its value does.
    pub link: u32,
    pub kind: Kind,
    pub flags: u8,
}

impl Token {
    #[inline(always)]
    pub fn has(self, flag: u8) -> bool {
        self.flags & flag != 0
    }

    /// Whether it opens a block or a function.
    #[inline(always)]
    pub fn opens(self) -> bool {
        use Kind::{Function, OpenCurly, OpenRound, OpenSquare};
        matches!(self.kind, Function | OpenRound | OpenSquare | OpenCurly)
    }

    /// The units of its name: an ident's, a function's without its parenthesis, a hash's and an at-keyword's without the sign
    /// before it, a dimension's unit.
    pub fn name(self) -> std::ops::Range<usize> {
        let (start, end) = (self.start as usize, self.end as usize);
        match self.kind {
            Kind::Ident => start..end,
            Kind::Function => start..end - 1,
            Kind::AtKeyword | Kind::Hash => start + 1..end,
            Kind::Dimension => self.link as usize..end,
            kind => unreachable!("a {kind:?} token has no name"),
        }
    }
}

/// A text, of which a token names a place.
pub struct Source<'a, U> {
    pub units: &'a [U],
}

impl<U> Clone for Source<'_, U> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<U> Copy for Source<'_, U> {}

impl<'a, U: Unit> Source<'a, U> {
    #[inline(always)]
    pub fn at(self, at: usize) -> Option<u16> {
        self.units.get(at).map(|u| u.unit())
    }

    /// Whether the token's name is `name`, an ASCII one in lower case, whatever the case of either.
    pub fn is(self, token: Token, name: &str) -> bool {
        let units = &self.units[token.name()];
        if token.has(flag::ALTERED) {
            let value = self.name(token);
            return value.len() == name.len()
                && value
                    .iter()
                    .zip(name.bytes())
                    .all(|(u, b)| lower(*u) == u16::from(b));
        }
        units.len() == name.len()
            && units
                .iter()
                .zip(name.bytes())
                .all(|(u, b)| lower(u.unit()) == u16::from(b))
    }

    /// Whether it is the delimiter `c`.
    #[inline]
    pub fn is_delim(self, token: Token, c: u8) -> bool {
        token.kind == Kind::Delim && self.at(token.start as usize) == Some(u16::from(c))
    }

    /// The value of the token's name.
    pub fn name(self, token: Token) -> Vec<u16> {
        self.unescaped(token.name(), token)
    }

    /// `name` as the store takes it.
    pub fn name_text(self, token: Token) -> renderer_base::Text {
        if token.has(flag::ALTERED) {
            return renderer_base::Text::from_units(&self.name(token));
        }
        U::text(&self.units[token.name()])
    }

    /// The value of a string or a url token.
    pub fn text(self, token: Token) -> Vec<u16> {
        let (mut start, mut end) = (token.start as usize, token.end as usize);
        match token.kind {
            Kind::String => {
                start += 1;
                end -= usize::from(!token.has(flag::UNCLOSED));
            }
            Kind::Url => {
                // Its name may be spelled with escapes, which have no parenthesis unescaped.
                let open = self.units[start..end]
                    .iter()
                    .position(|u| u.unit() == u16::from(b'('));
                start += open.expect("a url token has its parenthesis") + 1;
                end = token.link as usize;
                while start < end && is_space(self.units[start].unit()) {
                    start += 1;
                }
            }
            kind => unreachable!("a {kind:?} token has no text"),
        }
        self.unescaped(start..end, token)
    }

    fn unescaped(self, range: std::ops::Range<usize>, token: Token) -> Vec<u16> {
        let units = self.units[range.clone()].iter().map(|u| u.unit());
        if !token.has(flag::ALTERED) {
            return units.collect();
        }
        let mut value = Vec::with_capacity(range.len());
        let mut at = range.start;
        while at < range.end {
            match self.units[at].unit() {
                // A string alone has a newline or its text's end behind it, which stand for nothing.
                0x5C if at + 1 == range.end && token.kind == Kind::String => at += 1,
                0x5C if self.at(at + 1).is_some_and(is_newline) => at = self.newline_end(at + 1),
                0x5C => {
                    let (code, end) = self.escape(at + 1);
                    let mut pair = [0; 2];
                    value.extend_from_slice(code.encode_utf16(&mut pair));
                    at = end;
                }
                0 => {
                    value.push(REPLACEMENT);
                    at += 1;
                }
                unit @ 0xD800..=0xDFFF => {
                    let next = self.at(at + 1).filter(|_| at + 1 < range.end);
                    match (unit, next) {
                        (0xD800..=0xDBFF, Some(low @ 0xDC00..=0xDFFF)) => {
                            value.extend([unit, low]);
                            at += 2;
                        }
                        _ => {
                            value.push(REPLACEMENT);
                            at += 1;
                        }
                    }
                }
                unit => {
                    value.push(unit);
                    at += 1;
                }
            }
        }
        value
    }

    /// The place behind the newline at `at`, which two units may be.
    pub(crate) fn newline_end(self, at: usize) -> usize {
        at + 1 + usize::from(self.at(at) == Some(CR) && self.at(at + 1) == Some(LF))
    }

    /// §4.3.7 Consume an escaped code point, whose reverse solidus stands before `at`: the code point and the place behind it.
    pub(crate) fn escape(self, at: usize) -> (char, usize) {
        let Some(unit) = self.at(at) else {
            return (char::REPLACEMENT_CHARACTER, at);
        };
        if !is_hex(unit) {
            let low = self.at(at + 1).filter(|low| matches!(low, 0xDC00..=0xDFFF));
            let pair = match (unit, low) {
                (0xD800..=0xDBFF, Some(low)) => {
                    char::decode_utf16([unit, low]).next().and_then(Result::ok)
                }
                _ => None,
            };
            if let Some(c) = pair {
                return (c, at + 2);
            }
            let c = char::from_u32(unit.into()).filter(|c| *c != '\0');
            return (c.unwrap_or(char::REPLACEMENT_CHARACTER), at + 1);
        }
        let (mut code, mut end) = (0, at);
        while let Some(digit) = self
            .at(end)
            .filter(|_| end < at + 6)
            .and_then(|u| char::from_u32(u.into())?.to_digit(16))
        {
            code = code * 16 + digit;
            end += 1;
        }
        if self.at(end).is_some_and(is_space) {
            end = self.newline_end(end);
        }
        let code = char::from_u32(code).filter(|c| *c != '\0');
        (code.unwrap_or(char::REPLACEMENT_CHARACTER), end)
    }

    /// §4.3.13 Consume a number: the value of a number, a percentage or a dimension.
    pub fn number(self, token: Token) -> f64 {
        let units = &self.units[token.start as usize..token.link as usize];
        // Up to 15 digits and a power of ten a double has exactly take one rounding.
        const POWERS: [f64; 16] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
        ];
        let (mut whole, mut behind, mut point) = (0u64, 0usize, false);
        let mut negative = false;
        for unit in units {
            match unit.unit() {
                unit if is_digit(unit) && whole < 100_000_000_000_000 && behind < 15 => {
                    whole = whole * 10 + u64::from(unit - 0x30);
                    behind += usize::from(point);
                }
                0x2E => point = true,
                0x2B => {}
                0x2D => negative = true,
                _ => return self.long_number(units),
            }
        }
        let value = whole as f64 / POWERS[behind];
        if negative { -value } else { value }
    }

    /// `number` for any numeral.
    #[cold]
    fn long_number(self, units: &[U]) -> f64 {
        let mut decimal = Decimal::default();
        let mut exponent = Exponent::default();
        let (mut in_exponent, mut negative) = (false, false);
        for unit in units.iter().map(|u| u.unit()) {
            match unit {
                0x2B => {}
                0x2D if in_exponent => exponent.negative = true,
                0x2D => negative = true,
                0x2E => decimal.point(),
                0x45 | 0x65 => in_exponent = true,
                digit if in_exponent => exponent.digit(u32::from(digit) - 0x30),
                digit => decimal.digit(u32::from(digit) - 0x30),
            }
        }
        let value = decimal.value(exponent.value());
        if negative { -value } else { value }
    }
}
