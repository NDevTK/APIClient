//! quiche/http2/core/spdy_frame_builder.cc at 0b2bc13f: writes frame headers (RFC 9113 §4.1 Frame Format) and
//! big-endian fields into a buffer of a size fixed at construction, which may hold several frames.
//!
//! quiche's builder can also write into a ZeroCopyOutputBuffer; that mode is not ported, since only SpdyFramer's
//! ZeroCopyOutputBuffer overloads use it and net/spdy calls none of them.

use super::spdy_bitmasks::{LENGTH_MASK, STREAM_ID_MASK};
use super::spdy_protocol::{
    DATA_FRAME_MINIMUM_SIZE, FRAME_HEADER_SIZE, MAX_FRAME_SIZE_LIMIT, SPDY_MAX_FRAME_SIZE_LIMIT,
    SpdyFrameType, SpdySerializedFrame, SpdyStreamId, is_defined_frame_type, serialize_frame_type,
};

pub struct SpdyFrameBuilder {
    /// The buffer, `capacity` octets; frames are written from its start.
    buffer: Vec<u8>,
    capacity: usize,
    /// The length of the latest frame.
    length: usize,
    /// Where the latest frame begins.
    offset: usize,
}

impl SpdyFrameBuilder {
    /// A builder whose frames total at most `size` octets.
    pub fn new(size: usize) -> Self {
        Self {
            buffer: vec![0; size],
            capacity: size,
            length: 0,
            offset: 0,
        }
    }

    /// The size of everything written, which may be several frames.
    pub fn length(&self) -> usize {
        self.offset + self.length
    }

    /// Counts `length` more octets, written through the writable buffer, into the latest frame.
    pub fn seek(&mut self, length: usize) -> bool {
        if !self.can_write(length) {
            return false;
        }
        self.length += length;
        true
    }

    /// Starts a frame of the defined type `frame_type` whose Length field is the rest of the capacity. Each
    /// frame but the last is started with an explicit length.
    pub fn begin_new_frame(
        &mut self,
        frame_type: SpdyFrameType,
        flags: u8,
        stream_id: SpdyStreamId,
    ) -> bool {
        let raw_frame_type = serialize_frame_type(frame_type);
        debug_assert!(
            is_defined_frame_type(raw_frame_type),
            "frame type {raw_frame_type:#x} is not defined"
        );
        debug_assert_eq!(
            stream_id & !STREAM_ID_MASK,
            0,
            "stream id {stream_id:#x} has the reserved bit"
        );
        debug_assert_eq!(
            self.length, 0,
            "a frame is begun after an unfinished one without a length"
        );
        if self.length > 0 {
            self.offset += self.length;
            self.length = 0;
        }
        let mut success = true;
        success &= self.write_uint24((self.capacity - self.offset - FRAME_HEADER_SIZE) as u32);
        success &= self.write_uint8(raw_frame_type);
        success &= self.write_uint8(flags);
        success &= self.write_uint32(stream_id);
        debug_assert_eq!(self.length, DATA_FRAME_MINIMUM_SIZE);
        success
    }

    /// Starts a frame of the defined type `frame_type` with `length` in its Length field.
    pub fn begin_new_frame_with_length(
        &mut self,
        frame_type: SpdyFrameType,
        flags: u8,
        stream_id: SpdyStreamId,
        length: usize,
    ) -> bool {
        let raw_frame_type = serialize_frame_type(frame_type);
        debug_assert!(
            is_defined_frame_type(raw_frame_type),
            "frame type {raw_frame_type:#x} is not defined"
        );
        debug_assert_eq!(
            stream_id & !STREAM_ID_MASK,
            0,
            "stream id {stream_id:#x} has the reserved bit"
        );
        debug_assert!(
            length <= SPDY_MAX_FRAME_SIZE_LIMIT as usize,
            "Frame length {length} is longer than frame size limit."
        );
        self.begin_new_frame_internal(raw_frame_type, flags, stream_id, length)
    }

