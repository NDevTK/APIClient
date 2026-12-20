//! quiche/quic/core/frames/quic_new_connection_id_frame.cc at 0b2bc13f: NEW_CONNECTION_ID (RFC 9000 §19.15
//! NEW_CONNECTION_ID Frames).

use std::fmt;

use crate::quiche::quic::core::quic_connection_id::{QuicConnectionId, empty_quic_connection_id};
use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{
    QuicConnectionIdSequenceNumber, QuicControlFrameId, STATELESS_RESET_TOKEN_LENGTH,
    StatelessResetToken,
};

#[derive(Clone, Debug)]
pub struct QuicNewConnectionIdFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub connection_id: QuicConnectionId,
    pub sequence_number: QuicConnectionIdSequenceNumber,
    pub stateless_reset_token: StatelessResetToken,
    pub retire_prior_to: u64,
}

impl Default for QuicNewConnectionIdFrame {
    fn default() -> Self {
        Self {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            connection_id: empty_quic_connection_id(),
            sequence_number: 0,
            stateless_reset_token: [0; STATELESS_RESET_TOKEN_LENGTH],
            retire_prior_to: 0,
        }
    }
}

impl QuicNewConnectionIdFrame {
    /// A frame this endpoint sends, which retires only sequence numbers below its own.
    pub fn new(
        control_frame_id: QuicControlFrameId,
        connection_id: QuicConnectionId,
        sequence_number: QuicConnectionIdSequenceNumber,
        stateless_reset_token: StatelessResetToken,
        retire_prior_to: u64,
    ) -> Self {
        debug_assert!(
            retire_prior_to <= sequence_number,
            "retire_prior_to {retire_prior_to} above sequence_number {sequence_number}"
        );
        Self {
            control_frame_id,
            connection_id,
            sequence_number,
            stateless_reset_token,
            retire_prior_to,
        }
    }
}

impl fmt::Display for QuicNewConnectionIdFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, connection_id: {}, sequence_number: {}, retire_prior_to: {} }}",
            self.control_frame_id, self.connection_id, self.sequence_number, self.retire_prior_to
        )
    }
}
