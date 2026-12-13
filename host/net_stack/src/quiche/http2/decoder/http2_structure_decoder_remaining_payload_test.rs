//! quiche/http2/decoder/http2_structure_decoder_remaining_payload_test.cc at 0b2bc13f, case for case: each
//! structure decoded through the remaining-payload start and resume, with the payload left at every size from
//! none to one more than the structure, at every cut RandomDecoderTest makes, from literal bytes and from 100
//! random encodings (quiche's random_decode_count flag default). The decoder's state is randomized before each
//! decoding, so a decoding that depends on an earlier one shows. A negative control checks that a wrong
//! expectation fails.

use std::fmt::Debug;

use super::decode_buffer::DecodeBuffer;
use super::decode_http2_structures::DoDecode;
use super::decode_status::DecodeStatus;
use super::http2_structure_decoder::Http2StructureDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::http2_frame_builder::AppendTo;
use crate::quiche::http2::test_tools::http2_structure_decoder_test_util;
use crate::quiche::http2::test_tools::http2_structures_test_util::{
    Randomize, serialize_structure,
};
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, Validator, validate_done_and_offset_no_arg,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq, http2_verify_gt, http2_verify_le,
    http2_verify_lt, http2_verify_success,
};

const RANDOM_DECODE_COUNT: usize = 100;

trait TestStructure: DoDecode + Randomize + AppendTo + PartialEq + Debug + Clone {}
impl<S: DoDecode + Randomize + AppendTo + PartialEq + Debug + Clone> TestStructure for S {}

struct Http2StructureDecoderRemainingPayloadTest<S: TestStructure> {
    base: RandomDecoderTestBase,
    structure: S,
    structure_decoder: Http2StructureDecoder,
    fast_decode_count: usize,
    slow_decode_count: usize,
    incomplete_start_count: usize,
    incomplete_resume_count: usize,
    error_start_count: usize,
    error_resume_count: usize,
    remaining_payload: u32,
    remaining_payload_at_start: u32,
}

impl<S: TestStructure> RandomDecoderTest for Http2StructureDecoderRemainingPayloadTest<S> {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        // A fresh structure, and a decoder whose state is random, so each decoding stands alone.
        self.structure = S::default();
        http2_structure_decoder_test_util::randomize(
            &mut self.structure_decoder,
            &mut self.base.random,
        );

        let avail = b.remaining();
        self.remaining_payload = self.remaining_payload_at_start;
        let status = self.structure_decoder.start_with_remaining_payload(
            &mut self.structure,
            b,
            &mut self.remaining_payload,
        );

        let consumed_payload = (self.remaining_payload_at_start - self.remaining_payload) as usize;
        let consumed_input = avail - b.remaining();
        assert_eq!(consumed_payload, consumed_input);

        match status {
            DecodeStatus::DecodeDone => {
                assert_eq!(consumed_payload, S::ENCODED_SIZE);
                self.fast_decode_count += 1;
            }
            DecodeStatus::DecodeInProgress => {
                assert!(avail < S::ENCODED_SIZE);
                assert_eq!(0, b.remaining());
                assert_eq!(avail, self.structure_decoder.offset() as usize);
                assert!(self.remaining_payload > 0);
                self.incomplete_start_count += 1;
            }
            DecodeStatus::DecodeError => {
                assert_eq!(self.remaining_payload, 0);
                self.error_start_count += 1;
            }
        }
        status
    }

    fn resume_decoding(&mut self, b: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let old_offset = self.structure_decoder.offset() as usize;
        assert!(old_offset < S::ENCODED_SIZE);
        let needed = S::ENCODED_SIZE - old_offset;
        let avail = b.remaining();

        let old_remaining_payload = self.remaining_payload;
        if self.structure_decoder.resume_with_remaining_payload(
            &mut self.structure,
            b,
            &mut self.remaining_payload,
        ) {
            assert_eq!(self.structure_decoder.offset() as usize, S::ENCODED_SIZE);
            assert!(old_remaining_payload > self.remaining_payload);
            let consumed_payload = (old_remaining_payload - self.remaining_payload) as usize;
            let consumed_input = avail - b.remaining();
            assert_eq!(needed, consumed_payload);
            assert_eq!(needed, consumed_input);
            self.slow_decode_count += 1;
            DecodeStatus::DecodeDone
        } else if self.remaining_payload == 0 {
            assert!(needed > old_remaining_payload as usize);
            self.error_resume_count += 1;
            DecodeStatus::DecodeError
        } else {
            // More payload is to come, whether or not enough for the structure.
            assert!(old_remaining_payload >= self.remaining_payload);
            assert_eq!(0, b.remaining());
            let consumed = (old_remaining_payload - self.remaining_payload) as usize;
            let copied = self.structure_decoder.offset() as usize - old_offset;
            assert_eq!(copied, avail);
            assert_eq!(copied, consumed);
            assert!(avail < needed);
            assert!((self.structure_decoder.offset() as usize) < S::ENCODED_SIZE);
            self.incomplete_resume_count += 1;
            DecodeStatus::DecodeInProgress
        }
    }
}

