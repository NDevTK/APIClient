//! quiche/http2/decoder/http2_structure_decoder_test.cc at ac027f30, case for case: each structure decoded from
//! literal bytes and from 100 random encodings, at every cut RandomDecoderTest makes, through
//! Http2StructureDecoder's start and resume. A negative control checks that a wrong expectation fails.

use std::fmt::Debug;

use super::decode_buffer::DecodeBuffer;
use super::decode_http2_structures::DoDecode;
use super::decode_status::DecodeStatus;
use super::http2_structure_decoder::Http2StructureDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::http2_frame_builder::AppendTo;
use crate::quiche::http2::test_tools::http2_structures_test_util::{
    Randomize, serialize_structure,
};
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, Validator, validate_done_and_offset,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq, http2_verify_le, http2_verify_lt,
    http2_verify_success,
};

const MAY_RETURN_ZERO_ON_FIRST: bool = false;

trait TestStructure: DoDecode + Randomize + AppendTo + PartialEq + Debug + Clone {}
impl<S: DoDecode + Randomize + AppendTo + PartialEq + Debug + Clone> TestStructure for S {}

struct Http2StructureDecoderTest<S: TestStructure> {
    base: RandomDecoderTestBase,
    structure: S,
    structure_decoder: Http2StructureDecoder,
    fast_decode_count: usize,
    slow_decode_count: usize,
    incomplete_start_count: usize,
    incomplete_resume_count: usize,
}

impl<S: TestStructure> RandomDecoderTest for Http2StructureDecoderTest<S> {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        // A fresh structure each time, so each decoding is seen to decode it.
        self.structure = S::default();
        let old_remaining = b.remaining();
        if self.structure_decoder.start(&mut self.structure, b) {
            assert_eq!(old_remaining - S::ENCODED_SIZE, b.remaining());
            self.fast_decode_count += 1;
            DecodeStatus::DecodeDone
        } else {
            assert!((self.structure_decoder.offset() as usize) < S::ENCODED_SIZE);
            assert_eq!(0, b.remaining());
            assert_eq!(
                old_remaining - self.structure_decoder.offset() as usize,
                b.remaining()
            );
            self.incomplete_start_count += 1;
            DecodeStatus::DecodeInProgress
        }
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let old_offset = self.structure_decoder.offset() as usize;
        assert!(old_offset < S::ENCODED_SIZE);
        let avail = b.remaining();
        if self.structure_decoder.resume(&mut self.structure, b) {
            assert!(S::ENCODED_SIZE <= old_offset + avail);
            assert_eq!(b.remaining(), avail - (S::ENCODED_SIZE - old_offset));
            self.slow_decode_count += 1;
            DecodeStatus::DecodeDone
        } else {
            assert!((self.structure_decoder.offset() as usize) < S::ENCODED_SIZE);
            assert_eq!(0, b.remaining());
            assert!(S::ENCODED_SIZE > old_offset + avail);
            self.incomplete_resume_count += 1;
            DecodeStatus::DecodeInProgress
        }
    }
}

impl<S: TestStructure> Http2StructureDecoderTest<S> {
    fn new() -> Self {
        Self {
            // If a test adds data after the structure, decoding stops at the structure's end.
            base: RandomDecoderTestBase {
                stop_decode_on_done: true,
                ..Default::default()
            },
            structure: S::default(),
            structure_decoder: Http2StructureDecoder::default(),
            fast_decode_count: 0,
            slow_decode_count: 0,
            incomplete_start_count: 0,
            incomplete_resume_count: 0,
        }
    }

    /// Decodes the structure at the start of `data` at every cut, checking it against `expected` if given.
    fn decode_leading_structure(&mut self, expected: Option<&S>, data: &[u8]) -> AssertionResult {
        http2_verify_le!(S::ENCODED_SIZE, data.len());
        let mut original = DecodeBuffer::new(data);

        let inner: Option<Validator<'_, Self>> = expected.map(|expected| -> Validator<'_, Self> {
            Box::new(move |t, _, _| {
                http2_verify_eq!(*expected, t.structure);
                Ok(())
            })
        });
        // Before that, decoding is done and has consumed exactly the structure.
        let validator = validate_done_and_offset(S::ENCODED_SIZE, inner);

