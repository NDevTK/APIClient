//! ECMAScript §12 Lexical Grammar over UTF-8 source text.

use renderer_content::store::{Name, Store};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Token {
    End,
    /// An IdentifierName, reserved words included.
    Word(Name),
    Text(Name),
    Number(f64),
    /// A punctuator, its characters from the lowest byte up.
    Mark(u32),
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

#[derive(Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub at: usize,
    pub reason: &'static str,
}

pub struct Lexer<'a> {
    store: &'a Store,
    source: &'a str,
    /// Past the token read last.
    pub at: usize,
    pub token: Token,
    /// Where `token` begins, and whether a line ended before it: ECMAScript §12.10 Automatic Semicolon Insertion asks.
    pub start: usize,
    pub after_line: bool,
}

const MARKS: [&str; 57] = [
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "<<", ">>", "**", "{", "}", "(", ")", "[", "]", ".", ";", ",", "<", ">", "+", "-", "*", "/",
    "%", "&", "|", "^", "!", "~", "?", ":", "=",
];

impl<'a> Lexer<'a> {
    pub fn new(store: &'a Store, source: &'a str) -> Result<Lexer<'a>, SyntaxError> {
        let mut lexer = Lexer {
            store,
            source,
            at: 0,
            token: Token::End,
            start: 0,
            after_line: false,
        };
        lexer.advance()?;
        Ok(lexer)
    }

    fn error<T>(&self, reason: &'static str) -> Result<T, SyntaxError> {
        Err(SyntaxError {
            at: self.at,
            reason,
        })
    }

    fn rest(&self) -> &'a str {
        &self.source[self.at..]
    }

    /// Reads the next token into `token`.
    pub fn advance(&mut self) -> Result<(), SyntaxError> {
        self.after_line = false;
        loop {
            let Some(c) = self.rest().chars().next() else {
                self.start = self.at;
                self.token = Token::End;
                return Ok(());
            };
            if matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                self.after_line = true;
                self.at += c.len_utf8();
            } else if c.is_whitespace() || c == '\u{FEFF}' {
                self.at += c.len_utf8();
            } else if self.rest().starts_with("//") {
                let rest = self.rest();
                self.at += rest
                    .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                    .unwrap_or(rest.len());
            } else if self.rest().starts_with("/*") {
                let Some(length) = self.rest()[2..].find("*/") else {
                    return self.error("a comment without its end");
                };
                self.after_line |=
                    self.rest()[..length].contains(['\n', '\r', '\u{2028}', '\u{2029}']);
                self.at += length + 4;
            } else {
                break;
            }
        }
        self.start = self.at;
        let c = self
            .rest()
            .chars()
            .next()
            .expect("the loop above ends before a character");
        self.token = if c.is_alphabetic() || c == '_' || c == '$' {
            let rest = self.rest();
            let length = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                .unwrap_or(rest.len());
            self.at += length;
            Token::Word(self.store.name(&rest[..length]))
        } else if c.is_ascii_digit()
            || (c == '.' && self.rest()[1..].starts_with(|c: char| c.is_ascii_digit()))
        {
            self.number()?
        } else if c == '"' || c == '\'' {
            self.text(c)?
        } else {
            let rest = self.rest();
            let Some(text) = MARKS.iter().find(|mark| rest.starts_with(**mark)) else {
                return self.error("a character no token begins with");
            };
            self.at += text.len();
            Token::Mark(mark(text))
        };
        Ok(())
    }

    /// ECMAScript §12.9.3 Numeric Literals.
    ///
    /// Residual: numeric separators, BigInt and legacy octal literals are refused as a syntax error. The next diff reads
    /// them as the section's productions do; their absence shows as an `Unexpected number` on a script that has one.
    fn number(&mut self) -> Result<Token, SyntaxError> {
        let rest = self.rest();
        for (prefix, radix) in [
            ("0x", 16),
            ("0X", 16),
            ("0b", 2),
            ("0B", 2),
            ("0o", 8),
            ("0O", 8),
        ] {
            if let Some(digits) = rest.strip_prefix(prefix) {
                let length = digits
                    .find(|c: char| !c.is_digit(radix))
                    .unwrap_or(digits.len());
                self.at += 2 + length;
                if length == 0
                    || self
                        .rest()
                        .starts_with(|c: char| c.is_alphanumeric() || c == '_')
                {
                    return self.error("Unexpected number");
                }
                // A radix that is a power of two loses digits only past the 53rd bit, where adding them rounds twice.
                if length > 13 {
                    return self.error("a literal of more than 52 bits is not read yet: round it once, as §12.9.3 says");
                }
                let value = digits[..length].chars().filter_map(|c| c.to_digit(radix));
                return Ok(Token::Number(
                    value.fold(0.0, |v, d| v * f64::from(radix) + f64::from(d)),
                ));
            }
        }
        let bytes = rest.as_bytes();
        let digits = |mut at: usize| {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let mut length = digits(0);
        if bytes.get(length) == Some(&b'.') {
            length = digits(length + 1);
        }
        if matches!(bytes.get(length), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(bytes.get(length + 1), Some(b'+' | b'-')));
            let end = digits(length + 1 + sign);
            if end == length + 1 + sign {
                return self.error("an exponent without digits");
            }
            length = end;
        }
        self.at += length;
        if self
            .rest()
            .starts_with(|c: char| c.is_alphanumeric() || c == '_')
            || (length > 1 && bytes[0] == b'0' && bytes[1].is_ascii_digit())
        {
            return self.error("Unexpected number");
        }
        Ok(Token::Number(rest[..length].parse().expect(
            "the digits, point and exponent of a decimal literal",
        )))
    }

    /// ECMAScript §12.9.4 String Literals.
    ///
    /// Residual: an escape of a lone surrogate is refused, since a name is UTF-8. The next diff gives names the form of
    /// ECMAScript's strings; its absence shows as this error on a script that has such an escape.
    fn text(&mut self, quote: char) -> Result<Token, SyntaxError> {
        let mut text = String::new();
        self.at += 1;
        loop {
            let Some(c) = self.rest().chars().next() else {
                return self.error("a string without its end");
            };
            self.at += c.len_utf8();
            match c {
                c if c == quote => return Ok(Token::Text(self.store.name(&text))),
                '\n' | '\r' => return self.error("a string without its end"),
                '\\' => {}
                c => {
                    text.push(c);
                    continue;
                }
            }
            let Some(c) = self.rest().chars().next() else {
                return self.error("a string without its end");
            };
            self.at += c.len_utf8();
            match c {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                'b' => text.push('\u{8}'),
                'f' => text.push('\u{C}'),
                'v' => text.push('\u{B}'),
                '0' if !self.rest().starts_with(|c: char| c.is_ascii_digit()) => text.push('\0'),
                '\r' => self.at += usize::from(self.rest().starts_with('\n')),
                '\n' | '\u{2028}' | '\u{2029}' => {}
                'x' | 'u' => {
                    let rest = self.rest();
                    let (digits, length) = match (c, rest.strip_prefix('{')) {
                        ('u', Some(braced)) => {
                            let end = braced.find('}').unwrap_or(0);
                            (&braced[..end], end + 2)
                        }
                        ('u', None) => (rest.get(..4).unwrap_or(""), 4),
                        _ => (rest.get(..2).unwrap_or(""), 2),
                    };
                    let code = u32::from_str_radix(digits, 16)
                        .ok()
                        .filter(|_| !digits.starts_with('+'));
                    let Some(c) = code.and_then(char::from_u32) else {
                        return self
                            .error("an escape that is not read: malformed, or a lone surrogate");
                    };
                    text.push(c);
                    self.at += length;
                }
                '1'..='9' | '0' => return self.error("Octal escape sequences are not read yet"),
                c => text.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_found_before_any_it_begins_with() {
        for (i, long) in MARKS.iter().enumerate() {
            assert!(
                MARKS[..i].iter().all(|before| !long.starts_with(before)),
                "{long} is hidden"
            );
        }
    }
}
