//! WebAssembly §5.2 Values: the numbers, names and vectors of the binary format.

/// Why some bytes are no module, and where.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Invalid {
    pub at: usize,
    pub why: String,
    /// It is about an import that the compile options have the engine give.
    pub is_given: bool,
}

impl Invalid {
    /// As V8 says it. `is_awaited`: to who waits for the module by a promise.
    pub fn said(&self, is_awaited: bool) -> String {
        match self.why.ends_with("is empty") || self.is_given && is_awaited {
            true => self.why.clone(),
            false => format!("{} @+{}", self.why, self.at),
        }
    }
}

/// What is read of a module's bytes, up to an end that a section or a body sets.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reader<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
    pub end: usize,
}

pub(crate) fn wrong<T>(at: usize, why: impl Into<String>) -> Result<T, Invalid> {
    Err(Invalid {
        at,
        why: why.into(),
        is_given: false,
    })
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8], at: usize, end: usize) -> Reader<'a> {
        debug_assert!(
            at <= end && end <= bytes.len(),
            "a piece outside of the bytes"
        );
        Reader { bytes, at, end }
    }

    pub fn is_at_end(&self) -> bool {
        self.at == self.end
    }

    pub fn byte(&mut self, what: &str) -> Result<u8, Invalid> {
        if self.at >= self.end {
            return wrong(self.at, what);
        }
        self.at += 1;
        Ok(self.bytes[self.at - 1])
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8], Invalid> {
        if self.end - self.at < count {
            return wrong(self.at, format!("expected {count} bytes, fell off end"));
        }
        self.at += count;
        Ok(&self.bytes[self.at - count..self.at])
    }

    /// The next byte of a number.
    fn digit(&mut self, what: &str) -> Result<u8, Invalid> {
        if self.is_at_end() {
            return wrong(self.at, format!("reached end while decoding {what}"));
        }
        self.byte(what)
    }

    /// §5.2.2 Integers: an unsigned number of so many bits, in no more bytes than it can take.
    fn unsigned(&mut self, bits: u32, what: &str) -> Result<u64, Invalid> {
        let (mut value, mut shift) = (0_u64, 0);
        loop {
            let at = self.at;
            let byte = self.digit(what)?;
            let left = bits - shift;
            if left < 7 && byte & 0x7F >> left << left != 0 {
                return wrong(at, format!("extra bits in varint ({what})"));
            }
            value |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
            shift += 7;
            if shift >= bits {
                return wrong(at, format!("length overflow while decoding leb128 {what}"));
            }
        }
    }

    pub fn number(&mut self, what: &str) -> Result<u32, Invalid> {
        Ok(self.unsigned(32, what)? as u32)
    }

    pub fn long(&mut self, what: &str) -> Result<u64, Invalid> {
        self.unsigned(64, what)
    }

    /// The same of a signed number, whose bits beyond its size are all like its sign.
    fn signed(&mut self, bits: u32, what: &str) -> Result<i64, Invalid> {
        let (mut value, mut shift) = (0_i64, 0);
        loop {
            let at = self.at;
            let byte = self.digit(what)?;
            let left = bits - shift;
            if left < 7 {
                // The sign bit and those above it.
                let above = (byte as i8) << 1 >> left;
                if above != 0 && above != -1 {
                    return wrong(at, format!("extra bits in varint ({what})"));
                }
            }
            value |= i64::from(byte & 0x7F) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                if shift < 64 && byte & 0x40 != 0 {
                    value |= -1 << shift;
                }
                return Ok(value);
            }
            if shift >= bits {
                return wrong(at, format!("length overflow while decoding leb128 {what}"));
            }
        }
    }

    pub fn i32(&mut self) -> Result<i32, Invalid> {
        Ok(self.signed(32, "immi32")? as i32)
    }

    pub fn i64(&mut self) -> Result<i64, Invalid> {
        self.signed(64, "immi64")
    }

    /// The s33 of a block's type.
    pub fn s33(&mut self) -> Result<i64, Invalid> {
        self.signed(33, "block type index")
    }

    pub fn f32(&mut self) -> Result<u32, Invalid> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }

    pub fn f64(&mut self) -> Result<u64, Invalid> {
        let bytes = self.take(8)?;
        Ok(u64::from_le_bytes(bytes.try_into().expect("eight bytes")))
    }

    /// §5.2.4 Names.
    pub fn name(&mut self, what: &str) -> Result<String, Invalid> {
        let count = self.number("string length")?;
        let at = self.at;
        let bytes = self.take(count as usize)?;
        match std::str::from_utf8(bytes) {
            Ok(name) => Ok(name.to_owned()),
            Err(_) => wrong(at, format!("{what}: no valid UTF-8 string")),
        }
    }

    /// The length of a vector, no greater than the limit that WebAssembly JavaScript Interface §8 "Implementation-defined Limits" has.
    pub fn count(&mut self, what: &str, most: u32) -> Result<u32, Invalid> {
        let at = self.at;
        let count = self.number(what)?;
        if count > most {
            return wrong(
                at,
                format!("{what} of {count} exceeds internal limit of {most}"),
            );
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::Reader;

    #[test]
    fn a_number_takes_no_more_than_its_bits() {
        let of = |bytes: &'static [u8]| Reader::new(bytes, 0, bytes.len());
        assert_eq!(of(b"\xE5\x8E\x26").number(""), Ok(624_485));
        assert_eq!(of(b"\xFF\xFF\xFF\xFF\x0F").number(""), Ok(u32::MAX));
        assert!(of(b"\xFF\xFF\xFF\xFF\x1F").number("").is_err());
        assert!(of(b"\x80\x80\x80\x80\x80\x00").number("").is_err());
        assert_eq!(of(b"\x7F").i32(), Ok(-1));
        assert_eq!(of(b"\x80\x80\x80\x80\x78").i32(), Ok(i32::MIN));
        assert_eq!(of(b"\xFF\xFF\xFF\xFF\x07").i32(), Ok(i32::MAX));
        assert!(of(b"\xFF\xFF\xFF\xFF\x0F").i32().is_err());
        assert!(of(b"\x80\x80\x80\x80\x70").i32().is_err());
        let least = b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x7F";
        assert_eq!(of(least).i64(), Ok(i64::MIN));
        assert!(
            of(b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x7E")
                .i64()
                .is_err()
        );
        assert!(of(b"\x80").number("").is_err());
    }
}
