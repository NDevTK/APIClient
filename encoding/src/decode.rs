//! The decoders, each as the standard's handler: a byte, or the end, and what comes of it.

use crate::index::{self, BIG5, EUC_KR, GB18030, JIS0208, JIS0212};
use crate::{Encoding, Family};

const BAD: u16 = 0xFFFD;

/// The decoder of an encoding, and what it keeps between two pieces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decoder {
    of: Encoding,
    /// What of a character came: the bytes of it.
    kept: [u8; 3],
    /// EUC-JP: whether the next is of `JIS0212`. ISO-2022-JP: the state. replacement: whether its error was returned.
    mode: u8,
    /// ISO-2022-JP: the output state, and `HAS_OUTPUT` behind an escape.
    shown: u8,
    /// UTF-16: the leading surrogate, or 0.
    high: u16,
}

/// The states of ISO-2022-JP. The first four are its output states too.
mod state {
    pub const ASCII: u8 = 0;
    pub const ROMAN: u8 = 1;
    pub const KATAKANA: u8 = 2;
    pub const LEADING: u8 = 3;
    pub const TRAILING: u8 = 4;
    pub const ESCAPE_START: u8 = 5;
    pub const ESCAPE: u8 = 6;
}
const HAS_OUTPUT: u8 = 1 << 7;

/// What a handler returns.
enum Gives {
    /// "Continue", or "finished" at the end.
    Nothing,
    Code(u32),
    /// Two of Big5's.
    Codes(u32, u32),
    /// An error, and what it restores to the queue: so many of these.
    Bad([u8; 3], u8),
}

const ERROR: Gives = Gives::Bad([0; 3], 0);

/// An error that gives back a byte which is one of ASCII.
fn error_before(byte: u8) -> Gives {
    Gives::Bad([byte, 0, 0], u8::from(byte.is_ascii()))
}

/// Puts the units of a text there. Nearly all of what comes is ASCII, each byte of which is a unit.
fn spell(text: &str, to: &mut Vec<u16>) {
    to.reserve(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let (pieces, _) = rest.as_bytes().as_chunks::<16>();
        let ascii = 16 * pieces.iter().take_while(|piece| piece.is_ascii()).count();
        let (plain, more) = rest.split_at(ascii);
        to.extend(plain.bytes().map(u16::from));
        // A character that lies over the end of the piece goes with it.
        let end = more.ceil_char_boundary(16);
        let (mixed, more) = more.split_at(end);
        to.extend(mixed.encode_utf16());
        rest = more;
    }
}

impl Decoder {
    pub fn new(of: Encoding) -> Decoder {
        Decoder {
            of,
            kept: [0; 3],
            mode: 0,
            shown: 0,
            high: 0,
        }
    }

    pub fn encoding(&self) -> Encoding {
        self.of
    }

    /// All that the decoder is, and `from_bits` makes it again.
    pub fn bits(&self) -> u64 {
        let [a, b, c] = self.kept;
        let [d, e] = self.high.to_le_bytes();
        u64::from_le_bytes([self.of.number(), a, b, c, self.mode, self.shown, d, e])
    }

    pub fn from_bits(bits: u64) -> Decoder {
        let [of, a, b, c, mode, shown, d, e] = bits.to_le_bytes();
        Decoder {
            of: Encoding::of_number(of),
            kept: [a, b, c],
            mode,
            shown,
            high: u16::from_le_bytes([d, e]),
        }
    }

    /// The decoder where it finds the first error in `bytes`, with nothing kept of a character but the state of an ISO-2022-JP text.
    pub fn at_error(mut self, bytes: &[u8]) -> Decoder {
        let mut units = Vec::new();
        for byte in bytes {
            if !self.decode(std::slice::from_ref(byte), false, &mut units) {
                break;
            }
            units.clear();
        }
        let mut new = Decoder::new(self.of);
        if matches!(self.of.family(), Family::Iso2022Jp) {
            (new.mode, new.shown) = (self.mode, self.shown);
        }
        new
    }

