//! serde_json_lenient 0.2.4 src/read.rs: SliceRead, the input over a byte slice, and the string and escape
//! parsing the Deserializer delegates to it, with the crate's lenient options. Strings are always parsed
//! validating (Read::parse_str), as the wrapper reads every string and key into UTF-8.

use super::error::{Error, ErrorCode, Result};

/// Position: the one-based line and zero-based column of an index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// SliceRead: a JSON input source over a slice of bytes.
pub struct SliceRead<'a> {
    slice: &'a [u8],
    index: usize,
    replace_invalid_characters: bool,
    allow_newlines_in_string: bool,
    allow_control_characters_in_string: bool,
    allow_v_escapes: bool,
    allow_x_escapes: bool,
}

/// U+FFFD REPLACEMENT CHARACTER, in UTF-8.
const REPLACEMENT_CHARACTER: &[u8] = "\u{fffd}".as_bytes();

impl<'a> SliceRead<'a> {
    /// SliceRead::new: `replace_invalid_characters` replaces invalid UTF-8 and lone surrogate escapes with U+FFFD,
    /// `allow_newlines_in_string` admits a raw CR or LF in a string, `allow_control_characters_in_string` every
    /// other control character, and `allow_v_escapes` and `allow_x_escapes` the `\v` and `\xNN` escapes.
    pub fn new(
        slice: &'a [u8],
        replace_invalid_characters: bool,
        allow_newlines_in_string: bool,
        allow_control_characters_in_string: bool,
        allow_v_escapes: bool,
        allow_x_escapes: bool,
    ) -> Self {
        Self {
            slice,
            index: 0,
            replace_invalid_characters,
            allow_newlines_in_string,
            allow_control_characters_in_string,
            allow_v_escapes,
            allow_x_escapes,
        }
    }

    fn position_of_index(&self, i: usize) -> Position {
        let start_of_line = match self.slice[..i].iter().rposition(|&b| b == b'\n') {
            Some(position) => position + 1,
            None => 0,
        };
        Position {
            line: 1 + self.slice[..start_of_line]
                .iter()
                .filter(|&&b| b == b'\n')
                .count(),
            column: i - start_of_line,
        }
    }

