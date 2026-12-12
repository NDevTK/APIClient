//! BoringSSL pki/test_helpers.cc's readers of pki/testdata, and crypto/test/der_trailing_data.cc. The files are
//! checked in under src/pki/testdata, as fetched from BoringSSL at b780f192, and read at run time, so every
//! expectation comes from the file and none is retyped.

use std::collections::BTreeMap;

use super::cert_errors::CertErrors;
use super::parser::Parser;
use super::pem::PemTokenizer;
use crate::ssl::bytestring::{CBS_ASN1_CONSTRUCTED, CBS_ASN1_SEQUENCE, Cbb, Cbs};

/// PemBlockMapping: a block's name and whether the file may omit it.
pub struct PemBlockMapping {
    pub block_name: &'static str,
    pub optional: bool,
}

pub const fn required(block_name: &'static str) -> PemBlockMapping {
    PemBlockMapping {
        block_name,
        optional: false,
    }
}

pub const fn optional(block_name: &'static str) -> PemBlockMapping {
    PemBlockMapping {
        block_name,
        optional: true,
    }
}

/// ReadTestFileToString for a path relative to pki/, as BoringSSL's tests name them.
pub fn read_test_file_to_string(file_path: &str) -> String {
    let path = format!("{}/src/pki/{file_path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// ReadTestDataFromPemFile: each mapped block's decoded contents by name. A block defined twice, or a required
/// one missing, fails the test.
pub fn read_test_data_from_pem_file(
    file_path: &str,
    mappings: &[PemBlockMapping],
) -> BTreeMap<&'static str, Vec<u8>> {
    let file_data = read_test_file_to_string(file_path);
    let names: Vec<&str> = mappings.iter().map(|m| m.block_name).collect();
    let mut found = BTreeMap::new();
    let mut tokenizer = PemTokenizer::new(&file_data, &names);
    while tokenizer.get_next() {
        let mapping = mappings
            .iter()
            .find(|m| m.block_name == tokenizer.block_type())
            .expect("the tokenizer yields only mapped block types");
        let previous = found.insert(mapping.block_name, tokenizer.data().to_vec());
        assert!(
            previous.is_none(),
            "{file_path}: PEM block defined multiple times: {}",
            mapping.block_name
        );
    }
    for mapping in mappings {
        assert!(
            mapping.optional || found.contains_key(mapping.block_name),
            "{file_path}: PEM block missing: {}",
            mapping.block_name
        );
    }
    found
}

/// One case of a BoringSSL crypto/test/file_test.cc file: its "Key = Value" lines (a bare "Key" is an
/// attribute with an empty value). The files read here have no instruction blocks and no repeated keys.
pub struct FileTest {
    start_line: usize,
    attributes: BTreeMap<String, String>,
    unused_attributes: std::cell::RefCell<std::collections::BTreeSet<String>>,
}

impl FileTest {
    /// FileTestGTest: runs `run_test` on each case of the file at `file_path` (relative to pki/), and fails a
    /// case that leaves an attribute unread, as FileTest::ReadNext does. Returns the number of cases.
    pub fn run(file_path: &str, mut run_test: impl FnMut(&FileTest)) -> usize {
        let file = read_test_file_to_string(file_path);
        let cases = Self::parse(&file);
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

    pub fn has_attribute(&self, key: &str) -> bool {
        self.unused_attributes.borrow_mut().remove(key);
        self.attributes.contains_key(key)
    }
}

/// SequenceValueFromString: the contents of `s`, which is one SEQUENCE.
pub fn sequence_value_from_string(s: &[u8]) -> &[u8] {
    let mut parser = Parser::new(s);
    let value = parser.read_tag(CBS_ASN1_SEQUENCE).expect("a SEQUENCE");
    assert!(!parser.has_more(), "one SEQUENCE");
    value
}

/// VerifyCertErrors: the errors' debug string equals the ERRORS block byte for byte.
pub fn verify_cert_errors(
    expected_errors: &[u8],
    actual_errors: &CertErrors,
    errors_file_path: &str,
) {
    let actual = actual_errors.to_debug_string();
    assert_eq!(
        std::str::from_utf8(expected_errors).expect("an ERRORS block is text"),
        actual,
        "cert errors don't match expectations ({errors_file_path})"
    );
}

/// RewriteWithTrailingData: copies one element from `cbs`, appending a BER end-of-contents to the constructed
/// element `rewrite_counter` counts down to in pre-order, and clearing the counter once it is written.
fn rewrite_with_trailing_data(
    out: &mut Cbb,
    cbs: &mut Cbs<'_>,
    rewrite_counter: &mut Option<usize>,
) -> bool {
    let Some((mut element, tag, header_len)) = cbs.get_any_asn1_element() else {
        return false;
    };
    element
        .get_bytes(header_len)
        .expect("the header is in the element");
    let contents = element.data();
    let Some(counter) = *rewrite_counter else {
        return out.add_asn1(tag, |c| c.add_bytes(contents)).is_ok();
    };
    if tag & CBS_ASN1_CONSTRUCTED == 0 {
        return out.add_asn1(tag, |c| c.add_bytes(contents)).is_ok();
    }
    let mut ok = true;
    out.add_asn1(tag, |child| {
        if counter == 0 {
            *rewrite_counter = None;
            child.add_bytes(contents);
            child.add_bytes(&[0, 0]);
        } else {
            *rewrite_counter = Some(counter - 1);
            let mut inner = Cbs::new(contents);
            while ok && !inner.is_empty() {
                ok = rewrite_with_trailing_data(child, &mut inner, rewrite_counter);
            }
        }
    })
    .is_ok()
        && ok
}

/// TestDERTrailingData: calls `func` once per constructed element of `input`, in pre-order, with a copy of
/// `input` whose element `n` ends in a BER end-of-contents, which no DER parser may accept.
pub fn test_der_trailing_data(input: &[u8], mut func: impl FnMut(&[u8], usize)) {
    for elem_to_rewrite in 0.. {
        let mut rewrite_counter = Some(elem_to_rewrite);
        let mut cbs = Cbs::new(input);
        let mut out = Cbb::new();
        assert!(
            rewrite_with_trailing_data(&mut out, &mut cbs, &mut rewrite_counter) && cbs.is_empty(),
            "TestDERTrailingData's input is one DER element"
        );
        if rewrite_counter.is_some() {
            return;
        }
        func(&out.into_bytes(), elem_to_rewrite);
    }
}
