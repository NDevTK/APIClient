//! Whether a string is JSON, ECMA-262 §25.5.1.1 ParseJSON: RFC 8259's grammar, a unit at a time.

use std::ops::Range;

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
/// Where the value at a place of a JSON text stands.
enum Found {
    /// Its units, and where its member begins if it is one of an object.
    Value(Range<usize>, Option<usize>),
    /// The container has none there: where it ends, whether it is empty, and whether it is an array that is as long as the key says.
    Absent {
        end: usize,
        is_empty: bool,
        is_next: bool,
        is_object: bool,
    },
}

/// The keys of an RFC 6901 JSON Pointer.
fn keys(pointer: &str) -> impl Iterator<Item = String> {
    let keys = pointer.split('/').skip(1);
    keys.map(|key| key.replace("~1", "/").replace("~0", "~"))
}

fn is(text: &[u16], at: usize, byte: u8) -> bool {
    text.get(at) == Some(&u16::from(byte))
}

fn behind_space(text: &[u16], at: usize) -> usize {
    at + text[at..]
        .iter()
        .take_while(|unit| is_space(**unit))
        .count()
}

/// The place behind the value of a JSON text that begins at `at`.
fn behind_value(text: &[u16], at: usize) -> usize {
    let (mut at, mut depth) = (at, 0);
    loop {
        if is(text, at, b'"') {
            at += 1;
            while !is(text, at, b'"') {
                at += if is(text, at, b'\\') { 2 } else { 1 };
            }
            at += 1;
        } else if is(text, at, b'{') || is(text, at, b'[') {
            (at, depth) = (at + 1, depth + 1);
        } else if is(text, at, b'}') || is(text, at, b']') {
            (at, depth) = (at + 1, depth - 1);
        } else {
            let ends = |unit: &u16| {
                let ends = b",]}[{\"".iter().any(|byte| u16::from(*byte) == *unit);
                ends || depth == 0 && is_space(*unit)
            };
            let units = text[at..].iter().take_while(|unit| !ends(unit)).count();
            at += units.max(usize::from(depth > 0));
        }
        if depth == 0 {
            return at;
        }
    }
}

/// `None` where nothing in the text could stand there, or where it is no JSON, as one that a path was only given to be.
fn find(text: &[u16], pointer: &str) -> Option<Found> {
    if !is_json(text.iter().copied()) {
        return None;
    }
    let mut at = behind_space(text, 0);
    let mut member = None;
    let mut keys = keys(pointer).peekable();
    while let Some(key) = keys.next() {
        let is_object = is(text, at, b'{');
        if !is_object && !is(text, at, b'[') {
            return None;
        }
        at = behind_space(text, at + 1);
        let (mut index, first) = (0, at);
        loop {
            if is(text, at, b'}') || is(text, at, b']') {
                let absent = Found::Absent {
                    end: at,
                    is_empty: at == first,
                    is_next: key == index.to_string(),
                    is_object,
                };
                return keys.peek().is_none().then_some(absent);
            }
            if is(text, at, b',') {
                (at, index) = (behind_space(text, at + 1), index + 1);
            }
            let begin = at;
            let is_it = if is_object {
                let end = behind_value(text, at);
                let name = unescaped(&text[at + 1..end - 1]);
                // Behind the colon.
                at = behind_space(text, behind_space(text, end) + 1);
                name == key
            } else {
                index.to_string() == key
            };
            if is_it {
                member = is_object.then_some(begin);
                break;
            }
            at = behind_space(text, behind_value(text, at));
            index += usize::from(is(text, at, b']'));
        }
    }
    Some(Found::Value(at..behind_value(text, at), member))
}

/// The units of the value at a place of a JSON text, which is an RFC 6901 JSON Pointer. Of a key that stands twice, the first.
///
/// Residual: ECMA-262 §25.5.1 JSON.parse takes the last. The diff that reads on finds that; until then a text with a key twice is edited where
/// nobody reads, and the path strays.
pub fn at(text: &[u16], pointer: &str) -> Option<Range<usize>> {
    match find(text, pointer)? {
        Found::Value(units, _) => Some(units),
        Found::Absent { .. } => None,
    }
}

/// The units that the string at a place spells, if one stands there.
pub fn text(json: &[u16], pointer: &str) -> Option<Vec<u16>> {
    let of = at(json, pointer)?;
    is(json, of.start, b'"').then(|| units_of(&json[of.start + 1..of.end - 1]))
}

