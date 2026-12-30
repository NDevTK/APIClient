//! ECMAScript §12 ECMAScript Language: Lexical Grammar, with Annex B.1's additions, over the units of a text.
//!
//! The lexer reads one token at a time and rests inside one that is long: `read` answers false with its state complete, and
//! goes on where it was at the next call. The parser asks for a token again where the grammar's goal symbol is another than
//! the lexer assumed: a slash that begins a regular expression, and a brace that ends a template's substitution.

use renderer_base::hash::Seeded;
use renderer_base::number::{Binary, Decimal, Exponent};
use renderer_base::{Text, Work};
use renderer_content::store::{Name, Store};
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Arc;

/// A unit of a source text in one of `Text`'s two forms, so that a lexer is made for each and asks at no unit which it is.
pub trait Unit: Copy + Eq + Hash + 'static {
    fn of(text: &Text) -> &[Self];
    fn code(self) -> u32;
    fn text(units: &[Self]) -> Text;
}

impl Unit for u8 {
    fn of(text: &Text) -> &[u8] {
        match text {
            Text::Latin1(units) => units,
            Text::Units(_) => panic!("a lexer of bytes was given a text of 16-bit units"),
        }
    }

    #[inline(always)]
    fn code(self) -> u32 {
        u32::from(self)
    }

    fn text(units: &[u8]) -> Text {
        Text::Latin1(units.into())
    }
}

impl Unit for u16 {
    fn of(text: &Text) -> &[u16] {
        match text {
            Text::Units(units) => units,
            Text::Latin1(_) => panic!("a lexer of 16-bit units was given a text of bytes"),
        }
    }

    #[inline(always)]
    fn code(self) -> u32 {
        u32::from(self)
    }

    fn text(units: &[u16]) -> Text {
        Text::from_units(units)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Token {
    End,
    /// An IdentifierName, reserved words included.
    Word(Name),
    /// A PrivateIdentifier, without its `#`.
    Private(Name),
    Text(Name),
    Number(f64),
    /// A BigInt literal's digits with their radix prefix, without separators and the `n`.
    BigInt(Name),
    /// A punctuator, its characters from the lowest byte up.
    Mark(u32),
    /// A template up to its next substitution or its end (`last`). `cooked` is `None` where an escape is not one, which
    /// only a tagged template may hold: `Lexer::bad_escape` says what is wrong with it.
    Template {
        cooked: Option<Name>,
        raw: Name,
        last: bool,
    },
    Regexp {
        pattern: Name,
        flags: Name,
    },
}

/// The token of a punctuator.
pub const fn mark(text: &str) -> u32 {
    let bytes = text.as_bytes();
    let mut v = 0;
    let mut i = bytes.len();
    while i > 0 {
        i -= 1;
        v = v << 8 | bytes[i] as u32;
    }
    v
}

/// An early error: the unit of the source it is at, and V8's words for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    pub at: usize,
    pub reason: Cow<'static, str>,
}

impl SyntaxError {
    pub fn new(at: usize, reason: impl Into<Cow<'static, str>>) -> SyntaxError {
        SyntaxError {
            at,
            reason: reason.into(),
        }
    }
}

const UNEXPECTED: &str = "Invalid or unexpected token";

/// The names this source has used, so that one is asked of the store, behind its lock, once.
type Names<U> = HashMap<Box<[U]>, Name, Seeded>;

/// Where a token's reading stands. Every state but `Between` is inside of the token at `Lexer::start`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Scan {
    /// Between two tokens, and `Lexer::token` is the one read last.
    Between,
    /// Before the next token's first unit.
    Space,
    LineComment,
    BlockComment,
    Word {
        private: bool,
    },
    /// A word with an escape, whose units are in `Lexer::cooked`.
    EscapedWord {
        private: bool,
    },
    Text {
        quote: u32,
    },
    Template,
    /// The digits of a number from `first` on.
    Digits {
        radix: u32,
        part: Part,
        first: usize,
    },
    /// The body, within a class or not, and then the flags.
    Regexp {
        class: bool,
    },
    RegexpFlags {
        body: usize,
    },
}

/// The part of a number its digits belong to.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Whole,
    Fraction,
    Exponent,
}

/// What a strict text may not hold, and where it stands: found out before a `"use strict"` behind it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Legacy {
    pub at: usize,
    pub reason: &'static str,
}

const OCTAL_LITERAL: &str = "Octal literals are not allowed in strict mode.";
const OCTAL_ESCAPE: &str = "Octal escape sequences are not allowed in strict mode.";
const LEADING_ZERO: &str = "Decimals with leading zeros are not allowed in strict mode.";
const AFTER_ZERO: &str = "Numeric separator can not be used after leading 0.";
const ESCAPED_EIGHT: &str = "\\8 and \\9 are not allowed in strict mode.";

pub struct Lexer<U> {
    source: Arc<Text>,
    names: Names<U>,
    /// A module has no comments in HTML's form: Annex B.1.1.
    module: bool,
    scan: Scan,
    /// Past the last unit read.
    pub at: usize,
    /// The token read last, where it begins, and whether a line ended before it: §12.10 Automatic Semicolon Insertion asks.
    pub token: Token,
    pub start: usize,
    pub after_line: bool,
    /// Whether the token, a word or a text, holds an escape. Such a word is no keyword, and such a text no directive.
    pub escaped: bool,
    /// What the token holds that a strict text may not.
    pub legacy: Option<Legacy>,
    /// What is wrong with an escape of the template read last.
    pub bad_escape: Option<SyntaxError>,
    /// The address that the last comment of a source that has one gives it: see `says`.
    pub said: Option<Name>,
    /// The end of the token before.
    pub end_before: usize,
    cooked: Vec<u16>,
    raw: Vec<u16>,
    /// The number read, as each of its radix keeps it.
    decimal: Decimal,
    exponent: Exponent,
    binary: Binary,
}

