//! quiche/common/http/http_header_block.cc at ac027f30: an HTTP header block, a map from names to values that
//! keeps insertion order and looks names up ignoring ASCII case.
//!
//! A value appended to an existing name is kept as a fragment. The value is the fragments joined by "; " when
//! the stored name is "cookie" and by NUL otherwise, while for_each visits each fragment. quiche keeps names and
//! values in an arena (HttpHeaderStorage) that only clear releases; here each header owns its bytes, so the
//! arena and its rewinding of an unassigned key have no counterpart.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::fmt;

/// The separator between the fragments of `key`'s value.
fn separator_for_key(key: &[u8]) -> &'static [u8] {
    if key == b"cookie" { b"; " } else { b"\0" }
}

/// The key the index files `key` under.
fn index_key(key: &[u8]) -> Vec<u8> {
    key.to_ascii_lowercase()
}

/// One header: its name as first written, and its value's fragments.
struct HeaderValue {
    key: Vec<u8>,
    fragments: Vec<Vec<u8>>,
    /// The joined fragments, built on the first read of a value of two or more fragments.
    consolidated: OnceCell<Vec<u8>>,
    /// The fragments' sizes and the separators between them.
    size: usize,
    separator_size: usize,
}

impl HeaderValue {
    fn new(key: &[u8], initial_value: &[u8]) -> Self {
        Self {
            key: key.to_vec(),
            fragments: vec![initial_value.to_vec()],
            consolidated: OnceCell::new(),
            size: initial_value.len(),
            separator_size: separator_for_key(key).len(),
        }
    }

    fn append(&mut self, fragment: &[u8]) {
        self.size += fragment.len() + self.separator_size;
        self.fragments.push(fragment.to_vec());
        self.consolidated = OnceCell::new();
    }

    fn value(&self) -> &[u8] {
        debug_assert!(
            !self.fragments.is_empty(),
            "a header has at least one fragment"
        );
        if self.fragments.len() == 1 {
            return &self.fragments[0];
        }
        self.consolidated
            .get_or_init(|| self.fragments.join(separator_for_key(&self.key)))
    }

    fn as_pair(&self) -> (&[u8], &[u8]) {
        (&self.key, self.value())
    }

    fn size_estimate(&self) -> usize {
        self.size
    }
}

/// What insert did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertResult {
    Inserted,
    Replaced,
}

#[derive(Default)]
pub struct HttpHeaderBlock {
    /// The headers in insertion order.
    headers: Vec<HeaderValue>,
    /// Each header's position in `headers`, by its lowercased name.
    index: HashMap<Vec<u8>, usize>,
    key_size: usize,
    value_size: usize,
}

impl HttpHeaderBlock {
    pub fn new() -> Self {
        Self::default()
    }

