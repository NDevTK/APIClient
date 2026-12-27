//! ECMAScript §19.2.6.5 Decode ( string, preserveEscapeSet ) with an empty set, as decodeURIComponent does it, a unit at a time.
//! With `plus` it is URL §5.1 application/x-www-form-urlencoded parsing: a `+` is a space, and no text is an error. `step` reads
//! of those only the ones that ECMAScript reads too; whatever another is decoded to, one of these is too.

use crate::Text;
use std::ops::Range;

/// Between two units, a number: what was read of an escape and of a character that several escapes spell.
///
/// Bits 0 and 1: 1 behind a `%`, 2 behind its first digit, which bits 2 to 5 hold. Bits 6 and 7: bytes that the character still
/// needs; 8 and 9: how many it has beside the first. The rest: its bits so far.
pub type State = u32;

const DIGIT: u32 = 2;
const NEEDS: u32 = 6;
const HAS: u32 = 8;
const BITS: u32 = 10;

fn digit(unit: u16) -> Option<u32> {
    char::from_u32(unit.into())?.to_digit(16)
}

/// What a unit makes: the state behind it and the character that is whole with it, if one is. `None` where the text has no
/// decoding, which is an error thrown.
pub fn step(state: State, unit: u16, plus: bool) -> Option<(State, Option<u32>)> {
    let rest = state >> NEEDS;
    match state & 3 {
        0 if unit == u16::from(b'%') => Some((state | 1, None)),
        // Inside of a character only an escape goes on.
        0 if rest != 0 => None,
        0 if plus && unit == u16::from(b'+') => Some((0, Some(0x20))),
        0 => Some((0, Some(unit.into()))),
        1 => Some((state & !3 | 2 | digit(unit)? << DIGIT, None)),
        _ => {
            let byte = (state >> DIGIT & 15) << 4 | digit(unit)?;
            byte_read(rest << NEEDS, byte)
        }
    }
}

/// Unicode §3.9 UTF-8, table 3-7: well-formed byte sequences.
fn byte_read(state: State, byte: u32) -> Option<(State, Option<u32>)> {
    let (needs, has, bits) = (state >> NEEDS & 3, state >> HAS & 3, state >> BITS);
    if needs == 0 {
        let (needs, bits) = match byte {
            0..=0x7F => return Some((0, Some(byte))),
            0xC2..=0xDF => (1, byte & 0x1F),
            0xE0..=0xEF => (2, byte & 0x0F),
            0xF0..=0xF4 => (3, byte & 0x07),
            _ => return None,
        };
        return Some((needs << NEEDS | needs << HAS | bits << BITS, None));
    }
    if byte & 0xC0 != 0x80 {
        return None;
    }
    let bits = bits << 6 | byte & 0x3F;
    if needs > 1 {
        return Some(((needs - 1) << NEEDS | has << HAS | bits << BITS, None));
    }
    let least = [0, 0x80, 0x800, 0x1_0000][has as usize];
    let is_one = bits >= least && char::from_u32(bits).is_some();
    is_one.then_some((0, Some(bits)))
}

/// The escapes that spell a character, in the digits that browsers write.
pub fn escapes(character: char) -> Text {
    let mut bytes = [0; 4];
    let escapes = character
        .encode_utf8(&mut bytes)
        .bytes()
        .map(|byte| format!("%{byte:02X}"));
    Text::from(&escapes.collect::<String>()[..])
}

/// Whether a text may end in this state.
pub fn ends(state: State) -> bool {
    state == 0
}

/// URL §5.1 application/x-www-form-urlencoded parsing of a name or a value: a broken escape stays, and bytes that are no UTF-8
/// become U+FFFD.
fn form(units: impl IntoIterator<Item = u16>) -> Vec<(u16, Range<u32>)> {
    let (mut bytes, mut from, mut at) = (Vec::new(), Vec::new(), 0);
    for character in char::decode_utf16(units) {
        let character = character.unwrap_or(char::REPLACEMENT_CHARACTER);
        bytes.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
        from.resize(bytes.len(), at);
        at += character.len_utf16() as u32;
    }
    from.push(at);
    let digit = |at: usize| char::from(*bytes.get(at)?).to_digit(16);
    // The bytes that are spelled, and where each begins.
    let (mut spelled, mut begin, mut at) = (Vec::with_capacity(bytes.len()), Vec::new(), 0);
    while let Some(byte) = bytes.get(at) {
        begin.push(from[at]);
        at += 1;
        spelled.push(match (byte, digit(at), digit(at + 1)) {
            (b'%', Some(high), Some(low)) => {
                at += 2;
                (high << 4 | low) as u8
            }
            (b'+', ..) => b' ',
            _ => *byte,
        });
    }
    begin.push(from[bytes.len()]);
    let (mut decoded, mut at) = (Vec::new(), 0);
    let mut put = |character: char, length: usize| {
        let units = begin[at]..begin[at + length];
        for unit in character.encode_utf16(&mut [0; 2]) {
            decoded.push((*unit, units.clone()));
        }
        at += length;
    };
    for chunk in spelled.utf8_chunks() {
        chunk.valid().chars().for_each(|c| put(c, c.len_utf8()));
        if !chunk.invalid().is_empty() {
            put(char::REPLACEMENT_CHARACTER, chunk.invalid().len());
        }
    }
    decoded
}

