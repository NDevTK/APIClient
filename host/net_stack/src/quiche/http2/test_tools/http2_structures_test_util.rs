//! quiche/http2/test_tools/http2_structures_test_util.cc at ac027f30: SerializeStructure; Randomize, which sets
//! a structure's fields to random values an encoder could write (a 24-bit field has only its low 24 bits set);
//! and predicates over a frame header's type and flags. FrameHasPriority and FrameCanHavePayload are ported with
//! their first user.

use super::http2_constants_test_util::invalid_flag_mask_for_frame_type;
use super::http2_frame_builder::{AppendTo, Http2FrameBuilder};
use super::http2_random::Http2Random;
use crate::quiche::http2::core::http2_constants::{
    Http2ErrorCode, Http2FrameType, Http2SettingsParameter, stream_id_mask,
};
use crate::quiche::http2::core::http2_structures::{
    Http2AltSvcFields, Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2RstStreamFields, Http2SettingFields,
    Http2Structure, Http2WindowUpdateFields,
};

pub fn serialize_structure<S: Http2Structure + AppendTo>(s: &S) -> Vec<u8> {
    let mut fb = Http2FrameBuilder::new();
    fb.append(s);
    assert_eq!(S::ENCODED_SIZE, fb.size());
    fb.buffer().to_vec()
}

pub trait Randomize {
    fn randomize(&mut self, rng: &mut Http2Random);
}

impl Randomize for Http2FrameHeader {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.payload_length = rng.rand32() & 0xff_ffff;
        self.r#type = Http2FrameType(rng.rand8());
        self.flags = rng.rand8();
        self.stream_id = rng.rand32() & stream_id_mask();
    }
}

impl Randomize for Http2PriorityFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.stream_dependency = rng.rand32() & stream_id_mask();
        self.weight = u32::from(rng.rand8()) + 1;
        self.is_exclusive = rng.one_in(2);
    }
}

impl Randomize for Http2RstStreamFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.error_code = Http2ErrorCode(rng.rand32());
    }
}

impl Randomize for Http2SettingFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.parameter = Http2SettingsParameter(rng.rand16());
        self.value = rng.rand32();
    }
}

impl Randomize for Http2PushPromiseFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.promised_stream_id = rng.rand32() & stream_id_mask();
    }
}

impl Randomize for Http2PingFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        for b in &mut self.opaque_bytes {
            *b = rng.rand8();
        }
    }
}

impl Randomize for Http2GoAwayFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.last_stream_id = rng.rand32() & stream_id_mask();
        self.error_code = Http2ErrorCode(rng.rand32());
    }
}

impl Randomize for Http2WindowUpdateFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.window_size_increment = rng.rand32() & 0x7fff_ffff;
    }
}

impl Randomize for Http2AltSvcFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.origin_length = rng.rand16();
    }
}

impl Randomize for Http2PriorityUpdateFields {
    fn randomize(&mut self, rng: &mut Http2Random) {
        self.prioritized_stream_id = rng.rand32() & stream_id_mask();
    }
}

/// Clears the flags the header's frame type does not define, as the frame decoder does before its payload
/// decoders see the header.
pub fn scrub_flags_of_header(header: &mut Http2FrameHeader) {
    let invalid_mask = invalid_flag_mask_for_frame_type(header.r#type);
    header.retain_flags(!invalid_mask);
}

pub fn frame_is_padded(header: &Http2FrameHeader) -> bool {
    match header.r#type {
        Http2FrameType::DATA | Http2FrameType::HEADERS | Http2FrameType::PUSH_PROMISE => {
            header.is_padded()
        }
        _ => false,
    }
}

pub fn frame_can_have_hpack_payload(header: &Http2FrameHeader) -> bool {
    matches!(
        header.r#type,
        Http2FrameType::HEADERS | Http2FrameType::PUSH_PROMISE | Http2FrameType::CONTINUATION
    )
}