    /// The headers in order, each name with its joined value.
    pub fn iter(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.headers.iter().map(HeaderValue::as_pair)
    }

    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
    }

    /// The number of headers.
    pub fn len(&self) -> usize {
        self.headers.len()
    }

    fn position(&self, key: &[u8]) -> Option<usize> {
        self.index.get(&index_key(key)).copied()
    }

    /// The header named `key`, ignoring case, with its name as stored.
    pub fn find(&self, key: &[u8]) -> Option<(&[u8], &[u8])> {
        self.position(key).map(|i| self.headers[i].as_pair())
    }

    pub fn contains(&self, key: &[u8]) -> bool {
        self.position(key).is_some()
    }

    pub fn erase(&mut self, key: &[u8]) {
        if let Some(i) = self.index.remove(&index_key(key)) {
            self.key_size -= key.len();
            self.value_size -= self.headers[i].size_estimate();
            self.headers.remove(i);
            for position in self.index.values_mut() {
                if *position > i {
                    *position -= 1;
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.key_size = 0;
        self.value_size = 0;
        self.headers.clear();
        self.index.clear();
    }

    /// Replaces the value of the header named `key`, keeping its position and stored name; else adds a header
    /// at the end.
    pub fn insert(&mut self, (key, value): (&[u8], &[u8])) -> InsertResult {
        self.value_size += value.len();
        match self.position(key) {
            None => {
                self.append_header(key, value);
                InsertResult::Inserted
            }
            Some(i) => {
                self.value_size -= self.headers[i].size_estimate();
                let stored_key = std::mem::take(&mut self.headers[i].key);
                self.headers[i] = HeaderValue::new(&stored_key, value);
                InsertResult::Replaced
            }
        }
    }

    /// Appends `value` to the value of the header named `key` as a new fragment; else adds a header.
    pub fn append_value_or_add_header(&mut self, key: &[u8], value: &[u8]) {
        self.value_size += value.len();
        match self.position(key) {
            None => self.append_header(key, value),
            Some(i) => {
                // quiche counts the separator of the name as asked, and the header the one of its stored name.
                self.value_size += separator_for_key(key).len();
                self.headers[i].append(value);
            }
        }
    }

    /// Reads or assigns the value of the header named `key`, as quiche's operator[]. Asking for an absent name
    /// counts its size in total_bytes_used, as quiche's WriteKey does, whether or not it is assigned.
    pub fn value_proxy(&mut self, key: &[u8]) -> ValueProxy<'_> {
        let lookup_result = self.position(key);
        let key = match lookup_result {
            None => self.write_key(key),
            Some(i) => self.headers[i].key.clone(),
        };
        ValueProxy {
            block: self,
            lookup_result,
            key,
        }
    }

    /// Calls `f` with each name and each fragment of its value, in order. The slices live as long as the
    /// block's borrow, so the encoder keeps them as its representations.
    pub fn for_each<'s>(&'s self, mut f: impl FnMut(&'s [u8], &'s [u8])) {
        for header in &self.headers {
            for value in &header.fragments {
                f(&header.key, value);
            }
        }
    }

    /// The bytes of the names and values, separators included.
    pub fn total_bytes_used(&self) -> usize {
        self.key_size + self.value_size
    }

    fn append_header(&mut self, key: &[u8], value: &[u8]) {
        let backed_key = self.write_key(key);
        let previous = self
            .index
            .insert(index_key(&backed_key), self.headers.len());
        debug_assert!(
            previous.is_none(),
            "append_header of a name already in the block"
        );
        self.headers.push(HeaderValue::new(&backed_key, value));
    }

    fn write_key(&mut self, key: &[u8]) -> Vec<u8> {
        self.key_size += key.len();
        key.to_vec()
    }
}

/// quiche's Clone: a block of the same names and joined values, each value one fragment.
impl Clone for HttpHeaderBlock {
    fn clone(&self) -> Self {
        let mut copy = HttpHeaderBlock::new();
        for (key, value) in self.iter() {
            copy.append_header(key, value);
        }
        copy
    }
}

/// Equal names, compared exactly, and joined values, in order.
impl PartialEq for HttpHeaderBlock {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

/// quiche's DebugString.
impl fmt::Debug for HttpHeaderBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return write!(f, "{{}}");
        }
        writeln!(f, "\n{{")?;
        for (key, value) in self.iter() {
            writeln!(
                f,
                "  {} {}",
                String::from_utf8_lossy(key),
                String::from_utf8_lossy(value)
            )?;
        }
        writeln!(f, "}}")
    }
}

/// The value of one name in a block, to read or assign.
pub struct ValueProxy<'b> {
    block: &'b mut HttpHeaderBlock,
    /// The header's position, None while the name is absent.
    lookup_result: Option<usize>,
    key: Vec<u8>,
}

impl ValueProxy<'_> {
    /// Sets the value, adding the header at the end when absent.
    pub fn assign(&mut self, value: &[u8]) {
        let block = &mut *self.block;
        block.value_size += value.len();
        match self.lookup_result {
            None => {
                let i = block.headers.len();
                block.index.insert(index_key(&self.key), i);
                block.headers.push(HeaderValue::new(&self.key, value));
                self.lookup_result = Some(i);
            }
            Some(i) => {
                block.value_size -= block.headers[i].size_estimate();
                block.headers[i] = HeaderValue::new(&self.key, value);
            }
        }
    }

    /// The value, empty when the name is absent.
    pub fn as_string(&self) -> Vec<u8> {
        match self.lookup_result {
            None => Vec::new(),
            Some(i) => self.block.headers[i].value().to_vec(),
        }
    }
}

/// Whether the name is present with this value.
impl PartialEq<[u8]> for ValueProxy<'_> {
    fn eq(&self, value: &[u8]) -> bool {
        match self.lookup_result {
            None => false,
            Some(i) => self.block.headers[i].value() == value,
        }
    }
}

impl<const N: usize> PartialEq<[u8; N]> for ValueProxy<'_> {
    fn eq(&self, value: &[u8; N]) -> bool {
        *self == value[..]
    }
}

impl fmt::Debug for ValueProxy<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", String::from_utf8_lossy(&self.as_string()))
    }
}
