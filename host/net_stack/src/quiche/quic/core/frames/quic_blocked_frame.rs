//! quiche/quic/core/frames/quic_blocked_frame.cc at 0b2bc13f: that the sender is flow-control blocked but
//! otherwise ready to send, carried as DATA_BLOCKED and STREAM_DATA_BLOCKED (RFC 9000 §19.12 DATA_BLOCKED
//! Frames, §19.13 STREAM_DATA_BLOCKED Frames). Advisory and optional.

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicStreamId, QuicStreamOffset};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicBlockedFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    /// 0 means the connection is blocked (DATA_BLOCKED); any other ID names the stream (STREAM_DATA_BLOCKED).
    pub stream_id: QuicStreamId,
    pub offset: QuicStreamOffset,
}

impl Default for QuicBlockedFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, 0, 0)
    }
}

impl QuicBlockedFrame {
    pub fn new(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        offset: QuicStreamOffset,
    ) -> Self {
        Self {
            control_frame_id,
            stream_id,
            offset,
        }
    }
}

impl fmt::Display for QuicBlockedFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, stream_id: {}, offset: {} }}",
            self.control_frame_id, self.stream_id, self.offset
        )
    }
}
