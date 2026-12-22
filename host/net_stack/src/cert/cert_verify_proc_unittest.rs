//! net/cert/cert_verify_proc_unittest.cc at 159.0.8154.112: the cases over CertVerifyProc::Verify that need no
//! platform verifier, run on MockCertVerifyProc as Chrome runs them, where base::Time::Now() reads NOW.
//! CertVerifyProcInternalTest's cases run CertVerifyProcBuiltin, whose own suite they overlap; this file has its
//! CRLSet cases, over net/data's CRLSet files, and the ones it adds for Verify's checks are named after Chrome's (NameConstraintsOk and NameConstraintsFailure call
//! HasNameConstraintsViolation with kDomainsTest's key hash, since name_constrained_key.pem is an RSA key the
//! builder cannot sign with) or are this port's own, stated at each.
//!
//! rsa_768_self_signed.pem and rsa_1024_self_signed.pem are `openssl req -x509 -key rsa-<n>-1.key -subj
//! /CN=www.example.com -addext subjectAltName=DNS:www.example.com -days 30 -sha256` over net/data's keys.

use std::rc::Rc;
use std::sync::Arc;

use super::asn1_util::extract_spki_from_der_cert;
use super::cert_status_flags::*;
use super::cert_verify_proc::InstanceParams;
use super::cert_verify_proc::{
    CertVerifyProc, VerifyFlags, has_name_constraints_violation, has_too_long_validity,
};
use super::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use super::cert_verify_result::CertVerifyResult;
use super::crl_set::CrlSet;
use super::ct_policy_enforcer::DefaultCtPolicyEnforcer;
use super::do_nothing_ct_verifier::DoNothingCtVerifier;
use super::ev_root_ca_metadata::EvRootCaMetadata;
use super::internal::platform_trust_store::PlatformTrustStore;
use super::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
use super::internal::trust_store_chrome::TrustStoreChrome;
use super::x509_certificate::{PublicKeyType, X509Certificate};
use super::x509_util::parse_all_valid_certs;
use crate::base::net_errors::*;
use crate::base::time::{Time, TimeDelta};
use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::pki::ocsp::{OcspRevocationStatus, OcspVerifyResponseStatus};
use crate::pki::pem::PemTokenizer;
use crate::pki::signature_algorithm::SignatureAlgorithm;
use crate::test::cert_builder::CertBuilder;

const NOW: Time = Time::from_time_t(1_765_000_000);

/// ERR_FAILED: a failure that is not a certificate error.
const ERR_FAILED: NetError = -2;

fn days(d: i64) -> TimeDelta {
    TimeDelta::from_days(d)
}

/// MockCertVerifyProc: VerifyInternal answers `result` and `error`, with verified_cert the input and, on OK
/// without hashes given, each certificate's SPKI hash.
struct MockCertVerifyProc {
    crl_set: CrlSet,
    result: CertVerifyResult,
    error: NetError,
}

impl MockCertVerifyProc {
    fn new(result: CertVerifyResult) -> Self {
        Self::with_error(result, OK)
    }

    fn with_error(result: CertVerifyResult, error: NetError) -> Self {
        Self {
            crl_set: CrlSet::builtin_crl_set(),
            result,
            error,
        }
    }

    fn verify(
        &self,
        cert: &Arc<X509Certificate>,
        hostname: &str,
        ocsp_response: &[u8],
    ) -> (NetError, CertVerifyResult) {
        let mut verify_result = CertVerifyResult::default();
        let error = CertVerifyProc::verify(
            self,
            cert,
            hostname,
            ocsp_response,
            b"",
            0,
            NOW,
            None,
            &mut verify_result,
        );
        (error, verify_result)
    }
}

/// x509_util::CalculateSha256SpkiHash.
fn spki_hash(cert: &[u8]) -> [u8; 32] {
    sha256(extract_spki_from_der_cert(cert).expect("a test certificate has an SPKI"))
}

impl CertVerifyProc for MockCertVerifyProc {
    fn crl_set(&self) -> &CrlSet {
        &self.crl_set
    }

