//! quiche/quic/core/frames/quic_retire_connection_id_frame.cc at ac027f30: RETIRE_CONNECTION_ID (RFC 9000
//! §19.16 RETIRE_CONNECTION_ID Frames).

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicConnectionIdSequenceNumber, QuicControlFrameId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicRetireConnectionIdFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub sequence_number: QuicConnectionIdSequenceNumber,
}

impl Default for QuicRetireConnectionIdFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, 0)
    }
}

impl QuicRetireConnectionIdFrame {
    pub fn new(
        control_frame_id: QuicControlFrameId,
        sequence_number: QuicConnectionIdSequenceNumber,
    ) -> Self {
        Self {
            control_frame_id,
            sequence_number,
        }
    }
}

impl fmt::Display for QuicRetireConnectionIdFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, sequence_number: {} }}",
            self.control_frame_id, self.sequence_number
        )
    }
}
