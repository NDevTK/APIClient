//! quiche/http2/test_tools/hpack_block_collector.cc at 0b2bc13f: an HpackEntryDecoderListener that collects a
//! block's entries, each with an HpackEntryCollector, for comparing a decoding with the entries expected.

use super::hpack_block_builder::HpackBlockBuilder;
use super::hpack_entry_collector::HpackEntryCollector;
use super::http2_random::Http2Random;
use crate::quiche::http2::hpack::decoder::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, http2_verify_eq, http2_verify_success, http2_verify_true,
};

#[derive(Clone, Default)]
pub struct HpackBlockCollector {
    pending_entry: HpackEntryCollector,
    entries: Vec<HpackEntryCollector>,
}

impl HpackBlockCollector {
    pub fn expect_indexed_header(&mut self, index: usize) {
        self.entries.push(HpackEntryCollector::new_index_or_size(
            HpackEntryType::IndexedHeader,
            index,
        ));
    }

    pub fn expect_dynamic_table_size_update(&mut self, size: usize) {
        self.entries.push(HpackEntryCollector::new_index_or_size(
            HpackEntryType::DynamicTableSizeUpdate,
            size,
        ));
    }

    pub fn expect_name_index_and_literal_value(
        &mut self,
        entry_type: HpackEntryType,
        index: usize,
        value_huffman: bool,
        value: &[u8],
    ) {
        self.entries.push(HpackEntryCollector::new_indexed_name(
            entry_type,
            index,
            value_huffman,
            value,
        ));
    }

    pub fn expect_literal_name_and_value(
        &mut self,
        entry_type: HpackEntryType,
        name_huffman: bool,
        name: &[u8],
        value_huffman: bool,
        value: &[u8],
    ) {
        self.entries.push(HpackEntryCollector::new_literal_name(
            entry_type,
            name_huffman,
            name,
            value_huffman,
            value,
        ));
    }

    /// Shuffles the expected entries, as std::shuffle with the generator would.
    pub fn shuffle_entries(&mut self, rng: &mut Http2Random) {
        for i in (1..self.entries.len()).rev() {
            let j = rng.uniform(i as u32 + 1) as usize;
            self.entries.swap(i, j);
        }
    }

    /// Appends the entries, which must all be complete, as an HPACK block.
    pub fn append_to_hpack_block_builder(&self, hbb: &mut HpackBlockBuilder) {
        assert!(self.is_not_pending());
        for entry in &self.entries {
            entry.append_to_hpack_block_builder(hbb);
        }
    }

    pub fn validate_sole_indexed_header(&self, ndx: usize) -> AssertionResult {
        http2_verify_true!(self.pending_entry.is_clear());
        http2_verify_eq!(1, self.entries.len());
        http2_verify_success!(self.entries[0].validate_indexed_header(ndx as u64));
        Ok(())
    }

    pub fn validate_sole_literal_value_header(
        &self,
        expected_type: HpackEntryType,
        expected_index: usize,
        expected_value_huffman: bool,
        expected_value: &[u8],
    ) -> AssertionResult {
        http2_verify_true!(self.pending_entry.is_clear());
        http2_verify_eq!(1, self.entries.len());
        http2_verify_success!(self.entries[0].validate_literal_value_header(
            expected_type,
            expected_index,
            expected_value_huffman,
            expected_value
        ));
        Ok(())
    }

    pub fn validate_sole_literal_name_value_header(
        &self,
        expected_type: HpackEntryType,
        expected_name_huffman: bool,
        expected_name: &[u8],
        expected_value_huffman: bool,
        expected_value: &[u8],
    ) -> AssertionResult {
        http2_verify_true!(self.pending_entry.is_clear());
        http2_verify_eq!(1, self.entries.len());
        http2_verify_success!(self.entries[0].validate_literal_name_value_header(
            expected_type,
            expected_name_huffman,
            expected_name,
            expected_value_huffman,
            expected_value
        ));
        Ok(())
    }

    pub fn validate_sole_dynamic_table_size_update(&self, size: usize) -> AssertionResult {
        http2_verify_true!(self.pending_entry.is_clear());
        http2_verify_eq!(1, self.entries.len());
        http2_verify_success!(self.entries[0].validate_dynamic_table_size_update(size));
        Ok(())
    }

    pub fn is_not_pending(&self) -> bool {
        self.pending_entry.is_clear()
    }

    pub fn is_clear(&self) -> bool {
        self.is_not_pending() && self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.pending_entry.clear();
        self.entries.clear();
    }

    pub fn verify_eq(&self, that: &HpackBlockCollector) -> AssertionResult {
        http2_verify_eq!(self.pending_entry, that.pending_entry);
        http2_verify_eq!(self.entries, that.entries);
        Ok(())
    }

    fn push_pending_entry(&mut self) {
        assert!(self.pending_entry.is_complete());
        self.entries.push(self.pending_entry.clone());
        self.pending_entry.clear();
    }
}

impl HpackEntryDecoderListener for HpackBlockCollector {
    fn on_indexed_header(&mut self, index: usize) {
        self.pending_entry.on_indexed_header(index);
        self.push_pending_entry();
    }

    fn on_dynamic_table_size_update(&mut self, size: usize) {
        self.pending_entry.on_dynamic_table_size_update(size);
        self.push_pending_entry();
    }

    fn on_start_literal_header(&mut self, header_type: HpackEntryType, maybe_name_index: usize) {
        self.pending_entry
            .on_start_literal_header(header_type, maybe_name_index);
    }

    fn on_name_start(&mut self, huffman_encoded: bool, len: usize) {
        self.pending_entry.on_name_start(huffman_encoded, len);
    }

    fn on_name_data(&mut self, data: &[u8]) {
        self.pending_entry.on_name_data(data);
    }

    fn on_name_end(&mut self) {
        self.pending_entry.on_name_end();
    }

    fn on_value_start(&mut self, huffman_encoded: bool, len: usize) {
        self.pending_entry.on_value_start(huffman_encoded, len);
    }

    fn on_value_data(&mut self, data: &[u8]) {
        self.pending_entry.on_value_data(data);
    }

    fn on_value_end(&mut self) {
        self.pending_entry.on_value_end();
        self.push_pending_entry();
    }
}
