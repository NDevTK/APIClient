//! quiche/http2/test_tools/http2_frame_decoder_listener_test_util.cc at ac027f30:
//! FailingHttp2FrameDecoderListener, whose every call fails the test, so a test overrides only the calls it
//! expects.
//!
//! C++ subclasses override a base's virtual methods. Here a listener implements this trait, overriding the calls
//! it expects, and every implementor is an Http2FrameDecoderListener through the impl below. gtest's ADD_FAILURE
//! and FAIL are a panic. LoggingHttp2FrameDecoderListener is ported with its first user.

use crate::quiche::http2::core::http2_constants::Http2ErrorCode;
use crate::quiche::http2::core::http2_structures::{
    Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2SettingFields,
};
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

pub trait FailingHttp2FrameDecoderListener {
    fn on_frame_header(&mut self, header: &Http2FrameHeader) -> bool {
        panic!("OnFrameHeader: {header}");
    }
    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        panic!("OnDataStart: {header}");
    }
    fn on_data_payload(&mut self, data: &[u8]) {
        panic!("OnDataPayload: len={}", data.len());
    }
    fn on_data_end(&mut self) {
        panic!("OnDataEnd");
    }
    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        panic!("OnHeadersStart: {header}");
    }
    fn on_headers_priority(&mut self, priority_fields: &Http2PriorityFields) {
        panic!("OnHeadersPriority: {priority_fields}");
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        panic!("OnHpackFragment: len={}", data.len());
    }
    fn on_headers_end(&mut self) {
        panic!("OnHeadersEnd");
    }
    fn on_priority_frame(
        &mut self,
        header: &Http2FrameHeader,
        priority_fields: &Http2PriorityFields,
    ) {
        panic!("OnPriorityFrame: {header}; priority: {priority_fields}");
    }
    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        panic!("OnContinuationStart: {header}");
    }
    fn on_continuation_end(&mut self) {
        panic!("OnContinuationEnd");
    }
    fn on_pad_length(&mut self, pad_length: usize) {
        panic!("OnPadLength: trailing_length={pad_length}");
    }
    fn on_padding(&mut self, padding: &[u8]) {
        panic!("OnPadding: skipped_length={}", padding.len());
    }
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        panic!("OnRstStream: {header}; code={error_code}");
    }
    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        panic!("OnSettingsStart: {header}");
    }
    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        panic!("OnSetting: {setting_fields}");
    }
    fn on_settings_end(&mut self) {
        panic!("OnSettingsEnd");
    }
    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        panic!("OnSettingsAck: {header}");
    }
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    ) {
        panic!(
            "OnPushPromiseStart: {header}; promise: {promise}; total_padding_length: {total_padding_length}"
        );
    }
    fn on_push_promise_end(&mut self) {
        panic!("OnPushPromiseEnd");
    }
    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        panic!("OnPing: {header}; ping: {ping}");
    }
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        panic!("OnPingAck: {header}; ping: {ping}");
    }
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        panic!("OnGoAwayStart: {header}; goaway: {goaway}");
    }
    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        panic!("OnGoAwayOpaqueData: len={}", data.len());
    }
    fn on_go_away_end(&mut self) {
        panic!("OnGoAwayEnd");
    }
    fn on_window_update(&mut self, header: &Http2FrameHeader, window_size_increment: u32) {
        panic!("OnWindowUpdate: {header}; increment={window_size_increment}");
    }
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    ) {
        panic!(
            "OnAltSvcStart: {header}; origin_length: {origin_length}; value_length: {value_length}"
        );
    }
    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        panic!("OnAltSvcOriginData: len={}", data.len());
    }
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        panic!("OnAltSvcValueData: len={}", data.len());
    }
    fn on_alt_svc_end(&mut self) {
        panic!("OnAltSvcEnd");
    }
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        panic!(
            "OnPriorityUpdateStart: {header}; prioritized_stream_id: {}",
            priority_update.prioritized_stream_id
        );
    }
    fn on_priority_update_payload(&mut self, data: &[u8]) {
        panic!("OnPriorityUpdatePayload: len={}", data.len());
    }
    fn on_priority_update_end(&mut self) {
        panic!("OnPriorityUpdateEnd");
    }
    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        panic!("OnUnknownStart: {header}");
    }
    fn on_unknown_payload(&mut self, data: &[u8]) {
        panic!("OnUnknownPayload: len={}", data.len());
    }
    fn on_unknown_end(&mut self) {
        panic!("OnUnknownEnd");
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        panic!("OnPaddingTooLong: {header}; missing_length: {missing_length}");
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        panic!("OnFrameSizeError: {header}");
    }
}

