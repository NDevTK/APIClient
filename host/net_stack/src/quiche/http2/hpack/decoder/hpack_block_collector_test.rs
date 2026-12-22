//! quiche/http2/hpack/decoder/hpack_block_collector_test.cc at ac027f30, case for case. Its expected failures of
//! verify_eq are the collector's negative controls.

use crate::quiche::http2::hpack::decoder::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;
use crate::quiche::http2::test_tools::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::test_tools::hpack_block_collector::HpackBlockCollector;
use crate::quiche::http2::test_tools::verify_macros::expect_success;

#[test]
fn clear() {
    let mut collector = HpackBlockCollector::default();
    assert!(collector.is_clear());
    assert!(collector.is_not_pending());

    collector.on_indexed_header(234);
    assert!(!collector.is_clear());
    assert!(collector.is_not_pending());

    collector.clear();
    assert!(collector.is_clear());
    assert!(collector.is_not_pending());

    collector.on_dynamic_table_size_update(0);
    assert!(!collector.is_clear());
    assert!(collector.is_not_pending());

    collector.clear();
    collector.on_start_literal_header(HpackEntryType::IndexedLiteralHeader, 1);
    assert!(!collector.is_clear());
    assert!(!collector.is_not_pending());
}

#[test]
fn indexed_header() {
    let mut a = HpackBlockCollector::default();
    a.on_indexed_header(123);
    expect_success(a.validate_sole_indexed_header(123));

    let mut b = HpackBlockCollector::default();
    assert!(a.verify_eq(&b).is_err());

    b.on_indexed_header(1);
    expect_success(b.validate_sole_indexed_header(1));
    assert!(a.verify_eq(&b).is_err());

    b.clear();
    b.on_indexed_header(123);
    expect_success(a.verify_eq(&b));

    b.on_indexed_header(234);
    assert!(b.verify_eq(&a).is_err());

    a.on_indexed_header(234);
    expect_success(b.verify_eq(&a));

    let mut expected = HpackBlockBuilder::default();
    expected.append_indexed_header(123);
    expected.append_indexed_header(234);
    assert_eq!(3, expected.size());

    let mut actual = HpackBlockBuilder::default();
    a.append_to_hpack_block_builder(&mut actual);
    assert_eq!(3, actual.size());

    assert_eq!(expected.buffer(), actual.buffer());
}

#[test]
fn dynamic_table_size_update() {
    let mut a = HpackBlockCollector::default();
    a.on_dynamic_table_size_update(0);
    expect_success(a.validate_sole_dynamic_table_size_update(0));

    let mut b = HpackBlockCollector::default();
    assert!(a.verify_eq(&b).is_err());

    b.on_dynamic_table_size_update(1);
    expect_success(b.validate_sole_dynamic_table_size_update(1));
    assert!(a.verify_eq(&b).is_err());

    b.clear();
    b.on_dynamic_table_size_update(0);
    expect_success(a.verify_eq(&b));

    b.on_dynamic_table_size_update(4096);
    assert!(b.verify_eq(&a).is_err());

    a.on_dynamic_table_size_update(4096);
    expect_success(b.verify_eq(&a));

    let mut expected = HpackBlockBuilder::default();
    expected.append_dynamic_table_size_update(0);
    expected.append_dynamic_table_size_update(4096);
    assert_eq!(4, expected.size());

    let mut actual = HpackBlockBuilder::default();
    a.append_to_hpack_block_builder(&mut actual);
    assert_eq!(4, actual.size());

    assert_eq!(expected.buffer(), actual.buffer());
}
