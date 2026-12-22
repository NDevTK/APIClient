//! quiche/quic/core/frames/quic_rst_stream_frame.cc at ac027f30: RESET_STREAM (RFC 9000 §19.4 RESET_STREAM
//! Frames).

use std::fmt;

use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_error_codes::{
    QuicResetStreamError, QuicRstStreamErrorCode,
    rst_stream_error_code_to_ietf_reset_stream_error_code,
};
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicStreamId, QuicStreamOffset};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicRstStreamFrame {
    /// This control frame's unique identifier: 0 when received, non-zero when sent.
    pub control_frame_id: QuicControlFrameId,
    pub stream_id: QuicStreamId,
    /// Sent: the application's code, which determines `ietf_error_code`. Received: the code inferred from
    /// `ietf_error_code`.
    pub error_code: QuicRstStreamErrorCode,
    /// The frame's application error code on the wire.
    pub ietf_error_code: u64,
    /// The stream's final size, which both endpoints' flow control accounts.
    pub byte_offset: QuicStreamOffset,
}

impl Default for QuicRstStreamFrame {
    fn default() -> Self {
        Self {
            control_frame_id: INVALID_CONTROL_FRAME_ID,
            stream_id: 0,
            error_code: QuicRstStreamErrorCode::QUIC_STREAM_NO_ERROR,
            ietf_error_code: 0,
            byte_offset: 0,
        }
    }
}

impl QuicRstStreamFrame {
    /// A frame whose wire code is `error_code`'s mapping.
    pub fn new(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        error_code: QuicRstStreamErrorCode,
        bytes_written: QuicStreamOffset,
    ) -> Self {
        Self {
            control_frame_id,
            stream_id,
            error_code,
            ietf_error_code: rst_stream_error_code_to_ietf_reset_stream_error_code(error_code),
            byte_offset: bytes_written,
        }
    }

    pub fn with_error(
        control_frame_id: QuicControlFrameId,
        stream_id: QuicStreamId,
        error: QuicResetStreamError,
        bytes_written: QuicStreamOffset,
    ) -> Self {
        Self {
            control_frame_id,
            stream_id,
            error_code: error.internal_code(),
            ietf_error_code: error.ietf_application_code(),
            byte_offset: bytes_written,
        }
    }

    /// Both codes.
    pub fn error(&self) -> QuicResetStreamError {
        QuicResetStreamError::new(self.error_code, self.ietf_error_code)
    }
}

impl fmt::Display for QuicRstStreamFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ control_frame_id: {}, stream_id: {}, byte_offset: {}, error_code: {}, ietf_error_code: {} }}",
            self.control_frame_id,
            self.stream_id,
            self.byte_offset,
            self.error_code,
            self.ietf_error_code
        )
    }
}
