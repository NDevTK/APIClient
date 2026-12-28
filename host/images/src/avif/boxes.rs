//! The boxes of an ISO base media file (ISO/IEC 14496-12 §4.2 "Object Structure"). None is a box that is not as its kind is.

use std::ops::Range;

#[derive(Clone, Copy)]
pub struct Boxes<'a> {
    /// The file up to where these boxes end.
    bytes: &'a [u8],
    pub at: usize,
}

pub struct Box<'a> {
    pub name: [u8; 4],
    pub of: Boxes<'a>,
}

impl<'a> Boxes<'a> {
    pub fn new(bytes: &'a [u8]) -> Boxes<'a> {
        Boxes { bytes, at: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.at >= self.bytes.len()
    }

    /// What is left.
    pub fn rest(&self) -> &'a [u8] {
        &self.bytes[self.at..]
    }

    pub fn place(&self) -> Range<usize> {
        self.at..self.bytes.len()
    }

    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let of = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(of)
    }

    /// A number of `count` bytes, 8 at most.
    pub fn number(&mut self, count: usize) -> Option<u64> {
        let bytes = self.take(count)?;
        Some(
            bytes
                .iter()
                .fold(0, |all, byte| all << 8 | u64::from(*byte)),
        )
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(self.number(1)? as u8)
    }

    pub fn u16(&mut self) -> Option<u16> {
        Some(self.number(2)? as u16)
    }

    pub fn u32(&mut self) -> Option<u32> {
        Some(self.number(4)? as u32)
    }

    /// The version and the flags that a FullBox begins with.
    pub fn version(&mut self) -> Option<(u8, u32)> {
        let both = self.u32()?;
        Some(((both >> 24) as u8, both & 0xff_ffff))
    }

    /// The next box, which these stand behind then. One that is cut by the end of the file is as long as the file is, and one
    /// without a size goes to that end, which none within another may.
    pub fn next(&mut self) -> Option<(Box<'a>, bool)> {
        let start = self.at;
        let size = self.u32()?;
        let name = self.take(4)?.try_into().ok()?;
        let end = match size {
            0 => self.bytes.len(),
            1 => start.checked_add(usize::try_from(self.number(8)?).ok()?)?,
            _ => start + size as usize,
        };
        if name == *b"uuid" {
            self.take(16)?;
        }
        if end < self.at {
            return None;
        }
        let is_cut = end > self.bytes.len();
        let of = Boxes {
            bytes: &self.bytes[..end.min(self.bytes.len())],
            at: self.at,
        };
        self.at = end.min(self.bytes.len());
        Some((Box { name, of }, is_cut))
    }

    /// The next box, which has to be there as a whole.
    pub fn whole(&mut self) -> Option<Box<'a>> {
        let is_endless = self.rest().starts_with(&[0; 4]);
        let next = self.next().filter(|(_, is_cut)| !is_cut && !is_endless);
        next.map(|(of, _)| of)
    }

    /// Reads every box of these.
    pub fn each(&mut self, mut read: impl FnMut(Box<'a>) -> Option<()>) -> Option<()> {
        while !self.is_empty() {
            read(self.whole()?)?;
        }
        Some(())
    }
}
