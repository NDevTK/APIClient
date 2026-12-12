//! BoringSSL pki/test_helpers.cc's readers of pki/testdata, and crypto/test/der_trailing_data.cc. The files are
//! checked in under src/pki/testdata, as fetched from BoringSSL at b780f192, and read at run time, so every
//! expectation comes from the file and none is retyped.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::cert_errors::{CertErrors, CertPathErrors};
use super::certificate_policies::ANY_POLICY_OID;
use super::parse_certificate::ParseCertificateOptions;
use super::parse_values::{GeneralizedTime, parse_utc_time};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::parser::Parser;
use super::pem::PemTokenizer;
use super::simple_path_builder_delegate::DigestPolicy;
use super::string_util::{hex_encode, split_string};
use super::trust_store::CertificateTrust;
use super::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
};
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

/// ReadTestFileToString's bytes, for a path relative to pki/, as BoringSSL's tests name them.
pub fn read_test_file(file_path: &str) -> Vec<u8> {
    let path = format!("{}/src/pki/{file_path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// ReadTestFileToString for a text file.
pub fn read_test_file_to_string(file_path: &str) -> String {
    String::from_utf8(read_test_file(file_path)).unwrap_or_else(|e| panic!("{file_path}: {e}"))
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

/// ReadCertChainFromFile: every CERTIFICATE block of the file, in order; one that does not parse fails the
/// test.
pub fn read_cert_chain_from_file(file_path: &str) -> ParsedCertificateList {
    let file_data = read_test_file_to_string(file_path);
    let mut chain = ParsedCertificateList::new();
    let mut tokenizer = PemTokenizer::new(&file_data, &["CERTIFICATE"]);
    while tokenizer.get_next() {
        let mut errors = CertErrors::new();
        assert!(
            ParsedCertificate::create_and_add_to_vector(
                Arc::from(tokenizer.data()),
                &ParseCertificateOptions::default(),
                &mut chain,
                &mut errors,
            ),
            "{file_path}: {}",
            errors.to_debug_string()
        );
    }
    chain
}

/// ReadCertFromFile: the file's one certificate.
pub fn read_cert_from_file(file_path: &str) -> Option<Arc<ParsedCertificate>> {
    let mut chain = read_cert_chain_from_file(file_path);
    (chain.len() == 1).then(|| chain.remove(0))
}

/// VerifyCertChainTest: one .test file of verify_certificate_chain_unittest.
pub struct VerifyCertChainTest {
    /// The target first.
    pub chain: ParsedCertificateList,
    pub last_cert_trust: CertificateTrust,
    pub time: GeneralizedTime,
    pub key_purpose: KeyPurpose,
    pub initial_explicit_policy: InitialExplicitPolicy,
    pub user_initial_policy_set: BTreeSet<&'static [u8]>,
    pub initial_policy_mapping_inhibit: InitialPolicyMappingInhibit,
    pub initial_any_policy_inhibit: InitialAnyPolicyInhibit,
    /// CertPathErrors::to_debug_string's expected text.
    pub expected_errors: String,
    /// The expected user_constrained_policy_set, as dotted OIDs.
    pub expected_user_constrained_policy_set: BTreeSet<String>,
    pub digest_policy: DigestPolicy,
}

impl VerifyCertChainTest {
    /// HasHighSeverityErrors: the expected errors hold an "ERROR: " line, CertError::ToDebugString's prefix for
    /// a high-severity error, which the check below confirms.
    pub fn has_high_severity_errors(&self) -> bool {
        use super::cert_error_id::CertErrorId;
        use super::cert_errors::{CertError, Severity};
        static UNUSED: CertErrorId = CertErrorId::new("unused");
        let error = |severity| CertError {
            severity,
            id: &UNUSED,
            params: None,
        };
        assert_eq!("ERROR: unused\n", error(Severity::High).to_debug_string());
        assert_eq!(
            "WARNING: unused\n",
            error(Severity::Warning).to_debug_string()
        );
        self.expected_errors.contains("ERROR: ")
    }
}

/// GetValue: the rest of `line` after `prefix`, which a file states once.
fn get_value<'l>(prefix: &str, line: &'l str, has_value: &mut bool) -> Option<&'l str> {
    let value = line.strip_prefix(prefix)?;
    assert!(!*has_value, "Duplicated {prefix}");
    *has_value = true;
    Some(value)
}

/// ReadVerifyCertChainTestFromFile, for the format pki/testdata/verify_certificate_chain_unittest/README
/// describes: `chain`, `last_cert_trust`, `utc_time` and `key_purpose` are required, and the errors run from
/// the `expected_errors:` line to the end of the file. A malformed file fails the test.
pub fn read_verify_cert_chain_test_from_file(file_path: &str) -> VerifyCertChainTest {
    let file_data = read_test_file_to_string(file_path);
    let mut time = None;
    let mut test = VerifyCertChainTest {
        chain: ParsedCertificateList::new(),
        last_cert_trust: CertificateTrust::default(),
        time: GeneralizedTime {
            year: 0,
            month: 0,
            day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        },
        key_purpose: KeyPurpose::AnyEku,
        initial_explicit_policy: InitialExplicitPolicy::False,
        user_initial_policy_set: BTreeSet::from([ANY_POLICY_OID]),
        initial_policy_mapping_inhibit: InitialPolicyMappingInhibit::False,
        initial_any_policy_inhibit: InitialAnyPolicyInhibit::False,
        expected_errors: String::new(),
        expected_user_constrained_policy_set: BTreeSet::new(),
        digest_policy: DigestPolicy::WeakAllowSha1,
    };
    let (mut has_chain, mut has_trust, mut has_time, mut has_errors) = (false, false, false, false);
    let (mut has_key_purpose, mut has_digest_policy, mut has_user_constrained_policy_set) =
        (false, false, false);
    const WHITESPACE: &[char] = &[' ', '\n', '\t', '\r', '\x0c', '\x0b'];
    for raw in file_data.split('\n') {
        let Some(start) = raw.find(|c| !WHITESPACE.contains(&c)) else {
            continue;
        };
        let end = raw
            .rfind(|c| !WHITESPACE.contains(&c))
            .expect("a non-space character exists");
        // line.substr(start, end + 1), whose count can reach past the end.
        let line = &raw[start..raw.len().min(start + end + 1)];
        if let Some(value) = get_value("chain: ", line, &mut has_chain) {
            let slash = file_path.rfind('/').expect("Bad path - expecting slashes");
            test.chain = read_cert_chain_from_file(&format!("{}/{value}", &file_path[..slash]));
        } else if let Some(value) = get_value("utc_time: ", line, &mut has_time) {
            let value = if value == "DEFAULT" {
                "211005120000Z"
            } else {
                value
            };
            time = Some(parse_utc_time(value.as_bytes()).expect("Failed parsing UTC time"));
        } else if let Some(value) = get_value("key_purpose: ", line, &mut has_key_purpose) {
            test.key_purpose = match value {
                "ANY_EKU" => KeyPurpose::AnyEku,
                "SERVER_AUTH" => KeyPurpose::ServerAuth,
                "CLIENT_AUTH" => KeyPurpose::ClientAuth,
                "SERVER_AUTH_STRICT" => KeyPurpose::ServerAuthStrict,
                "CLIENT_AUTH_STRICT" => KeyPurpose::ClientAuthStrict,
                "SERVER_AUTH_STRICT_LEAF" => KeyPurpose::ServerAuthStrictLeaf,
                "CLIENT_AUTH_STRICT_LEAF" => KeyPurpose::ClientAuthStrictLeaf,
                "MLS_CLIENT_AUTH" => KeyPurpose::RcsMlsClientAuth,
                "C2PA_TIMESTAMPING" => KeyPurpose::C2paTimestamping,
                "C2PA_MANIFEST" => KeyPurpose::C2paManifest,
                _ => panic!("Unrecognized key_purpose: {value}"),
            };
        } else if let Some(value) = get_value("last_cert_trust: ", line, &mut has_trust) {
            let anchor = CertificateTrust::for_trust_anchor();
            test.last_cert_trust = match value {
                "TRUSTED_ANCHOR" => anchor,
                "TRUSTED_ANCHOR_WITH_EXPIRATION" => anchor.with_enforce_anchor_expiry(true),
                "TRUSTED_ANCHOR_WITH_CONSTRAINTS" => anchor.with_enforce_anchor_constraints(true),
                "TRUSTED_ANCHOR_WITH_REQUIRE_BASIC_CONSTRAINTS" => {
                    anchor.with_require_anchor_basic_constraints(true)
                }
                "TRUSTED_ANCHOR_WITH_CONSTRAINTS_REQUIRE_BASIC_CONSTRAINTS" => anchor
                    .with_enforce_anchor_constraints(true)
                    .with_require_anchor_basic_constraints(true),
                "TRUSTED_ANCHOR_WITH_EXPIRATION_AND_CONSTRAINTS" => anchor
                    .with_enforce_anchor_expiry(true)
                    .with_enforce_anchor_constraints(true),
                "TRUSTED_ANCHOR_OR_LEAF" => CertificateTrust::for_trust_anchor_or_leaf(),
                "TRUSTED_LEAF" => CertificateTrust::for_trusted_leaf(),
                "TRUSTED_LEAF_REQUIRE_SELF_SIGNED" => {
                    CertificateTrust::for_trusted_leaf().with_require_leaf_self_signed(true)
                }
                "DISTRUSTED" => CertificateTrust::for_distrusted(),
                "UNSPECIFIED" => CertificateTrust::for_unspecified(),
                _ => panic!("Unrecognized last_cert_trust: {value}"),
            };
        } else if let Some(value) = get_value("digest_policy: ", line, &mut has_digest_policy) {
            test.digest_policy = match value {
                "STRONG" => DigestPolicy::Strong,
                "ALLOW_SHA_1" => DigestPolicy::WeakAllowSha1,
                _ => panic!("Unrecognized digest_policy: {value}"),
            };
        } else if let Some(value) = get_value(
            "expected_user_constrained_policy_set: ",
            line,
            &mut has_user_constrained_policy_set,
        ) {
            // The test file's SplitString: comma-separated, each piece stripped of spaces.
            test.expected_user_constrained_policy_set = split_string(value, ',')
                .into_iter()
                .map(|s| s.trim_matches(' ').to_string())
                .collect();
        } else if line.starts_with('#') {
            continue;
        } else if line == "expected_errors:" {
            has_errors = true;
            let prefix = "\nexpected_errors:\n";
            let errors_start = file_data.find(prefix).expect("expected_errors not found");
            test.expected_errors = file_data[errors_start + prefix.len()..].to_string();
            break;
        } else {
            panic!("Unknown line: {line}");
        }
    }
    assert!(has_chain, "{file_path}: Missing chain: ");
    assert!(has_trust, "{file_path}: Missing last_cert_trust: ");
    assert!(has_time, "{file_path}: Missing time: ");
    test.time = time.expect("has_time");
    assert!(has_key_purpose, "{file_path}: Missing key_purpose: ");
    assert!(has_errors, "{file_path}: Missing errors:");
    test
}

/// VerifyCertPathErrors: the errors' debug string over `chain` equals the expected text.
pub fn verify_cert_path_errors(
    expected_errors: &str,
    actual_errors: &CertPathErrors,
    chain: &ParsedCertificateList,
    errors_file_path: &str,
) {
    let actual = actual_errors.to_debug_string(chain);
    assert_eq!(
        expected_errors, actual,
        "Cert path errors don't match expectations ({errors_file_path})"
    );
}

/// VerifyUserConstrainedPolicySet: the actual set, as dotted OIDs (or "invalid:" and hex), equals the
/// expected.
pub fn verify_user_constrained_policy_set(
    expected: &BTreeSet<String>,
    actual: &BTreeSet<&[u8]>,
    errors_file_path: &str,
) {
    let actual: BTreeSet<String> = actual
        .iter()
        .map(|oid| {
            Cbs::new(oid)
                .asn1_oid_to_text()
                .unwrap_or_else(|| format!("invalid:{}", hex_encode(oid)))
        })
        .collect();
    assert_eq!(
        *expected, actual,
        "user_constrained_policy_set doesn't match expectations ({errors_file_path})"
    );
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
