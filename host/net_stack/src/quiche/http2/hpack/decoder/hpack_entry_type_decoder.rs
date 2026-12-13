//! quiche/http2/hpack/decoder/hpack_entry_type_decoder.cc at 0b2bc13f: decodes an HPACK entry's kind and the
//! integer that follows it (an index or a table size), resumably across buffers. The first byte's high bits
//! give the kind (RFC 7541 §6 Binary Format), and its low bits begin the integer (§5.1 Integer
//! Representation).

use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::hpack::varint::hpack_varint_decoder::HpackVarintDecoder;

pub struct HpackEntryTypeDecoder {
    varint_decoder: HpackVarintDecoder,
    entry_type: HpackEntryType,
}

impl Default for HpackEntryTypeDecoder {
    fn default() -> Self {
        Self {
            varint_decoder: HpackVarintDecoder::default(),
            entry_type: HpackEntryType::IndexedHeader,
        }
    }
}

impl HpackEntryTypeDecoder {
    /// Starts decoding at `db`'s cursor, which the caller guarantees has a byte.
    pub fn start(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        debug_assert!(db.has_data());
        let byte = db.decode_uint8();
        // A prefix of all ones means the integer continues into extension bytes; any other prefix is the
        // integer.
        let (entry_type, prefix_length) = match byte {
            0x00..=0x0f => (HpackEntryType::UnindexedLiteralHeader, 4),
            0x10..=0x1f => (HpackEntryType::NeverIndexedLiteralHeader, 4),
            0x20..=0x3f => (HpackEntryType::DynamicTableSizeUpdate, 5),
            0x40..=0x7f => (HpackEntryType::IndexedLiteralHeader, 6),
            0x80..=0xff => (HpackEntryType::IndexedHeader, 7),
        };
        self.entry_type = entry_type;
        let prefix_mask = ((1u16 << prefix_length) - 1) as u8;
        if byte & prefix_mask == prefix_mask {
            return self.varint_decoder.start_extended(prefix_length, db);
        }
        self.varint_decoder.set_value(u64::from(byte & prefix_mask));
        DecodeStatus::DecodeDone
    }

    /// Continues after `start` or `resume` returned DecodeInProgress.
    pub fn resume(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.varint_decoder.resume(db)
    }

    /// The entry's kind, once `start` or `resume` returned DecodeDone.
    pub fn entry_type(&self) -> HpackEntryType {
        self.entry_type
    }

    /// The entry's index or table size, once `start` or `resume` returned DecodeDone.
    pub fn varint(&self) -> u64 {
        self.varint_decoder.value()
    }
}
