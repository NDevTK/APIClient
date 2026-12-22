//! quiche/http2/decoder/http2_frame_decoder_test.cc at ac027f30, case for case: whole frames decoded at every
//! cut RandomDecoderTest makes, checking the one FrameParts collected; after an error, that the decoder discards
//! exactly the rest of the payload. Negative controls check that a wrong expectation fails.
//!
//! DecodePayloadAndValidateSeveralWays repeats each decoding "with more input" after the frame, but quiche builds
//! that input and then decodes `payload` again, which is ported as it is. A third pass decodes the input with
//! the extra bytes, checking that decoding stops at the frame's end, without the second pass's check that some
//! cut took the slow path: past 30 bytes only random cuts are made, and one may hold the whole frame.

use super::decode_buffer::DecodeBuffer;
use super::decode_status::DecodeStatus;
use super::http2_frame_decoder::Http2FrameDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::frame_parts_collector_listener::FramePartsCollectorListener;
use crate::quiche::http2::test_tools::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, Validator, validate_done_and_empty,
    validate_done_and_offset,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq, http2_verify_false, http2_verify_gt,
    http2_verify_success,
};

struct Http2FrameDecoderTest {
    base: RandomDecoderTestBase,
    /// Payloads fully decoded, or found in error, by the first DecodeFrame.
    fast_decode_count: usize,
    /// Payloads that needed later DecodeFrame calls.
    slow_decode_count: usize,
    maximum_payload_size: usize,
    collector: FramePartsCollectorListener,
    decoder: Http2FrameDecoder,
}

impl RandomDecoderTest for Http2FrameDecoderTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.collector.reset();
        self.prepare_decoder();
        let status = self.decoder.decode_frame(db, &mut self.collector);
        if status != DecodeStatus::DecodeInProgress {
            self.fast_decode_count += 1;
            if status == DecodeStatus::DecodeError {
                self.confirm_discards_remaining_payload();
            }
        }
        status
    }

    fn resume_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let status = self.decoder.decode_frame(db, &mut self.collector);
        if status != DecodeStatus::DecodeInProgress {
            self.slow_decode_count += 1;
            if status == DecodeStatus::DecodeError {
                self.confirm_discards_remaining_payload();
            }
        }
        status
    }
}

impl Http2FrameDecoderTest {
    fn new() -> Self {
        Self {
            base: RandomDecoderTestBase::default(),
            fast_decode_count: 0,
            slow_decode_count: 0,
            maximum_payload_size: Http2SettingsInfo::default_max_frame_size() as usize,
            collector: FramePartsCollectorListener::default(),
            decoder: Http2FrameDecoder::new(),
        }
    }

    /// After an error the decoder discards the rest of the payload, with no calls, and nothing beyond it.
    fn confirm_discards_remaining_payload(&mut self) {
        assert!(self.decoder.is_discarding_payload());
        let remaining = self.decoder.frame_decoder_state.remaining_total_payload();
        let extra = 10;
        let junk = vec![b'0'; remaining + extra];
        let mut tmp = DecodeBuffer::new(&junk);
        assert_eq!(
            DecodeStatus::DecodeDone,
            self.decoder.decode_frame(&mut tmp, &mut self.collector)
        );
        assert_eq!(remaining, tmp.offset());
        assert_eq!(extra, tmp.remaining());
        assert!(!self.decoder.is_discarding_payload());
    }

    fn prepare_decoder(&mut self) {
        self.decoder = Http2FrameDecoder::new();
        self.decoder
            .set_maximum_payload_size(self.maximum_payload_size);
    }

    fn reset_decode_speed_counters(&mut self) {
        self.fast_decode_count = 0;
        self.slow_decode_count = 0;
    }

    fn verify_collected(&self, expected: &FrameParts) -> AssertionResult {
        http2_verify_false!(self.collector.is_in_progress());
        http2_verify_eq!(1, self.collector.size());
        expected.verify_equals(self.collector.frame(0).unwrap())
    }

    fn decode_payload_and_validate_several_ways_with(
        &mut self,
        payload: &[u8],
        validator: &Validator<'_, Self>,
    ) -> AssertionResult {
        let mut db = DecodeBuffer::new(payload);
        let start_decoding_requires_non_empty = false;
        self.decode_and_validate_several_ways(&mut db, start_decoding_requires_non_empty, validator)
    }

