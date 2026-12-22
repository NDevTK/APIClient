//! quiche/http2/decoder/decode_buffer.cc at ac027f30: a cursor over borrowed bytes from which the decoders read
//! HTTP/2's big-endian integers, and DecodeBufferSubset, which limits a decoder to a known-length part of
//! another buffer and advances that buffer past what it consumed when it is dropped.
//!
//! The Decode* readers require the bytes they read to be present: a caller checks `remaining()` first.

use std::ops::{Deref, DerefMut};

pub struct DecodeBuffer<'a> {
    buffer: &'a [u8],
    cursor: usize,
}

impl<'a> DecodeBuffer<'a> {
    /// The largest buffer a decoder is handed; buffers are expected to be a few KB to perhaps 100KB, and this
    /// bound (32 MiB) catches a caller that is far off that.
    pub const MAX_DECODE_BUFFER_LENGTH: usize = 1 << 25;

    pub fn new(buffer: &'a [u8]) -> Self {
        debug_assert!(
            buffer.len() <= Self::MAX_DECODE_BUFFER_LENGTH,
            "len {} <= kMaxDecodeBufferLength {}",
            buffer.len(),
            Self::MAX_DECODE_BUFFER_LENGTH
        );
        Self { buffer, cursor: 0 }
    }

    pub fn empty(&self) -> bool {
        self.cursor >= self.buffer.len()
    }

    pub fn has_data(&self) -> bool {
        self.cursor < self.buffer.len()
    }

    pub fn remaining(&self) -> usize {
        self.buffer.len() - self.cursor
    }

    pub fn offset(&self) -> usize {
        self.cursor
    }

    pub fn full_size(&self) -> usize {
        self.buffer.len()
    }

    /// The lesser of `length` and the bytes remaining: how much of a structure or payload is in this buffer.
    pub fn min_length_remaining(&self, length: usize) -> usize {
        length.min(self.remaining())
    }

    /// The bytes not yet decoded, starting at the cursor; for string decoding.
    pub fn cursor(&self) -> &'a [u8] {
        &self.buffer[self.cursor..]
    }

    /// While a subset of this buffer lives, the buffer itself cannot be advanced, which quiche checks in debug:
    ///
    /// ```compile_fail
    /// use apiclient_net_stack::quiche::http2::decoder::decode_buffer::{DecodeBuffer, DecodeBufferSubset};
    /// let data = *b"abc";
    /// let mut base = DecodeBuffer::new(&data);
    /// let subset1 = DecodeBufferSubset::new(&mut base, 2);
    /// base.advance_cursor(1);
    /// drop(subset1);
    /// ```
    pub fn advance_cursor(&mut self, amount: usize) {
        debug_assert!(
            amount <= self.remaining(),
            "amount {amount} <= Remaining() {}",
            self.remaining()
        );
        self.cursor += amount;
    }

    pub fn decode_char(&mut self) -> u8 {
        debug_assert!(
            1 <= self.remaining(),
            "1 <= Remaining() {}",
            self.remaining()
        );
        let c = self.buffer[self.cursor];
        self.cursor += 1;
        c
    }

    pub fn decode_uint8(&mut self) -> u8 {
        self.decode_char()
    }

    pub fn decode_uint16(&mut self) -> u16 {
        debug_assert!(
            2 <= self.remaining(),
            "2 <= Remaining() {}",
            self.remaining()
        );
        let b1 = self.decode_uint8();
        let b2 = self.decode_uint8();
        u16::from(b1) << 8 | u16::from(b2)
    }

    pub fn decode_uint24(&mut self) -> u32 {
        debug_assert!(
            3 <= self.remaining(),
            "3 <= Remaining() {}",
            self.remaining()
        );
        let b1 = self.decode_uint8();
        let b2 = self.decode_uint8();
        let b3 = self.decode_uint8();
        u32::from(b1) << 16 | u32::from(b2) << 8 | u32::from(b3)
    }

    /// A 31-bit unsigned integer whose reserved high bit (RFC 9113 §4.1 Frame Format, the R bit) is cleared:
    /// the stream id of a frame header, a WINDOW_UPDATE increment.
    pub fn decode_uint31(&mut self) -> u32 {
        debug_assert!(
            4 <= self.remaining(),
            "4 <= Remaining() {}",
            self.remaining()
        );
        let b1 = self.decode_uint8() & 0x7f;
        let b2 = self.decode_uint8();
        let b3 = self.decode_uint8();
        let b4 = self.decode_uint8();
        u32::from(b1) << 24 | u32::from(b2) << 16 | u32::from(b3) << 8 | u32::from(b4)
    }

    pub fn decode_uint32(&mut self) -> u32 {
        debug_assert!(
            4 <= self.remaining(),
            "4 <= Remaining() {}",
            self.remaining()
        );
        let b1 = self.decode_uint8();
        let b2 = self.decode_uint8();
        let b3 = self.decode_uint8();
        let b4 = self.decode_uint8();
        u32::from(b1) << 24 | u32::from(b2) << 16 | u32::from(b3) << 8 | u32::from(b4)
    }
}

/// A buffer over the next `subset_len` bytes of `base`, or as many as it has; `base` advances by what the
/// subset consumed when the subset is dropped. Subsets nest, and a base can have one after another:
///
/// ```
/// use apiclient_net_stack::quiche::http2::decoder::decode_buffer::{DecodeBuffer, DecodeBufferSubset};
/// let data = *b"abc";
/// let mut base = DecodeBuffer::new(&data);
/// let mut subset1 = DecodeBufferSubset::new(&mut base, 1);
/// subset1.advance_cursor(1);
/// drop(subset1);
/// drop(DecodeBufferSubset::new(&mut base, 1));
/// assert_eq!(base.offset(), 1);
/// ```
pub struct DecodeBufferSubset<'a, 'b> {
    subset: DecodeBuffer<'a>,
    base: &'b mut DecodeBuffer<'a>,
}

impl<'a, 'b> DecodeBufferSubset<'a, 'b> {
    /// The subset holds the base's unique borrow, so a base has one subset at a time, which quiche checks in
    /// debug:
    ///
    /// ```compile_fail
    /// use apiclient_net_stack::quiche::http2::decoder::decode_buffer::{DecodeBuffer, DecodeBufferSubset};
    /// let data = *b"abc";
    /// let mut base = DecodeBuffer::new(&data);
    /// let subset1 = DecodeBufferSubset::new(&mut base, 1);
    /// let subset2 = DecodeBufferSubset::new(&mut base, 1);
    /// drop((subset1, subset2));
    /// ```
    pub fn new(base: &'b mut DecodeBuffer<'a>, subset_len: usize) -> Self {
        let len = base.min_length_remaining(subset_len);
        let subset = DecodeBuffer::new(&base.cursor()[..len]);
        Self { subset, base }
    }
}

impl<'a> Deref for DecodeBufferSubset<'a, '_> {
    type Target = DecodeBuffer<'a>;
    fn deref(&self) -> &DecodeBuffer<'a> {
        &self.subset
    }
}

impl<'a> DerefMut for DecodeBufferSubset<'a, '_> {
    fn deref_mut(&mut self) -> &mut DecodeBuffer<'a> {
        &mut self.subset
    }
}

impl Drop for DecodeBufferSubset<'_, '_> {
    fn drop(&mut self) {
        let offset = self.subset.offset();
        self.base.advance_cursor(offset);
    }
}
