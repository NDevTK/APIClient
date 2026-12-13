//! quiche/http2/hpack/hpack_header_table_test.cc at 0b2bc13f, case for case. HpackHeaderTablePeer's reads are
//! the table's cfg(test) accessors. The FUZZ_TEST CanCallMethodSequence runs here over call sequences drawn
//! from Http2Random. Negative controls check that a max size over the settings bound is refused and that a
//! wrong expected index fails.

use super::hpack_constants::DEFAULT_HEADER_TABLE_SIZE_SETTING;
use super::hpack_entry::{HPACK_ENTRY_SIZE_OVERHEAD, HpackEntry};
use super::hpack_header_table::{HPACK_ENTRY_NOT_FOUND, HpackHeaderTable};
use super::hpack_static_table::STATIC_TABLE_SIZE;
use crate::quiche::http2::test_tools::http2_random::Http2Random;

const DEFAULT_SIZE: usize = DEFAULT_HEADER_TABLE_SIZE_SETTING as usize;

/// An entry whose size is `size`.
fn make_entry_of_size(size: usize) -> HpackEntry {
    assert!(size >= HPACK_ENTRY_SIZE_OVERHEAD);
    let name = vec![b'n'; (size - HPACK_ENTRY_SIZE_OVERHEAD) / 2];
    let value = vec![b'v'; size - HPACK_ENTRY_SIZE_OVERHEAD - name.len()];
    let entry = HpackEntry::new(name, value);
    assert_eq!(size, entry.size());
    entry
}

/// Entries whose sizes total `total_size`.
fn make_entries_of_total_size(total_size: usize) -> Vec<HpackEntry> {
    assert!(total_size >= HPACK_ENTRY_SIZE_OVERHEAD);
    let mut entry_size = HPACK_ENTRY_SIZE_OVERHEAD;
    let mut remaining_size = total_size;
    let mut entries = Vec::new();
    while remaining_size > 0 {
        assert!(entry_size <= remaining_size);
        entries.push(make_entry_of_size(entry_size));
        remaining_size -= entry_size;
        entry_size = remaining_size.min(entry_size + 32);
    }
    entries
}

/// Adds `entries` to `table`, expecting no eviction.
fn add_entries_expect_no_eviction(table: &mut HpackHeaderTable, entries: &[HpackEntry]) {
    for it in entries {
        assert_eq!(0, table.eviction_set(it.name(), it.value()).count());

        let old_size = table.peer_dynamic_entries().len();
        table.try_add_entry(it.name(), it.value());
        assert_eq!(old_size + 1, table.peer_dynamic_entries().len());
    }
}

fn first_static_entry(table: &HpackHeaderTable) -> *const HpackEntry {
    table.peer_static_entries().first().unwrap()
}

fn last_static_entry(table: &HpackHeaderTable) -> *const HpackEntry {
    table.peer_static_entries().last().unwrap()
}

#[test]
fn static_table_initialization() {
    let table = HpackHeaderTable::new();
    assert_eq!(0, table.size());
    assert_eq!(DEFAULT_SIZE, table.max_size());
    assert_eq!(DEFAULT_SIZE, table.settings_size_bound());

    assert_eq!(0, table.peer_dynamic_entries().len());
    assert_eq!(0, table.peer_dynamic_table_insertions());

    // The static entries are in the table and its index, 1-based.
    let static_entries = table.peer_static_entries();
    assert_eq!(STATIC_TABLE_SIZE, static_entries.len());
    for (i, entry) in static_entries.iter().enumerate() {
        assert_eq!(
            i + 1,
            table.get_by_name_and_value(entry.name(), entry.value())
        );
    }
}

