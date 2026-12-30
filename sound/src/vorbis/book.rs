//! Vorbis I §3 Probability Model and Codebooks.

use crate::Wrong;
use crate::low::Low;

/// How many bits of a codeword are looked up at once.
const FAST: u32 = 10;

/// How many entries all books of a stream may have together, which are read from a few bits where they are in order: a hundred times what an encoder writes.
pub const MOST: usize = 1 << 20;

pub struct Book {
    pub dimensions: usize,
    /// How many entries it says that it has.
    pub entries: usize,
    /// By the next bits an entry and the length of its codeword, or one of 0 where that is longer.
    fast: Vec<(u32, u8)>,
    /// All codewords in their order, each from its highest bit on, with its entry and its length.
    words: Vec<(u32, u32, u8)>,
    values: Option<Values>,
}

/// §3.2.1 VQ lookup table vector representation.
struct Values {
    minimum: f32,
    delta: f32,
    is_sequence: bool,
    /// Whether an entry is made of them as a number of so many digits, or has its own.
    is_lattice: bool,
    all: Vec<u16>,
}

/// §9.2.2 float32_unpack
fn float(of: u32) -> f32 {
    let mantissa = f64::from(of & 0x1F_FFFF);
    let exponent = (of >> 21 & 0x3FF) as i32 - 788;
    let size = mantissa * f64::from_bits(((1023 + exponent) as u64) << 52);
    if of >> 31 == 1 {
        -size as f32
    } else {
        size as f32
    }
}

/// §9.2.1 ilog
pub fn ilog(of: usize) -> u32 {
    usize::BITS - of.leading_zeros()
}

/// §9.2.3 lookup1_values
fn lattice(entries: usize, dimensions: usize) -> usize {
    let is_in = |of: usize| {
        let power = (0..dimensions).try_fold(1usize, |all, _| {
            all.checked_mul(of).filter(|all| *all <= entries)
        });
        power.is_some()
    };
    // More than one to the power of twenty and more is beyond what there can be.
    (1..=entries)
        .take_while(|of| is_in(*of))
        .last()
        .unwrap_or(0)
}

impl Book {
    /// §3.2.1 codebook decode, which has no more than `room` entries.
    pub fn read(bits: &mut Low<'_>, room: &mut usize) -> Result<Book, Wrong> {
        let own = Book::lengths(bits, room).ok_or(Wrong::Broken)?;
        let (dimensions, lengths) = own;
        let entries = lengths.len();
        let values = match bits.take(4).ok_or(Wrong::Broken)? {
            0 => None,
            kind @ (1 | 2) => {
                let all = Values::read(bits, kind == 1, entries, dimensions);
                Some(all.ok_or(Wrong::Broken)?)
            }
            _ => return Err(Wrong::Broken),
        };
        let words = words(&lengths).ok_or(Wrong::Broken)?;
        let mut fast = vec![(0, 0); 1 << FAST];
        for (word, entry, length) in &words {
            let length = u32::from(*length);
            if length <= FAST {
                let first = word.reverse_bits() as usize;
                let all = fast[first..].iter_mut().step_by(1 << length);
                all.for_each(|of| *of = (*entry, length as u8));
            }
        }
        if let [(_, entry, 1)] = words[..] {
            // "'Reading' a value from single-entry codebook always returns the single used codeword value and sinks one bit."
            fast.fill((entry, 1));
        }
        Ok(Book {
            dimensions,
            entries,
            fast,
            words,
            values,
        })
    }

    /// Its dimensions, and how long the codeword of each entry is, or 0 of one that is not used.
    fn lengths(bits: &mut Low<'_>, room: &mut usize) -> Option<(usize, Vec<u8>)> {
        if bits.take(24)? != 0x56_4342 {
            return None;
        }
        let dimensions = bits.take(16)? as usize;
        let entries = bits.take(24)? as usize;
        *room = room.checked_sub(entries)?;
        if dimensions == 0 {
            return None;
        }
        let mut lengths = Vec::with_capacity(entries);
        if bits.flag()? {
            let mut length = bits.take(5)? as u8 + 1;
            while lengths.len() < entries {
                let left = entries - lengths.len();
                let number = bits.take(ilog(left))? as usize;
                if number > left || length > 32 {
                    return None;
                }
                lengths.resize(lengths.len() + number, length);
                length += 1;
            }
        } else {
            let is_sparse = bits.flag()?;
            for _ in 0..entries {
                let is_used = !is_sparse || bits.flag()?;
                lengths.push(if is_used { bits.take(5)? as u8 + 1 } else { 0 });
            }
        }
        Some((dimensions, lengths))
    }