/// Units read between two looks at the work left.
const PIECE: usize = 1024;
/// Units of a source a unit of work reads.
const UNITS_PER_WORK: usize = 4;

const WORD_START: u8 = 1;
const WORD: u8 = 2;
const SPACE: u8 = 4;
const LINE_END: u8 = 8;
/// A punctuator that is of no longer one.
const SINGLE: u8 = 16;

/// What an ASCII unit may be.
const ASCII: [u8; 128] = {
    let mut kinds = [0; 128];
    let mut c = 0;
    while c < 128 {
        kinds[c] = match c as u8 {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' => WORD_START | WORD,
            b'0'..=b'9' => WORD,
            b'\t' | 0x0B | 0x0C | b' ' => SPACE,
            b'\n' | b'\r' => LINE_END,
            b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'~' | b':' => SINGLE,
            _ => 0,
        };
        c += 1;
    }
    kinds
};

/// What a unit is by `ASCII`, and nothing where it is none.
#[inline(always)]
fn kind_of(c: u32) -> u8 {
    ASCII.get(c as usize).copied().unwrap_or(0)
}

fn is_line_end(c: u32) -> bool {
    matches!(c, 0x0A | 0x0D | 0x2028 | 0x2029)
}

/// §12.2 White Space.
fn is_space(c: u32) -> bool {
    match ASCII.get(c as usize) {
        Some(kind) => kind & SPACE != 0,
        None => c == 0xFEFF || unicode::is_space_separator(c),
    }
}

fn is_word_start(c: u32) -> bool {
    match ASCII.get(c as usize) {
        Some(kind) => kind & WORD_START != 0,
        None => unicode::is_id_start(c),
    }
}

fn is_word(c: u32) -> bool {
    match ASCII.get(c as usize) {
        Some(kind) => kind & WORD != 0,
        None => unicode::is_id_continue(c),
    }
}

fn digit(c: u32, radix: u32) -> Option<u32> {
    char::from_u32(c).and_then(|c| c.to_digit(radix))
}

fn push(units: &mut Vec<u16>, c: u32) {
    match char::from_u32(c) {
        Some(c) => units.extend_from_slice(c.encode_utf16(&mut [0; 2])),
        None => {
            units.push(u16::try_from(c).expect("a code point that is no character is a surrogate"))
        }
    }
}

impl<U: Unit> Lexer<U> {
    pub fn new(source: Arc<Text>, module: bool) -> Lexer<U> {
        // §12.5 Hashbang Comments: only at the first unit of a source.
        let units = U::of(&source);
        let hashbang =
            units.len() > 1 && units[0].code() == '#' as u32 && units[1].code() == '!' as u32;
        Lexer {
            source,
            names: Names::default(),
            module,
            scan: if hashbang {
                Scan::LineComment
            } else {
                Scan::Space
            },
            at: 0,
            token: Token::End,
            start: 0,
            // A comment in HTML's form that closes may stand at the first line's beginning too.
            after_line: true,
            escaped: false,
            legacy: None,
            bad_escape: None,
            said: None,
            end_before: 0,
            cooked: Vec::new(),
            raw: Vec::new(),
            decimal: Decimal::default(),
            exponent: Exponent::default(),
            binary: Binary::new(2),
        }
    }

    /// Leaves the token read last: the next `read` is of the one behind it.
    pub fn advance(&mut self) {
        debug_assert!(self.is_ready(), "a token was left while it is read");
        self.end_before = self.at;
        self.scan = Scan::Space;
        self.after_line = false;
    }

    /// Whether `token` stands.
    #[inline(always)]
    pub fn is_ready(&self) -> bool {
        self.scan == Scan::Between
    }

    /// Reads the slash that was read as a punctuator as a RegularExpressionLiteral: the goal symbol InputElementRegExp.
    pub fn as_regexp(&mut self) {
        debug_assert!(
            self.token == Token::Mark(mark("/")) || self.token == Token::Mark(mark("/=")),
            "a regular expression begins with a slash"
        );
        self.at = self.start + 1;
        self.scan = Scan::Regexp { class: false };
    }

    /// Reads on behind the brace that ends a substitution: the goal symbol InputElementTemplateTail.
    pub fn as_template_tail(&mut self) {
        debug_assert!(
            self.token == Token::Mark(mark("}")),
            "a substitution ends with a brace"
        );
        self.begin_template();
    }

    fn begin_template(&mut self) {
        self.at = self.start + 1;
        self.cooked.clear();
        self.raw.clear();
        self.bad_escape = None;
        self.scan = Scan::Template;
    }

    fn error<T>(&self, at: usize, reason: impl Into<Cow<'static, str>>) -> Result<T, SyntaxError> {
        Err(SyntaxError::new(at, reason))
    }

    /// The name of `source[from..to]`.
    fn name(&mut self, store: &Store, from: usize, to: usize) -> Name {
        let units = &U::of(&self.source)[from..to];
        if let Some(name) = self.names.get(units) {
            return *name;
        }
        let name = store.intern(U::text(units));
        self.names.insert(units.into(), name);
        name
    }

    fn done(&mut self, token: Token) -> Result<bool, SyntaxError> {
        self.token = token;
        self.scan = Scan::Between;
        Ok(true)
    }

