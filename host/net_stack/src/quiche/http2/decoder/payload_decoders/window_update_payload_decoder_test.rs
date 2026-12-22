//! quiche/http2/decoder/payload_decoders/window_update_payload_decoder_test.cc at ac027f30, case for case.

use super::window_update_payload_decoder::WindowUpdatePayloadDecoder;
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
    fn on_window_update(&mut self, header: &Http2FrameHeader, window_size_increment: u32) {
        assert_eq!(Http2FrameType::WINDOW_UPDATE, header.r#type);
        self.start_and_end_frame(header)
            .on_window_update(header, window_size_increment);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type WindowUpdatePayloadDecoderTest =
    AbstractPayloadDecoderTest<WindowUpdatePayloadDecoder, Listener>;

fn new_test() -> WindowUpdatePayloadDecoderTest {
    WindowUpdatePayloadDecoderTest::new(Http2FrameType::WINDOW_UPDATE, 0, true)
}

fn rand_window_update_fields(t: &mut WindowUpdatePayloadDecoderTest) -> Http2WindowUpdateFields {
    let mut fields = Http2WindowUpdateFields::default();
    fields.randomize(t.random());
    fields
}

/// A payload that is not exactly one Http2WindowUpdateFields is an error.
#[test]
fn wrong_size() {
    let mut t = new_test();
    let approve_size = |size: usize| size != Http2WindowUpdateFields::ENCODED_SIZE;
    let mut fb = Http2FrameBuilder::new();
    for _ in 0..3 {
        fb.append(&rand_window_update_fields(&mut t));
    }
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

#[test]
fn various_payloads() {
    let mut t = new_test();
    for n in 0..100 {
        let stream_id = if n == 0 { 0 } else { t.rand_stream_id() };
        let fields = rand_window_update_fields(&mut t);
        let mut fb = Http2FrameBuilder::new();
        fb.append(&fields);
        let flags = t.rand_flags();
        let header = Http2FrameHeader::new(
            fb.size() as u32,
            Http2FrameType::WINDOW_UPDATE,
            flags,
            stream_id,
        );
        t.set_frame_header(&header);
        let mut expected = FrameParts::new(header);
        expected.set_opt_window_update_increment(Some(fields.window_size_increment as usize));
        expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
    }
}
