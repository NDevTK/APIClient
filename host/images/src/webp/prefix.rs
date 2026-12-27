//! RFC 9649 §3.7.2 "Details of Decoding": the prefix codes of a lossless image.

use super::bits::Bits;

/// The most bits a code has, and how many of them the table looks at.
const LONGEST: usize = 15;
const TABLE: u32 = 8;

/// §3.7.2.1.2 "Normal Code Length Code": the order of `kCodeLengthCodeOrder`.
const ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

/// A code: of the next bits, as many as `width`, a symbol and how many of them it has, or none of a longer one.
pub struct Code {
    width: u32,
    table: Vec<(u16, u8)>,
    /// How many symbols have each length, and the symbols in the order of their codes.
    counts: [u16; LONGEST + 1],
    symbols: Vec<u16>,
}

/// The lowest `count` bits of `code`, the first last.
fn turned(code: u32, count: u32) -> usize {
    (code.reverse_bits() >> (32 - count)) as usize
}

impl Code {
    /// The canonical code of these lengths. None where it is not whole.
    fn of(lengths: &[u8]) -> Option<Code> {
        let mut counts = [0u16; LONGEST + 1];
        for length in lengths {
            counts[usize::from(*length)] += 1;
        }
        counts[0] = 0;
        let mut first = [0usize; LONGEST + 2];
        for length in 1..=LONGEST {
            first[length + 1] = first[length] + usize::from(counts[length]);
        }
        let used = first[LONGEST + 1];
        let mut symbols = vec![0u16; used];
        let mut next = first;
        for (symbol, length) in lengths
            .iter()
            .enumerate()
            .filter(|(_, length)| **length > 0)
        {
            let at = &mut next[usize::from(*length)];
            symbols[*at] = symbol as u16;
            *at += 1;
        }
        match *symbols {
            [] => return None,
            // One symbol needs no bit, whatever its length says.
            [only] => {
                let table = vec![(only, 0)];
                return Some(Code {
                    width: 0,
                    table,
                    counts,
                    symbols,
                });
            }
            _ => {}
        }
        let mut open = 1i32;
        for count in &counts[1..] {
            open = 2 * open - i32::from(*count);
            if open < 0 {
                return None;
            }
        }
        if open != 0 {
            return None;
        }
        let longest = (1..=LONGEST).rfind(|length| counts[*length] > 0);
        let longest = longest.expect("two symbols have codes") as u32;
        let width = longest.min(TABLE);
        let mut table = vec![(0, 0); 1 << width];
        let (mut code, mut at) = (0u32, 0);
        for length in 1..=width {
            for _ in 0..counts[length as usize] {
                let entry = (symbols[at], length as u8);
                let from = turned(code, length);
                table[from..]
                    .iter_mut()
                    .step_by(1 << length)
                    .for_each(|of| *of = entry);
                (code, at) = (code + 1, at + 1);
            }
            code <<= 1;
        }
        Some(Code {
            width,
            table,
            counts,
            symbols,
        })
    }

    /// The next symbol.
    pub fn read(&self, bits: &mut Bits) -> usize {
        let next = bits.peek();
        let (symbol, length) = self.table[(next & ((1 << self.width) - 1)) as usize];
        if length > 0 || self.width == 0 {
            bits.skip(length.into());
            return symbol.into();
        }
        // The codes of each length follow on those of the one before.
        let (mut code, mut first, mut at) = (0u32, 0u32, 0u32);
        for length in 1..=LONGEST {
            code |= next >> (length - 1) & 1;
            let count = u32::from(self.counts[length]);
            if code - first < count {
                bits.skip(length as u32);
                return self.symbols[(at + code - first) as usize].into();
            }
            (at, first) = (at + count, (first + count) << 1);
            code <<= 1;
        }
        unreachable!("a whole code has a symbol for all bits")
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
            Code::lengths(bits, &mut lengths[..alphabet])?;
        }
        if bits.is_over() {
            return None;
        }
        Code::of(&lengths[..alphabet])
    }

    /// The lengths of the codes, which have a prefix code themselves.
    fn lengths(bits: &mut Bits, to: &mut [u8]) -> Option<()> {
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
            let (length, times) = match code.read(bits) {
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
}
