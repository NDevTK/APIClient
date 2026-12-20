//! quiche/quic/core/frames/quic_path_challenge_frame.cc at 0b2bc13f: PATH_CHALLENGE (RFC 9000 §19.17 PATH_CHALLENGE
//! Frames).

use std::fmt;

use super::bytes_to_hex_string;
use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicPathFrameBuffer};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicPathChallengeFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub data_buffer: QuicPathFrameBuffer,
}

impl Default for QuicPathChallengeFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, &QuicPathFrameBuffer::default())
    }
}

impl QuicPathChallengeFrame {
    pub fn new(control_frame_id: QuicControlFrameId, data_buff: &QuicPathFrameBuffer) -> Self {
        Self {
            control_frame_id,
            data_buffer: *data_buff,
        }
    }
}

impl fmt::Display for QuicPathChallengeFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, data: {} }}",
            self.control_frame_id,
            bytes_to_hex_string(&self.data_buffer)
        )
    }
}
