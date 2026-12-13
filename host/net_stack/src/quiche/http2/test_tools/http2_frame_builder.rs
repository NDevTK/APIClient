//! quiche/http2/test_tools/http2_frame_builder.cc at 0b2bc13f: builds HTTP/2 frames, or parts of them, from
//! integers, enums and structures, for tests of the decoders.
//!
//! The C++ reports a value an encoder could not have written (a 31-bit field with its high bit set, a zero
//! window increment) as a non-fatal test failure and appends the value anyway. Here each such failure is held
//! by the builder; a test that expects one takes it with `take_failures`, and a builder dropped with failures
//! nobody took fails the test.

use crate::quiche::http2::core::http2_constants::{
    Http2ErrorCode, Http2FrameType, Http2SettingsParameter, stream_id_mask,
};
use crate::quiche::http2::core::http2_structures::{
    Http2AltSvcFields, Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2RstStreamFields, Http2SettingFields,
    Http2Structure, Http2WindowUpdateFields,
};

#[derive(Default)]
pub struct Http2FrameBuilder {
    buffer: Vec<u8>,
    failures: Vec<String>,
}

/// A value the builder appends in its wire encoding: the C++ Append overloads for enums and structures.
pub trait AppendTo {
    fn append_to(&self, fb: &mut Http2FrameBuilder);
}

impl Http2FrameBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A frame header with a payload length of zero, to be set once the payload is appended.
    pub fn with_header(r#type: Http2FrameType, flags: u8, stream_id: u32) -> Self {
        let mut fb = Self::new();
        fb.append_uint24(0);
        fb.append(&r#type);
        fb.append_uint8(flags);
        fb.append_uint31(stream_id);
        fb
    }

    pub fn from_header(v: &Http2FrameHeader) -> Self {
        let mut fb = Self::new();
        fb.append(v);
        fb
    }

    pub fn size(&self) -> usize {
        self.buffer.len()
    }

    pub fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    /// The non-fatal failures recorded since the last call, which the caller now owns.
    pub fn take_failures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.failures)
    }

    fn expect(&mut self, ok: bool, message: String) {
        if !ok {
            self.failures.push(message);
        }
    }

    pub fn append_str(&mut self, s: &[u8]) {
        self.buffer.extend_from_slice(s);
    }

    /// Zeroes for padding; the Pad Length field is not read or written.
    pub fn append_zeroes(&mut self, num_zero_bytes: usize) {
        self.buffer.resize(self.buffer.len() + num_zero_bytes, 0);
    }

    pub fn append_uint8(&mut self, value: u8) {
        self.buffer.push(value);
    }

    pub fn append_uint16(&mut self, value: u16) {
        self.append_str(&value.to_be_bytes());
    }

    /// The low 24 bits; a larger value is a failure, since an encoder has no room for it.
    pub fn append_uint24(&mut self, value: u32) {
        self.expect(
            value == value & 0xff_ffff,
            format!("{value} has bits above the 24th"),
        );
        self.append_str(&value.to_be_bytes()[1..]);
    }

    /// The low 31 bits; a set high bit is a failure and is cleared. AppendUInt32 writes the high bit.
    pub fn append_uint31(&mut self, value: u32) {
        self.expect(
            value == value & stream_id_mask(),
            "High-bit of uint32_t should be clear.".into(),
        );
        self.append_str(&(value & stream_id_mask()).to_be_bytes());
    }

    pub fn append_uint32(&mut self, value: u32) {
        self.append_str(&value.to_be_bytes());
    }

    pub fn append<T: AppendTo + ?Sized>(&mut self, v: &T) {
        v.append_to(self);
    }

    pub fn write_at(&mut self, s: &[u8], offset: usize) {
        assert!(
            offset <= self.buffer.len(),
            "write at {offset} beyond the buffer's {}",
            self.buffer.len()
        );
        let len = offset + s.len();
        if len > self.buffer.len() {
            self.buffer.resize(len, 0);
        }
        self.buffer[offset..len].copy_from_slice(s);
    }

    pub fn write_uint24_at(&mut self, value: u32, offset: usize) {
        assert!(value < 1 << 24, "{value} does not fit 24 bits");
        self.write_at(&value.to_be_bytes()[1..], offset);
    }

    pub fn set_payload_length(&mut self, payload_length: u32) {
        self.write_uint24_at(payload_length, 0);
    }

    /// Sets the payload length to the size of the buffer after the frame header, and returns it.
    pub fn set_payload_length_to_rest(&mut self) -> usize {
        self.expect(
            self.size() >= Http2FrameHeader::ENCODED_SIZE,
            "no room for a frame header".into(),
        );
        let payload_length = self.size() - Http2FrameHeader::ENCODED_SIZE;
        self.set_payload_length(payload_length as u32);
        payload_length
    }
}

impl Drop for Http2FrameBuilder {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(
                self.failures.is_empty(),
                "unexpected frame builder failures: {:?}",
                self.failures
            );
        }
    }
}

impl AppendTo for [u8] {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_str(self);
    }
}

impl AppendTo for Http2ErrorCode {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint32(self.0);
    }
}

impl AppendTo for Http2FrameType {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint8(self.0);
    }
}

impl AppendTo for Http2SettingsParameter {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint16(self.0);
    }
}

impl AppendTo for Http2FrameHeader {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint24(self.payload_length);
        fb.append(&self.r#type);
        fb.append_uint8(self.flags);
        fb.append_uint31(self.stream_id);
    }
}

impl AppendTo for Http2PriorityFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        // The EXCLUSIVE flag is the high bit of the 32-bit stream dependency field.
        let mut tmp = self.stream_dependency & stream_id_mask();
        fb.expect(
            tmp == self.stream_dependency,
            format!("{tmp} == {}", self.stream_dependency),
        );
        if self.is_exclusive {
            tmp |= 0x8000_0000;
        }
        fb.append_uint32(tmp);

        // The weight is in [1, 256] and is encoded as a byte in [0, 255].
        assert!(
            1 <= self.weight && self.weight <= 256,
            "weight {} out of [1, 256]",
            self.weight
        );
        fb.append_uint8((self.weight - 1) as u8);
    }
}

impl AppendTo for Http2RstStreamFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append(&self.error_code);
    }
}

impl AppendTo for Http2SettingFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append(&self.parameter);
        fb.append_uint32(self.value);
    }
}

impl AppendTo for Http2PushPromiseFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint31(self.promised_stream_id);
    }
}

impl AppendTo for Http2PingFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_str(&self.opaque_bytes);
    }
}

impl AppendTo for Http2GoAwayFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint31(self.last_stream_id);
        fb.append(&self.error_code);
    }
}

impl AppendTo for Http2WindowUpdateFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.expect(
            self.window_size_increment != 0,
            "Increment must be non-zero.".into(),
        );
        fb.append_uint31(self.window_size_increment);
    }
}

impl AppendTo for Http2AltSvcFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint16(self.origin_length);
    }
}

impl AppendTo for Http2PriorityUpdateFields {
    fn append_to(&self, fb: &mut Http2FrameBuilder) {
        fb.append_uint31(self.prioritized_stream_id);
    }
}
