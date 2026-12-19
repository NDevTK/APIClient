//! BoringSSL crypto/test/file_test.cc: the "Key = Value" test files BoringSSL's tests read, which the tests
//! that port them check in beside their module.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// One case of a BoringSSL crypto/test/file_test.cc file: its "Key = Value" lines (a bare "Key" is an
/// attribute with an empty value). The files read here have no instruction blocks and no repeated keys.
pub struct FileTest {
    start_line: usize,
    attributes: BTreeMap<String, String>,
    unused_attributes: RefCell<BTreeSet<String>>,
}

impl FileTest {
    /// FileTestGTest: runs `run_test` on each case of `file`, the contents of the file BoringSSL names
    /// `file_path`, and fails a case that leaves an attribute unread, as FileTest::ReadNext does. Returns the
    /// number of cases.
    pub fn run(file_path: &str, file: &str, mut run_test: impl FnMut(&FileTest)) -> usize {
        let cases = Self::parse(file);
        for t in &cases {
            run_test(t);
            let unused = t.unused_attributes.borrow();
            assert!(
                unused.is_empty(),
                "{file_path} line {}: unused attributes {unused:?}",
                t.start_line
            );
        }
        cases.len()
    }

    /// ReadNext over the whole file: blank lines delimit cases, '#' starts a comment, and a key ends at the
    /// first '=' or ':', with surrounding space stripped from key and value.
    fn parse(file: &str) -> Vec<FileTest> {
        let mut cases = Vec::new();
        let mut current: Option<FileTest> = None;
        for (line_number, line) in file.lines().enumerate() {
            if line.is_empty() {
                cases.extend(current.take());
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            assert!(
                !line.starts_with('['),
                "line {}: instruction blocks are not read by this FileTest",
                line_number + 1
            );
            let (key, value) = match line.find([':', '=']) {
                Some(delimiter) => (line[..delimiter].trim(), line[delimiter + 1..].trim()),
                None => (line.trim(), ""),
            };
            let t = current.get_or_insert_with(|| FileTest {
                start_line: line_number + 1,
                attributes: BTreeMap::new(),
                unused_attributes: Default::default(),
            });
            let previous = t.attributes.insert(key.to_string(), value.to_string());
            assert!(
                previous.is_none(),
                "line {}: repeated key {key}",
                line_number + 1
            );
            t.unused_attributes.borrow_mut().insert(key.to_string());
        }
        cases.extend(current);
        cases
    }

    /// GetAttribute: the value of `key`, which the case must have.
    pub fn get(&self, key: &str) -> &str {
        self.unused_attributes.borrow_mut().remove(key);
        self.attributes
            .get(key)
            .unwrap_or_else(|| panic!("line {}: missing attribute {key}", self.start_line))
    }

    /// GetUint64: the decimal value of `key`.
    pub fn get_u64(&self, key: &str) -> u64 {
        let value = self.get(key);
        value
            .parse()
            .unwrap_or_else(|_| panic!("line {}: {key} = {value} is not a u64", self.start_line))
    }

    /// GetBytes (ConvertToBytes): a value in double quotes is its bytes, any other is hex.
    pub fn get_bytes(&self, key: &str) -> Vec<u8> {
        let value = self.get(key);
        if let Some(quoted) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
            return quoted.as_bytes().to_vec();
        }
        assert!(
            value.len().is_multiple_of(2),
            "line {}: {key} = {value} is not hex",
            self.start_line
        );
        (0..value.len())
            .step_by(2)
            .map(|i| {
                u8::from_str_radix(&value[i..i + 2], 16).unwrap_or_else(|_| {
                    panic!("line {}: {key} = {value} is not hex", self.start_line)
                })
            })
            .collect()
    }

    pub fn has_attribute(&self, key: &str) -> bool {
        self.unused_attributes.borrow_mut().remove(key);
        self.attributes.contains_key(key)
    }
}
