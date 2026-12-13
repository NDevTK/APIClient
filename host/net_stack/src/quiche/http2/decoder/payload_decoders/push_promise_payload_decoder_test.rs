//! quiche/http2/decoder/payload_decoders/push_promise_payload_decoder_test.cc at 0b2bc13f, case for case; each
//! TEST_P runs over its INSTANTIATE values in one test.

use super::push_promise_payload_decoder::PushPromisePayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_frame_builder::Http2FrameBuilder;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    ) {
        assert_eq!(Http2FrameType::PUSH_PROMISE, header.r#type);
        self.start_frame(header)
            .on_push_promise_start(header, promise, total_padding_length);
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        self.current().on_hpack_fragment(data);
    }
    fn on_push_promise_end(&mut self) {
        self.end_frame().on_push_promise_end();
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

type PushPromisePayloadDecoderTest =
    AbstractPaddablePayloadDecoderTest<PushPromisePayloadDecoder, Listener>;

fn new_test(total_pad_length: usize) -> PushPromisePayloadDecoderTest {
    PushPromisePayloadDecoderTest::new(
        Http2FrameType::PUSH_PROMISE,
        Http2FrameFlag::PADDED,
        total_pad_length,
    )
}

#[test]
fn various_hpack_payload_sizes() {
    for total_pad_length in VARIOUS_PAD_LENGTHS {
        let mut t = new_test(total_pad_length);
        for hpack_size in [0, 1, 2, 3, 255, 256, 1024] {
            t.reset();
            let hpack_payload = t.random().rand_string(hpack_size);
            let push_promise = Http2PushPromiseFields {
                promised_stream_id: t.rand_stream_id(),
            };
            t.frame_builder.append(&push_promise);
            t.frame_builder.append_str(&hpack_payload);
            t.maybe_append_trailing_padding();
            let flags = t.rand_flags();
            let stream_id = t.rand_stream_id();
            let frame_header = Http2FrameHeader::new(
                t.frame_builder.size() as u32,
                Http2FrameType::PUSH_PROMISE,
                flags,
                stream_id,
            );
            t.set_frame_header(&frame_header);
            let mut expected = FrameParts::with_payload_and_padding(
                frame_header,
                &hpack_payload,
                t.total_pad_length,
            );
            expected.set_opt_push_promise(Some(push_promise));
            expect_success(
                t.t.decode_payload_and_validate_several_ways(t.frame_builder.buffer(), &expected),
            );
        }
    }
}

/// A payload too short for the Promised Stream ID is an error, whatever the (valid) padding.
#[test]
fn truncated() {
    for total_pad_length in VARIOUS_PAD_LENGTHS {
        let mut t = new_test(total_pad_length);
        let approve_size = |size: usize| size != Http2PushPromiseFields::ENCODED_SIZE;
        let push_promise = Http2PushPromiseFields {
            promised_stream_id: t.rand_stream_id(),
        };
        let mut fb = Http2FrameBuilder::new();
        fb.append(&push_promise);
        expect_success(t.t.verify_detects_multiple_frame_size_errors(
            0,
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
