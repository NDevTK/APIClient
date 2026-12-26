//! The bits of a lossless image: RFC 9649 §3 "WebP Lossless Bitstream", each byte's lowest first.

use std::ops::Range;
use std::sync::Arc;

pub struct Bits {
    bytes: Arc<[u8]>,
    of: Range<usize>,
    /// How many were read.
    at: usize,
}

impl Bits {
    pub fn new(bytes: Arc<[u8]>, of: Range<usize>) -> Bits {
        Bits { bytes, of, at: 0 }
    }

    /// The next bits, at least 32 of them, zeros behind the last.
    pub fn peek(&self) -> u32 {
        let from = self.of.start + self.at / 8;
        let rest = &self.bytes[from.min(self.of.end)..self.of.end];
        let word = match rest.first_chunk::<8>() {
            Some(word) => u64::from_le_bytes(*word),
            None => {
                let bytes = rest.iter().rev();
                bytes.fold(0, |word, byte| word << 8 | u64::from(*byte))
            }
        };
        (word >> (self.at % 8)) as u32
    }

    pub fn skip(&mut self, count: u32) {
        self.at += count as usize;
    }

    pub fn read(&mut self, count: u32) -> u32 {
        debug_assert!(count <= 24, "no number has {count} bits");
        let value = self.peek() & ((1 << count) - 1);
        self.skip(count);
        value
    }

    /// Whether more was read than there is. libwebp has eight bytes at once, zeros where there are fewer.
    pub fn is_over(&self) -> bool {
        self.at > 8 * self.of.len().max(8)
    }
}