    /// Whether nothing of a character was kept.
    pub fn is_between(&self) -> bool {
        self.kept == [0; 3] && self.high == 0
    }

    /// Adds the units of `bytes`, which follow those given before, to `to`; with `last` nothing follows. Whether none was an error: each is
    /// U+FFFD.
    pub fn decode(&mut self, bytes: &[u8], last: bool, to: &mut Vec<u16>) -> bool {
        match self.of.family() {
            Family::Utf8 => self.utf8(bytes, last, to),
            Family::Single(index) => {
                let mut is_whole = true;
                to.extend(bytes.iter().map(|byte| match byte.checked_sub(0x80) {
                    None => u16::from(*byte),
                    Some(pointer) => {
                        let code = index.code(usize::from(pointer));
                        is_whole &= code.is_some();
                        code.map_or(BAD, |code| code as u16)
                    }
                }));
                is_whole
            }
            Family::UserDefined => {
                to.extend(bytes.iter().map(|byte| match byte.checked_sub(0x80) {
                    None => u16::from(*byte),
                    Some(above) => 0xF780 + u16::from(above),
                }));
                true
            }
            family => self.each(family, bytes, last, to),
        }
    }

    /// §8.1.1 UTF-8 decoder: an error for each longest start of a character, as the library counts them too.
    fn utf8(&mut self, bytes: &[u8], last: bool, to: &mut Vec<u16>) -> bool {
        let count = self.kept.iter().take_while(|byte| **byte != 0).count();
        let joined;
        let mut rest = bytes;
        if count > 0 {
            joined = [&self.kept[..count], bytes].concat();
            rest = &joined;
            self.kept = [0; 3];
        }
        let mut is_whole = true;
        loop {
            let error = match std::str::from_utf8(rest) {
                Ok(text) => {
                    spell(text, to);
                    return is_whole;
                }
                Err(error) => error,
            };
            let (good, left) = rest.split_at(error.valid_up_to());
            let good = std::str::from_utf8(good).expect("it is valid up to there");
            spell(good, to);
            match error.error_len() {
                None if !last => {
                    self.kept[..left.len()].copy_from_slice(left);
                    return is_whole;
                }
                None => {
                    to.push(BAD);
                    return false;
                }
                Some(len) => {
                    to.push(BAD);
                    is_whole = false;
                    rest = &left[len..];
                }
            }
        }
    }

    /// §4.1 "process a queue" with one of the handlers below.
    fn each(&mut self, family: Family, bytes: &[u8], last: bool, to: &mut Vec<u16>) -> bool {
        // An ASCII byte is itself where nothing was kept.
        let is_plain = !matches!(
            family,
            Family::Utf16(_) | Family::Iso2022Jp | Family::Replacement
        );
        let (mut at, mut is_whole) = (0, true);
        // What was restored, the next one last. An error keeps no byte, so there are never more than its own.
        let (mut again, mut left) = ([0u8; 4], 0);
        loop {
            let byte = if left > 0 {
                left -= 1;
                Some(again[left])
            } else if let Some(byte) = bytes.get(at) {
                at += 1;
                Some(*byte)
            } else if last {
                None
            } else {
                return is_whole;
            };
            if is_plain
                && self.kept[0] == 0
                && let Some(byte) = byte.filter(u8::is_ascii)
            {
                to.push(byte.into());
                continue;
            }
            match self.handle(family, byte) {
                Gives::Nothing if byte.is_none() => return is_whole,
                Gives::Nothing => {}
                Gives::Code(code) => push(to, code),
                Gives::Codes(one, two) => {
                    push(to, one);
                    push(to, two);
                }
                Gives::Bad(restored, count) => {
                    to.push(BAD);
                    is_whole = false;
                    for byte in restored[..usize::from(count)].iter().rev() {
                        again[left] = *byte;
                        left += 1;
                    }
                }
            }
        }
    }

