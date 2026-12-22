//! quiche/quic/core/frames/quic_handshake_done_frame.cc at ac027f30: HANDSHAKE_DONE (RFC 9000 §19.20
//! HANDSHAKE_DONE Frames).

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::QuicControlFrameId;

/// A HANDSHAKE_DONE frame has no payload, yet is retransmittable and acked like other frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicHandshakeDoneFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
}

impl Default for QuicHandshakeDoneFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID)
    }
}

impl QuicHandshakeDoneFrame {
    pub fn new(control_frame_id: QuicControlFrameId) -> Self {
        Self { control_frame_id }
    }
}

impl fmt::Display for QuicHandshakeDoneFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{{ control_frame_id: {} }}", self.control_frame_id)
    }
}