    /// The code point at `at` and its length in units, a surrogate pair read as one.
    fn point(units: &[U], at: usize) -> Option<(u32, usize)> {
        let c = units.get(at)?.code();
        if c & 0xFC00 == 0xD800
            && let Some(low) = units.get(at + 1).map(|u| u.code())
            && low & 0xFC00 == 0xDC00
        {
            return Some((0x1_0000 + ((c & 0x3FF) << 10) + (low & 0x3FF), 2));
        }
        Some((c, 1))
    }

    /// Goes on with the token until it stands (true) or the work is done.
    pub fn read(&mut self, store: &Store, work: &mut Work) -> Result<bool, SyntaxError> {
        let source = self.source.clone();
        let units = U::of(&source);
        while !self.is_ready() {
            if work.is_done() {
                return Ok(false);
            }
            let from = self.at;
            let ready = match self.scan {
                Scan::Between => unreachable!("the loop ends between two tokens"),
                Scan::Space => self.space(units, store)?,
                Scan::LineComment => self.line_comment(units, store),
                Scan::BlockComment => self.block_comment(units)?,
                Scan::Word { private } => self.word(units, store, private)?,
                Scan::EscapedWord { private } => self.escaped_word(units, store, private)?,
                Scan::Text { quote } => self.text(units, store, quote)?,
                Scan::Template => self.template(units, store)?,
                Scan::Digits { radix, part, first } => {
                    self.digits(units, store, radix, part, first)?
                }
                Scan::Regexp { class } => self.regexp(units, class)?,
                Scan::RegexpFlags { body } => self.regexp_flags(units, store, body)?,
            };
            debug_assert!(
                ready == self.is_ready(),
                "a token's reading and its answer disagree"
            );
            work.charge((1 + (self.at - from) / UNITS_PER_WORK) as u64);
        }
        Ok(true)
    }

