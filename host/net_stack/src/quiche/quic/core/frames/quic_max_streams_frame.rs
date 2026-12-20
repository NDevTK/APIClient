//! quiche/quic/core/frames/quic_max_streams_frame.cc at 0b2bc13f: MAX_STREAMS (RFC 9000 §19.11 MAX_STREAMS
//! Frames), by which the sender tells the peer how many streams it may open.

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicStreamCount};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicMaxStreamsFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    /// The number of streams that may be opened.
    pub stream_count: QuicStreamCount,
    /// Whether the count is of unidirectional streams rather than bidirectional ones.
    pub unidirectional: bool,
}

impl Default for QuicMaxStreamsFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, 0, false)
    }
}

impl QuicMaxStreamsFrame {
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

impl fmt::Display for QuicMaxStreamsFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let direction = if self.unidirectional {
            "unidirectional"
        } else {
            "bidirectional"
        };
        writeln!(
            f,
            "{{ control_frame_id: {}, stream_count: {}, {direction} }}",
            self.control_frame_id, self.stream_count
        )
    }
}