    /// Decodes one frame at several cuts, checking that the listener collected `expected` and only it; then
    /// again with more input after the frame, which decoding stops before.
    fn decode_payload_and_validate_several_ways(
        &mut self,
        payload: &[u8],
        expected: &FrameParts,
    ) -> AssertionResult {
        let validator = |t: &Self, _: &DecodeBuffer<'_>, status: DecodeStatus| -> AssertionResult {
            http2_verify_eq!(status, DecodeStatus::DecodeDone);
            t.verify_collected(expected)
        };
        self.reset_decode_speed_counters();
        http2_verify_success!(self.decode_payload_and_validate_several_ways_with(
            payload,
            &validate_done_and_empty(Some(Box::new(validator)))
        ));
        http2_verify_gt!(self.fast_decode_count, 0);
        http2_verify_gt!(self.slow_decode_count, 0);

        let next_frame = self.random().rand_string(10);
        let mut input = payload.to_vec();
        input.extend_from_slice(&next_frame);

        self.reset_decode_speed_counters();
        http2_verify_success!(self.decode_payload_and_validate_several_ways_with(
            payload,
            &validate_done_and_offset(payload.len(), Some(Box::new(validator)))
        ));
        http2_verify_gt!(self.fast_decode_count, 0);
        http2_verify_gt!(self.slow_decode_count, 0);

        http2_verify_success!(self.decode_payload_and_validate_several_ways_with(
            &input,
            &validate_done_and_offset(payload.len(), Some(Box::new(validator)))
        ));
        Ok(())
    }

    fn decode_payload_expecting_error(
        &mut self,
        buf: &[u8],
        expected: &FrameParts,
    ) -> AssertionResult {
        let validator: Validator<'_, Self> = Box::new(|t, _, status| {
            http2_verify_eq!(status, DecodeStatus::DecodeError);
            t.verify_collected(expected)
        });
        self.reset_decode_speed_counters();
        http2_verify_success!(self.decode_payload_and_validate_several_ways_with(buf, &validator));
        http2_verify_gt!(self.fast_decode_count, 0);
        http2_verify_gt!(self.slow_decode_count, 0);
        Ok(())
    }

    fn decode_payload_expecting_frame_size_error(
        &mut self,
        buf: &[u8],
        mut expected: FrameParts,
    ) -> AssertionResult {
        expected.set_has_frame_size_error(true);
        self.decode_payload_expecting_error(buf, &expected)
    }
}

fn expect_frame(data: &[u8], expected: &FrameParts) {
    expect_success(
        Http2FrameDecoderTest::new().decode_payload_and_validate_several_ways(data, expected),
    );
}

fn expect_error(data: &[u8], expected: &FrameParts) {
    expect_success(Http2FrameDecoderTest::new().decode_payload_expecting_error(data, expected));
}

fn expect_frame_size_error(data: &[u8], expected: FrameParts) {
    expect_success(
        Http2FrameDecoderTest::new().decode_payload_expecting_frame_size_error(data, expected),
    );
}

fn header(
    payload_length: u32,
    r#type: Http2FrameType,
    flags: u8,
    stream_id: u32,
) -> Http2FrameHeader {
    Http2FrameHeader::new(payload_length, r#type, flags, stream_id)
}

// Frames of the smallest size their type allows, often empty, in frame type order.

#[test]
fn data_empty() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Payload length: 0
        0x00,                   // DATA
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0 (invalid but unchecked here)
    ];
    expect_frame(
        &frame_data,
        &FrameParts::with_payload(header(0, Http2FrameType::DATA, 0, 0), b""),
    );
}

#[test]
fn headers_empty() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Payload length: 0
        0x01,                   // HEADERS
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream ID: 1
    ];
    expect_frame(
        &frame_data,
        &FrameParts::with_payload(header(0, Http2FrameType::HEADERS, 0, 1), b""),
    );
}

#[test]
fn priority() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x05,       // Length: 5
        0x02,                   //   Type: PRIORITY
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream: 2
        0x80, 0x00, 0x00, 0x01, // Parent: 1 (Exclusive)
        0x10,                   // Weight: 17
    ];
    let mut expected = FrameParts::new(header(5, Http2FrameType::PRIORITY, 0, 2));
    expected.set_opt_priority(Some(Http2PriorityFields::new(1, 17, true)));
    expect_frame(&frame_data, &expected);
}

