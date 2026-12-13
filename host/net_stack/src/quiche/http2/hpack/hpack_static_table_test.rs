//! quiche/http2/hpack/hpack_static_table_test.cc at 0b2bc13f, case for case.

use super::hpack_constants::{hpack_static_table_vector, obtain_hpack_static_table};
use super::hpack_static_table::{HpackStaticTable, STATIC_TABLE_SIZE};
use std::collections::BTreeSet;

#[test]
fn initialize() {
    let mut table = HpackStaticTable::default();
    assert!(!table.is_initialized());
    table.initialize(hpack_static_table_vector());
    assert!(table.is_initialized());

    let static_entries = table.get_static_entries();
    assert_eq!(STATIC_TABLE_SIZE, static_entries.len());

    let static_index = table.get_static_index();
    assert_eq!(STATIC_TABLE_SIZE, static_index.len());

    let static_name_index = table.get_static_name_index();
    let names: BTreeSet<&[u8]> = static_entries.iter().map(|e| e.name()).collect();
    assert_eq!(names.len(), static_name_index.len());
}

#[test]
fn is_singleton() {
    let static_table_one: *const HpackStaticTable = obtain_hpack_static_table();
    let static_table_two: *const HpackStaticTable = obtain_hpack_static_table();
    assert_eq!(static_table_one, static_table_two);
}
