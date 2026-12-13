//! quiche/http2/hpack/decoder/hpack_entry_collector_test.cc at 0b2bc13f, case for case. EXPECT_FATAL_FAILURE is a
//! panic caught and its message matched. Each case's misuse is the negative control of the collector's checks.

use crate::quiche::http2::hpack::decoder::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::hpack_entry_collector::HpackEntryCollector;
use crate::quiche::http2::test_tools::hpack_string_collector::HpackStringCollector;
use crate::quiche::http2::test_tools::quiche_test::expect_debug_death;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

#[test]
fn clear() {
    let mut collector = HpackEntryCollector::default();
    assert!(collector.to_string().contains("!started"));
    assert!(collector.is_clear());
    collector.set_header_type(HpackEntryType::IndexedLiteralHeader);
    assert!(!collector.is_clear());
    collector.clear();
    assert!(collector.is_clear());
    collector.set_index(123);
    assert!(!collector.is_clear());
    collector.clear();
    assert!(collector.is_clear());
    collector.set_name(HpackStringCollector::new(b"name", true));
    assert!(!collector.is_clear());
    collector.clear();
    assert!(collector.is_clear());
    collector.set_value(HpackStringCollector::new(b"value", false));
    assert!(!collector.is_clear());
}

#[test]
fn indexed_header() {
    let mut collector = HpackEntryCollector::default();
    collector.on_indexed_header(123);
    assert!(!collector.is_clear());
    assert!(collector.is_complete());
    expect_success(collector.validate_indexed_header(123));
    assert!(collector.to_string().contains("IndexedHeader"));
    assert!(collector.to_string().contains("Complete"));
    // A used collector refuses a second entry.
    expect_debug_death(
        || {
            let mut collector = HpackEntryCollector::default();
            collector.on_indexed_header(1);
            collector.on_indexed_header(234);
        },
        "!self.started",
    );
}

#[test]
fn literal_value_header() {
    let mut collector = HpackEntryCollector::default();
    collector.on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 4);
    assert!(!collector.is_clear());
    assert!(!collector.is_complete());
    assert!(collector.to_string().contains("!ended"));
    collector.on_value_start(true, 5);
    collector.on_value_data(b"value");
    collector.on_value_end();
    assert!(!collector.is_clear());
    assert!(collector.is_complete());
    expect_success(collector.validate_literal_value_header(
        HpackEntryType::IndexedLiteralHeader,
        4,
        true,
        b"value",
    ));
    assert!(collector.to_string().contains("IndexedLiteralHeader"));
    assert!(collector.to_string().contains("Complete"));
    // A name indexed in a table has no literal name.
    expect_debug_death(
        || {
            let mut collector = HpackEntryCollector::default();
            collector.on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 1);
            collector.on_name_start(false, 10);
        },
        "literal_name_expected",
    );
}

#[test]
fn literal_name_value_header() {
    let mut collector = HpackEntryCollector::default();
    collector.on_start_literal_header(HpackEntryType::UnindexedLiteralHeader, 0);
    assert!(!collector.is_clear());
    assert!(!collector.is_complete());
    collector.on_name_start(false, 4);
    collector.on_name_data(b"na");
    collector.on_name_data(b"me");
    collector.on_name_end();
    collector.on_value_start(true, 5);
    collector.on_value_data(b"Value");
    collector.on_value_end();
    assert!(!collector.is_clear());
    assert!(collector.is_complete());
    expect_success(collector.validate_literal_name_value_header(
        HpackEntryType::UnindexedLiteralHeader,
        false,
        b"name",
        true,
        b"Value",
    ));
    // The value does not start before the name ends.
    expect_debug_death(
        || {
            let mut collector = HpackEntryCollector::default();
            collector.on_start_literal_header(HpackEntryType::NeverIndexedLiteralHeader, 0);
            collector.on_value_start(false, 10);
        },
        "self.name.has_ended()",
    );
}

#[test]
fn dynamic_table_size_update() {
    let mut collector = HpackEntryCollector::default();
    collector.on_dynamic_table_size_update(8192);
    assert!(!collector.is_clear());
    assert!(collector.is_complete());
    expect_success(collector.validate_dynamic_table_size_update(8192));
    assert_eq!(
        collector,
        HpackEntryCollector::new_index_or_size(HpackEntryType::DynamicTableSizeUpdate, 8192)
    );
    assert_ne!(
        collector,
        HpackEntryCollector::new_index_or_size(HpackEntryType::IndexedHeader, 8192)
    );
    assert_ne!(
        collector,
        HpackEntryCollector::new_index_or_size(HpackEntryType::DynamicTableSizeUpdate, 8191)
    );
    expect_debug_death(
        || {
            let mut collector = HpackEntryCollector::default();
            collector.on_dynamic_table_size_update(123);
            assert!(!collector.is_clear());
            assert!(collector.is_complete());
            expect_success(collector.validate_dynamic_table_size_update(123));
            collector.on_dynamic_table_size_update(234);
        },
        "!self.started",
    );
}