#[test]
fn rst_stream() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x04,       // Length: 4
        0x03,                   //   Type: RST_STREAM
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x01, //  Error: PROTOCOL_ERROR
    ];
    let mut expected = FrameParts::new(header(4, Http2FrameType::RST_STREAM, 0, 1));
    expected.set_opt_rst_stream_error_code(Some(Http2ErrorCode::PROTOCOL_ERROR));
    expect_frame(&frame_data, &expected);
}

#[test]
fn settings_empty() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Length: 0
        0x04,                   //   Type: SETTINGS
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1 (invalid but unchecked here)
    ];
    expect_frame(
        &frame_data,
        &FrameParts::new(header(0, Http2FrameType::SETTINGS, 0, 1)),
    );
}

#[test]
fn settings_ack() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       //   Length: 0
        0x04,                   //     Type: SETTINGS
        0x01,                   //    Flags: ACK
        0x00, 0x00, 0x00, 0x00, //   Stream: 0
    ];
    expect_frame(
        &frame_data,
        &FrameParts::new(header(0, Http2FrameType::SETTINGS, Http2FrameFlag::ACK, 0)),
    );
}

#[test]
fn push_promise_minimal() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x04,       // Payload length: 4
        0x05,                   // PUSH_PROMISE
        0x04,                   // Flags: END_HEADERS
        0x00, 0x00, 0x00, 0x02, //   Stream: 2 (invalid but unchecked here)
        0x00, 0x00, 0x00, 0x01, // Promised: 1 (invalid but unchecked here)
    ];
    let mut expected = FrameParts::with_payload(
        header(
            4,
            Http2FrameType::PUSH_PROMISE,
            Http2FrameFlag::END_HEADERS,
            2,
        ),
        b"",
    );
    expected.set_opt_push_promise(Some(Http2PushPromiseFields {
        promised_stream_id: 1,
    }));
    expect_frame(&frame_data, &expected);
}

#[test]
fn ping() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x08,       //   Length: 8
        0x06,                   //     Type: PING
        0xfe,                   //    Flags: no valid flags
        0x00, 0x00, 0x00, 0x00, //   Stream: 0
        b's', b'o', b'm', b'e', // "some"
        b'd', b'a', b't', b'a', // "data"
    ];
    let mut expected = FrameParts::new(header(8, Http2FrameType::PING, 0, 0));
    expected.set_opt_ping(Some(Http2PingFields {
        opaque_bytes: *b"somedata",
    }));
    expect_frame(&frame_data, &expected);
}

#[test]
fn ping_ack() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x08,       //   Length: 8
        0x06,                   //     Type: PING
        0xff,                   //    Flags: ACK (plus all invalid flags)
        0x00, 0x00, 0x00, 0x00, //   Stream: 0
        b's', b'o', b'm', b'e', // "some"
        b'd', b'a', b't', b'a', // "data"
    ];
    let mut expected = FrameParts::new(header(8, Http2FrameType::PING, Http2FrameFlag::ACK, 0));
    expected.set_opt_ping(Some(Http2PingFields {
        opaque_bytes: *b"somedata",
    }));
    expect_frame(&frame_data, &expected);
}

#[test]
fn go_away_minimal() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x08,       // Length: 8 (no opaque data)
        0x07,                   //   Type: GOAWAY
        0xff,                   //  Flags: 0xff (no valid flags)
        0x00, 0x00, 0x00, 0x01, // Stream: 1 (invalid but unchecked here)
        0x80, 0x00, 0x00, 0xff, //   Last: 255 (plus R bit)
        0x00, 0x00, 0x00, 0x09, //  Error: COMPRESSION_ERROR
    ];
    let mut expected = FrameParts::new(header(8, Http2FrameType::GOAWAY, 0, 1));
    expected.set_opt_goaway(Some(Http2GoAwayFields::new(
        255,
        Http2ErrorCode::COMPRESSION_ERROR,
    )));
    expect_frame(&frame_data, &expected);
}

