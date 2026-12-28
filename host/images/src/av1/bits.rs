//! The numbers that stand directly in the bitstream (AV1 §4.10 "Descriptors"). None is the end of the bytes.

pub struct Bits<'a> {
    bytes: &'a [u8],
    /// The bit that is read next.
    pub at: usize,
}

impl Bits<'_> {
    pub fn new(bytes: &[u8]) -> Bits<'_> {
        Bits { bytes, at: 0 }
    }

    /// f(n), of at most 32 bits.
    pub fn f(&mut self, n: u32) -> Option<u32> {
        let mut value = 0;
        for _ in 0..n {
            let byte = self.bytes.get(self.at / 8)?;
            value = value << 1 | u32::from(byte >> (7 - self.at % 8) & 1);
            self.at += 1;
        }
        Some(value)
    }

    pub fn flag(&mut self) -> Option<bool> {
        Some(self.f(1)? == 1)
    }

    /// su(n).
    pub fn su(&mut self, n: u32) -> Option<i32> {
        let value = self.f(n)? as i32;
        Some(value - ((value & 1 << (n - 1)) << 1))
    }

    /// ns(n).
    pub fn ns(&mut self, n: u32) -> Option<u32> {
        let w = n.ilog2() + 1;
        let m = (1 << w) - n;
        let v = self.f(w - 1)?;
        match v < m {
            true => Some(v),
            false => Some((v << 1) - m + self.f(1)?),
        }
    }

    pub fn uvlc(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while !self.flag()? {
            zeros += 1;
        }
        match zeros {
            32.. => Some(u32::MAX),
            _ => Some(self.f(zeros)? + (1 << zeros) - 1),
        }
    }

    pub fn leb128(&mut self) -> Option<u32> {
        let mut value = 0u64;
        for i in 0..8 {
            let byte = self.f(8)?;
            value |= u64::from(byte & 0x7f) << (i * 7);
            if byte & 0x80 == 0 {
                return u32::try_from(value).ok();
            }
        }
        None
    }

    /// The next whole byte's place.
    pub fn byte(&self) -> usize {
        self.at.div_ceil(8)
    }
}
