//! quiche/http2/hpack/hpack_header_table.cc at 0b2bc13f: the encoder's view of the static table and its own
//! dynamic table (RFC 7541 §2.3 Indexing Tables), looked up by name and value or by name, with eviction as RFC
//! 7541 §4.3 Entry Eviction When Dynamic Table Size Changes and §4.4 Entry Eviction When Adding New Entries
//! describe.
//!
//! Indexes are 1-based over the static table and then the dynamic table, newest first (RFC 7541 §2.3.3 Index
//! Address Space). A dynamic entry's index is derived from its insertion number, so no index is rewritten when
//! an entry is added or evicted.

use std::collections::HashMap;
use std::collections::VecDeque;

use super::hpack_constants::{DEFAULT_HEADER_TABLE_SIZE_SETTING, obtain_hpack_static_table};
use super::hpack_entry::{HpackEntry, HpackLookupEntry};
#[cfg(test)]
use super::hpack_static_table::StaticEntryTable;
use super::hpack_static_table::{NameToEntryMap, NameValueToEntryMap, STATIC_TABLE_SIZE};

/// What get_by_name and get_by_name_and_value return when no entry matches; no HPACK index is 0.
pub const HPACK_ENTRY_NOT_FOUND: usize = 0;

/// The dynamic table, oldest entry first.
pub type DynamicEntryTable = VecDeque<HpackEntry>;

pub struct HpackHeaderTable {
    dynamic_entries: DynamicEntryTable,
    static_index: &'static NameValueToEntryMap,
    static_name_index: &'static NameToEntryMap,
    /// The insertion number of the newest dynamic entry with each name and value, by name and then value. quiche
    /// keys a set of entry pointers through a hasher that reads the entries; std's HashMap cannot look up
    /// through another container, so the index owns copies of the keys, bounded by max_size.
    dynamic_index: HashMap<Vec<u8>, HashMap<Vec<u8>, usize>>,
    /// The insertion number of the newest dynamic entry with each name.
    dynamic_name_index: HashMap<Vec<u8>, usize>,
    /// The last acknowledged SETTINGS_HEADER_TABLE_SIZE.
    settings_size_bound: usize,
    /// The table's size (RFC 7541 §4.1 Calculating Table Size), at most max_size, which is at most
    /// settings_size_bound.
    size: usize,
    max_size: usize,
    /// The number of entries ever added, evicted ones included.
    dynamic_table_insertions: usize,
}

impl Default for HpackHeaderTable {
    fn default() -> Self {
        Self::new()
    }
}

impl HpackHeaderTable {
    pub fn new() -> Self {
        let static_table = obtain_hpack_static_table();
        Self {
            dynamic_entries: DynamicEntryTable::new(),
            static_index: static_table.get_static_index(),
            static_name_index: static_table.get_static_name_index(),
            dynamic_index: HashMap::new(),
            dynamic_name_index: HashMap::new(),
            settings_size_bound: DEFAULT_HEADER_TABLE_SIZE_SETTING as usize,
            size: 0,
            max_size: DEFAULT_HEADER_TABLE_SIZE_SETTING as usize,
            dynamic_table_insertions: 0,
        }
    }

    pub fn settings_size_bound(&self) -> usize {
        self.settings_size_bound
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn max_size(&self) -> usize {
        self.max_size
    }

    /// The index of an entry's insertion number.
    fn dynamic_index_of(&self, added_index: usize) -> usize {
        self.dynamic_table_insertions - added_index + STATIC_TABLE_SIZE
    }

    /// The index of the lowest-index entry named `name`, or HPACK_ENTRY_NOT_FOUND.
    pub fn get_by_name(&self, name: &[u8]) -> usize {
        if let Some(&i) = self.static_name_index.get(name) {
            return 1 + i;
        }
        if let Some(&added_index) = self.dynamic_name_index.get(name) {
            return self.dynamic_index_of(added_index);
        }
        HPACK_ENTRY_NOT_FOUND
    }

    /// The index of the lowest-index entry of `name` and `value`, or HPACK_ENTRY_NOT_FOUND.
    pub fn get_by_name_and_value(&self, name: &[u8], value: &[u8]) -> usize {
        if let Some(&i) = self.static_index.get(&HpackLookupEntry { name, value }) {
            return 1 + i;
        }
        if let Some(&added_index) = self.dynamic_index.get(name).and_then(|v| v.get(value)) {
            return self.dynamic_index_of(added_index);
        }
        HPACK_ENTRY_NOT_FOUND
    }

    /// Sets the table's maximum size, at most settings_size_bound, evicting entries as needed (RFC 7541 §4.3).
    pub fn set_max_size(&mut self, max_size: usize) {
        assert!(
            max_size <= self.settings_size_bound,
            "max_size {max_size} exceeds settings_size_bound {}",
            self.settings_size_bound
        );
        self.max_size = max_size;
        if self.size > self.max_size {
            self.evict(self.eviction_count_to_reclaim(self.size - self.max_size));
            assert!(self.size <= self.max_size);
        }
    }

    /// Sets the SETTINGS_HEADER_TABLE_SIZE bound, and the maximum size to it.
    pub fn set_settings_header_table_size(&mut self, settings_size: usize) {
        self.settings_size_bound = settings_size;
        self.set_max_size(self.settings_size_bound);
    }

    /// The entries adding `name` and `value` would evict, oldest first (RFC 7541 §4.4); none is evicted.
    pub fn eviction_set(
        &self,
        name: &[u8],
        value: &[u8],
    ) -> std::collections::vec_deque::Iter<'_, HpackEntry> {
        let eviction_count = self.eviction_count_for_entry(name, value);
        self.dynamic_entries.range(..eviction_count)
    }

