//! quiche/http2/hpack/hpack_entry_test.cc at ac027f30, case for case. absl::Hash is the standard library's
//! hasher here.

use super::hpack_entry::{HpackEntry, HpackLookupEntry};
use std::hash::{BuildHasher, RandomState};

fn hash(entry: &HpackLookupEntry<'_>) -> u64 {
    // One RandomState for every hash, so equal entries hash equally.
    thread_local!(static STATE: RandomState = RandomState::new());
    STATE.with(|s| s.hash_one(entry))
}

#[test]
fn entry_names_differ() {
    let entry1 = HpackLookupEntry {
        name: b"header",
        value: b"value",
    };
    let entry2 = HpackLookupEntry {
        name: b"HEADER",
        value: b"value",
    };
    assert!(entry1 != entry2);
    assert_ne!(hash(&entry1), hash(&entry2));
}

#[test]
fn entry_values_differ() {
    let entry1 = HpackLookupEntry {
        name: b"header",
        value: b"value",
    };
    let entry2 = HpackLookupEntry {
        name: b"header",
        value: b"VALUE",
    };
    assert!(entry1 != entry2);
    assert_ne!(hash(&entry1), hash(&entry2));
}

#[test]
fn entries_equal() {
    let entry1 = HpackLookupEntry {
        name: b"name",
        value: b"value",
    };
    let entry2 = HpackLookupEntry {
        name: b"name",
        value: b"value",
    };
    assert!(entry1 == entry2);
    assert_eq!(hash(&entry1), hash(&entry2));
}

#[test]
fn basic_entry() {
    let entry = HpackEntry::new(b"header-name".to_vec(), b"header value".to_vec());
    assert_eq!(b"header-name", entry.name());
    assert_eq!(b"header value", entry.value());
    assert_eq!(55, entry.size());
    assert_eq!(55, HpackEntry::size_of(b"header-name", b"header value"));
}
