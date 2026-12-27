//! Chromium net/websockets/websocket_errors.h and .cc: the close codes (RFC 6455 §7.4.1 Defined Status Codes) and
//! the net errors that stand for them.

use crate::base::net_errors::*;

pub const NORMAL_CLOSURE: u16 = 1000;
pub const GOING_AWAY: u16 = 1001;
pub const PROTOCOL_ERROR: u16 = 1002;
/// Never on the wire: the close frame had no code.
pub const NO_STATUS_RECEIVED: u16 = 1005;
/// Never on the wire: the connection ended without a close frame.
pub const ABNORMAL_CLOSURE: u16 = 1006;
pub const MESSAGE_TOO_BIG: u16 = 1009;
pub const INTERNAL_SERVER_ERROR: u16 = 1011;
/// Never on the wire: the TLS handshake failed.
pub const TLS_HANDSHAKE: u16 = 1015;

/// WebSocketErrorToNetError, for the codes a frame's parser answers.
pub fn websocket_error_to_net_error(error: u16) -> NetError {
    match error {
        PROTOCOL_ERROR => ERR_WS_PROTOCOL_ERROR,
        MESSAGE_TOO_BIG => ERR_MSG_TOO_BIG,
        _ => unreachable!("the frame parser answers no code {error}"),
    }
}