    /// Starts a frame of any type octet, defined or not, with `length` in its Length field.
    pub fn begin_new_unchecked_frame(
        &mut self,
        raw_frame_type: u8,
        flags: u8,
        stream_id: SpdyStreamId,
        length: usize,
    ) -> bool {
        self.begin_new_frame_internal(raw_frame_type, flags, stream_id, length)
    }

    fn begin_new_frame_internal(
        &mut self,
        raw_frame_type: u8,
        flags: u8,
        stream_id: SpdyStreamId,
        length: usize,
    ) -> bool {
        debug_assert_eq!(
            length & !(LENGTH_MASK as usize),
            0,
            "length {length:#x} exceeds 24 bits"
        );
        self.offset += self.length;
        self.length = 0;
        let mut success = true;
        success &= self.write_uint24(length as u32);
        success &= self.write_uint8(raw_frame_type);
        success &= self.write_uint8(flags);
        success &= self.write_uint32(stream_id);
        debug_assert_eq!(self.length, DATA_FRAME_MINIMUM_SIZE);
        success
    }

    /// Takes what was written as one serialized frame, leaving the builder empty.
    pub fn take(&mut self) -> SpdySerializedFrame {
        debug_assert!(
            self.length <= MAX_FRAME_SIZE_LIMIT,
            "Frame length {} is longer than the maximum possible allowed length.",
            self.length
        );
        let mut buffer = std::mem::take(&mut self.buffer);
        buffer.truncate(self.length());
        self.capacity = 0;
        self.length = 0;
        self.offset = 0;
        SpdySerializedFrame::new(buffer)
    }

    pub fn write_uint8(&mut self, value: u8) -> bool {
        self.write_bytes(&[value])
    }

    pub fn write_uint16(&mut self, value: u16) -> bool {
        self.write_bytes(&value.to_be_bytes())
    }

    /// Writes the low 24 bits of `value`.
    pub fn write_uint24(&mut self, value: u32) -> bool {
        self.write_bytes(&value.to_be_bytes()[1..])
    }

    pub fn write_uint32(&mut self, value: u32) -> bool {
        self.write_bytes(&value.to_be_bytes())
    }

    pub fn write_uint64(&mut self, value: u64) -> bool {
        self.write_uint32((value >> 32) as u32) && self.write_uint32(value as u32)
    }

    pub fn write_bytes(&mut self, data: &[u8]) -> bool {
        let Some(dest) = self.get_writable_buffer(data.len()) else {
            return false;
        };
        dest.copy_from_slice(data);
        self.seek(data.len())
    }

    /// The next `length` octets of the latest frame, for writing in place and then seek(); None when they do
    /// not fit.
    fn get_writable_buffer(&mut self, length: usize) -> Option<&mut [u8]> {
        if !self.can_write(length) {
            return None;
        }
        let at = self.offset + self.length;
        Some(&mut self.buffer[at..at + length])
    }

    /// Whether `length` more octets fit: a frame's 24-bit Length field bounds any one write, and the capacity
    /// bounds all of them. Running past the capacity is a bug in the caller, which sized the builder.
    fn can_write(&self, length: usize) -> bool {
        if length > LENGTH_MASK as usize {
            debug_assert!(
                false,
                "a write of {length} octets exceeds a frame's 24-bit length"
            );
            return false;
        }
        let used = self.offset + self.length;
        if used + length > self.capacity {
            debug_assert!(
                false,
                "Requested: {length} capacity: {} used: {used}",
                self.capacity
            );
            return false;
        }
        true
    }
}

/// SpdyFrameBuilderPeer's call.
#[cfg(test)]
impl SpdyFrameBuilder {
    pub(crate) fn peer_get_writable_buffer(&mut self, length: usize) -> Option<&mut [u8]> {
        self.get_writable_buffer(length)
    }
}