    fn verify_internal(
        &self,
        cert: &X509Certificate,
        _hostname: &str,
        _ocsp_response: &[u8],
        _sct_list: &[u8],
        _flags: VerifyFlags,
        _now: Time,
        _network_time: Option<Time>,
        verify_result: &mut CertVerifyResult,
    ) -> NetError {
        let verified_cert = verify_result
            .verified_cert
            .clone()
            .expect("Verify sets verified_cert");
        assert!(verified_cert.equals_including_chain(cert));
        *verify_result = CertVerifyResult {
            verified_cert: Some(verified_cert.clone()),
            ..self.result.clone()
        };
        if self.error == OK && verify_result.public_key_hashes.is_empty() {
            verify_result.public_key_hashes = verified_cert
                .cert_buffers()
                .iter()
                .map(|b| spki_hash(b))
                .collect();
        }
        self.error
    }
}

fn read_test_file(name: &str) -> String {
    let path = format!("{}/src/cert/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// CreateCertificateChainFromFile: the PEM file's CERTIFICATE blocks, the first the leaf.
fn chain_from_file(name: &str) -> Arc<X509Certificate> {
    let text = read_test_file(name);
    let mut tokenizer = PemTokenizer::new(&text, &["CERTIFICATE"]);
    let mut certs: Vec<Arc<[u8]>> = Vec::new();
    while tokenizer.get_next() {
        certs.push(tokenizer.data().into());
    }
    let leaf = certs.remove(0);
    X509Certificate::create_from_buffer(leaf, certs).expect(name)
}

// CertVerifyProcInspectSignatureAlgorithmsTest.
const MD2_WITH_RSA_ENCRYPTION: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x02, 0x05, 0x00,
];
const MD4_WITH_RSA_ENCRYPTION: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x03, 0x05, 0x00,
];
const MD5_WITH_RSA_ENCRYPTION: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x04, 0x05, 0x00,
];
const SHA1_WITH_RSA_ENCRYPTION: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05, 0x05, 0x00,
];
const SHA256_WITH_RSA_ENCRYPTION: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b, 0x05, 0x00,
];
const ECDSA_WITH_SHA256: &[u8] = &[
    0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02,
];
const UNKNOWN_DIGEST_ALGORITHM: &[u8] = &[
    0x30, 0x0d, 0x06, 0x09, 0x8a, 0x87, 0x18, 0x46, 0xd7, 0x0d, 0x01, 0x01, 0x0b, 0x05, 0x00,
];

/// (Certificate.signatureAlgorithm, TBSCertificate.signature).
type CertParams = (&'static [u8], &'static [u8]);

const GOOD: CertParams = (SHA256_WITH_RSA_ENCRYPTION, SHA256_WITH_RSA_ENCRYPTION);

/// VerifyChain: a chain, leaf first, whose certificates carry the given algorithms; not otherwise valid.
fn verify_chain(chain_params: &[CertParams]) -> NetError {
    let builders = CertBuilder::create_simple_chain(chain_params.len(), NOW);
    for (builder, (cert_algorithm, tbs_algorithm)) in builders.iter().zip(chain_params) {
        builder.set_outer_signature_algorithm_tlv(cert_algorithm);
        builder.set_tbs_signature_algorithm_tlv(tbs_algorithm);
    }
    let chain = builders[0].get_x509_certificate_full_chain();
    MockCertVerifyProc::new(CertVerifyResult::default())
        .verify(&chain, "www.example.com", b"")
        .0
}

fn verify_leaf(leaf: CertParams) -> NetError {
    verify_chain(&[leaf, GOOD, GOOD])
}

fn verify_intermediate(intermediate: CertParams) -> NetError {
    verify_chain(&[GOOD, intermediate, GOOD])
}

fn verify_root(root: CertParams) -> NetError {
    verify_chain(&[GOOD, GOOD, root])
}

/// The algorithm pairs each of the leaf and intermediate cases refuses.
const UNSUPPORTED: &[CertParams] = &[
    (SHA1_WITH_RSA_ENCRYPTION, SHA1_WITH_RSA_ENCRYPTION),
    (MD5_WITH_RSA_ENCRYPTION, MD5_WITH_RSA_ENCRYPTION),
    (MD4_WITH_RSA_ENCRYPTION, MD4_WITH_RSA_ENCRYPTION),
    (MD2_WITH_RSA_ENCRYPTION, MD2_WITH_RSA_ENCRYPTION),
    (UNKNOWN_DIGEST_ALGORITHM, UNKNOWN_DIGEST_ALGORITHM),
];
const MISMATCH_BETWEEN_SUPPORTED: &[CertParams] = &[
    (ECDSA_WITH_SHA256, SHA256_WITH_RSA_ENCRYPTION),
    (SHA256_WITH_RSA_ENCRYPTION, ECDSA_WITH_SHA256),
];
const MISMATCH_WITH_UNSUPPORTED: &[CertParams] = &[
    (SHA1_WITH_RSA_ENCRYPTION, SHA256_WITH_RSA_ENCRYPTION),
    (SHA256_WITH_RSA_ENCRYPTION, SHA1_WITH_RSA_ENCRYPTION),
    (UNKNOWN_DIGEST_ALGORITHM, SHA256_WITH_RSA_ENCRYPTION),
    (SHA256_WITH_RSA_ENCRYPTION, UNKNOWN_DIGEST_ALGORITHM),
];

