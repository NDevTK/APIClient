//! quiche/http2/test_tools/frame_parts_collector_listener.cc at ac027f30: FramePartsCollectorListener, a
//! FramePartsCollector that expects every call, for tests of the whole frame decoder.

use std::ops::{Deref, DerefMut};

use super::frame_parts_collector::FramePartsCollector;
use crate::quiche::http2::core::http2_constants::{Http2ErrorCode, Http2FrameType};
use crate::quiche::http2::core::http2_structures::{
    Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2SettingFields,
};
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct FramePartsCollectorListener(FramePartsCollector);

impl Deref for FramePartsCollectorListener {
    type Target = FramePartsCollector;
    fn deref(&self) -> &FramePartsCollector {
        &self.0
    }
}

impl DerefMut for FramePartsCollectorListener {
    fn deref_mut(&mut self) -> &mut FramePartsCollector {
        &mut self.0
    }
}

impl Http2FrameDecoderListener for FramePartsCollectorListener {
    fn on_frame_header(&mut self, header: &Http2FrameHeader) -> bool {
        self.0.expect_frame_header(header);
        true
    }
    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        self.0.start_frame(header).on_data_start(header);
    }
    fn on_data_payload(&mut self, data: &[u8]) {
        self.0.current().on_data_payload(data);
    }
    fn on_data_end(&mut self) {
        self.0.end_frame().on_data_end();
    }
    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        self.0.start_frame(header).on_headers_start(header);
    }
    fn on_headers_priority(&mut self, priority_fields: &Http2PriorityFields) {
        self.0.current().on_headers_priority(priority_fields);
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        self.0.current().on_hpack_fragment(data);
    }
    fn on_headers_end(&mut self) {
        self.0.end_frame().on_headers_end();
    }
    fn on_priority_frame(
        &mut self,
        header: &Http2FrameHeader,
        priority_fields: &Http2PriorityFields,
    ) {
        self.0
            .start_and_end_frame(header)
            .on_priority_frame(header, priority_fields);
    }
    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        self.0.start_frame(header).on_continuation_start(header);
    }
    fn on_continuation_end(&mut self) {
        self.0.end_frame().on_continuation_end();
    }
    fn on_pad_length(&mut self, pad_length: usize) {
        self.0.current().on_pad_length(pad_length);
    }
    fn on_padding(&mut self, padding: &[u8]) {
        self.0.current().on_padding(padding);
    }
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        self.0
            .start_and_end_frame(header)
            .on_rst_stream(header, error_code);
    }
    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        assert_eq!(Http2FrameType::SETTINGS, header.r#type, "{header}");
        assert_eq!(0, header.flags, "{header}");
        self.0.start_frame(header).on_settings_start(header);
    }
    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        self.0.current().on_setting(setting_fields);
    }
    fn on_settings_end(&mut self) {
        self.0.end_frame().on_settings_end();
    }
    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        self.0.start_and_end_frame(header).on_settings_ack(header);
    }
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    ) {
        assert_eq!(Http2FrameType::PUSH_PROMISE, header.r#type);
        self.0
            .start_frame(header)
            .on_push_promise_start(header, promise, total_padding_length);
    }
    fn on_push_promise_end(&mut self) {
        self.0.end_frame().on_push_promise_end();
    }
    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        self.0.start_and_end_frame(header).on_ping(header, ping);
    }
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        self.0.start_and_end_frame(header).on_ping_ack(header, ping);
    }
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        self.0.start_frame(header).on_go_away_start(header, goaway);
    }
    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        self.0.current().on_go_away_opaque_data(data);
    }
    fn on_go_away_end(&mut self) {
        self.0.end_frame().on_go_away_end();
    }
    fn on_window_update(&mut self, header: &Http2FrameHeader, window_size_increment: u32) {
        assert_eq!(Http2FrameType::WINDOW_UPDATE, header.r#type);
        self.0
            .start_and_end_frame(header)
            .on_window_update(header, window_size_increment);
    }
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    ) {
        self.0
            .start_frame(header)
            .on_alt_svc_start(header, origin_length, value_length);
    }
    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        self.0.current().on_alt_svc_origin_data(data);
    }
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        self.0.current().on_alt_svc_value_data(data);
    }
    fn on_alt_svc_end(&mut self) {
        self.0.end_frame().on_alt_svc_end();
    }
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        self.0
            .start_frame(header)
            .on_priority_update_start(header, priority_update);
    }
    fn on_priority_update_payload(&mut self, data: &[u8]) {
        self.0.current().on_priority_update_payload(data);
    }
    fn on_priority_update_end(&mut self) {
        self.0.end_frame().on_priority_update_end();
    }
    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        self.0.start_frame(header).on_unknown_start(header);
    }
    fn on_unknown_payload(&mut self, data: &[u8]) {
        self.0.current().on_unknown_payload(data);
    }
    fn on_unknown_end(&mut self) {
        self.0.end_frame().on_unknown_end();
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        self.0
            .end_frame()
            .on_padding_too_long(header, missing_length);
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.0.frame_error(header).on_frame_size_error(header);
    }
}
