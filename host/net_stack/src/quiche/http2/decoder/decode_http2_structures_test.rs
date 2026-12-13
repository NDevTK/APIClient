//! quiche/http2/decoder/decode_http2_structures_test.cc at 0b2bc13f, case for case: each fixed-size structure
//! decoded from literal bytes, and 100 random structures each encoded by Http2FrameBuilder and decoded back.

use super::decode_buffer::DecodeBuffer;
use super::decode_http2_structures::{DoDecode, do_decode};
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::http2_frame_builder::AppendTo;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::http2_structures_test_util::{
    Randomize, serialize_structure,
};

struct StructureDecoderTest<S> {
    random: Http2Random,
    random_decode_count: usize,
    structure: S,
}

impl<S> StructureDecoderTest<S>
where
    S: DoDecode + Randomize + AppendTo + Default + PartialEq + std::fmt::Debug,
{
    fn new() -> Self {
        Self {
            random: Http2Random::new(),
            random_decode_count: 100,
            structure: S::default(),
        }
    }

    /// Decodes the structure at the start of `data` and checks it against `expected`, when given.
    fn decode_leading_structure(&mut self, expected: Option<&S>, data: &[u8]) {
        assert!(S::ENCODED_SIZE <= data.len());
        let mut db = DecodeBuffer::new(data);
        self.structure.randomize(&mut self.random);
        do_decode(&mut self.structure, &mut db);
        assert_eq!(db.offset(), S::ENCODED_SIZE);
        if let Some(expected) = expected {
            assert_eq!(self.structure, *expected);
        }
    }

    /// Encodes `in_s`, decodes the bytes, and checks the decoder produced the same fields.
    fn encode_then_decode(&mut self, in_s: &S) {
        let bytes = serialize_structure(in_s);
        assert_eq!(S::ENCODED_SIZE, bytes.len());
        self.decode_leading_structure(Some(in_s), &bytes);
    }

    fn test_decoding_randomized_structures(&mut self) {
        for _ in 0..self.random_decode_count {
            let mut input = S::default();
            input.randomize(&mut self.random);
            self.encode_then_decode(&input);
        }
    }
}

#[test]
fn frame_header_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2FrameHeader>::new();
    {
        // Realistic input.
        #[rustfmt::skip]
        let data = [
            0x00, 0x00, 0x05,       // Payload length: 5
            0x01,                   // Frame type: HEADERS
            0x08,                   // Flags: PADDED
            0x00, 0x00, 0x00, 0x01, // Stream ID: 1
            0x04,                   // Padding length: 4
            0x00, 0x00, 0x00, 0x00, // Padding bytes
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!(5, t.structure.payload_length);
        assert_eq!(Http2FrameType::HEADERS, t.structure.r#type);
        assert_eq!(Http2FrameFlag::PADDED, t.structure.flags);
        assert_eq!(1, t.structure.stream_id);
    }
    {
        // Unlikely input.
        #[rustfmt::skip]
        let data = [
            0xff, 0xff, 0xff,       // Payload length: uint24 max
            0xff,                   // Frame type: Unknown
            0xff,                   // Flags: Unknown/All
            0xff, 0xff, 0xff, 0xff, // Stream ID: uint31 max, plus R-bit
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!((1 << 24) - 1, t.structure.payload_length);
        assert_eq!(Http2FrameType(255), t.structure.r#type);
        assert_eq!(255, t.structure.flags);
        assert_eq!(0x7FFF_FFFF, t.structure.stream_id);
    }
}

#[test]
fn frame_header_decodes_randomized() {
    StructureDecoderTest::<Http2FrameHeader>::new().test_decoding_randomized_structures();
}

#[test]
fn priority_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2PriorityFields>::new();
    {
        #[rustfmt::skip]
        let data = [
            0x80, 0x00, 0x00, 0x05, // Exclusive (yes) and Dependency (5)
            0xff,                   // Weight: 256 (after adding 1)
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!(5, t.structure.stream_dependency);
        assert_eq!(256, t.structure.weight);
        assert!(t.structure.is_exclusive);
    }
    {
        #[rustfmt::skip]
        let data = [
            0x7f, 0xff, 0xff, 0xff, // Exclusive (no) and Dependency (0x7fffffff)
            0x00,                   // Weight: 1 (after adding 1)
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!(stream_id_mask(), t.structure.stream_dependency);
        assert_eq!(1, t.structure.weight);
        assert!(!t.structure.is_exclusive);
    }
}

#[test]
fn priority_fields_decodes_randomized() {
    StructureDecoderTest::<Http2PriorityFields>::new().test_decoding_randomized_structures();
}

#[test]
fn rst_stream_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2RstStreamFields>::new();
    {
        let data = [0x00, 0x00, 0x00, 0x01]; // Error: PROTOCOL_ERROR
        t.decode_leading_structure(None, &data);
        assert!(t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode::PROTOCOL_ERROR, t.structure.error_code);
    }
    {
        let data = [0xff, 0xff, 0xff, 0xff]; // Error: max uint32 (Unknown error code)
        t.decode_leading_structure(None, &data);
        assert!(!t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode(0xffff_ffff), t.structure.error_code);
    }
}

#[test]
fn rst_stream_fields_decodes_randomized() {
    StructureDecoderTest::<Http2RstStreamFields>::new().test_decoding_randomized_structures();
}

#[test]
fn setting_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2SettingFields>::new();
    {
        #[rustfmt::skip]
        let data = [
            0x00, 0x01,             // Setting: HEADER_TABLE_SIZE
            0x00, 0x00, 0x40, 0x00, // Value: 16K
        ];
        t.decode_leading_structure(None, &data);
        assert!(t.structure.is_supported_parameter());
        assert_eq!(
            Http2SettingsParameter::HEADER_TABLE_SIZE,
            t.structure.parameter
        );
        assert_eq!(1 << 14, t.structure.value);
    }
    {
        #[rustfmt::skip]
        let data = [
            0x00, 0x00,             // Setting: Unknown (0)
            0xff, 0xff, 0xff, 0xff, // Value: max uint32
        ];
        t.decode_leading_structure(None, &data);
        assert!(!t.structure.is_supported_parameter());
        assert_eq!(Http2SettingsParameter(0), t.structure.parameter);
    }
}

#[test]
fn setting_fields_decodes_randomized() {
    StructureDecoderTest::<Http2SettingFields>::new().test_decoding_randomized_structures();
}

#[test]
fn push_promise_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2PushPromiseFields>::new();
    {
        let data = [0x00, 0x01, 0x8a, 0x92]; // Promised Stream ID: 101010
        t.decode_leading_structure(None, &data);
        assert_eq!(101010, t.structure.promised_stream_id);
    }
    {
        // The promised stream id has the reserved R bit set, which the decoder clears.
        let data = [0xff, 0xff, 0xff, 0xff]; // Promised Stream ID: max uint31 and R-bit
        t.decode_leading_structure(None, &data);
        assert_eq!(stream_id_mask(), t.structure.promised_stream_id);
    }
}

#[test]
fn push_promise_fields_decodes_randomized() {
    StructureDecoderTest::<Http2PushPromiseFields>::new().test_decoding_randomized_structures();
}

#[test]
fn ping_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2PingFields>::new();
    {
        // Each byte is different, so a change of order shows.
        let data = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07];
        t.decode_leading_structure(None, &data);
        assert_eq!(data, t.structure.opaque_bytes);
    }
    {
        // All zeros, to show problems handling NULs.
        let data = [0x00; 8];
        t.decode_leading_structure(None, &data);
        assert_eq!(data, t.structure.opaque_bytes);
    }
    {
        let data = [0xff; 8];
        t.decode_leading_structure(None, &data);
        assert_eq!(data, t.structure.opaque_bytes);
    }
}

