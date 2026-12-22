//! net/cert/internal/system_trust_store_unittest.cc at 159.0.8154.112, case for case, its TestPlatformTrustStore a
//! PlatformTrustStore over a snapshot; where the C++ case changes the fake store after composing it, two stores
//! are composed here. KnownRootsFromRootStoreProto builds its Chrome Root Store from a RootStore proto and a
//! SignerSet, which belong to trust_store_chrome.rs's residual.
//!
//! The rest are this port's own. The measured rows are Chrome 155's verdicts under NSS user-database trust
//! (docs/net-stack-platform-trust-design.md §1), each over the snapshot TrustStoreNSS makes of the row's certutil
//! flags through GetTrustForNSSTrust, every NSS certificate being an issuer. testdata/platform_trust holds the
//! chain that measurement served: the server sent the nss.test leaf and the intermediate, and the root was in the
//! user database or nowhere.

use std::rc::Rc;
use std::sync::Arc;

use super::platform_trust_snapshot::{IssuerNameMatch, PlatformTrustRecord, PlatformTrustSnapshot};
use super::platform_trust_store::PlatformTrustStore;
use super::system_trust_store::create_ssl_system_trust_store_chrome_root;
use super::trust_store_chrome::{ConstraintOverrideMap, TrustStoreChrome};
use crate::base::net_errors::{ERR_CERT_AUTHORITY_INVALID, NetError, OK};
use crate::base::time::Time;
use crate::cert::cert_status_flags::{CERT_STATUS_AUTHORITY_INVALID, CertStatus};
use crate::cert::cert_verify_proc::{CertVerifyProc, InstanceParams};
use crate::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use crate::cert::cert_verify_result::CertVerifyResult;
use crate::cert::chrome_root_store_inc::{CHROME_ROOT_CERT_LIST, ROOT_STORE_VERSION};
use crate::cert::chrome_root_store_test_data_inc;
use crate::cert::crl_set::CrlSet;
use crate::cert::ct_policy_enforcer::DefaultCtPolicyEnforcer;
use crate::cert::do_nothing_ct_verifier::DoNothingCtVerifier;
use crate::cert::ev_root_ca_metadata::EvRootCaMetadata;
use crate::cert::x509_certificate::X509Certificate;
use crate::cert::x509_util::default_parse_certificate_options;
use crate::pki::cert_errors::CertErrors;
use crate::pki::parsed_certificate::ParsedCertificate;
use crate::pki::path_builder::CertPathBuilderResultPath;
use crate::pki::pem::PemTokenizer;
use crate::pki::trust_store::{CertificateTrust, TrustAnchor};
use crate::test::cert_builder::CertBuilder;

