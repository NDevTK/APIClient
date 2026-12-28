//! Canonical prefix codes whose bits stand lowest first, as those of WebP (RFC 9649 §3.7.2) and of JPEG XL (ISO/IEC 18181-1 "Prefix codes") do.

/// The most bits a code has, and how many of them the table looks at.
const LONGEST: usize = 15;
const TABLE: u32 = 8;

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
    pub fn of(lengths: &[u8]) -> Option<Code> {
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

    /// The symbol that the next bits begin with, the first of them the lowest, and how many bits it has.
    #[inline]
    pub fn find(&self, next: u32) -> (usize, u32) {
        let (symbol, length) = self.table[(next & ((1 << self.width) - 1)) as usize];
        if length > 0 || self.width == 0 {
            return (symbol.into(), length.into());
        }
        // The codes of each length follow on those of the one before.
        let (mut code, mut first, mut at) = (0u32, 0u32, 0u32);
        for length in 1..=LONGEST {
            code |= next >> (length - 1) & 1;
            let count = u32::from(self.counts[length]);
            if code - first < count {
                let symbol = self.symbols[(at + code - first) as usize];
                return (symbol.into(), length as u32);
            }
            (at, first) = (at + count, (first + count) << 1);
            code <<= 1;
        }
        unreachable!("a whole code has a symbol for all bits")
    }
}
