//! BoringSSL's CBS and CBB (include/openssl/bytestring.h): reading and writing big-endian integers and
//! length-prefixed children, the encoding TLS's presentation language uses (RFC 8446 §3 Presentation Language).

/// A byte string being read (CBS). Each getter consumes what it returns, and answers None, consuming nothing,
/// when the input is too short: bytes a peer sent are input, so running out is the caller's decode_error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cbs<'a> {
    data: &'a [u8],
}

impl<'a> Cbs<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn get_bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.data.len() < n {
            return None;
        }
        let (head, rest) = self.data.split_at(n);
        self.data = rest;
        Some(head)
    }

    fn get_be(&mut self, n: usize) -> Option<u32> {
        let b = self.get_bytes(n)?;
        Some(b.iter().fold(0, |v, &x| (v << 8) | u32::from(x)))
    }

    pub fn get_u8(&mut self) -> Option<u8> {
        self.get_be(1).map(|v| v as u8)
    }

    pub fn get_u16(&mut self) -> Option<u16> {
        self.get_be(2).map(|v| v as u16)
    }

    pub fn get_u24(&mut self) -> Option<u32> {
        self.get_be(3)
    }

    pub fn get_u32(&mut self) -> Option<u32> {
        self.get_be(4)
    }

    fn get_length_prefixed(&mut self, prefix: usize) -> Option<Cbs<'a>> {
        let saved = *self;
        let child = self
            .get_be(prefix)
            .and_then(|len| self.get_bytes(len as usize));
        if child.is_none() {
            *self = saved;
        }
        child.map(Cbs::new)
    }

    pub fn get_u8_length_prefixed(&mut self) -> Option<Cbs<'a>> {
        self.get_length_prefixed(1)
    }

    pub fn get_u16_length_prefixed(&mut self) -> Option<Cbs<'a>> {
        self.get_length_prefixed(2)
    }

    pub fn get_u24_length_prefixed(&mut self) -> Option<Cbs<'a>> {
        self.get_length_prefixed(3)
    }
}

/// A byte string under construction. A length-prefixed child is written through a closure, so its prefix is
/// filled when the closure returns and no child outlives its parent.
#[derive(Default)]
pub struct Cbb {
    bytes: Vec<u8>,
}

impl Cbb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn add_u8(&mut self, v: u8) {
        self.bytes.push(v);
    }

    pub fn add_u16(&mut self, v: u16) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    pub fn add_u32(&mut self, v: u32) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    pub fn add_bytes(&mut self, b: &[u8]) {
        self.bytes.extend_from_slice(b);
    }

    pub fn add_zeros(&mut self, n: usize) {
        self.bytes.resize(self.bytes.len() + n, 0);
    }

    pub fn add_u8_length_prefixed(&mut self, f: impl FnOnce(&mut Cbb)) {
        self.add_length_prefixed(1, f);
    }

    pub fn add_u16_length_prefixed(&mut self, f: impl FnOnce(&mut Cbb)) {
        self.add_length_prefixed(2, f);
    }

    pub fn add_u24_length_prefixed(&mut self, f: impl FnOnce(&mut Cbb)) {
        self.add_length_prefixed(3, f);
    }

    /// Every child this codebase writes is sized by its own configuration, so a child too long for its prefix
    /// is a broken invariant of the caller's, not input.
    fn add_length_prefixed(&mut self, prefix: usize, f: impl FnOnce(&mut Cbb)) {
        let mut child = Cbb::new();
        f(&mut child);
        let len = child.bytes.len();
        assert!(
            len < 1usize << (8 * prefix),
            "a {len}-byte child does not fit a {prefix}-byte length prefix"
        );
        self.bytes
            .extend_from_slice(&(len as u32).to_be_bytes()[4 - prefix..]);
        self.bytes.extend_from_slice(&child.bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::{Cbb, Cbs};

    #[test]
    fn reads() {
        let mut c = Cbs::new(&[0, 10, 2, b'h', b'2', 0, 0, 4, 1, 2, 3, 4]);
        let mut outer = c.get_u16_length_prefixed().unwrap();
        assert!(c.is_empty());
        assert_eq!(outer.get_u8_length_prefixed().unwrap().data(), b"h2");
        let mut inner = outer.get_u24_length_prefixed().unwrap();
        assert_eq!(inner.get_u32(), Some(0x0102_0304));
        assert_eq!(inner.get_u8(), None);
        let mut short = Cbs::new(&[0, 3, 1]);
        assert_eq!(short.get_u16_length_prefixed(), None);
        assert_eq!(short.len(), 3, "a failed read consumes nothing");
        assert_eq!(short.get_u24(), Some(0x0301));
    }

    #[test]
    fn prefixes() {
        let mut c = Cbb::new();
        c.add_u16_length_prefixed(|c| {
            c.add_u8_length_prefixed(|c| c.add_bytes(b"h2"));
            c.add_u24_length_prefixed(|c| c.add_u32(0x0102_0304));
        });
        assert_eq!(c.into_bytes(), [0, 10, 2, b'h', b'2', 0, 0, 4, 1, 2, 3, 4]);
    }

    #[test]
    #[should_panic(expected = "does not fit")]
    fn overlong_child() {
        Cbb::new().add_u8_length_prefixed(|c| c.add_zeros(256));
    }
}