        self.fast_decode_count = 0;
        self.slow_decode_count = 0;
        self.incomplete_start_count = 0;
        self.incomplete_resume_count = 0;
        http2_verify_success!(self.decode_and_validate_several_ways(
            &mut original,
            MAY_RETURN_ZERO_ON_FIRST,
            &validator
        ));
        http2_verify_eq!(S::ENCODED_SIZE, self.structure_decoder.offset() as usize);
        http2_verify_eq!(S::ENCODED_SIZE, original.offset());
        http2_verify_lt!(0, self.fast_decode_count);
        http2_verify_lt!(0, self.slow_decode_count);
        http2_verify_lt!(0, self.incomplete_start_count);

        // quiche checks only that the count is at least zero here.
        if S::ENCODED_SIZE < 2 {
            http2_verify_eq!(0, self.incomplete_resume_count);
        }
        if let Some(expected) = expected {
            http2_verify_eq!(*expected, self.structure);
        }
        Ok(())
    }

    /// Encodes `in_s`, then decodes the bytes and checks the decoder produced the same fields.
    fn encode_then_decode(&mut self, in_s: &S) -> AssertionResult {
        let bytes = serialize_structure(in_s);
        http2_verify_eq!(S::ENCODED_SIZE, bytes.len());
        self.decode_leading_structure(Some(in_s), &bytes)
    }

    fn test_decoding_randomized_structures(&mut self, count: usize) -> AssertionResult {
        for _ in 0..count {
            let mut input = S::default();
            input.randomize(self.random());
            http2_verify_success!(self.encode_then_decode(&input));
        }
        Ok(())
    }
}

fn decodes_randomized<S: TestStructure>() {
    expect_success(Http2StructureDecoderTest::<S>::new().test_decoding_randomized_structures(100));
}

#[test]
fn http2_frame_header_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2FrameHeader>::new();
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
        expect_success(t.decode_leading_structure(None, &data));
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
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!((1 << 24) - 1, t.structure.payload_length);
        assert_eq!(Http2FrameType(255), t.structure.r#type);
        assert_eq!(255, t.structure.flags);
        assert_eq!(0x7FFF_FFFF, t.structure.stream_id);
    }
}

#[test]
fn http2_frame_header_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2FrameHeader>();
}

#[test]
fn http2_priority_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2PriorityFields>::new();
    {
        let data = [0x80, 0x00, 0x00, 0x05, 0xff]; // Exclusive (yes) and Dependency (5); Weight: 256
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(5, t.structure.stream_dependency);
        assert_eq!(256, t.structure.weight);
        assert!(t.structure.is_exclusive);
    }
    {
        let data = [0x7f, 0xff, 0xff, 0xff, 0x00]; // Excl. (no) and Dependency (uint31 max); Weight: 1
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(stream_id_mask(), t.structure.stream_dependency);
        assert_eq!(1, t.structure.weight);
        assert!(!t.structure.is_exclusive);
    }
}

#[test]
fn http2_priority_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2PriorityFields>();
}

#[test]
fn http2_rst_stream_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2RstStreamFields>::new();
    {
        let data = [0x00, 0x00, 0x00, 0x01]; // Error: PROTOCOL_ERROR
        expect_success(t.decode_leading_structure(None, &data));
        assert!(t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode::PROTOCOL_ERROR, t.structure.error_code);
    }
    {
        let data = [0xff, 0xff, 0xff, 0xff]; // Error: max uint32 (Unknown error code)
        expect_success(t.decode_leading_structure(None, &data));
        assert!(!t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode(0xffff_ffff), t.structure.error_code);
    }
}

#[test]
fn http2_rst_stream_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2RstStreamFields>();
}

