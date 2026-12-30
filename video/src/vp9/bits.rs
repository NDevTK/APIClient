//! §9.1 bits of the uncompressed header, and §9.2 the Boolean decoder that all others are read by.

use crate::Wrong;

/// The bits of some bytes, from the highest of each.
pub struct Bits<'a> {
    of: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    pub fn new(of: &'a [u8]) -> Bits<'a> {
        Bits { of, at: 0 }
    }

    /// f(n).
    pub fn number(&mut self, count: usize) -> Result<u32, Wrong> {
        let mut all = 0;
        for _ in 0..count {
            let byte = self.of.get(self.at / 8).ok_or(Wrong::Broken)?;
            all = all << 1 | u32::from(byte >> (7 - self.at % 8) & 1);
            self.at += 1;
        }
        Ok(all)
    }

    pub fn is(&mut self) -> Result<bool, Wrong> {
        Ok(self.number(1)? != 0)
    }

    /// s(n): a number, and its sign behind it.
    pub fn signed(&mut self, count: usize) -> Result<i32, Wrong> {
        let size = self.number(count)? as i32;
        Ok(if self.is()? { -size } else { size })
    }

    /// The bytes behind the one that was read last.
    pub fn rest(&self) -> &'a [u8] {
        &self.of[self.at.div_ceil(8)..]
    }
}

/// §9.2 Parsing process for Boolean decoder. Behind its last byte are zeros.
pub struct Reader<'a> {
    rest: &'a [u8],
    /// BoolValue in its highest eight bits, and the bits behind it, so many of which are known.
    value: u64,
    known: u32,
    range: u32,
}

impl<'a> Reader<'a> {
    /// §9.2.1 Initialization process for Boolean decoder.
    pub fn new(of: &'a [u8]) -> Result<Reader<'a>, Wrong> {
        if of.is_empty() {
            return Err(Wrong::Broken);
        }
        let mut new = Reader {
            rest: of,
            value: 0,
            known: 0,
            range: 255,
        };
        match new.is(128) {
            true => Err(Wrong::Broken),
            false => Ok(new),
        }
    }

    #[inline(always)]
    fn fills(&mut self) {
        if let Some(next) = self.rest.first_chunk() {
            let bytes = (64 - self.known) / 8;
            self.value |= u64::from_be_bytes(*next) >> self.known;
            self.rest = &self.rest[bytes as usize..];
            self.known += 8 * bytes;
        } else {
            self.ends();
        }
    }

    #[cold]
    fn ends(&mut self) {
        while self.known <= 56 {
            let next = self.rest.split_first();
            let (byte, rest) = next.unwrap_or((&0, &[]));
            self.value |= u64::from(*byte) << (56 - self.known);
            self.rest = rest;
            self.known += 8;
        }
    }

    /// §9.2.2 Boolean decoding process: whether it is 1, which 0 is of so many 256ths.
    #[inline(always)]
    pub fn is(&mut self, probability: u8) -> bool {
        if self.known < 8 {
            self.fills();
        }
        let split = 1 + (((self.range - 1) * u32::from(probability)) >> 8);
        let wide = u64::from(split) << 56;
        let is = self.value >= wide;
        if is {
            self.range -= split;
            self.value -= wide;
        } else {
            self.range = split;
        }
        let shift = self.range.leading_zeros() - 24;
        self.range <<= shift;
        self.value <<= shift;
        self.known = self.known.wrapping_sub(shift);
        is
    }

    #[inline(always)]
    pub fn bit(&mut self, probability: u8) -> usize {
        usize::from(self.is(probability))
    }

    /// §9.2.4 Parsing process for read_literal.
    pub fn literal(&mut self, count: usize) -> usize {
        (0..count).fold(0, |all, _| all << 1 | self.bit(128))
    }

    /// §9.3.3 Tree decoding process.
    #[inline(always)]
    pub fn tree(&mut self, tree: &[i8], probability: impl Fn(usize) -> u8) -> usize {
        let mut at = 0;
        loop {
            let next = tree[at + self.bit(probability(at / 2))];
            if next <= 0 {
                return usize::from(next.unsigned_abs());
            }
            at = usize::from(next.unsigned_abs());
        }
    }
}
