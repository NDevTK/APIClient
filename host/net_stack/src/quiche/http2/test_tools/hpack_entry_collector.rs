//! quiche/http2/test_tools/hpack_entry_collector.cc at ac027f30: an HpackEntryDecoderListener that collects one
//! entry and checks the order of the calls, for comparing a decoding with what was expected. quiche's
//! kInvalidHeaderType, an out-of-range cast, is a `None` kind here.

use std::fmt;

use super::hpack_block_builder::HpackBlockBuilder;
use super::hpack_string_collector::HpackStringCollector;
use crate::quiche::http2::hpack::decoder::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use crate::quiche::http2::hpack::decoder::hpack_string_decoder_listener::HpackStringDecoderListener;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, http2_verify_eq, http2_verify_ne, http2_verify_success, http2_verify_true,
};

const INVALID_INDEX: usize = 99999999;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HpackEntryCollector {
    header_type: Option<HpackEntryType>,
    index: usize,
    name: HpackStringCollector,
    value: HpackStringCollector,
    started: bool,
    ended: bool,
}

impl Default for HpackEntryCollector {
    fn default() -> Self {
        Self {
            header_type: None,
            index: INVALID_INDEX,
            name: HpackStringCollector::default(),
            value: HpackStringCollector::default(),
            started: false,
            ended: false,
        }
    }
}

impl HpackEntryCollector {
    /// A complete indexed header or dynamic table size update.
    pub fn new_index_or_size(header_type: HpackEntryType, index_or_size: usize) -> Self {
        Self {
            header_type: Some(header_type),
            index: index_or_size,
            started: true,
            ended: true,
            ..Self::default()
        }
    }

    /// A complete literal header with an indexed name.
    pub fn new_indexed_name(
        header_type: HpackEntryType,
        index: usize,
        value_huffman: bool,
        value: &[u8],
    ) -> Self {
        Self {
            header_type: Some(header_type),
            index,
            value: HpackStringCollector::new(value, value_huffman),
            started: true,
            ended: true,
            ..Self::default()
        }
    }

