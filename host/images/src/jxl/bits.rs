//! The bits of a JPEG XL codestream (ISO/IEC 18181-1), each byte's lowest first, and the numbers that its headers are made of.

use super::Fault;

const CUT: Fault = Fault::Cut;

/// What stands for one of the four numbers of a `U32`: so many bits and what is added to them.
pub type Choice = (u32, u32);

#[derive(Clone)]
pub struct Bits<'a> {
    bytes: &'a [u8],
    /// How many were read, which may be more than there are.
    at: usize,
}

impl<'a> Bits<'a> {
    pub fn new(bytes: &'a [u8]) -> Bits<'a> {
        Bits { bytes, at: 0 }
    }

    /// From a byte on.
    pub fn at(bytes: &'a [u8], at: usize) -> Bits<'a> {
        Bits { bytes, at: 8 * at }
    }

    /// The next bits, at least 56 of them, zeros behind the last.
    #[inline]
    pub fn peek(&self) -> u64 {
        let rest = self.bytes.get(self.at / 8..).unwrap_or_default();
        let word = match rest.first_chunk::<8>() {
            Some(word) => u64::from_le_bytes(*word),
            None => {
                let bytes = rest.iter().rev();
                bytes.fold(0, |word, byte| word << 8 | u64::from(*byte))
            }
        };
        word >> (self.at % 8)
    }

    #[inline]
    pub fn skip(&mut self, count: u32) {
        self.at += count as usize;
    }

    /// The next bits, of which some may be behind the last: `check` says so.
    #[inline]
    pub fn take(&mut self, count: u32) -> u32 {
        debug_assert!(count <= 32, "no number has {count} bits");
        let value = self.peek() & ((1 << count) - 1);
        self.skip(count);
        value as u32
    }

    /// Whether no more was read than there is.
    pub fn check(&self) -> Result<(), Fault> {
        if self.at > 8 * self.bytes.len() {
            return Err(CUT);
        }
        Ok(())
    }

    pub fn read(&mut self, count: u32) -> Result<u32, Fault> {
        let value = self.take(count);
        self.check()?;
        Ok(value)
    }

    /// `Bool`.
    pub fn flag(&mut self) -> Result<bool, Fault> {
        Ok(self.read(1)? == 1)
    }

    /// `U32`: one of four numbers.
    pub fn one_of(&mut self, all: [Choice; 4]) -> Result<u32, Fault> {
        let (count, more) = all[self.read(2)? as usize];
        Ok(self.read(count)? + more)
    }

    /// `U64`.
    pub fn long(&mut self) -> Result<u64, Fault> {
        let mut value = match self.read(2)? {
            0 => return Ok(0),
            1 => return Ok(1 + u64::from(self.read(4)?)),
            2 => return Ok(17 + u64::from(self.read(8)?)),
            _ => u64::from(self.read(12)?),
        };
        let mut shift = 12;
        while self.flag()? {
            if shift == 60 {
                return Ok(value | u64::from(self.read(4)?) << shift);
            }
            value |= u64::from(self.read(8)?) << shift;
            shift += 8;
        }
        Ok(value)
    }

    /// `F16`, which is a number.
    pub fn float(&mut self) -> Result<f32, Fault> {
        let bits = self.read(16)?;
        let (exponent, part) = ((bits >> 10 & 31) as i32, (bits & 1023) as f32);
        let value = match exponent {
            31 => return Err(Fault::Broken("a number that is none")),
            0 => part * 2f32.powi(-24),
            _ => (1024.0 + part) * 2f32.powi(exponent - 25),
        };
        Ok(if bits >> 15 == 1 { -value } else { value })
    }

    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N], Fault> {
        let mut all = [0.0; N];
        for of in &mut all {
            *of = self.float()?;
        }
        Ok(all)
    }

    /// `Enum`.
    pub fn number(&mut self) -> Result<u32, Fault> {
        self.one_of([(0, 0), (0, 1), (4, 2), (6, 18)])
    }

    /// `U8` of the entropy coder: small numbers in few bits.
    pub fn small(&mut self) -> Result<u32, Fault> {
        if !self.flag()? {
            return Ok(0);
        }
        let count = self.read(3)?;
        Ok((1 << count) + self.read(count)?)
    }

    /// A name, of which nothing is made.
    pub fn name(&mut self) -> Result<(), Fault> {
        let len = self.one_of([(0, 0), (4, 0), (5, 16), (10, 48)])?;
        self.pass(8 * len as usize)
    }

    /// `Extensions`, all of which are passed over.
    pub fn extensions(&mut self) -> Result<(), Fault> {
        let which = self.long()?;
        let mut all = 0u64;
        for i in 0..64 {
            if which >> i & 1 == 1 {
                all = all.checked_add(self.long()?).ok_or(CUT)?;
            }
        }
        self.pass(usize::try_from(all).map_err(|_| CUT)?)
    }

    pub fn pass(&mut self, count: usize) -> Result<(), Fault> {
        self.at = self.at.saturating_add(count);
        self.check()
    }

    /// `ZeroPadToByte`.
    pub fn ends_byte(&mut self) -> Result<(), Fault> {
        match self.read((8 - self.at as u32 % 8) % 8)? {
            0 => Ok(()),
            _ => Err(Fault::Broken("bits between bytes")),
        }
    }

    /// How many bytes were read, the last of them maybe in part.
    pub fn place(&self) -> usize {
        self.at.div_ceil(8)
    }
}
