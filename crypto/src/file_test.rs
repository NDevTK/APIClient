//! BoringSSL crypto/test/file_test.cc: the "Key = Value" test files BoringSSL's tests read, which the tests
//! that port them check in beside their module or, for the large ones, read from gate G3's fetched copies
//! (vectors.rs).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// One case of a BoringSSL crypto/test/file_test.cc file: its "Key = Value" lines (a bare "Key" is an
/// attribute with an empty value; a repeated key's later values are "Key/2", "Key/3" and so on), and the
/// instructions of the "[Key = Value, ...]" block in force when it starts.
pub struct FileTest {
    start_line: usize,
    attributes: BTreeMap<String, String>,
    instructions: BTreeMap<String, String>,
    unused_attributes: RefCell<BTreeSet<String>>,
    unused_instructions: RefCell<BTreeSet<String>>,
}

impl FileTest {
    /// FileTestGTest: runs `run_test` on each case of `file`, the contents of the file BoringSSL names
    /// `file_path`, and fails a case that leaves an attribute or instruction unread, as FileTest::ReadNext does.
    /// Returns the number of cases.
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
            let unused = t.unused_instructions.borrow();
            assert!(
                unused.is_empty(),
                "{file_path} line {}: unused instructions {unused:?}",
                t.start_line
            );
        }
        cases.len()
    }

    /// ReadNext over the whole file: blank lines delimit cases, '#' starts a comment, and a key ends at the
    /// first '=' or ':', with surrounding space stripped from key and value. A "[...]" line opens or continues
    /// an instruction block, whose comma-separated pairs replace the instructions in force once a case or a
    /// blank line has ended the previous block; an instruction inside a case is an error.
    fn parse(file: &str) -> Vec<FileTest> {
        let key_value = |kv: &str| match kv.find([':', '=']) {
            Some(delimiter) => (
                kv[..delimiter].trim().to_string(),
                kv[delimiter + 1..].trim().to_string(),
            ),
            None => (kv.trim().to_string(), String::new()),
        };
        let mut cases = Vec::new();
        let mut current: Option<FileTest> = None;
        let mut instructions = BTreeMap::new();
        let mut in_instruction_block = false;
        let mut attribute_count = BTreeMap::<String, usize>::new();
        for (line_number, line) in file.lines().enumerate() {
            if line.is_empty() {
                if let Some(t) = current.take() {
                    cases.push(t);
                    attribute_count.clear();
                }
                in_instruction_block = false;
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                assert!(
                    current.is_none(),
                    "line {}: an instruction inside a test case",
                    line_number + 1
                );
                let block = line.trim()[1..].strip_suffix(']').unwrap_or_else(|| {
                    panic!("line {}: invalid instruction '{line}'", line_number + 1)
                });
                if !in_instruction_block {
                    instructions.clear();
                    in_instruction_block = true;
                }
                instructions.extend(block.split(',').map(key_value));
                continue;
            }
            in_instruction_block = false;
            let (key, value) = key_value(line);
            let count = attribute_count.entry(key.clone()).or_default();
            *count += 1;
            let mapped_key = match *count {
                1 => key,
                n => format!("{key}/{n}"),
            };
            let t = current.get_or_insert_with(|| FileTest {
                start_line: line_number + 1,
                attributes: BTreeMap::new(),
                instructions: instructions.clone(),
                unused_attributes: Default::default(),
                unused_instructions: RefCell::new(instructions.keys().cloned().collect()),
            });
            t.unused_attributes.borrow_mut().insert(mapped_key.clone());
            t.attributes.insert(mapped_key, value);
        }
        cases.extend(current);
        cases
    }

    /// The line the case starts on.
    pub fn start_line(&self) -> usize {
        self.start_line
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
        self.convert_to_bytes(key, self.get(key))
    }

    /// GetInstruction: the instruction `key`, which must be in force.
    pub fn get_instruction(&self, key: &str) -> &str {
        self.unused_instructions.borrow_mut().remove(key);
        self.instructions
            .get(key)
            .unwrap_or_else(|| panic!("line {}: missing instruction {key}", self.start_line))
    }

    /// GetInstructionBytes: the instruction `key`, converted as GetBytes converts.
    pub fn get_instruction_bytes(&self, key: &str) -> Vec<u8> {
        self.convert_to_bytes(key, self.get_instruction(key))
    }

    /// ConvertToBytes: a value in double quotes is its bytes, any other is hex.
    fn convert_to_bytes(&self, key: &str, value: &str) -> Vec<u8> {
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

    /// IgnoreAllUnusedInstructions, and of the attributes too.
    pub fn ignore_all_unused(&self) {
        self.unused_attributes.borrow_mut().clear();
        self.unused_instructions.borrow_mut().clear();
    }

    pub fn has_instruction(&self, key: &str) -> bool {
        self.unused_instructions.borrow_mut().remove(key);
        self.instructions.contains_key(key)
    }

    pub fn has_attribute(&self, key: &str) -> bool {
        self.unused_attributes.borrow_mut().remove(key);
        self.attributes.contains_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A repeated key is numbered, a case reads the instruction block in force when it starts, and a block
    /// after a case replaces the previous one rather than adding to it.
    #[test]
    fn instructions_and_repeated_keys() {
        let file = "# a comment\n[a = 01, b = 02]\n[c]\n\nk = 00\nk = 0a\n\n[a = 03]\nk = \"x\"\n";
        let mut seen = Vec::new();
        let cases = FileTest::run("inline", file, |t| {
            let instructions: Vec<_> = ["a", "b", "c"]
                .into_iter()
                .filter(|key| t.instructions.contains_key(*key))
                .map(|key| t.get_instruction_bytes(key))
                .collect();
            let repeated = t.has_attribute("k/2").then(|| t.get_bytes("k/2"));
            seen.push((t.start_line(), t.get_bytes("k"), repeated, instructions));
        });
        assert_eq!(cases, 2);
        assert_eq!(
            seen,
            [
                (
                    5,
                    vec![0x00],
                    Some(vec![0x0a]),
                    vec![vec![1], vec![2], vec![]]
                ),
                (9, b"x".to_vec(), None, vec![vec![3]]),
            ]
        );
    }
}
