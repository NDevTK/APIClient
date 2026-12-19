//! quiche/quic/core/quic_data_reader.cc at 0b2bc13f: QuicheDataReader with QUIC's connection IDs. Its UFloat16
//! reader is not ported: only gQUIC's ACK frame reads that encoding, and Chrome's client runs QUIC version 1.

use std::ops::{Deref, DerefMut};

use super::quic_connection_id::QuicConnectionId;
use crate::quiche::common::quiche_data_reader::QuicheDataReader;
use crate::quiche::common::quiche_endian::Endianness;

pub struct QuicDataReader<'a> {
    reader: QuicheDataReader<'a>,
}

impl<'a> QuicDataReader<'a> {
    /// A reader of `data` in network byte order.
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            reader: QuicheDataReader::new(data),
        }
    }

    pub fn with_endianness(data: &'a [u8], endianness: Endianness) -> Self {
        Self {
            reader: QuicheDataReader::with_endianness(data, endianness),
        }
    }

    /// The next `length` bytes as a connection ID; None, with the cursor unmoved, when fewer remain.
    pub fn read_connection_id(&mut self, length: u8) -> Option<QuicConnectionId> {
        if self.bytes_remaining() < usize::from(length) {
            return None;
        }
        let bytes = self.read_string_piece(usize::from(length));
        debug_assert!(bytes.is_some(), "{length} bytes remain but were not read");
        bytes.map(QuicConnectionId::new)
    }

    /// A connection ID after its one-byte length.
    pub fn read_length_prefixed_connection_id(&mut self) -> Option<QuicConnectionId> {
        let length = self.read_uint8()?;
        self.read_connection_id(length)
    }
}

impl<'a> Deref for QuicDataReader<'a> {
    type Target = QuicheDataReader<'a>;
    fn deref(&self) -> &QuicheDataReader<'a> {
        &self.reader
    }
}

impl DerefMut for QuicDataReader<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.reader
    }
}