#[test]
fn window_update() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x04,       // Length: 4
        0x08,                   //   Type: WINDOW_UPDATE
        0x0f,                   //  Flags: 0xff (no valid flags)
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x80, 0x00, 0x04, 0x00, //   Incr: 1024 (plus R bit)
    ];
    let mut expected = FrameParts::new(header(4, Http2FrameType::WINDOW_UPDATE, 0, 1));
    expected.set_opt_window_update_increment(Some(1024));
    expect_frame(&frame_data, &expected);
}

#[test]
fn continuation_empty() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Payload length: 0
        0x09,                   // CONTINUATION
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0 (invalid but unchecked here)
    ];
    expect_frame(
        &frame_data,
        &FrameParts::new(header(0, Http2FrameType::CONTINUATION, 0, 0)),
    );
}

#[test]
fn alt_svc_minimal() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x02,       // Payload length: 2
        0x0a,                   // ALTSVC
        0xff,                   // Flags: none (plus 0xff)
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0 (invalid but unchecked here)
        0x00, 0x00,             // Origin Length: 0
    ];
    let mut expected = FrameParts::new(header(2, Http2FrameType::ALTSVC, 0, 0));
    expected.set_opt_altsvc_origin_length(Some(0));
    expected.set_opt_altsvc_value_length(Some(0));
    expect_frame(&frame_data, &expected);
}

#[test]
fn unknown_empty() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Payload length: 0
        0x20,                   // 32 (unknown)
        0xff,                   // Flags: all
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0
    ];
    expect_frame(
        &frame_data,
        &FrameParts::new(header(0, Http2FrameType(32), 0xff, 0)),
    );
}

// Longer payloads, for the frame types that allow them.

#[test]
fn data_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x03,       // Payload length: 3
        0x00,                   // DATA
        0x80,                   // Flags: 0x80
        0x00, 0x00, 0x02, 0x02, // Stream ID: 514
        b'a', b'b', b'c',       // Data
    ];
    expect_frame(
        &frame_data,
        &FrameParts::with_payload(header(3, Http2FrameType::DATA, 0, 514), b"abc"),
    );
}

#[test]
fn headers_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x03,       // Payload length: 3
        0x01,                   // HEADERS
        0x05,                   // Flags: END_STREAM | END_HEADERS
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        b'a', b'b', b'c',       // HPACK fragment (doesn't have to be valid)
    ];
    let flags = Http2FrameFlag::END_STREAM | Http2FrameFlag::END_HEADERS;
    expect_frame(
        &frame_data,
        &FrameParts::with_payload(header(3, Http2FrameType::HEADERS, flags, 2), b"abc"),
    );
}

#[test]
fn headers_priority() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x05,       // Payload length: 5
        0x01,                   // HEADERS
        0x20,                   // Flags: PRIORITY
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x00, 0x00, 0x00, 0x01, // Parent: 1 (Not Exclusive)
        0xff,                   // Weight: 256
    ];
    let mut expected = FrameParts::new(header(
        5,
        Http2FrameType::HEADERS,
        Http2FrameFlag::PRIORITY,
        2,
    ));
    expected.set_opt_priority(Some(Http2PriorityFields::new(1, 256, false)));
    expect_frame(&frame_data, &expected);
}

#[test]
fn settings() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x0c,       // Length: 12
        0x04,                   //   Type: SETTINGS
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x04,             //  Param: INITIAL_WINDOW_SIZE
        0x0a, 0x0b, 0x0c, 0x0d, //  Value: 168496141
        0x00, 0x02,             //  Param: ENABLE_PUSH
        0x00, 0x00, 0x00, 0x03, //  Value: 3 (invalid but unchecked here)
    ];
    let mut expected = FrameParts::new(header(12, Http2FrameType::SETTINGS, 0, 0));
    expected.append_setting(Http2SettingFields::new(
        Http2SettingsParameter::INITIAL_WINDOW_SIZE,
        168496141,
    ));
    expected.append_setting(Http2SettingFields::new(
        Http2SettingsParameter::ENABLE_PUSH,
        3,
    ));
    expect_frame(&frame_data, &expected);
}