#[test]
fn leaf_supported_algorithms() {
    assert_eq!(verify_leaf(GOOD), OK);
    assert_eq!(verify_leaf((ECDSA_WITH_SHA256, ECDSA_WITH_SHA256)), OK);
}

#[test]
fn leaf_unsupported_algorithms_and_mismatches() {
    for &params in [
        UNSUPPORTED,
        MISMATCH_BETWEEN_SUPPORTED,
        MISMATCH_WITH_UNSUPPORTED,
    ]
    .concat()
    .iter()
    {
        assert_eq!(verify_leaf(params), ERR_CERT_INVALID, "{params:x?}");
    }
}

#[test]
fn intermediate_supported_algorithms() {
    assert_eq!(verify_intermediate(GOOD), OK);
    assert_eq!(
        verify_intermediate((ECDSA_WITH_SHA256, ECDSA_WITH_SHA256)),
        OK
    );
}

#[test]
fn intermediate_unsupported_algorithms_and_mismatches() {
    for &params in [
        UNSUPPORTED,
        MISMATCH_BETWEEN_SUPPORTED,
        MISMATCH_WITH_UNSUPPORTED,
    ]
    .concat()
    .iter()
    {
        assert_eq!(verify_intermediate(params), ERR_CERT_INVALID, "{params:x?}");
    }
}

#[test]
fn root_mismatch_and_unknown_algorithm() {
    assert_eq!(
        verify_root((SHA256_WITH_RSA_ENCRYPTION, ECDSA_WITH_SHA256)),
        OK
    );
    assert_eq!(
        verify_root((UNKNOWN_DIGEST_ALGORITHM, UNKNOWN_DIGEST_ALGORITHM)),
        OK
    );
    assert_eq!(
        verify_root((SHA1_WITH_RSA_ENCRYPTION, SHA1_WITH_RSA_ENCRYPTION)),
        OK
    );
}

#[test]
fn test_has_too_long_validity() {
    let time_2029_03_15 = Time::from_milliseconds_since_unix_epoch(1868227200000);
    let time_2027_03_15 = Time::from_milliseconds_since_unix_epoch(1805068800000);
    let time_2026_03_15 = Time::from_milliseconds_since_unix_epoch(1773532800000);
    let second = TimeDelta::from_seconds(1);
    let plus = |a: TimeDelta, b: TimeDelta| {
        TimeDelta::from_microseconds(a.in_microseconds() + b.in_microseconds())
    };
    // (too long, name, not_before, validity).
    let tests: &[(bool, &str, Time, TimeDelta)] = &[
        (
            true,
            "start after expiry",
            NOW,
            TimeDelta::from_microseconds(-days(1).in_microseconds()),
        ),
        (
            true,
            "399 days, before BRs",
            Time::from_milliseconds_since_unix_epoch(1199145600000),
            days(399),
        ),
        (
            true,
            "399 days, before 2020-09-01",
            Time::from_milliseconds_since_unix_epoch(1598832000000),
            days(399),
        ),
        (
            false,
            "398 days, after 2020-09-01",
            Time::from_milliseconds_since_unix_epoch(1599004800000),
            days(398),
        ),
        (
            true,
            "399 days, after 2020-09-01",
            Time::from_milliseconds_since_unix_epoch(1599004800000),
            days(399),
        ),
        (
            true,
            "398 days 1 second, after 2020-09-01",
            Time::from_milliseconds_since_unix_epoch(1599004800000),
            plus(days(398), second),
        ),
        (
            false,
            "398 days, before 2026-03-15",
            time_2026_03_15 - second,
            days(398),
        ),
        (true, "398 days, on 2026-03-15", time_2026_03_15, days(398)),
        (false, "200 days, on 2026-03-15", time_2026_03_15, days(200)),
        (
            true,
            "200 days 1 second, on 2026-03-15",
            time_2026_03_15,
            plus(days(200), second),
        ),
        (
            false,
            "200 days, before 2027-03-15",
            time_2027_03_15 - second,
            days(200),
        ),
        (true, "200 days, on 2027-03-15", time_2027_03_15, days(200)),
        (false, "100 days, on 2027-03-15", time_2027_03_15, days(100)),
        (
            true,
            "100 days 1 second, on 2027-03-15",
            time_2027_03_15,
            plus(days(100), second),
        ),
        (
            false,
            "100 days, before 2029-03-15",
            time_2029_03_15 - second,
            days(100),
        ),
        (true, "100 days, on 2029-03-15", time_2029_03_15, days(100)),
        (false, "47 days, on 2029-03-15", time_2029_03_15, days(47)),
        (
            true,
            "47 days 1 second, on 2029-03-15",
            time_2029_03_15,
            plus(days(47), second),
        ),
    ];
    let (leaf, _root) = CertBuilder::create_simple_chain2(NOW);
    for &(too_long, name, not_before, validity) in tests {
        leaf.set_validity(not_before, not_before + validity);
        assert_eq!(
            has_too_long_validity(&leaf.get_x509_certificate()),
            too_long,
            "{name}"
        );
    }
}

