//! quiche/http2/decoder/http2_frame_decoder_listener.cc at ac027f30: the interface through which the frame
//! decoder reports decoded frames, and the listener that ignores them.
//!
//! The listener keeps what it needs; the decoder keeps only what decoding needs, so each call carries only new
//! data. The calls let a listener reconstruct the serialized frames exactly, except for reserved bits, which are
//! cleared before any call. A `&[u8]` argument may be empty, which means nothing.
//!
//! quiche's FrameDecoderState holds a listener pointer the listener may swap for the no-op listener after an
//! error. Here the decoder borrows the listener for each call to `decode_frame`, so a listener that stops
//! listening after an error ignores the calls itself.

use crate::quiche::http2::core::http2_constants::Http2ErrorCode;
use crate::quiche::http2::core::http2_structures::{
    Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2SettingFields,
};

pub trait Http2FrameDecoderListener {
    /// Called once every frame's common header is decoded, before any other call for the frame. Returning false
    /// makes the decoder discard the frame's payload and report DecodeError.
    fn on_frame_header(&mut self, header: &Http2FrameHeader) -> bool;

    /// A DATA frame: then on_pad_length if PADDED, on_data_payload for the non-padding payload as it arrives,
    /// on_padding if the Pad Length is non-zero, and on_data_end last.
    fn on_data_start(&mut self, header: &Http2FrameHeader);
    fn on_data_payload(&mut self, data: &[u8]);
    /// The whole DATA frame has been decoded; with END_STREAM it is the stream's last data.
    fn on_data_end(&mut self);

    /// A HEADERS frame: then on_pad_length if PADDED, on_headers_priority if PRIORITY, on_hpack_fragment for the
    /// rest of the non-padding payload, on_padding if the Pad Length is non-zero, and on_headers_end last, which
    /// ends the HPACK block only with END_HEADERS.
    fn on_headers_start(&mut self, header: &Http2FrameHeader);
    fn on_headers_priority(&mut self, priority_fields: &Http2PriorityFields);
    /// Some or all of an HPACK block, from a HEADERS, PUSH_PROMISE or CONTINUATION frame.
    fn on_hpack_fragment(&mut self, data: &[u8]);
    fn on_headers_end(&mut self);

    fn on_priority_frame(
        &mut self,
        header: &Http2FrameHeader,
        priority_fields: &Http2PriorityFields,
    );

    /// A CONTINUATION frame: then on_hpack_fragment for its payload and on_continuation_end last, which ends the
    /// HPACK block only if this header has END_HEADERS.
    fn on_continuation_start(&mut self, header: &Http2FrameHeader);
    fn on_continuation_end(&mut self);

    /// The Pad Length field of a DATA or HEADERS frame; PUSH_PROMISE reports it in on_push_promise_start.
    fn on_pad_length(&mut self, pad_length: usize);
    fn on_padding(&mut self, padding: &[u8]);

    /// The only call for a RST_STREAM frame.
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode);

    /// A SETTINGS frame without ACK: then on_setting per parameter and on_settings_end last. The stream id has
    /// not been checked.
    fn on_settings_start(&mut self, header: &Http2FrameHeader);
    fn on_setting(&mut self, setting_fields: &Http2SettingFields);
    fn on_settings_end(&mut self);
    /// The only call for a SETTINGS frame with ACK.
    fn on_settings_ack(&mut self, header: &Http2FrameHeader);

    /// A PUSH_PROMISE frame, once its Promised Stream ID is decoded; `total_padding_length` is Pad Length + 1, or
    /// 0 when unpadded. Then on_hpack_fragment, on_padding if there is padding beyond the Pad Length field, and
    /// on_push_promise_end last.
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    );
    fn on_push_promise_end(&mut self);

    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields);
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields);

    /// A GOAWAY frame's fixed fields: then on_go_away_opaque_data and on_go_away_end last.
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields);
    fn on_go_away_opaque_data(&mut self, data: &[u8]);
    fn on_go_away_end(&mut self);

    /// A whole WINDOW_UPDATE frame; a zero increment has not been refused. Stream 0 is the connection's window.
    fn on_window_update(&mut self, header: &Http2FrameHeader, window_size_increment: u32);

    /// An ALTSVC frame's header and origin length, either length possibly zero: then on_alt_svc_origin_data,
    /// on_alt_svc_value_data and on_alt_svc_end last. Neither field is interpreted.
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    );
    fn on_alt_svc_origin_data(&mut self, data: &[u8]);
    fn on_alt_svc_value_data(&mut self, data: &[u8]);
    fn on_alt_svc_end(&mut self);

    /// A PRIORITY_UPDATE frame's Prioritized Stream ID: then on_priority_update_payload with the Priority Field
    /// Value and on_priority_update_end last.
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    );
    fn on_priority_update_payload(&mut self, data: &[u8]);
    fn on_priority_update_end(&mut self);

    /// A frame of a type the decoder does not know: then on_unknown_payload and on_unknown_end last.
    fn on_unknown_start(&mut self, header: &Http2FrameHeader);
    fn on_unknown_payload(&mut self, data: &[u8]);
    fn on_unknown_end(&mut self);

    /// The Pad Length exceeds what the payload holds, a connection error of type PROTOCOL_ERROR (RFC 9113 §6.1
    /// DATA). `missing_length` is how many bytes short the payload is.
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize);

    /// The payload is too long or too short for its type or the maximum size (RFC 9113 §4.2 Frame Size).
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader);
}

