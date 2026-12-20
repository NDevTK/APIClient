//! quiche/quic/core/frames/quic_window_update_frame.cc at 0b2bc13f: flow control updates of a stream or the
//! connection, carried as MAX_STREAM_DATA and MAX_DATA (RFC 9000 §19.10 MAX_STREAM_DATA Frames, §19.9 MAX_DATA
//! Frames). Like SPDY's WINDOW_UPDATE, but with an absolute maximum rather than a delta.

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicByteCount, QuicControlFrameId, QuicStreamId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicWindowUpdateFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    /// The stream this frame applies to; 0 means the connection.
    pub stream_id: QuicStreamId,
    /// The most data the stream or connection allows; the receiver must not send beyond it.
    pub max_data: QuicByteCount,
}

impl Default for QuicWindowUpdateFrame {
    fn default() -> Self {
        Self::new(INVALID_CONTROL_FRAME_ID, 0, 0)
    }
}

impl QuicWindowUpdateFrame {
    pub fn new(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        max_data: QuicByteCount,
    ) -> Self {
        Self {
            control_frame_id,
            stream_id,
            max_data,
        }
    }
}

impl fmt::Display for QuicWindowUpdateFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, stream_id: {}, max_data: {} }}",
            self.control_frame_id, self.stream_id, self.max_data
        )
    }
}