    /// A complete literal header with a literal name.
    pub fn new_literal_name(
        header_type: HpackEntryType,
        name_huffman: bool,
        name: &[u8],
        value_huffman: bool,
        value: &[u8],
    ) -> Self {
        Self {
            header_type: Some(header_type),
            index: 0,
            name: HpackStringCollector::new(name, name_huffman),
            value: HpackStringCollector::new(value, value_huffman),
            started: true,
            ended: true,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_clear(&self) -> bool {
        self.header_type.is_none()
            && self.index == INVALID_INDEX
            && self.name.is_clear()
            && self.value.is_clear()
            && !self.started
            && !self.ended
    }

    pub fn is_complete(&self) -> bool {
        self.started && self.ended
    }

    /// Whether the entry is a literal header with a literal name.
    pub fn literal_name_expected(&self) -> bool {
        self.literal_value_expected() && self.index == 0
    }

    /// Whether the entry is a literal header.
    pub fn literal_value_expected(&self) -> bool {
        matches!(
            self.header_type,
            Some(
                HpackEntryType::IndexedLiteralHeader
                    | HpackEntryType::UnindexedLiteralHeader
                    | HpackEntryType::NeverIndexedLiteralHeader
            )
        )
    }

    pub fn validate_indexed_header(&self, expected_index: u64) -> AssertionResult {
        http2_verify_true!(self.started);
        http2_verify_true!(self.ended);
        http2_verify_eq!(Some(HpackEntryType::IndexedHeader), self.header_type);
        http2_verify_eq!(expected_index, self.index as u64);
        Ok(())
    }

    pub fn validate_literal_value_header(
        &self,
        expected_type: HpackEntryType,
        expected_index: usize,
        expected_value_huffman: bool,
        expected_value: &[u8],
    ) -> AssertionResult {
        http2_verify_true!(self.started);
        http2_verify_true!(self.ended);
        http2_verify_eq!(Some(expected_type), self.header_type);
        http2_verify_ne!(0, expected_index);
        http2_verify_eq!(expected_index, self.index);
        http2_verify_true!(self.name.is_clear());
        http2_verify_success!(self.value.collected(expected_value, expected_value_huffman));
        Ok(())
    }

    pub fn validate_literal_name_value_header(
        &self,
        expected_type: HpackEntryType,
        expected_name_huffman: bool,
        expected_name: &[u8],
        expected_value_huffman: bool,
        expected_value: &[u8],
    ) -> AssertionResult {
        http2_verify_true!(self.started);
        http2_verify_true!(self.ended);
        http2_verify_eq!(Some(expected_type), self.header_type);
        http2_verify_eq!(0, self.index);
        http2_verify_success!(self.name.collected(expected_name, expected_name_huffman));
        http2_verify_success!(self.value.collected(expected_value, expected_value_huffman));
        Ok(())
    }

    pub fn validate_dynamic_table_size_update(&self, size: usize) -> AssertionResult {
        http2_verify_true!(self.started);
        http2_verify_true!(self.ended);
        http2_verify_eq!(
            Some(HpackEntryType::DynamicTableSizeUpdate),
            self.header_type
        );
        http2_verify_eq!(self.index, size);
        Ok(())
    }

    pub fn set_header_type(&mut self, v: HpackEntryType) {
        self.header_type = Some(v);
    }

    pub fn set_index(&mut self, v: usize) {
        self.index = v;
    }

    pub fn set_name(&mut self, v: HpackStringCollector) {
        self.name = v;
    }

    pub fn set_value(&mut self, v: HpackStringCollector) {
        self.value = v;
    }

    /// Appends the entry, which must be complete, to `hbb`.
    pub fn append_to_hpack_block_builder(&self, hbb: &mut HpackBlockBuilder) {
        assert!(self.started && self.ended, "{self}");
        let header_type = self.header_type.expect("a complete entry has a kind");
        match header_type {
            HpackEntryType::IndexedHeader => hbb.append_indexed_header(self.index as u64),
            HpackEntryType::DynamicTableSizeUpdate => {
                hbb.append_dynamic_table_size_update(self.index as u64)
            }
            HpackEntryType::IndexedLiteralHeader
            | HpackEntryType::UnindexedLiteralHeader
            | HpackEntryType::NeverIndexedLiteralHeader => {
                assert!(self.value.has_ended(), "{self}");
                if self.index != 0 {
                    assert!(self.name.is_clear());
                    hbb.append_name_index_and_literal_value(
                        header_type,
                        self.index as u64,
                        self.value.huffman_encoded,
                        &self.value.s,
                    );
                } else {
                    assert!(self.name.has_ended(), "{self}");
                    hbb.append_literal_name_and_value(
                        header_type,
                        self.name.huffman_encoded,
                        &self.name.s,
                        self.value.huffman_encoded,
                        &self.value.s,
                    );
                }
            }
        }
    }

    fn init(&mut self, header_type: HpackEntryType, maybe_index: usize) {
        assert!(self.is_clear(), "is_clear: {self}");
        self.header_type = Some(header_type);
        self.index = maybe_index;
        self.started = true;
    }
}

impl HpackEntryDecoderListener for HpackEntryCollector {
    fn on_indexed_header(&mut self, index: usize) {
        assert!(!self.started);
        assert!(self.is_clear(), "is_clear: {self}");
        self.init(HpackEntryType::IndexedHeader, index);
        self.ended = true;
    }

    fn on_start_literal_header(&mut self, header_type: HpackEntryType, maybe_name_index: usize) {
        assert!(!self.started);
        assert!(self.is_clear(), "is_clear: {self}");
        self.init(header_type, maybe_name_index);
    }

    fn on_name_start(&mut self, huffman_encoded: bool, len: usize) {
        assert!(self.started);
        assert!(!self.ended);
        assert!(!self.is_clear());
        assert!(
            self.literal_name_expected(),
            "literal_name_expected: {self}"
        );
        self.name.on_string_start(huffman_encoded, len);
    }

    fn on_name_data(&mut self, data: &[u8]) {
        assert!(self.started);
        assert!(!self.ended);
        assert!(
            self.literal_name_expected(),
            "literal_name_expected: {self}"
        );
        assert!(self.name.is_in_progress());
        self.name.on_string_data(data);
    }

    fn on_name_end(&mut self) {
        assert!(self.started);
        assert!(!self.ended);
        assert!(
            self.literal_name_expected(),
            "literal_name_expected: {self}"
        );
        assert!(self.name.is_in_progress());
        self.name.on_string_end();
    }

    fn on_value_start(&mut self, huffman_encoded: bool, len: usize) {
        assert!(self.started);
        assert!(!self.ended);
        if self.literal_name_expected() {
            assert!(self.name.has_ended());
        }
        assert!(
            self.literal_value_expected(),
            "literal_value_expected: {self}"
        );
        assert!(self.value.is_clear(), "value.is_clear: {}", self.value);
        self.value.on_string_start(huffman_encoded, len);
    }

    fn on_value_data(&mut self, data: &[u8]) {
        assert!(self.started);
        assert!(!self.ended);
        assert!(
            self.literal_value_expected(),
            "literal_value_expected: {self}"
        );
        assert!(self.value.is_in_progress());
        self.value.on_string_data(data);
    }

    fn on_value_end(&mut self) {
        assert!(self.started);
        assert!(!self.ended);
        assert!(
            self.literal_value_expected(),
            "literal_value_expected: {self}"
        );
        assert!(self.value.is_in_progress());
        self.value.on_string_end();
        self.ended = true;
    }

    fn on_dynamic_table_size_update(&mut self, size: usize) {
        assert!(!self.started);
        assert!(self.is_clear(), "is_clear: {self}");
        self.init(HpackEntryType::DynamicTableSizeUpdate, size);
        self.ended = true;
    }
}

impl fmt::Display for HpackEntryCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Type=")?;
        f.write_str(match self.header_type {
            Some(HpackEntryType::IndexedHeader) => "IndexedHeader",
            Some(HpackEntryType::DynamicTableSizeUpdate) => "DynamicTableSizeUpdate",
            Some(HpackEntryType::IndexedLiteralHeader) => "IndexedLiteralHeader",
            Some(HpackEntryType::UnindexedLiteralHeader) => "UnindexedLiteralHeader",
            Some(HpackEntryType::NeverIndexedLiteralHeader) => "NeverIndexedLiteralHeader",
            None => "<unset>",
        })?;
        if self.index != 0 {
            write!(f, " Index={}", self.index)?;
        }
        if !self.name.is_clear() {
            write!(f, " Name{}", self.name)?;
        }
        if !self.value.is_clear() {
            write!(f, " Value{}", self.value)?;
        }
        if !self.started {
            assert!(!self.ended);
            f.write_str(" !started")
        } else if !self.ended {
            f.write_str(" !ended")
        } else {
            f.write_str(" Complete")
        }
    }
}