/// Does nothing for each call; accepts every frame header.
#[derive(Default)]
pub struct Http2FrameDecoderNoOpListener;

impl Http2FrameDecoderListener for Http2FrameDecoderNoOpListener {
    fn on_frame_header(&mut self, _header: &Http2FrameHeader) -> bool {
        true
    }
    fn on_data_start(&mut self, _header: &Http2FrameHeader) {}
    fn on_data_payload(&mut self, _data: &[u8]) {}
    fn on_data_end(&mut self) {}
    fn on_headers_start(&mut self, _header: &Http2FrameHeader) {}
    fn on_headers_priority(&mut self, _priority_fields: &Http2PriorityFields) {}
    fn on_hpack_fragment(&mut self, _data: &[u8]) {}
    fn on_headers_end(&mut self) {}
    fn on_priority_frame(
        &mut self,
        _header: &Http2FrameHeader,
        _priority_fields: &Http2PriorityFields,
    ) {
    }
    fn on_continuation_start(&mut self, _header: &Http2FrameHeader) {}
    fn on_continuation_end(&mut self) {}
    fn on_pad_length(&mut self, _pad_length: usize) {}
    fn on_padding(&mut self, _padding: &[u8]) {}
    fn on_rst_stream(&mut self, _header: &Http2FrameHeader, _error_code: Http2ErrorCode) {}
    fn on_settings_start(&mut self, _header: &Http2FrameHeader) {}
    fn on_setting(&mut self, _setting_fields: &Http2SettingFields) {}
    fn on_settings_end(&mut self) {}
    fn on_settings_ack(&mut self, _header: &Http2FrameHeader) {}
    fn on_push_promise_start(
        &mut self,
        _header: &Http2FrameHeader,
        _promise: &Http2PushPromiseFields,
        _total_padding_length: usize,
    ) {
    }
    fn on_push_promise_end(&mut self) {}
    fn on_ping(&mut self, _header: &Http2FrameHeader, _ping: &Http2PingFields) {}
    fn on_ping_ack(&mut self, _header: &Http2FrameHeader, _ping: &Http2PingFields) {}
    fn on_go_away_start(&mut self, _header: &Http2FrameHeader, _goaway: &Http2GoAwayFields) {}
    fn on_go_away_opaque_data(&mut self, _data: &[u8]) {}
    fn on_go_away_end(&mut self) {}
    fn on_window_update(&mut self, _header: &Http2FrameHeader, _window_size_increment: u32) {}
    fn on_alt_svc_start(
        &mut self,
        _header: &Http2FrameHeader,
        _origin_length: usize,
        _value_length: usize,
    ) {
    }
    fn on_alt_svc_origin_data(&mut self, _data: &[u8]) {}
    fn on_alt_svc_value_data(&mut self, _data: &[u8]) {}
    fn on_alt_svc_end(&mut self) {}
    fn on_priority_update_start(
        &mut self,
        _header: &Http2FrameHeader,
        _priority_update: &Http2PriorityUpdateFields,
    ) {
    }
    fn on_priority_update_payload(&mut self, _data: &[u8]) {}
    fn on_priority_update_end(&mut self) {}
    fn on_unknown_start(&mut self, _header: &Http2FrameHeader) {}
    fn on_unknown_payload(&mut self, _data: &[u8]) {}
    fn on_unknown_end(&mut self) {}
    fn on_padding_too_long(&mut self, _header: &Http2FrameHeader, _missing_length: usize) {}
    fn on_frame_size_error(&mut self, _header: &Http2FrameHeader) {}
}