/// The CERTIFICATE blocks of a file under cert/testdata, in order.
fn certificate_buffers_from_file(path: &str) -> Vec<Arc<[u8]>> {
    let path = format!("{}/src/cert/testdata/{path}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut tokenizer = PemTokenizer::new(&text, &["CERTIFICATE"]);
    let mut buffers = Vec::new();
    while tokenizer.get_next() {
        buffers.push(Arc::from(tokenizer.data()));
    }
    buffers
}

fn parse(der: &Arc<[u8]>) -> Arc<ParsedCertificate> {
    let mut errors = CertErrors::new();
    ParsedCertificate::create(
        der.clone(),
        &default_parse_certificate_options(),
        &mut errors,
    )
    .unwrap_or_else(|| panic!("{}", errors.to_debug_string()))
}

fn record(der: &Arc<[u8]>, trust: CertificateTrust) -> PlatformTrustRecord {
    PlatformTrustRecord {
        der: der.clone(),
        trust,
        issuer: true,
    }
}

fn platform(records: Vec<PlatformTrustRecord>) -> PlatformTrustStore {
    PlatformTrustStore::new(
        &PlatformTrustSnapshot::new(IssuerNameMatch::Exact, records)
            .expect("a well-formed snapshot"),
    )
    .expect("every certificate parses")
}

/// TrustStoreChrome::CreateTrustStoreForTesting over chrome-root-store-test-data-inc.cc, version 1.
fn test_trust_store_chrome() -> TrustStoreChrome {
    TrustStoreChrome::create_trust_store_for_testing(
        chrome_root_store_test_data_inc::CHROME_ROOT_CERT_LIST,
        chrome_root_store_test_data_inc::EUTL_ROOT_CERT_LIST,
        1,
        ConstraintOverrideMap::new(),
    )
}

/// The first certificate of test_store.certs, a root of the test Chrome Root Store.
fn test_store_root() -> Arc<ParsedCertificate> {
    let certs = certificate_buffers_from_file("chrome_root_store/test_store.certs");
    assert!(!certs.is_empty());
    parse(&certs[0])
}

#[test]
fn system_distrust_overrides_chrome_trust() {
    let root = test_store_root();

    // With no trust settings in the fake system trust store, the cert is trusted by the test chrome root store.
    let mut without = create_ssl_system_trust_store_chrome_root(
        test_trust_store_chrome(),
        PlatformTrustStore::empty(),
    );
    assert!(without.get_trust_store().get_trust(&root).is_trust_anchor());

    // A distrust entry in the fake system trust store overrides the trust in the chrome root store.
    let mut with = create_ssl_system_trust_store_chrome_root(
        test_trust_store_chrome(),
        platform(vec![record(
            root.cert_buffer(),
            CertificateTrust::for_distrusted(),
        )]),
    );
    assert!(with.get_trust_store().get_trust(&root).is_distrusted());
}

#[test]
fn system_leaf_trust_does_not_override_chrome_trust() {
    let root = test_store_root();

    let mut without = create_ssl_system_trust_store_chrome_root(
        test_trust_store_chrome(),
        PlatformTrustStore::empty(),
    );
    assert!(without.get_trust_store().get_trust(&root).is_trust_anchor());

    // The certificate also a trusted leaf in the fake system store does not matter: the trust in the chrome root
    // store is still preferred.
    let mut with = create_ssl_system_trust_store_chrome_root(
        test_trust_store_chrome(),
        platform(vec![record(
            root.cert_buffer(),
            CertificateTrust::for_trusted_leaf(),
        )]),
    );
    let trust = with.get_trust_store().get_trust(&root);
    assert!(trust.is_trust_anchor());
    assert!(!trust.is_trust_leaf());
}

/// DefaultVersions, whose store is CreateChromeOnlySystemTrustStore's: the same as an empty platform store's.
#[test]
fn default_versions() {
    let store = create_ssl_system_trust_store_chrome_root(
        TrustStoreChrome::new(),
        PlatformTrustStore::empty(),
    );
    assert_eq!(store.chrome_root_store_version(), ROOT_STORE_VERSION);
    assert_eq!(store.mtc_metadata_update_time(), None);
}

/// This port's own: over an empty platform store, the compiled table answers every question.
#[test]
fn empty_platform_store_answers_from_the_compiled_table() {
    let mut store = create_ssl_system_trust_store_chrome_root(
        TrustStoreChrome::new(),
        PlatformTrustStore::empty(),
    );
    assert_eq!(store.signer_set_timestamp(), None);
    for info in CHROME_ROOT_CERT_LIST {
        let cert = parse(&Arc::from(info.root_cert_der));
        assert!(store.is_known_root(&cert));
        assert!(!store.is_locally_trusted_root(&cert));
        let trust = store.get_trust_store().get_trust(&cert);
        assert!(trust.is_trust_anchor());
        assert_eq!(trust.enforce_anchor_expiry, info.enforce_anchor_expiry);
        assert_eq!(
            trust.enforce_anchor_constraints,
            info.enforce_anchor_constraints
        );
        let path = CertPathBuilderResultPath {
            certs: vec![cert],
            last_cert_trust: CertificateTrust::for_trust_anchor(),
            trust_anchor: TrustAnchor::new(CertificateTrust::for_trust_anchor()),
            ..Default::default()
        };
        assert_eq!(store.get_crs_root_id_for_cert(&path), info.crs_root_id);
        assert_eq!(
            store.get_chrome_root_constraints(&path).len(),
            info.constraints.len()
        );
    }
}

/// This port's own: IsKnownRoot reads the Chrome Root Store alone and IsLocallyTrustedRoot the platform store
/// alone, so a root in both is both, and a platform distrust of a known root leaves it known but not local.
#[test]
fn known_and_locally_trusted_roots_read_one_store_each() {
    let crs_root = test_store_root();
    let (_, local_root) = CertBuilder::create_simple_chain2(Time::from_time_t(1_765_000_000));
    let local_root = parse(&local_root.get_cert_buffer());
    let anchor = CertificateTrust::for_trust_anchor()
        .with_enforce_anchor_constraints(true)
        .with_enforce_anchor_expiry(true);

    let store = create_ssl_system_trust_store_chrome_root(
        test_trust_store_chrome(),
        platform(vec![
            record(crs_root.cert_buffer(), anchor),
            record(local_root.cert_buffer(), anchor),
        ]),
    );
    assert!(store.is_known_root(&crs_root));
    assert!(store.is_locally_trusted_root(&crs_root));
    assert!(!store.is_known_root(&local_root));
    assert!(store.is_locally_trusted_root(&local_root));

    let distrusting = create_ssl_system_trust_store_chrome_root(
        test_trust_store_chrome(),
        platform(vec![record(
            crs_root.cert_buffer(),
            CertificateTrust::for_distrusted(),
        )]),
    );
    assert!(distrusting.is_known_root(&crs_root));
    assert!(!distrusting.is_locally_trusted_root(&crs_root));
}

/// A measured row: its name in docs/net-stack-platform-trust-design.md §1, the user database's certificates with
/// the trust GetTrustForNSSTrust gives their certutil flags, and Chrome's verdict.
struct MeasuredRow {
    name: &'static str,
    records: Vec<(&'static str, CertificateTrust)>,
    net_error: NetError,
    cert_status: CertStatus,
}

/// This port's own: the nine measured rows, verified at the measurement's time, 2026-12-13 03:17:27 UTC, with no
/// verify flags. None of them is issued by a known root.
#[test]
fn measured_nss_rows() {
    let pem = |name: &str| {
        let mut certs = certificate_buffers_from_file(&format!("platform_trust/{name}.pem"));
        assert_eq!(certs.len(), 1);
        certs.remove(0)
    };
    let (root, int, leaf) = (pem("root"), pem("int"), pem("leaf"));
    let der = |name: &str| match name {
        "root" => root.clone(),
        "int" => int.clone(),
        "leaf" => leaf.clone(),
        _ => unreachable!("the chain has three certificates"),
    };
    // `C` and `CT` in the SSL field set CERTDB_TRUSTED_CA; `p` is CERTDB_TERMINAL_RECORD alone; `P` adds
    // CERTDB_TRUSTED; email-only trust leaves the SSL field empty.
    let ca = CertificateTrust::for_trust_anchor()
        .with_enforce_anchor_constraints(true)
        .with_enforce_anchor_expiry(true);
    let distrusted = CertificateTrust::for_distrusted();
    let unspecified = CertificateTrust::for_unspecified();
    let peer = CertificateTrust::for_trusted_leaf();
    let invalid = (ERR_CERT_AUTHORITY_INVALID, CERT_STATUS_AUTHORITY_INVALID);
    let rows = [
        ("none", vec![], invalid),
        ("root_C", vec![("root", ca)], (OK, 0)),
        ("root_CT", vec![("root", ca)], (OK, 0)),
        ("root_email_only", vec![("root", unspecified)], invalid),
        ("root_p", vec![("root", distrusted)], invalid),
        (
            "root_C_int_p",
            vec![("root", ca), ("int", distrusted)],
            invalid,
        ),
        ("int_C", vec![("int", ca)], (OK, 0)),
        ("leaf_P", vec![("leaf", peer)], (OK, 0)),
        (
            "root_C_leaf_p",
            vec![("root", ca), ("leaf", distrusted)],
            invalid,
        ),
    ]
    .map(|(name, records, (net_error, cert_status))| MeasuredRow {
        name,
        records,
        net_error,
        cert_status,
    });

    let chain = X509Certificate::create_from_buffer(leaf.clone(), vec![int.clone()])
        .expect("the served chain parses");
    for row in rows {
        let snapshot = platform(
            row.records
                .iter()
                .map(|(name, trust)| record(&der(name), *trust))
                .collect(),
        );
        let verifier = CertVerifyProcBuiltin::new(
            CrlSet::empty_crl_set_for_testing(),
            Box::new(DoNothingCtVerifier),
            Rc::new(DefaultCtPolicyEnforcer),
            create_ssl_system_trust_store_chrome_root(TrustStoreChrome::new(), snapshot),
            &InstanceParams::default(),
            EvRootCaMetadata::compiled(),
        );
        let mut result = CertVerifyResult::default();
        let error = verifier.verify(
            &chain,
            "nss.test",
            b"",
            b"",
            0,
            Time::from_time_t(1_797_131_847),
            None,
            &mut result,
        );
        assert_eq!(
            (error, result.cert_status, result.is_issued_by_known_root),
            (row.net_error, row.cert_status, false),
            "{}",
            row.name
        );
    }
}