#[test]
fn push_promise_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 7,          // Payload length: 7
        0x05,                   // PUSH_PROMISE
        0x04,                   // Flags: END_HEADERS
        0x00, 0x00, 0x00, 0xff, // Stream ID: 255
        0x00, 0x00, 0x01, 0x00, // Promised: 256
        b'a', b'b', b'c',       // HPACK fragment (doesn't have to be valid)
    ];
    let mut expected = FrameParts::with_payload(
        header(
            7,
            Http2FrameType::PUSH_PROMISE,
            Http2FrameFlag::END_HEADERS,
            255,
        ),
        b"abc",
    );
    expected.set_opt_push_promise(Some(Http2PushPromiseFields {
        promised_stream_id: 256,
    }));
    expect_frame(&frame_data, &expected);
}

#[test]
fn go_away_opaque_data() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x0e,       // Length: 14
        0x07,                   //   Type: GOAWAY
        0xff,                   //  Flags: 0xff (no valid flags)
        0x80, 0x00, 0x00, 0x00, // Stream: 0 (plus R bit)
        0x00, 0x00, 0x01, 0x00, //   Last: 256
        0x00, 0x00, 0x00, 0x03, //  Error: FLOW_CONTROL_ERROR
        b'o', b'p', b'a', b'q', b'u', b'e',
    ];
    let mut expected =
        FrameParts::with_payload(header(14, Http2FrameType::GOAWAY, 0, 0), b"opaque");
    expected.set_opt_goaway(Some(Http2GoAwayFields::new(
        256,
        Http2ErrorCode::FLOW_CONTROL_ERROR,
    )));
    expect_frame(&frame_data, &expected);
}

#[test]
fn continuation_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x03,       // Payload length: 3
        0x09,                   // CONTINUATION
        0xff,                   // Flags: END_HEADERS | 0xfb
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        b'a', b'b', b'c',       // Data
    ];
    let expected = FrameParts::with_payload(
        header(
            3,
            Http2FrameType::CONTINUATION,
            Http2FrameFlag::END_HEADERS,
            2,
        ),
        b"abc",
    );
    expect_frame(&frame_data, &expected);
}

#[test]
fn alt_svc_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x08,       // Payload length: 8
        0x0a,                   // ALTSVC
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x00, 0x03,             // Origin Length: 3
        b'a', b'b', b'c',       // Origin
        b'd', b'e', b'f',       // Value
    ];
    let mut expected = FrameParts::new(header(8, Http2FrameType::ALTSVC, 0, 2));
    expected.set_alt_svc_expected(b"abc", b"def");
    expect_frame(&frame_data, &expected);
}

#[test]
fn priority_update_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x07,       // Payload length: 7
        0x10,                   // PRIORITY_UPDATE
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream ID: 0
        0x00, 0x00, 0x00, 0x05, // Prioritized Stream ID: 5
        b'a', b'b', b'c',       // Priority Field Value
    ];
    let mut expected =
        FrameParts::with_payload(header(7, Http2FrameType::PRIORITY_UPDATE, 0, 0), b"abc");
    expected.set_opt_priority_update(Some(Http2PriorityUpdateFields::new(5)));
    expect_frame(&frame_data, &expected);
}

#[test]
fn unknown_payload() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x03,       // Payload length: 3
        0x30,                   // 48 (unknown)
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        b'a', b'b', b'c',       // Payload
    ];
    expect_frame(
        &frame_data,
        &FrameParts::with_payload(header(3, Http2FrameType(48), 0, 2), b"abc"),
    );
}

// Padded payloads, for the frame types that allow padding.

#[test]
fn data_payload_and_padding() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x07,       // Payload length: 7
        0x00,                   // DATA
        0x09,                   // Flags: END_STREAM | PADDED
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x03,                   // Pad Len
        b'a', b'b', b'c',       // Data
        0x00, 0x00, 0x00,       // Padding
    ];
    let flags = Http2FrameFlag::END_STREAM | Http2FrameFlag::PADDED;
    let total_pad_length = 4; // The Pad Length field included.
    let expected = FrameParts::with_payload_and_padding(
        header(7, Http2FrameType::DATA, flags, 2),
        b"abc",
        total_pad_length,
    );
    expect_frame(&frame_data, &expected);
}

