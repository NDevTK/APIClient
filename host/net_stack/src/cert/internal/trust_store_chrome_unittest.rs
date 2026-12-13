//! net/cert/internal/trust_store_chrome_unittest.cc at 155.0.8059.84, case for case over the compiled-table half.
//!
//! The cases over a RootStore proto (EnforceAnchorExpiryAndConstraintsFromProto, CrsRootIdsFromProto, the three
//! LoadProto cases), over the SignerSet or MTC metadata (MTCConstraints, LoadCompiledInMtcTrustAnchorCaIds,
//! LoadMtcTrustAnchors, the three SignerSet cases, ParseMtcMetadataProto) and the
//! TrustStoreChromeMtcCosignerPolicyTest fixture belong to trust_store_chrome.rs's residual.

use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::trust_store_chrome::*;
use crate::base::time::{Time, TimeDelta};
use crate::base::version::Version;
use crate::cert::chrome_root_store_test_data_inc::{CHROME_ROOT_CERT_LIST, EUTL_ROOT_CERT_LIST};
use crate::cert::x509_util::default_parse_certificate_options;
use crate::pki::cert_errors::CertErrors;
use crate::pki::parse_certificate::{KEY_USAGE_BIT_CRL_SIGN, KEY_USAGE_BIT_KEY_CERT_SIGN};
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::path_builder::CertPathBuilderResultPath;
use crate::pki::pem::PemTokenizer;
use crate::pki::trust_store::{CertificateTrust, CertificateTrustType, TrustAnchor, TrustStore};
use crate::test::cert_builder::CertBuilder;

const NOW: Time = Time::from_time_t(1_765_000_000);

/// ToParsedCertificate: `der` parsed with DefaultParseCertificateOptions, which must succeed.
fn to_parsed_certificate(der: &[u8]) -> Arc<ParsedCertificate> {
    let mut errors = CertErrors::new();
    ParsedCertificate::create(
        Arc::from(der),
        &default_parse_certificate_options(),
        &mut errors,
    )
    .unwrap_or_else(|| panic!("{}", errors.to_debug_string()))
}

