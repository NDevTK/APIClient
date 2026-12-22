//! quiche/http2/hpack/hpack_output_stream.cc at ac027f30: the bit-level writer an HPACK block is encoded into.
//! Every public method but append_bits leaves the buffer ending on a byte boundary.

use super::hpack_constants::HpackPrefix;

#[derive(Default)]
pub struct HpackOutputStream {
    buffer: Vec<u8>,
    /// 0 when the buffer ends on a byte boundary; else the number of bits used in the last byte, below 8.
    bit_offset: usize,
}

impl HpackOutputStream {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends the low `bit_size` bits of `bits`, most significant first. `bit_size` is 1 to 8, and `bits` has
    /// no other bit set.
    pub fn append_bits(&mut self, bits: u8, bit_size: usize) {
        debug_assert!(bit_size > 0, "bit_size is {bit_size}");
        debug_assert!(bit_size <= 8, "bit_size is {bit_size}");
        debug_assert_eq!(
            u32::from(bits) >> bit_size,
            0,
            "bits {bits:#x} exceed bit_size {bit_size}"
        );
        let new_bit_offset = self.bit_offset + bit_size;
        if self.bit_offset == 0 {
            self.buffer.push(bits << (8 - bit_size));
        } else if new_bit_offset <= 8 {
            // The bits fit in the rest of the last byte.
            *self.buffer.last_mut().unwrap() |= bits << (8 - new_bit_offset);
        } else {
            // The bits cross into a new byte.
            *self.buffer.last_mut().unwrap() |= bits >> (new_bit_offset - 8);
            self.buffer.push(bits << (16 - new_bit_offset));
        }
        self.bit_offset = new_bit_offset % 8;
    }

    pub fn append_prefix(&mut self, prefix: HpackPrefix) {
        self.append_bits(prefix.bits, prefix.bit_size);
    }

    pub fn append_bytes(&mut self, buffer: &[u8]) {
        debug_assert_eq!(self.bit_offset, 0);
        self.buffer.extend_from_slice(buffer);
    }

    /// Appends `i` as an integer (RFC 7541 §5.1 Integer Representation) whose prefix is the rest of the last
    /// byte, or a whole byte when the buffer ends on a byte boundary. Leaves the buffer on a byte boundary.
    pub fn append_uint32(&mut self, mut i: u32) {
        let n = 8 - self.bit_offset;
        let max_first_byte = ((1u32 << n) - 1) as u8;
        if i < u32::from(max_first_byte) {
            self.append_bits(i as u8, n);
        } else {
            self.append_bits(max_first_byte, n);
            i -= u32::from(max_first_byte);
            while (i & !0x7f) != 0 {
                self.buffer.push(((i & 0x7f) | 0x80) as u8);
                i >>= 7;
            }
            self.append_bits(i as u8, 8);
        }
        debug_assert_eq!(self.bit_offset, 0);
    }

    /// The buffer, for appending bytes directly; it ends on a byte boundary.
    pub fn mutable_string(&mut self) -> &mut Vec<u8> {
        debug_assert_eq!(self.bit_offset, 0);
        &mut self.buffer
    }

    /// Takes the buffer, leaving the stream empty.
    pub fn take_string(&mut self) -> Vec<u8> {
        debug_assert_eq!(self.bit_offset, 0);
        self.bit_offset = 0;
        std::mem::take(&mut self.buffer)
    }

    /// Takes up to `max_size` bytes of the buffer, leaving the rest in the stream.
    pub fn bounded_take_string(&mut self, max_size: usize) -> Vec<u8> {
        if self.buffer.len() > max_size {
            let overflow = self.buffer.split_off(max_size);
            std::mem::replace(&mut self.buffer, overflow)
        } else {
            self.take_string()
        }
    }

    /// The buffer's size in bytes.
    pub fn size(&self) -> usize {
        self.buffer.len()
    }
}
