//! quiche/http2/decoder/payload_decoders/unknown_payload_decoder_test.cc at 0b2bc13f, case for case; the TEST_P
//! runs over its INSTANTIATE values in one test, each with its own random unsupported frame type, as the C++
//! fixture's constructor picks one.

use super::unknown_payload_decoder::UnknownPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        self.start_frame(header).on_unknown_start(header);
    }
    fn on_unknown_payload(&mut self, data: &[u8]) {
        self.current().on_unknown_payload(data);
    }
    fn on_unknown_end(&mut self) {
        self.end_frame().on_unknown_end();
    }
}

#[test]
fn valid_length() {
    let mut random = Http2Random::new();
    for length in [0u32, 1, 2, 3, 255, 256] {
        let unknown_frame_type = loop {
            let t = Http2FrameType(random.rand8());
            if !is_supported_http2_frame_type(u32::from(t.0)) {
                break t;
            }
        };
        let mut t = AbstractPayloadDecoderTest::<UnknownPayloadDecoder, Listener>::new(
            unknown_frame_type,
            0,
            false,
        );
        let unknown_payload = t.random().rand_string(length as usize);
        let flags = t.random().rand8();
        let stream_id = t.rand_stream_id();
        let frame_header = Http2FrameHeader::new(length, unknown_frame_type, flags, stream_id);
        t.set_frame_header(&frame_header);
        let expected = FrameParts::with_payload(frame_header, &unknown_payload);
        expect_success(t.decode_payload_and_validate_several_ways(&unknown_payload, &expected));
    }
}
