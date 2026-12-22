//! quiche/quic/core/frames/quic_crypto_frame.cc at ac027f30: CRYPTO (RFC 9000 §19.6 CRYPTO Frames).

use std::fmt;

use crate::quiche::quic::core::quic_types::{EncryptionLevel, QuicPacketLength, QuicStreamOffset};

#[derive(Clone, Copy, Debug)]
pub struct QuicCryptoFrame<'a> {
    /// Written: the level the packet carrying the frame must be encrypted at. Read: the level of the packet it
    /// arrived in.
    pub level: EncryptionLevel,
    pub data_length: QuicPacketLength,
    /// Read: the frame's data, borrowed from the packet. Not used when writing.
    pub data_buffer: Option<&'a [u8]>,
    /// Where this data lies in the crypto stream.
    pub offset: QuicStreamOffset,
}

impl Default for QuicCryptoFrame<'_> {
    fn default() -> Self {
        Self::new(EncryptionLevel::ENCRYPTION_INITIAL, 0, 0)
    }
}

impl<'a> QuicCryptoFrame<'a> {
    /// A frame of `data_length` bytes the crypto stream will supply.
    pub fn new(
        level: EncryptionLevel,
        offset: QuicStreamOffset,
        data_length: QuicPacketLength,
    ) -> Self {
        Self {
            level,
            data_length,
            data_buffer: None,
            offset,
        }
    }

    /// A frame carrying `data`, which the frame borrows; `data` fits a packet.
    pub fn with_data(level: EncryptionLevel, offset: QuicStreamOffset, data: &'a [u8]) -> Self {
        let data_length =
            QuicPacketLength::try_from(data.len()).expect("a CRYPTO frame's data fits a packet");
        Self {
            level,
            data_length,
            data_buffer: Some(data),
            offset,
        }
    }
}

impl fmt::Display for QuicCryptoFrame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ level: {}, offset: {}, length: {} }}",
            self.level, self.offset, self.data_length
        )
    }
}
