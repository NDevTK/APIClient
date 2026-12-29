//! Hashes: one for what the store finds by content, eight bytes at a time since the texts of pages are long, and one for
//! tables whose keys are numbers.

use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, Hasher, RandomState};

/// Begins each hash with a number of its own, so that a page cannot know which texts collide.
#[derive(Clone, Copy)]
pub struct Seeded(u64);

impl Seeded {
    /// For what is to be the same in every instance.
    pub const ALIKE: Seeded = Seeded(0x243F_6A88_85A3_08D3);
}

impl Default for Seeded {
    fn default() -> Seeded {
        Seeded(RandomState::new().hash_one(0))
    }
}

impl BuildHasher for Seeded {
    type Hasher = Mix;
    fn build_hasher(&self) -> Mix {
        Mix(self.0)
    }
}

pub struct Mix(u64);

impl Mix {
    #[inline(always)]
    fn mix(&mut self, word: u64) {
        let wide = u128::from(self.0 ^ word) * 0x9E37_79B9_7F4A_7C15;
        self.0 = (wide >> 64) as u64 ^ wide as u64;
    }
}

impl Hasher for Mix {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.mix(u64::from_le_bytes(*word));
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.mix(u64::from_le_bytes(last) ^ (bytes.len() as u64) << 56);
    }

    fn write_u64(&mut self, word: u64) {
        self.mix(word);
    }

    fn write_usize(&mut self, word: usize) {
        self.mix(word as u64);
    }

    fn write_isize(&mut self, word: isize) {
        self.mix(word as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// For keys that are numbers: a table's order is never read.
#[derive(Default)]
pub struct NumberHasher(u64);

impl Hasher for NumberHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u32(u32::from(*byte));
        }
    }

    #[inline]
    fn write_u32(&mut self, number: u32) {
        self.write_u64(u64::from(number));
    }

    #[inline]
    fn write_u64(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(5) ^ number).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

pub type Numbered<K, V> = HashMap<K, V, BuildHasherDefault<NumberHasher>>;

#[cfg(test)]
mod tests {
    use super::Seeded;
    use std::collections::HashSet;
    use std::hash::BuildHasher;

    #[test]
    fn texts_that_are_nearly_equal_have_other_hashes() {
        let seeded = Seeded::default();
        let mut seen = HashSet::new();
        for length in 0..40 {
            for at in 0..length {
                for c in [1, 2, 128] {
                    let mut bytes = vec![0u8; length];
                    bytes[at] = c;
                    assert!(seen.insert(seeded.hash_one(&bytes[..])));
                }
            }
            assert!(seen.insert(seeded.hash_one(&vec![0u8; length][..])));
        }
        // The bits a table looks at first are spread too.
        let low: HashSet<u64> = seen.iter().map(|hash| hash % 4096).collect();
        assert!(low.len() > 1500, "{} of {}", low.len(), seen.len());
    }
}
