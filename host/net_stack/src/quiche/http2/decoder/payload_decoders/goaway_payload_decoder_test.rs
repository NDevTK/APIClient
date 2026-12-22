//! quiche/http2/decoder/payload_decoders/goaway_payload_decoder_test.cc at ac027f30, case for case; the TEST_P
//! runs over its INSTANTIATE values in one test.

use super::goaway_payload_decoder::GoAwayPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_frame_builder::Http2FrameBuilder;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::http2_structures_test_util::Randomize;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        self.start_frame(header).on_go_away_start(header, goaway);
    }
    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        self.current().on_go_away_opaque_data(data);
    }
    fn on_go_away_end(&mut self) {
        self.end_frame().on_go_away_end();
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type GoAwayPayloadDecoderTest = AbstractPayloadDecoderTest<GoAwayPayloadDecoder, Listener>;

fn new_test() -> GoAwayPayloadDecoderTest {
    GoAwayPayloadDecoderTest::new(Http2FrameType::GOAWAY, 0, true)
}

#[test]
fn truncated() {
    let mut t = new_test();
    let approve_size = |size: usize| size != Http2GoAwayFields::ENCODED_SIZE;
    let mut fb = Http2FrameBuilder::new();
    fb.append(&Http2GoAwayFields::new(
        123,
        Http2ErrorCode::ENHANCE_YOUR_CALM,
    ));
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

#[test]
fn valid_length() {
    for length in [0, 1, 2, 3, 4, 5, 6] {
        let mut t = new_test();
        let mut goaway = Http2GoAwayFields::default();
        goaway.randomize(t.random());
        let opaque_data = t.random().rand_string(length);
        let mut fb = Http2FrameBuilder::new();
        fb.append(&goaway);
        fb.append_str(&opaque_data);
        let flags = t.rand_flags();
        let stream_id = t.rand_stream_id();
        let header =
            Http2FrameHeader::new(fb.size() as u32, Http2FrameType::GOAWAY, flags, stream_id);
        t.set_frame_header(&header);
        let mut expected = FrameParts::with_payload(header, &opaque_data);
        expected.set_opt_goaway(Some(goaway));
        expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
    }
}