    /// The next entry, or none where the packet ends before it does.
    #[inline]
    pub fn entry(&self, bits: &mut Low<'_>) -> Option<usize> {
        let next = bits.peek();
        let (entry, length) = self.fast[(next & ((1 << FAST) - 1)) as usize];
        if length > 0 {
            bits.skip(length.into())?;
            return Some(entry as usize);
        }
        let next = next.reverse_bits();
        let behind = self.words.partition_point(|(word, ..)| *word <= next);
        // One without any entry has no word.
        let (_, entry, length) = self.words.get(behind.checked_sub(1)?)?;
        bits.skip((*length).into())?;
        Some(*entry as usize)
    }

    pub fn has_values(&self) -> bool {
        self.values.is_some()
    }

    /// The vector of the next entry, each value with its place in that. The book has some.
    #[inline]
    pub fn vector(&self, bits: &mut Low<'_>, mut to: impl FnMut(usize, f32)) -> Option<()> {
        let entry = self.entry(bits)?;
        let values = self.values.as_ref().expect("its header was looked at");
        let (count, mut rest) = (values.all.len(), entry);
        let mut last = 0.0;
        for at in 0..self.dimensions {
            let of = match values.is_lattice {
                true => {
                    let of = rest % count;
                    rest /= count;
                    of
                }
                false => entry * self.dimensions + at,
            };
            let value = f32::from(values.all[of]) * values.delta + values.minimum + last;
            if values.is_sequence {
                last = value;
            }
            to(at, value);
        }
        Some(())
    }
}

impl Values {
    fn read(bits: &mut Low<'_>, is_lattice: bool, entries: usize, by: usize) -> Option<Values> {
        let [minimum, delta] = [float(bits.take(32)?), float(bits.take(32)?)];
        let wide = bits.take(4)? + 1;
        let is_sequence = bits.flag()?;
        let count = match is_lattice {
            true => lattice(entries, by),
            false => entries.checked_mul(by)?,
        };
        let all = (0..count).map(|_| bits.take(wide).map(|of| of as u16));
        let all: Vec<u16> = all.collect::<Option<_>>()?;
        Some(Values {
            minimum,
            delta,
            is_sequence,
            is_lattice,
            all,
        })
    }
}

/// §3.2.1 Huffman decision tree representation: each entry in its order has the lowest codeword of its length that is free. None where one has none, or where
/// some are free behind the last.
fn words(lengths: &[u8]) -> Option<Vec<(u32, u32, u8)>> {
    // The lowest one that is free of each length, from its highest bit on. Those of a length are free in a row at its end alone, so that is all there is to know.
    let mut free: [Option<u32>; 33] = [None; 33];
    let mut all = Vec::new();
    for (entry, length) in (0u32..).zip(lengths) {
        let own = usize::from(*length);
        if own == 0 {
            continue;
        }
        let word = if all.is_empty() {
            free[1..=own]
                .iter_mut()
                .zip(0..)
                .for_each(|(of, at)| *of = Some(1 << (31 - at)));
            0
        } else {
            // The longest that is no longer than it, which is the lowest.
            let from = (1..=own).rev().find(|at| free[*at].is_some())?;
            let word = free[from].take()?;
            let longer = free[from + 1..=own].iter_mut().zip(from + 1..);
            longer.for_each(|(of, long)| *of = Some(word | 1 << (32 - long)));
            word
        };
        all.push((word, entry, *length));
    }
    let is_one = matches!(all[..], [] | [(_, _, 1)]);
    if !is_one && free.iter().any(Option::is_some) {
        return None;
    }
    all.sort_unstable();
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_those_of_the_standard() {
        let own = words(&[2, 4, 4, 4, 4, 2, 3, 3]).expect("a tree");
        let own: Vec<u32> = own
            .iter()
            .map(|(word, _, long)| word >> (32 - long))
            .collect();
        assert_eq!(
            own,
            [0b00, 0b0100, 0b0101, 0b0110, 0b0111, 0b10, 0b110, 0b111]
        );
        assert!(words(&[2, 4, 4, 4, 4, 2, 3]).is_none(), "one is free");
        assert!(words(&[1, 1, 1]).is_none(), "one is too many");
        assert!(words(&[0, 1, 0]).is_some_and(|all| all.len() == 1));
    }

    #[test]
    fn numbers_are_those_of_the_standard() {
        assert_eq!([0, 1, 2, 3, 4, 7].map(ilog), [0, 1, 2, 2, 3, 3]);
        assert_eq!((lattice(81, 4), lattice(80, 4), lattice(5, 1)), (3, 2, 5));
        assert_eq!(float(0x6080_0000 | 1 << 20), 16.0);
        assert_eq!(float(0xE080_0000 | 1 << 20), -16.0);
    }
}
