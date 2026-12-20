//! quiche/quic/core/frames/quic_streams_blocked_frame.cc at 0b2bc13f: STREAMS_BLOCKED (RFC 9000 §19.14
//! STREAMS_BLOCKED Frames), by which the sender tells the peer it wished to open a stream beyond its limit.

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicStreamCount};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicStreamsBlockedFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    /// The stream limit the sender wishes to exceed.
    pub stream_count: QuicStreamCount,
    /// Whether the limit is of unidirectional streams rather than bidirectional ones.
    pub unidirectional: bool,
}

impl Default for QuicStreamsBlockedFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, 0, false)
    }
}

impl QuicStreamsBlockedFrame {
    pub fn new(
        control_frame_id: QuicControlFrameId,
        stream_count: QuicStreamCount,
        unidirectional: bool,
    ) -> Self {
        Self {
            control_frame_id,
            stream_count,
            unidirectional,
        }
    }
}

impl fmt::Display for QuicStreamsBlockedFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let direction = if self.unidirectional {
            "unidirectional"
        } else {
            "bidirectional"
        };
        writeln!(
            f,
            "{{ control_frame_id: {}, stream count: {}, {direction} }}",
            self.control_frame_id, self.stream_count
        )
    }
}