#[test]
fn verify_cert_validity_too_long() {
    let (leaf, _root) = CertBuilder::create_simple_chain2(NOW);
    let not_before = NOW - days(1);
    leaf.set_validity(not_before, not_before + days(399));
    let cert = leaf.get_x509_certificate();

    // A locally trusted certificate is fine.
    let (error, result) =
        MockCertVerifyProc::new(CertVerifyResult::default()).verify(&cert, "www.example.com", b"");
    assert_eq!(error, OK);
    assert_eq!(result.cert_status & CERT_STATUS_ALL_ERRORS, 0);

    // A publicly trusted one that was otherwise fine is ERR_CERT_VALIDITY_TOO_LONG.
    let known = CertVerifyResult {
        is_issued_by_known_root: true,
        ..CertVerifyResult::default()
    };
    let (error, result) =
        MockCertVerifyProc::new(known.clone()).verify(&cert, "www.example.com", b"");
    assert_eq!(error, ERR_CERT_VALIDITY_TOO_LONG);
    assert_eq!(
        result.cert_status & CERT_STATUS_ALL_ERRORS,
        CERT_STATUS_VALIDITY_TOO_LONG
    );

    // One with another error keeps it, with the bit added.
    let (error, result) = MockCertVerifyProc::with_error(
        CertVerifyResult {
            cert_status: CERT_STATUS_AUTHORITY_INVALID,
            ..known
        },
        ERR_CERT_AUTHORITY_INVALID,
    )
    .verify(&cert, "www.example.com", b"");
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    assert_eq!(
        result.cert_status & CERT_STATUS_ALL_ERRORS,
        CERT_STATUS_AUTHORITY_INVALID | CERT_STATUS_VALIDITY_TOO_LONG
    );
}

#[test]
fn intranet_hosts_rejected() {
    let (leaf, _root) = CertBuilder::create_simple_chain2(NOW);
    leaf.set_subject_alt_name("webmail");
    let cert = leaf.get_x509_certificate();
    let known = CertVerifyResult {
        is_issued_by_known_root: true,
        ..CertVerifyResult::default()
    };
    let (error, result) = MockCertVerifyProc::new(known).verify(&cert, "webmail", b"");
    assert_eq!(error, ERR_CERT_NON_UNIQUE_NAME);
    assert_ne!(result.cert_status & CERT_STATUS_NON_UNIQUE_NAME, 0);

    let (error, result) =
        MockCertVerifyProc::new(CertVerifyResult::default()).verify(&cert, "webmail", b"");
    assert_eq!(error, OK);
    assert_eq!(result.cert_status & CERT_STATUS_NON_UNIQUE_NAME, 0);
}

#[test]
fn rejects_public_and_private_sha1() {
    for is_issued_by_known_root in [true, false] {
        let (leaf, _intermediate, _root) = CertBuilder::create_simple_chain3(NOW);
        leaf.set_signature_algorithm(SignatureAlgorithm::EcdsaSha1);
        let cert = leaf.get_x509_certificate_chain();
        let result = CertVerifyResult {
            is_issued_by_known_root,
            ..CertVerifyResult::default()
        };
        let (error, _) = MockCertVerifyProc::new(result).verify(&cert, "127.0.0.1", b"");
        assert_eq!(
            error, ERR_CERT_INVALID,
            "known root {is_issued_by_known_root}"
        );
    }
}

