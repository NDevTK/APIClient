//! quiche/http2/test_tools/http2_constants_test_util.cc at 0b2bc13f: every known error code and settings
//! parameter, and the flags each frame type defines.

use crate::quiche::http2::core::http2_constants::{
    Http2ErrorCode, Http2FrameFlag, Http2FrameType, Http2SettingsParameter,
    is_supported_http2_frame_type,
};

pub fn all_http2_error_codes() -> Vec<Http2ErrorCode> {
    vec![
        Http2ErrorCode::HTTP2_NO_ERROR,
        Http2ErrorCode::PROTOCOL_ERROR,
        Http2ErrorCode::INTERNAL_ERROR,
        Http2ErrorCode::FLOW_CONTROL_ERROR,
        Http2ErrorCode::SETTINGS_TIMEOUT,
        Http2ErrorCode::STREAM_CLOSED,
        Http2ErrorCode::FRAME_SIZE_ERROR,
        Http2ErrorCode::REFUSED_STREAM,
        Http2ErrorCode::CANCEL,
        Http2ErrorCode::COMPRESSION_ERROR,
        Http2ErrorCode::CONNECT_ERROR,
        Http2ErrorCode::ENHANCE_YOUR_CALM,
        Http2ErrorCode::INADEQUATE_SECURITY,
        Http2ErrorCode::HTTP_1_1_REQUIRED,
    ]
}

pub fn all_http2_settings_parameters() -> Vec<Http2SettingsParameter> {
    vec![
        Http2SettingsParameter::HEADER_TABLE_SIZE,
        Http2SettingsParameter::ENABLE_PUSH,
        Http2SettingsParameter::MAX_CONCURRENT_STREAMS,
        Http2SettingsParameter::INITIAL_WINDOW_SIZE,
        Http2SettingsParameter::MAX_FRAME_SIZE,
        Http2SettingsParameter::MAX_HEADER_LIST_SIZE,
    ]
}

/// The flags defined for `r#type`; none for a type without flags, PRIORITY_UPDATE and an unknown type.
pub fn known_flags_mask_for_frame_type(r#type: Http2FrameType) -> u8 {
    match r#type {
        Http2FrameType::DATA => Http2FrameFlag::END_STREAM | Http2FrameFlag::PADDED,
        Http2FrameType::HEADERS => {
            Http2FrameFlag::END_STREAM
                | Http2FrameFlag::END_HEADERS
                | Http2FrameFlag::PADDED
                | Http2FrameFlag::PRIORITY
        }
        Http2FrameType::SETTINGS | Http2FrameType::PING => Http2FrameFlag::ACK,
        Http2FrameType::PUSH_PROMISE => Http2FrameFlag::END_HEADERS | Http2FrameFlag::PADDED,
        Http2FrameType::CONTINUATION => Http2FrameFlag::END_HEADERS,
        _ => 0x00,
    }
}

/// The flags a known frame type does not define; none for an unknown type, whose flags are kept.
pub fn invalid_flag_mask_for_frame_type(r#type: Http2FrameType) -> u8 {
    if is_supported_http2_frame_type(u32::from(r#type.0)) {
        return !known_flags_mask_for_frame_type(r#type);
    }
    0x00
}
