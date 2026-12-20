//! quiche/common/quiche_data_writer.cc at 0b2bc13f: writes fixed-width integers in a chosen byte order, strings
//! and RFC 9000 §16 variable-length integers into a caller's buffer, refusing any write that does not fit.
//! quiche's MoQ varint writers are not ported: nothing in the ported tree writes a MoQ varint.

use super::quiche_endian::{Endianness, QuicheVariableLengthIntegerLength};

/// The largest value a variable-length integer holds.
pub const VAR_INT62_MAX_VALUE: u64 = 0x3fff_ffff_ffff_ffff;

/// A value with a bit under a mask needs at least that encoding's length; one with a bit under the error mask
/// cannot be encoded.
pub const VAR_INT62_ERROR_MASK: u64 = 0xc000_0000_0000_0000;
pub const VAR_INT62_MASK_8_BYTES: u64 = 0x3fff_ffff_c000_0000;
pub const VAR_INT62_MASK_4_BYTES: u64 = 0x0000_0000_3fff_c000;
pub const VAR_INT62_MASK_2_BYTES: u64 = 0x0000_0000_0000_3fc0;

pub struct QuicheDataWriter<'a> {
    /// The whole buffer; its length is the writer's capacity.
    buffer: &'a mut [u8],
    /// How much of the buffer is written.
    length: usize,
    endianness: Endianness,
}