/// CreateCertificateListFromFile(FORMAT_PEM_CERT_SEQUENCE) under net/data/ssl, parsed.
fn certificate_list_from_file(path: &str) -> ParsedCertificateList {
    let path = format!("{}/src/cert/testdata/{path}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut tokenizer = PemTokenizer::new(&text, &["CERTIFICATE"]);
    let mut certs = ParsedCertificateList::new();
    while tokenizer.get_next() {
        certs.push(to_parsed_certificate(tokenizer.data()));
    }
    certs
}

fn test_store_certs() -> ParsedCertificateList {
    certificate_list_from_file("chrome_root_store/test_store.certs")
}

fn test_additional_certs() -> ParsedCertificateList {
    certificate_list_from_file("chrome_root_store/test_additional.certs")
}

/// ImportCertFromFile(GetTestCertsDirectory(), "root_ca_cert.pem"): a root in none of the test stores.
fn other_cert() -> Arc<ParsedCertificate> {
    let mut certs = certificate_list_from_file("certificates/root_ca_cert.pem");
    assert_eq!(1, certs.len());
    certs.remove(0)
}

/// MakeTestRoot: a fresh self-signed CA certificate, valid a day either side of now.
fn make_test_root() -> Arc<[u8]> {
    let builder = CertBuilder::new(None);
    builder.set_validity(NOW - TimeDelta::from_days(1), NOW + TimeDelta::from_days(1));
    builder.set_basic_constraints(true, -1);
    builder.set_key_usages(&[KEY_USAGE_BIT_KEY_CERT_SIGN, KEY_USAGE_BIT_CRL_SIGN]);
    builder.get_cert_buffer()
}

/// MakeTestPathForRootCert: a path holding only `cert`, trusted as an anchor.
fn make_test_path_for_root_cert(cert: Arc<ParsedCertificate>) -> CertPathBuilderResultPath {
    CertPathBuilderResultPath {
        certs: vec![cert],
        last_cert_trust: CertificateTrust::for_trust_anchor(),
        trust_anchor: TrustAnchor::new(CertificateTrust::for_trust_anchor()),
        ..Default::default()
    }
}

fn sha256_hex(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// FindParsedCertificateInCertificateList.
fn find_parsed_certificate_in_certificate_list(
    hash: &str,
    certs: &ParsedCertificateList,
) -> Option<Arc<ParsedCertificate>> {
    certs
        .iter()
        .find(|cert| sha256_hex(cert.der_cert()) == hash)
        .cloned()
}

fn test_trust_store() -> TrustStoreChrome {
    TrustStoreChrome::create_trust_store_for_testing(
        CHROME_ROOT_CERT_LIST,
        EUTL_ROOT_CERT_LIST,
        1,
        ConstraintOverrideMap::new(),
    )
}

fn hash_from_hex(hex: &str) -> [u8; 32] {
    let mut hash = [0u8; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    hash
}

#[test]
fn contains_cert() {
    let mut trust_store_chrome = test_trust_store();
    let certs = test_store_certs();
    assert_eq!(certs.len(), 7);

    let mut eutl_certs = 0;
    for parsed in &certs {
        assert!(trust_store_chrome.contains(parsed));
        let trust = trust_store_chrome.get_trust(parsed);
        assert!(trust.is_trust_anchor());
        let eutl_trust = trust_store_chrome.eutl_trust_store().get_trust(parsed);
        if eutl_trust.r#type == CertificateTrustType::TrustedAnchor {
            eutl_certs += 1;
        }
    }
    assert_eq!(eutl_certs, 1);

    let other_parsed = other_cert();
    assert!(!trust_store_chrome.contains(&other_parsed));
    let trust = trust_store_chrome.get_trust(&other_parsed);
    assert_eq!(
        CertificateTrust::for_unspecified().to_debug_string(),
        trust.to_debug_string()
    );
}

#[test]
fn contains_eutl_cert() {
    let mut trust_store_chrome = test_trust_store();
    const EUTL_CERT_HASH: &str = "f7c7e28fb5e79f314aaac6bbba932f15e1a72069f435d4c9e707f93ca1482ee3";
    let parsed =
        find_parsed_certificate_in_certificate_list(EUTL_CERT_HASH, &test_additional_certs())
            .expect("the EUTL certificate");

    let eutl_trust = trust_store_chrome.eutl_trust_store().get_trust(&parsed);
    assert_eq!(
        CertificateTrust::for_trust_anchor().to_debug_string(),
        eutl_trust.to_debug_string()
    );

    assert!(!trust_store_chrome.contains(&parsed));
    let trust = trust_store_chrome.get_trust(&parsed);
    assert_eq!(
        CertificateTrust::for_unspecified().to_debug_string(),
        trust.to_debug_string()
    );

    let other_parsed = other_cert();
    let eutl_trust = trust_store_chrome
        .eutl_trust_store()
        .get_trust(&other_parsed);
    assert_eq!(
        CertificateTrust::for_unspecified().to_debug_string(),
        eutl_trust.to_debug_string()
    );
}

#[test]
fn constraints() {
    let trust_store_chrome = test_trust_store();
    const UNCONSTRAINED_CERT_HASH: &str =
        "568d6905a2c88708a4b3025190edcfedb1974a606a13c6e5290fcb2ae63edab5";
    const CONSTRAINED_CERT_HASH: &str =
        "6b9c08e86eb0f767cfad65cd98b62149e5494a67f5845e7bd1ed019f27b86bd6";
    let certs = test_store_certs();
    let unconstrained_cert =
        find_parsed_certificate_in_certificate_list(UNCONSTRAINED_CERT_HASH, &certs)
            .expect("the unconstrained root");
    let constrained_cert =
        find_parsed_certificate_in_certificate_list(CONSTRAINED_CERT_HASH, &certs)
            .expect("the constrained root");

    assert!(
        trust_store_chrome
            .get_constraints_for_cert(&make_test_path_for_root_cert(unconstrained_cert))
            .is_empty()
    );

    let path = make_test_path_for_root_cert(constrained_cert);
    let constraints = trust_store_chrome.get_constraints_for_cert(&path);
    assert_eq!(constraints.len(), 3);

    assert!(constraints[0].sct_all_after.is_none());
    assert_eq!(
        constraints[0]
            .sct_not_after
            .expect("sct_not_after")
            .in_milliseconds_since_unix_epoch()
            / 1000,
        0x5af
    );
    assert!(constraints[0].min_version.is_none());
    assert_eq!(
        constraints[0]
            .max_version_exclusive
            .as_ref()
            .expect("max_version_exclusive")
            .components(),
        [125, 0, 6368, 2]
    );
    assert_eq!(
        constraints[0].permitted_dns_names,
        ["foo.example.com", "bar.example.com"]
    );

    assert!(constraints[1].sct_not_after.is_none());
    assert_eq!(
        constraints[1]
            .sct_all_after
            .expect("sct_all_after")
            .in_milliseconds_since_unix_epoch()
            / 1000,
        0x2579
    );
    assert!(constraints[1].max_version_exclusive.is_none());
    assert_eq!(
        constraints[1]
            .min_version
            .as_ref()
            .expect("min_version")
            .components(),
        [128]
    );
    assert!(constraints[1].permitted_dns_names.is_empty());

    assert_eq!(constraints[2].permitted_dns_names, ["baz.example.com"]);

    let other_parsed = other_cert();
    assert!(!trust_store_chrome.contains(&other_parsed));
    assert!(
        trust_store_chrome
            .get_constraints_for_cert(&make_test_path_for_root_cert(other_parsed))
            .is_empty()
    );
}

#[test]
fn enforce_anchor_expiry_and_constraints() {
    let mut trust_store_chrome = test_trust_store();
    let tests = [
        (
            "568d6905a2c88708a4b3025190edcfedb1974a606a13c6e5290fcb2ae63edab5",
            CertificateTrust::for_trust_anchor(),
        ),
        (
            "d92e93252eabca950870b94331990963a2dd5db96d833c82b08e41afd1719178",
            CertificateTrust::for_trust_anchor().with_enforce_anchor_expiry(true),
        ),
        (
            "68b9c761219a5b1f0131784474665db61bbdb109e00f05ca9f74244ee5f5f52b",
            CertificateTrust::for_trust_anchor().with_enforce_anchor_constraints(true),
        ),
        (
            "687fa451382278fff0c8b11f8d43d576671c6eb2bceab413fb83d965d06d2ff2",
            CertificateTrust::for_trust_anchor()
                .with_enforce_anchor_expiry(true)
                .with_enforce_anchor_constraints(true),
        ),
    ];
    let certs = test_store_certs();
    for (hash, expected) in tests {
        let cert = find_parsed_certificate_in_certificate_list(hash, &certs).expect(hash);
        let trust = trust_store_chrome.get_trust(&cert);
        assert!(trust.is_trust_anchor());
        assert_eq!(trust.enforce_anchor_expiry, expected.enforce_anchor_expiry);
        assert_eq!(
            trust.enforce_anchor_constraints,
            expected.enforce_anchor_constraints
        );
    }
}

/// Certificates in `additional_certs` are compiled in as trust anchors when marked, with their Trust Anchor IDs
/// and enforce flags.
#[test]
fn load_compiled_trust_anchors_with_trust_anchor_ids() {
    let mut trust_store_chrome = test_trust_store();
    let expected_trust_anchor_trust_by_hash = [(
        "687fa451382278fff0c8b11f8d43d576671c6eb2bceab413fb83d965d06d2ff2",
        CertificateTrust::for_trust_anchor()
            .with_enforce_anchor_expiry(true)
            .with_enforce_anchor_constraints(true),
    )];
    let expected_additional_certificate_trust_by_hash = [
        (
            "72a34ac2b424aed3f6b0b04755b88cc027dccc806fddb22b4cd7c47773973ec0",
            CertificateTrust::for_trust_anchor().with_enforce_anchor_expiry(true),
        ),
        (
            "e6fe22bf45e4f0d3b85c59e02c0f495418e1eb8d3210f788d48cd5e1cb547cd4",
            CertificateTrust::for_trust_anchor().with_enforce_anchor_constraints(true),
        ),
        (
            "973a41276ffd01e027a2aad49e34c37846d3e976ff6a620b6712e33832041aa6",
            CertificateTrust::for_trust_anchor()
                .with_enforce_anchor_expiry(true)
                .with_enforce_anchor_constraints(true),
        ),
    ];
    let trust_anchor_certs = test_store_certs();
    let additional_certs = test_additional_certs();

    let mut certs_with_tai = 0;
    for cert in CHROME_ROOT_CERT_LIST {
        if cert.trust_anchor_id.is_empty() {
            continue;
        }
        certs_with_tai += 1;
        let hash = sha256_hex(cert.root_cert_der);
        let additional = expected_additional_certificate_trust_by_hash
            .iter()
            .find(|(h, _)| *h == hash);
        let (expected_trust, parsed_cert) = match additional {
            Some((_, trust)) => (
                *trust,
                find_parsed_certificate_in_certificate_list(&hash, &additional_certs),
            ),
            None => (
                expected_trust_anchor_trust_by_hash
                    .iter()
                    .find(|(h, _)| *h == hash)
                    .map_or(CertificateTrust::default(), |(_, trust)| *trust),
                find_parsed_certificate_in_certificate_list(&hash, &trust_anchor_certs),
            ),
        };
        let parsed_cert = parsed_cert.expect("the certificate is in its file");
        let trust = trust_store_chrome.get_trust(&parsed_cert);
        assert!(trust.is_trust_anchor());
        assert_eq!(
            trust.enforce_anchor_expiry,
            expected_trust.enforce_anchor_expiry
        );
        assert_eq!(
            trust.enforce_anchor_constraints,
            expected_trust.enforce_anchor_constraints
        );
    }
    assert_eq!(4, certs_with_tai);
}

/// The C++ case turns on kTLSTrustAnchorIDs and kVerifyMTCs, which CreateForTesting's store does not read: it
/// loads no SignerSet either way.
#[test]
fn crs_root_ids() {
    let tests: [(&str, Option<i32>); 8] = [
        // A trust anchor.
        (
            "568d6905a2c88708a4b3025190edcfedb1974a606a13c6e5290fcb2ae63edab5",
            Some(4),
        ),
        // A trust anchor that is also on the EUTL.
        (
            "55926084ec963a64b96e2abe01ce0ba86a64fbfebcc7aab5afc155b37fd76066",
            Some(3),
        ),
        // A trust anchor with constraints.
        (
            "6b9c08e86eb0f767cfad65cd98b62149e5494a67f5845e7bd1ed019f27b86bd6",
            Some(7),
        ),
        // A trust anchor without a crs_root_id.
        (
            "68b9c761219a5b1f0131784474665db61bbdb109e00f05ca9f74244ee5f5f52b",
            None,
        ),
        // A trust anchor and a trusted additional certificate with the same crs_root_id.
        (
            "d947432abde7b7fa90fc2e6b59101b1280e0e1c7e4e40fa3c6887fff57a7f4cf",
            Some(21),
        ),
        (
            "e6fe22bf45e4f0d3b85c59e02c0f495418e1eb8d3210f788d48cd5e1cb547cd4",
            Some(21),
        ),
        // A trusted additional certificate without a crs_root_id.
        (
            "973a41276ffd01e027a2aad49e34c37846d3e976ff6a620b6712e33832041aa6",
            None,
        ),
        // An additional certificate neither trusted nor on the EUTL is discarded with its id.
        (
            "7e0e16c0056f41a9f4c61f571503c3bcf079e2bddb228bf2219ac31200496b5c",
            None,
        ),
    ];

    let root_store_data =
        ChromeRootStoreData::create_for_testing(CHROME_ROOT_CERT_LIST, EUTL_ROOT_CERT_LIST, 1);
    let trust_store_chrome = TrustStoreChrome::with_root_store_data(&root_store_data);

    let mut certs = test_store_certs();
    certs.extend(test_additional_certs());
    for (hash, expected) in tests {
        let cert = find_parsed_certificate_in_certificate_list(hash, &certs).expect(hash);
        assert_eq!(
            expected,
            trust_store_chrome.get_crs_root_id_for_cert(&make_test_path_for_root_cert(cert)),
            "{hash}"
        );
    }
}

/// Certificates in `additional_certs` are compiled in as trust anchors when marked, even without a Trust
/// Anchor ID.
#[test]
fn load_compiled_trust_anchors_with_no_trust_anchor_id() {
    let mut trust_store_chrome = test_trust_store();
    const ADDITIONAL_CERT_TRUST_ANCHOR_WITH_NO_TAI_HASH: &str =
        "19400be5b7a31fb733917700789d2f0a2471c0c9d506c0e504c06c16d7cb17c0";
    let parsed_cert = find_parsed_certificate_in_certificate_list(
        ADDITIONAL_CERT_TRUST_ANCHOR_WITH_NO_TAI_HASH,
        &test_additional_certs(),
    )
    .expect("the additional certificate");
    let trust = trust_store_chrome.get_trust(&parsed_cert);
    assert!(trust.is_trust_anchor());
    assert!(trust.enforce_anchor_expiry);
    assert!(trust.enforce_anchor_constraints);
}

#[test]
fn load_compiled_in_trust_anchor_ids() {
    let mut trust_anchor_ids =
        TrustStoreChrome::get_trust_anchor_ids_from_compiled_in_root_store(CHROME_ROOT_CERT_LIST);
    trust_anchor_ids.sort();
    let mut expected = vec![
        vec![0x05, 0x05, 0x05],
        vec![0x01, 0x01, 0x01, 0x01],
        vec![0x03, 0x03, 0x03, 0x03],
        vec![0x02, 0x02, 0x02, 0x02],
    ];
    expected.sort();
    assert_eq!(trust_anchor_ids, expected);
}

/// A constraint set with only max_version_exclusive.
fn max_version_exclusive(version: &str) -> ChromeRootCertConstraints {
    ChromeRootCertConstraints {
        max_version_exclusive: Some(Version::parse(version).expect("a version")),
        ..Default::default()
    }
}

#[test]
fn override_constraints() {
    // Root1: no constraints, no override. Root2: constraints, no override. Root3: no constraints, an override.
    // Root4: constraints and an override. Root5: not in the store, no override. Root6: not in the store, an
    // override.
    let roots: Vec<Arc<[u8]>> = (0..6).map(|_| make_test_root()).collect();
    // ChromeRootCertInfo holds the compiled table's 'static data; the test's certificates live for the test.
    let der = |i: usize| -> &'static [u8] { Box::leak(roots[i].to_vec().into_boxed_slice()) };
    const C2: &[StaticChromeRootCertConstraints] = &[StaticChromeRootCertConstraints {
        sct_not_after: None,
        sct_all_after: None,
        min_version: Some("20"),
        max_version_exclusive: None,
        permitted_dns_names: &[],
        index_not_after: None,
        index_after: None,
        validity_starts_not_after: None,
        validity_starts_after: None,
    }];
    const C4: &[StaticChromeRootCertConstraints] = &[StaticChromeRootCertConstraints {
        min_version: Some("40"),
        ..C2[0]
    }];
    let info = |der: &'static [u8], constraints| ChromeRootCertInfo {
        root_cert_der: der,
        constraints,
        enforce_anchor_expiry: false,
        enforce_anchor_constraints: false,
        trust_anchor_id: &[],
        crs_root_id: None,
    };
    let root_cert_info = [
        info(der(0), &[]),
        info(der(1), C2),
        info(der(2), &[]),
        info(der(3), C4),
    ];
    let hash = |i: usize| -> [u8; 32] { Sha256::digest(&roots[i][..]).into() };
    let mut override_constraints = ConstraintOverrideMap::new();
    override_constraints.insert(hash(2), vec![max_version_exclusive("31")]);
    override_constraints.insert(hash(3), vec![max_version_exclusive("41")]);
    override_constraints.insert(hash(5), vec![max_version_exclusive("61")]);

    let trust_store_chrome = TrustStoreChrome::create_trust_store_for_testing(
        &root_cert_info,
        &[],
        1,
        override_constraints,
    );
    let constraints_of = |i: usize| {
        let parsed = to_parsed_certificate(&roots[i]);
        let contains = trust_store_chrome.contains(&parsed);
        let constraints = trust_store_chrome
            .get_constraints_for_cert(&make_test_path_for_root_cert(parsed))
            .to_vec();
        (contains, constraints)
    };

    let (contains, constraints) = constraints_of(0);
    assert!(contains);
    assert!(constraints.is_empty());

    let (contains, constraints) = constraints_of(1);
    assert!(contains);
    assert_eq!(constraints.len(), 1);
    assert_eq!(
        constraints[0]
            .min_version
            .as_ref()
            .expect("min_version")
            .components(),
        [20]
    );
    assert!(constraints[0].max_version_exclusive.is_none());

    for (i, contained, max) in [(2, true, 31), (3, true, 41), (5, false, 61)] {
        let (contains, constraints) = constraints_of(i);
        assert_eq!(contains, contained);
        assert_eq!(constraints.len(), 1);
        assert!(constraints[0].min_version.is_none());
        assert_eq!(
            constraints[0]
                .max_version_exclusive
                .as_ref()
                .expect("max_version_exclusive")
                .components(),
            [max]
        );
    }

    let (contains, constraints) = constraints_of(4);
    assert!(!contains);
    assert!(constraints.is_empty());
}

#[test]
fn parse_command_line_constraints_empty() {
    assert!(TrustStoreChrome::parse_crs_constraints_switch("").is_empty());
    assert!(TrustStoreChrome::parse_crs_constraints_switch("invalid").is_empty());
    assert!(
        TrustStoreChrome::parse_crs_constraints_switch("invalidhash:sctnotafter=123456").is_empty()
    );
}

fn seconds(constraint_time: Option<Time>) -> i64 {
    constraint_time
        .expect("the time is set")
        .in_milliseconds_since_unix_epoch()
        / 1000
}

#[test]
fn parse_command_line_constraints_error_handling() {
    let constraints = TrustStoreChrome::parse_crs_constraints_switch(concat!(
        // A valid hash and constraint name with an invalid value (no `,` between constraints, so the
        // sctallafter value is not an integer): a set with every constraint absent.
        "568c8ef6b526d1394bca052ba3e4d1f4d7a8d9c88c55a1a9ab7ca0fae2dc5473:",
        "sctallafter=9876543sctnotafter=1234567890+",
        // An invalid hash: valid hex, too short.
        "37a9761b69457987abbc8636182d8273498719659716397401f98e019b20a9:",
        "sctallafter=9876543+",
        // An invalid hash: valid hex, too long.
        "37a9761b69457987abbc8636182d8273498719659716397401f98e019b20a91111:",
        "sctallafter=9876543+",
        // An invalid mapping: no `:` between hash and constraint.
        "737a9761b69457987abbc8636182d8273498719659716397401f98e019b20a98",
        "sctallafter=9876543+",
        // Invalid and valid hashes, with invalid and valid constraints.
        "11,a7e0c75d7f772fccf26a6ac1f7b0a86a482e2f3d326bc911c95d56ff3d4906d5,22:",
        "invalidconstraint=hello,sctnotafter=789012345+",
        // No `+` between mappings: the next hash and minversion read as an invalid sctallafter value, and
        // maxversionexclusive applies to the previous root.
        "65ee41e8a8c27b71b6bfcf44653c8e8370ec5e106e272592c2fbcbadf8dc5763:",
        "sctnotafter=123456,sctallafter=54321",
        "3333333333333333333333333333333333333333333333333333333333333333:",
        "minversion=1,maxversionexclusive=2.3"
    ));
    assert_eq!(constraints.len(), 3);

    let sets = &constraints
        [&hash_from_hex("568c8ef6b526d1394bca052ba3e4d1f4d7a8d9c88c55a1a9ab7ca0fae2dc5473")];
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0], ChromeRootCertConstraints::default());

    let sets = &constraints
        [&hash_from_hex("a7e0c75d7f772fccf26a6ac1f7b0a86a482e2f3d326bc911c95d56ff3d4906d5")];
    assert_eq!(sets.len(), 1);
    assert_eq!(seconds(sets[0].sct_not_after), 789012345);
    assert!(sets[0].sct_all_after.is_none());
    assert!(sets[0].min_version.is_none());
    assert!(sets[0].max_version_exclusive.is_none());
    assert!(sets[0].permitted_dns_names.is_empty());

    let sets = &constraints
        [&hash_from_hex("65ee41e8a8c27b71b6bfcf44653c8e8370ec5e106e272592c2fbcbadf8dc5763")];
    assert_eq!(sets.len(), 1);
    assert_eq!(seconds(sets[0].sct_not_after), 123456);
    assert!(sets[0].sct_all_after.is_none());
    assert!(sets[0].min_version.is_none());
    assert_eq!(sets[0].max_version_exclusive, Version::parse("2.3"));
    assert!(sets[0].permitted_dns_names.is_empty());
}