#[test]
fn basic_dynamic_entry_insertion_and_eviction() {
    let mut table = HpackHeaderTable::new();
    assert_eq!(STATIC_TABLE_SIZE, table.peer_static_entries().len());

    let first = first_static_entry(&table);
    let last = last_static_entry(&table);

    table.try_add_entry(b"header-key", b"Header Value");
    let entry = table.peer_dynamic_entries().front().unwrap();
    assert_eq!(b"header-key", entry.name());
    assert_eq!(b"Header Value", entry.value());

    assert_eq!(entry.size(), table.size());
    assert_eq!(1, table.peer_dynamic_entries().len());
    assert_eq!(STATIC_TABLE_SIZE, table.peer_static_entries().len());

    assert_eq!(
        62,
        table.get_by_name_and_value(b"header-key", b"Header Value")
    );

    // The static entries do not move.
    assert_eq!(first, first_static_entry(&table));
    assert_eq!(last, last_static_entry(&table));

    table.peer_evict(1);
    assert_eq!(0, table.size());
    assert_eq!(0, table.peer_dynamic_entries().len());
    assert_eq!(STATIC_TABLE_SIZE, table.peer_static_entries().len());

    assert_eq!(first, first_static_entry(&table));
    assert_eq!(last, last_static_entry(&table));
}

#[test]
fn entry_indexing() {
    let mut table = HpackHeaderTable::new();
    let first = first_static_entry(&table);
    let last = last_static_entry(&table);
    let first_static_name = table.peer_static_entries()[0].name().to_vec();
    let first_static_value = table.peer_static_entries()[0].value().to_vec();

    // Static entries are found by name and by name and value.
    assert_eq!(1, table.get_by_name(&first_static_name));
    assert_eq!(
        1,
        table.get_by_name_and_value(&first_static_name, &first_static_value)
    );

    // Entries that repeat names, and names and values, of dynamic and static entries.
    table.try_add_entry(&first_static_name, &first_static_value);
    table.try_add_entry(&first_static_name, b"Value Four");
    table.try_add_entry(b"key-1", b"Value One");
    table.try_add_entry(b"key-2", b"Value Three");
    table.try_add_entry(b"key-1", b"Value Two");
    table.try_add_entry(b"key-2", b"Value Three");
    table.try_add_entry(b"key-2", b"Value Four");

    // The static entry is identical to the one at 68; the smaller index is returned.
    assert_eq!(
        1,
        table.get_by_name_and_value(&first_static_name, &first_static_value)
    );
    assert_eq!(
        67,
        table.get_by_name_and_value(&first_static_name, b"Value Four")
    );
    assert_eq!(66, table.get_by_name_and_value(b"key-1", b"Value One"));
    assert_eq!(64, table.get_by_name_and_value(b"key-1", b"Value Two"));
    // Identical to the one at 65; the smaller index is returned.
    assert_eq!(63, table.get_by_name_and_value(b"key-2", b"Value Three"));
    assert_eq!(62, table.get_by_name_and_value(b"key-2", b"Value Four"));

    assert_eq!(first, first_static_entry(&table));
    assert_eq!(last, last_static_entry(&table));

    // By name, the most recently added entry.
    assert_eq!(64, table.get_by_name(b"key-1"));
    assert_eq!(62, table.get_by_name(b"key-2"));
    assert_eq!(1, table.get_by_name(&first_static_name));
    assert_eq!(HPACK_ENTRY_NOT_FOUND, table.get_by_name(b"not-present"));

    // By name and value, the lowest-index static entry, else the highest-index dynamic one.
    assert_eq!(66, table.get_by_name_and_value(b"key-1", b"Value One"));
    assert_eq!(64, table.get_by_name_and_value(b"key-1", b"Value Two"));
    assert_eq!(63, table.get_by_name_and_value(b"key-2", b"Value Three"));
    assert_eq!(62, table.get_by_name_and_value(b"key-2", b"Value Four"));
    assert_eq!(
        1,
        table.get_by_name_and_value(&first_static_name, &first_static_value)
    );
    assert_eq!(
        67,
        table.get_by_name_and_value(&first_static_name, b"Value Four")
    );
    assert_eq!(
        HPACK_ENTRY_NOT_FOUND,
        table.get_by_name_and_value(b"key-1", b"Not Present")
    );
    assert_eq!(
        HPACK_ENTRY_NOT_FOUND,
        table.get_by_name_and_value(b"not-present", b"Value One")
    );

    // Evicting the first entry leaves its name and value found in the static table, and the second found.
    table.peer_evict(1);
    assert_eq!(
        1,
        table.get_by_name_and_value(&first_static_name, &first_static_value)
    );
    assert_eq!(
        67,
        table.get_by_name_and_value(&first_static_name, b"Value Four")
    );

    // Evicting the second, its name and value are not found.
    table.peer_evict(1);
    assert_eq!(
        HPACK_ENTRY_NOT_FOUND,
        table.get_by_name_and_value(&first_static_name, b"Value Four")
    );

    assert_eq!(first, first_static_entry(&table));
    assert_eq!(last, last_static_entry(&table));
}

