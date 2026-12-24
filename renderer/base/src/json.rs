//! Whether a string is JSON, ECMA-262 §25.5.1.1 ParseJSON: RFC 8259's grammar, a unit at a time.

/// Where a text stands, and what is open there. Who holds many texts at once keeps that in one number: a 1, then a bit for each,
/// 1 for an object and 0 for an array, the innermost last. A text that nests deeper than 31 is held by neither answer.
pub type State = (u32, u32);

/// What is open.
trait Open {
    /// Whether there was room for it.
    fn push(&mut self, object: bool) -> bool;
    fn pop(&mut self);
    /// Whether the innermost is an object, if anything is open.
    fn last(&self) -> Option<bool>;
}

impl Open for u32 {
    fn push(&mut self, object: bool) -> bool {
        let room = *self >> 31 == 0;
        if room {
            *self = *self << 1 | u32::from(object);
        }
        room
    }

    fn pop(&mut self) {
        *self >>= 1;
    }

    fn last(&self) -> Option<bool> {
        (*self > 1).then_some(*self & 1 == 1)
    }
}

impl Open for Vec<bool> {
    fn push(&mut self, object: bool) -> bool {
        Vec::push(self, object);
        true
    }

    fn pop(&mut self) {
        Vec::pop(self);
    }

    fn last(&self) -> Option<bool> {
        self[..].last().copied()
    }
}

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

pub fn begin() -> State {
    (VALUE, 1)
}

/// The units the grammar tells apart.
pub fn units() -> Vec<(u16, u16)> {
    let each = b"{}[]:,\"\\/bfnrtueEals+-.0\t\n\r "
        .iter()
        .map(|&b| (b.into(), b.into()));
    each.chain([(0, 0x1F), (0x31, 0x39), (0x41, 0x46), (0x61, 0x66)])
        .collect()
}

pub fn step((first, mut open): State, unit: u16) -> State {
    let first = read(first, &mut open, unit);
    (
        first,
        if matches!(first, WRONG | TOO_DEEP) {
            0
        } else {
            open
        },
    )
}

/// Whether a text is JSON, however deep it nests.
pub fn is_json(units: impl IntoIterator<Item = u16>) -> bool {
    let mut open: Vec<bool> = Vec::new();
    let state = units
        .into_iter()
        .fold(VALUE, |first, unit| read(first, &mut open, unit));
    ends(state) && open.is_empty()
}

/// The grammar's step from what was read to what is read next.
fn read(first: u32, open: &mut impl Open, unit: u16) -> u32 {
    let (phase, key) = (first & 63, first & KEY);
    let c = u8::try_from(unit).unwrap_or(b'~');
    let space = matches!(c, b' ' | b'\t' | b'\n' | b'\r');
    match (phase, c) {
        (WRONG | TOO_DEEP, _) => first,
        (STRING, b'"') => {
            if key == 0 {
                BEHIND
            } else {
                COLON
            }
        }
        (STRING, b'\\') => ESCAPE | key,
        (STRING, 0..=0x1F) => WRONG,
        (STRING, _) => first,
        (ESCAPE, b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => STRING | key,
        (ESCAPE, b'u') => (DIGITS + 4) | key,
        (9..=12, b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F') => {
            if phase == DIGITS + 1 {
                STRING | key
            } else {
                first - 1
            }
        }
        (24..=35, _) => {
            let (word, left) = (WORDS[((phase - WORD) / 4) as usize], (phase - WORD) % 4 + 1);
            match word.get(word.len() - left as usize) {
                Some(&letter) if letter == c => {
                    if left == 1 {
                        BEHIND
                    } else {
                        phase - 1
                    }
                }
                _ => WRONG,
            }
        }
        (MINUS, b'0') => ZERO,
        (MINUS, b'1'..=b'9') | (WHOLE, b'0'..=b'9') => WHOLE,
        (ZERO | WHOLE, b'.') => POINT,
        (POINT | PART, b'0'..=b'9') => PART,
        (ZERO | WHOLE | PART, b'e' | b'E') => EXPONENT,
        (EXPONENT, b'+' | b'-') => EXPONENT_SIGN,
        (EXPONENT | EXPONENT_SIGN | POWER, b'0'..=b'9') => POWER,
        (VALUE | FIRST_VALUE | NAME | FIRST_NAME | COLON | BEHIND, _) if space => first,
        (ZERO | WHOLE | PART | POWER, _) if space => BEHIND,
        (NAME | FIRST_NAME, b'"') => STRING | KEY,
        (COLON, b':') => VALUE,
        (VALUE | FIRST_VALUE, b'"') => STRING,
        (VALUE | FIRST_VALUE, b'{') => {
            if open.push(true) {
                FIRST_NAME
            } else {
                TOO_DEEP
            }
        }
        (VALUE | FIRST_VALUE, b'[') => {
            if open.push(false) {
                FIRST_VALUE
            } else {
                TOO_DEEP
            }
        }
        (VALUE | FIRST_VALUE, b'-') => MINUS,
        (VALUE | FIRST_VALUE, b'0') => ZERO,
        (VALUE | FIRST_VALUE, b'1'..=b'9') => WHOLE,
        (VALUE | FIRST_VALUE, b't') => WORD + 2,
        (VALUE | FIRST_VALUE, b'f') => WORD + 4 + 3,
        (VALUE | FIRST_VALUE, b'n') => WORD + 8 + 2,
        (FIRST_NAME, b'}') | (FIRST_VALUE, b']') => {
            open.pop();
            BEHIND
        }
        (BEHIND | ZERO | WHOLE | PART | POWER, b'}' | b']' | b',') => match (c, open.last()) {
            (b',', Some(object)) => {
                if object {
                    NAME
                } else {
                    VALUE
                }
            }
            (b'}', Some(true)) | (b']', Some(false)) => {
                open.pop();
                BEHIND
            }
            _ => WRONG,
        },
        _ => WRONG,
    }
}

fn ends(first: u32) -> bool {
    matches!(first, BEHIND | ZERO | WHOLE | PART | POWER)
}

/// Whether the text that ends here is JSON; `None` for one that nests too deep to say.
pub fn answer((first, open): State) -> Option<bool> {
    match first {
        TOO_DEEP => None,
        _ => Some(ends(first) && open == 1),
    }
}

/// The answer where no unit can change it.
pub fn decided((first, _): State) -> Option<bool> {
    (first == WRONG).then_some(false)
}

pub fn is_outside((first, _): State) -> bool {
    first == TOO_DEEP
}
