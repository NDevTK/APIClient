//! quiche/http2/test_tools/hpack_block_builder.cc at 0b2bc13f: builds HPACK blocks for tests, valid entries
//! from the `append_*` entry methods and arbitrary bytes from the primitives below them. Strings are appended as
//! given; nothing is Huffman encoded here.

use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::hpack::varint::hpack_varint_encoder;

#[derive(Default)]
pub struct HpackBlockBuilder {
    buffer: Vec<u8>,
}

impl HpackBlockBuilder {
    pub fn size(&self) -> usize {
        self.buffer.len()
    }

    pub fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    pub fn append_indexed_header(&mut self, index: u64) {
        self.append_entry_type_and_varint(HpackEntryType::IndexedHeader, index);
    }

    pub fn append_dynamic_table_size_update(&mut self, size: u64) {
        self.append_entry_type_and_varint(HpackEntryType::DynamicTableSizeUpdate, size);
    }

    /// A literal entry with an indexed name; `name_index` 0 would mean a literal name, which
    /// append_literal_name_and_value writes.
    pub fn append_name_index_and_literal_value(
        &mut self,
        entry_type: HpackEntryType,
        name_index: u64,
        value_is_huffman_encoded: bool,
        value: &[u8],
    ) {
        assert_ne!(0, name_index);
        self.append_entry_type_and_varint(entry_type, name_index);
        self.append_string(value_is_huffman_encoded, value);
    }

    pub fn append_literal_name_and_value(
        &mut self,
        entry_type: HpackEntryType,
        name_is_huffman_encoded: bool,
        name: &[u8],
        value_is_huffman_encoded: bool,
        value: &[u8],
    ) {
        self.append_entry_type_and_varint(entry_type, 0);
        self.append_string(name_is_huffman_encoded, name);
        self.append_string(value_is_huffman_encoded, value);
    }

    /// Appends `varint` with `high_bits` above its `prefix_length`-bit prefix.
    pub fn append_high_bits_and_varint(&mut self, high_bits: u8, prefix_length: u8, varint: u64) {
        assert!(
            (3..=8).contains(&prefix_length),
            "prefix_length {prefix_length}"
        );
        hpack_varint_encoder::encode(high_bits, prefix_length, varint, &mut self.buffer);
    }

    /// Appends the start of an entry of `entry_type` (RFC 7541 §6 Binary Format), with `varint` as its index or
    /// size.
    pub fn append_entry_type_and_varint(&mut self, entry_type: HpackEntryType, varint: u64) {
        let (high_bits, prefix_length) = match entry_type {
            HpackEntryType::IndexedHeader => (0x80, 7),
            HpackEntryType::DynamicTableSizeUpdate => (0x20, 5),
            HpackEntryType::IndexedLiteralHeader => (0x40, 6),
            HpackEntryType::UnindexedLiteralHeader => (0x00, 4),
            HpackEntryType::NeverIndexedLiteralHeader => (0x10, 4),
        };
        self.append_high_bits_and_varint(high_bits, prefix_length, varint);
    }

    /// Appends a header name or value (RFC 7541 §5.2 String Literal Representation).
    pub fn append_string(&mut self, is_huffman_encoded: bool, s: &[u8]) {
        let high_bits = if is_huffman_encoded { 0x80 } else { 0 };
        self.append_high_bits_and_varint(high_bits, 7, s.len() as u64);
        self.buffer.extend_from_slice(s);
    }
}
