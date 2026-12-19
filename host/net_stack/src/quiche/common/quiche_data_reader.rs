//! quiche/common/quiche_data_reader.cc at 0b2bc13f: a cursor over borrowed bytes that reads fixed-width integers
//! in a chosen byte order, length-prefixed strings and RFC 9000 §16 variable-length integers.
//!
//! A read that runs past the end fails and moves the cursor to the end, so every later read fails too. A failed
//! read_var_int62 leaves the cursor where it was, as quiche's does. quiche's MoQ varint readers are not ported:
//! nothing in the ported tree reads a MoQ varint.

use super::quiche_endian::{Endianness, QuicheVariableLengthIntegerLength};

pub struct QuicheDataReader<'a> {
    /// The readable bytes; truncate_remaining shortens it.
    data: &'a [u8],
    pos: usize,
    endianness: Endianness,
}

/// absl::ascii_isspace: space, tab, newline, vertical tab, form feed and carriage return.
fn ascii_isspace(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// absl::SimpleAtoi into a uint64_t: ASCII whitespace trimmed from both ends, one optional '+', then decimal digits
/// that do not overflow. A '-' fails, as an unsigned target takes no negative value.
fn simple_atoi_u64(text: &[u8]) -> Option<u64> {
    let start = text.iter().position(|&c| !ascii_isspace(c))?;
    let end = text.iter().rposition(|&c| !ascii_isspace(c))? + 1;
    let mut digits = &text[start..end];
    match digits[0] {
        b'-' => return None,
        b'+' => digits = &digits[1..],
        _ => {}
    }
    if digits.is_empty() {
        return None;
    }
    digits.iter().try_fold(0u64, |value, &c| {
        if !c.is_ascii_digit() {
            return None;
        }
        value.checked_mul(10)?.checked_add(u64::from(c - b'0'))
    })
}

impl<'a> QuicheDataReader<'a> {
    /// A reader of `data` in network byte order.
    pub fn new(data: &'a [u8]) -> Self {
        Self::with_endianness(data, Endianness::NetworkByteOrder)
    }

    pub fn with_endianness(data: &'a [u8], endianness: Endianness) -> Self {
        Self {
            data,
            pos: 0,
            endianness,
        }
    }

    pub fn read_uint8(&mut self) -> Option<u8> {
        let mut b = [0u8; 1];
        self.read_bytes(&mut b).then_some(b[0])
    }

    pub fn read_uint16(&mut self) -> Option<u16> {
        let mut b = [0u8; 2];
        self.read_bytes(&mut b).then(|| match self.endianness {
            Endianness::NetworkByteOrder => u16::from_be_bytes(b),
            Endianness::HostByteOrder => u16::from_ne_bytes(b),
        })
    }

    /// A 24-bit integer, in network byte order only.
    pub fn read_uint24(&mut self) -> Option<u32> {
        debug_assert_eq!(
            self.endianness,
            Endianness::NetworkByteOrder,
            "ReadUInt24 reads network byte order only"
        );
        if self.endianness != Endianness::NetworkByteOrder {
            return None;
        }
        let mut b = [0u8; 4];
        self.read_bytes(&mut b[1..]).then(|| u32::from_be_bytes(b))
    }

    pub fn read_uint32(&mut self) -> Option<u32> {
        let mut b = [0u8; 4];
        self.read_bytes(&mut b).then(|| match self.endianness {
            Endianness::NetworkByteOrder => u32::from_be_bytes(b),
            Endianness::HostByteOrder => u32::from_ne_bytes(b),
        })
    }

    pub fn read_uint64(&mut self) -> Option<u64> {
        let mut b = [0u8; 8];
        self.read_bytes(&mut b).then(|| match self.endianness {
            Endianness::NetworkByteOrder => u64::from_be_bytes(b),
            Endianness::HostByteOrder => u64::from_ne_bytes(b),
        })
    }

    /// The next `num_bytes` (at most 8) as an unsigned integer in the reader's byte order.
    pub fn read_bytes_to_uint64(&mut self, num_bytes: usize) -> Option<u64> {
        if num_bytes > 8 {
            return None;
        }
        let mut b = [0u8; 8];
        match self.endianness {
            Endianness::HostByteOrder => {
                let at = if cfg!(target_endian = "little") {
                    0
                } else {
                    8 - num_bytes
                };
                self.read_bytes(&mut b[at..at + num_bytes])
                    .then(|| u64::from_ne_bytes(b))
            }
            Endianness::NetworkByteOrder => self
                .read_bytes(&mut b[8 - num_bytes..])
                .then(|| u64::from_be_bytes(b)),
        }
    }

    /// A string after its 16-bit length.
    pub fn read_string_piece16(&mut self) -> Option<&'a [u8]> {
        let len = self.read_uint16()?;
        self.read_string_piece(usize::from(len))
    }

    /// A string after its 8-bit length.
    pub fn read_string_piece8(&mut self) -> Option<&'a [u8]> {
        let len = self.read_uint8()?;
        self.read_string_piece(usize::from(len))
    }

    /// The next `size` bytes, borrowed from the input.
    pub fn read_string_piece(&mut self, size: usize) -> Option<&'a [u8]> {
        if !self.can_read(size) {
            self.on_failure();
            return None;
        }
        let s = &self.data[self.pos..self.pos + size];
        self.pos += size;
        Some(s)
    }

    /// Up to `size` bytes, fewer when fewer remain.
    pub fn read_at_most(&mut self, size: usize) -> &'a [u8] {
        let actual_size = size.min(self.bytes_remaining());
        let s = &self.data[self.pos..self.pos + actual_size];
        self.advance_pos(actual_size);
        s
    }

    /// A QuicTag, whose four bytes are in host order.
    pub fn read_tag(&mut self) -> Option<u32> {
        let mut b = [0u8; 4];
        self.read_bytes(&mut b).then(|| u32::from_ne_bytes(b))
    }

    /// `num_digits` bytes parsed as a decimal integer by absl::SimpleAtoi.
    pub fn read_decimal64(&mut self, num_digits: usize) -> Option<u64> {
        let digits = self.read_string_piece(num_digits)?;
        simple_atoi_u64(digits)
    }

    /// The length of the variable-length integer at the cursor, from its first byte's two high bits; 0 at the
    /// end.
    pub fn peek_var_int62_length(&self) -> QuicheVariableLengthIntegerLength {
        debug_assert_eq!(self.endianness, Endianness::NetworkByteOrder);
        if self.bytes_remaining() == 0 {
            return QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0;
        }
        QuicheVariableLengthIntegerLength(1 << ((self.data[self.pos] & 0b1100_0000) >> 6))
    }

    /// RFC 9000 §16 Variable-Length Integer Encoding: the two high bits of the first byte give the length (1, 2,
    /// 4 or 8 bytes) and the remaining bits the value, big endian. Fails without moving the cursor when the
    /// encoding runs past the end.
    pub fn read_var_int62(&mut self) -> Option<u64> {
        debug_assert_eq!(self.endianness, Endianness::NetworkByteOrder);
        let next = &self.data[self.pos..];
        let first = *next.first()?;
        let len = 1usize << (first >> 6);
        if next.len() < len {
            return None;
        }
        let value = next[1..len]
            .iter()
            .fold(u64::from(first & 0x3f), |v, &b| (v << 8) | u64::from(b));
        self.advance_pos(len);
        Some(value)
    }

    /// A string after its variable-length-integer length.
    pub fn read_string_piece_var_int62(&mut self) -> Option<&'a [u8]> {
        let len = self.read_var_int62()?;
        self.read_string_piece(usize::try_from(len).ok()?)
    }

    /// A copy of the string read_string_piece_var_int62 reads.
    pub fn read_string_var_int62(&mut self) -> Option<Vec<u8>> {
        self.read_string_piece_var_int62().map(<[u8]>::to_vec)
    }

    pub fn read_remaining_payload(&mut self) -> &'a [u8] {
        let payload = self.peek_remaining_payload();
        self.pos = self.data.len();
        payload
    }

    pub fn peek_remaining_payload(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    pub fn full_payload(&self) -> &'a [u8] {
        self.data
    }

    pub fn previously_read_payload(&self) -> &'a [u8] {
        &self.data[..self.pos]
    }

    /// Fills `result` from the next bytes; false, with the cursor at the end, when too few remain.
    pub fn read_bytes(&mut self, result: &mut [u8]) -> bool {
        if !self.can_read(result.len()) {
            self.on_failure();
            return false;
        }
        result.copy_from_slice(&self.data[self.pos..self.pos + result.len()]);
        self.pos += result.len();
        true
    }

    /// Skips `size` bytes.
    pub fn seek(&mut self, size: usize) -> bool {
        if !self.can_read(size) {
            self.on_failure();
            return false;
        }
        self.pos += size;
        true
    }

    pub fn is_done_reading(&self) -> bool {
        self.data.len() == self.pos
    }

    pub fn bytes_remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// Ends the readable bytes `truncation_length` past the cursor; false when fewer remain.
    pub fn truncate_remaining(&mut self, truncation_length: usize) -> bool {
        if truncation_length > self.bytes_remaining() {
            return false;
        }
        self.data = &self.data[..self.pos + truncation_length];
        true
    }

    /// The byte at the cursor. Peeking with nothing left is a caller's bug, fatal as quiche's QUICHE_LOG(FATAL).
    pub fn peek_byte(&self) -> u8 {
        assert!(
            self.pos < self.data.len(),
            "Reading is done, cannot peek next byte. Tried to read pos = {} buffer length = {}",
            self.pos,
            self.data.len()
        );
        self.data[self.pos]
    }

    pub fn debug_string(&self) -> String {
        format!(" {{ length: {}, position: {} }}", self.data.len(), self.pos)
    }

    pub(crate) fn can_read(&self, bytes: usize) -> bool {
        bytes <= self.data.len() - self.pos
    }

    /// Moves the cursor to the end, so that every later read fails.
    pub(crate) fn on_failure(&mut self) {
        self.pos = self.data.len();
    }

    pub(crate) fn advance_pos(&mut self, amount: usize) {
        debug_assert!(
            amount <= self.data.len() - self.pos,
            "advance {amount} past {} remaining",
            self.data.len() - self.pos
        );
        self.pos += amount;
    }
}
