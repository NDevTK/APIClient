//! quiche/http2/decoder/payload_decoders/ping_payload_decoder_test.cc at 0b2bc13f, case for case.

use super::ping_payload_decoder::PingPayloadDecoder;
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
    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        self.start_and_end_frame(header).on_ping(header, ping);
    }
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        self.start_and_end_frame(header).on_ping_ack(header, ping);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type PingPayloadDecoderTest = AbstractPayloadDecoderTest<PingPayloadDecoder, Listener>;

fn new_test() -> PingPayloadDecoderTest {
    PingPayloadDecoderTest::new(Http2FrameType::PING, 0, true)
}

fn rand_ping_fields(t: &mut PingPayloadDecoderTest) -> Http2PingFields {
    let mut fields = Http2PingFields::default();
    fields.randomize(t.random());
    fields
}

#[test]
fn wrong_size() {
    let mut t = new_test();
    let approve_size = |size: usize| size != Http2PingFields::ENCODED_SIZE;
    let mut fb = Http2FrameBuilder::new();
    for _ in 0..3 {
        fb.append(&rand_ping_fields(&mut t));
    }
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

fn ping_with(ack: bool) {
    let mut t = new_test();
    for _ in 0..100 {
        let fields = rand_ping_fields(&mut t);
        let mut fb = Http2FrameBuilder::new();
        fb.append(&fields);
        let flags = if ack {
            t.rand_flags() | Http2FrameFlag::ACK
        } else {
            t.rand_flags() & !Http2FrameFlag::ACK
        };
        let stream_id = t.rand_stream_id();
        let header =
            Http2FrameHeader::new(fb.size() as u32, Http2FrameType::PING, flags, stream_id);
        t.set_frame_header(&header);
        let mut expected = FrameParts::new(header);
        expected.set_opt_ping(Some(fields));
        expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
    }
}

#[test]
fn ping() {
    ping_with(false);
}

#[test]
fn ping_ack() {
    ping_with(true);
}