    fn handle(&mut self, family: Family, byte: Option<u8>) -> Gives {
        match (family, byte) {
            (Family::Utf16(is_big), byte) => self.utf16(is_big, byte),
            (Family::Iso2022Jp, byte) => self.iso_2022_jp(byte),
            (Family::Replacement, None) => Gives::Nothing,
            (Family::Replacement, Some(_)) => match std::mem::replace(&mut self.mode, 1) {
                0 => ERROR,
                _ => Gives::Nothing,
            },
            // At the end all others have an error where a character was begun.
            (_, None) => {
                self.mode = 0;
                match std::mem::take(&mut self.kept) {
                    [0, ..] => Gives::Nothing,
                    _ => ERROR,
                }
            }
            (Family::Gb18030(_), Some(byte)) => self.gb18030(byte),
            (Family::Big5, Some(byte)) => self.big5(byte),
            (Family::EucJp, Some(byte)) => self.euc_jp(byte),
            (Family::ShiftJis, Some(byte)) => self.shift_jis(byte),
            (Family::EucKr, Some(byte)) => self.euc_kr(byte),
            (Family::Utf8 | Family::Single(_) | Family::UserDefined, _) => {
                unreachable!("it is decoded at once")
            }
        }
    }

    /// A character of one byte, or the first byte of a longer one, which is kept.
    fn begins(&mut self, byte: u8, leads: bool) -> Gives {
        match byte {
            0..=0x7F => Gives::Code(byte.into()),
            _ if leads => {
                self.kept[0] = byte;
                Gives::Nothing
            }
            _ => ERROR,
        }
    }

    /// §10.2.1 gb18030 decoder.
    fn gb18030(&mut self, byte: u8) -> Gives {
        let [first, second, third] = self.kept;
        let number = |byte: u8, from: u8| u32::from(byte - from);
        if third != 0 {
            self.kept = [0; 3];
            if !byte.is_ascii_digit() {
                return Gives::Bad([second, third, byte], 3);
            }
            let pointer = ((number(first, 0x81) * 10 + number(second, 0x30)) * 126
                + number(third, 0x81))
                * 10
                + number(byte, 0x30);
            return index::ranges_code(pointer).map_or(ERROR, Gives::Code);
        }
        if second != 0 {
            if (0x81..=0xFE).contains(&byte) {
                self.kept[2] = byte;
                return Gives::Nothing;
            }
            self.kept = [0; 3];
            return Gives::Bad([second, byte, 0], 2);
        }
        if first != 0 {
            if byte.is_ascii_digit() {
                self.kept[1] = byte;
                return Gives::Nothing;
            }
            self.kept = [0; 3];
            let offset = if byte < 0x7F { 0x40 } else { 0x41 };
            let pointer = matches!(byte, 0x40..=0x7E | 0x80..=0xFE)
                .then(|| usize::from(first - 0x81) * 190 + usize::from(byte - offset));
            let code = pointer.and_then(|pointer| GB18030.code(pointer));
            return code.map_or(error_before(byte), Gives::Code);
        }
        match byte {
            0x80 => Gives::Code(0x20AC),
            _ => self.begins(byte, (0x81..=0xFE).contains(&byte)),
        }
    }

    /// §11.1.1 Big5 decoder.
    fn big5(&mut self, byte: u8) -> Gives {
        let leading = std::mem::take(&mut self.kept[0]);
        if leading == 0 {
            return self.begins(byte, (0x81..=0xFE).contains(&byte));
        }
        let offset = if byte < 0x7F { 0x40 } else { 0x62 };
        let pointer = matches!(byte, 0x40..=0x7E | 0xA1..=0xFE)
            .then(|| usize::from(leading - 0x81) * 157 + usize::from(byte - offset));
        match pointer {
            Some(1133) => return Gives::Codes(0xCA, 0x304),
            Some(1135) => return Gives::Codes(0xCA, 0x30C),
            Some(1164) => return Gives::Codes(0xEA, 0x304),
            Some(1166) => return Gives::Codes(0xEA, 0x30C),
            _ => {}
        }
        let code = pointer.and_then(|pointer| BIG5.code(pointer));
        code.map_or(error_before(byte), Gives::Code)
    }

