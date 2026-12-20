//! quiche/quic/core/frames/quic_ack_frequency_frame.cc at 0b2bc13f: ACK_FREQUENCY (draft-ietf-quic-ack-frequency),
//! the sender's control of acknowledgement delays.

use std::fmt;

use crate::quiche::quic::core::quic_constants::{
    DEFAULT_PEER_DELAYED_ACK_TIME_MS, INVALID_CONTROL_FRAME_ID,
};
use crate::quiche::quic::core::quic_time::QuicTimeDelta;
use crate::quiche::quic::core::quic_types::QuicControlFrameId;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicAckFrequencyFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    /// The sender's numbering of its ACK_FREQUENCY frames, so a receiver ignores stale ones.
    pub sequence_number: u64,
    /// The most ack-eliciting packets that need no acknowledgement.
    pub ack_eliciting_threshold: u64,
    /// The longest an ack may be delayed.
    pub requested_max_ack_delay: QuicTimeDelta,
    /// The out-of-order packets that trigger an immediate ack; 0 acks none immediately.
    pub reordering_threshold: u64,
}

impl Default for QuicAckFrequencyFrame {
    fn default() -> Self {
        Self {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            sequence_number: 0,
            ack_eliciting_threshold: 1,
            requested_max_ack_delay: QuicTimeDelta::from_milliseconds(
                DEFAULT_PEER_DELAYED_ACK_TIME_MS,
            ),
            reordering_threshold: 1,
        }
    }
}

impl QuicAckFrequencyFrame {
    pub fn new(
        control_frame_id: QuicControlFrameId,
        sequence_number: u64,
        ack_eliciting_threshold: u64,
        requested_max_ack_delay: QuicTimeDelta,
        reordering_threshold: u64,
    ) -> Self {
        Self {
            control_frame_id,
            sequence_number,
            ack_eliciting_threshold,
            requested_max_ack_delay,
            reordering_threshold,
        }
    }
}

impl fmt::Display for QuicAckFrequencyFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, sequence_number: {}, ack_eliciting_threshold: {}, \
             requested_max_ack_delay_ms: {}, reordering_threshold: {} }}",
            self.control_frame_id,
            self.sequence_number,
            self.ack_eliciting_threshold,
            self.requested_max_ack_delay.to_milliseconds(),
            self.reordering_threshold
        )
    }
}
