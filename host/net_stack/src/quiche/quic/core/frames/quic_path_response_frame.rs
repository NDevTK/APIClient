//! quiche/quic/core/frames/quic_path_response_frame.cc at ac027f30: PATH_RESPONSE (RFC 9000 §19.18 PATH_RESPONSE
//! Frames).

use std::fmt;

use super::bytes_to_hex_string;
use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicPathFrameBuffer};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicPathResponseFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub data_buffer: QuicPathFrameBuffer,
}

impl Default for QuicPathResponseFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, &QuicPathFrameBuffer::default())
    }
}

impl QuicPathResponseFrame {
    pub fn new(control_frame_id: QuicControlFrameId, data_buff: &QuicPathFrameBuffer) -> Self {
        Self {
            control_frame_id,
            data_buffer: *data_buff,
        }
    }
}

impl fmt::Display for QuicPathResponseFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, data: {} }}",
            self.control_frame_id,
            bytes_to_hex_string(&self.data_buffer)
        )
    }
}
