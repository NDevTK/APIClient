//! quiche/quic/core/frames/quic_datagram_frame.cc at 0b2bc13f: DATAGRAM (RFC 9221 §4 Datagram Frame Types).

use std::fmt;

use crate::quiche::quic::core::quic_types::{QuicDatagramId, QuicPacketLength};

/// The write path's datagram: owned slices, quiche's QuicheMemSlices.
pub type QuicDatagramData = Vec<Vec<u8>>;

#[derive(Clone, Debug, Default)]
pub struct QuicDatagramFrame<'a> {
    /// Used on the sender side only; not serialized.
    pub datagram_id: QuicDatagramId,
    /// The read path's datagram, borrowed from the packet.
    pub data: Option<&'a [u8]>,
    /// The datagram's total length, which fits one packet.
    pub datagram_length: QuicPacketLength,
    /// The write path's datagram.
    pub datagram_data: QuicDatagramData,
}

impl<'a> QuicDatagramFrame<'a> {
    pub fn new(datagram_id: QuicDatagramId) -> Self {
        Self {
            datagram_id,
            ..Self::default()
        }
    }

    /// A datagram to send made of `slices`, empty ones left out; the caller has checked that it fits a packet.
    pub fn with_slices(datagram_id: QuicDatagramId, slices: Vec<Vec<u8>>) -> Self {
        let datagram_data: QuicDatagramData =
            slices.into_iter().filter(|s| !s.is_empty()).collect();
        let total: usize = datagram_data.iter().map(Vec::len).sum();
        let datagram_length = QuicPacketLength::try_from(total).expect("a datagram fits a packet");
        Self {
            datagram_id,
            data: None,
            datagram_length,
            datagram_data,
        }
    }

    pub fn with_slice(datagram_id: QuicDatagramId, slice: Vec<u8>) -> Self {
        Self::with_slices(datagram_id, vec![slice])
    }

    /// A datagram read from a packet, which the frame borrows; `data` fits a packet.
    pub fn received(data: &'a [u8]) -> Self {
        let datagram_length =
            QuicPacketLength::try_from(data.len()).expect("a datagram fits a packet");
        Self {
            datagram_id: 0,
            data: Some(data),
            datagram_length,
            datagram_data: QuicDatagramData::new(),
        }
    }
}

impl fmt::Display for QuicDatagramFrame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            " datagram_id: {}, datagram_length: {} }}",
            self.datagram_id, self.datagram_length
        )
    }
}