    /// Adds an entry of `name` and `value`, evicting entries as needed (RFC 7541 §4.4). An entry larger than
    /// max_size empties the table and is not added.
    pub fn try_add_entry(&mut self, name: &[u8], value: &[u8]) {
        self.evict(self.eviction_count_for_entry(name, value));

        let entry_size = HpackEntry::size_of(name, value);
        if entry_size > self.max_size - self.size {
            // The whole table was evicted and there is still no room.
            debug_assert!(self.dynamic_entries.is_empty());
            debug_assert_eq!(0, self.size);
            return;
        }

        let added_index = self.dynamic_table_insertions;
        self.dynamic_entries.push_back(HpackEntry::with_added_index(
            name.to_vec(),
            value.to_vec(),
            added_index,
        ));
        self.dynamic_table_insertions += 1;
        self.size += entry_size;

        // A newer entry of the same name and value, or of the same name, replaces the older in the index.
        let values = self.dynamic_index.entry(name.to_vec()).or_default();
        if let Some(old) = values.insert(value.to_vec(), added_index) {
            debug_assert!(added_index > old);
        }
        if let Some(old) = self.dynamic_name_index.insert(name.to_vec(), added_index) {
            debug_assert!(added_index > old);
        }
    }

    /// The number of evictions adding `name` and `value` needs.
    fn eviction_count_for_entry(&self, name: &[u8], value: &[u8]) -> usize {
        let available_size = self.max_size - self.size;
        let entry_size = HpackEntry::size_of(name, value);
        if entry_size <= available_size {
            return 0;
        }
        self.eviction_count_to_reclaim(entry_size - available_size)
    }

    /// The number of evictions, oldest first, that reclaim `reclaim_size`.
    fn eviction_count_to_reclaim(&self, mut reclaim_size: usize) -> usize {
        let mut count = 0;
        for entry in &self.dynamic_entries {
            if reclaim_size == 0 {
                break;
            }
            reclaim_size -= reclaim_size.min(entry.size());
            count += 1;
        }
        count
    }

    /// Evicts the `count` oldest entries.
    fn evict(&mut self, count: usize) {
        for _ in 0..count {
            let entry = self
                .dynamic_entries
                .pop_front()
                .expect("evicting from an empty dynamic table");
            self.size -= entry.size();
            // An index entry is removed only when it names this entry, not a newer one with the same key.
            let values = self.dynamic_index.get_mut(entry.name());
            debug_assert!(
                values
                    .as_ref()
                    .is_some_and(|v| v.contains_key(entry.value())),
                "a dynamic entry is missing from dynamic_index"
            );
            if let Some(values) = values
                && values.get(entry.value()) == Some(&entry.added_index())
            {
                values.remove(entry.value());
                if values.is_empty() {
                    self.dynamic_index.remove(entry.name());
                }
            }
            let named = self.dynamic_name_index.get(entry.name());
            debug_assert!(
                named.is_some(),
                "a dynamic entry is missing from dynamic_name_index"
            );
            if named == Some(&entry.added_index()) {
                self.dynamic_name_index.remove(entry.name());
            }
        }
        if self.dynamic_entries.is_empty() {
            self.dynamic_index.clear();
            self.dynamic_name_index.clear();
        }
    }

    /// The dynamic entries, as quiche's tests reach them through HpackHeaderTablePeer.
    #[cfg(test)]
    pub(crate) fn peer_dynamic_entries(&self) -> &DynamicEntryTable {
        &self.dynamic_entries
    }

    /// The static entries, which quiche's table holds for HpackHeaderTablePeer alone.
    #[cfg(test)]
    pub(crate) fn peer_static_entries(&self) -> &'static StaticEntryTable {
        obtain_hpack_static_table().get_static_entries()
    }

    #[cfg(test)]
    pub(crate) fn peer_dynamic_table_insertions(&self) -> usize {
        self.dynamic_table_insertions
    }

    #[cfg(test)]
    pub(crate) fn peer_eviction_count_for_entry(&self, name: &[u8], value: &[u8]) -> usize {
        self.eviction_count_for_entry(name, value)
    }

    #[cfg(test)]
    pub(crate) fn peer_eviction_count_to_reclaim(&self, reclaim_size: usize) -> usize {
        self.eviction_count_to_reclaim(reclaim_size)
    }

    #[cfg(test)]
    pub(crate) fn peer_evict(&mut self, count: usize) {
        self.evict(count)
    }
}
