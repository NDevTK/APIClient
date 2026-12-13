//! quiche/http2/hpack/hpack_static_table.cc at 0b2bc13f: the static table's entries, and the indexes by name and
//! value and by name that the encoder looks entries up in. The indexes key on the source table's static bytes.
//!
//! quiche declares the table and index types in hpack_header_table.h; they stay here beside the table they index.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use super::hpack_constants::HpackStaticEntry;
use super::hpack_entry::{HpackEntry, HpackLookupEntry};

/// The number of entries in the static table (RFC 7541 Appendix A).
pub const STATIC_TABLE_SIZE: usize = 61;

pub type StaticEntryTable = Vec<HpackEntry>;
/// An entry's position in its table by its name and value.
pub type NameValueToEntryMap = HashMap<HpackLookupEntry<'static>, usize>;
/// The position of the first entry with a name.
pub type NameToEntryMap = HashMap<&'static [u8], usize>;

#[derive(Default)]
pub struct HpackStaticTable {
    static_entries: StaticEntryTable,
    static_index: NameValueToEntryMap,
    static_name_index: NameToEntryMap,
}

impl HpackStaticTable {
    /// Builds the table from `static_entry_table`, once.
    pub fn initialize(&mut self, static_entry_table: &'static [HpackStaticEntry]) {
        assert!(!self.is_initialized());
        self.static_entries.reserve(static_entry_table.len());
        for (insertion_count, it) in static_entry_table.iter().enumerate() {
            self.static_entries
                .push(HpackEntry::new(it.name.to_vec(), it.value.to_vec()));
            let key = HpackLookupEntry {
                name: it.name,
                value: it.value,
            };
            // Each name and value appears once.
            assert!(self.static_index.insert(key, insertion_count).is_none());
            // A name keeps its first position.
            if let Entry::Vacant(e) = self.static_name_index.entry(it.name) {
                e.insert(insertion_count);
            }
        }
    }

    pub fn is_initialized(&self) -> bool {
        !self.static_entries.is_empty()
    }

    pub fn get_static_entries(&self) -> &StaticEntryTable {
        &self.static_entries
    }

    pub fn get_static_index(&self) -> &NameValueToEntryMap {
        &self.static_index
    }

    pub fn get_static_name_index(&self) -> &NameToEntryMap {
        &self.static_name_index
    }
}