    fn space(&mut self, units: &[U], store: &Store) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        while self.at < end {
            let c = units[self.at].code();
            if is_line_end(c) {
                self.after_line = true;
            } else if !is_space(c) {
                return self.first(units, store, c);
            }
            self.at += 1;
        }
        if self.at == units.len() {
            self.start = self.at;
            return self.done(Token::End);
        }
        Ok(false)
    }

    /// A token or a comment from its first unit, `c`.
    fn first(&mut self, units: &[U], store: &Store, c: u32) -> Result<bool, SyntaxError> {
        self.start = self.at;
        self.escaped = false;
        self.legacy = None;
        // Most tokens are a word of ASCII or one of these marks.
        let kind = kind_of(c);
        if kind & SINGLE != 0 {
            self.at += 1;
            return self.done(Token::Mark(c));
        }
        if kind & WORD_START != 0 {
            let rest = &units[self.at..units.len().min(self.at + PIECE)];
            let length = rest.iter().position(|u| kind_of(u.code()) & WORD == 0);
            self.at += length.unwrap_or(rest.len());
            let ends = |u: &U| u.code() < 128 && u.code() != '\\' as u32;
            if length.is_some_and(|length| ends(&rest[length])) {
                return self.word_ends(store, false);
            }
            self.scan = Scan::Word { private: false };
            return Ok(false);
        }
        let rest = &units[self.at..];
        let is = |i: usize, c: char| rest.get(i).is_some_and(|u| u.code() == c as u32);
        match char::from_u32(c) {
            Some('/') if is(1, '/') => {
                self.at += 2;
                self.scan = Scan::LineComment;
                return Ok(false);
            }
            Some('/') if is(1, '*') => {
                self.at += 2;
                self.scan = Scan::BlockComment;
                return Ok(false);
            }
            // Annex B.1.1 HTML-like Comments.
            Some('<') if !self.module && is(1, '!') && is(2, '-') && is(3, '-') => {
                self.at += 4;
                self.scan = Scan::LineComment;
                return Ok(false);
            }
            Some('-') if !self.module && self.after_line && is(1, '-') && is(2, '>') => {
                self.at += 3;
                self.scan = Scan::LineComment;
                return Ok(false);
            }
            Some('"' | '\'') => {
                self.at += 1;
                self.cooked.clear();
                self.scan = Scan::Text { quote: c };
                return Ok(false);
            }
            Some('`') => {
                self.begin_template();
                return Ok(false);
            }
            Some('0'..='9') => return self.number(units),
            Some('.') if rest.get(1).is_some_and(|u| digit(u.code(), 10).is_some()) => {
                return self.number(units);
            }
            _ => {}
        }
        let private = c == '#' as u32;
        let (first, length) = match Self::point(units, self.at + usize::from(private)) {
            Some(point) => point,
            None => return self.error(self.at, UNEXPECTED),
        };
        if first == '\\' as u32 {
            self.at += usize::from(private);
            self.cooked.clear();
            self.scan = Scan::EscapedWord { private };
            return Ok(false);
        }
        if is_word_start(first) {
            self.at += usize::from(private) + length;
            self.scan = Scan::Word { private };
            return Ok(false);
        }
        self.punctuator(rest)
    }

    /// §12.8 Punctuators.
    fn punctuator(&mut self, rest: &[U]) -> Result<bool, SyntaxError> {
        let unit = |i: usize| rest.get(i).map_or(0, |u| u.code());
        let is = |i: usize, c: char| unit(i) == c as u32;
        let equals = |n: usize| n + usize::from(is(n, '='));
        let Some(c) = char::from_u32(unit(0)) else {
            return self.error(self.at, UNEXPECTED);
        };
        let length = match c {
            '.' => {
                if is(1, '.') && is(2, '.') {
                    3
                } else {
                    1
                }
            }
            '+' | '-' => {
                if is(1, c) {
                    2
                } else {
                    equals(1)
                }
            }
            '/' | '%' | '^' => equals(1),
            '=' if is(1, '>') => 2,
            '=' | '!' => {
                if is(1, '=') {
                    equals(2)
                } else {
                    1
                }
            }
            '*' | '&' | '|' | '<' => {
                if is(1, c) {
                    equals(2)
                } else {
                    equals(1)
                }
            }
            '>' => {
                let mut n = 1;
                while n < 3 && is(n, '>') {
                    n += 1;
                }
                equals(n)
            }
            '?' if is(1, '?') => equals(2),
            '?' if is(1, '.') && digit(unit(2), 10).is_none() => 2,
            '?' => 1,
            _ => return self.error(self.at, UNEXPECTED),
        };
        let token = (0..length).rev().fold(0, |v, i| v << 8 | unit(i));
        self.at += length;
        self.done(Token::Mark(token))
    }

    fn line_comment(&mut self, units: &[U], store: &Store) -> bool {
        let end = units.len().min(self.at + PIECE);
        match units[self.at..end]
            .iter()
            .position(|u| is_line_end(u.code()))
        {
            Some(length) => {
                self.at += length;
                self.scan = Scan::Space;
            }
            None => {
                self.at = end;
                if end == units.len() {
                    self.scan = Scan::Space;
                }
            }
        }
        if self.scan == Scan::Space {
            self.says(&units[self.start..self.at], store);
        }
        false
    }

    /// ECMA-426 §11 Extracting source map URLs has the form of such a comment, and Chrome reads `//# sourceURL=` so: one more behind the
    /// address, but white space, and the source has none.
    fn says(&mut self, comment: &[U], store: &Store) {
        let is = |unit: Option<&U>, of: &[u8]| {
            unit.is_some_and(|unit| of.iter().any(|byte| u32::from(*byte) == unit.code()))
        };
        let name = b"sourceURL=".iter().zip(4..);
        let begins = is(comment.get(1), b"/")
            && is(comment.get(2), b"#@")
            && comment.get(3).is_some_and(|unit| is_space(unit.code()));
        if !begins || !{ name }.all(|(byte, at)| is(comment.get(at), &[*byte])) {
            return;
        }
        let mut all = comment[14..]
            .split(|unit| is_space(unit.code()))
            .filter(|part| !part.is_empty());
        self.said = match (all.next(), all.next()) {
            (Some(address), None) => Some(store.intern(U::text(address))),
            _ => None,
        };
    }

    fn block_comment(&mut self, units: &[U]) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        while self.at < end {
            let c = units[self.at].code();
            self.at += 1;
            if c == '*' as u32 && units.get(self.at).is_some_and(|u| u.code() == '/' as u32) {
                self.at += 1;
                self.scan = Scan::Space;
                return Ok(false);
            }
            // §12.4 Comments: one with a line end in it is a line end to the syntactic grammar.
            self.after_line |= is_line_end(c);
        }
        if self.at == units.len() {
            return self.error(self.start, UNEXPECTED);
        }
        Ok(false)
    }

    fn word(&mut self, units: &[U], store: &Store, private: bool) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        while self.at < end {
            let (c, length) = Self::point(units, self.at).expect("a unit before the end");
            if c == '\\' as u32 {
                let from = self.start + usize::from(private);
                self.cooked.clear();
                for unit in &units[from..self.at] {
                    self.cooked.push(unit.code() as u16);
                }
                self.scan = Scan::EscapedWord { private };
                return Ok(false);
            }
            if !is_word(c) {
                return self.word_ends(store, private);
            }
            self.at += length;
        }
        if self.at >= units.len() {
            return self.word_ends(store, private);
        }
        Ok(false)
    }

    fn word_ends(&mut self, store: &Store, private: bool) -> Result<bool, SyntaxError> {
        let name = self.name(store, self.start + usize::from(private), self.at);
        self.done(if private {
            Token::Private(name)
        } else {
            Token::Word(name)
        })
    }

    /// §12.7 Names and Keywords: an escape in a name stands for a code point the name could hold itself.
    fn escaped_word(
        &mut self,
        units: &[U],
        store: &Store,
        private: bool,
    ) -> Result<bool, SyntaxError> {
        self.escaped = true;
        let end = units.len().min(self.at + PIECE);
        loop {
            let first = self.cooked.is_empty();
            let c = match Self::point(units, self.at) {
                Some((c, _)) if c == '\\' as u32 => {
                    let at = self.at;
                    self.at += 1;
                    let c = match units.get(self.at).map(|u| u.code()) {
                        Some(u) if u == 'u' as u32 => {
                            self.at += 1;
                            self.unicode_escape(units)
                        }
                        _ => None,
                    };
                    match c {
                        Some(c) if if first { is_word_start(c) } else { is_word(c) } => c,
                        Some(_) => return self.error(at, UNEXPECTED),
                        None => return self.error(at, "Invalid Unicode escape sequence"),
                    }
                }
                Some((c, length)) if is_word(c) => {
                    self.at += length;
                    c
                }
                _ => {
                    let name = store.intern(Text::from_units(&self.cooked));
                    return self.done(if private {
                        Token::Private(name)
                    } else {
                        Token::Word(name)
                    });
                }
            };
            push(&mut self.cooked, c);
            if self.at >= end && self.at < units.len() {
                return Ok(false);
            }
        }
    }

    /// The code point of the escape whose `\u` was read, and `at` past it: `None`, and `at` anywhere, where it is none.
    fn unicode_escape(&mut self, units: &[U]) -> Option<u32> {
        if units.get(self.at)?.code() != '{' as u32 {
            return self.hex_escape(units, 4);
        }
        self.at += 1;
        let from = self.at;
        let mut c = 0;
        loop {
            let unit = units.get(self.at)?.code();
            self.at += 1;
            if unit == '}' as u32 {
                return (self.at > from + 1).then_some(c);
            }
            c = c * 16 + digit(unit, 16)?;
            if c > 0x10_FFFF {
                return None;
            }
        }
    }

    fn hex_escape(&mut self, units: &[U], digits: usize) -> Option<u32> {
        let mut c = 0;
        for _ in 0..digits {
            c = c * 16 + digit(units.get(self.at)?.code(), 16)?;
            self.at += 1;
        }
        Some(c)
    }

    /// The escape behind the backslash at `at - 1`, of a string or a template: what it stands for, nothing for a line
    /// that goes on, or what is wrong with it. `at` is past what was read of it.
    fn escape(&mut self, units: &[U], template: bool) -> Result<Option<u32>, SyntaxError> {
        let at = self.at - 1;
        let Some((c, length)) = Self::point(units, self.at) else {
            return self.error(self.start, UNEXPECTED);
        };
        self.at += length;
        let next = units.get(self.at).map_or(0, |u| u.code());
        Ok(Some(match char::from_u32(c) {
            Some('n') => 0x0A,
            Some('t') => 0x09,
            Some('r') => 0x0D,
            Some('b') => 0x08,
            Some('f') => 0x0C,
            Some('v') => 0x0B,
            Some('\r') => {
                self.at += usize::from(next == '\n' as u32);
                return Ok(None);
            }
            Some('\n' | '\u{2028}' | '\u{2029}') => return Ok(None),
            Some('x') => match self.hex_escape(units, 2) {
                Some(c) => c,
                None => return self.error(at, "Invalid hexadecimal escape sequence"),
            },
            Some('u') => match self.unicode_escape(units) {
                Some(c) => c,
                None if units.get(at + 2).is_some_and(|u| u.code() == '{' as u32) => {
                    return self.error(at, "Undefined Unicode code-point");
                }
                None => return self.error(at, "Invalid Unicode escape sequence"),
            },
            Some('0') if digit(next, 10).is_none() => 0,
            Some('0'..='7') if template => {
                return self.error(
                    at,
                    "Octal escape sequences are not allowed in template strings.",
                );
            }
            Some('8' | '9') if template => {
                return self.error(at, "\\8 and \\9 are not allowed in template strings.");
            }
            // Annex B's LegacyOctalEscapeSequence: up to three digits, below 256.
            Some('0'..='7') => {
                self.legacy = self.legacy.or(Some(Legacy {
                    at,
                    reason: OCTAL_ESCAPE,
                }));
                let mut v = c - '0' as u32;
                for _ in 0..2 {
                    let more = units.get(self.at).and_then(|u| digit(u.code(), 8));
                    match more {
                        Some(d) if v * 8 + d < 256 => v = v * 8 + d,
                        _ => break,
                    }
                    self.at += 1;
                }
                v
            }
            Some('8' | '9') => {
                self.legacy = self.legacy.or(Some(Legacy {
                    at,
                    reason: ESCAPED_EIGHT,
                }));
                c
            }
            _ => c,
        }))
    }

    /// §12.9.4 String Literals.
    fn text(&mut self, units: &[U], store: &Store, quote: u32) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        if !self.escaped {
            let is_plain = |u: &U| {
                let c = u.code();
                c != quote && c != '\\' as u32 && c != '\n' as u32 && c != '\r' as u32
            };
            let rest = &units[self.at..end];
            self.at += rest.iter().take_while(|u| is_plain(u)).count();
        }
        while self.at < end {
            let c = units[self.at].code();
            if c == quote {
                let name = if self.escaped {
                    store.intern(Text::from_units(&self.cooked))
                } else {
                    self.name(store, self.start + 1, self.at)
                };
                self.at += 1;
                return self.done(Token::Text(name));
            }
            if c == '\n' as u32 || c == '\r' as u32 {
                break;
            }
            self.at += 1;
            if c == '\\' as u32 {
                if !self.escaped {
                    self.escaped = true;
                    for unit in &units[self.start + 1..self.at - 1] {
                        self.cooked.push(unit.code() as u16);
                    }
                }
                if let Some(c) = self.escape(units, false)? {
                    push(&mut self.cooked, c);
                }
            } else if self.escaped {
                self.cooked.push(c as u16);
            }
        }
        if self.at == units.len() || self.at < end {
            return self.error(self.start, UNEXPECTED);
        }
        Ok(false)
    }

    /// §12.9.6 Template Literal Lexical Components. A line end of the raw text and of the value is a line feed.
    fn template(&mut self, units: &[U], store: &Store) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        while self.at < end {
            let from = self.at;
            let c = units[self.at].code();
            self.at += 1;
            let next = units.get(self.at).map_or(0, |u| u.code());
            let last = c == '`' as u32;
            if last || (c == '$' as u32 && next == '{' as u32) {
                self.at += usize::from(!last);
                let raw = store.intern(Text::from_units(&self.raw));
                let cooked = match self.bad_escape {
                    None => Some(store.intern(Text::from_units(&self.cooked))),
                    Some(_) => None,
                };
                return self.done(Token::Template { cooked, raw, last });
            }
            if c == '\\' as u32 {
                match self.escape(units, true) {
                    Ok(Some(c)) => push(&mut self.cooked, c),
                    Ok(None) => {}
                    Err(_) if from + 1 == units.len() => break,
                    Err(error) => {
                        // The text goes on behind what the escape's first character names.
                        self.at = from + 2;
                        self.bad_escape.get_or_insert(error);
                    }
                }
                let mut i = from;
                while i < self.at {
                    let c = units[i].code();
                    i += 1;
                    if c == '\r' as u32 {
                        i += usize::from(units.get(i).is_some_and(|u| u.code() == '\n' as u32));
                        self.raw.push(0x0A);
                    } else {
                        self.raw.push(c as u16);
                    }
                }
            } else if c == '\r' as u32 {
                self.at += usize::from(next == '\n' as u32);
                self.raw.push(0x0A);
                self.cooked.push(0x0A);
            } else {
                self.raw.push(c as u16);
                self.cooked.push(c as u16);
            }
        }
        if self.at >= units.len() {
            return self.error(units.len(), "Unterminated template literal");
        }
        Ok(false)
    }

    /// §12.9.5 Regular Expression Literals: where the body ends. Its own syntax is the pattern's (renderer-regexp).
    fn regexp(&mut self, units: &[U], mut class: bool) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        while self.at < end {
            let c = units[self.at].code();
            if is_line_end(c) {
                break;
            }
            self.at += 1;
            match char::from_u32(c) {
                Some('\\') => {
                    if units.get(self.at).is_none_or(|u| is_line_end(u.code())) {
                        break;
                    }
                    self.at += 1;
                }
                Some('[') => class = true,
                Some(']') => class = false,
                Some('/') if !class => {
                    self.scan = Scan::RegexpFlags { body: self.at - 1 };
                    return Ok(false);
                }
                _ => {}
            }
        }
        if self.at >= units.len() || self.at < end {
            return self.error(self.start, "Invalid regular expression: missing /");
        }
        self.scan = Scan::Regexp { class };
        Ok(false)
    }

    fn regexp_flags(
        &mut self,
        units: &[U],
        store: &Store,
        body: usize,
    ) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        while self.at < end {
            let (c, length) = Self::point(units, self.at).expect("a unit before the end");
            if c == '\\' as u32 {
                return self.error(self.start, "Invalid regular expression flags");
            }
            if !is_word(c) {
                break;
            }
            self.at += length;
        }
        if self.at >= end && self.at < units.len() {
            return Ok(false);
        }
        let pattern = self.name(store, self.start + 1, body);
        let flags = self.name(store, body + 1, self.at);
        self.done(Token::Regexp { pattern, flags })
    }

    /// §12.9.3 Numeric Literals: what stands before the first digit that counts.
    fn number(&mut self, units: &[U]) -> Result<bool, SyntaxError> {
        let unit = |i: usize| units.get(i).map_or(0, |u| u.code());
        let zero = unit(self.at) == '0' as u32;
        let next = unit(self.at + 1);
        self.decimal = Decimal::default();
        self.exponent = Exponent::default();
        self.cooked.clear();
        let radix = match char::from_u32(next | 0x20) {
            _ if !zero => 10,
            Some('x') => 16,
            Some('o') => 8,
            Some('b') => 2,
            _ => 10,
        };
        if radix != 10 {
            self.binary = Binary::new(radix);
            self.cooked.push('0' as u16);
            self.cooked.push((next | 0x20) as u16);
            self.at += 2;
        } else if zero && next == '_' as u32 {
            return self.error(self.at + 1, AFTER_ZERO);
        } else if zero && digit(next, 10).is_some() {
            // Annex B's LegacyOctalIntegerLiteral, until a digit says that it is a NonOctalDecimalIntegerLiteral.
            self.binary = Binary::new(8);
            self.legacy = Some(Legacy {
                at: self.start,
                reason: OCTAL_LITERAL,
            });
        }
        self.scan = Scan::Digits {
            radix,
            part: Part::Whole,
            first: self.at,
        };
        Ok(false)
    }

    /// The digits of one part of a number, which NumericLiteralSeparators may part, and what stands behind them.
    fn digits(
        &mut self,
        units: &[U],
        store: &Store,
        radix: u32,
        part: Part,
        first: usize,
    ) -> Result<bool, SyntaxError> {
        let end = units.len().min(self.at + PIECE);
        let unit = |i: usize| units.get(i).map_or(0, |u| u.code());
        while self.at < end {
            let c = unit(self.at);
            if let Some(d) = digit(c, radix) {
                match part {
                    Part::Exponent => self.exponent.digit(d),
                    _ if radix != 10 => self.binary.digit(d),
                    _ => self.decimal.digit(d),
                }
                if part == Part::Whole {
                    self.cooked.push(c as u16);
                    if self.is_octal() {
                        if d < 8 {
                            self.binary.digit(d);
                        } else {
                            self.legacy = Some(Legacy {
                                at: self.start,
                                reason: LEADING_ZERO,
                            });
                        }
                    }
                }
            } else if c == '_' as u32 {
                if part == Part::Whole && self.legacy.is_some() {
                    return self.error(self.at, AFTER_ZERO);
                }
                let next = unit(self.at + 1);
                if next == '_' as u32 {
                    return self.error(
                        self.at + 1,
                        "Only one underscore is allowed as numeric separator",
                    );
                }
                if self.at == first {
                    return self.error(self.start, UNEXPECTED);
                }
                if digit(next, radix).is_none() {
                    return self.error(
                        self.at + 1,
                        "Numeric separators are not allowed at the end of numeric literals",
                    );
                }
            } else {
                return self.digits_end(units, store, radix, part, first);
            }
            self.at += 1;
        }
        if self.at == units.len() {
            return self.digits_end(units, store, radix, part, first);
        }
        Ok(false)
    }

    /// Whether the number is a LegacyOctalIntegerLiteral as far as it is read.
    fn is_octal(&self) -> bool {
        self.legacy.is_some_and(|l| l.reason == OCTAL_LITERAL)
    }

    /// Behind the digits of `part`: the literal's next part, or its end.
    fn digits_end(
        &mut self,
        units: &[U],
        store: &Store,
        radix: u32,
        part: Part,
        first: usize,
    ) -> Result<bool, SyntaxError> {
        let unit = |i: usize| units.get(i).map_or(0, |u| u.code());
        let is = |c: char| unit(self.at) == c as u32;
        if self.at == first && (part == Part::Exponent || radix != 10) {
            return self.error(self.start, UNEXPECTED);
        }
        if part == Part::Whole && self.legacy.is_none() && is('n') {
            self.at += 1;
            self.ends_number(units)?;
            let name = store.intern(Text::from_units(&self.cooked));
            return self.done(Token::BigInt(name));
        }
        if radix == 10 && !self.is_octal() && part != Part::Exponent {
            if part == Part::Whole && is('.') {
                self.at += 1;
                self.decimal.point();
                self.scan = Scan::Digits {
                    radix,
                    part: Part::Fraction,
                    first: self.at,
                };
                return Ok(false);
            }
            if is('e') || is('E') {
                self.at += 1;
                self.exponent.negative = unit(self.at) == '-' as u32;
                self.at += usize::from(self.exponent.negative || unit(self.at) == '+' as u32);
                self.scan = Scan::Digits {
                    radix,
                    part: Part::Exponent,
                    first: self.at,
                };
                return Ok(false);
            }
        }
        self.ends_number(units)?;
        self.done(Token::Number(if radix != 10 || self.is_octal() {
            self.binary.value()
        } else {
            self.decimal.value(self.exponent.value())
        }))
    }

    /// "The SourceCharacter immediately following a NumericLiteral must not be an IdentifierStart or DecimalDigit."
    fn ends_number(&self, units: &[U]) -> Result<(), SyntaxError> {
        match Self::point(units, self.at) {
            Some((c, _)) if c == '\\' as u32 || is_word_start(c) || digit(c, 10).is_some() => {
                self.error(self.at, UNEXPECTED)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tokens of `source`, read with `each` units of work a step.
    fn tokens(source: &str, each: u32) -> Result<Vec<String>, String> {
        fn run<U: Unit>(source: Arc<Text>, each: u32) -> Result<Vec<String>, String> {
            let store = Store::new();
            let mut lexer = Lexer::<U>::new(source, false);
            let mut all = Vec::new();
            loop {
                while !lexer
                    .read(&store, &mut Work::new(each))
                    .map_err(|e| format!("{}: {}", e.at, e.reason))?
                {}
                let name = |name| store.text(name).to_string();
                all.push(match lexer.token {
                    Token::End => return Ok(all),
                    Token::Word(n) => name(n),
                    Token::Private(n) => format!("#{}", name(n)),
                    Token::Text(n) => format!("{:?}", name(n)),
                    Token::Number(v) => format!("{v:?}"),
                    Token::BigInt(n) => format!("{}n", name(n)),
                    Token::Mark(m) => m
                        .to_le_bytes()
                        .iter()
                        .take_while(|b| **b != 0)
                        .map(|b| char::from(*b))
                        .collect(),
                    Token::Template { cooked, raw, last } => {
                        format!("{:?}{:?}{last}", cooked.map(name), name(raw))
                    }
                    Token::Regexp { pattern, flags } => {
                        format!("/{}/{}", name(pattern), name(flags))
                    }
                });
                lexer.advance();
            }
        }
        let text = Arc::new(Text::from(source));
        match &*text {
            Text::Latin1(_) => run::<u8>(text, each),
            Text::Units(_) => run::<u16>(text, each),
        }
    }

    #[track_caller]
    fn check(source: &str, expected: Result<&[&str], &str>) {
        for (source, each) in [
            (source.to_owned(), 1_000_000),
            (source.to_owned(), 1),
            (format!("{source}\n//\u{4E00}"), 1),
        ] {
            let got = tokens(&source, each);
            let expected = expected
                .map(|all| all.iter().map(|t| (*t).to_owned()).collect())
                .map_err(str::to_owned);
            assert_eq!(got, expected, "{source:?} in steps of {each}");
        }
    }

    #[test]
    fn punctuators_are_the_longest() {
        check(
            "a>>>=b>>>c>>=d?.5:e?.f??=g=>h**=i...j",
            Ok(&[
                "a", ">>>=", "b", ">>>", "c", ">>=", "d", "?", "0.5", ":", "e", "?.", "f", "??=",
                "g", "=>", "h", "**=", "i", "...", "j",
            ]),
        );
    }

    #[test]
    fn numbers_are_rounded_once() {
        check(
            "0 1.5e3 .5 5. 0x1F 0b101 0o17 017 089 1_000 0x20000000000001 0x20000000000003 10n 0xFFn 0x80000000000004000001",
            Ok(&[
                "0.0",
                "1500.0",
                "0.5",
                "5.0",
                "31.0",
                "5.0",
                "15.0",
                "15.0",
                "89.0",
                "1000.0",
                "9007199254740992.0",
                "9007199254740996.0",
                "10n",
                "0xFFn",
                "6.044629098073147e23",
            ]),
        );
        check(
            "1__0",
            Err("2: Only one underscore is allowed as numeric separator"),
        );
        check(
            "1_ ",
            Err("2: Numeric separators are not allowed at the end of numeric literals"),
        );
        check(
            "0_1",
            Err("1: Numeric separator can not be used after leading 0."),
        );
        check("3in", Err("1: Invalid or unexpected token"));
        check("01n", Err("2: Invalid or unexpected token"));
    }

    #[test]
    fn texts_and_their_escapes() {
        check(
            r#"'a\n\x41\u{1F600}\101\0\
b' "\8" "it's""#,
            Ok(&["\"a\\nA😀A\\0b\"", "\"8\"", "\"it's\""]),
        );
        check("'\\u{110000}'", Err("1: Undefined Unicode code-point"));
        check("'\\xg'", Err("1: Invalid hexadecimal escape sequence"));
        check("'a\n'", Err("0: Invalid or unexpected token"));
    }

    #[test]
    fn a_name_is_read_through_its_escapes() {
        check(
            r"\u0061b\u{63} caf\u00e9 #x_1 $\u200c",
            Ok(&["abc", "café", "#x_1", "$\u{200C}"]),
        );
        check(r"\u0030a", Err("0: Invalid or unexpected token"));
        check(r"a\x", Err("1: Invalid Unicode escape sequence"));
    }

    #[test]
    fn templates_keep_both_texts() {
        check("`a\r\n\\n${", Ok(&["Some(\"a\\n\\n\")\"a\\n\\\\n\"false"]));
        check("`\\u{`", Ok(&["None\"\\\\u{\"true"]));
        check("`\\01`", Ok(&["None\"\\\\01\"true"]));
    }

    #[test]
    fn comments_of_every_form() {
        check(
            "a<!--b\n--> c\n/* */ --> d\ne/*\n*/-->f\ng",
            Ok(&["a", "e", "g"]),
        );
        check("a --> b", Ok(&["a", "--", ">", "b"]));
        check("/* a", Err("0: Invalid or unexpected token"));
        assert_eq!(tokens("#!/bin/js\na", 1), Ok(vec!["a".to_owned()]));
    }

    #[test]
    fn a_long_token_rests_inside() {
        let long = "x".repeat(10_000);
        let digits = "7".repeat(10_000);
        for source in [
            format!("'{long}'"),
            format!("0x{digits}"),
            format!("0{digits}"),
            format!("{digits}n"),
            format!(".{digits}e{digits}"),
            format!("/*{long}*/a"),
            long.clone(),
            format!("`{long}`"),
        ] {
            let store = Store::new();
            let mut lexer = Lexer::<u8>::new(Arc::new(Text::from(&source[..])), false);
            let mut steps = 1;
            while !lexer.read(&store, &mut Work::new(100)).expect("a token") {
                steps += 1;
            }
            assert!(steps > 9, "{steps} steps over {} units", source.len());
        }
    }

    #[test]
    fn a_slash_is_read_again_as_a_regular_expression() {
        let store = Store::new();
        let mut lexer = Lexer::<u8>::new(Arc::new(Text::from("/=[/\\]]\\//gi;")), false);
        let mut work = Work::new(1_000);
        assert!(lexer.read(&store, &mut work).expect("a slash"));
        lexer.as_regexp();
        assert!(lexer.read(&store, &mut work).expect("a regular expression"));
        let Token::Regexp { pattern, flags } = lexer.token else {
            panic!("{:?} is no regular expression", lexer.token)
        };
        assert_eq!(store.text(pattern).to_string(), "=[/\\]]\\/");
        assert_eq!(store.text(flags).to_string(), "gi");
    }

    /// Each as Chrome 159 has it in the stack of an error.
    #[test]
    fn a_source_says_its_address_in_a_comment() {
        fn said<U: Unit>(source: Arc<Text>) -> Option<String> {
            let store = Store::new();
            let mut lexer = Lexer::<U>::new(source, false);
            loop {
                while !lexer.read(&store, &mut Work::new(1)).expect("a token") {}
                if lexer.token == Token::End {
                    return lexer.said.map(|name| store.text(name).to_string());
                }
                lexer.advance();
            }
        }
        for (source, expected) in [
            ("a\n//# sourceURL=a.js", Some("a.js")),
            ("//@\tsourceURL= a.js \u{a0}\nb", Some("a.js")),
            ("//# sourceURL=a'\".js\u{2028}b", Some("a'\".js")),
            (
                "(function(){\n//# sourceURL=\u{e9}\u{4e2d}.js\n})",
                Some("\u{e9}\u{4e2d}.js"),
            ),
            (
                "//# sourceURL=a.js\n//# sourceURLx=b.js\n//# sourceURL",
                Some("a.js"),
            ),
            ("//# sourceURL=a.js\n//# sourceURL=b.js", Some("b.js")),
            ("//# sourceURL=a.js\n//# sourceURL=b c.js", None),
            ("//# sourceURL=a.js\n//# sourceURL=", None),
            ("//#  sourceURL=a.js", None),
            ("//#sourceURL=a.js", None),
            ("//# sourceURL =a.js", None),
            ("//# x sourceURL=a.js", None),
            ("// x //# sourceURL=a.js", None),
            ("/*\n//# sourceURL=a.js\n*/", None),
            ("'//# sourceURL=a.js'", None),
            ("`\n//# sourceURL=a.js\n`", None),
            ("\n<!--# sourceURL=a.js", None),
        ] {
            let text = Arc::new(Text::from(source));
            let said = match &*text {
                Text::Latin1(_) => said::<u8>(text),
                Text::Units(_) => said::<u16>(text),
            };
            assert_eq!(said.as_deref(), expected, "{source}");
        }
    }
}