#[test]
fn parse_command_line_constraints_one_root_one_constraint() {
    let constraints = TrustStoreChrome::parse_crs_constraints_switch(
        "65ee41e8a8c27b71b6bfcf44653c8e8370ec5e106e272592c2fbcbadf8dc5763:sctnotafter=123456",
    );
    assert_eq!(constraints.len(), 1);
    let sets = &constraints
        [&hash_from_hex("65ee41e8a8c27b71b6bfcf44653c8e8370ec5e106e272592c2fbcbadf8dc5763")];
    assert_eq!(sets.len(), 1);
    assert_eq!(seconds(sets[0].sct_not_after), 123456);
    assert!(sets[0].sct_all_after.is_none());
    assert!(sets[0].min_version.is_none());
    assert!(sets[0].max_version_exclusive.is_none());
}

#[test]
fn parse_command_line_constraints_multiple_roots_multiple_constraints() {
    let constraints = TrustStoreChrome::parse_crs_constraints_switch(concat!(
        "784ecaa8b9dfcc826547f806f759abd6b4481582fc7e377dc3e6a0a959025126,",
        "a7e0c75d7f772fccf26a6ac1f7b0a86a482e2f3d326bc911c95d56ff3d4906d5:",
        "sctnotafter=123456,sctallafter=7689,",
        "minversion=1.2.3.4,maxversionexclusive=10,",
        "dns=foo.com,dns=bar.com+",
        "a7e0c75d7f772fccf26a6ac1f7b0a86a482e2f3d326bc911c95d56ff3d4906d5,",
        "568c8ef6b526d1394bca052ba3e4d1f4d7a8d9c88c55a1a9ab7ca0fae2dc5473:",
        "sctallafter=9876543,sctnotafter=1234567890"
    ));
    assert_eq!(constraints.len(), 3);

    let first = |sets: &[ChromeRootCertConstraints]| {
        assert_eq!(seconds(sets[0].sct_not_after), 123456);
        assert_eq!(seconds(sets[0].sct_all_after), 7689);
        assert_eq!(sets[0].min_version, Version::parse("1.2.3.4"));
        assert_eq!(sets[0].max_version_exclusive, Version::parse("10"));
        assert_eq!(sets[0].permitted_dns_names, ["foo.com", "bar.com"]);
    };
    let second = |set: &ChromeRootCertConstraints| {
        assert_eq!(seconds(set.sct_not_after), 1234567890);
        assert_eq!(seconds(set.sct_all_after), 9876543);
        assert!(set.min_version.is_none());
        assert!(set.max_version_exclusive.is_none());
        assert!(set.permitted_dns_names.is_empty());
    };

    let sets = &constraints
        [&hash_from_hex("784ecaa8b9dfcc826547f806f759abd6b4481582fc7e377dc3e6a0a959025126")];
    assert_eq!(sets.len(), 1);
    first(sets);

    let sets = &constraints
        [&hash_from_hex("a7e0c75d7f772fccf26a6ac1f7b0a86a482e2f3d326bc911c95d56ff3d4906d5")];
    assert_eq!(sets.len(), 2);
    first(sets);
    second(&sets[1]);

    let sets = &constraints
        [&hash_from_hex("568c8ef6b526d1394bca052ba3e4d1f4d7a8d9c88c55a1a9ab7ca0fae2dc5473")];
    assert_eq!(sets.len(), 1);
    second(&sets[0]);
}