impl<S: TestStructure> Http2StructureDecoderRemainingPayloadTest<S> {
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
            error_start_count: 0,
            error_resume_count: 0,
            remaining_payload: 0,
            remaining_payload_at_start: 0,
        }
    }

    /// Decodes the structure at the start of `data` with `initial_remaining_payload` bytes of payload left,
    /// checking it against `expected` if given when the payload is long enough, and the error when not.
    fn decode_leading_structure_with_payload(
        &mut self,
        expected: Option<&S>,
        data: &[u8],
        initial_remaining_payload: usize,
    ) -> AssertionResult {
        self.remaining_payload_at_start = initial_remaining_payload as u32;
        http2_verify_le!(S::ENCODED_SIZE, data.len());
        let mut original = DecodeBuffer::new(&data[..data.len().min(initial_remaining_payload)]);

        let validator: Validator<'_, Self> = if initial_remaining_payload >= S::ENCODED_SIZE {
            // Decoding completes, consuming exactly the structure.
            validate_done_and_offset_no_arg(
                S::ENCODED_SIZE,
                Box::new(move |t: &Self| {
                    http2_verify_le!(S::ENCODED_SIZE, t.remaining_payload_at_start as usize);
                    http2_verify_eq!(
                        t.remaining_payload as usize + S::ENCODED_SIZE,
                        t.remaining_payload_at_start as usize
                    );
                    if let Some(expected) = expected {
                        http2_verify_eq!(*expected, t.structure);
                    }
                    Ok(())
                }),
            )
        } else {
            // The payload is too short, so decoding fails, having buffered all the payload there was.
            http2_verify_lt!(initial_remaining_payload, S::ENCODED_SIZE);
            Box::new(|t: &Self, _: &DecodeBuffer<'_>, status| {
                http2_verify_eq!(status, DecodeStatus::DecodeError);
                http2_verify_gt!(S::ENCODED_SIZE, t.remaining_payload_at_start as usize);
                http2_verify_eq!(0, t.remaining_payload);
                http2_verify_eq!(t.remaining_payload_at_start, t.structure_decoder.offset());
                Ok(())
            })
        };

        self.fast_decode_count = 0;
        self.slow_decode_count = 0;
        self.error_start_count = 0;
        self.error_resume_count = 0;
        self.incomplete_start_count = 0;
        self.incomplete_resume_count = 0;
        http2_verify_success!(self.decode_and_validate_several_ways(
            &mut original,
            false,
            &validator
        ));

        // Both the fast and the slow paths, or the error paths, were taken.
        if initial_remaining_payload >= S::ENCODED_SIZE {
            http2_verify_eq!(S::ENCODED_SIZE, original.offset());
            // A fast decoding had all the input; a slow one did not, starting with an empty buffer.
            http2_verify_lt!(0, self.fast_decode_count);
            http2_verify_lt!(0, self.slow_decode_count);
            http2_verify_eq!(0, self.error_start_count);
            http2_verify_eq!(0, self.error_resume_count);
            if let Some(expected) = expected {
                http2_verify_eq!(*expected, self.structure);
            }
        } else {
            // All the payload there was is buffered, and the payload is used up.
            http2_verify_eq!(
                initial_remaining_payload,
                self.structure_decoder.offset() as usize
            );
            http2_verify_eq!(self.remaining_payload, 0);
            http2_verify_eq!(0, self.fast_decode_count);
            http2_verify_eq!(0, self.slow_decode_count);
            http2_verify_lt!(0, self.error_start_count);
            // With a byte of payload, one cut starts with an empty buffer; with two, one resumes twice.
            if initial_remaining_payload >= 1 {
                http2_verify_lt!(0, self.incomplete_start_count);
                http2_verify_lt!(0, self.error_resume_count);
                if initial_remaining_payload >= 2 {
                    http2_verify_lt!(0, self.incomplete_resume_count);
                }
            }
        }
        Ok(())
    }

    /// Decodes with every remaining payload from none, through too little and enough, to more than enough.
    fn decode_leading_structure(&mut self, expected: Option<&S>, data: &[u8]) -> AssertionResult {
        for initial_remaining_payload in 0..=S::ENCODED_SIZE + 1 {
            http2_verify_success!(self.decode_leading_structure_with_payload(
                expected,
                data,
                initial_remaining_payload
            ));
        }
        Ok(())
    }

    fn encode_then_decode(&mut self, in_s: &S) -> AssertionResult {
        let bytes = serialize_structure(in_s);
        assert_eq!(S::ENCODED_SIZE, bytes.len());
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
    let mut t = Http2StructureDecoderRemainingPayloadTest::<S>::new();
    expect_success(t.test_decoding_randomized_structures(RANDOM_DECODE_COUNT));
}