    /// Read::next, named as the crate names it: SliceRead is the one Read here, so the trait's methods are inherent.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<u8> {
        let ch = self.slice.get(self.index).copied();
        if ch.is_some() {
            self.index += 1;
        }
        ch
    }

    pub fn peek(&self) -> Option<u8> {
        self.slice.get(self.index).copied()
    }

    pub fn discard(&mut self) {
        self.index += 1;
    }

    /// The position of the byte next() last returned.
    pub fn position(&self) -> Position {
        self.position_of_index(self.index)
    }

    /// The position of the byte peek() returns, capped at the end of the input.
    pub fn peek_position(&self) -> Position {
        self.position_of_index(self.slice.len().min(self.index + 1))
    }

    fn error<T>(&self, reason: ErrorCode) -> Result<T> {
        let position = self.position();
        Err(Error::syntax(reason, position.line, position.column))
    }

    /// skip_to_escape and its slow path, which find the same byte: the next quote, backslash, or byte the options
    /// forbid in a string.
    fn skip_to_escape(
        &mut self,
        forbid_control_characters: bool,
        forbid_newlines_in_strings: bool,
    ) {
        while self.index < self.slice.len()
            && !is_escape(
                self.slice[self.index],
                forbid_control_characters,
                forbid_newlines_in_strings,
            )
        {
            self.index += 1;
        }
    }

    /// The UtfOutputStrategy's extend_scratch: StrUtfOutputStrategy copies the bytes, and
    /// SubstitutingStrUtfOutputStrategy replaces each maximal invalid UTF-8 subpart with U+FFFD.
    fn extend_scratch(&self, scratch: &mut Vec<u8>, slice: &[u8]) {
        if self.replace_invalid_characters {
            scratch.extend_from_slice(String::from_utf8_lossy(slice).as_bytes());
        } else {
            scratch.extend_from_slice(slice);
        }
    }

    /// parse_str: the string after its opening quote, through its closing quote, as UTF-8 (parse_str_bytes with
    /// validation). Invalid UTF-8 fails with InvalidUnicodeCodePoint unless replaced.
    pub fn parse_str(&mut self, scratch: &mut Vec<u8>) -> Result<String> {
        debug_assert!(
            scratch.is_empty(),
            "the Deserializer clears its scratch before each string"
        );
        let mut start = self.index;
        loop {
            self.skip_to_escape(
                !self.allow_control_characters_in_string,
                !self.allow_newlines_in_string,
            );
            if self.index == self.slice.len() {
                return self.error(ErrorCode::EofWhileParsingString);
            }
            match self.slice[self.index] {
                b'"' => {
                    let segment = &self.slice[start..self.index];
                    self.extend_scratch(scratch, segment);
                    self.index += 1;
                    return match String::from_utf8(std::mem::take(scratch)) {
                        Ok(s) => Ok(s),
                        Err(_) => self.error(ErrorCode::InvalidUnicodeCodePoint),
                    };
                }
                b'\\' => {
                    let segment = &self.slice[start..self.index];
                    self.extend_scratch(scratch, segment);
                    self.index += 1;
                    self.parse_escape(scratch)?;
                    start = self.index;
                }
                _ => {
                    self.index += 1;
                    return self.error(ErrorCode::ControlCharacterWhileParsingString);
                }
            }
        }
    }

    fn next_or_eof(&mut self) -> Result<u8> {
        match self.next() {
            Some(b) => Ok(b),
            None => self.error(ErrorCode::EofWhileParsingString),
        }
    }

    fn peek_or_eof(&self) -> Result<u8> {
        match self.peek() {
            Some(b) => Ok(b),
            None => self.error(ErrorCode::EofWhileParsingString),
        }
    }

    /// error_or_replace: U+FFFD when replacing invalid characters, else `reason`, after discarding the peeked
    /// byte when `need_discard`.
    fn error_or_replace(
        &mut self,
        scratch: &mut Vec<u8>,
        need_discard: bool,
        reason: ErrorCode,
    ) -> Result<()> {
        if self.replace_invalid_characters {
            scratch.extend_from_slice(REPLACEMENT_CHARACTER);
            Ok(())
        } else {
            if need_discard {
                self.discard();
            }
            self.error(reason)
        }
    }

    /// parse_escape: appends the escape after a backslash.
    fn parse_escape(&mut self, scratch: &mut Vec<u8>) -> Result<()> {
        match self.next_or_eof()? {
            b'"' => scratch.push(b'"'),
            b'\\' => scratch.push(b'\\'),
            b'/' => scratch.push(b'/'),
            b'b' => scratch.push(b'\x08'),
            b'f' => scratch.push(b'\x0c'),
            b'n' => scratch.push(b'\n'),
            b'r' => scratch.push(b'\r'),
            b't' => scratch.push(b'\t'),
            b'v' if self.allow_v_escapes => scratch.push(b'\x0b'),
            // \xNN is the code point U+00NN, not a byte.
            b'x' if self.allow_x_escapes => {
                let c = self.decode_hex_escape_2()?;
                push_wtf8_codepoint(u32::from(c), scratch);
            }
            b'u' => return self.parse_unicode_escape(scratch),
            _ => return self.error(ErrorCode::InvalidEscape),
        }
        Ok(())
    }

    /// parse_unicode_escape with validation: a surrogate must be a leading one followed by `\u` and a trailing
    /// one; anything else is an error, or one U+FFFD that consumes what was read of the pair.
    fn parse_unicode_escape(&mut self, scratch: &mut Vec<u8>) -> Result<()> {
        let n = self.decode_hex_escape()?;
        if (0xDC00..=0xDFFF).contains(&n) {
            return self.error_or_replace(
                scratch,
                false,
                ErrorCode::LoneLeadingSurrogateInHexEscape,
            );
        }
        if !(0xD800..=0xDBFF).contains(&n) {
            push_wtf8_codepoint(u32::from(n), scratch);
            return Ok(());
        }
        let n1 = n;
        if self.peek_or_eof()? != b'\\' {
            return self.error_or_replace(scratch, true, ErrorCode::UnexpectedEndOfHexEscape);
        }
        self.discard();
        if self.peek_or_eof()? != b'u' {
            // The backslash began another escape, parsed once the pair is resolved.
            self.error_or_replace(scratch, true, ErrorCode::UnexpectedEndOfHexEscape)?;
            return self.parse_escape(scratch);
        }
        self.discard();
        let n2 = self.decode_hex_escape()?;
        if !(0xDC00..=0xDFFF).contains(&n2) {
            return self.error_or_replace(
                scratch,
                false,
                ErrorCode::LoneLeadingSurrogateInHexEscape,
            );
        }
        let n = ((u32::from(n1 - 0xD800) << 10) | u32::from(n2 - 0xDC00)) + 0x1_0000;
        push_wtf8_codepoint(n, scratch);
        Ok(())
    }

    /// decode_hex_escape: four hex digits.
    fn decode_hex_escape(&mut self) -> Result<u16> {
        match self.slice[self.index..] {
            [a, b, c, d, ..] => {
                self.index += 4;
                match (hex(a), hex(b), hex(c), hex(d)) {
                    (Some(a), Some(b), Some(c), Some(d)) => Ok(u16::from(a) << 12
                        | u16::from(b) << 8
                        | u16::from(c) << 4
                        | u16::from(d)),
                    _ => self.error(ErrorCode::InvalidEscape),
                }
            }
            _ => {
                self.index = self.slice.len();
                self.error(ErrorCode::EofWhileParsingString)
            }
        }
    }

    /// decode_hex_escape_2: two hex digits.
    fn decode_hex_escape_2(&mut self) -> Result<u16> {
        match self.slice[self.index..] {
            [a, b, ..] => {
                self.index += 2;
                match (hex(a), hex(b)) {
                    (Some(a), Some(b)) => Ok(u16::from(a) << 4 | u16::from(b)),
                    _ => self.error(ErrorCode::InvalidEscape),
                }
            }
            _ => {
                self.index = self.slice.len();
                self.error(ErrorCode::EofWhileParsingString)
            }
        }
    }
}

