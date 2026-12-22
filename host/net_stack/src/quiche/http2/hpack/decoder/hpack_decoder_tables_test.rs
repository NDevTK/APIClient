//! quiche/http2/hpack/decoder/hpack_decoder_tables_test.cc at ac027f30, case for case: random inserts under a
//! series of size limits, each checked against a model table. A negative control checks that a model that
//! disagrees with the table fails.

use super::hpack_decoder_tables::HpackDecoderTables;
use crate::quiche::http2::hpack::hpack_entry::HpackEntry;
use crate::quiche::http2::hpack::http2_hpack_constants::FIRST_DYNAMIC_TABLE_INDEX;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::random_util::{
    generate_http2_header_name, generate_web_safe_string,
};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_eq, http2_verify_true,
};

/// A name, value and size, as the model holds an entry.
type FakeHpackEntry = (Vec<u8>, Vec<u8>, usize);

fn size(name: &[u8], value: &[u8]) -> usize {
    name.len() + value.len() + 32
}

struct HpackDecoderTablesTest {
    random: Http2Random,
    tables: HpackDecoderTables,
    fake_dynamic_table: Vec<FakeHpackEntry>,
}

impl HpackDecoderTablesTest {
    fn new() -> Self {
        Self {
            random: Http2Random::new(),
            tables: HpackDecoderTables::default(),
            fake_dynamic_table: Vec::new(),
        }
    }

    fn lookup(&self, index: usize) -> Option<&HpackEntry> {
        self.tables.lookup(index)
    }

    fn dynamic_size_limit(&self) -> usize {
        self.tables.header_table_size_limit()
    }

    fn current_dynamic_size(&self) -> usize {
        self.tables.current_header_table_size()
    }

    fn num_dynamic_entries(&self) -> usize {
        self.tables.num_dynamic_entries()
    }

    fn fake_insert(&mut self, name: &[u8], value: &[u8]) {
        self.fake_dynamic_table
            .insert(0, (name.to_vec(), value.to_vec(), size(name, value)));
    }

    fn fake_size(&self) -> usize {
        self.fake_dynamic_table.iter().map(|e| e.2).sum()
    }

    /// Keeps the model's newest entries that fit in `limit`; returns the bytes removed.
    fn fake_trim(&mut self, limit: usize) -> usize {
        let original_size = self.fake_size();
        let mut total_size = 0;
        for ndx in 0..self.fake_dynamic_table.len() {
            total_size += self.fake_dynamic_table[ndx].2;
            if total_size > limit {
                self.fake_dynamic_table.truncate(ndx);
                return original_size - self.fake_size();
            }
        }
        0
    }

    /// Whether the dynamic table holds the model's entries, in its order, and no more.
    fn verify_dynamic_table_contents(&self) -> AssertionResult {
        http2_verify_eq!(self.current_dynamic_size(), self.fake_size());
        http2_verify_eq!(self.num_dynamic_entries(), self.fake_dynamic_table.len());
        for (ndx, expected) in self.fake_dynamic_table.iter().enumerate() {
            let found = self.lookup(ndx + FIRST_DYNAMIC_TABLE_INDEX);
            http2_verify_true!(found.is_some());
            let found = found.unwrap();
            http2_verify_eq!(&expected.0[..], found.name());
            http2_verify_eq!(&expected.1[..], found.value());
        }
        // No entry past the model's.
        http2_verify_true!(
            self.lookup(self.fake_dynamic_table.len() + FIRST_DYNAMIC_TABLE_INDEX)
                .is_none()
        );
        Ok(())
    }

    fn dynamic_table_size_update(&mut self, size_limit: usize) -> AssertionResult {
        http2_verify_eq!(self.current_dynamic_size(), self.fake_size());
        if size_limit < self.current_dynamic_size() {
            // The oldest entries are evicted.
            self.tables.dynamic_table_size_update(size_limit);
            self.fake_trim(size_limit);
            return self.verify_dynamic_table_contents();
        }
        // The contents stay as they are.
        self.tables.dynamic_table_size_update(size_limit);
        self.verify_dynamic_table_contents()
    }

    /// Inserts an entry, checking that entries past the limit are evicted and older ones move up an index.
    fn insert(&mut self, name: &[u8], value: &[u8]) -> AssertionResult {
        let old_count = self.num_dynamic_entries();
        self.tables.insert(name.to_vec(), value.to_vec());
        self.fake_insert(name, value);
        http2_verify_eq!(old_count + 1, self.fake_dynamic_table.len());
        self.fake_trim(self.dynamic_size_limit());
        http2_verify_eq!(self.current_dynamic_size(), self.fake_size());
        http2_verify_eq!(self.num_dynamic_entries(), self.fake_dynamic_table.len());
        self.verify_dynamic_table_contents()
    }
}

#[test]
fn random_dynamic_table() {
    let mut t = HpackDecoderTablesTest::new();
    assert_eq!(0, t.current_dynamic_size());
    expect_success(t.verify_dynamic_table_contents());

    let limit = t.dynamic_size_limit();
    let table_sizes = [limit, 0, limit / 2, limit, limit / 2, 0, limit];
    for limit in table_sizes {
        expect_success(t.dynamic_table_size_update(limit));
        for _ in 0..100 {
            let name_len = t.random.uniform_in_range(2, 40) as usize;
            let name = generate_http2_header_name(name_len, &mut t.random);
            let value_len = t.random.uniform_in_range(2, 600) as usize;
            let value = generate_web_safe_string(value_len, &mut t.random);
            expect_success(t.insert(&name, &value));
        }
    }
}

/// Negative control: a model entry the table does not hold fails the comparison.
#[test]
fn wrong_model_fails() {
    let mut t = HpackDecoderTablesTest::new();
    expect_success(t.insert(b"name", b"value"));
    t.fake_dynamic_table[0].1 = b"other".to_vec();
    assert!(t.verify_dynamic_table_contents().is_err());
}
