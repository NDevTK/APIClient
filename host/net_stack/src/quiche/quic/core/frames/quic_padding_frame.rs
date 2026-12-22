//! quiche/quic/core/frames/quic_padding_frame.cc at ac027f30: PADDING (RFC 9000 §19.1 PADDING Frames).

use std::fmt;

/// A padding frame, which has no payload.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicPaddingFrame {
    /// -1 pads to the end of a max-sized packet; otherwise this many bytes at most.
    pub num_padding_bytes: i32,
}

impl Default for QuicPaddingFrame {
    fn default() -> Self {
        Self {
            num_padding_bytes: -1,
        }
    }
}

impl QuicPaddingFrame {
    pub fn new(num_padding_bytes: i32) -> Self {
        Self { num_padding_bytes }
    }
}

impl fmt::Display for QuicPaddingFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{{ num_padding_bytes: {} }}", self.num_padding_bytes)
    }
}
