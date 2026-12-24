//! css-syntax-3 §4.3 Tokenizer Algorithms. All tokens of a text are made before it is parsed, with what closes each block, so
//! that a parser passes over a block in one step and goes back to a token by its index.

use crate::token::{Kind, Source, Token, flag};
use crate::unit::{
    Unit, is_digit, is_hex, is_ident, is_ident_start, is_newline, is_space, is_unprintable,
};
use renderer_base::Work;

/// Units of text that take as long as an instruction.
const UNITS: usize = 16;

const QUOTE: u16 = b'"' as u16;
const APOSTROPHE: u16 = b'\'' as u16;
const STAR: u16 = b'*' as u16;
const MINUS: u16 = b'-' as u16;
const SLASH: u16 = b'/' as u16;
const ESCAPE: u16 = b'\\' as u16;
const OPEN: u16 = b'(' as u16;
const CLOSE: u16 = b')' as u16;

/// Units of a comment, a string or a url that are read in one piece.
const PIECE: usize = 1 << 14;

/// The tokens of a text, as far as it was read: a plain value, which rests between any two tokens and inside a comment, a string and
/// a url, where a page's long texts are.
///
/// Residual. Not covered: a rest inside a name, a number and whitespace. The next diff builds: those three as `Long`. Absence shows
/// as: a step that takes far longer than its work on a sheet with a name of a million letters.
#[derive(Debug, Default)]
pub struct Tokens {
    pub list: Vec<Token>,
    at: usize,
    in_comment: bool,
    /// The token that the text was left in, and what it goes on as.
    part: Option<(Token, Long)>,
    /// The blocks and functions nothing closed yet.
    open: Vec<u32>,
}

impl Tokens {
    /// Goes on with the text, the same at each step. True once all of it is read.
    pub fn step<U: Unit>(&mut self, units: &[U], work: &mut Work) -> bool {
        let source = Source { units };
        while !work.is_done() {
            let from = self.at;
            if self.part.is_some() {
                self.token(source);
            } else if self.in_comment
                || (source.at(from) == Some(SLASH) && source.at(from + 1) == Some(STAR))
            {
                self.comment(source);
            } else if from == units.len() {
                let end = self.list.len() as u32;
                for open in self.open.drain(..) {
                    self.list[open as usize].link = end;
                }
                return true;
            } else {
                self.token(source);
            }
            work.charge((1 + (self.at - from) / UNITS) as u64);
        }
        false
    }

    /// §4.3.2 Consume comments, some thousand units of one.
    fn comment<U: Unit>(&mut self, source: Source<'_, U>) {
        if !self.in_comment {
            self.at += 2;
            self.in_comment = true;
        }
        let units = &source.units[self.at..];
        let piece = &units[..units.len().min(PIECE)];
        let mut from = 0;
        while let Some(star) = piece[from..].iter().position(|u| u.unit() == STAR) {
            from += star + 1;
            if units.get(from).is_some_and(|u| u.unit() == SLASH) {
                self.at += from + 1;
                self.in_comment = false;
                return;
            }
        }
        self.at += piece.len();
        self.in_comment = piece.len() < units.len();
    }

    /// §4.3.1 Consume a token.
    fn token<U: Unit>(&mut self, source: Source<'_, U>) {
        let mut reader = Reader {
            source,
            at: self.at,
            limit: self.at + PIECE,
            flags: 0,
            link: 0,
        };
        let (start, read) = match self.part.take() {
            Some((token, long)) => {
                (reader.flags, reader.link) = (token.flags, token.link);
                (token.start, reader.long(long))
            }
            None => {
                let unit = source.at(self.at).expect("a unit to read");
                reader.at += 1;
                (self.at as u32, reader.token(unit))
            }
        };
        self.at = reader.at;
        let token = |kind| Token {
            start,
            end: reader.at as u32,
            link: reader.link,
            kind,
            flags: reader.flags,
        };
        let kind = match read {
            Read::Whole(kind) => kind,
            Read::Part(long) => {
                self.part = Some((token(Kind::Delim), long));
                return;
            }
        };
        let (token, index) = (token(kind), self.list.len() as u32);
        if token.opens() {
            self.open.push(index);
        } else if let Some(open) = self.open.last()
            && closes(kind, self.list[*open as usize].kind)
        {
            self.list[*open as usize].link = index;
            self.open.pop();
        }
        self.list.push(token);
    }
}

