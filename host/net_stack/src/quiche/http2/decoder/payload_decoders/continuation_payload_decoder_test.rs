//! quiche/http2/decoder/payload_decoders/continuation_payload_decoder_test.cc at 0b2bc13f, case for case; the
//! TEST_P runs over its INSTANTIATE values in one test.

use super::continuation_payload_decoder::ContinuationPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        self.start_frame(header).on_continuation_start(header);
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        self.current().on_hpack_fragment(data);
    }
    fn on_continuation_end(&mut self) {
        self.end_frame().on_continuation_end();
    }
}

#[test]
fn valid_length() {
    for length in [0u32, 1, 2, 3, 4, 5, 6] {
        let mut t = AbstractPayloadDecoderTest::<ContinuationPayloadDecoder, Listener>::new(
            Http2FrameType::CONTINUATION,
            0,
            true,
        );
        let hpack_payload = t.random().rand_string(length as usize);
        let flags = t.rand_flags();
        let stream_id = t.rand_stream_id();
        let frame_header =
            Http2FrameHeader::new(length, Http2FrameType::CONTINUATION, flags, stream_id);
        t.set_frame_header(&frame_header);
        let expected = FrameParts::with_payload(frame_header, &hpack_payload);
        expect_success(t.decode_payload_and_validate_several_ways(&hpack_payload, &expected));
    }
}
