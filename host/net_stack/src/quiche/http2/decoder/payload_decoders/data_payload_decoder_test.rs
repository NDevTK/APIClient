//! quiche/http2/decoder/payload_decoders/data_payload_decoder_test.cc at 0b2bc13f, case for case; the TEST_P
//! runs over its INSTANTIATE values in one test.

use super::data_payload_decoder::DataPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::http2_structures_test_util::scrub_flags_of_header;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        self.start_frame(header).on_data_start(header);
    }
    fn on_data_payload(&mut self, data: &[u8]) {
        self.current().on_data_payload(data);
    }
    fn on_data_end(&mut self) {
        self.end_frame().on_data_end();
    }
    fn on_pad_length(&mut self, pad_length: usize) {
        self.current().on_pad_length(pad_length);
    }
    fn on_padding(&mut self, padding: &[u8]) {
        self.current().on_padding(padding);
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        self.end_frame().on_padding_too_long(header, missing_length);
    }
}

type DataPayloadDecoderTest = AbstractPaddablePayloadDecoderTest<DataPayloadDecoder, Listener>;

fn new_test(total_pad_length: usize) -> DataPayloadDecoderTest {
    DataPayloadDecoderTest::new(
        Http2FrameType::DATA,
        Http2FrameFlag::PADDED,
        total_pad_length,
    )
}

fn create_and_decode_data_of_size(t: &mut DataPayloadDecoderTest, data_size: usize) {
    t.reset();
    let flags = t.rand_flags();
    let data_payload = t.random().rand_string(data_size);
    t.frame_builder.append_str(&data_payload);
    t.maybe_append_trailing_padding();
    let stream_id = t.rand_stream_id();
    let mut frame_header = Http2FrameHeader::new(
        t.frame_builder.size() as u32,
        Http2FrameType::DATA,
        flags,
        stream_id,
    );
    t.set_frame_header(&frame_header);
    scrub_flags_of_header(&mut frame_header);
    let expected =
        FrameParts::with_payload_and_padding(frame_header, &data_payload, t.total_pad_length);
    expect_success(
        t.t.decode_payload_and_validate_several_ways(t.frame_builder.buffer(), &expected),
    );
}

#[test]
fn various_data_payload_sizes() {
    for total_pad_length in VARIOUS_PAD_LENGTHS {
        let mut t = new_test(total_pad_length);
        for data_size in [0, 1, 2, 3, 255, 256, 1024] {
            create_and_decode_data_of_size(&mut t, data_size);
        }
    }
}
