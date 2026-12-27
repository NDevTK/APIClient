//! Encoding §8.1.1 UTF-8 decoder: from the bytes of a reply to the texts a parser reads.

use renderer_base::Text;

/// Bytes that become one text. A text is Latin-1 where its units allow, so a page with a few other characters pays two
/// bytes a unit only around them.
const PIECE: usize = 16 * 1024;

/// A decoder and the bytes of a character whose rest has not come yet.
#[derive(Clone, Copy, Default)]
pub struct Decoder {
    kept: [u8; 3],
    count: usize,
    /// Whether nothing came yet, and a byte order mark that comes first is no part of the text.
    seeks_mark: bool,
}

impl Decoder {
    /// The one of Encoding §6 "UTF-8 decode". `default` keeps a mark, as "UTF-8 decode without BOM" does.
    ///
    /// Residual: a mark of UTF-16 names no other encoding. The decoders of the other encodings come behind one "decode" that looks at the
    /// mark first; until then a document in UTF-16 is one of characters that are none.
    pub fn past_mark() -> Decoder {
        Decoder {
            seeks_mark: true,
            ..Decoder::default()
        }
    }

    /// The texts of `bytes`, which follow those given before. With `last`, what is left of a character is an error.
    pub fn decode(&mut self, bytes: &[u8], last: bool) -> Vec<Text> {
        let joined;
        let bytes = if self.count == 0 {
            bytes
        } else {
            joined = [&self.kept[..self.count], bytes].concat();
            &joined
        };
        self.count = 0;
        let mut texts = Vec::with_capacity(bytes.len() / PIECE + 1);
        let mut at = 0;
        if self.seeks_mark {
            const MARK: &[u8] = b"\xEF\xBB\xBF";
            if bytes.len() < MARK.len() && MARK.starts_with(bytes) && !last {
                self.kept[..bytes.len()].copy_from_slice(bytes);
                self.count = bytes.len();
                return texts;
            }
            self.seeks_mark = false;
            at = if bytes.starts_with(MARK) {
                MARK.len()
            } else {
                0
            };
        }
        while at < bytes.len() {
            let mut end = bytes.len().min(at + PIECE);
            // A piece ends before a character, so that only the last can end inside one.
            while end < bytes.len() && end > at + 1 && bytes[end] & 0xC0 == 0x80 {
                end -= 1;
            }
            let is_end = end == bytes.len();
            let text = self.piece(&bytes[at..end], is_end && !last);
            if !text.is_empty() {
                texts.push(text);
            }
            at = end;
        }
        texts
    }

    /// The text of `bytes`. With `keeps`, a character that only began at their end waits for the rest of it.
    fn piece(&mut self, bytes: &[u8], keeps: bool) -> Text {
        if bytes.is_ascii() {
            return Text::Latin1(bytes.into());
        }
        // Latin-1 as long as that suffices, and then units.
        let mut latin1: Vec<u8> = Vec::with_capacity(bytes.len());
        let mut at = 0;
        loop {
            at += ascii(&bytes[at..], |row| latin1.extend_from_slice(row));
            match bytes.get(at..) {
                Some(&[lead @ 0xC2..=0xC3, next @ 0x80..=0xBF, ..]) => {
                    latin1.push(lead << 6 | next & 0x3F);
                    at += 2;
                }
                None | Some([]) => return Text::Latin1(latin1.into()),
                _ => break,
            }
        }
        let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
        units.extend(latin1.iter().map(|byte| u16::from(*byte)));
        while at < bytes.len() {
            match character(&bytes[at..]) {
                Ok((c, length)) => {
                    units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
                    at += length;
                }
                Err(length) if keeps && at + length == bytes.len() && is_begun(&bytes[at..]) => {
                    self.kept[..length].copy_from_slice(&bytes[at..]);
                    self.count = length;
                    break;
                }
                Err(length) => {
                    units.push(0xFFFD);
                    at += length;
                }
            }
            at += ascii(&bytes[at..], |row| {
                units.extend(row.iter().map(|byte| u16::from(*byte)));
            });
        }
        Text::from_units(&units)
    }
}

/// Gives the ASCII that `bytes` begin with to `take`, in rows. Returns how long it is.
#[inline]
fn ascii(bytes: &[u8], mut take: impl FnMut(&[u8])) -> usize {
    let mut at = 0;
    while let Some(row) = bytes.get(at..at + 16).filter(|row| row.is_ascii()) {
        take(row);
        at += 16;
    }
    let rest = bytes[at..].iter().take(16).take_while(|b| b.is_ascii());
    let count = rest.count();
    take(&bytes[at..at + count]);
    at + count
}

