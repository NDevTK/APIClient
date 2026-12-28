//! Immutable text as ECMAScript §6.1.4 The String Type has it: a sequence of 16-bit units, any of them.

use std::sync::Arc;

/// A text in one of two forms. One whose units all fit a byte is always `Latin1`, so equal texts have one form. A clone shares its units.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Text {
    Latin1(Arc<[u8]>),
    Units(Arc<[u16]>),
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
        (0..self.len()).filter_map(|i| self.unit(i))
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        Text::from_units(&text.encode_utf16().collect::<Vec<_>>())
    }
}

/// For messages and output: a lone surrogate is written as U+FFFD.
impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        match self {
            Text::Latin1(bytes) if other.is_ascii() => **bytes == *other.as_bytes(),
            _ => self.units().eq(other.encode_utf16()),
        }
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        char::decode_utf16(self.units())
            .try_for_each(|c| write!(f, "{}", c.unwrap_or(char::REPLACEMENT_CHARACTER)))
    }
}

#[cfg(test)]
mod tests {
    use super::Text;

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
        assert_eq!(Text::from("a\u{1F600}").to_string(), "a\u{1F600}");
    }
}
