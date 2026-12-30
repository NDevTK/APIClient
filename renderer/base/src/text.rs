//! Immutable text as ECMAScript §6.1.4 The String Type has it: a sequence of 16-bit units, any of them.

use std::fmt::Write;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A text in one of two forms. One whose units all fit a byte is always `Latin1`, so equal texts have one form. A clone shares its units.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Text {
    Latin1(Arc<[u8]>),
    Units(Arc<[u16]>),
}

/// Units at each end of a long text that its `hash_units` goes by, and how many pieces of so many units between them.
const END: usize = 1024;
const PIECES: usize = 128;
const PIECE: usize = 8;

/// The hash of a text for a table that compares the whole texts, and for nothing else: of a long one it goes by the length, the ends and some
/// places between, since a reply and a sheet are looked up for each path that comes to them. V8 has the length alone for more than 2^14 units.
pub fn hash_units<T: Hash>(units: &[T], state: &mut impl Hasher) {
    state.write_usize(units.len());
    let middle = units.len().saturating_sub(2 * END);
    if middle <= PIECES * PIECE {
        return T::hash_slice(units, state);
    }
    T::hash_slice(&units[..END], state);
    for i in 0..PIECES {
        let at = END + i * (middle - PIECE) / (PIECES - 1);
        T::hash_slice(&units[at..at + PIECE], state);
    }
    T::hash_slice(&units[units.len() - END..], state);
}

/// A text as the key of such a table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sought(pub Text);

impl Hash for Sought {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match &self.0 {
            Text::Latin1(units) => hash_units(units, state),
            Text::Units(units) => hash_units(units, state),
        }
    }
}

impl Text {
    pub fn from_units(units: &[u16]) -> Text {
        if units.iter().fold(0, |all, unit| all | unit) > 0xFF {
            return Text::Units(units.into());
        }
        Text::Latin1(units.iter().map(|unit| *unit as u8).collect())
    }

    pub fn len(&self) -> usize {
        match self {
            Text::Latin1(bytes) => bytes.len(),
            Text::Units(units) => units.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn unit(&self, index: usize) -> Option<u16> {
        match self {
            Text::Latin1(bytes) => bytes.get(index).map(|b| u16::from(*b)),
            Text::Units(units) => units.get(index).copied(),
        }
    }

    pub fn units(&self) -> impl Iterator<Item = u16> + '_ {
        (0..self.len()).map(|i| self.unit(i).expect("it is as long"))
    }

    /// Whether it says this, without a `Text` of it made to compare.
    pub fn is(&self, text: &str) -> bool {
        match self {
            Text::Latin1(bytes) if text.is_ascii() => **bytes == *text.as_bytes(),
            _ => self.units().eq(text.encode_utf16()),
        }
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        match text.is_ascii() {
            true => Text::Latin1(text.as_bytes().into()),
            false => Text::from_units(&text.encode_utf16().collect::<Vec<_>>()),
        }
    }
}

/// For messages and output: a lone surrogate is written as U+FFFD.
impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Text::Latin1(bytes) => {
                let mut runs = bytes.split_inclusive(|byte| !byte.is_ascii());
                runs.try_for_each(|run| {
                    let ascii = run.iter().take_while(|byte| byte.is_ascii()).count();
                    let (ascii, last) = run.split_at(ascii);
                    f.write_str(str::from_utf8(ascii).expect("it is ASCII"))?;
                    last.iter()
                        .try_for_each(|byte| f.write_char(char::from(*byte)))
                })
            }
            Text::Units(units) => char::decode_utf16(units.iter().copied())
                .try_for_each(|c| f.write_char(c.unwrap_or(char::REPLACEMENT_CHARACTER))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{END, PIECE, PIECES, Text, hash_units};
    use std::hash::{DefaultHasher, Hasher};

    #[test]
    fn long_texts_that_differ_in_one_place_are_told_apart() {
        let by = |units: &[u8]| {
            let mut state = DefaultHasher::new();
            hash_units(units, &mut state);
            state.finish()
        };
        for len in [0, 7, 1024, 2048, 3072, 3073, 3100, 100_000] {
            let mut units = vec![b'a'; len];
            let plain = by(&units);
            assert_ne!(plain, by(&vec![b'a'; len + 1]));
            // Of a long text not each place counts, but those near its ends and one in each stretch between do.
            let stretch = len.saturating_sub(2 * END) / (PIECES - 1) + PIECE;
            for from in (0..len).step_by(stretch.max(1)) {
                let to = len.min(from + stretch);
                units[from..to].fill(b'b');
                assert_ne!(plain, by(&units), "{from}..{to} of {len}");
                units[from..to].fill(b'a');
            }
        }
    }

    #[test]
    fn equal_units_have_one_form() {
        let text = Text::from("caf\u{e9}");
        assert!(matches!(&text, Text::Latin1(bytes) if bytes.len() == 4));
        assert_eq!(text, Text::from_units(&[0x63, 0x61, 0x66, 0xe9]));
        let lone = Text::from_units(&[0x61, 0xD800]);
        assert_eq!(
            (lone.len(), lone.unit(1), lone.to_string().as_str()),
            (2, Some(0xD800), "a\u{FFFD}")
        );
        for text in [
            "a\u{1F600}",
            "",
            "ab",
            "\u{c3}\u{a9}",
            "a\u{e9}b\u{ff}\u{fe}c",
        ] {
            assert_eq!(Text::from(text).to_string(), text);
            assert!(Text::from(text).units().eq(text.encode_utf16()));
        }
        let is = |text: &str, other| Text::from(text).is(other);
        assert!(is("form", "form") && is("caf\u{e9}", "caf\u{e9}") && is("\u{1F600}", "\u{1F600}"));
        assert!(!is("form", "for") && !is("caf\u{e9}", "caf\u{c3}\u{a9}") && !is("", "a"));
    }
}
