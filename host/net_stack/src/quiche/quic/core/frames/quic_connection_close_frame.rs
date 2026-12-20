//! quiche/quic/core/frames/quic_connection_close_frame.cc at 0b2bc13f: CONNECTION_CLOSE (RFC 9000 §19.19
//! CONNECTION_CLOSE Frames). Chrome's client runs RFCv1 alone, so the constructor's gQUIC arm, which a version
//! without IETF frames takes, is not ported.

use std::fmt;

use crate::quiche::quic::core::quic_error_codes::{
    QuicErrorCode, QuicIetfTransportErrorCodes, quic_error_code_to_string,
    quic_error_code_to_transport_error_code,
};
use crate::quiche::quic::core::quic_types::{QuicConnectionCloseType, QuicIetfFrameType};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuicConnectionCloseFrame {
    /// A gQUIC CONNECTION_CLOSE, or an IETF one with a transport or an application error code.
    pub close_type: QuicConnectionCloseType,
    /// The error code on the wire; for gQUIC, `quic_error_code`.
    pub wire_error_code: u64,
    /// The underlying error: for a sent IETF frame, what closed the connection; for a received one, the code
    /// parsed from the reason phrase, or QUIC_IETF_GQUIC_ERROR_MISSING.
    pub quic_error_code: QuicErrorCode,
    /// More detail. An IETF frame is sent with `quic_error_code` and a colon before it, parsed back on receipt.
    /// Bytes, since a peer's reason phrase need not be UTF-8.
    pub error_details: Vec<u8>,
    /// A transport close's frame type, the type of the frame that closed the connection; a u64 so an extension's
    /// or an invalid received type is reported too. 0 for other closes.
    pub transport_close_frame_type: u64,
}

impl Default for QuicConnectionCloseFrame {
    fn default() -> Self {
        Self {
            close_type: QuicConnectionCloseType::GOOGLE_QUIC_CONNECTION_CLOSE,
            wire_error_code: u64::from(QuicErrorCode::QUIC_NO_ERROR.0),
            quic_error_code: QuicErrorCode::QUIC_NO_ERROR,
            error_details: Vec::new(),
            transport_close_frame_type: 0,
        }
    }
}

impl QuicConnectionCloseFrame {
    /// The frame for closing with `error_code`: its wire code is `ietf_error` when that is not
    /// NO_IETF_QUIC_ERROR, else `error_code`'s mapping, and the mapping decides transport or application close.
    pub fn new(
        error_code: QuicErrorCode,
        ietf_error: QuicIetfTransportErrorCodes,
        error_phrase: &str,
        transport_close_frame_type: u64,
    ) -> Self {
        let mapping = quic_error_code_to_transport_error_code(error_code);
        let wire_error_code = if ietf_error != QuicIetfTransportErrorCodes::NO_IETF_QUIC_ERROR {
            ietf_error.0
        } else {
            mapping.error_code
        };
        let (close_type, transport_close_frame_type) = if mapping.is_transport_close {
            (
                QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE,
                transport_close_frame_type,
            )
        } else {
            (
                QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE,
                0,
            )
        };
        Self {
            close_type,
            wire_error_code,
            quic_error_code: error_code,
            error_details: error_phrase.as_bytes().to_vec(),
            transport_close_frame_type,
        }
    }
}

impl fmt::Display for QuicConnectionCloseFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{ Close type: {}", self.close_type)?;
        match self.close_type {
            QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE => write!(
                f,
                ", wire_error_code: {}",
                QuicIetfTransportErrorCodes(self.wire_error_code)
            )?,
            QuicConnectionCloseType::IETF_QUIC_APPLICATION_CONNECTION_CLOSE => {
                write!(f, ", wire_error_code: {}", self.wire_error_code)?
            }
            // The same value as quic_error_code.
            QuicConnectionCloseType::GOOGLE_QUIC_CONNECTION_CLOSE => {}
        }
        write!(
            f,
            ", quic_error_code: {}, error_details: '{}'",
            quic_error_code_to_string(self.quic_error_code),
            String::from_utf8_lossy(&self.error_details)
        )?;
        if self.close_type == QuicConnectionCloseType::IETF_QUIC_TRANSPORT_CONNECTION_CLOSE {
            write!(
                f,
                ", frame_type: {}",
                QuicIetfFrameType(self.transport_close_frame_type)
            )?;
        }
        writeln!(f, "}}")
    }
}