#[test]
fn set_sizes() {
    let mut table = HpackHeaderTable::new();
    let (key, value) = (b"key", b"value");
    let entry_size = HpackEntry::size_of(key, value);
    table.try_add_entry(key, value);
    table.try_add_entry(key, value);
    table.try_add_entry(key, value);

    // Exactly large enough: no eviction.
    let max_size = entry_size * 3;
    table.set_max_size(max_size);
    assert_eq!(3, table.peer_dynamic_entries().len());

    // Just too small: one eviction.
    let max_size = entry_size * 3 - 1;
    table.set_max_size(max_size);
    assert_eq!(2, table.peer_dynamic_entries().len());

    // In production the size passed is never larger than settings_size_bound.
    assert_eq!(DEFAULT_SIZE, table.settings_size_bound());
    table.set_settings_header_table_size(DEFAULT_SIZE * 3 + 1);
    assert_eq!(DEFAULT_SIZE * 3 + 1, table.max_size());

    // SETTINGS_HEADER_TABLE_SIZE bounds max_size, and forces evictions.
    let max_size = entry_size - 1;
    table.set_settings_header_table_size(max_size);
    assert_eq!(max_size, table.max_size());
    assert_eq!(max_size, table.settings_size_bound());
    assert_eq!(0, table.peer_dynamic_entries().len());
}

#[test]
fn eviction_count_for_entry() {
    let mut table = HpackHeaderTable::new();
    let (key, value) = (b"key".as_slice(), b"value".as_slice());
    let entry_size = HpackEntry::size_of(key, value);
    table.try_add_entry(key, value);
    table.try_add_entry(key, value);

    // Room for exactly a third entry.
    table.set_max_size(entry_size * 3);
    assert_eq!(0, table.peer_eviction_count_for_entry(key, value));
    assert_eq!(1, table.peer_eviction_count_for_entry(key, b"valuex"));

    // No room: a third entry forces evictions.
    table.set_max_size(entry_size * 2);
    assert_eq!(1, table.peer_eviction_count_for_entry(key, value));
    assert_eq!(2, table.peer_eviction_count_for_entry(key, b"valuex"));
}

#[test]
fn eviction_count_to_reclaim() {
    let mut table = HpackHeaderTable::new();
    let (key, value) = (b"key", b"value");
    let entry_size = HpackEntry::size_of(key, value);
    table.try_add_entry(key, value);
    table.try_add_entry(key, value);

    assert_eq!(1, table.peer_eviction_count_to_reclaim(1));
    assert_eq!(1, table.peer_eviction_count_to_reclaim(entry_size));
    assert_eq!(2, table.peer_eviction_count_to_reclaim(entry_size + 1));
    assert_eq!(2, table.peer_eviction_count_to_reclaim(entry_size * 2));
}

/// Fills a table; most of the checks are in add_entries_expect_no_eviction.
#[test]
fn try_add_entry_basic() {
    let mut table = HpackHeaderTable::new();
    assert_eq!(0, table.size());
    assert_eq!(table.settings_size_bound(), table.max_size());

    let entries = make_entries_of_total_size(table.max_size());

    add_entries_expect_no_eviction(&mut table, &entries);
    assert_eq!(table.max_size(), table.size());
    assert_eq!(table.settings_size_bound(), table.size());
}

/// Fills a table, then lowers its max size to evict one entry at a time.
#[test]
fn set_max_size() {
    let mut table = HpackHeaderTable::new();
    let entries = make_entries_of_total_size(DEFAULT_SIZE / 2);
    add_entries_expect_no_eviction(&mut table, &entries);

    for i in 0..entries.len() {
        let mut expected_count = entries.len() - i;
        assert_eq!(expected_count, table.peer_dynamic_entries().len());

        table.set_max_size(table.size() + 1);
        assert_eq!(expected_count, table.peer_dynamic_entries().len());

        table.set_max_size(table.size());
        assert_eq!(expected_count, table.peer_dynamic_entries().len());

        expected_count -= 1;
        table.set_max_size(table.size() - 1);
        assert_eq!(expected_count, table.peer_dynamic_entries().len());
    }
    assert_eq!(0, table.size());
}

