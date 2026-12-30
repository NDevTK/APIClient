//! What is read of a packet, a bit after the other from the lowest on, as Vorbis packs them (Vorbis I §2 Bitpacking Convention).

/// Nothing is read behind the last bit, and none after a read that asked for that.
#[derive(Clone)]
pub struct Low<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Low<'a> {
    pub fn new(bytes: &'a [u8]) -> Low<'a> {
        Low { bytes, at: 0 }
    }

    /// The next 32 bits, which stay. Those behind the last one are zeros.
    #[inline]
    pub fn peek(&self) -> u32 {
        let from = self.at / 8;
        let eight = match self.bytes.get(from..from + 8) {
            Some(eight) => u64::from_le_bytes(eight.try_into().expect("eight bytes")),
            None => (0..8).fold(0, |all, at| {
                let byte = self.bytes.get(from + at).copied().unwrap_or(0);
                all | u64::from(byte) << (8 * at)
            }),
        };
        (eight >> (self.at % 8)) as u32
    }

    /// Whether so many were there to be passed over.
    #[inline]
    pub fn skip(&mut self, count: u32) -> Option<()> {
        self.at += count as usize;
        (self.at <= self.bytes.len() * 8).then_some(())
    }

    /// The next bits, 32 at most.
    #[inline]
    pub fn take(&mut self, count: u32) -> Option<u32> {
        let bits = self.peek() & low(count);
        self.skip(count)?;
        Some(bits)
    }

    #[inline]
    pub fn flag(&mut self) -> Option<bool> {
        self.take(1).map(|bit| bit == 1)
    }
}

fn low(count: u32) -> u32 {
    1u32.checked_shl(count).map_or(u32::MAX, |over| over - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vorbis I §2.1.7 decoding example.
    #[test]
    fn what_was_packed_from_the_lowest_on_is_there() {
        let mut bits = Low::new(&[0b1111_1100, 0b0100_1000, 0b1100_1110, 0b0000_0110]);
        let all = [4, 3, 7, 13].map(|count| bits.take(count));
        assert_eq!(all, [Some(12), Some(7), Some(17), Some(6969)]);
        assert_eq!(
            (bits.take(5), bits.take(1), bits.take(0)),
            (Some(0), None, None)
        );
    }
}
