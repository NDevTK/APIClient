//! quiche/quic/core/frames/quic_ping_frame.cc at ac027f30: PING (RFC 9000 §19.2 PING Frames).

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::QuicControlFrameId;

/// A ping frame has no payload, yet is retransmittable and acked like other frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicPingFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
}

impl Default for QuicPingFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID)
    }
}

impl QuicPingFrame {
    pub fn new(control_frame_id: QuicControlFrameId) -> Self {
        Self { control_frame_id }
    }
}

impl fmt::Display for QuicPingFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{{ control_frame_id: {} }}", self.control_frame_id)
    }
}
