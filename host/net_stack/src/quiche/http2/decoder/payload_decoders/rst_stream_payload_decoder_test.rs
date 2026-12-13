//! quiche/http2/decoder/payload_decoders/rst_stream_payload_decoder_test.cc at 0b2bc13f, case for case.

use super::rst_stream_payload_decoder::RstStreamPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_constants_test_util::all_http2_error_codes;
use crate::quiche::http2::test_tools::http2_frame_builder::Http2FrameBuilder;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::http2_structures_test_util::Randomize;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        self.start_and_end_frame(header)
            .on_rst_stream(header, error_code);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type RstStreamPayloadDecoderTest = AbstractPayloadDecoderTest<RstStreamPayloadDecoder, Listener>;

fn new_test() -> RstStreamPayloadDecoderTest {
    RstStreamPayloadDecoderTest::new(Http2FrameType::RST_STREAM, 0, true)
}

fn rand_rst_stream_fields(t: &mut RstStreamPayloadDecoderTest) -> Http2RstStreamFields {
    let mut fields = Http2RstStreamFields::default();
    fields.randomize(t.random());
    fields
}

#[test]
fn wrong_size() {
    let mut t = new_test();
    let approve_size = |size: usize| size != Http2RstStreamFields::ENCODED_SIZE;
    let mut fb = Http2FrameBuilder::new();
    for _ in 0..3 {
        fb.append(&rand_rst_stream_fields(&mut t));
    }
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

#[test]
fn all_errors() {
    let mut t = new_test();
    for error_code in all_http2_error_codes() {
        let fields = Http2RstStreamFields { error_code };
        let mut fb = Http2FrameBuilder::new();
        fb.append(&fields);
        let flags = t.rand_flags();
        let stream_id = t.rand_stream_id();
        let header = Http2FrameHeader::new(
            fb.size() as u32,
            Http2FrameType::RST_STREAM,
            flags,
            stream_id,
        );
        t.set_frame_header(&header);
        let mut expected = FrameParts::new(header);
        expected.set_opt_rst_stream_error_code(Some(error_code));
        expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
    }
}
