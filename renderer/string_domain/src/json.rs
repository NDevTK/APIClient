//! Whether a string is JSON, ECMA-262 §25.5.1.1 ParseJSON: RFC 8259's grammar, with what is open kept in one number. A text
//! that nests deeper than [`DEPTH`] is held by neither answer.

use crate::test::State;

const DEPTH: u32 = 31;

/// What is read next, or was read last. In a state's first number, with `KEY` for a string that is a name.
const VALUE: u32 = 0;
const FIRST_VALUE: u32 = 1;
const NAME: u32 = 2;
const FIRST_NAME: u32 = 3;
const COLON: u32 = 4;
/// Behind a value.
const BEHIND: u32 = 5;
const STRING: u32 = 6;
const ESCAPE: u32 = 7;
/// The hexadecimal digits of a `\u` that are left, 4 to 1, behind this.
const DIGITS: u32 = 8;
const MINUS: u32 = 13;
const ZERO: u32 = 14;
const WHOLE: u32 = 15;
const POINT: u32 = 16;
const PART: u32 = 17;
const EXPONENT: u32 = 18;
const EXPONENT_SIGN: u32 = 19;
const POWER: u32 = 20;
/// The letters of a word that are left, behind this and four times the word's place.
const WORD: u32 = 24;
const WORDS: [&[u8]; 3] = [b"rue", b"alse", b"ull"];
const TOO_DEEP: u32 = 62;
const WRONG: u32 = 63;
const KEY: u32 = 64;

pub(crate) fn begin() -> State {
    (VALUE, 1)
}

/// The units the grammar tells apart.
pub(crate) fn units() -> Vec<(u16, u16)> {
    let each = b"{}[]:,\"\\/bfnrtueEals+-.0\t\n\r "
        .iter()
        .map(|&b| (b.into(), b.into()));
    each.chain([(0, 0x1F), (0x31, 0x39), (0x41, 0x46), (0x61, 0x66)])
        .collect()
}

/// The second number is what is open: a 1, then a bit for each, 1 for an object and 0 for an array, the innermost last.
pub(crate) fn step((first, open): State, unit: u16) -> State {
    let (phase, key) = (first & 63, first & KEY);
    let c = u8::try_from(unit).unwrap_or(b'~');
    let space = matches!(c, b' ' | b'\t' | b'\n' | b'\r');
    let wrong = (WRONG, 0);
    let enter = |object: u32| {
        if open >> DEPTH != 0 {
            return (TOO_DEEP, 0);
        }
        (
            if object == 1 { FIRST_NAME } else { FIRST_VALUE },
            open << 1 | object,
        )
    };
    match (phase, c) {
        (WRONG | TOO_DEEP, _) => (first, open),
        (STRING, b'"') => (if key == 0 { BEHIND } else { COLON }, open),
        (STRING, b'\\') => (ESCAPE | key, open),
        (STRING, 0..=0x1F) => wrong,
        (STRING, _) => (first, open),
        (ESCAPE, b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => (STRING | key, open),
        (ESCAPE, b'u') => ((DIGITS + 4) | key, open),
        (9..=12, b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F') => (
            if phase == DIGITS + 1 {
                STRING | key
            } else {
                first - 1
            },
            open,
        ),
        (24..=35, _) => {
            let (word, left) = (WORDS[((phase - WORD) / 4) as usize], (phase - WORD) % 4 + 1);
            match word.get(word.len() - left as usize) {
                Some(&letter) if letter == c => (if left == 1 { BEHIND } else { phase - 1 }, open),
                _ => wrong,
            }
        }
        (MINUS, b'0') => (ZERO, open),
        (MINUS, b'1'..=b'9') | (WHOLE, b'0'..=b'9') => (WHOLE, open),
        (ZERO | WHOLE, b'.') => (POINT, open),
        (POINT | PART, b'0'..=b'9') => (PART, open),
        (ZERO | WHOLE | PART, b'e' | b'E') => (EXPONENT, open),
        (EXPONENT, b'+' | b'-') => (EXPONENT_SIGN, open),
        (EXPONENT | EXPONENT_SIGN | POWER, b'0'..=b'9') => (POWER, open),
        (VALUE | FIRST_VALUE | NAME | FIRST_NAME | COLON | BEHIND, _) if space => (first, open),
        (ZERO | WHOLE | PART | POWER, _) if space => (BEHIND, open),
        (NAME | FIRST_NAME, b'"') => (STRING | KEY, open),
        (COLON, b':') => (VALUE, open),
        (VALUE | FIRST_VALUE, b'"') => (STRING, open),
        (VALUE | FIRST_VALUE, b'{') => enter(1),
        (VALUE | FIRST_VALUE, b'[') => enter(0),
        (VALUE | FIRST_VALUE, b'-') => (MINUS, open),
        (VALUE | FIRST_VALUE, b'0') => (ZERO, open),
        (VALUE | FIRST_VALUE, b'1'..=b'9') => (WHOLE, open),
        (VALUE | FIRST_VALUE, b't') => (WORD + 2, open),
        (VALUE | FIRST_VALUE, b'f') => (WORD + 4 + 3, open),
        (VALUE | FIRST_VALUE, b'n') => (WORD + 8 + 2, open),
        (FIRST_NAME, b'}') | (FIRST_VALUE, b']') => (BEHIND, open >> 1),
        (BEHIND | ZERO | WHOLE | PART | POWER, b'}' | b']' | b',') if open > 1 => {
            match (c, open & 1) {
                (b',', object) => (if object == 1 { NAME } else { VALUE }, open),
                (b'}', 1) | (b']', 0) => (BEHIND, open >> 1),
                _ => wrong,
            }
        }
        _ => wrong,
    }
}

/// Whether the text that ends here is JSON; `None` for one that nests too deep to say.
pub(crate) fn answer((first, open): State) -> Option<bool> {
    match first {
        TOO_DEEP => None,
        BEHIND | ZERO | WHOLE | PART | POWER => Some(open == 1),
        _ => Some(false),
    }
}

/// The answer where no unit can change it.
pub(crate) fn decided((first, _): State) -> Option<bool> {
    (first == WRONG).then_some(false)
}

pub(crate) fn is_outside((first, _): State) -> bool {
    first == TOO_DEEP
}
