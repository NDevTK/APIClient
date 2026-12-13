//! quiche/http2/decoder/payload_decoders/settings_payload_decoder_test.cc at 0b2bc13f, case for case.

use super::settings_payload_decoder::SettingsPayloadDecoder;
use crate::quiche::http2::core::http2_constants::*;
use crate::quiche::http2::core::http2_structures::*;
use crate::quiche::http2::test_tools::frame_parts::FrameParts;
use crate::quiche::http2::test_tools::http2_constants_test_util::all_http2_settings_parameters;
use crate::quiche::http2::test_tools::http2_frame_builder::Http2FrameBuilder;
use crate::quiche::http2::test_tools::http2_frame_decoder_listener_test_util::FailingHttp2FrameDecoderListener;
use crate::quiche::http2::test_tools::http2_structures_test_util::Randomize;
use crate::quiche::http2::test_tools::payload_decoder_base_test_util::*;
use crate::quiche::http2::test_tools::random_decoder_test_base::RandomDecoderTest;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

collector_listener!(Listener);

impl FailingHttp2FrameDecoderListener for Listener {
    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        assert_eq!(Http2FrameType::SETTINGS, header.r#type, "{header}");
        assert_eq!(0, header.flags, "{header}");
        self.start_frame(header).on_settings_start(header);
    }
    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        self.current().on_setting(setting_fields);
    }
    fn on_settings_end(&mut self) {
        self.end_frame().on_settings_end();
    }
    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        self.start_and_end_frame(header).on_settings_ack(header);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.frame_error(header).on_frame_size_error(header);
    }
}

type SettingsPayloadDecoderTest = AbstractPayloadDecoderTest<SettingsPayloadDecoder, Listener>;

fn new_test() -> SettingsPayloadDecoderTest {
    SettingsPayloadDecoderTest::new(Http2FrameType::SETTINGS, Http2FrameFlag::ACK, true)
}

fn rand_settings_fields(t: &mut SettingsPayloadDecoderTest) -> Http2SettingFields {
    let mut fields = Http2SettingFields::default();
    fields.randomize(t.random());
    fields
}

/// A SETTINGS payload that is not a whole number of settings is an error.
#[test]
fn settings_wrong_size() {
    let mut t = new_test();
    let approve_size = |size: usize| !size.is_multiple_of(Http2SettingFields::ENCODED_SIZE);
    let mut fb = Http2FrameBuilder::new();
    for _ in 0..3 {
        fb.append(&rand_settings_fields(&mut t));
    }
    expect_success(t.verify_detects_frame_size_error_unpadded(0, fb.buffer(), Some(&approve_size)));
}

/// A SETTINGS ACK with a payload is an error.
#[test]
fn settings_akc_wrong_size() {
    let mut t = new_test();
    let approve_size = |size: usize| size != 0;
    let mut fb = Http2FrameBuilder::new();
    for _ in 0..3 {
        fb.append(&rand_settings_fields(&mut t));
    }
    expect_success(t.verify_detects_frame_size_error_unpadded(
        Http2FrameFlag::ACK,
        fb.buffer(),
        Some(&approve_size),
    ));
}

/// SETTINGS must be on stream 0, which the payload decoder does not check.
#[test]
fn settings_ack() {
    let mut t = new_test();
    for stream_id in 0..3 {
        let flags = t.rand_flags() | Http2FrameFlag::ACK;
        let header = Http2FrameHeader::new(0, Http2FrameType::SETTINGS, flags, stream_id);
        t.set_frame_header(&header);
        let expected = FrameParts::new(header);
        expect_success(t.decode_payload_and_validate_several_ways(b"", &expected));
    }
}

/// Several values of each known parameter.
#[test]
fn one_real_setting() {
    let mut t = new_test();
    let values = [0, 1, 0xffff_ffff, t.random().rand32()];
    for param in all_http2_settings_parameters() {
        for value in values {
            let fields = Http2SettingFields::new(param, value);
            let mut fb = Http2FrameBuilder::new();
            fb.append(&fields);
            let flags = t.rand_flags();
            let stream_id = t.rand_stream_id();
            let header =
                Http2FrameHeader::new(fb.size() as u32, Http2FrameType::SETTINGS, flags, stream_id);
            t.set_frame_header(&header);
            let mut expected = FrameParts::new(header);
            expected.append_setting(fields);
            expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
        }
    }
}

/// A SETTINGS frame with many settings.
#[test]
fn many_settings() {
    let mut t = new_test();
    let num_settings = 100;
    let size = Http2SettingFields::ENCODED_SIZE * num_settings;
    let flags = t.rand_flags();
    let stream_id = t.rand_stream_id();
    let header = Http2FrameHeader::new(size as u32, Http2FrameType::SETTINGS, flags, stream_id);
    t.set_frame_header(&header);
    let mut expected = FrameParts::new(header);
    let mut fb = Http2FrameBuilder::new();
    for n in 0..num_settings {
        let fields = Http2SettingFields::new(Http2SettingsParameter(n as u16), t.random().rand32());
        fb.append(&fields);
        expected.append_setting(fields);
    }
    assert_eq!(size, fb.size());
    expect_success(t.decode_payload_and_validate_several_ways(fb.buffer(), &expected));
}