/// Whether a token of the kind `close` closes what one of the kind `open` opens.
fn closes(close: Kind, open: Kind) -> bool {
    match close {
        Kind::CloseRound => matches!(open, Kind::OpenRound | Kind::Function),
        Kind::CloseSquare => open == Kind::OpenSquare,
        Kind::CloseCurly => open == Kind::OpenCurly,
        _ => false,
    }
}

/// A token that can be left in the middle.
#[derive(Clone, Copy, Debug)]
enum Long {
    /// A string, by its ending code point.
    String(u16),
    Url,
    BadUrl,
}

enum Read {
    Whole(Kind),
    Part(Long),
}

/// One token while it is read: `at` is the place of the next input code point, and past `limit` a long one is left.
struct Reader<'a, U> {
    source: Source<'a, U>,
    at: usize,
    limit: usize,
    flags: u8,
    link: u32,
}

impl<U: Unit> Reader<'_, U> {
    #[inline(always)]
    fn peek(&self, ahead: usize) -> Option<u16> {
        self.source.at(self.at + ahead)
    }

    /// §4.3.8 Check if two code points are a valid escape, those at `ahead` and behind it. A text's last reverse solidus is one.
    fn escapes(&self, ahead: usize) -> bool {
        self.peek(ahead) == Some(ESCAPE) && !self.peek(ahead + 1).is_some_and(is_newline)
    }

    /// §4.3.9 Check if three code points would start an ident sequence.
    fn starts_ident(&self, ahead: usize) -> bool {
        match self.peek(ahead) {
            Some(MINUS) => {
                let next = self.peek(ahead + 1);
                next.is_some_and(|u| is_ident_start(u) || u == MINUS) || self.escapes(ahead + 1)
            }
            Some(unit) => is_ident_start(unit) || self.escapes(ahead),
            None => false,
        }
    }

    /// §4.3.10 Check if three code points would start a number.
    fn starts_number(&self, ahead: usize) -> bool {
        let digit = |ahead| self.peek(ahead).is_some_and(is_digit);
        match self.peek(ahead) {
            Some(0x2B | 0x2D) => {
                digit(ahead + 1) || (self.peek(ahead + 1) == Some(0x2E) && digit(ahead + 2))
            }
            Some(0x2E) => digit(ahead + 1),
            _ => digit(ahead),
        }
    }

    fn token(&mut self, unit: u16) -> Read {
        Read::Whole(match u8::try_from(unit).unwrap_or(0xFF) {
            b'\t' | b'\n' | 12 | b'\r' | b' ' => {
                self.spaces();
                Kind::Whitespace
            }
            b'"' | b'\'' => return self.string(unit),
            b'#' if self.peek(0).is_some_and(is_ident) || self.escapes(0) => {
                if self.starts_ident(0) {
                    self.flags |= flag::ID;
                }
                self.ident();
                Kind::Hash
            }
            b'(' => Kind::OpenRound,
            b')' => Kind::CloseRound,
            b',' => Kind::Comma,
            b':' => Kind::Colon,
            b';' => Kind::Semicolon,
            b'[' => Kind::OpenSquare,
            b']' => Kind::CloseSquare,
            b'{' => Kind::OpenCurly,
            b'}' => Kind::CloseCurly,
            b'0'..=b'9' => self.numeric(),
            b'+' | b'-' | b'.' => {
                self.at -= 1;
                if self.starts_number(0) {
                    self.at += 1;
                    return Read::Whole(self.numeric());
                }
                if unit == MINUS
                    && self.peek(1) == Some(MINUS)
                    && self.peek(2) == Some(u16::from(b'>'))
                {
                    self.at += 3;
                    return Read::Whole(Kind::Cdc);
                }
                if unit == MINUS && self.starts_ident(0) {
                    return self.ident_like();
                }
                self.at += 1;
                Kind::Delim
            }
            b'<' => {
                let comment = b"!--".map(|c| Some(u16::from(c)));
                if [self.peek(0), self.peek(1), self.peek(2)] == comment {
                    self.at += 3;
                    return Read::Whole(Kind::Cdo);
                }
                Kind::Delim
            }
            b'@' if self.starts_ident(0) => {
                self.ident();
                Kind::AtKeyword
            }
            b'\\' => {
                self.at -= 1;
                if self.escapes(0) {
                    return self.ident_like();
                }
                self.at += 1;
                Kind::Delim
            }
            _ if is_ident_start(unit) => {
                self.at -= 1;
                return self.ident_like();
            }
            _ => Kind::Delim,
        })
    }

    fn long(&mut self, long: Long) -> Read {
        match long {
            Long::String(ending) => self.string(ending),
            Long::Url => self.url(),
            Long::BadUrl => self.bad_url(),
        }
    }

    fn spaces(&mut self) {
        while self.peek(0).is_some_and(is_space) {
            self.at += 1;
        }
    }

    /// Whether the unit is not the value it stands for; an escape's is asked where one is read.
    #[inline(always)]
    fn note(&mut self, unit: u16) {
        if unit == 0 || matches!(unit, 0xD800..=0xDFFF) {
            self.flags |= flag::ALTERED;
        }
    }

    /// Passes the escape whose reverse solidus is next.
    fn escape(&mut self) {
        self.flags |= flag::ALTERED;
        self.at = self.source.escape(self.at + 1).1;
    }

    /// §4.3.12 Consume an ident sequence.
    fn ident(&mut self) {
        while let Some(unit) = self.peek(0) {
            if is_ident(unit) {
                self.note(unit);
                self.at += 1;
            } else if self.escapes(0) {
                self.escape();
            } else {
                break;
            }
        }
    }

    /// §4.3.3 Consume a numeric token, with §4.3.13 Consume a number, whose first unit is read.
    fn numeric(&mut self) -> Kind {
        self.at -= 1;
        if matches!(self.peek(0), Some(0x2B | 0x2D)) {
            self.flags |= flag::SIGNED;
            self.at += 1;
        }
        self.digits();
        let mut integer = true;
        if self.peek(0) == Some(0x2E) && self.peek(1).is_some_and(is_digit) {
            integer = false;
            self.at += 1;
            self.digits();
        }
        if matches!(self.peek(0), Some(0x45 | 0x65)) {
            let sign = usize::from(matches!(self.peek(1), Some(0x2B | 0x2D)));
            if self.peek(1 + sign).is_some_and(is_digit) {
                integer = false;
                self.at += 1 + sign;
                self.digits();
            }
        }
        if integer {
            self.flags |= flag::INTEGER;
        }
        self.link = self.at as u32;
        if self.starts_ident(0) {
            self.ident();
            Kind::Dimension
        } else if self.peek(0) == Some(u16::from(b'%')) {
            self.at += 1;
            Kind::Percentage
        } else {
            Kind::Number
        }
    }

    fn digits(&mut self) {
        while self.peek(0).is_some_and(is_digit) {
            self.at += 1;
        }
    }

    /// §4.3.4 Consume an ident-like token.
    fn ident_like(&mut self) -> Read {
        let start = self.at;
        self.ident();
        if self.peek(0) != Some(OPEN) {
            return Read::Whole(Kind::Ident);
        }
        let name = Token {
            start: start as u32,
            end: self.at as u32,
            link: 0,
            kind: Kind::Ident,
            flags: self.flags,
        };
        self.at += 1;
        if !self.source.is(name, "url") {
            return Read::Whole(Kind::Function);
        }
        let from = self.at;
        self.spaces();
        if matches!(self.peek(0), Some(QUOTE | APOSTROPHE)) {
            self.at = from;
            return Read::Whole(Kind::Function);
        }
        self.url()
    }

    /// §4.3.5 Consume a string token.
    fn string(&mut self, ending: u16) -> Read {
        while let Some(unit) = self.peek(0) {
            if self.at >= self.limit {
                return Read::Part(Long::String(ending));
            }
            if unit == ending {
                self.at += 1;
                return Read::Whole(Kind::String);
            }
            match unit {
                ESCAPE => match self.peek(1) {
                    None => {
                        self.flags |= flag::ALTERED;
                        self.at += 1;
                    }
                    Some(next) if is_newline(next) => {
                        self.flags |= flag::ALTERED;
                        self.at = self.source.newline_end(self.at + 1);
                    }
                    Some(_) => self.escape(),
                },
                unit if is_newline(unit) => return Read::Whole(Kind::BadString),
                unit => {
                    self.note(unit);
                    self.at += 1;
                }
            }
        }
        self.flags |= flag::UNCLOSED;
        Read::Whole(Kind::String)
    }

    /// §4.3.6 Consume a url token, behind the space at its start.
    fn url(&mut self) -> Read {
        loop {
            if self.at >= self.limit {
                return Read::Part(Long::Url);
            }
            self.link = self.at as u32;
            match self.peek(0) {
                None => {
                    self.flags |= flag::UNCLOSED;
                    return Read::Whole(Kind::Url);
                }
                Some(CLOSE) => {
                    self.at += 1;
                    return Read::Whole(Kind::Url);
                }
                Some(unit) if is_space(unit) => {
                    self.spaces();
                    match self.peek(0) {
                        None => {
                            self.flags |= flag::UNCLOSED;
                            return Read::Whole(Kind::Url);
                        }
                        Some(CLOSE) => {
                            self.at += 1;
                            return Read::Whole(Kind::Url);
                        }
                        Some(_) => return self.bad_url(),
                    }
                }
                Some(QUOTE | APOSTROPHE | OPEN) => return self.bad_url(),
                Some(ESCAPE) if self.escapes(0) => self.escape(),
                Some(ESCAPE) => return self.bad_url(),
                Some(unit) if is_unprintable(unit) => return self.bad_url(),
                Some(unit) => {
                    self.note(unit);
                    self.at += 1;
                }
            }
        }
    }

    /// §4.3.15 Consume the remnants of a bad url.
    fn bad_url(&mut self) -> Read {
        while let Some(unit) = self.peek(0) {
            if self.at >= self.limit {
                return Read::Part(Long::BadUrl);
            }
            if self.escapes(0) {
                self.escape();
                continue;
            }
            self.at += 1;
            if unit == CLOSE {
                break;
            }
        }
        Read::Whole(Kind::BadUrl)
    }
}

