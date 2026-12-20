//! quiche/quic/core/quic_stream_frame_data_producer.h at 0b2bc13f: where a STREAM or CRYPTO frame's data comes
//! from when the frame is written without a buffer of its own.

use super::quic_data_writer::QuicDataWriter;
use super::quic_types::{
    EncryptionLevel, QuicByteCount, QuicStreamId, QuicStreamOffset, WriteStreamDataResult,
};

pub trait QuicStreamFrameDataProducer {
    /// WriteStreamData: writes `data_length` bytes of stream `id` from `offset`, which may span several of the
    /// stream's buffers; fails when the stream is closed or does not hold the data.
    fn write_stream_data(
        &mut self,
        id: QuicStreamId,
        offset: QuicStreamOffset,
        data_length: QuicByteCount,
        writer: &mut QuicDataWriter<'_>,
    ) -> WriteStreamDataResult;

    /// WriteCryptoData: writes `data_length` bytes of the crypto stream at `level` from `offset`; whether it did.
    fn write_crypto_data(
        &mut self,
        level: EncryptionLevel,
        offset: QuicStreamOffset,
        data_length: QuicByteCount,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool;
}
