//! Chromium net/spdy/spdy_session.cc at 155.0.8059.84: an HTTP/2 session over one connection.
//!
//! SpdyProtocolErrorDetails, MapFramerErrorToProtocolError and MapRstStreamStatusToProtocolError are not ported:
//! their values feed only the Net.SpdySessionErrorDetails2 histogram.

use crate::base::net_errors::*;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_protocol::SpdyErrorCode;

/// MapFramerErrorToNetError: the net error a session closes with on a framing error; `err` is not LAST_ERROR.
pub fn map_framer_error_to_net_error(err: SpdyFramerError) -> NetError {
    use SpdyFramerError::*;
    match err {
        SPDY_NO_ERROR => OK,
        SPDY_INVALID_CONTROL_FRAME => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_CONTROL_PAYLOAD_TOO_LARGE => ERR_HTTP2_FRAME_SIZE_ERROR,
        SPDY_DECOMPRESS_FAILURE
        | SPDY_HPACK_INDEX_VARINT_ERROR
        | SPDY_HPACK_NAME_LENGTH_VARINT_ERROR
        | SPDY_HPACK_VALUE_LENGTH_VARINT_ERROR
        | SPDY_HPACK_NAME_TOO_LONG
        | SPDY_HPACK_VALUE_TOO_LONG
        | SPDY_HPACK_NAME_HUFFMAN_ERROR
        | SPDY_HPACK_VALUE_HUFFMAN_ERROR
        | SPDY_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE
        | SPDY_HPACK_INVALID_INDEX
        | SPDY_HPACK_INVALID_NAME_INDEX
        | SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED
        | SPDY_HPACK_INITIAL_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK
        | SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING
        | SPDY_HPACK_TRUNCATED_BLOCK
        | SPDY_HPACK_FRAGMENT_TOO_LONG
        | SPDY_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT => ERR_HTTP2_COMPRESSION_ERROR,
        SPDY_STOP_PROCESSING => ERR_HTTP2_COMPRESSION_ERROR,
        SPDY_INVALID_PADDING => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_INVALID_DATA_FRAME_FLAGS => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_UNEXPECTED_FRAME => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_INTERNAL_FRAMER_ERROR => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_INVALID_CONTROL_FRAME_SIZE => ERR_HTTP2_FRAME_SIZE_ERROR,
        SPDY_INVALID_STREAM_ID => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_OVERSIZED_PAYLOAD => ERR_HTTP2_FRAME_SIZE_ERROR,
        LAST_ERROR => unreachable!("LAST_ERROR is past the framer's errors"),
    }
}

/// MapNetErrorToGoAwayStatus: the GOAWAY error code a session sends when it closes with `err`.
pub fn map_net_error_to_go_away_status(err: NetError) -> SpdyErrorCode {
    match err {
        OK => SpdyErrorCode::ERROR_CODE_NO_ERROR,
        ERR_HTTP2_PROTOCOL_ERROR => SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        ERR_HTTP2_FLOW_CONTROL_ERROR => SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
        ERR_HTTP2_FRAME_SIZE_ERROR => SpdyErrorCode::ERROR_CODE_FRAME_SIZE_ERROR,
        ERR_HTTP2_COMPRESSION_ERROR => SpdyErrorCode::ERROR_CODE_COMPRESSION_ERROR,
        ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY => SpdyErrorCode::ERROR_CODE_INADEQUATE_SECURITY,
        _ => SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
    }
}
