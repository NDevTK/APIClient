//! quiche/http2/decoder/payload_decoders/altsvc_payload_decoder_test.cc at ac027f30, case for case; the TEST_P
//! runs over its INSTANTIATE values (every pair of origin and value length) in one test.

use super::altsvc_payload_decoder::AltSvcPayloadDecoder;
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
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    ) {
        self.start_frame(header)
            .on_alt_svc_start(header, origin_length, value_length);
    }
    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        self.current().on_alt_svc_origin_data(data);
    }
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        self.current().on_alt_svc_value_data(data);
    }
    fn on_alt_svc_end(&mut self) {
        self.end_frame().on_alt_svc_end();
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type AltSvcPayloadDecoderTest = AbstractPayloadDecoderTest<AltSvcPayloadDecoder, Listener>;

fn new_test() -> AltSvcPayloadDecoderTest {
    AltSvcPayloadDecoderTest::new(Http2FrameType::ALTSVC, 0, true)
}

/// A payload too short for its Origin Length is an error at every size.
#[test]
fn truncated() {
    let mut t = new_test();
    let mut fb = Http2FrameBuilder::new();
    fb.append(&Http2AltSvcFields {
        origin_length: 0xffff, // The longest possible origin length.
    });
    fb.append_str(b"Too little origin!");
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), None));
}

#[test]
fn valid_origin_and_value_length() {
    for origin_length in [0u16, 1, 3, 65535] {
        for value_length in [0usize, 1, 3, 65537] {
            let mut t = new_test();
            let origin = t.random().rand_string(usize::from(origin_length));
            let value = t.random().rand_string(value_length);
            let mut fb = Http2FrameBuilder::new();
            fb.append(&Http2AltSvcFields { origin_length });
            fb.append_str(&origin);
            fb.append_str(&value);
            let flags = t.rand_flags();
            let stream_id = t.rand_stream_id();
            let header =
                Http2FrameHeader::new(fb.size() as u32, Http2FrameType::ALTSVC, flags, stream_id);
            t.set_frame_header(&header);
            let mut expected = FrameParts::new(header);
            expected.set_alt_svc_expected(&origin, &value);
            expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
        }
    }
}
