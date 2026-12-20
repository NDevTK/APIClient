//! quiche/http2/core/spdy_no_op_visitor.cc at 0b2bc13f: a deframer visitor, debug visitor and headers handler
//! that ignores every call, for tests and the fuzz target that need one. Its own handler is itself, and it calls
//! every unknown frame valid.

use super::http2_frame_decoder_adapter::{SpdyFramerError, SpdyFramerVisitorInterface};
use super::spdy_alt_svc_wire_format::AlternativeServiceVector;
use super::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use super::spdy_protocol::{
    SpdyErrorCode, SpdyFrameType, SpdyFramerDebugVisitorInterface, SpdyPingId, SpdySettingsId,
    SpdyStreamId,
};

#[derive(Default)]
pub struct SpdyNoOpVisitor;

impl SpdyFramerVisitorInterface for SpdyNoOpVisitor {
    fn on_error(&mut self, _error: SpdyFramerError, _detailed_error: &str) {}
    fn on_header_frame_start(&mut self, _stream_id: SpdyStreamId) {}
    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface {
        self
    }
    fn on_header_frame_end(&mut self, _stream_id: SpdyStreamId) {}
    fn on_data_frame_header(&mut self, _stream_id: SpdyStreamId, _length: usize, _fin: bool) {}
    fn on_stream_frame_data(&mut self, _stream_id: SpdyStreamId, _data: &[u8]) {}
    fn on_stream_end(&mut self, _stream_id: SpdyStreamId) {}
    fn on_stream_padding(&mut self, _stream_id: SpdyStreamId, _len: usize) {}
    fn on_rst_stream(&mut self, _stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {}
    fn on_setting(&mut self, _id: SpdySettingsId, _value: u32) {}
    fn on_ping(&mut self, _unique_id: SpdyPingId, _is_ack: bool) {}
    fn on_settings_end(&mut self) {}
    fn on_settings_ack(&mut self) {}
    fn on_go_away(&mut self, _last_accepted_stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {}
    fn on_headers(
        &mut self,
        _stream_id: SpdyStreamId,
        _payload_length: usize,
        _has_priority: bool,
        _weight: i32,
        _parent_stream_id: SpdyStreamId,
        _exclusive: bool,
        _fin: bool,
        _end: bool,
    ) {
    }
    fn on_window_update(&mut self, _stream_id: SpdyStreamId, _delta_window_size: i32) {}
    fn on_push_promise(
        &mut self,
        _stream_id: SpdyStreamId,
        _promised_stream_id: SpdyStreamId,
        _end: bool,
    ) {
    }
    fn on_continuation(&mut self, _stream_id: SpdyStreamId, _payload_size: usize, _end: bool) {}
    fn on_alt_svc(
        &mut self,
        _stream_id: SpdyStreamId,
        _origin: &[u8],
        _altsvc_vector: &AlternativeServiceVector,
    ) {
    }
    fn on_priority(
        &mut self,
        _stream_id: SpdyStreamId,
        _parent_stream_id: SpdyStreamId,
        _weight: i32,
        _exclusive: bool,
    ) {
    }
    fn on_priority_update(
        &mut self,
        _prioritized_stream_id: SpdyStreamId,
        _priority_field_value: &[u8],
    ) {
    }
    fn on_unknown_frame(&mut self, _stream_id: SpdyStreamId, _frame_type: u8) -> bool {
        true
    }
    fn on_unknown_frame_start(
        &mut self,
        _stream_id: SpdyStreamId,
        _length: usize,
        _frame_type: u8,
        _flags: u8,
    ) {
    }
    fn on_unknown_frame_payload(&mut self, _stream_id: SpdyStreamId, _payload: &[u8]) {}
}

impl SpdyFramerDebugVisitorInterface for SpdyNoOpVisitor {
    fn on_send_compressed_frame(
        &mut self,
        _stream_id: SpdyStreamId,
        _frame_type: SpdyFrameType,
        _payload_len: usize,
        _frame_len: usize,
    ) {
    }
    fn on_receive_compressed_frame(
        &mut self,
        _stream_id: SpdyStreamId,
        _frame_type: SpdyFrameType,
        _frame_len: usize,
    ) {
    }
}

impl SpdyHeadersHandlerInterface for SpdyNoOpVisitor {
    fn on_header_block_start(&mut self) {}
    fn on_header(&mut self, _key: &[u8], _value: &[u8]) {}
    fn on_header_block_end(
        &mut self,
        _uncompressed_header_bytes: usize,
        _compressed_header_bytes: usize,
    ) {
    }
}