#[test]
fn http2_setting_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2SettingFields>::new();
    {
        let data = [0x00, 0x01, 0x00, 0x00, 0x40, 0x00]; // Setting: HEADER_TABLE_SIZE; Value: 16K
        expect_success(t.decode_leading_structure(None, &data));
        assert!(t.structure.is_supported_parameter());
        assert_eq!(
            Http2SettingsParameter::HEADER_TABLE_SIZE,
            t.structure.parameter
        );
        assert_eq!(1 << 14, t.structure.value);
    }
    {
        let data = [0x00, 0x00, 0xff, 0xff, 0xff, 0xff]; // Setting: Unknown (0); Value: max uint32
        expect_success(t.decode_leading_structure(None, &data));
        assert!(!t.structure.is_supported_parameter());
        assert_eq!(Http2SettingsParameter(0), t.structure.parameter);
    }
}

#[test]
fn http2_setting_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2SettingFields>();
}

#[test]
fn http2_push_promise_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2PushPromiseFields>::new();
    {
        let data = [0x00, 0x01, 0x8a, 0x92]; // Promised Stream ID: 101010
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(101010, t.structure.promised_stream_id);
    }
    {
        // The R-bit is set, and the decoder clears it.
        let data = [0xff, 0xff, 0xff, 0xff]; // Promised Stream ID: max uint31 and R-bit
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(stream_id_mask(), t.structure.promised_stream_id);
    }
}

#[test]
fn http2_push_promise_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2PushPromiseFields>();
}

#[test]
fn http2_ping_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2PingFields>::new();
    // Each byte differs, so a change of order shows; all zeros shows NUL handling; then all 0xff.
    for data in [
        [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07],
        [0x00; 8],
        [0xff; 8],
    ] {
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(data, t.structure.opaque_bytes);
    }
}

#[test]
fn http2_ping_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2PingFields>();
}

#[test]
fn http2_go_away_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2GoAwayFields>::new();
    {
        let data = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]; // Last Stream ID: 0; Error: NO_ERROR
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(0, t.structure.last_stream_id);
        assert!(t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode::HTTP2_NO_ERROR, t.structure.error_code);
    }
    {
        let data = [0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x0d]; // Last: 1; Error: HTTP_1_1_REQUIRED
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(1, t.structure.last_stream_id);
        assert!(t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode::HTTP_1_1_REQUIRED, t.structure.error_code);
    }
    {
        let data = [0xff; 8]; // Last Stream ID: max uint31 and R-bit; Error: max uint32 (Unknown)
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(stream_id_mask(), t.structure.last_stream_id); // No high-bit.
        assert!(!t.structure.is_supported_error_code());
        assert_eq!(Http2ErrorCode(0xffff_ffff), t.structure.error_code);
    }
}

#[test]
fn http2_go_away_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2GoAwayFields>();
}

#[test]
fn http2_window_update_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2WindowUpdateFields>::new();
    {
        let data = [0x00, 0x01, 0x00, 0x00]; // Window Size Increment: 2 ^ 16
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(1 << 16, t.structure.window_size_increment);
    }
    {
        // A zero increment is invalid, and must decode so that it can be refused.
        let data = [0x00, 0x00, 0x00, 0x00];
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(0, t.structure.window_size_increment);
    }
    {
        // The R-bit is set, and the decoder clears it.
        let data = [0xff, 0xff, 0xff, 0xff];
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(stream_id_mask(), t.structure.window_size_increment);
    }
}

#[test]
fn http2_window_update_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2WindowUpdateFields>();
}

#[test]
fn http2_alt_svc_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderTest::<Http2AltSvcFields>::new();
    for (data, origin_length) in [([0x00, 0x00], 0), ([0x00, 0x14], 20), ([0xff, 0xff], 65535)] {
        expect_success(t.decode_leading_structure(None, &data));
        assert_eq!(origin_length, t.structure.origin_length);
    }
}

#[test]
fn http2_alt_svc_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2AltSvcFields>();
}

/// Negative control: an expectation that differs from the bytes fails the validation.
#[test]
fn wrong_expectation_fails() {
    let mut t = Http2StructureDecoderTest::<Http2WindowUpdateFields>::new();
    let expected = Http2WindowUpdateFields {
        window_size_increment: 2,
    };
    assert!(
        t.decode_leading_structure(Some(&expected), &[0, 0, 0, 1])
            .is_err()
    );
    expect_success(t.decode_leading_structure(Some(&expected), &[0, 0, 0, 2]));
}