impl<'a> QuicheDataWriter<'a> {
    /// A writer into `buffer` in network byte order.
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self::with_endianness(buffer, Endianness::NetworkByteOrder)
    }

    pub fn with_endianness(buffer: &'a mut [u8], endianness: Endianness) -> Self {
        Self {
            buffer,
            length: 0,
            endianness,
        }
    }

    pub fn length(&self) -> usize {
        self.length
    }

    /// The whole buffer, written or not.
    pub fn data(&self) -> &[u8] {
        self.buffer
    }

    /// The bytes written so far, for rewriting a field written earlier, which quiche does through data().
    pub fn written_mut(&mut self) -> &mut [u8] {
        &mut self.buffer[..self.length]
    }

    pub fn write_uint8(&mut self, value: u8) -> bool {
        self.write_bytes(&[value])
    }

    pub fn write_uint16(&mut self, value: u16) -> bool {
        match self.endianness {
            Endianness::NetworkByteOrder => self.write_bytes(&value.to_be_bytes()),
            Endianness::HostByteOrder => self.write_bytes(&value.to_ne_bytes()),
        }
    }

    pub fn write_uint32(&mut self, value: u32) -> bool {
        match self.endianness {
            Endianness::NetworkByteOrder => self.write_bytes(&value.to_be_bytes()),
            Endianness::HostByteOrder => self.write_bytes(&value.to_ne_bytes()),
        }
    }

    pub fn write_uint64(&mut self, value: u64) -> bool {
        match self.endianness {
            Endianness::NetworkByteOrder => self.write_bytes(&value.to_be_bytes()),
            Endianness::HostByteOrder => self.write_bytes(&value.to_ne_bytes()),
        }
    }

    /// The low `num_bytes` (at most 8) bytes of `value`, in the writer's byte order.
    pub fn write_bytes_to_uint64(&mut self, num_bytes: usize, value: u64) -> bool {
        if num_bytes > 8 {
            return false;
        }
        match self.endianness {
            Endianness::HostByteOrder => {
                let b = value.to_ne_bytes();
                let at = if cfg!(target_endian = "little") {
                    0
                } else {
                    8 - num_bytes
                };
                self.write_bytes(&b[at..at + num_bytes])
            }
            Endianness::NetworkByteOrder => self.write_bytes(&value.to_be_bytes()[8 - num_bytes..]),
        }
    }

    pub fn write_string_piece(&mut self, val: &[u8]) -> bool {
        self.write_bytes(val)
    }

    /// `val` after its 16-bit length; false when it is longer than 65535 bytes.
    pub fn write_string_piece16(&mut self, val: &[u8]) -> bool {
        let Ok(len) = u16::try_from(val.len()) else {
            return false;
        };
        self.write_uint16(len) && self.write_bytes(val)
    }

    pub fn write_bytes(&mut self, data: &[u8]) -> bool {
        let Some(dest) = self.begin_write(data.len()) else {
            return false;
        };
        dest.copy_from_slice(data);
        self.length += data.len();
        true
    }

    pub fn write_repeated_byte(&mut self, byte: u8, count: usize) -> bool {
        let Some(dest) = self.begin_write(count) else {
            return false;
        };
        dest.fill(byte);
        self.length += count;
        true
    }

    /// Fills the rest of the buffer with zeros.
    pub fn write_padding(&mut self) {
        self.buffer[self.length..].fill(0);
        self.length = self.buffer.len();
    }

    pub fn write_padding_bytes(&mut self, count: usize) -> bool {
        self.write_repeated_byte(0x00, count)
    }

    /// A QuicTag, whose four bytes are in host order.
    pub fn write_tag(&mut self, tag: u32) -> bool {
        self.write_bytes(&tag.to_ne_bytes())
    }

    /// RFC 9000 §16 Variable-Length Integer Encoding in the shortest length that holds `value`; false when
    /// `value` exceeds 2^62 - 1 or the encoding does not fit.
    pub fn write_var_int62(&mut self, value: u64) -> bool {
        debug_assert_eq!(self.endianness, Endianness::NetworkByteOrder);
        if value & VAR_INT62_ERROR_MASK != 0 {
            return false;
        }
        let (len, prefix) = if value & VAR_INT62_MASK_8_BYTES != 0 {
            (8, 0xc0)
        } else if value & VAR_INT62_MASK_4_BYTES != 0 {
            (4, 0x80)
        } else if value & VAR_INT62_MASK_2_BYTES != 0 {
            (2, 0x40)
        } else {
            (1, 0x00)
        };
        let Some(dest) = self.begin_write(len) else {
            return false;
        };
        dest.copy_from_slice(&value.to_be_bytes()[8 - len..]);
        dest[0] |= prefix;
        self.increase_length(len);
        true
    }

    /// `value` in exactly `write_length` bytes, which must be at least its shortest encoding.
    pub fn write_var_int62_with_forced_length(
        &mut self,
        value: u64,
        write_length: QuicheVariableLengthIntegerLength,
    ) -> bool {
        debug_assert_eq!(self.endianness, Endianness::NetworkByteOrder);
        if self.remaining() < usize::from(write_length.0) {
            return false;
        }
        let min_length = Self::get_var_int62_len(value);
        debug_assert!(
            write_length >= min_length,
            "Cannot write value {value} with write_length {}",
            write_length.0
        );
        if write_length < min_length {
            return false;
        }
        if write_length == min_length {
            return self.write_var_int62(value);
        }
        // A longer encoding than needed puts zeros between the length bits and the value, whose shortest
        // encoding is shorter than write_length, so it fits the low half of the field.
        match write_length {
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2 => {
                self.write_uint8(0b0100_0000) && self.write_uint8(value as u8)
            }
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_4 => {
                self.write_uint8(0b1000_0000)
                    && self.write_uint8(0)
                    && self.write_uint16(value as u16)
            }
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_8 => {
                self.write_uint8(0b1100_0000)
                    && self.write_uint8(0)
                    && self.write_uint16(0)
                    && self.write_uint32(value as u32)
            }
            _ => {
                debug_assert!(false, "Invalid write_length {}", write_length.0);
                false
            }
        }
    }

    /// `string_piece` after its variable-length-integer length.
    pub fn write_string_piece_var_int62(&mut self, string_piece: &[u8]) -> bool {
        if !self.write_var_int62(string_piece.len() as u64) {
            return false;
        }
        string_piece.is_empty() || self.write_bytes(string_piece)
    }

    /// The shortest encoding's length for `value`; 0 for a value past 2^62 - 1, which is a caller's bug.
    pub fn get_var_int62_len(value: u64) -> QuicheVariableLengthIntegerLength {
        debug_assert!(
            value & VAR_INT62_ERROR_MASK == 0,
            "Attempted to encode a value, {value}, that is too big for VarInt62"
        );
        if value & VAR_INT62_ERROR_MASK != 0 {
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0
        } else if value & VAR_INT62_MASK_8_BYTES != 0 {
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_8
        } else if value & VAR_INT62_MASK_4_BYTES != 0 {
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_4
        } else if value & VAR_INT62_MASK_2_BYTES != 0 {
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2
        } else {
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_1
        }
    }

    /// Skips `length` bytes, leaving them as they are.
    pub fn seek(&mut self, length: usize) -> bool {
        if self.begin_write(length).is_none() {
            return false;
        }
        self.length += length;
        true
    }

    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    pub fn remaining(&self) -> usize {
        self.buffer.len() - self.length
    }

    pub fn debug_string(&self) -> String {
        format!(
            " {{ capacity: {}, length: {} }}",
            self.buffer.len(),
            self.length
        )
    }

    /// The next `length` bytes of the buffer, or None when they do not fit.
    pub(crate) fn begin_write(&mut self, length: usize) -> Option<&mut [u8]> {
        if self.buffer.len() - self.length < length {
            return None;
        }
        debug_assert!(
            u32::try_from(length).is_ok(),
            "a write of {length} bytes is past any packet"
        );
        Some(&mut self.buffer[self.length..self.length + length])
    }

    pub(crate) fn increase_length(&mut self, delta: usize) {
        debug_assert!(
            delta <= self.buffer.len() - self.length,
            "length {} + {delta} past capacity {}",
            self.length,
            self.buffer.len()
        );
        self.length += delta;
    }
}
