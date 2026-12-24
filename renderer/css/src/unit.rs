//! What the tokenizer asks of a unit of a text, in either of a text's two forms (css-syntax-3 §4.2 Definitions).
//!
//! §3.3 Preprocessing the input stream is done where a unit is read and not to the text, whose places stay the page's own: a
//! carriage return and a form feed are newlines, and U+0000 and a surrogate without its other half are U+FFFD.

use renderer_base::Text;

pub const TAB: u16 = 9;
pub const LF: u16 = 10;
pub const FF: u16 = 12;
pub const CR: u16 = 13;
pub const REPLACEMENT: u16 = 0xFFFD;

/// A byte of Latin-1 or a 16-bit unit.
pub trait Unit: Copy + PartialEq + 'static {
    fn unit(self) -> u16;
    fn text(units: &[Self]) -> Text;
}

impl Unit for u8 {
    #[inline(always)]
    fn unit(self) -> u16 {
        u16::from(self)
    }

    fn text(units: &[u8]) -> Text {
        Text::Latin1(units.into())
    }
}

impl Unit for u16 {
    #[inline(always)]
    fn unit(self) -> u16 {
        self
    }

    fn text(units: &[u16]) -> Text {
        Text::from_units(units)
    }
}

const DIGIT: u8 = 1;
const HEX: u8 = 2;
/// An ident-start code point.
const START: u8 = 4;
const SPACE: u8 = 8;
/// It cannot stand in an unquoted url.
const UNPRINTABLE: u8 = 16;

/// What the units below 0x80 are. Every other one can begin an ident, as in Chrome 159.0.8154.112: of the ones §4.2 leaves
/// out, U+0080, U+00D7, U+037E and U+2028 among them, it takes all.
const CLASSES: [u8; 0x80] = {
    let mut classes = [0; 0x80];
    let mut c = 0;
    while c < 0x80 {
        classes[c] = match c as u8 {
            b'0'..=b'9' => DIGIT | HEX,
            b'a'..=b'f' | b'A'..=b'F' => HEX | START,
            b'g'..=b'z' | b'G'..=b'Z' | b'_' | 0 => START,
            b'\t' | b'\n' | 12 | b'\r' | b' ' => SPACE,
            1..=8 | 11 | 14..=31 | 127 => UNPRINTABLE,
            _ => 0,
        };
        c += 1;
    }
    classes
};

#[inline(always)]
fn class(unit: u16) -> u8 {
    CLASSES.get(usize::from(unit)).copied().unwrap_or(START)
}

#[inline(always)]
pub fn is_digit(unit: u16) -> bool {
    class(unit) & DIGIT != 0
}

#[inline(always)]
pub fn is_hex(unit: u16) -> bool {
    class(unit) & HEX != 0
}

#[inline(always)]
pub fn is_ident_start(unit: u16) -> bool {
    class(unit) & START != 0
}

#[inline(always)]
pub fn is_ident(unit: u16) -> bool {
    class(unit) & (START | DIGIT) != 0 || unit == b'-' as u16
}

#[inline(always)]
pub fn is_space(unit: u16) -> bool {
    class(unit) & SPACE != 0
}

#[inline(always)]
pub fn is_unprintable(unit: u16) -> bool {
    class(unit) & UNPRINTABLE != 0
}

#[inline(always)]
pub fn is_newline(unit: u16) -> bool {
    matches!(unit, LF | FF | CR)
}

/// The unit in lower case where it is an ASCII letter.
#[inline(always)]
pub fn lower(unit: u16) -> u16 {
    if matches!(unit, 0x41..=0x5A) {
        unit | 0x20
    } else {
        unit
    }
}
