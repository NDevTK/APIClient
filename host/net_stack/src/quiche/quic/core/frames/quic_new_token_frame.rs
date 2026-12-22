//! quiche/quic/core/frames/quic_new_token_frame.cc at ac027f30: NEW_TOKEN (RFC 9000 §19.7 NEW_TOKEN Frames).

use std::fmt;

use super::bytes_to_hex_string;
use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::QuicControlFrameId;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuicNewTokenFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub token: Vec<u8>,
}

impl Default for QuicNewTokenFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, &[])
    }
}

impl QuicNewTokenFrame {
    pub fn new(control_frame_id: QuicControlFrameId, token: &[u8]) -> Self {
        Self {
            control_frame_id,
            token: token.to_vec(),
        }
    }
}

impl fmt::Display for QuicNewTokenFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, token: {} }}",
            self.control_frame_id,
            bytes_to_hex_string(&self.token)
        )
    }
}
