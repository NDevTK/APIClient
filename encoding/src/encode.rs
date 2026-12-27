//! The encoders, for what a page sends: the fields of a form, and the query of an address.

use crate::index::{self, KATAKANA};
use crate::{Encoding, Family};

/// The encoder of an encoding, which is an "output encoding".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Encoder {
    of: Encoding,
    /// ISO-2022-JP: its state.
    state: State,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Ascii,
    Roman,
    Jis0208,
}

impl State {
    fn escape(self) -> &'static [u8] {
        match self {
            State::Ascii => b"\x1B(B",
            State::Roman => b"\x1B(J",
            State::Jis0208 => b"\x1B$B",
        }
    }
}

/// §6 "encode": a character that the encoding lacks is written as HTML's reference to it.
pub fn encoded(of: Encoding, text: &str) -> Vec<u8> {
    let mut encoder = Encoder::new(of);
    let mut to = Vec::with_capacity(text.len());
    for c in text.chars() {
        if let Err(c) = encoder.encode(c, &mut to) {
            to.extend(format!("&#{};", u32::from(c)).bytes());
        }
    }
    encoder.end(&mut to);
    to
}

impl Encoder {
    /// §6 "get an encoder".
    pub fn new(of: Encoding) -> Encoder {
        assert!(of.output() == of, "nothing is written in {of:?}");
        Encoder {
            of,
            state: State::Ascii,
        }
    }

    /// Writes a character, or gives the one that the error is about.
    pub fn encode(&mut self, c: char, to: &mut Vec<u8>) -> Result<(), char> {
        let code = u32::from(c);
        let family = self.of.family();
        if code < 0x80 && family != Family::Iso2022Jp {
            to.push(code as u8);
            return Ok(());
        }
        // The byte that begins a pair, its other one, and how each goes on where the bytes have a gap.
        let mut pair =
            |pointer: Option<usize>, row: usize, first: usize, second: fn(usize) -> usize| {
                let pointer = pointer.ok_or(c)?;
                let (leading, trailing) = (pointer / row, pointer % row);
                to.extend([(leading + first) as u8, second(trailing) as u8]);
                Ok(())
            };
        match family {
            Family::Utf8 => to.extend(c.encode_utf8(&mut [0; 4]).bytes()),
            Family::Single(index) => {
                let pointer = index::single_pointer(index, code).ok_or(c)?;
                to.push(pointer as u8 + 0x80);
            }
            Family::UserDefined => match code {
                0xF780..=0xF7FF => to.push((code - 0xF780) as u8 + 0x80),
                _ => return Err(c),
            },
            Family::Gb18030(is_gbk) => return self.gb18030(c, is_gbk, to),
            Family::Big5 => {
                let second = |at| at + if at < 0x3F { 0x40 } else { 0x62 };
                return pair(index::big5().pointer(code), 157, 0x81, second);
            }
            Family::EucKr => return pair(index::euc_kr().pointer(code), 190, 0x81, |at| at + 0x41),
            Family::EucJp => match code {
                0xA5 => to.push(0x5C),
                0x203E => to.push(0x7E),
                0xFF61..=0xFF9F => to.extend([0x8E, (code - 0xFF61) as u8 + 0xA1]),
                _ => {
                    return pair(index::jis0208().pointer(minus(code)), 94, 0xA1, |at| {
                        at + 0xA1
                    });
                }
            },
            Family::ShiftJis => match code {
                0x80 => to.push(0x80),
                0xA5 => to.push(0x5C),
                0x203E => to.push(0x7E),
                0xFF61..=0xFF9F => to.push((code - 0xFF61) as u8 + 0xA1),
                _ => {
                    let pointer = index::shift_jis().pointer(minus(code));
                    let first = if pointer.is_some_and(|pointer| pointer / 188 >= 0x1F) {
                        0xC1
                    } else {
                        0x81
                    };
                    let second = |at| at + if at < 0x3F { 0x40 } else { 0x41 };
                    return pair(pointer, 188, first, second);
                }
            },
            Family::Iso2022Jp => return self.iso_2022_jp(c, to),
            Family::Utf16(_) | Family::Replacement => unreachable!("no output encoding"),
        }
        Ok(())
    }

    /// The end of the text.
    pub fn end(&mut self, to: &mut Vec<u8>) {
        if self.state != State::Ascii {
            self.goes_to(State::Ascii, to);
        }
    }

