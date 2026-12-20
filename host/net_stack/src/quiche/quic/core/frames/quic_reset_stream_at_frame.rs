//! quiche/quic/core/frames/quic_reset_stream_at_frame.cc at 0b2bc13f: RESET_STREAM_AT
//! (draft-ietf-quic-reliable-stream-reset), which resets a stream once the receiver has read up to a point.

use std::fmt;

use super::quic_rst_stream_frame::QuicRstStreamFrame;
use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_error_codes::QuicRstStreamErrorCode;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicStreamId, QuicStreamOffset};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicResetStreamAtFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub stream_id: QuicStreamId,
    pub error: u64,
    /// The stream's final size, for flow control.
    pub final_offset: QuicStreamOffset,
    /// The reset takes effect once the application has read this many bytes.
    pub reliable_offset: QuicStreamOffset,
}

impl Default for QuicResetStreamAtFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, 0, 0, 0, 0)
    }
}

impl QuicResetStreamAtFrame {
    pub fn new(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        error: u64,
        final_offset: QuicStreamOffset,
        reliable_offset: QuicStreamOffset,
    ) -> Self {
        Self {
            control_frame_id,
            stream_id,
            error,
            final_offset,
            reliable_offset,
        }
    }

    /// ToRstStream: this frame as a RESET_STREAM, losing `reliable_offset`. The application code is taken as the
    /// internal code, truncated to 32 bits, as quiche's static_cast does; a code naming no QuicRstStreamErrorCode
    /// then maps to the wire's INTERNAL_ERROR.
    pub fn to_rst_stream(&self) -> QuicRstStreamFrame {
        QuicRstStreamFrame::new(
            self.control_frame_id,
            self.stream_id,
            QuicRstStreamErrorCode(self.error as u32),
            self.final_offset,
        )
    }
}

impl fmt::Display for QuicResetStreamAtFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, stream_id: {}, error_code: {}, final_offset: {}, reliable_offset: {} }}",
            self.control_frame_id,
            self.stream_id,
            self.error,
            self.final_offset,
            self.reliable_offset
        )
    }
}