/// The units of the name of the member at a place, if it is one of an object.
pub fn name(pointer: &str) -> Option<Vec<u16>> {
    keys(pointer).last().map(|key| key.encode_utf16().collect())
}

/// The units of the string that names the member at a place, if it is one of an object.
pub fn named_at(text: &[u16], pointer: &str) -> Option<Range<usize>> {
    match find(text, pointer)? {
        Found::Value(_, begin) => begin.map(|begin| begin..behind_value(text, begin)),
        Found::Absent { .. } => None,
    }
}

/// The text with another name for the member at a place, a string of JSON, or with one of that name and no value where the object has none there.
pub fn renamed(text: &[u16], pointer: &str, name: &[u16]) -> Option<Vec<u16>> {
    let (from, to, member) = match find(text, pointer)? {
        Found::Value(_, begin) => {
            let begin = begin?;
            (begin, behind_value(text, begin), name.to_vec())
        }
        Found::Absent {
            end,
            is_empty,
            is_object,
            ..
        } if is_object => {
            let before = if is_empty { "" } else { "," };
            let member = before.encode_utf16().chain(name.iter().copied());
            (end, end, member.chain(":null".encode_utf16()).collect())
        }
        Found::Absent { .. } => return None,
    };
    Some([&text[..from], &member, &text[to..]].concat())
}

/// The text with another value there, or with no such member. `None` where the text cannot have that.
pub fn with(text: &[u16], pointer: &str, value: Option<&[u16]>) -> Option<Vec<u16>> {
    let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let spliced = |from: usize, to: usize, by: &[u16]| [&text[..from], by, &text[to..]].concat();
    Some(match (find(text, pointer)?, value) {
        (Found::Value(of, _), Some(value)) => spliced(of.start, of.end, value),
        (Found::Value(of, None), None) if pointer.is_empty() => {
            spliced(of.start, of.end, &units("null"))
        }
        // A list has no hole: it ends there.
        (Found::Value(of, None), None) => {
            let mut end = behind_space(text, of.end);
            while is(text, end, b',') {
                end = behind_space(text, behind_value(text, behind_space(text, end + 1)));
            }
            let before = text[..of.start].iter().rposition(|unit| !is_space(*unit));
            let comma = before.filter(|at| is(text, *at, b','));
            spliced(comma.unwrap_or(of.start), end, &[])
        }
        (Found::Value(of, Some(begin)), None) => {
            let behind = behind_space(text, of.end);
            if is(text, behind, b',') {
                spliced(begin, behind_space(text, behind + 1), &[])
            } else {
                let before = text[..begin].iter().rposition(|unit| !is_space(*unit));
                let comma = before.filter(|at| is(text, *at, b','));
                spliced(comma.unwrap_or(begin), of.end, &[])
            }
        }
        (
            Found::Absent {
                end,
                is_empty,
                is_next,
                is_object,
            },
            Some(value),
        ) if is_object || is_next => {
            let mut member = if is_empty { Vec::new() } else { units(",") };
            if is_object {
                let key = keys(pointer).last().expect("the whole is never absent");
                member.extend(quoted(&units(&key)));
                member.extend(units(":"));
            }
            member.extend(value);
            spliced(end, end, &member)
        }
        (Found::Absent { .. }, _) => return None,
    })
}

/// A string of JSON that spells the units, as ECMA-262 §25.5.2.3 QuoteJSONString does.
pub fn quoted(units: &[u16]) -> Vec<u16> {
    let mut out = vec![u16::from(b'"')];
    for character in char::decode_utf16(units.iter().copied()) {
        let escaped = match character {
            Ok(c @ ('"' | '\\')) => format!("\\{c}"),
            Ok(c) if c < ' ' => format!("\\u{:04x}", u32::from(c)),
            Ok(c) => c.to_string(),
            Err(alone) => format!("\\u{:04x}", alone.unpaired_surrogate()),
        };
        out.extend(escaped.encode_utf16());
    }
    out.push(u16::from(b'"'));
    out
}

fn is_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x0A | 0x0D | 0x09)
}

/// What the units between the quotes of a JSON string spell.
fn unescaped(units: &[u16]) -> String {
    String::from_utf16_lossy(&units_of(units))
}

