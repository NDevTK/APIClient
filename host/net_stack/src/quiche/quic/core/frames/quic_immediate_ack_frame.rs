//! quiche/quic/core/frames/quic_immediate_ack_frame.cc at 0b2bc13f: IMMEDIATE_ACK (draft-ietf-quic-ack-frequency).

use std::fmt;

/// Asks the receiver to ack at once. Not retransmittable.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct QuicImmediateAckFrame;

impl fmt::Display for QuicImmediateAckFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{{ }}")
    }
}