/// Fills a table, then adds an entry that evicts all but the newest.
#[test]
fn try_add_entry_eviction() {
    let mut table = HpackHeaderTable::new();
    let entries = make_entries_of_total_size(table.max_size());
    add_entries_expect_no_eviction(&mut table, &entries);

    let survivor = table.peer_dynamic_entries().back().unwrap();
    let (survivor_name, survivor_value) = (survivor.name().to_vec(), survivor.value().to_vec());

    let long_entry = make_entry_of_size(table.max_size() - survivor.size());

    // All the dynamic entries but the newest are to be evicted.
    assert_eq!(
        table.peer_dynamic_entries().len() - 1,
        table
            .eviction_set(long_entry.name(), long_entry.value())
            .count()
    );

    table.try_add_entry(long_entry.name(), long_entry.value());
    assert_eq!(2, table.peer_dynamic_entries().len());
    assert_eq!(
        63,
        table.get_by_name_and_value(&survivor_name, &survivor_value)
    );
    assert_eq!(
        62,
        table.get_by_name_and_value(long_entry.name(), long_entry.value())
    );
}

/// Fills a table, then adds an entry larger than the table, which empties it.
#[test]
fn try_add_too_large_entry() {
    let mut table = HpackHeaderTable::new();
    let entries = make_entries_of_total_size(table.max_size());
    add_entries_expect_no_eviction(&mut table, &entries);

    let long_entry = make_entry_of_size(table.max_size() + 1);

    // All the entries are to be evicted.
    assert_eq!(
        table.peer_dynamic_entries().len(),
        table
            .eviction_set(long_entry.name(), long_entry.value())
            .count()
    );

    table.try_add_entry(long_entry.name(), long_entry.value());
    assert_eq!(0, table.peer_dynamic_entries().len());
}

/// A short string over a small alphabet, so names and values repeat.
fn random_key(random: &mut Http2Random) -> Vec<u8> {
    let length = random.uniform(4) as usize;
    random.rand_string_with_alphabet(length, b"ab")
}

/// The FUZZ_TEST CanCallMethodSequence: calls each method in random sequences, with SetMaxSize's argument
/// reduced and skipped above the settings bound as quiche's does.
#[test]
fn can_call_method_sequence() {
    let mut random = Http2Random::new();
    for _ in 0..200 {
        let mut table = HpackHeaderTable::new();
        for _ in 0..random.uniform(64) {
            match random.uniform(6) {
                0 => {
                    table.get_by_name(&random_key(&mut random));
                }
                1 => {
                    table.get_by_name_and_value(&random_key(&mut random), &random_key(&mut random));
                }
                2 => {
                    let max_size = random.rand64() as usize % (DEFAULT_SIZE + 1);
                    if max_size <= table.settings_size_bound() {
                        table.set_max_size(max_size);
                    }
                }
                3 => {
                    let size = random.random_size_skewed_low(2 * DEFAULT_SIZE as u64) as usize;
                    table.set_settings_header_table_size(size);
                }
                4 => {
                    let (name, value) = (random_key(&mut random), random_key(&mut random));
                    table.eviction_set(&name, &value).count();
                }
                _ => {
                    let (name, value) = (random_key(&mut random), random_key(&mut random));
                    table.try_add_entry(&name, &value);
                }
            }
            assert!(table.size() <= table.max_size());
            assert!(table.max_size() <= table.settings_size_bound());
        }
    }
}

#[test]
#[should_panic(expected = "max_size 4097 exceeds settings_size_bound 4096")]
fn negative_control_max_size_over_settings_bound() {
    HpackHeaderTable::new().set_max_size(DEFAULT_SIZE + 1);
}

#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_wrong_expected_index() {
    let mut table = HpackHeaderTable::new();
    table.try_add_entry(b"key-1", b"Value One");
    table.try_add_entry(b"key-1", b"Value Two");
    assert_eq!(62, table.get_by_name_and_value(b"key-1", b"Value One"));
}