/// is_escape: whether `ch` ends a run of ordinary string bytes. CR and LF are ordinary unless
/// `including_newlines`; other bytes below 0x20 end a run when `including_control_characters`.
fn is_escape(ch: u8, including_control_characters: bool, including_newlines: bool) -> bool {
    if ch == b'"' || ch == b'\\' {
        return true;
    }
    if (ch == b'\n' || ch == b'\r') && !including_newlines {
        return false;
    }
    ch < 0x20 && including_control_characters
}

/// decode_hex_val_slow.
fn hex(val: u8) -> Option<u8> {
    match val {
        b'0'..=b'9' => Some(val - b'0'),
        b'A'..=b'F' => Some(val - b'A' + 10),
        b'a'..=b'f' => Some(val - b'a' + 10),
        _ => None,
    }
}

/// push_wtf8_codepoint: `n`'s WTF-8 bytes. Validating parses never pass a surrogate.
fn push_wtf8_codepoint(n: u32, scratch: &mut Vec<u8>) {
    debug_assert!(n < 0x11_0000, "a code point is below U+110000: {n:#x}");
    match n {
        0..=0x7F => scratch.push(n as u8),
        0x80..=0x7FF => {
            scratch.extend_from_slice(&[(n >> 6 & 0x1F) as u8 | 0xC0, (n & 0x3F) as u8 | 0x80])
        }
        0x800..=0xFFFF => scratch.extend_from_slice(&[
            (n >> 12 & 0x0F) as u8 | 0xE0,
            (n >> 6 & 0x3F) as u8 | 0x80,
            (n & 0x3F) as u8 | 0x80,
        ]),
        _ => scratch.extend_from_slice(&[
            (n >> 18 & 0x07) as u8 | 0xF0,
            (n >> 12 & 0x3F) as u8 | 0x80,
            (n >> 6 & 0x3F) as u8 | 0x80,
            (n & 0x3F) as u8 | 0x80,
        ]),
    }
}