    /// §12.1.1 EUC-JP decoder.
    fn euc_jp(&mut self, byte: u8) -> Gives {
        let leading = std::mem::take(&mut self.kept[0]);
        match (leading, byte) {
            (0, _) => self.begins(byte, matches!(byte, 0x8E | 0x8F | 0xA1..=0xFE)),
            (0x8E, 0xA1..=0xDF) => Gives::Code(0xFF61 - 0xA1 + u32::from(byte)),
            (0x8F, 0xA1..=0xFE) => {
                (self.mode, self.kept[0]) = (1, byte);
                Gives::Nothing
            }
            _ => {
                let index = match std::mem::take(&mut self.mode) {
                    0 => JIS0208,
                    _ => JIS0212,
                };
                let is_pair = leading >= 0xA1 && (0xA1..=0xFE).contains(&byte);
                let pointer =
                    is_pair.then(|| usize::from(leading - 0xA1) * 94 + usize::from(byte - 0xA1));
                let code = pointer.and_then(|pointer| index.code(pointer));
                code.map_or(error_before(byte), Gives::Code)
            }
        }
    }

    /// §12.2.1 ISO-2022-JP decoder.
    fn iso_2022_jp(&mut self, byte: Option<u8>) -> Gives {
        const ESCAPES: u8 = 0x1B;
        let mode = self.mode;
        if mode < state::ESCAPE_START && byte == Some(ESCAPES) {
            self.mode = state::ESCAPE_START;
            return match mode {
                state::TRAILING => ERROR,
                _ => Gives::Nothing,
            };
        }
        if mode < state::TRAILING {
            let Some(byte) = byte else {
                return Gives::Nothing;
            };
            self.shown &= !HAS_OUTPUT;
            return match (mode, byte) {
                (state::ROMAN, 0x5C) => Gives::Code(0xA5),
                (state::ROMAN, 0x7E) => Gives::Code(0x203E),
                (state::ASCII | state::ROMAN, 0..=0x0D | 0x10..=0x7F) => Gives::Code(byte.into()),
                (state::KATAKANA, 0x21..=0x5F) => Gives::Code(0xFF61 - 0x21 + u32::from(byte)),
                (state::LEADING, 0x21..=0x7E) => {
                    (self.kept[0], self.mode) = (byte, state::TRAILING);
                    Gives::Nothing
                }
                _ => ERROR,
            };
        }
        let output = self.shown & !HAS_OUTPUT;
        match (mode, byte) {
            (state::TRAILING, byte) => {
                self.mode = state::LEADING;
                let leading = std::mem::take(&mut self.kept[0]);
                let byte = byte.filter(|byte| (0x21..=0x7E).contains(byte));
                let pointer =
                    byte.map(|byte| usize::from(leading - 0x21) * 94 + usize::from(byte - 0x21));
                let code = pointer.and_then(|pointer| JIS0208.code(pointer));
                code.map_or(ERROR, Gives::Code)
            }
            (state::ESCAPE_START, Some(byte @ (0x24 | 0x28))) => {
                (self.kept[0], self.mode) = (byte, state::ESCAPE);
                Gives::Nothing
            }
            (state::ESCAPE_START, byte) => {
                (self.shown, self.mode) = (output, output);
                Gives::Bad([byte.unwrap_or(0), 0, 0], u8::from(byte.is_some()))
            }
            (_, byte) => {
                let leading = std::mem::take(&mut self.kept[0]);
                let to = match (leading, byte) {
                    (0x28, Some(0x42)) => state::ASCII,
                    (0x28, Some(0x4A)) => state::ROMAN,
                    (0x28, Some(0x49)) => state::KATAKANA,
                    (0x24, Some(0x40 | 0x42)) => state::LEADING,
                    (_, byte) => {
                        (self.shown, self.mode) = (output, output);
                        let count = 1 + u8::from(byte.is_some());
                        return Gives::Bad([leading, byte.unwrap_or(0), 0], count);
                    }
                };
                let had_output = self.shown & HAS_OUTPUT != 0;
                (self.mode, self.shown) = (to, to | HAS_OUTPUT);
                if had_output { ERROR } else { Gives::Nothing }
            }
        }
    }