#[test]
fn headers_payload_and_padding() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x07,       // Payload length: 7
        0x01,                   // HEADERS
        0x08,                   // Flags: PADDED
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x03,                   // Pad Len
        b'a', b'b', b'c',       // HPACK fragment (doesn't have to be valid)
        0x00, 0x00, 0x00,       // Padding
    ];
    let total_pad_length = 4; // The Pad Length field included.
    let expected = FrameParts::with_payload_and_padding(
        header(7, Http2FrameType::HEADERS, Http2FrameFlag::PADDED, 2),
        b"abc",
        total_pad_length,
    );
    expect_frame(&frame_data, &expected);
}

#[test]
fn headers_payload_priority_and_padding() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x0c,       // Payload length: 12
        0x01,                   // HEADERS
        0xff,                   // Flags: all, including undefined
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x03,                   // Pad Len
        0x80, 0x00, 0x00, 0x01, // Parent: 1 (Exclusive)
        0x10,                   // Weight: 17
        b'a', b'b', b'c',       // HPACK fragment (doesn't have to be valid)
        0x00, 0x00, 0x00,       // Padding
    ];
    let flags = Http2FrameFlag::END_STREAM
        | Http2FrameFlag::END_HEADERS
        | Http2FrameFlag::PADDED
        | Http2FrameFlag::PRIORITY;
    let total_pad_length = 4; // The Pad Length field included.
    let mut expected = FrameParts::with_payload_and_padding(
        header(12, Http2FrameType::HEADERS, flags, 2),
        b"abc",
        total_pad_length,
    );
    expected.set_opt_priority(Some(Http2PriorityFields::new(1, 17, true)));
    expect_frame(&frame_data, &expected);
}

#[test]
fn push_promise_payload_and_padding() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 11,         // Payload length: 11
        0x05,                   // PUSH_PROMISE
        0xff,                   // Flags: END_HEADERS | PADDED | 0xf3
        0x00, 0x00, 0x00, 0x01, // Stream ID: 1
        0x03,                   // Pad Len
        0x00, 0x00, 0x00, 0x02, // Promised: 2
        b'a', b'b', b'c',       // HPACK fragment (doesn't have to be valid)
        0x00, 0x00, 0x00,       // Padding
    ];
    let flags = Http2FrameFlag::END_HEADERS | Http2FrameFlag::PADDED;
    let total_pad_length = 4; // The Pad Length field included.
    let mut expected = FrameParts::with_payload_and_padding(
        header(11, Http2FrameType::PUSH_PROMISE, flags, 1),
        b"abc",
        total_pad_length,
    );
    expected.set_opt_push_promise(Some(Http2PushPromiseFields {
        promised_stream_id: 2,
    }));
    expect_frame(&frame_data, &expected);
}

// Payloads too short.

#[test]
fn data_missing_pad_length_field() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Payload length: 0
        0x00,                   // DATA
        0x08,                   // Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream ID: 1
    ];
    let mut expected = FrameParts::new(header(0, Http2FrameType::DATA, Http2FrameFlag::PADDED, 1));
    expected.set_opt_missing_length(Some(1));
    expect_error(&frame_data, &expected);
}

#[test]
fn header_padding_too_long() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x02,       // Payload length: 2
        0x01,                   // HEADERS
        0x08,                   // Flags: PADDED
        0x00, 0x01, 0x00, 0x00, // Stream ID: 65536
        0xff,                   // Pad Len: 255
        0x00,                   // Only one byte of padding
    ];
    let mut expected = FrameParts::new(header(
        2,
        Http2FrameType::HEADERS,
        Http2FrameFlag::PADDED,
        65536,
    ));
    expected.set_opt_missing_length(Some(254));
    expect_error(&frame_data, &expected);
}

#[test]
fn header_missing_priority() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x04,       // Payload length: 4
        0x01,                   // HEADERS
        0x20,                   // Flags: PRIORITY
        0x00, 0x01, 0x00, 0x00, // Stream ID: 65536
        0x00, 0x00, 0x00, 0x00, // Priority (truncated)
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(
            4,
            Http2FrameType::HEADERS,
            Http2FrameFlag::PRIORITY,
            65536,
        )),
    );
}

#[test]
fn priority_too_short() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x04,       // Length: 4
        0x02,                   //   Type: PRIORITY
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream: 2
        0x80, 0x00, 0x00, 0x01, // Parent: 1 (Exclusive)
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(4, Http2FrameType::PRIORITY, 0, 2)),
    );
}

