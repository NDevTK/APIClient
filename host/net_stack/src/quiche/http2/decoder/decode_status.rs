//! quiche/http2/decoder/decode_status.cc at ac027f30: the status that decoding of HTTP/2 frames and HPACK
//! objects reports.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeStatus {
    /// Decoding is done.
    DecodeDone,
    /// The decoder needs more input to make progress.
    DecodeInProgress,
    /// Decoding failed: for example an HPACK integer too large, or a frame whose padding exceeds its payload.
    DecodeError,
}

impl fmt::Display for DecodeStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DecodeStatus::DecodeDone => "DecodeDone",
            DecodeStatus::DecodeInProgress => "DecodeInProgress",
            DecodeStatus::DecodeError => "DecodeError",
        })
    }
}
