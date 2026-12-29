//! The table directory of one font: OpenType 1.9.1 "Organization of an OpenType Font". The bytes are a stranger's: each read is checked
//! against them, and a table that does not hold together is as absent as one that is not there.

use std::sync::Arc;

/// A piece of a font's bytes, read from any place in it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn u8(self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    pub fn u16(self, at: usize) -> Option<u16> {
        Some(u16::from_be_bytes(*self.0.get(at..)?.first_chunk()?))
    }

    pub fn i16(self, at: usize) -> Option<i16> {
        self.u16(at).map(u16::cast_signed)
    }

    pub fn u32(self, at: usize) -> Option<u32> {
        Some(u32::from_be_bytes(*self.0.get(at..)?.first_chunk()?))
    }

    /// What stands from an offset on.
    pub fn from(self, at: usize) -> Option<Bytes<'a>> {
        self.0.get(at..).map(Bytes)
    }

    /// So many bytes from an offset on.
    pub fn part(self, at: usize, len: usize) -> Option<Bytes<'a>> {
        self.0.get(at..at.checked_add(len)?).map(Bytes)
    }

    /// What the 16-bit offset at `at` names, none where it is 0.
    pub fn at_u16(self, at: usize) -> Option<Bytes<'a>> {
        self.from(usize::from(self.u16(at).filter(|to| *to != 0)?))
    }

    /// The same of 32 bits.
    pub fn at_u32(self, at: usize) -> Option<Bytes<'a>> {
        self.from(self.u32(at).filter(|to| *to != 0)? as usize)
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

/// A font's bytes: those that stand as long as the process, as the product's own and the machine's do, or a page's.
#[derive(Clone, Debug)]
pub enum Data {
    Kept(&'static [u8]),
    Own(Arc<[u8]>),
}

impl std::ops::Deref for Data {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Data::Kept(bytes) => bytes,
            Data::Own(bytes) => bytes,
        }
    }
}

impl PartialEq for Data {
    /// Two of one font are at one place, which says so without a look at them.
    fn eq(&self, other: &Data) -> bool {
        std::ptr::eq::<[u8]>(&**self, &**other) || **self == **other
    }
}

impl From<&'static [u8]> for Data {
    fn from(bytes: &'static [u8]) -> Data {
        Data::Kept(bytes)
    }
}

impl<const N: usize> From<&'static [u8; N]> for Data {
    fn from(bytes: &'static [u8; N]) -> Data {
        Data::Kept(bytes)
    }
}

impl From<Vec<u8>> for Data {
    fn from(bytes: Vec<u8>) -> Data {
        Data::Own(bytes.into())
    }
}

/// A font's bytes with the places of its tables.
#[derive(Clone, Debug)]
pub struct Tables {
    bytes: Data,
    /// Tag, offset and length.
    rows: Vec<([u8; 4], usize, usize)>,
}

impl Tables {
    /// The tables of the font at a place of a collection, or of the only one.
    pub fn read(bytes: Data, place: u16) -> Option<Tables> {
        let all = Bytes(&bytes);
        let at = match bytes.get(..4)? {
            b"ttcf" => {
                let count = all.u32(8)?;
                (u32::from(place) < count).then_some(())?;
                all.u32(12 + 4 * usize::from(place))? as usize
            }
            _ if place == 0 => 0,
            _ => return None,
        };
        let head = all.from(at)?;
        let kinds = [[0, 1, 0, 0], *b"true", *b"OTTO"];
        kinds.contains(head.0.first_chunk()?).then_some(())?;
        let row = |i: usize| {
            let at = 12 + 16 * i;
            let tag = *head.0.get(at..)?.first_chunk()?;
            let (start, len) = (head.u32(at + 8)? as usize, head.u32(at + 12)? as usize);
            (start.checked_add(len)? <= bytes.len()).then_some((tag, start, len))
        };
        let rows = (0..usize::from(head.u16(4)?)).filter_map(row).collect();
        Some(Tables { bytes, rows })
    }

    /// All of the file.
    pub fn bytes(&self) -> &Data {
        &self.bytes
    }

    /// The table, empty where there is none.
    pub fn get(&self, tag: &[u8; 4]) -> Bytes<'_> {
        let row = self.rows.iter().find(|row| row.0 == *tag);
        Bytes(row.map_or(&[], |(_, at, len)| &self.bytes[*at..*at + *len]))
    }
}
