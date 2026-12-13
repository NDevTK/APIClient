//! quiche/http2/decoder/payload_decoders/priority_payload_decoder_test.cc at 0b2bc13f, case for case.

use super::priority_payload_decoder::PriorityPayloadDecoder;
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
    fn on_priority_frame(
        &mut self,
        header: &Http2FrameHeader,
        priority_fields: &Http2PriorityFields,
    ) {
        self.start_and_end_frame(header)
            .on_priority_frame(header, priority_fields);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type PriorityPayloadDecoderTest = AbstractPayloadDecoderTest<PriorityPayloadDecoder, Listener>;

fn new_test() -> PriorityPayloadDecoderTest {
    PriorityPayloadDecoderTest::new(Http2FrameType::PRIORITY, 0, true)
}

fn rand_priority_fields(t: &mut PriorityPayloadDecoderTest) -> Http2PriorityFields {
    let mut fields = Http2PriorityFields::default();
    fields.randomize(t.random());
    fields
}

#[test]
fn wrong_size() {
    let mut t = new_test();
    let approve_size = |size: usize| size != Http2PriorityFields::ENCODED_SIZE;
    let mut fb = Http2FrameBuilder::new();
    fb.append(&rand_priority_fields(&mut t));
    fb.append(&rand_priority_fields(&mut t));
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

#[test]
fn various_payloads() {
    let mut t = new_test();
    for _ in 0..100 {
        let fields = rand_priority_fields(&mut t);
        let mut fb = Http2FrameBuilder::new();
        fb.append(&fields);
        let flags = t.rand_flags();
        let stream_id = t.rand_stream_id();
        let header =
            Http2FrameHeader::new(fb.size() as u32, Http2FrameType::PRIORITY, flags, stream_id);
        t.set_frame_header(&header);
        let mut expected = FrameParts::new(header);
        expected.set_opt_priority(Some(fields));
        expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
    }
}
