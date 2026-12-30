//! What is read of a frame, a bit after the other from the highest on.

/// Zeros are read behind the last byte, and `is_over` says so.
#[derive(Clone)]
pub struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    pub fn new(bytes: &'a [u8]) -> Bits<'a> {
        Bits { bytes, at: 0 }
    }

    /// The next bits, 25 at most, which stay.
    #[inline]
    pub fn peek(&self, count: u32) -> u32 {
        debug_assert!(count <= 25, "{count} bits may lie in five bytes");
        let from = self.at / 8;
        let four = match self.bytes.get(from..from + 4) {
            Some(four) => u32::from_be_bytes(four.try_into().expect("four bytes")),
            None => (0..4).fold(0, |all, at| {
                let byte = self.bytes.get(from + at).copied().unwrap_or(0);
                all << 8 | u32::from(byte)
            }),
        };
        let left = four << (self.at % 8);
        left.checked_shr(32 - count).unwrap_or(0)
    }

    #[inline]
    pub fn skip(&mut self, count: u32) {
        self.at += count as usize;
    }

    #[inline]
    pub fn take(&mut self, count: u32) -> u32 {
        let bits = self.peek(count);
        self.skip(count);
        bits
    }

    #[inline]
    pub fn flag(&mut self) -> bool {
        self.take(1) == 1
    }

    /// Goes on with a whole byte.
    pub fn aligns(&mut self) {
        self.at = self.at.next_multiple_of(8);
    }

    /// How many were read.
    pub fn at(&self) -> usize {
        self.at
    }

    pub fn goes_to(&mut self, at: usize) {
        self.at = at;
    }

    pub fn is_over(&self) -> bool {
        self.at > self.bytes.len() * 8
    }
}
