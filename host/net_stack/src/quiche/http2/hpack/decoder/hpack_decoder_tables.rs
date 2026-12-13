//! quiche/http2/hpack/decoder/hpack_decoder_tables.cc at 0b2bc13f: the static and dynamic tables a decoder looks
//! indexed fields up in (RFC 7541 §2.3 Indexing Tables), with the dynamic table's eviction (§4.3 Entry Eviction
//! When Dynamic Table Size Changes, §4.4 Entry Eviction When Adding New Entries).

use std::collections::VecDeque;

use crate::quiche::http2::core::http2_constants::Http2SettingsInfo;
use crate::quiche::http2::hpack::hpack_constants::obtain_hpack_static_table;
use crate::quiche::http2::hpack::hpack_entry::HpackEntry;
use crate::quiche::http2::hpack::hpack_static_table::StaticEntryTable;
use crate::quiche::http2::hpack::http2_hpack_constants::FIRST_DYNAMIC_TABLE_INDEX;

/// The dynamic table, newest entry first.
pub struct HpackDecoderDynamicTable {
    table: VecDeque<HpackEntry>,
    /// The table's size limit, from the last dynamic table size update.
    size_limit: usize,
    /// The sum of the entries' sizes, which never exceeds `size_limit`.
    current_size: usize,
}

impl Default for HpackDecoderDynamicTable {
    fn default() -> Self {
        Self {
            table: VecDeque::new(),
            size_limit: Http2SettingsInfo::default_header_table_size() as usize,
            current_size: 0,
        }
    }
}

impl HpackDecoderDynamicTable {
    /// Sets the size limit, evicting the oldest entries until the table fits.
    pub fn dynamic_table_size_update(&mut self, size_limit: usize) {
        self.ensure_size_no_more_than(size_limit);
        debug_assert!(self.current_size <= size_limit);
        self.size_limit = size_limit;
    }

    /// Adds an entry, evicting the oldest until it fits; an entry larger than the whole table empties it and is
    /// not added.
    pub fn insert(&mut self, name: Vec<u8>, value: Vec<u8>) {
        let entry = HpackEntry::new(name, value);
        let entry_size = entry.size();
        if entry_size > self.size_limit {
            self.table.clear();
            self.current_size = 0;
            return;
        }
        let insert_limit = self.size_limit - entry_size;
        self.ensure_size_no_more_than(insert_limit);
        self.table.push_front(entry);
        self.current_size += entry_size;
        debug_assert!(self.current_size >= entry_size);
        debug_assert!(self.current_size <= self.size_limit);
    }

    /// The entry `index` places from the newest, if there is one.
    pub fn lookup(&self, index: usize) -> Option<&HpackEntry> {
        self.table.get(index)
    }

    pub fn size_limit(&self) -> usize {
        self.size_limit
    }

    pub fn current_size(&self) -> usize {
        self.current_size
    }

    fn ensure_size_no_more_than(&mut self, limit: usize) {
        while self.current_size > limit {
            self.remove_last_entry();
        }
        debug_assert!(self.current_size <= limit);
    }

    fn remove_last_entry(&mut self) {
        let last = self
            .table
            .pop_back()
            .expect("a table larger than its limit has an entry");
        debug_assert!(self.current_size >= last.size());
        self.current_size -= last.size();
        // The table is empty exactly when its size is 0.
        debug_assert_eq!(self.table.is_empty(), self.current_size == 0);
    }
}

pub struct HpackDecoderTables {
    static_entries: &'static StaticEntryTable,
    dynamic_table: HpackDecoderDynamicTable,
}

impl Default for HpackDecoderTables {
    fn default() -> Self {
        Self {
            static_entries: obtain_hpack_static_table().get_static_entries(),
            dynamic_table: HpackDecoderDynamicTable::default(),
        }
    }
}

impl HpackDecoderTables {
    pub fn dynamic_table_size_update(&mut self, size_limit: usize) {
        self.dynamic_table.dynamic_table_size_update(size_limit);
    }

    pub fn insert(&mut self, name: Vec<u8>, value: Vec<u8>) {
        self.dynamic_table.insert(name, value);
    }

    /// The entry at `index` in the combined index space (RFC 7541 §2.3.3 Index Address Space): 1 to 61 is the
    /// static table, 62 on the dynamic table, newest first. None for 0 or past the dynamic table's end.
    pub fn lookup(&self, index: usize) -> Option<&HpackEntry> {
        if index == 0 {
            None
        } else if index < FIRST_DYNAMIC_TABLE_INDEX {
            Some(&self.static_entries[index - 1])
        } else {
            self.dynamic_table.lookup(index - FIRST_DYNAMIC_TABLE_INDEX)
        }
    }

    pub fn header_table_size_limit(&self) -> usize {
        self.dynamic_table.size_limit()
    }

    pub fn current_header_table_size(&self) -> usize {
        self.dynamic_table.current_size()
    }

    /// The number of dynamic table entries, which quiche's tests read through a peer.
    #[cfg(test)]
    pub fn num_dynamic_entries(&self) -> usize {
        self.dynamic_table.table.len()
    }
}
