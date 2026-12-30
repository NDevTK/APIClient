//! Codes of bits whose numbers grow with their lengths, as all are that AAC has: how many there are of each length says what each one is.

use crate::bits::Bits;

pub struct Codes {
    /// How many codes have one bit, two, and so on, up to 20.
    pub counts: &'static [u8],
    /// What each says, by its number.
    pub values: &'static [u16],
}

impl Codes {
    /// The next one. Each code of `aac` is whole, so that any bits are one.
    #[inline]
    pub fn read(&self, bits: &mut Bits<'_>) -> u16 {
        let most = self.counts.len() as u32;
        let next = bits.peek(most);
        let (mut first, mut before) = (0u32, 0u32);
        for (length, count) in (1u32..).zip(self.counts) {
            let own = (next >> (most - length)) - first;
            if own < u32::from(*count) {
                bits.skip(length);
                return self.values[(before + own) as usize];
            }
            before += u32::from(*count);
            first = (first + u32::from(*count)) << 1;
        }
        unreachable!("the code is whole");
    }
}