fn units_of(units: &[u16]) -> Vec<u16> {
    let (mut text, mut at) = (Vec::new(), 0);
    while let Some(unit) = units.get(at) {
        at += 1;
        if *unit != u16::from(b'\\') {
            text.push(*unit);
            continue;
        }
        let escape = units[at];
        at += 1;
        text.push(match u8::try_from(escape) {
            Ok(b'b') => 8,
            Ok(b'f') => 12,
            Ok(b'n') => 10,
            Ok(b'r') => 13,
            Ok(b't') => 9,
            Ok(b'u') => {
                let digits = units[at..at + 4].iter();
                let digit = |unit: &u16| char::from_u32((*unit).into())?.to_digit(16);
                at += 4;
                digits
                    .filter_map(digit)
                    .fold(0, |n, digit| n << 4 | digit as u16)
            }
            _ => escape,
        });
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{at, is_json, name, named_at, renamed, with};

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn a_member_has_a_name_and_takes_another() {
        let text = units(r#" {"a/b": [1, {"c" : 2}], "d":{}} "#);
        for (pointer, had, expected) in [
            ("/a~1b", Some("a/b"), r#" {"n": [1, {"c" : 2}], "d":{}} "#),
            (
                "/a~1b/1/c",
                Some("c"),
                r#" {"a/b": [1, {"n" : 2}], "d":{}} "#,
            ),
            ("/d/x", None, r#" {"a/b": [1, {"c" : 2}], "d":{"n":null}} "#),
            ("/x", None, r#" {"a/b": [1, {"c" : 2}], "d":{},"n":null} "#),
        ] {
            let of = named_at(&text, pointer).map(|of| &text[of.start + 1..of.end - 1]);
            assert_eq!(
                of.map(String::from_utf16_lossy).as_deref(),
                had,
                "{pointer}"
            );
            assert!(of.is_none_or(|of| name(pointer).as_deref() == Some(of)));
            let other = renamed(&text, pointer, &units(r#""n""#)).expect("it takes one");
            assert_eq!(String::from_utf16_lossy(&other), expected, "{pointer}");
        }
        for none in ["", "/a~1b/0", "/a~1b/2"] {
            assert!(renamed(&text, none, &units(r#""n""#)).is_none(), "{none}");
        }
    }

    #[test]
    fn a_place_has_a_value_and_takes_another() {
        let text = units(r#" {"a/b": [1, {"~\u0041": "x\"]y"}, true], "c" : {} , "d":null} "#);
        for (pointer, expected) in [
            ("/a~1b/0", "1"),
            ("/a~1b/1/~0A", r#""x\"]y""#),
            ("/a~1b/2", "true"),
            ("/c", "{}"),
            ("/d", "null"),
        ] {
            let of = at(&text, pointer).expect("it is there");
            assert_eq!(String::from_utf16_lossy(&text[of]), expected, "{pointer}");
            let other = with(&text, pointer, Some(&units("[7]"))).expect("it takes one");
            assert!(is_json(other.iter().copied()));
            let of = at(&other, pointer).expect("it is there");
            assert_eq!(String::from_utf16_lossy(&other[of]), "[7]", "{pointer}");
        }
        assert_eq!(at(&text, "").map(|of| of.start), Some(1));
        for absent in ["/x", "/a~1b/3", "/c/x", "/c/x/y", "/d/x"] {
            assert!(at(&text, absent).is_none(), "{absent}");
        }
    }

    #[test]
    fn members_come_and_go() {
        for (text, pointer, value, expected) in [
            ("{}", "/a", Some("1"), Some(r#"{"a":1}"#)),
            (
                r#"{"a":1}"#,
                "/b\"",
                Some("{}"),
                Some(r#"{"a":1,"b\"":{}}"#),
            ),
            ("[]", "/0", Some("2"), Some("[2]")),
            ("[1]", "/1", Some("2"), Some("[1,2]")),
            ("[1]", "/2", Some("2"), None),
            ("[1, [2], 3]", "/1", None, Some("[1]")),
            ("[ 1 ]", "/0", None, Some("[ ]")),
            (r#"{"a":1, "b":2}"#, "/a", None, Some(r#"{"b":2}"#)),
            (r#"{"a":1, "b":2}"#, "/b", None, Some(r#"{"a":1}"#)),
            (r#"{ "a":1 }"#, "/a", None, Some("{  }")),
            ("{}", "/a/b", Some("1"), None),
            ("7", "", Some("[]"), Some("[]")),
            ("7", "/a", Some("[]"), None),
        ] {
            let of = with(&units(text), pointer, value.map(units).as_deref());
            let of = of.map(|of| String::from_utf16_lossy(&of));
            assert_eq!(of.as_deref(), expected, "{text} {pointer}");
        }
    }
}