#[test]
fn rst_stream_too_short() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x03,       // Length: 3
        0x03,                   //   Type: RST_STREAM
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00,       //  Truncated
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(3, Http2FrameType::RST_STREAM, 0, 1)),
    );
}

/// A SETTINGS payload is a multiple of 6 bytes long, so 9 bytes is invalid.
#[test]
fn settings_wrong_size() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x09,       // Length: 9
        0x04,                   //   Type: SETTINGS
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x00, // Stream: 0
        0x00, 0x02,             //  Param: ENABLE_PUSH
        0x00, 0x00, 0x00, 0x03, //  Value: 3
        0x00, 0x04,             //  Param: INITIAL_WINDOW_SIZE
        0x00,                   //  Value: Truncated
    ];
    let mut expected = FrameParts::new(header(9, Http2FrameType::SETTINGS, 0, 0));
    expected.append_setting(Http2SettingFields::new(
        Http2SettingsParameter::ENABLE_PUSH,
        3,
    ));
    expect_frame_size_error(&frame_data, expected);
}

#[test]
fn push_promise_too_short() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 3,          // Payload length: 3
        0x05,                   // PUSH_PROMISE
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream ID: 1
        0x00, 0x00, 0x00,       // Truncated promise id
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(3, Http2FrameType::PUSH_PROMISE, 0, 1)),
    );
}

#[test]
fn push_promise_padded_truncated_promise() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 4,          // Payload length: 4
        0x05,                   // PUSH_PROMISE
        0x08,                   // Flags: PADDED
        0x00, 0x00, 0x00, 0x01, // Stream ID: 1
        0x00,                   // Pad Len
        0x00, 0x00, 0x00,       // Truncated promise id
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(
            4,
            Http2FrameType::PUSH_PROMISE,
            Http2FrameFlag::PADDED,
            1,
        )),
    );
}

#[test]
fn ping_too_short() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x07,       //   Length: 7
        0x06,                   //     Type: PING
        0xfe,                   //    Flags: no valid flags
        0x00, 0x00, 0x00, 0x00, //   Stream: 0
        b's', b'o', b'm', b'e', // "some"
        b'd', b'a', b't',       // Too little
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(7, Http2FrameType::PING, 0, 0)),
    );
}

#[test]
fn go_away_too_short() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x00,       // Length: 0
        0x07,                   //   Type: GOAWAY
        0xff,                   //  Flags: 0xff (no valid flags)
        0x00, 0x00, 0x00, 0x00, // Stream: 0
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(0, Http2FrameType::GOAWAY, 0, 0)),
    );
}

#[test]
fn window_update_too_short() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x03,       // Length: 3
        0x08,                   //   Type: WINDOW_UPDATE
        0x0f,                   //  Flags: 0xff (no valid flags)
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x80, 0x00, 0x04,       // Truncated
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(3, Http2FrameType::WINDOW_UPDATE, 0, 1)),
    );
}

#[test]
fn alt_svc_truncated_origin_length() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x01,       // Payload length: 1
        0x0a,                   // ALTSVC
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x00,                   // Origin Length: truncated
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(1, Http2FrameType::ALTSVC, 0, 2)),
    );
}

#[test]
fn alt_svc_truncated_origin() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x05,       // Payload length: 5
        0x0a,                   // ALTSVC
        0x00,                   // Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x00, 0x04,             // Origin Length: 4 (too long)
        b'a', b'b', b'c',       // Origin
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(5, Http2FrameType::ALTSVC, 0, 2)),
    );
}

// Payloads too long.