    fn goes_to(&mut self, state: State, to: &mut Vec<u8>) {
        if self.state != state {
            to.extend(state.escape());
            self.state = state;
        }
    }

    /// §10.2.2 gb18030 encoder.
    fn gb18030(&self, c: char, is_gbk: bool, to: &mut Vec<u8>) -> Result<(), char> {
        /// Those of GB18030-2005 that the index has other code points for.
        const OLD: [(u32, [u8; 2]); 18] = [
            (0xE78D, [0xA6, 0xD9]),
            (0xE78E, [0xA6, 0xDA]),
            (0xE78F, [0xA6, 0xDB]),
            (0xE790, [0xA6, 0xDC]),
            (0xE791, [0xA6, 0xDD]),
            (0xE792, [0xA6, 0xDE]),
            (0xE793, [0xA6, 0xDF]),
            (0xE794, [0xA6, 0xEC]),
            (0xE795, [0xA6, 0xED]),
            (0xE796, [0xA6, 0xF3]),
            (0xE81E, [0xFE, 0x59]),
            (0xE826, [0xFE, 0x61]),
            (0xE82B, [0xFE, 0x66]),
            (0xE82C, [0xFE, 0x67]),
            (0xE832, [0xFE, 0x6D]),
            (0xE843, [0xFE, 0x7E]),
            (0xE854, [0xFE, 0x90]),
            (0xE864, [0xFE, 0xA0]),
        ];
        let code = u32::from(c);
        if code == 0xE5E5 {
            return Err(c);
        }
        if is_gbk && code == 0x20AC {
            to.push(0x80);
            return Ok(());
        }
        if let Some((_, bytes)) = OLD.iter().find(|of| of.0 == code) {
            to.extend(bytes);
            return Ok(());
        }
        if let Some(pointer) = index::gb18030().pointer(code) {
            let (leading, trailing) = (pointer / 190, pointer % 190);
            let offset = if trailing < 0x3F { 0x40 } else { 0x41 };
            to.extend([(leading + 0x81) as u8, (trailing + offset) as u8]);
            return Ok(());
        }
        if is_gbk {
            return Err(c);
        }
        let pointer = index::ranges_pointer(code);
        let (rest, four) = (pointer / 10, pointer % 10);
        let (rest, three) = (rest / 126, rest % 126);
        let (one, two) = (rest / 10, rest % 10);
        to.extend([
            one as u8 + 0x81,
            two as u8 + 0x30,
            three as u8 + 0x81,
            four as u8 + 0x30,
        ]);
        Ok(())
    }

    /// §12.2.2 ISO-2022-JP encoder.
    fn iso_2022_jp(&mut self, c: char, to: &mut Vec<u8>) -> Result<(), char> {
        let code = u32::from(c);
        if self.state != State::Jis0208 && matches!(code, 0x0E | 0x0F | 0x1B) {
            return Err('\u{FFFD}');
        }
        if code < 0x80 {
            if self.state != State::Roman || matches!(code, 0x5C | 0x7E) {
                self.goes_to(State::Ascii, to);
            }
            // The state was left, and these are none in the other either.
            if matches!(code, 0x0E | 0x0F | 0x1B) {
                return Err('\u{FFFD}');
            }
            to.push(code as u8);
            return Ok(());
        }
        if matches!(code, 0xA5 | 0x203E) {
            self.goes_to(State::Roman, to);
            to.push(if code == 0xA5 { 0x5C } else { 0x7E });
            return Ok(());
        }
        let code = match minus(code) {
            half @ 0xFF61..=0xFF9F => KATAKANA
                .code((half - 0xFF61) as usize)
                .expect("all are there"),
            code => code,
        };
        let Some(pointer) = index::jis0208().pointer(code) else {
            if self.state == State::Jis0208 {
                self.goes_to(State::Ascii, to);
            }
            // The character that the page wrote, or what a half width one stands for, which is always there.
            return Err(char::from_u32(code).expect("a character of a text"));
        };
        self.goes_to(State::Jis0208, to);
        to.extend([(pointer / 94) as u8 + 0x21, (pointer % 94) as u8 + 0x21]);
        Ok(())
    }
}

/// The three encodings of Japanese write U+2212 as U+FF0D.
fn minus(code: u32) -> u32 {
    if code == 0x2212 { 0xFF0D } else { code }
}
