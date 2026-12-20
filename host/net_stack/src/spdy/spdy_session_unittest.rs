//! Chromium net/spdy/spdy_session_unittest.cc at 155.0.8059.84.
//!
//! Not ported: MapFramerErrorToProtocolError.MapsValues and MapRstStreamStatusToProtocolError.MapsValues, whose
//! functions feed only a histogram.

use super::spdy_session::*;
use crate::base::net_errors::*;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_protocol::SpdyErrorCode;

#[test]
fn map_framer_error_to_net_error_maps_value() {
    assert_eq!(
        ERR_HTTP2_PROTOCOL_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME)
    );
    assert_eq!(
        ERR_HTTP2_COMPRESSION_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_DECOMPRESS_FAILURE)
    );
    assert_eq!(
        ERR_HTTP2_FRAME_SIZE_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_CONTROL_PAYLOAD_TOO_LARGE)
    );
    assert_eq!(
        ERR_HTTP2_FRAME_SIZE_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_OVERSIZED_PAYLOAD)
    );
}

#[test]
fn map_net_error_to_go_away_status_maps_value() {
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_INADEQUATE_SECURITY,
        map_net_error_to_go_away_status(ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_FLOW_CONTROL_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_PROTOCOL_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_COMPRESSION_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_COMPRESSION_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_FRAME_SIZE_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_FRAME_SIZE_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        map_net_error_to_go_away_status(ERR_UNEXPECTED)
    );
}
