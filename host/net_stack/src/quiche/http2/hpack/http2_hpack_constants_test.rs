//! quiche/http2/hpack/http2_hpack_constants_test.cc at ac027f30, case for case. The rows that cast 123 and 124
//! to HpackEntryType are not ported: a Rust enum cannot hold a value outside its variants.

use super::http2_hpack_constants::{HpackEntryType, hpack_entry_type_to_string};

#[test]
fn hpack_entry_type_to_string_test() {
    assert_eq!(
        "kIndexedHeader",
        hpack_entry_type_to_string(HpackEntryType::IndexedHeader)
    );
    assert_eq!(
        "kDynamicTableSizeUpdate",
        hpack_entry_type_to_string(HpackEntryType::DynamicTableSizeUpdate)
    );
    assert_eq!(
        "kIndexedLiteralHeader",
        hpack_entry_type_to_string(HpackEntryType::IndexedLiteralHeader)
    );
    assert_eq!(
        "kUnindexedLiteralHeader",
        hpack_entry_type_to_string(HpackEntryType::UnindexedLiteralHeader)
    );
    assert_eq!(
        "kNeverIndexedLiteralHeader",
        hpack_entry_type_to_string(HpackEntryType::NeverIndexedLiteralHeader)
    );
}

#[test]
fn output_hpack_entry_type() {
    assert_eq!("kIndexedHeader", HpackEntryType::IndexedHeader.to_string());
    assert_eq!(
        "kDynamicTableSizeUpdate",
        HpackEntryType::DynamicTableSizeUpdate.to_string()
    );
    assert_eq!(
        "kIndexedLiteralHeader",
        HpackEntryType::IndexedLiteralHeader.to_string()
    );
    assert_eq!(
        "kUnindexedLiteralHeader",
        HpackEntryType::UnindexedLiteralHeader.to_string()
    );
    assert_eq!(
        "kNeverIndexedLiteralHeader",
        HpackEntryType::NeverIndexedLiteralHeader.to_string()
    );
}