/// A payload longer than the maximum payload size is reported to on_frame_size_error.
#[test]
fn beyond_maximum() {
    let mut t = Http2FrameDecoderTest::new();
    t.maximum_payload_size = 2;
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x07,       // Payload length: 7
        0x00,                   // DATA
        0x09,                   // Flags: END_STREAM | PADDED
        0x00, 0x00, 0x00, 0x02, // Stream ID: 2
        0x03,                   // Pad Len
        b'a', b'b', b'c',       // Data
        0x00, 0x00, 0x00,       // Padding
    ];
    let flags = Http2FrameFlag::END_STREAM | Http2FrameFlag::PADDED;
    let mut expected = FrameParts::new(header(7, Http2FrameType::DATA, flags, 2));
    expected.set_has_frame_size_error(true);
    let validator: Validator<'_, Http2FrameDecoderTest> = Box::new(|t, input, status| {
        http2_verify_eq!(status, DecodeStatus::DecodeError);
        // The error is found once the header is decoded, before any of the payload.
        http2_verify_eq!(input.offset(), Http2FrameHeader::ENCODED_SIZE);
        t.verify_collected(&expected)
    });
    t.reset_decode_speed_counters();
    expect_success(t.decode_payload_and_validate_several_ways_with(&frame_data, &validator));
    assert!(t.fast_decode_count > 0);
    assert!(t.slow_decode_count > 0);
}

#[test]
fn priority_too_long() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x06,       // Length: 6
        0x02,                   //   Type: PRIORITY
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x02, // Stream: 2
        0x80, 0x00, 0x00, 0x01, // Parent: 1 (Exclusive)
        0x10,                   // Weight: 17
        0x00,                   // Too much
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(6, Http2FrameType::PRIORITY, 0, 2)),
    );
}

#[test]
fn rst_stream_too_long() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x05,       // Length: 5
        0x03,                   //   Type: RST_STREAM
        0x00,                   //  Flags: none
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x00, 0x00, 0x00, 0x01, //  Error: PROTOCOL_ERROR
        0x00,                   // Too much
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(5, Http2FrameType::RST_STREAM, 0, 1)),
    );
}

#[test]
fn settings_ack_too_long() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x06,       //   Length: 6
        0x04,                   //     Type: SETTINGS
        0x01,                   //    Flags: ACK
        0x00, 0x00, 0x00, 0x00, //   Stream: 0
        0x00, 0x00,             //   Extra
        0x00, 0x00, 0x00, 0x00, //   Extra
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(6, Http2FrameType::SETTINGS, Http2FrameFlag::ACK, 0)),
    );
}

#[test]
fn ping_ack_too_long() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x09,       //   Length: 9
        0x06,                   //     Type: PING
        0xff,                   //    Flags: ACK | 0xfe
        0x00, 0x00, 0x00, 0x00, //   Stream: 0
        b's', b'o', b'm', b'e', // "some"
        b'd', b'a', b't', b'a', // "data"
        0x00,                   // Too much
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(9, Http2FrameType::PING, Http2FrameFlag::ACK, 0)),
    );
}

#[test]
fn window_update_too_long() {
    #[rustfmt::skip]
    let frame_data = [
        0x00, 0x00, 0x05,       // Length: 5
        0x08,                   //   Type: WINDOW_UPDATE
        0x0f,                   //  Flags: 0xff (no valid flags)
        0x00, 0x00, 0x00, 0x01, // Stream: 1
        0x80, 0x00, 0x04, 0x00, //   Incr: 1024 (plus R bit)
        0x00,                   // Too much
    ];
    expect_frame_size_error(
        &frame_data,
        FrameParts::new(header(5, Http2FrameType::WINDOW_UPDATE, 0, 1)),
    );
}

// Negative controls: a wrong expectation fails each kind of check.

#[test]
fn wrong_payload_fails() {
    let frame_data = [
        0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, b'a', b'b', b'c',
    ];
    let wrong = FrameParts::with_payload(header(3, Http2FrameType::DATA, 0, 1), b"abd");
    assert!(
        Http2FrameDecoderTest::new()
            .decode_payload_and_validate_several_ways(&frame_data, &wrong)
            .is_err()
    );
    let right = FrameParts::with_payload(header(3, Http2FrameType::DATA, 0, 1), b"abc");
    expect_frame(&frame_data, &right);
}

#[test]
fn missing_frame_size_error_fails() {
    // A whole PRIORITY frame is no error, so expecting one fails.
    let frame_data = [
        0x00, 0x00, 0x05, 0x02, 0x00, 0x00, 0x00, 0x00, 0x02, 0x80, 0x00, 0x00, 0x01, 0x10,
    ];
    let expected = FrameParts::new(header(5, Http2FrameType::PRIORITY, 0, 2));
    assert!(
        Http2FrameDecoderTest::new()
            .decode_payload_expecting_frame_size_error(&frame_data, expected)
            .is_err()
    );
}
