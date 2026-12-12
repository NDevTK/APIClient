//! BoringSSL pki/test_helpers.cc's readers of pki/testdata, and crypto/test/der_trailing_data.cc. The files are
//! checked in under src/pki/testdata, as fetched from BoringSSL at b780f192, and read at run time, so every
//! expectation comes from the file and none is retyped.

use std::collections::BTreeMap;

use super::cert_errors::CertErrors;
use super::parser::Parser;
use super::pem::PemTokenizer;
use crate::ssl::bytestring::{CBS_ASN1_CONSTRUCTED, CBS_ASN1_SEQUENCE, Cbs};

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

/// The identifier octets of `tag` (X.690 §8.1.2), its class and constructed bits in CBS_ASN1_TAG's top byte.
fn add_identifier(out: &mut Vec<u8>, tag: u32) {
    let leading = u8::try_from(tag >> 24).expect("CBS_ASN1_TAG's top byte");
    let number = tag & ((1 << 29) - 1);
    if number < 31 {
        out.push(leading | u8::try_from(number).expect("below 31"));
        return;
    }
    out.push(leading | 0x1f);
    let mut digits = vec![u8::try_from(number & 0x7f).expect("seven bits")];
    let mut rest = number >> 7;
    while rest != 0 {
        digits.push(0x80 | u8::try_from(rest & 0x7f).expect("seven bits"));
        rest >>= 7;
    }
    out.extend(digits.iter().rev());
}

/// A definite length in DER's minimal form (X.690 §8.1.3, §10.1).
fn add_length(out: &mut Vec<u8>, len: usize) {
    if len < 0x80 {
        out.push(u8::try_from(len).expect("below 0x80"));
        return;
    }
    let bytes = len.to_be_bytes();
    let first = bytes
        .iter()
        .position(|&b| b != 0)
        .expect("a non-zero length");
    out.push(0x80 | u8::try_from(bytes.len() - first).expect("at most eight octets"));
    out.extend(&bytes[first..]);
}

fn add_element(out: &mut Vec<u8>, tag: u32, contents: &[u8]) {
    add_identifier(out, tag);
    add_length(out, contents.len());
    out.extend(contents);
}

/// RewriteWithTrailingData: copies one element from `cbs`, appending a BER end-of-contents to the constructed
/// element `rewrite_counter` counts down to in pre-order, and clearing the counter once it is written.
fn rewrite_with_trailing_data(
    out: &mut Vec<u8>,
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
        add_element(out, tag, contents);
        return true;
    };
    if tag & CBS_ASN1_CONSTRUCTED == 0 {
        add_element(out, tag, contents);
        return true;
    }
    let mut child = Vec::new();
    if counter == 0 {
        *rewrite_counter = None;
        child.extend(contents);
        child.extend([0, 0]);
    } else {
        *rewrite_counter = Some(counter - 1);
        let mut inner = Cbs::new(contents);
        while !inner.is_empty() {
            if !rewrite_with_trailing_data(&mut child, &mut inner, rewrite_counter) {
                return false;
            }
        }
    }
    add_element(out, tag, &child);
    true
}

/// TestDERTrailingData: calls `func` once per constructed element of `input`, in pre-order, with a copy of
/// `input` whose element `n` ends in a BER end-of-contents, which no DER parser may accept.
pub fn test_der_trailing_data(input: &[u8], mut func: impl FnMut(&[u8], usize)) {
    for elem_to_rewrite in 0.. {
        let mut rewrite_counter = Some(elem_to_rewrite);
        let mut cbs = Cbs::new(input);
        let mut out = Vec::new();
        assert!(
            rewrite_with_trailing_data(&mut out, &mut cbs, &mut rewrite_counter) && cbs.is_empty(),
            "TestDERTrailingData's input is one DER element"
        );
        if rewrite_counter.is_some() {
            return;
        }
        func(&out, elem_to_rewrite);
    }
}
