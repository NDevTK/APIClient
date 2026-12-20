//! quiche/quic/test_tools/simple_data_producer.cc at 0b2bc13f: a data producer over data saved ahead.
//! Named residual. Not covered: the stream half, SaveStreamData into a QuicStreamSendBufferInlining. Next diff:
//! member 5 of step 10, which ports that buffer. Absence shows as write_stream_data's panic.

use std::collections::HashMap;

use crate::quiche::quic::core::quic_data_writer::QuicDataWriter;
use crate::quiche::quic::core::quic_stream_frame_data_producer::QuicStreamFrameDataProducer;
use crate::quiche::quic::core::quic_types::{
    EncryptionLevel, QuicByteCount, QuicStreamId, QuicStreamOffset, WriteStreamDataResult,
};

#[derive(Default)]
pub struct SimpleDataProducer {
    crypto_buffer_map: HashMap<(EncryptionLevel, QuicStreamOffset), Vec<u8>>,
}

impl SimpleDataProducer {
    pub fn new() -> Self {
        Self::default()
    }

    /// SaveCryptoData: `data` is the crypto stream's at `level` from `offset`.
    pub fn save_crypto_data(
        &mut self,
        level: EncryptionLevel,
        offset: QuicStreamOffset,
        data: &[u8],
    ) {
        self.crypto_buffer_map
            .insert((level, offset), data.to_vec());
    }
}

impl QuicStreamFrameDataProducer for SimpleDataProducer {
    fn write_stream_data(
        &mut self,
        id: QuicStreamId,
        _offset: QuicStreamOffset,
        _data_length: QuicByteCount,
        _writer: &mut QuicDataWriter<'_>,
    ) -> WriteStreamDataResult {
        panic!(
            "stream {id}'s data is served by QuicStreamSendBufferInlining, which member 5 ports"
        );
    }

    /// The data saved at exactly `offset` when it is long enough, else from any saved run at `level` covering the
    /// range asked for.
    fn write_crypto_data(
        &mut self,
        level: EncryptionLevel,
        offset: QuicStreamOffset,
        data_length: QuicByteCount,
        writer: &mut QuicDataWriter<'_>,
    ) -> bool {
        let Ok(length) = usize::try_from(data_length) else {
            return false;
        };
        if let Some(data) = self.crypto_buffer_map.get(&(level, offset))
            && data.len() >= length
        {
            return writer.write_string_piece(&data[..length]);
        }
        for (&(entry_level, entry_offset), data) in &self.crypto_buffer_map {
            if entry_level == level
                && entry_offset <= offset
                && offset + data_length <= entry_offset + data.len() as u64
            {
                let start = (offset - entry_offset) as usize;
                return writer.write_string_piece(&data[start..start + length]);
            }
        }
        false
    }
}