#[test]
fn ping_fields_decodes_randomized() {
    StructureDecoderTest::<Http2PingFields>::new().test_decoding_randomized_structures();
}

#[test]
fn go_away_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2GoAwayFields>::new();
    {
        #[rustfmt::skip]
        let data = [
            0x00, 0x00, 0x00, 0x00, // Last Stream ID: 0
            0x00, 0x00, 0x00, 0x00, // Error: NO_ERROR (0)
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!(0, t.structure.last_stream_id);
        assert!(t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode::HTTP2_NO_ERROR, t.structure.error_code);
    }
    {
        #[rustfmt::skip]
        let data = [
            0x00, 0x00, 0x00, 0x01, // Last Stream ID: 1
            0x00, 0x00, 0x00, 0x0d, // Error: HTTP_1_1_REQUIRED
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!(1, t.structure.last_stream_id);
        assert!(t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode::HTTP_1_1_REQUIRED, t.structure.error_code);
    }
    {
        #[rustfmt::skip]
        let data = [
            0xff, 0xff, 0xff, 0xff, // Last Stream ID: max uint31 and R-bit
            0xff, 0xff, 0xff, 0xff, // Error: max uint32 (Unknown error code)
        ];
        t.decode_leading_structure(None, &data);
        assert_eq!(stream_id_mask(), t.structure.last_stream_id); // No high-bit.
        assert!(!t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode(0xffff_ffff), t.structure.error_code);
    }
}

#[test]
fn go_away_fields_decodes_randomized() {
    StructureDecoderTest::<Http2GoAwayFields>::new().test_decoding_randomized_structures();
}

#[test]
fn window_update_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2WindowUpdateFields>::new();
    {
        let data = [0x00, 0x01, 0x00, 0x00]; // Window Size Increment: 2 ^ 16
        t.decode_leading_structure(None, &data);
        assert_eq!(1 << 16, t.structure.window_size_increment);
    }
    {
        // The increment must be non-zero, but the invalid zero must decode so that it can be refused.
        let data = [0x00, 0x00, 0x00, 0x00]; // Window Size Increment: 0
        t.decode_leading_structure(None, &data);
        assert_eq!(0, t.structure.window_size_increment);
    }
    {
        // The increment has the reserved R bit set, which the decoder clears.
        let data = [0xff, 0xff, 0xff, 0xff]; // Window Size Increment: max uint31 and R-bit
        t.decode_leading_structure(None, &data);
        assert_eq!(stream_id_mask(), t.structure.window_size_increment);
    }
}

#[test]
fn window_update_fields_decodes_randomized() {
    StructureDecoderTest::<Http2WindowUpdateFields>::new().test_decoding_randomized_structures();
}

#[test]
fn alt_svc_fields_decodes_literal() {
    let mut t = StructureDecoderTest::<Http2AltSvcFields>::new();
    {
        let data = [0x00, 0x00]; // Origin Length: 0
        t.decode_leading_structure(None, &data);
        assert_eq!(0, t.structure.origin_length);
    }
    {
        let data = [0x00, 0x14]; // Origin Length: 20
        t.decode_leading_structure(None, &data);
        assert_eq!(20, t.structure.origin_length);
    }
    {
        let data = [0xff, 0xff]; // Origin Length: uint16 max
        t.decode_leading_structure(None, &data);
        assert_eq!(65535, t.structure.origin_length);
    }
}

#[test]
fn alt_svc_fields_decodes_randomized() {
    StructureDecoderTest::<Http2AltSvcFields>::new().test_decoding_randomized_structures();
}
