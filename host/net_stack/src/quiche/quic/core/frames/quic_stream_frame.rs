//! quiche/quic/core/frames/quic_stream_frame.cc at 0b2bc13f: STREAM (RFC 9000 §19.8 STREAM Frames).

use std::fmt;

use crate::quiche::quic::core::quic_types::{QuicPacketLength, QuicStreamId, QuicStreamOffset};

/// A STREAM frame. On the read path `data_buffer` borrows the frame's data from the packet it was read from; on
/// the write path it is None, and the stream's send buffer supplies `data_length` bytes at `offset`.
#[derive(Clone, Copy, Debug)]
pub struct QuicStreamFrame<'a> {
    pub fin: bool,
    pub data_length: QuicPacketLength,
    pub stream_id: QuicStreamId,
    /// Not owned; when present, `data_length` bytes long.
    pub data_buffer: Option<&'a [u8]>,
    /// Where this data lies in the stream.
    pub offset: QuicStreamOffset,
}

impl Default for QuicStreamFrame<'_> {
    fn default() -> Self {
        Self {
            fin: false,
            data_length: 0,
            stream_id: u32::MAX,
            data_buffer: None,
            offset: 0,
        }
    }
}

impl<'a> QuicStreamFrame<'a> {
    /// A frame carrying `data`, which the frame borrows; `data` fits a packet.
    pub fn with_data(
        stream_id: QuicStreamId,
        fin: bool,
        offset: QuicStreamOffset,
        data: &'a [u8],
    ) -> Self {
        let data_length =
            QuicPacketLength::try_from(data.len()).expect("a STREAM frame's data fits a packet");
        Self {
            fin,
            data_length,
            stream_id,
            data_buffer: Some(data),
            offset,
        }
    }

    /// A frame of `data_length` bytes the stream's send buffer will supply.
    pub fn new(
        stream_id: QuicStreamId,
        fin: bool,
        offset: QuicStreamOffset,
        data_length: QuicPacketLength,
    ) -> Self {
        Self {
            fin,
            data_length,
            stream_id,
            data_buffer: None,
            offset,
        }
    }
}

/// quiche compares `data_buffer` by address, not by contents.
impl PartialEq for QuicStreamFrame<'_> {
    fn eq(&self, rhs: &Self) -> bool {
        let same_buffer = match (self.data_buffer, rhs.data_buffer) {
            (None, None) => true,
            (Some(a), Some(b)) => std::ptr::eq(a.as_ptr(), b.as_ptr()),
            _ => false,
        };
        self.fin == rhs.fin
            && self.data_length == rhs.data_length
            && self.stream_id == rhs.stream_id
            && same_buffer
            && self.offset == rhs.offset
    }
}

impl fmt::Display for QuicStreamFrame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{{ stream_id: {}, fin: {}, offset: {}, length: {} }}",
            self.stream_id,
            u8::from(self.fin),
            self.offset,
            self.data_length
        )
    }
}
