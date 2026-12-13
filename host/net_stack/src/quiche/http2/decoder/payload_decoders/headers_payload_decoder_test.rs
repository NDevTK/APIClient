//! quiche/http2/decoder/payload_decoders/headers_payload_decoder_test.cc at 0b2bc13f, case for case; each TEST_P
//! runs over its INSTANTIATE values in one test.

use super::headers_payload_decoder::HeadersPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_frame_builder::Http2FrameBuilder;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::http2_structures_test_util::scrub_flags_of_header;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

// Handles the calls the tests expect; any other fails the test, through FailingHttp2FrameDecoderListener.
collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        self.start_frame(header).on_headers_start(header);
    }
    fn on_headers_priority(&mut self, priority: &Http2PriorityFields) {
        self.current().on_headers_priority(priority);
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        self.current().on_hpack_fragment(data);
    }
    fn on_headers_end(&mut self) {
        self.end_frame().on_headers_end();
    }
    fn on_pad_length(&mut self, pad_length: usize) {
        self.current().on_pad_length(pad_length);
    }
    fn on_padding(&mut self, padding: &[u8]) {
        self.current().on_padding(padding);
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        self.frame_error(header)
            .on_padding_too_long(header, missing_length);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type HeadersPayloadDecoderTest =
    AbstractPaddablePayloadDecoderTest<HeadersPayloadDecoder, Listener>;

fn new_test(total_pad_length: usize) -> HeadersPayloadDecoderTest {
    HeadersPayloadDecoderTest::new(
        Http2FrameType::HEADERS,
        Http2FrameFlag::PADDED | Http2FrameFlag::PRIORITY,
        total_pad_length,
    )
}

fn rand_priority(t: &mut HeadersPayloadDecoderTest) -> Http2PriorityFields {
    let stream_dependency = t.rand_stream_id();
    let weight = 1 + u32::from(t.random().rand8());
    let is_exclusive = t.random().one_in(2);
    Http2PriorityFields::new(stream_dependency, weight, is_exclusive)
}

/// Decodes (fake) HPACK payloads of several sizes, with and without PRIORITY.
#[test]
fn various_hpack_payload_sizes() {
    for total_pad_length in VARIOUS_PAD_LENGTHS {
        let mut t = new_test(total_pad_length);
        for hpack_size in [0, 1, 2, 3, 255, 256, 1024] {
            let priority = rand_priority(&mut t);
            for has_priority in [false, true] {
                t.reset();
                assert_eq!(if t.is_padded() { 1 } else { 0 }, t.frame_builder.size());
                let mut flags = t.rand_flags();
                if has_priority {
                    flags |= Http2FrameFlag::PRIORITY;
                    t.frame_builder.append(&priority);
                }
                let hpack_payload = t.random().rand_string(hpack_size);
                t.frame_builder.append_str(&hpack_payload);
                t.maybe_append_trailing_padding();
                let stream_id = t.rand_stream_id();
                let mut frame_header = Http2FrameHeader::new(
                    t.frame_builder.size() as u32,
                    Http2FrameType::HEADERS,
                    flags,
                    stream_id,
                );
                t.set_frame_header(&frame_header);
                scrub_flags_of_header(&mut frame_header);
                let mut expected = FrameParts::with_payload_and_padding(
                    frame_header,
                    &hpack_payload,
                    t.total_pad_length,
                );
                if has_priority {
                    expected.set_opt_priority(Some(priority));
                }
                expect_success(
                    t.t.decode_payload_and_validate_several_ways(
                        t.frame_builder.buffer(),
                        &expected,
                    ),
                );
            }
        }
    }
}

/// With PRIORITY set, a payload too short for the priority fields is an error, whatever the (valid) padding.
#[test]
fn truncated() {
    for total_pad_length in VARIOUS_PAD_LENGTHS {
        let mut t = new_test(total_pad_length);
        let approve_size = |size: usize| size != Http2PriorityFields::ENCODED_SIZE;
        let mut fb = Http2FrameBuilder::new();
        fb.append(&rand_priority(&mut t));
        expect_success(t.t.verify_detects_multiple_frame_size_errors(
            Http2FrameFlag::PRIORITY,
            fb.buffer(),
            Some(&approve_size),
            total_pad_length,
        ));
    }
}

/// With PADDED set, a payload too short for even the Pad Length's padding is an error.
#[test]
fn padding_too_long() {
    for total_pad_length in VARIOUS_PAD_LENGTHS {
        expect_success(new_test(total_pad_length).verify_detects_padding_too_long());
    }
}
