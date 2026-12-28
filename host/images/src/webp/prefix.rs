//! RFC 9649 §3.7.2 "Details of Decoding": the prefix codes of a lossless image.

use super::bits::Bits;
use crate::prefix::Code;

/// §3.7.2.1.2 "Normal Code Length Code": the order of `kCodeLengthCodeOrder`.
const ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

/// The next symbol.
pub fn read(code: &Code, bits: &mut Bits) -> usize {
    let (symbol, length) = code.find(bits.peek());
    bits.skip(length);
    symbol
}

/// §3.7.2.1 "Decoding and Building the Prefix Codes", of an alphabet of so many symbols. None where the file is damaged.
pub fn next(bits: &mut Bits, alphabet: usize) -> Option<Code> {
    let mut lengths = vec![0u8; alphabet.max(256)];
    if bits.read(1) == 1 {
        let count = bits.read(1) + 1;
        let width = if bits.read(1) == 0 { 1 } else { 8 };
        lengths[bits.read(width) as usize] = 1;
        if count == 2 {
            lengths[bits.read(8) as usize] = 1;
        }
    } else {
        read_lengths(bits, &mut lengths[..alphabet])?;
    }
    if bits.is_over() {
        return None;
    }
    Code::of(&lengths[..alphabet])
}

/// The lengths of the codes, which have a prefix code themselves.
fn read_lengths(bits: &mut Bits, to: &mut [u8]) -> Option<()> {
    let mut own = [0u8; ORDER.len()];
    let count = bits.read(4) as usize + 4;
    for at in &ORDER[..count] {
        own[*at] = bits.read(3) as u8;
    }
    let code = Code::of(&own)?;
    let mut left = to.len();
    if bits.read(1) == 1 {
        let width = 2 + 2 * bits.read(3);
        left = 2 + bits.read(width) as usize;
        if left > to.len() {
            return None;
        }
    }
    let (mut at, mut last) = (0, 8);
    while at < to.len() && left > 0 {
        left -= 1;
        let (length, times) = match read(&code, bits) {
            length @ 0..16 => {
                to[at] = length as u8;
                last = if length > 0 { length as u8 } else { last };
                at += 1;
                continue;
            }
            16 => (last, 3 + bits.read(2)),
            17 => (0, 3 + bits.read(3)),
            _ => (0, 11 + bits.read(7)),
        };
        to.get_mut(at..at + times as usize)?.fill(length);
        at += times as usize;
    }
    Some(())
}