#[test]
fn http2_priority_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2PriorityFields>::new();
    expect_success(t.decode_leading_structure(None, &[0x80, 0x00, 0x00, 0x05, 0xff]));
    assert_eq!(5, t.structure.stream_dependency);
    assert_eq!(256, t.structure.weight);
    assert!(t.structure.is_exclusive);
    expect_success(t.decode_leading_structure(None, &[0x7f, 0xff, 0xff, 0xff, 0x00]));
    assert_eq!(stream_id_mask(), t.structure.stream_dependency);
    assert_eq!(1, t.structure.weight);
    assert!(!t.structure.is_exclusive);
}

#[test]
fn http2_priority_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2PriorityFields>();
}

#[test]
fn http2_rst_stream_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2RstStreamFields>::new();
    expect_success(t.decode_leading_structure(None, &[0x00, 0x00, 0x00, 0x01]));
    assert!(t.structure.is_supported_error_code());
    assert_eq!(Http2ErrorCode::PROTOCOL_ERROR, t.structure.error_code);
    expect_success(t.decode_leading_structure(None, &[0xff, 0xff, 0xff, 0xff]));
    assert!(!t.structure.is_supported_error_code());
    assert_eq!(Http2ErrorCode(0xffff_ffff), t.structure.error_code);
}

#[test]
fn http2_rst_stream_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2RstStreamFields>();
}

#[test]
fn http2_setting_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2SettingFields>::new();
    expect_success(t.decode_leading_structure(None, &[0x00, 0x01, 0x00, 0x00, 0x40, 0x00]));
    assert!(t.structure.is_supported_parameter());
    assert_eq!(
        Http2SettingsParameter::HEADER_TABLE_SIZE,
        t.structure.parameter
    );
    assert_eq!(1 << 14, t.structure.value);
    expect_success(t.decode_leading_structure(None, &[0x00, 0x00, 0xff, 0xff, 0xff, 0xff]));
    assert!(!t.structure.is_supported_parameter());
    assert_eq!(Http2SettingsParameter(0), t.structure.parameter);
}

#[test]
fn http2_setting_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2SettingFields>();
}

#[test]
fn http2_push_promise_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2PushPromiseFields>::new();
    expect_success(t.decode_leading_structure(None, &[0x00, 0x01, 0x8a, 0x92]));
    assert_eq!(101010, t.structure.promised_stream_id);
    // The R-bit is set, and the decoder clears it.
    expect_success(t.decode_leading_structure(None, &[0xff, 0xff, 0xff, 0xff]));
    assert_eq!(stream_id_mask(), t.structure.promised_stream_id);
}

#[test]
fn http2_push_promise_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2PushPromiseFields>();
}

#[test]
fn http2_ping_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2PingFields>::new();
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
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2GoAwayFields>::new();
    expect_success(t.decode_leading_structure(None, &[0, 0, 0, 0, 0, 0, 0, 0]));
    assert_eq!(0, t.structure.last_stream_id);
    assert!(t.structure.is_supported_error_code());
    assert_eq!(Http2ErrorCode::HTTP2_NO_ERROR, t.structure.error_code);
    expect_success(t.decode_leading_structure(None, &[0, 0, 0, 1, 0, 0, 0, 0x0d]));
    assert_eq!(1, t.structure.last_stream_id);
    assert!(t.structure.is_supported_error_code());
    assert_eq!(Http2ErrorCode::HTTP_1_1_REQUIRED, t.structure.error_code);
    expect_success(t.decode_leading_structure(None, &[0xff; 8]));
    assert_eq!(stream_id_mask(), t.structure.last_stream_id); // No high-bit.
    assert!(!t.structure.is_supported_error_code());
    assert_eq!(Http2ErrorCode(0xffff_ffff), t.structure.error_code);
}

#[test]
fn http2_go_away_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2GoAwayFields>();
}

#[test]
fn http2_window_update_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2WindowUpdateFields>::new();
    expect_success(t.decode_leading_structure(None, &[0x00, 0x01, 0x00, 0x00]));
    assert_eq!(1 << 16, t.structure.window_size_increment);
    // A zero increment is invalid, and must decode so that it can be refused.
    expect_success(t.decode_leading_structure(None, &[0x00, 0x00, 0x00, 0x00]));
    assert_eq!(0, t.structure.window_size_increment);
    // The R-bit is set, and the decoder clears it.
    expect_success(t.decode_leading_structure(None, &[0xff, 0xff, 0xff, 0xff]));
    assert_eq!(stream_id_mask(), t.structure.window_size_increment);
}

#[test]
fn http2_window_update_fields_decoder_test_decodes_randomized() {
    decodes_randomized::<Http2WindowUpdateFields>();
}

#[test]
fn http2_alt_svc_fields_decoder_test_decodes_literal() {
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2AltSvcFields>::new();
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
    let mut t = Http2StructureDecoderRemainingPayloadTest::<Http2PushPromiseFields>::new();
    let expected = Http2PushPromiseFields {
        promised_stream_id: 7,
    };
    assert!(
        t.decode_leading_structure(Some(&expected), &[0, 0, 0, 6])
            .is_err()
    );
    expect_success(t.decode_leading_structure(Some(&expected), &[0, 0, 0, 7]));
}
