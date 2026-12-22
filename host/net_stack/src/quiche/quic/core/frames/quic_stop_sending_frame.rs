//! quiche/quic/core/frames/quic_stop_sending_frame.cc at ac027f30: STOP_SENDING (RFC 9000 §19.5 STOP_SENDING
//! Frames).

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_error_codes::{QuicResetStreamError, QuicRstStreamErrorCode};
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicStreamId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicStopSendingFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub stream_id: QuicStreamId,
    /// Sent: the application's code, which determines `ietf_error_code`. Received: the code inferred from
    /// `ietf_error_code`.
    pub error_code: QuicRstStreamErrorCode,
    /// The frame's application error code on the wire.
    pub ietf_error_code: u64,
}

impl Default for QuicStopSendingFrame {
    fn default() -> Self {
        Self {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            stream_id: 0,
            error_code: QuicRstStreamErrorCode::QUIC_STREAM_NO_ERROR,
            ietf_error_code: 0,
        }
    }
}

impl QuicStopSendingFrame {
    /// A frame whose wire code is `error_code`'s mapping.
    pub fn new(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        error_code: QuicRstStreamErrorCode,
    ) -> Self {
        Self::with_error(
            control_frame_id,
            stream_id,
            QuicResetStreamError::from_internal(error_code),
        )
    }

    pub fn with_error(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        error: QuicResetStreamError,
    ) -> Self {
        Self {
            control_frame_id,
            stream_id,
            error_code: error.internal_code(),
            ietf_error_code: error.ietf_application_code(),
        }
    }

    /// Both codes.
    pub fn error(&self) -> QuicResetStreamError {
        QuicResetStreamError::new(self.error_code, self.ietf_error_code)
    }
}

impl fmt::Display for QuicStopSendingFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, stream_id: {}, error_code: {}, ietf_error_code: {} }}",
            self.control_frame_id, self.stream_id, self.error_code, self.ietf_error_code
        )
    }
}