/// The decoding of a whole text, which with `plus` every text has.
pub fn decoded(units: impl IntoIterator<Item = u16>, plus: bool) -> Option<Vec<u16>> {
    let places = places(units, plus)?;
    Some(places.into_iter().map(|(unit, _)| unit).collect())
}

/// The same, with the units of the text that spell each: both halves of a character past the BMP name all of its.
pub fn places(units: impl IntoIterator<Item = u16>, plus: bool) -> Option<Vec<(u16, Range<u32>)>> {
    if plus {
        return Some(form(units));
    }
    let (mut state, mut text, mut from, mut at) = (0, Vec::new(), 0, 0);
    for unit in units {
        let (next, character) = step(state, unit, false)?;
        (state, at) = (next, at + 1);
        let Some(c) = character else { continue };
        match (u16::try_from(c), char::from_u32(c)) {
            // Half of a character past the BMP is a unit like any other.
            (Ok(unit), _) => text.push((unit, from..at)),
            (_, Some(c)) => {
                let mut halves = [0; 2];
                let halves = c.encode_utf16(&mut halves);
                text.extend(halves.iter().map(|unit| (*unit, from..at)));
            }
            _ => unreachable!("an escape spells a character"),
        }
        from = at;
    }
    ends(state).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::{decoded, places};
    use crate::Text;

    #[test]
    fn a_text_is_decoded_as_ecmascript_does() {
        let of = |text: &str| {
            decoded(Text::from(text).units(), false)
                .map(|units| Text::from_units(&units).to_string())
        };
        for (text, expected) in [
            ("a%3Cb+%3e", Some("a<b+>")),
            ("%C3%A9\u{E9}", Some("\u{E9}\u{E9}")),
            ("%E2%82%AC", Some("\u{20AC}")),
            ("%F0%9F%98%80", Some("\u{1F600}")),
            ("\u{1F600}%20", Some("\u{1F600} ")),
            ("%", None),
            ("%3", None),
            ("%3G", None),
            ("%C3", None),
            ("%C3a", None),
            ("%C3%28", None),
            ("%80", None),
            ("%C0%BC", None),
            ("%E0%80%BC", None),
            ("%ED%A0%80", None),
            ("%F4%90%80%80", None),
        ] {
            assert_eq!(of(text).as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn every_text_is_decoded_as_a_form() {
        for (text, expected) in [
            ("a+b%2B%3c", "a b+<"),
            ("%C3%A9\u{E9}\u{1F600}", "\u{E9}\u{E9}\u{1F600}"),
            ("%", "%"),
            ("%3", "%3"),
            ("%3G%%41", "%3G%A"),
            ("%C3a%80", "\u{FFFD}a\u{FFFD}"),
            ("%E2%82", "\u{FFFD}"),
            ("%EF%BB%BFa", "\u{FEFF}a"),
        ] {
            let units = decoded(Text::from(text).units(), true).expect("a form's text");
            assert_eq!(Text::from_units(&units).to_string(), expected, "{text}");
        }
    }

    #[test]
    fn a_unit_names_the_units_that_spell_it() {
        for (text, plus) in [
            ("a%3Cb%C3%A9+\u{E9}%F0%9F%98%80", false),
            ("a+%2B%C3%A9%F0%9F%98%80\u{1F600}%E2%82x%", true),
        ] {
            let units: Vec<u16> = Text::from(text).units().collect();
            let mut at = 0;
            let all = places(units.iter().copied(), plus).expect("a text that has a decoding");
            for (i, (unit, of)) in all.iter().enumerate() {
                let is_half = (0xDC00..0xE000).contains(unit) && all[i - 1].1 == *of;
                assert_eq!(if is_half { of.start } else { at }, of.start);
                at = of.end;
                let alone = units[of.start as usize..of.end as usize].iter().copied();
                let alone = decoded(alone, plus).expect("a piece of it");
                assert!(alone.contains(unit), "{text} {of:?}");
            }
            assert_eq!(at as usize, units.len());
        }
    }
}