impl<T: FailingHttp2FrameDecoderListener> Http2FrameDecoderListener for T {
    fn on_frame_header(&mut self, header: &Http2FrameHeader) -> bool {
        FailingHttp2FrameDecoderListener::on_frame_header(self, header)
    }
    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_data_start(self, header)
    }
    fn on_data_payload(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_data_payload(self, data)
    }
    fn on_data_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_data_end(self)
    }
    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_headers_start(self, header)
    }
    fn on_headers_priority(&mut self, priority_fields: &Http2PriorityFields) {
        FailingHttp2FrameDecoderListener::on_headers_priority(self, priority_fields)
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_hpack_fragment(self, data)
    }
    fn on_headers_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_headers_end(self)
    }
    fn on_priority_frame(
        &mut self,
        header: &Http2FrameHeader,
        priority_fields: &Http2PriorityFields,
    ) {
        FailingHttp2FrameDecoderListener::on_priority_frame(self, header, priority_fields)
    }
    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_continuation_start(self, header)
    }
    fn on_continuation_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_continuation_end(self)
    }
    fn on_pad_length(&mut self, pad_length: usize) {
        FailingHttp2FrameDecoderListener::on_pad_length(self, pad_length)
    }
    fn on_padding(&mut self, padding: &[u8]) {
        FailingHttp2FrameDecoderListener::on_padding(self, padding)
    }
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        FailingHttp2FrameDecoderListener::on_rst_stream(self, header, error_code)
    }
    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_settings_start(self, header)
    }
    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        FailingHttp2FrameDecoderListener::on_setting(self, setting_fields)
    }
    fn on_settings_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_settings_end(self)
    }
    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_settings_ack(self, header)
    }
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    ) {
        FailingHttp2FrameDecoderListener::on_push_promise_start(
            self,
            header,
            promise,
            total_padding_length,
        )
    }
    fn on_push_promise_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_push_promise_end(self)
    }
    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        FailingHttp2FrameDecoderListener::on_ping(self, header, ping)
    }
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        FailingHttp2FrameDecoderListener::on_ping_ack(self, header, ping)
    }
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        FailingHttp2FrameDecoderListener::on_go_away_start(self, header, goaway)
    }
    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_go_away_opaque_data(self, data)
    }
    fn on_go_away_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_go_away_end(self)
    }
    fn on_window_update(&mut self, header: &Http2FrameHeader, window_size_increment: u32) {
        FailingHttp2FrameDecoderListener::on_window_update(self, header, window_size_increment)
    }
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    ) {
        FailingHttp2FrameDecoderListener::on_alt_svc_start(
            self,
            header,
            origin_length,
            value_length,
        )
    }
    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_alt_svc_origin_data(self, data)
    }
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_alt_svc_value_data(self, data)
    }
    fn on_alt_svc_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_alt_svc_end(self)
    }
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        FailingHttp2FrameDecoderListener::on_priority_update_start(self, header, priority_update)
    }
    fn on_priority_update_payload(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_priority_update_payload(self, data)
    }
    fn on_priority_update_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_priority_update_end(self)
    }
    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_unknown_start(self, header)
    }
    fn on_unknown_payload(&mut self, data: &[u8]) {
        FailingHttp2FrameDecoderListener::on_unknown_payload(self, data)
    }
    fn on_unknown_end(&mut self) {
        FailingHttp2FrameDecoderListener::on_unknown_end(self)
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        FailingHttp2FrameDecoderListener::on_padding_too_long(self, header, missing_length)
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        FailingHttp2FrameDecoderListener::on_frame_size_error(self, header)
    }
}

/// The listener that fails on every call.
#[derive(Default)]
pub struct FailingListener;

impl FailingHttp2FrameDecoderListener for FailingListener {}
