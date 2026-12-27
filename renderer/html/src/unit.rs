//! The two forms of a text's units, and the search for the next unit that means something.

use renderer_heap::{Mem, Value};
use renderer_js::text;

pub const TAB: u16 = 9;
pub const LF: u16 = 10;
pub const FF: u16 = 12;
pub const CR: u16 = 13;
pub const REPLACEMENT: u16 = 0xFFFD;

/// A byte of Latin-1 or a 16-bit unit.
pub trait Unit: Copy + PartialEq + 'static {
    const WIDE: bool;
    /// The unit `c`, which is ASCII.
    fn ascii(c: u8) -> Self;
    fn unit(self) -> u16;
    /// A new text of these units.
    fn text(mem: &mut Mem, units: &[Self]) -> Value;
}

impl Unit for u8 {
    const WIDE: bool = false;
    fn ascii(c: u8) -> u8 {
        c
    }
    #[inline(always)]
    fn unit(self) -> u16 {
        u16::from(self)
    }
    fn text(mem: &mut Mem, units: &[u8]) -> Value {
        if units.len() <= text::PIECE {
            return text::row(mem, units);
        }
        let units: Vec<u16> = units.iter().map(|b| u16::from(*b)).collect();
        text::of_units(mem, &units)
    }
}

impl Unit for u16 {
    const WIDE: bool = true;
    fn ascii(c: u8) -> u16 {
        u16::from(c)
    }
    #[inline(always)]
    fn unit(self) -> u16 {
        self
    }
    fn text(mem: &mut Mem, units: &[u16]) -> Value {
        text::of_units(mem, units)
    }
}

/// Units looked at in one step at most.
const PIECE: usize = 4096;

/// The index of the first unit from `from` on that is one of `stops`, or where the search rests: at the end or after a
/// piece.
#[inline]
pub fn find<U: Unit, const N: usize>(units: &[U], from: usize, stops: [u8; N]) -> usize {
    let stops = stops.map(U::ascii);
    let end = units.len().min(from + PIECE);
    let is_stop = |unit: &U| stops.iter().fold(false, |any, stop| any | (unit == stop));
    let mut at = from;
    for row in units[from..end].as_chunks::<16>().0 {
        if row.iter().fold(false, |any, unit| any | is_stop(unit)) {
            break;
        }
        at += 16;
    }
    while at < end && !is_stop(&units[at]) {
        at += 1;
    }
    at
}

/// The index of the first unit from `from` on that ends a tag's or an attribute's name.
#[inline]
pub fn find_name_end<U: Unit>(units: &[U], from: usize) -> usize {
    let end = units.len().min(from + PIECE);
    let mut at = from;
    while at < end && !matches!(units[at].unit(), 0 | TAB..=CR | 0x20 | 0x2F | 0x3D | 0x3E) {
        at += 1;
    }
    at
}

/// Infra §4.6 ASCII whitespace, a carriage return apart.
#[inline(always)]
pub fn is_space(unit: u16) -> bool {
    matches!(unit, TAB | LF | FF | 0x20)
}

pub fn is_alpha(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|c| c.is_ascii_alphabetic())
}

pub fn is_alphanumeric(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn a_stop_is_found_wherever_it_lies() {
        for length in 0..70 {
            for at in 0..=length {
                let mut bytes = vec![b'a'; length + 3];
                bytes[at] = b'<';
                bytes[length + 1] = b'&';
                let wide: Vec<u16> = bytes.iter().map(|b| u16::from(*b)).collect();
                for from in 0..=at {
                    assert_eq!(find(&bytes, from, *b"<&"), at);
                    assert_eq!(find(&wide, from, *b"<&"), at);
                }
            }
        }
    }
}