/// §4.3.14 Consume a unicode-range token, at `at` in a descriptor's text: its ends and the place behind it, none where §4.3.11 says
/// that none starts here.
pub fn unicode_range<U: Unit>(source: Source<'_, U>, at: usize) -> Option<(u32, u32, usize)> {
    let hex = |at: usize| {
        source
            .at(at)
            .filter(|u| is_hex(*u))
            .and_then(|u| char::from_u32(u.into())?.to_digit(16))
    };
    let mark = |at: usize| source.at(at) == Some(u16::from(b'?'));
    let begins = matches!(source.at(at), Some(0x55 | 0x75)) && source.at(at + 1) == Some(0x2B);
    if !begins || !(hex(at + 2).is_some() || mark(at + 2)) {
        return None;
    }
    let first = at + 2;
    let (mut start, mut end, mut at) = (0, 0, first);
    while let Some(digit) = hex(at).filter(|_| at < first + 6) {
        (start, end) = (start * 16 + digit, end * 16 + digit);
        at += 1;
    }
    let marks = at;
    while mark(at) && at < first + 6 {
        (start, end) = (start * 16, end * 16 + 15);
        at += 1;
    }
    if at == marks && source.at(at) == Some(MINUS) && hex(at + 1).is_some() {
        let first = at + 1;
        (end, at) = (0, first);
        while let Some(digit) = hex(at).filter(|_| at < first + 6) {
            end = end * 16 + digit;
            at += 1;
        }
    }
    Some((start, end, at))
}