/// CertVerifyProcNameTest::VerifyCertName.
fn verify_cert_name(hostname: &str, valid: bool) {
    let text = read_test_file("subjectAltName_sanity_check.pem");
    let mut tokenizer = PemTokenizer::new(&text, &["CERTIFICATE"]);
    assert!(tokenizer.get_next());
    let cert =
        X509Certificate::create_from_buffer(tokenizer.data().into(), Vec::new()).expect("parses");
    let (error, result) =
        MockCertVerifyProc::new(CertVerifyResult::default()).verify(&cert, hostname, b"");
    if valid {
        assert_eq!(error, OK, "{hostname}");
        assert_eq!(
            result.cert_status & CERT_STATUS_COMMON_NAME_INVALID,
            0,
            "{hostname}"
        );
    } else {
        assert_eq!(error, ERR_CERT_COMMON_NAME_INVALID, "{hostname}");
        assert_ne!(
            result.cert_status & CERT_STATUS_COMMON_NAME_INVALID,
            0,
            "{hostname}"
        );
    }
}

#[test]
fn cert_verify_proc_name_test() {
    for (hostname, valid) in [
        ("127.0.0.1", false),
        ("127.0.0.2", true),
        ("FE80:0:0:0:0:0:0:1", true),
        ("[FE80:0:0:0:0:0:0:1]", false),
        ("FE80::1", true),
        ("::127.0.0.2", false),
        ("test.example", true),
        ("test.example.", true),
        ("www.test.example", false),
        ("test..example", false),
        ("test.example..", false),
        (".test.example.", false),
        (".test.example", false),
    ] {
        verify_cert_name(hostname, valid);
    }
}

#[test]
fn does_not_recalculate_stapled_ocsp_result() {
    let cert = chain_from_file("certificates/ok_cert_by_intermediate.pem");
    assert_eq!(cert.intermediate_buffers().len(), 1);
    let mut result = CertVerifyResult::default();
    result.ocsp_result.response_status = OcspVerifyResponseStatus::Provided;
    result.ocsp_result.revocation_status = OcspRevocationStatus::Good;
    let (error, verify_result) =
        MockCertVerifyProc::new(result).verify(&cert, "127.0.0.1", b"invalid OCSP data");
    assert_eq!(error, OK);
    assert_eq!(
        verify_result.ocsp_result.response_status,
        OcspVerifyResponseStatus::Provided
    );
    assert_eq!(
        verify_result.ocsp_result.revocation_status,
        OcspRevocationStatus::Good
    );
}

#[test]
fn calculate_stapled_ocsp_result_if_not_already_done() {
    let cert = chain_from_file("certificates/ok_cert_by_intermediate.pem");
    assert_eq!(cert.intermediate_buffers().len(), 1);
    let result = CertVerifyResult::default();
    assert_eq!(
        result.ocsp_result.response_status,
        OcspVerifyResponseStatus::NotChecked
    );
    assert_eq!(
        result.ocsp_result.revocation_status,
        OcspRevocationStatus::Unknown
    );
    let (error, verify_result) =
        MockCertVerifyProc::new(result).verify(&cert, "127.0.0.1", b"invalid OCSP data");
    assert_eq!(error, OK);
    assert_eq!(
        verify_result.ocsp_result.response_status,
        OcspVerifyResponseStatus::ParseResponseError
    );
    assert_eq!(
        verify_result.ocsp_result.revocation_status,
        OcspRevocationStatus::Unknown
    );
}

/// kDomainsTest's key hash, SHA-256 of name_constrained_key.pem's SPKI.
const NAME_CONSTRAINED_KEY_HASH: [u8; 32] = [
    0xa2, 0x2a, 0x88, 0x82, 0xba, 0x0c, 0xae, 0x9d, 0xf2, 0xc4, 0x5b, 0x15, 0xa6, 0x1e, 0xfd, 0xfd,
    0x19, 0x6b, 0xb1, 0x09, 0x19, 0xfd, 0xac, 0x77, 0x9b, 0xd6, 0x08, 0x66, 0xda, 0xa8, 0xd2, 0x88,
];

