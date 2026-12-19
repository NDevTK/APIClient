//! quiche/quic/core/quic_data_writer.cc at 0b2bc13f: QuicheDataWriter with QUIC's connection IDs and random
//! bytes. Its UFloat16 writer is not ported: only gQUIC's ACK frame writes that encoding, and Chrome's client runs
//! QUIC version 1.

use std::ops::{Deref, DerefMut};

use super::crypto::quic_random::QuicRandom;
use super::quic_connection_id::QuicConnectionId;
use crate::quiche::common::quiche_data_writer::QuicheDataWriter;
use crate::quiche::common::quiche_endian::Endianness;

pub struct QuicDataWriter<'a> {
    writer: QuicheDataWriter<'a>,
}

impl<'a> QuicDataWriter<'a> {
    /// A writer into `buffer` in network byte order.
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self {
            writer: QuicheDataWriter::new(buffer),
        }
    }

    pub fn with_endianness(buffer: &'a mut [u8], endianness: Endianness) -> Self {
        Self {
            writer: QuicheDataWriter::with_endianness(buffer, endianness),
        }
    }

    /// The connection ID's bytes, without a length; nothing for the empty one.
    pub fn write_connection_id(&mut self, connection_id: &QuicConnectionId) -> bool {
        if connection_id.is_empty() {
            return true;
        }
        self.write_bytes(connection_id.data())
    }

    /// The connection ID after its one-byte length.
    pub fn write_length_prefixed_connection_id(
        &mut self,
        connection_id: &QuicConnectionId,
    ) -> bool {
        self.write_uint8(connection_id.length()) && self.write_connection_id(connection_id)
    }

    /// `length` bytes from `random`'s secure source.
    pub fn write_random_bytes(&mut self, random: &dyn QuicRandom, length: usize) -> bool {
        let Some(dest) = self.begin_write(length) else {
            return false;
        };
        random.rand_bytes(dest);
        self.increase_length(length);
        true
    }

    /// `length` bytes from `random`'s insecure source.
    pub fn write_insecure_random_bytes(&mut self, random: &dyn QuicRandom, length: usize) -> bool {
        let Some(dest) = self.begin_write(length) else {
            return false;
        };
        random.insecure_rand_bytes(dest);
        self.increase_length(length);
        true
    }
}

impl<'a> Deref for QuicDataWriter<'a> {
    type Target = QuicheDataWriter<'a>;
    fn deref(&self) -> &QuicheDataWriter<'a> {
        &self.writer
    }
}

impl DerefMut for QuicDataWriter<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.writer
    }
}