    /// §12.3.1 Shift_JIS decoder.
    fn shift_jis(&mut self, byte: u8) -> Gives {
        let leading = std::mem::take(&mut self.kept[0]);
        if leading == 0 {
            return match byte {
                0x80 => Gives::Code(0x80),
                0xA1..=0xDF => Gives::Code(0xFF61 - 0xA1 + u32::from(byte)),
                _ => self.begins(byte, matches!(byte, 0x81..=0x9F | 0xE0..=0xFC)),
            };
        }
        let offset = if byte < 0x7F { 0x40 } else { 0x41 };
        let leading_offset = if leading < 0xA0 { 0x81 } else { 0xC1 };
        let pointer = matches!(byte, 0x40..=0x7E | 0x80..=0xFC)
            .then(|| usize::from(leading - leading_offset) * 188 + usize::from(byte - offset));
        if let Some(pointer @ 8836..=10715) = pointer {
            return Gives::Code(0xE000 - 8836 + pointer as u32);
        }
        let code = pointer.and_then(|pointer| JIS0208.code(pointer));
        code.map_or(error_before(byte), Gives::Code)
    }

    /// §13.1.1 EUC-KR decoder.
    fn euc_kr(&mut self, byte: u8) -> Gives {
        let leading = std::mem::take(&mut self.kept[0]);
        if leading == 0 {
            return self.begins(byte, (0x81..=0xFE).contains(&byte));
        }
        let pointer = (0x41..=0xFE)
            .contains(&byte)
            .then(|| usize::from(leading - 0x81) * 190 + usize::from(byte - 0x41));
        let code = pointer.and_then(|pointer| EUC_KR.code(pointer));
        code.map_or(error_before(byte), Gives::Code)
    }

    /// §14.2.1 shared UTF-16 decoder. The leading byte is kept with 1 behind it, since it may be 0.
    fn utf16(&mut self, is_big: bool, byte: Option<u8>) -> Gives {
        let [leading, is_kept, _] = std::mem::take(&mut self.kept);
        let Some(byte) = byte else {
            let is_open = std::mem::take(&mut self.high) != 0 || is_kept != 0;
            return if is_open { ERROR } else { Gives::Nothing };
        };
        if is_kept == 0 {
            self.kept = [byte, 1, 0];
            return Gives::Nothing;
        }
        let bytes = [leading, byte];
        let unit = if is_big {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        };
        let high = std::mem::take(&mut self.high);
        match unit {
            0xDC00..=0xDFFF if high != 0 => {
                Gives::Code(0x10000 + (u32::from(high & 0x3FF) << 10 | u32::from(unit & 0x3FF)))
            }
            _ if high != 0 => Gives::Bad([leading, byte, 0], 2),
            0xD800..=0xDBFF => {
                self.high = unit;
                Gives::Nothing
            }
            0xDC00..=0xDFFF => ERROR,
            _ => Gives::Code(unit.into()),
        }
    }
}

fn push(to: &mut Vec<u16>, code: u32) {
    match u16::try_from(code) {
        Ok(unit) => to.push(unit),
        Err(_) => {
            let c = char::from_u32(code).expect("an index has code points alone");
            to.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
    }
}