fn names(dns_names: &[&str]) -> Vec<String> {
    dns_names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn name_constraints_ok() {
    let hashes = [[0u8; 32], NAME_CONSTRAINED_KEY_HASH];
    let dns_names = names(&[
        "test.ExAmPlE.CoM",
        "example.notarealtld",
        "*.test2.ExAmPlE.CoM",
        "*.example2.notarealtld",
    ]);
    assert!(!has_name_constraints_violation(
        &hashes,
        b"",
        &dns_names,
        &[]
    ));
}

#[test]
fn name_constraints_failure() {
    let hashes = [NAME_CONSTRAINED_KEY_HASH];
    let dns_names = names(&["test.ExAmPlE.CoM", "test.ExAmPlE.OrG"]);
    assert!(has_name_constraints_violation(
        &hashes,
        b"",
        &dns_names,
        &[]
    ));
    // This port's own: the limit applies only to a chain holding the key, and the common name stands in only
    // when the leaf has neither dNSName nor iPAddress.
    assert!(!has_name_constraints_violation(
        &[[0u8; 32]],
        b"",
        &dns_names,
        &[]
    ));
    assert!(has_name_constraints_violation(
        &hashes,
        b"test.example.org",
        &[],
        &[]
    ));
    assert!(!has_name_constraints_violation(
        &hashes,
        b"test.example.com",
        &[],
        &[]
    ));
    assert!(!has_name_constraints_violation(
        &hashes,
        b"test.example.org",
        &[],
        &[vec![127, 0, 0, 1]]
    ));
    // A name matches ".example.com" only with something before it.
    assert!(has_name_constraints_violation(
        &hashes,
        b"",
        &names(&[".example.com"]),
        &[]
    ));
    assert!(has_name_constraints_violation(
        &hashes,
        b"",
        &names(&["example.com"]),
        &[]
    ));
}

/// This port's own: ExaminePublicKeys over the chain, through Verify, for an RSA key under and at 1024 bits.
#[test]
fn weak_rsa_key() {
    let weak = chain_from_file("rsa_768_self_signed.pem");
    assert_eq!(
        X509Certificate::get_public_key_info(weak.cert_buffer()),
        (768, PublicKeyType::Rsa)
    );
    let (error, result) =
        MockCertVerifyProc::new(CertVerifyResult::default()).verify(&weak, "www.example.com", b"");
    assert_eq!(error, ERR_CERT_WEAK_KEY);
    assert_eq!(
        result.cert_status & CERT_STATUS_ALL_ERRORS,
        CERT_STATUS_WEAK_KEY
    );

    // A weak key does not replace an error that is not a certificate error.
    let (error, result) = MockCertVerifyProc::with_error(CertVerifyResult::default(), ERR_FAILED)
        .verify(&weak, "www.example.com", b"");
    assert_eq!(error, ERR_FAILED);
    assert_ne!(result.cert_status & CERT_STATUS_WEAK_KEY, 0);

    let ok = chain_from_file("rsa_1024_self_signed.pem");
    assert_eq!(
        X509Certificate::get_public_key_info(ok.cert_buffer()),
        (1024, PublicKeyType::Rsa)
    );
    let (error, _) =
        MockCertVerifyProc::new(CertVerifyResult::default()).verify(&ok, "www.example.com", b"");
    assert_eq!(error, OK);

    let (leaf, _root) = CertBuilder::create_simple_chain2(NOW);
    assert_eq!(
        X509Certificate::get_public_key_info(leaf.get_x509_certificate().cert_buffer()),
        (256, PublicKeyType::Ecdsa)
    );
}

/// CertVerifyProcInternalTest as Chrome runs it for CERT_VERIFY_PROC_BUILTIN_CHROME_ROOTS:
/// CertVerifyProcBuiltin over the Chrome-only system trust store, with no CT, verifying at NOW. A ScopedTestRoot
/// is given as one of InstanceParams' additional trust anchors, which the builtin verifier trusts alike.
fn internal_verify(
    crl_set: CrlSet,
    test_roots: &[&Arc<X509Certificate>],
    cert: &Arc<X509Certificate>,
) -> (NetError, CertVerifyResult) {
    let anchors: Vec<Arc<[u8]>> = test_roots.iter().map(|r| r.cert_buffer().clone()).collect();
    let verify_proc = CertVerifyProcBuiltin::new(
        crl_set,
        Box::new(DoNothingCtVerifier),
        Rc::new(DefaultCtPolicyEnforcer),
        create_ssl_system_trust_store_chrome_root(
            TrustStoreChrome::new(),
            PlatformTrustStore::empty(),
        ),
        &InstanceParams {
            additional_trust_anchors: parse_all_valid_certs(&anchors),
            ..InstanceParams::default()
        },
        EvRootCaMetadata::compiled(),
    );
    let mut verify_result = CertVerifyResult::default();
    let error = verify_proc.verify(
        cert,
        "127.0.0.1",
        b"",
        b"",
        0,
        NOW,
        None,
        &mut verify_result,
    );
    (error, verify_result)
}

/// A CRLSet file of net/data/ssl/certificates, parsed.
fn crl_set_from_file(name: &str) -> CrlSet {
    let path = format!(
        "{}/src/cert/testdata/certificates/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    CrlSet::parse(&std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).expect(name)
}

/// CRLSet: revocation by the leaf's SPKI, then by the serial of a certificate directly under the root.
#[test]
fn crl_set() {
    let root = chain_from_file("certificates/root_ca_cert.pem");
    let cert = chain_from_file("certificates/ok_cert.pem");
    let (error, result) = internal_verify(CrlSet::builtin_crl_set(), &[&root], &cert);
    assert_eq!(error, OK);
    assert_eq!(result.cert_status, 0);
    for file in ["crlset_by_leaf_spki.raw", "crlset_by_root_serial.raw"] {
        let (error, _) = internal_verify(crl_set_from_file(file), &[&root], &cert);
        assert_eq!(error, ERR_CERT_REVOKED, "{file}");
    }
}

/// CRLSetLeafSerial: revocation by the serial of a certificate not under the root.
#[test]
fn crl_set_leaf_serial() {
    let root = chain_from_file("certificates/root_ca_cert.pem");
    let leaf = chain_from_file("certificates/ok_cert_by_intermediate.pem");
    assert_eq!(leaf.intermediate_buffers().len(), 1);
    assert_eq!(
        internal_verify(CrlSet::builtin_crl_set(), &[&root], &leaf).0,
        OK
    );
    let (error, _) = internal_verify(
        crl_set_from_file("crlset_by_intermediate_serial.raw"),
        &[&root],
        &leaf,
    );
    assert_eq!(error, ERR_CERT_REVOKED);
}

/// CRLSetRootReturnsChain: revoking the root still returns the whole chain.
#[test]
fn crl_set_root_returns_chain() {
    let root = chain_from_file("certificates/root_ca_cert.pem");
    let leaf = chain_from_file("certificates/ok_cert_by_intermediate.pem");
    assert_eq!(
        internal_verify(CrlSet::builtin_crl_set(), &[&root], &leaf).0,
        OK
    );
    let (error, result) = internal_verify(
        crl_set_from_file("crlset_by_root_spki.raw"),
        &[&root],
        &leaf,
    );
    assert_eq!(error, ERR_CERT_REVOKED);
    assert_eq!(result.public_key_hashes.len(), 3);
    assert_eq!(
        result
            .verified_cert
            .expect("a chain")
            .intermediate_buffers()
            .len(),
        2
    );
}

/// CRLSetRevokedBySubject: the leaf's subject and the root's subject revoke, and a limited subject passes with
/// its own SPKI.
#[test]
fn crl_set_revoked_by_subject() {
    let root = chain_from_file("certificates/root_ca_cert.pem");
    let leaf = chain_from_file("certificates/ok_cert.pem");
    assert_eq!(
        internal_verify(CrlSet::empty_crl_set_for_testing(), &[&root], &leaf).0,
        OK
    );
    for (file, expected) in [
        ("crlset_by_leaf_subject_no_spki.raw", ERR_CERT_REVOKED),
        ("crlset_by_root_subject_no_spki.raw", ERR_CERT_REVOKED),
        ("crlset_by_root_subject.raw", OK),
    ] {
        assert_eq!(
            internal_verify(crl_set_from_file(file), &[&root], &leaf).0,
            expected,
            "{file}"
        );
    }
}

/// BlockedInterceptionByRoot and BlockedInterceptionByIntermediate: a CRLSet blocking a chain member as an
/// interception key blocks the chain; the builtin set does not, nor does the blocking set block another chain
/// from the same root.
#[test]
fn blocked_interception() {
    let root = chain_from_file("certificates/root_ca_cert.pem");
    let cert = chain_from_file("certificates/ok_cert_by_intermediate.pem");
    let (error, result) = internal_verify(CrlSet::builtin_crl_set(), &[&root], &cert);
    assert_eq!((error, result.cert_status), (OK, 0));
    for file in [
        "crlset_blocked_interception_by_root.raw",
        "crlset_blocked_interception_by_intermediate.raw",
    ] {
        let (error, result) = internal_verify(crl_set_from_file(file), &[&root], &cert);
        assert_eq!(error, ERR_CERT_KNOWN_INTERCEPTION_BLOCKED, "{file}");
        assert_ne!(
            result.cert_status & CERT_STATUS_KNOWN_INTERCEPTION_BLOCKED,
            0,
            "{file}"
        );
    }
    let second_cert = chain_from_file("certificates/ok_cert.pem");
    let (error, result) = internal_verify(
        crl_set_from_file("crlset_blocked_interception_by_intermediate.raw"),
        &[&root],
        &second_cert,
    );
    assert_eq!((error, result.cert_status), (OK, 0));
}

/// DetectsInterceptionByRoot: a known interception root that is not blocked is flagged.
#[test]
fn detects_interception_by_root() {
    let root = chain_from_file("certificates/root_ca_cert.pem");
    let cert = chain_from_file("certificates/ok_cert_by_intermediate.pem");
    let (error, result) = internal_verify(CrlSet::builtin_crl_set(), &[&root], &cert);
    assert_eq!((error, result.cert_status), (OK, 0));
    let (error, result) = internal_verify(
        crl_set_from_file("crlset_known_interception_by_root.raw"),
        &[&root],
        &cert,
    );
    assert_eq!(error, OK);
    assert_ne!(
        result.cert_status & CERT_STATUS_KNOWN_INTERCEPTION_DETECTED,
        0
    );
}

/// CRLSetDuringPathBuilding: with roots D and E and three paths to leaf A, each CRLSet leaves the path that
/// avoids what it revokes, or none.
///   1. A(B) -> B(C) -> C(D) -> D(D)
///   2. A(B) -> B(C) -> C(E) -> E(E)
///   3. A(B) -> B(F) -> F(E) -> E(E)
#[test]
fn crl_set_during_path_building() {
    let load = |name: &str| chain_from_file(&format!("certificates/multi-root-{name}.pem"));
    let (a_by_b, b_by_c, c_by_d, d_by_d) = (
        load("A-by-B"),
        load("B-by-C"),
        load("C-by-D"),
        load("D-by-D"),
    );
    let (c_by_e, e_by_e, b_by_f, f_by_e) = (
        load("C-by-E"),
        load("E-by-E"),
        load("B-by-F"),
        load("F-by-E"),
    );
    // Every path's certificates are sent, so no path needs AIA.
    let cert = X509Certificate::create_from_buffer(
        a_by_b.cert_buffer().clone(),
        [&b_by_c, &c_by_d, &c_by_e, &b_by_f, &f_by_e]
            .iter()
            .map(|c| c.cert_buffer().clone())
            .collect(),
    )
    .expect("the chain parses");
    for (file, expect_valid, expected_intermediate) in [
        ("multi-root-crlset-D-and-E.raw", false, None),
        ("multi-root-crlset-E.raw", true, Some(&c_by_d)),
        ("multi-root-crlset-CD-and-FE.raw", true, Some(&c_by_e)),
        ("multi-root-crlset-C.raw", true, Some(&f_by_e)),
        ("multi-root-crlset-unrelated.raw", true, None),
    ] {
        let (error, result) = internal_verify(crl_set_from_file(file), &[&d_by_d, &e_by_e], &cert);
        if !expect_valid {
            assert_ne!(error, OK, "{file}");
            assert_ne!(result.cert_status, 0, "{file}");
            continue;
        }
        assert_eq!((error, result.cert_status), (OK, 0), "{file}");
        let verified = result.verified_cert.expect("a verified chain");
        let Some(expected_intermediate) = expected_intermediate else {
            continue;
        };
        let verified_intermediates = verified.intermediate_buffers();
        assert_eq!(verified_intermediates.len(), 3, "{file}");
        assert_eq!(
            &verified_intermediates[1],
            expected_intermediate.cert_buffer(),
            "{file}"
        );
    }
}
