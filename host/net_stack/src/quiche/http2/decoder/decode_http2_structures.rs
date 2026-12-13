//! quiche/http2/decoder/decode_http2_structures.cc at 0b2bc13f: DoDecode for each fixed-size structure of
//! core/http2_structures, reading its whole encoding and advancing the buffer by its encoded size.
//!
//! The buffer must hold the whole structure (`b.remaining() >= ENCODED_SIZE`); Http2StructureDecoder is what
//! gathers a structure split across buffers. A reserved high bit (RFC 9113 §4.1 Frame Format) is cleared, and
//! the EXCLUSIVE bit of a stream dependency (§6.3 PRIORITY) becomes its own field.

use super::decode_buffer::DecodeBuffer;
use crate::quiche::http2::core::http2_constants::{
    Http2ErrorCode, Http2FrameType, Http2SettingsParameter, stream_id_mask,
};
use crate::quiche::http2::core::http2_structures::{
    Http2AltSvcFields, Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2RstStreamFields, Http2SettingFields,
    Http2Structure, Http2WindowUpdateFields,
};

pub trait DoDecode: Http2Structure {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>);
}

/// DoDecode(out, b): decodes `out` from the start of `b`.
pub fn do_decode<S: DoDecode>(out: &mut S, b: &mut DecodeBuffer<'_>) {
    debug_assert!(
        S::ENCODED_SIZE <= b.remaining(),
        "EncodedSize() {} <= b->Remaining() {}",
        S::ENCODED_SIZE,
        b.remaining()
    );
    out.do_decode(b);
}

impl DoDecode for Http2FrameHeader {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.payload_length = b.decode_uint24();
        self.r#type = Http2FrameType(b.decode_uint8());
        self.flags = b.decode_uint8();
        self.stream_id = b.decode_uint31();
    }
}

impl DoDecode for Http2PriorityFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        let stream_id_and_flag = b.decode_uint32();
        self.stream_dependency = stream_id_and_flag & stream_id_mask();
        self.is_exclusive = self.stream_dependency != stream_id_and_flag;
        // The octet holds the weight minus one, so 255 decodes as 256.
        self.weight = u32::from(b.decode_uint8()) + 1;
    }
}

impl DoDecode for Http2RstStreamFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.error_code = Http2ErrorCode(b.decode_uint32());
    }
}

impl DoDecode for Http2SettingFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.parameter = Http2SettingsParameter(b.decode_uint16());
        self.value = b.decode_uint32();
    }
}

impl DoDecode for Http2PushPromiseFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.promised_stream_id = b.decode_uint31();
    }
}

impl DoDecode for Http2PingFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.opaque_bytes
            .copy_from_slice(&b.cursor()[..Self::ENCODED_SIZE]);
        b.advance_cursor(Self::ENCODED_SIZE);
    }
}

impl DoDecode for Http2GoAwayFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.last_stream_id = b.decode_uint31();
        self.error_code = Http2ErrorCode(b.decode_uint32());
    }
}

impl DoDecode for Http2WindowUpdateFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.window_size_increment = b.decode_uint31();
    }
}

impl DoDecode for Http2PriorityUpdateFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.prioritized_stream_id = b.decode_uint31();
    }
}

impl DoDecode for Http2AltSvcFields {
    fn do_decode(&mut self, b: &mut DecodeBuffer<'_>) {
        self.origin_length = b.decode_uint16();
    }
}