/// The bytes that may follow the lead byte `lead`, for the second byte, and how many follow it: Encoding §8.1.1, the
/// decoder's lower and upper boundary.
fn sequence(lead: u8) -> Option<(std::ops::RangeInclusive<u8>, usize)> {
    Some(match lead {
        0xC2..=0xDF => (0x80..=0xBF, 1),
        0xE0 => (0xA0..=0xBF, 2),
        0xED => (0x80..=0x9F, 2),
        0xE1..=0xEF => (0x80..=0xBF, 2),
        0xF0 => (0x90..=0xBF, 3),
        0xF4 => (0x80..=0x8F, 3),
        0xF1..=0xF3 => (0x80..=0xBF, 3),
        _ => return None,
    })
}

/// The character that `bytes` begin with and its length, or the length of what is none.
fn character(bytes: &[u8]) -> Result<(char, usize), usize> {
    let lead = bytes[0];
    if lead < 0x80 {
        return Ok((char::from(lead), 1));
    }
    let (second, count) = sequence(lead).ok_or(1usize)?;
    let mut code = u32::from(lead) & (0x3F >> count);
    for i in 1..=count {
        let range = if i == 1 { second.clone() } else { 0x80..=0xBF };
        match bytes.get(i) {
            Some(byte) if range.contains(byte) => code = code << 6 | u32::from(byte & 0x3F),
            _ => return Err(i),
        }
    }
    let c = char::from_u32(code).expect("the ranges leave out what is no character");
    Ok((c, count + 1))
}

/// Whether `bytes`, which are no character, only lack their end.
fn is_begun(bytes: &[u8]) -> bool {
    sequence(bytes[0]).is_some_and(|(_, count)| bytes.len() <= count)
}

#[cfg(test)]
mod tests {
    use super::Decoder;

    fn whole(bytes: &[u8], cut: usize) -> String {
        whole_by(Decoder::default(), bytes, cut)
    }

    fn whole_by(mut decoder: Decoder, bytes: &[u8], cut: usize) -> String {
        let mut texts = decoder.decode(&bytes[..cut], false);
        texts.extend(decoder.decode(&bytes[cut..], true));
        let units: Vec<u16> = texts.iter().flat_map(|t| t.units()).collect();
        String::from_utf16(&units).unwrap()
    }

    #[test]
    fn a_character_may_come_in_two_replies() {
        let text = "a\u{e9}\u{2019}\u{1F600}z";
        for cut in 0..=text.len() {
            assert_eq!(whole(text.as_bytes(), cut), text);
        }
    }

    #[test]
    fn a_mark_before_the_text_is_no_part_of_it() {
        for cut in 0..=5 {
            assert_eq!(whole_by(Decoder::past_mark(), b"\xEF\xBB\xBF<p", cut), "<p");
        }
        for cut in 0..=6 {
            assert_eq!(
                whole_by(Decoder::past_mark(), b"\xEF\xBB\xBF\xEF\xBB\xBF", cut),
                "\u{FEFF}"
            );
        }
        assert_eq!(whole(b"\xEF\xBB\xBFa", 2), "\u{FEFF}a");
        assert_eq!(
            whole_by(Decoder::past_mark(), b"a\xEF\xBB\xBF", 2),
            "a\u{FEFF}"
        );
        assert_eq!(whole_by(Decoder::past_mark(), b"\xEF\xBB", 1), "\u{FFFD}");
        assert_eq!(whole_by(Decoder::past_mark(), b"\xEF\xBB<", 1), "\u{FFFD}<");
    }

    #[test]
    fn an_error_is_one_replacement_for_each_longest_start_of_a_character() {
        for cut in 0..=6 {
            assert_eq!(whole(b"a\xF0\x9F\x98b\xFF", cut), "a\u{FFFD}b\u{FFFD}");
        }
        assert_eq!(whole(b"\xE2\x82", 1), "\u{FFFD}");
        assert_eq!(whole(b"\xED\xA0\x80", 3), "\u{FFFD}\u{FFFD}\u{FFFD}");
    }

    #[test]
    fn long_texts_come_in_pieces_that_end_between_characters() {
        let text = "x".repeat(16 * 1024 - 1) + "\u{2019}" + &"\u{e9}".repeat(20_000);
        let texts = Decoder::default().decode(text.as_bytes(), true);
        assert!(texts.len() > 2);
        let units: Vec<u16> = texts.iter().flat_map(|t| t.units()).collect();
        assert_eq!(String::from_utf16(&units).unwrap(), text);
    }
}
