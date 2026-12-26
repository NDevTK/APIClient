//! RFC 6386 §7 "Boolean Entropy Decoder".

use std::ops::Range;
use std::sync::Arc;

pub struct Bools {
    bytes: Arc<[u8]>,
    of: Range<usize>,
    /// The bytes that were taken and not decided about, how many bits of them lie behind the first eight, and the range less one.
    value: u64,
    bits: i32,
    range: u32,
    /// Whether a byte was asked for behind the last.
    pub is_over: bool,
}

impl Bools {
    pub fn new(bytes: Arc<[u8]>, of: Range<usize>) -> Bools {
        Bools {
            bytes,
            of,
            value: 0,
            bits: -8,
            range: 254,
            is_over: false,
        }
    }

    /// Takes bytes, as many as there is room for.
    fn fill(&mut self) {
        while self.bits < 48 {
            let Some(at) = self.of.next() else {
                break;
            };
            self.value = self.value << 8 | u64::from(self.bytes[at]);
            self.bits += 8;
        }
        if self.bits < 0 {
            // Zeros follow, the first of which libwebp still takes as good.
            self.value <<= 8;
            self.bits += 8;
            self.is_over = true;
        }
    }

    /// The next one, which is false by this chance in 256.
    pub fn read(&mut self, chance: u8) -> bool {
        if self.bits < 0 {
            self.fill();
        }
        let split = (self.range * u32::from(chance)) >> 8;
        let is = (self.value >> self.bits) as u32 > split;
        let range = if is {
            self.value -= u64::from(split + 1) << self.bits;
            self.range - split
        } else {
            split + 1
        };
        // The highest bit of eight stands at its place again.
        let shift = range.leading_zeros() - 24;
        self.bits -= shift as i32;
        self.range = (range << shift) - 1;
        is
    }

    pub fn number(&mut self, bits: u32) -> i32 {
        (0..bits).fold(0, |all, _| all << 1 | i32::from(self.read(128)))
    }

    /// With its sign behind it.
    fn signed(&mut self, bits: u32) -> i32 {
        let number = self.number(bits);
        if self.read(128) { -number } else { number }
    }

    /// One that a flag before it says to be there.
    pub fn maybe(&mut self, bits: u32) -> Option<i32> {
        self.read(128).then(|| self.signed(bits))
    }
}
