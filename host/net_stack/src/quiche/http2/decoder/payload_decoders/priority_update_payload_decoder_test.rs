//! quiche/http2/decoder/payload_decoders/priority_update_payload_decoder_test.cc at 0b2bc13f, case for case;
//! the TEST_P runs over its INSTANTIATE values in one test.

use super::priority_update_payload_decoder::PriorityUpdatePayloadDecoder;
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
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        self.start_frame(header)
            .on_priority_update_start(header, priority_update);
    }
    fn on_priority_update_payload(&mut self, data: &[u8]) {
        self.current().on_priority_update_payload(data);
    }
    fn on_priority_update_end(&mut self) {
        self.end_frame().on_priority_update_end();
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type PriorityUpdatePayloadDecoderTest =
    AbstractPayloadDecoderTest<PriorityUpdatePayloadDecoder, Listener>;

fn new_test() -> PriorityUpdatePayloadDecoderTest {
    PriorityUpdatePayloadDecoderTest::new(Http2FrameType::PRIORITY_UPDATE, 0, true)
}

#[test]
fn truncated() {
    let mut t = new_test();
    let approve_size = |size: usize| size != Http2PriorityUpdateFields::ENCODED_SIZE;
    let mut fb = Http2FrameBuilder::new();
    fb.append(&Http2PriorityUpdateFields::new(123));
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

#[test]
fn valid_length() {
    for length in [0, 1, 2, 3, 4, 5, 6] {
        let mut t = new_test();
        let mut priority_update = Http2PriorityUpdateFields::default();
        priority_update.randomize(t.random());
        let priority_field_value = t.random().rand_string(length);
        let mut fb = Http2FrameBuilder::new();
        fb.append(&priority_update);
        fb.append_str(&priority_field_value);
        let flags = t.rand_flags();
        let stream_id = t.rand_stream_id();
        let header = Http2FrameHeader::new(
            fb.size() as u32,
            Http2FrameType::PRIORITY_UPDATE,
            flags,
            stream_id,
        );
        t.set_frame_header(&header);
        let mut expected = FrameParts::with_payload(header, &priority_field_value);
        expected.set_opt_priority_update(Some(priority_update));
        expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
    }
}
