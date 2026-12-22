//! quiche/http2/hpack/hpack_entry.cc at ac027f30: a header field in an HPACK table, and the name-value pair a
//! table is indexed by.

/// The overhead RFC 7541 §4.1 Calculating Table Size adds to an entry's name and value lengths.
pub const HPACK_ENTRY_SIZE_OVERHEAD: usize = 32;

/// A name and value, borrowed, as a table's index keys them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HpackLookupEntry<'a> {
    pub name: &'a [u8],
    pub value: &'a [u8],
}

#[derive(Debug)]
pub struct HpackEntry {
    name: Vec<u8>,
    value: Vec<u8>,
    /// The entry's insertion index, which the encoder's table keeps; 0 for the decoder's.
    added_index: usize,
}

impl HpackEntry {
    pub fn new(name: Vec<u8>, value: Vec<u8>) -> Self {
        Self::with_added_index(name, value, 0)
    }

    pub fn with_added_index(name: Vec<u8>, value: Vec<u8>, added_index: usize) -> Self {
        Self {
            name,
            value,
            added_index,
        }
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }

    pub fn value(&self) -> &[u8] {
        &self.value
    }

    pub fn added_index(&self) -> usize {
        self.added_index
    }

    /// The size of an entry of `name` and `value` (RFC 7541 §4.1).
    pub fn size_of(name: &[u8], value: &[u8]) -> usize {
        name.len() + value.len() + HPACK_ENTRY_SIZE_OVERHEAD
    }

    pub fn size(&self) -> usize {
        Self::size_of(&self.name, &self.value)
    }
}
