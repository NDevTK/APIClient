//! net/cert/cert_verify_proc_builtin_unittest.cc at 159.0.8154.112, case for case under Chrome's names. Where
//! Chrome reads base::Time::Now() under a mock clock, a case reads NOW, the recorded time the zone stamps, and
//! a TimeTracker's answer is passed beside it. CertBuilder draws keys and names from a fixed stream.
//!
//! Not ported, and why:
//! - online revocation (CertNetFetcherShouldBypassHSTS, TimeTrackerRevocationFailureIsRetriedWithSystemTime,
//!   CRLNotCheckedForKnownRoots, RevocationCheckDeadlineCRL/OCSP, EVNoOCSPRevocationChecks): the zone's
//!   CertNetFetcher, design step 7;
//! - the twelve cases with Mtc in their names: MtcLogBuilder, design step 8;
//! - ChromeRootStoreVersionNetLog and IterationLimit's NetLog assertion: no NetLog;
//! - the QWAC suites, which assert on MaybeVerify1QWAC's status bit and Verify2QWAC (the verifier's residual);
//! - the SelfSigned suite's enabled instance: kSelfSignedLocalNetworkInterstitial is disabled by default;
//! - DeadlineExceededDuringSyncGetIssuers: the deadline residual.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use super::cert_status_flags::*;
use super::cert_verify_proc::{
    CertVerifyProc, CertificateWithConstraints, Cidr, InstanceParams, VerifyFlags,
};
use super::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use super::cert_verify_result::{
    CRS_ROOT_ID_PRIVATELY_TRUSTED_ROOT, CRS_ROOT_ID_UNKNOWN_ID, CertVerifyResult,
};
use super::crl_set::CrlSet;
use super::ct_policy_enforcer::CtPolicyEnforcer;
use super::ct_policy_status::{CtPolicyCompliance, CtRequirementsStatus};
use super::ct_verifier::CtVerifier;
use super::ev_root_ca_metadata::EvRootCaMetadata;
use super::internal::system_trust_store::SystemTrustStore;
use super::internal::trust_store_chrome::{ChromeRootCertConstraints, MtcAnchorExtraData};
use super::require_ct_delegate::{CtRequirementLevel, RequireCtDelegate};
use super::sct_status_flags::SctVerifyStatus;
use super::signed_certificate_timestamp::{
    DigitallySigned, HashAlgorithm, Origin, SctList, SignatureAlgorithm, SignedCertificateTimestamp,
};
use super::signed_certificate_timestamp_and_status::{
    SignedCertificateTimestampAndStatus, SignedCertificateTimestampAndStatusList,
};
use super::x509_certificate::X509Certificate;
use super::x509_util::{default_parse_certificate_options, parse_all_valid_certs};
use crate::base::net_errors::*;
use crate::base::time::{Time, TimeDelta};
use crate::base::version::Version;
use crate::base::version_info;
use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::pki::cert_errors::CertErrors;
use crate::pki::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use crate::pki::ocsp::{OcspRevocationStatus, OcspVerifyResponseStatus};
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::path_builder::CertPathBuilderResultPath;
use crate::pki::trust_store::{CertificateTrust, MtcAnchor, TrustStore};
use crate::pki::trust_store_in_memory::TrustStoreInMemory;
use crate::pki::verify_certificate_chain::MtcCosigner;
use crate::test::cert_builder::CertBuilder;

/// The recorded time every case verifies at, where Chrome's read base::Time::Now().
const NOW: Time = Time::from_time_t(1_765_000_000);

fn days(d: i64) -> TimeDelta {
    TimeDelta::from_days(d)
}

/// A store the fixture and the mock share: TestRootCerts' store, which outlives InitializeVerifyProc.
#[derive(Clone, Default)]
struct SharedStore(Rc<RefCell<TrustStoreInMemory>>);

impl CertIssuerSource for SharedStore {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        self.0.borrow_mut().sync_get_issuers_of(cert, issuers);
    }

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        self.0.borrow_mut().async_get_issuers_of(cert)
    }
}

impl TrustStore for SharedStore {
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        self.0.borrow_mut().get_trust(cert)
    }

    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        self.0.borrow_mut().get_trusted_mtc_issuer_of(cert)
    }
}

/// MockSystemTrustStore's settings, which the case changes after the verifier is made.
#[derive(Default)]
struct MockSystemTrustStoreState {
    is_known_root: Cell<bool>,
    is_known_mtc_anchor: Cell<bool>,
    is_locally_trusted_root: Cell<bool>,
    crs_version: Cell<i64>,
    crs_root_id: Cell<Option<i32>>,
    chrome_root_constraints: RefCell<Vec<ChromeRootCertConstraints>>,
}

/// MockSystemTrustStore. Its store is TestRootCerts' (ScopedTestRoot), and a root ScopedTestKnownRoot
/// marks is known, as CertVerifyProcTrustStore::IsKnownRoot asks TestRootCerts first.
struct MockSystemTrustStore {
    state: Rc<MockSystemTrustStoreState>,
    test_roots: SharedStore,
    test_known_roots: Rc<RefCell<BTreeSet<Vec<u8>>>>,
    eutl_trust_store: SharedStore,
}

impl SystemTrustStore for MockSystemTrustStore {
    fn get_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.test_roots
    }

    fn is_known_root(&self, cert: &ParsedCertificate) -> bool {
        self.test_known_roots.borrow().contains(cert.der_cert()) || self.state.is_known_root.get()
    }

    fn is_known_mtc_anchor(&self, _anchor: &MtcAnchor) -> bool {
        self.state.is_known_mtc_anchor.get()
    }

    fn is_locally_trusted_root(&self, _trust_anchor: &ParsedCertificate) -> bool {
        self.state.is_locally_trusted_root.get()
    }

    fn chrome_root_store_version(&self) -> i64 {
        self.state.crs_version.get()
    }

    fn signer_set_timestamp(&self) -> Option<Time> {
        None
    }

    fn mtc_metadata_update_time(&self) -> Option<Time> {
        None
    }

    fn get_chrome_root_constraints(
        &self,
        _path: &CertPathBuilderResultPath,
    ) -> Vec<ChromeRootCertConstraints> {
        self.state.chrome_root_constraints.borrow().clone()
    }

    fn get_mtc_anchor_data(&self, _ca_id: &[u8]) -> Option<&MtcAnchorExtraData> {
        None
    }

    fn get_mtc_mirror_key(&self, _cosigner_id: &[u8]) -> Option<MtcCosigner> {
        None
    }

    fn is_mtc_cosigner_policy_satisfied(
        &self,
        _target_cert: &ParsedCertificate,
        _current_time: Time,
        _mtc_anchor: &MtcAnchor,
        _valid_additional_cosigners: &[Vec<u8>],
    ) -> bool {
        false
    }

    fn get_crs_root_id_for_cert(&self, _path: &CertPathBuilderResultPath) -> Option<i32> {
        self.state.crs_root_id.get()
    }

    fn eutl_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.eutl_trust_store
    }
}

/// MockCTVerifier: answers each Verify with `scts` (SetArgPointee), and records the SCT list it was given.
#[derive(Default)]
struct MockCtVerifierState {
    scts: RefCell<Option<SignedCertificateTimestampAndStatusList>>,
    calls: RefCell<Vec<Vec<u8>>>,
}

struct MockCtVerifier(Rc<MockCtVerifierState>);

impl CtVerifier for MockCtVerifier {
    fn verify(
        &self,
        _cert: &X509Certificate,
        sct_list_from_tls_extension: &[u8],
        _current_time: Time,
        output_scts: &mut SignedCertificateTimestampAndStatusList,
    ) {
        self.0
            .calls
            .borrow_mut()
            .push(sct_list_from_tls_extension.to_vec());
        if let Some(scts) = &*self.0.scts.borrow() {
            *output_scts = scts.clone();
        }
    }
}

/// MockCTPolicyEnforcer, with gmock's defaults for a call nothing set: false, the first compliance value,
/// and no disqualification.
struct MockCtPolicyEnforcerState {
    is_ct_enabled: Cell<bool>,
    is_log_data_timely: Cell<bool>,
    compliance: Cell<CtPolicyCompliance>,
    disqualification_times: RefCell<HashMap<Vec<u8>, Time>>,
}

impl Default for MockCtPolicyEnforcerState {
    fn default() -> Self {
        Self {
            is_ct_enabled: Cell::new(false),
            is_log_data_timely: Cell::new(false),
            compliance: Cell::new(CtPolicyCompliance::CompliesViaScts),
            disqualification_times: RefCell::default(),
        }
    }
}

struct MockCtPolicyEnforcer(Rc<MockCtPolicyEnforcerState>);

impl CtPolicyEnforcer for MockCtPolicyEnforcer {
    fn check_compliance(
        &self,
        _cert: &X509Certificate,
        _verified_scts: &SctList,
        _current_time: Time,
    ) -> CtPolicyCompliance {
        self.0.compliance.get()
    }

    fn get_log_disqualification_time(&self, log_id: &[u8]) -> Option<Time> {
        self.0.disqualification_times.borrow().get(log_id).copied()
    }

    fn is_ct_enabled(&self) -> bool {
        self.0.is_ct_enabled.get()
    }

    fn is_log_data_timely(&self, _current_time: Time) -> bool {
        self.0.is_log_data_timely.get()
    }
}

/// MockRequireCTDelegate: answers `level` for `hostname`, counting the calls.
struct MockRequireCtDelegate {
    hostname: &'static str,
    level: CtRequirementLevel,
    calls: Cell<usize>,
}

impl RequireCtDelegate for MockRequireCtDelegate {
    fn is_ct_required_for_host(
        &self,
        hostname: &str,
        _chain: &X509Certificate,
        _hashes: &[[u8; 32]],
    ) -> CtRequirementLevel {
        assert_eq!(hostname, self.hostname);
        self.calls.set(self.calls.get() + 1);
        self.level
    }
}

/// CertVerifyProcBuiltinTest's fixture. TestRootCerts' roots and known roots, and the EV metadata Chrome
/// keeps in a singleton, outlive InitializeVerifyProc as they do in Chrome.
struct CertVerifyProcBuiltinTest {
    verify_proc: CertVerifyProcBuiltin,
    system_trust_store: Rc<MockSystemTrustStoreState>,
    ct_verifier: Rc<MockCtVerifierState>,
    ct_policy_enforcer: Rc<MockCtPolicyEnforcerState>,
    /// MockSystemTrustStore's EUTL, which AddMockEutlRoot fills.
    eutl_trust_store: SharedStore,
    test_roots: SharedStore,
    test_known_roots: Rc<RefCell<BTreeSet<Vec<u8>>>>,
    ev_metadata: EvRootCaMetadata,
    /// What the TimeTracker answers, when InitializeVerifyProc was given a current time.
    network_time: Option<Time>,
}

fn parse(x509: &X509Certificate) -> Arc<ParsedCertificate> {
    ParsedCertificate::create(
        x509.cert_buffer().clone(),
        &default_parse_certificate_options(),
        &mut CertErrors::new(),
    )
    .expect("a built certificate parses")
}

/// CreateParams.
fn create_params(
    additional_trust_anchors: &[Arc<X509Certificate>],
    additional_trust_anchors_with_enforced_constraints: &[Arc<X509Certificate>],
    additional_distrusted_certificates: &[Arc<X509Certificate>],
) -> InstanceParams {
    let buffers = |certs: &[Arc<X509Certificate>]| -> Vec<Arc<[u8]>> {
        certs.iter().map(|c| c.cert_buffer().clone()).collect()
    };
    InstanceParams {
        additional_trust_anchors: parse_all_valid_certs(&buffers(additional_trust_anchors)),
        additional_trust_anchors_with_enforced_constraints: parse_all_valid_certs(&buffers(
            additional_trust_anchors_with_enforced_constraints,
        )),
        additional_distrusted_spkis: additional_distrusted_certificates
            .iter()
            .map(|c| parse(c).tbs().spki_tlv.to_vec())
            .collect(),
        ..Default::default()
    }
}

impl CertVerifyProcBuiltinTest {
    /// SetUp.
    fn new() -> Self {
        let mut t = Self {
            verify_proc: Self::dummy_proc(),
            system_trust_store: Rc::default(),
            ct_verifier: Rc::default(),
            ct_policy_enforcer: Rc::default(),
            eutl_trust_store: SharedStore::default(),
            test_roots: SharedStore::default(),
            test_known_roots: Rc::default(),
            ev_metadata: EvRootCaMetadata::default(),
            network_time: None,
        };
        t.initialize_verify_proc(&InstanceParams::default(), None);
        t
    }

    fn dummy_proc() -> CertVerifyProcBuiltin {
        CertVerifyProcBuiltin::new(
            CrlSet::empty_crl_set_for_testing(),
            Box::new(MockCtVerifier(Rc::default())),
            Rc::new(MockCtPolicyEnforcer(Rc::default())),
            Box::new(MockSystemTrustStore {
                state: Rc::default(),
                test_roots: SharedStore::default(),
                test_known_roots: Rc::default(),
                eutl_trust_store: SharedStore::default(),
            }),
            &InstanceParams::default(),
            EvRootCaMetadata::default(),
        )
    }

    /// InitializeVerifyProc: fresh mocks, and a TimeTracker answering `current_time` when given.
    fn initialize_verify_proc(
        &mut self,
        instance_params: &InstanceParams,
        current_time: Option<Time>,
    ) {
        self.system_trust_store = Rc::default();
        self.ct_verifier = Rc::default();
        self.ct_policy_enforcer = Rc::default();
        self.network_time = current_time;
        self.eutl_trust_store = SharedStore::default();
        self.verify_proc = CertVerifyProcBuiltin::new(
            CrlSet::empty_crl_set_for_testing(),
            Box::new(MockCtVerifier(self.ct_verifier.clone())),
            Rc::new(MockCtPolicyEnforcer(self.ct_policy_enforcer.clone())),
            Box::new(MockSystemTrustStore {
                state: self.system_trust_store.clone(),
                test_roots: self.test_roots.clone(),
                test_known_roots: self.test_known_roots.clone(),
                eutl_trust_store: self.eutl_trust_store.clone(),
            }),
            instance_params,
            self.ev_metadata.clone(),
        );
    }

    /// ScopedTestRoot.
    fn scoped_test_root(&self, root: &X509Certificate) {
        self.test_roots.0.borrow_mut().add_trust_anchor(parse(root));
    }

    /// AddMockEutlRoot, for the verifier made last.
    fn add_mock_eutl_root(&self, cert: &X509Certificate) {
        self.eutl_trust_store
            .0
            .borrow_mut()
            .add_trust_anchor(parse(cert));
    }

    /// ScopedTestKnownRoot.
    fn scoped_test_known_root(&self, root: &X509Certificate) {
        self.test_known_roots
            .borrow_mut()
            .insert(root.cert_buffer().to_vec());
    }

    /// Verify.
    fn verify_with(
        &self,
        cert: &Arc<X509Certificate>,
        hostname: &str,
        ocsp_response: &[u8],
        sct_list: &[u8],
        flags: VerifyFlags,
    ) -> (NetError, CertVerifyResult) {
        let mut verify_result = CertVerifyResult::default();
        let error = self.verify_proc.verify(
            cert,
            hostname,
            ocsp_response,
            sct_list,
            flags,
            NOW,
            self.network_time,
            &mut verify_result,
        );
        (error, verify_result)
    }

    fn verify(
        &self,
        cert: &Arc<X509Certificate>,
        hostname: &str,
        flags: VerifyFlags,
    ) -> (NetError, CertVerifyResult) {
        self.verify_with(cert, hostname, b"", b"", flags)
    }

    fn set_mock_chrome_root_constraints(&self, constraints: Vec<ChromeRootCertConstraints>) {
        *self.system_trust_store.chrome_root_constraints.borrow_mut() = constraints;
    }

    fn set_ct_verifier_scts(&self, scts: SignedCertificateTimestampAndStatusList) {
        *self.ct_verifier.scts.borrow_mut() = Some(scts);
    }
}

fn sct(log_id: &str, timestamp: Time) -> Arc<SignedCertificateTimestamp> {
    Arc::new(SignedCertificateTimestamp {
        log_id: log_id.as_bytes().to_vec(),
        timestamp,
        extensions: Vec::new(),
        signature: DigitallySigned {
            hash_algorithm: HashAlgorithm::None,
            signature_algorithm: SignatureAlgorithm::Anonymous,
            signature_data: Vec::new(),
        },
        origin: Origin::Embedded,
        log_description: String::new(),
    })
}

fn sct_and_status(
    log_id: &str,
    timestamp: Time,
    status: SctVerifyStatus,
) -> SignedCertificateTimestampAndStatus {
    SignedCertificateTimestampAndStatus {
        sct: sct(log_id, timestamp),
        status,
    }
}

const K_OCSP_RESPONSE: &[u8] = b"OCSP response";
const K_SCT_LIST: &[u8] = b"SCT list";
const K_LOG_ID: &str = "CT log id";
const K_HOSTNAME: &str = "www.example.com";

#[test]
fn simple_success() {
    let t = CertVerifyProcBuiltinTest::new();
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = t;
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    let (error, verify_result) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, OK);
    // Without the Chrome Root Store (version 0), no root id is set.
    assert_eq!(verify_result.crs_root_id, None);
}

/// CertVerifyProcBuiltin1QwacTest.CanUseEutlCertsAsHintsInNormalPathbuilding, without the QWAC status bit: an
/// intermediate the server left out is found on the EU Trusted List, which does not make it an anchor.
#[test]
fn can_use_eutl_certs_as_hints_in_normal_pathbuilding() {
    let (leaf, intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let (leaf, intermediate, root) = (
        leaf.get_x509_certificate(),
        intermediate.get_x509_certificate(),
        root.get_x509_certificate(),
    );
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(&create_params(std::slice::from_ref(&root), &[], &[]), None);
    assert_eq!(t.verify(&leaf, K_HOSTNAME, 0).0, ERR_CERT_AUTHORITY_INVALID);

    t.add_mock_eutl_root(&intermediate);
    let (error, verify_result) = t.verify(&leaf, K_HOSTNAME, 0);
    assert_eq!(error, OK);
    let verified = verify_result.verified_cert.expect("a verified chain");
    assert_eq!(
        verified.intermediate_buffers(),
        [
            intermediate.cert_buffer().clone(),
            root.cert_buffer().clone()
        ]
    );

    t.initialize_verify_proc(&create_params(&[], &[], &[]), None);
    t.add_mock_eutl_root(&intermediate);
    let (error, verify_result) = t.verify(&leaf, K_HOSTNAME, 0);
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    let partial = verify_result.verified_cert.expect("a partial chain");
    assert_eq!(
        partial.intermediate_buffers(),
        [intermediate.cert_buffer().clone()]
    );
}

#[test]
fn crs_anchor_usage_histogram() {
    const FAKE_ROOT_ID: i32 = 8369;
    let mut t = CertVerifyProcBuiltinTest::new();
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    let chain = leaf.get_x509_certificate_chain();
    for has_crs_root_id in [false, true] {
        t.system_trust_store
            .crs_root_id
            .set(has_crs_root_id.then_some(FAKE_ROOT_ID));
        for is_known_root in [false, true] {
            t.system_trust_store.crs_version.set(1);
            t.system_trust_store.is_known_root.set(is_known_root);
            let (error, verify_result) = t.verify(&chain, K_HOSTNAME, 0);
            assert_eq!(error, OK);
            let expected = if has_crs_root_id {
                FAKE_ROOT_ID
            } else if is_known_root {
                CRS_ROOT_ID_UNKNOWN_ID
            } else {
                CRS_ROOT_ID_PRIVATELY_TRUSTED_ROOT
            };
            assert_eq!(verify_result.crs_root_id, Some(expected));
        }
    }
}

/// The three verifications of CallsCtVerifierAndReturnsSctStatus: no delegate, a REQUIRED one, and a
/// NOT_REQUIRED one.
#[test]
fn calls_ct_verifier_and_returns_sct_status() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut instance_params = create_params(&[root.get_x509_certificate()], &[], &[]);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.scoped_test_known_root(&root.get_x509_certificate());
    let list = vec![sct_and_status(K_LOG_ID, NOW, SctVerifyStatus::LogUnknown)];
    let chain = leaf.get_x509_certificate_chain();
    let cases: [(Option<CtRequirementLevel>, NetError, CtRequirementsStatus); 3] = [
        (
            None,
            ERR_CERTIFICATE_TRANSPARENCY_REQUIRED,
            CtRequirementsStatus::RequirementsNotMet,
        ),
        (
            Some(CtRequirementLevel::Required),
            ERR_CERTIFICATE_TRANSPARENCY_REQUIRED,
            CtRequirementsStatus::RequirementsNotMet,
        ),
        (
            Some(CtRequirementLevel::NotRequired),
            OK,
            CtRequirementsStatus::RequirementOverridden,
        ),
    ];
    for (level, expected_error, expected_status) in cases {
        instance_params.require_ct_delegate = level.map(|level| {
            Rc::new(MockRequireCtDelegate {
                hostname: K_HOSTNAME,
                level,
                calls: Cell::new(0),
            }) as Rc<dyn RequireCtDelegate>
        });
        t.initialize_verify_proc(&instance_params, None);
        t.set_ct_verifier_scts(list.clone());
        t.ct_policy_enforcer.is_ct_enabled.set(true);
        t.ct_policy_enforcer
            .compliance
            .set(CtPolicyCompliance::NotDiverseScts);
        let (error, verify_result) =
            t.verify_with(&chain, K_HOSTNAME, K_OCSP_RESPONSE, K_SCT_LIST, 0);
        assert_eq!(error, expected_error);
        assert_eq!(verify_result.scts, list);
        assert_eq!(
            verify_result.policy_compliance,
            CtPolicyCompliance::NotDiverseScts
        );
        assert_eq!(verify_result.ct_requirement_status, expected_status);
        assert!(
            t.ct_verifier
                .calls
                .borrow()
                .iter()
                .all(|sct_list| sct_list == K_SCT_LIST)
        );
    }
}

#[test]
fn ct_is_required_and_ct_verification_complies() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut instance_params = create_params(&[root.get_x509_certificate()], &[], &[]);
    // The CT policy complies, so the delegate is not asked.
    let delegate = Rc::new(MockRequireCtDelegate {
        hostname: K_HOSTNAME,
        level: CtRequirementLevel::Required,
        calls: Cell::new(0),
    });
    instance_params.require_ct_delegate = Some(delegate.clone());
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(&instance_params, None);
    t.scoped_test_known_root(&root.get_x509_certificate());
    let list = vec![sct_and_status(K_LOG_ID, NOW, SctVerifyStatus::LogUnknown)];
    t.set_ct_verifier_scts(list.clone());
    t.ct_policy_enforcer.is_ct_enabled.set(true);
    t.ct_policy_enforcer
        .compliance
        .set(CtPolicyCompliance::CompliesViaScts);
    let (error, verify_result) = t.verify_with(
        &leaf.get_x509_certificate_chain(),
        K_HOSTNAME,
        K_OCSP_RESPONSE,
        K_SCT_LIST,
        0,
    );
    assert_eq!(error, OK);
    assert_eq!(verify_result.scts, list);
    assert_eq!(
        verify_result.policy_compliance,
        CtPolicyCompliance::CompliesViaScts
    );
    assert_eq!(
        verify_result.ct_requirement_status,
        CtRequirementsStatus::RequirementsMet
    );
    assert_eq!(delegate.calls.get(), 0);
}

#[test]
fn default_ct_compliance_is_not_available() {
    let (leaf, _intermediate, _root) = CertBuilder::create_simple_chain3(NOW);
    let t = CertVerifyProcBuiltinTest::new();
    let list = vec![sct_and_status(K_LOG_ID, NOW, SctVerifyStatus::Ok)];
    t.set_ct_verifier_scts(list.clone());
    let (error, verify_result) = t.verify_with(
        &leaf.get_x509_certificate_chain(),
        K_HOSTNAME,
        K_OCSP_RESPONSE,
        K_SCT_LIST,
        0,
    );
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    assert_eq!(verify_result.scts, list);
    // Verification failed, so compliance was not checked.
    assert_eq!(
        verify_result.policy_compliance,
        CtPolicyCompliance::ComplianceDetailsNotAvailable
    );
    assert_eq!(t.ct_verifier.calls.borrow().len(), 1);
}

#[test]
fn default_ct_compliance_is_not_available_when_ct_disabled() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    t.scoped_test_known_root(&root.get_x509_certificate());
    let list = vec![sct_and_status(K_LOG_ID, NOW, SctVerifyStatus::Ok)];
    t.set_ct_verifier_scts(list.clone());
    t.ct_policy_enforcer.is_ct_enabled.set(false);
    let (error, verify_result) = t.verify_with(
        &leaf.get_x509_certificate_chain(),
        K_HOSTNAME,
        K_OCSP_RESPONSE,
        K_SCT_LIST,
        0,
    );
    assert_eq!(error, OK);
    assert_eq!(verify_result.scts, list);
    assert_eq!(
        verify_result.policy_compliance,
        CtPolicyCompliance::ComplianceDetailsNotAvailable
    );
    assert_eq!(
        verify_result.ct_requirement_status,
        CtRequirementsStatus::NotRequired
    );
    assert_eq!(t.ct_verifier.calls.borrow().len(), 1);
}

/// This port's own: AssignVerifyResult returns the valid path's stapled OCSP verification, here of a response
/// that does not parse.
#[test]
fn stapled_ocsp_verify_result_is_returned() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    let (error, verify_result) = t.verify_with(
        &leaf.get_x509_certificate_chain(),
        K_HOSTNAME,
        K_OCSP_RESPONSE,
        K_SCT_LIST,
        0,
    );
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

#[test]
fn ev_cert_status_maintained_for_compliant_cert() {
    let (leaf, root) = CertBuilder::create_simple_chain2(NOW);
    const EV_TEST_CERT_POLICY: &str = "1.2.3.4";
    leaf.set_certificate_policies(&[EV_TEST_CERT_POLICY]);
    let mut t = CertVerifyProcBuiltinTest::new();
    // ScopedTestEVPolicy.
    let fingerprint = sha256(&root.get_cert_buffer());
    assert!(t.ev_metadata.add_ev_ca(&fingerprint, EV_TEST_CERT_POLICY));
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    t.ct_policy_enforcer.is_ct_enabled.set(true);
    t.ct_policy_enforcer
        .compliance
        .set(CtPolicyCompliance::CompliesViaScts);
    let (error, verify_result) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, OK);
    assert_eq!(
        verify_result.policy_compliance,
        CtPolicyCompliance::CompliesViaScts
    );
    assert_ne!(verify_result.cert_status & CERT_STATUS_IS_EV, 0);
    assert_eq!(t.ct_verifier.calls.borrow().len(), 1);
}

#[test]
fn distrusted_intermediate() {
    let (leaf, intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(
            &[root.get_x509_certificate()],
            &[],
            &[intermediate.get_x509_certificate()],
        ),
        None,
    );
    let (error, verify_result) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    assert_eq!(
        verify_result
            .verified_cert
            .unwrap()
            .intermediate_buffers()
            .len(),
        1
    );
}

#[test]
fn added_root_with_constraints() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    root.set_name_constraints_dns_names(&["example.org"], &[]);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[], &[root.get_x509_certificate()], &[]),
        None,
    );
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    // Doesn't chain back to any valid root.
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn added_root_with_constraints_not_enforced() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    root.set_name_constraints_dns_names(&["example.org"], &[]);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, OK);
}

fn outside_constraints(
    root: &CertBuilder,
    permitted_dns_names: &[&str],
    permitted_cidrs: &[Cidr],
) -> InstanceParams {
    InstanceParams {
        additional_trust_anchors_with_constraints: vec![CertificateWithConstraints {
            certificate: parse(&root.get_x509_certificate()),
            permitted_dns_names: permitted_dns_names.iter().map(|s| s.to_string()).collect(),
            permitted_cidrs: permitted_cidrs.to_vec(),
        }],
        ..Default::default()
    }
}

#[test]
fn added_root_with_outside_dns_constraints() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(&outside_constraints(&root, &["example.com"], &[]), None);
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, OK);
}

#[test]
fn added_root_with_outside_dns_constraints_not_matched() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(&outside_constraints(&root, &["foobar.com"], &[]), None);
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn added_root_with_outside_cidr_constraints() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    let cidr = Cidr {
        ip: vec![192, 168, 1, 104],
        mask: vec![255, 255, 255, 0],
    };
    t.initialize_verify_proc(&outside_constraints(&root, &[], &[cidr]), None);
    leaf.set_subject_alt_names(&["www.example.com"], &[&[192, 168, 1, 254]]);
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, OK);
}

#[test]
fn added_root_with_outside_cidr_constraints_not_matched() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    let mut t = CertVerifyProcBuiltinTest::new();
    let cidr = Cidr {
        ip: vec![192, 168, 1, 1],
        mask: vec![255, 255, 255, 0],
    };
    t.initialize_verify_proc(&outside_constraints(&root, &[], &[cidr]), None);
    leaf.set_subject_alt_names(&["www.example.com"], &[&[10, 2, 2, 2]]);
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn added_root_with_bad_time() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    root.set_validity(NOW - days(10), NOW - days(5));
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[], &[root.get_x509_certificate()], &[]),
        None,
    );
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    // The root is expired, and its expiry is enforced.
    assert_eq!(error, ERR_CERT_DATE_INVALID);
}

#[test]
fn added_root_with_bad_time_but_not_enforced() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    root.set_validity(NOW - days(10), NOW - days(5));
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    assert_eq!(error, OK);
}

#[test]
fn time_tracker() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    root.set_validity(NOW - days(10), NOW - days(5));
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[], &[root.get_x509_certificate()], &[]),
        Some(NOW - days(7)),
    );
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    // The root is expired at NOW but valid at the time tracker's time.
    assert_eq!(error, OK);
}

#[test]
fn time_tracker_failure_is_retried_with_system_time() {
    let (leaf, _intermediate, root) = CertBuilder::create_simple_chain3(NOW);
    root.set_validity(NOW - days(10), NOW + days(10));
    let mut t = CertVerifyProcBuiltinTest::new();
    t.initialize_verify_proc(
        &create_params(&[], &[root.get_x509_certificate()], &[]),
        Some(NOW + days(20)),
    );
    let (error, _) = t.verify(&leaf.get_x509_certificate_chain(), K_HOSTNAME, 0);
    // Expired at the time tracker's time, valid at NOW.
    assert_eq!(error, OK);
}

/// The CRS-constraint cases' setup: a two-certificate chain whose root is a ScopedTestRoot.
fn crs_case() -> (
    CertVerifyProcBuiltinTest,
    Rc<CertBuilder>,
    Arc<X509Certificate>,
) {
    let (leaf, root) = CertBuilder::create_simple_chain2(NOW);
    let t = CertVerifyProcBuiltinTest::new();
    t.scoped_test_root(&root.get_x509_certificate());
    let chain = leaf.get_x509_certificate();
    (t, root, chain)
}

fn constraints(c: ChromeRootCertConstraints) -> Vec<ChromeRootCertConstraints> {
    vec![c]
}

#[test]
fn chrome_root_store_constraint_sct_constraints_with_ct_disabled() {
    let (t, _root, chain) = crs_case();
    t.ct_policy_enforcer.is_ct_enabled.set(false);
    for c in [
        ChromeRootCertConstraints {
            sct_not_after: Some(NOW - days(365)),
            ..Default::default()
        },
        ChromeRootCertConstraints {
            sct_all_after: Some(NOW + days(365)),
            ..Default::default()
        },
    ] {
        t.set_mock_chrome_root_constraints(constraints(c));
        let (error, verify_result) = t.verify(&chain, K_HOSTNAME, 0);
        assert_eq!(error, OK);
        assert!(verify_result.scts.is_empty());
    }
    assert_eq!(t.ct_verifier.calls.borrow().len(), 2);
}

#[test]
fn chrome_root_store_constraint_sct_constraints_with_ct_list_stale() {
    let (t, _root, chain) = crs_case();
    t.ct_policy_enforcer.is_ct_enabled.set(true);
    t.ct_policy_enforcer.is_log_data_timely.set(false);
    for c in [
        ChromeRootCertConstraints {
            sct_not_after: Some(NOW - days(365)),
            ..Default::default()
        },
        ChromeRootCertConstraints {
            sct_all_after: Some(NOW + days(365)),
            ..Default::default()
        },
    ] {
        t.set_mock_chrome_root_constraints(constraints(c));
        let (error, verify_result) = t.verify(&chain, K_HOSTNAME, 0);
        assert_eq!(error, OK);
        assert!(verify_result.scts.is_empty());
    }
    assert_eq!(t.ct_verifier.calls.borrow().len(), 2);
}

/// The SCT cases' enforcer: CT enabled, the log list timely, compliant, and `disqualified` logs.
fn sct_enforcer(t: &CertVerifyProcBuiltinTest, disqualified: &[(&str, Time)]) {
    t.ct_policy_enforcer.is_ct_enabled.set(true);
    t.ct_policy_enforcer.is_log_data_timely.set(true);
    t.ct_policy_enforcer
        .compliance
        .set(CtPolicyCompliance::CompliesViaScts);
    for (log, time) in disqualified {
        t.ct_policy_enforcer
            .disqualification_times
            .borrow_mut()
            .insert(log.as_bytes().to_vec(), *time);
    }
}

#[test]
fn chrome_root_store_constraint_sct_not_after() {
    let (t, _root, chain) = crs_case();
    let (t1, t2) = (NOW - days(2), NOW - days(1));
    t.set_ct_verifier_scts(vec![
        sct_and_status("log1", t1, SctVerifyStatus::Ok),
        sct_and_status("log2", t2, SctVerifyStatus::Ok),
    ]);
    sct_enforcer(&t, &[]);
    t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
        sct_not_after: Some(t1),
        ..Default::default()
    }));
    let (error, verify_result) = t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0);
    assert_eq!(error, OK);
    assert_eq!(verify_result.scts.len(), 2);
    t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
        sct_not_after: Some(t1 - TimeDelta::from_seconds(1)),
        ..Default::default()
    }));
    let (error, verify_result) = t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0);
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    assert_eq!(verify_result.scts.len(), 2);
}

#[test]
fn chrome_root_store_constraint_sct_not_after_log_unknown() {
    let (t, _root, chain) = crs_case();
    let (t1, t2) = (NOW - days(2), NOW - days(1));
    t.ct_policy_enforcer.is_ct_enabled.set(true);
    t.ct_policy_enforcer.is_log_data_timely.set(true);
    t.set_ct_verifier_scts(vec![
        sct_and_status("log1", t1, SctVerifyStatus::LogUnknown),
        sct_and_status("log2", t2, SctVerifyStatus::Ok),
    ]);
    t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
        sct_not_after: Some(t1),
        ..Default::default()
    }));
    let (error, verify_result) = t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0);
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    assert_eq!(verify_result.scts.len(), 2);
}

/// The three disqualified-log cases: `log1`'s SCT at t1 is the one at or before sct_not_after.
fn sct_not_after_with_disqualified_log1(disqualified_at: Time, with_log2: bool) -> NetError {
    let (t, _root, chain) = crs_case();
    let (t1, t2) = (NOW - days(2), NOW - days(1));
    let mut list = vec![sct_and_status("log1", t1, SctVerifyStatus::Ok)];
    if with_log2 {
        list.push(sct_and_status("log2", t2, SctVerifyStatus::Ok));
    }
    t.set_ct_verifier_scts(list);
    sct_enforcer(&t, &[("log1", disqualified_at)]);
    t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
        sct_not_after: Some(t1),
        ..Default::default()
    }));
    t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0).0
}

#[test]
fn chrome_root_store_constraint_sct_not_after_from_disqualified_log_before_disqualification() {
    assert_eq!(
        sct_not_after_with_disqualified_log1(NOW - days(1), true),
        ERR_CERT_AUTHORITY_INVALID
    );
}

#[test]
fn chrome_root_store_constraint_sct_not_after_from_disqualified_log_after_disqualification() {
    assert_eq!(
        sct_not_after_with_disqualified_log1(NOW - days(2), true),
        ERR_CERT_AUTHORITY_INVALID
    );
}

#[test]
fn chrome_root_store_constraint_sct_not_after_from_future_disqualified_log() {
    assert_eq!(
        sct_not_after_with_disqualified_log1(NOW + days(1), false),
        OK
    );
}

#[test]
fn chrome_root_store_constraint_sct_all_after() {
    let (t, _root, chain) = crs_case();
    let (t0, t1, t2) = (NOW - days(3), NOW - days(2), NOW - days(1));
    t.set_ct_verifier_scts(vec![
        sct_and_status("log1", t1, SctVerifyStatus::Ok),
        sct_and_status("log2", t2, SctVerifyStatus::Ok),
    ]);
    sct_enforcer(&t, &[]);
    t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
        sct_all_after: Some(t0),
        ..Default::default()
    }));
    let (error, verify_result) = t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0);
    assert_eq!(error, OK);
    assert_eq!(verify_result.scts.len(), 2);
    t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
        sct_all_after: Some(t1),
        ..Default::default()
    }));
    let (error, verify_result) = t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0);
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
    assert_eq!(verify_result.scts.len(), 2);
}

fn cur_version() -> Version {
    version_info::get_version()
}

fn version_with_last(f: impl FnOnce(&[u32]) -> Vec<u32>) -> Version {
    let joined = f(cur_version().components())
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    Version::parse(&joined).expect("components join into a version")
}

/// NextVersionString.
fn next_version() -> Version {
    version_with_last(|c| vec![c[0], c[1], c[2], c[3] + 1])
}

/// PrevVersionString.
fn prev_version() -> Version {
    version_with_last(|c| {
        if c[3] > 0 {
            vec![c[0], c[1], c[2], c[3] - 1]
        } else {
            vec![c[0], c[1], c[2] - 1, u32::MAX]
        }
    })
}

fn versions(min: Option<Version>, max: Option<Version>) -> Vec<ChromeRootCertConstraints> {
    constraints(ChromeRootCertConstraints {
        min_version: min,
        max_version_exclusive: max,
        ..Default::default()
    })
}

#[test]
fn chrome_root_store_constraint_min_version() {
    let (t, _root, chain) = crs_case();
    t.set_mock_chrome_root_constraints(versions(Some(next_version()), None));
    assert_eq!(
        t.verify(&chain, K_HOSTNAME, 0).0,
        ERR_CERT_AUTHORITY_INVALID
    );
    t.set_mock_chrome_root_constraints(versions(Some(cur_version()), None));
    assert_eq!(t.verify(&chain, K_HOSTNAME, 0).0, OK);
}

#[test]
fn chrome_root_store_constraint_max_version() {
    let (t, _root, chain) = crs_case();
    t.set_mock_chrome_root_constraints(versions(None, Some(cur_version())));
    assert_eq!(
        t.verify(&chain, K_HOSTNAME, 0).0,
        ERR_CERT_AUTHORITY_INVALID
    );
    t.set_mock_chrome_root_constraints(versions(None, Some(next_version())));
    assert_eq!(t.verify(&chain, K_HOSTNAME, 0).0, OK);
}

#[test]
fn chrome_root_store_constraint_min_and_max_version() {
    let (t, _root, chain) = crs_case();
    t.set_mock_chrome_root_constraints(versions(Some(prev_version()), Some(cur_version())));
    assert_eq!(
        t.verify(&chain, K_HOSTNAME, 0).0,
        ERR_CERT_AUTHORITY_INVALID
    );
    t.set_mock_chrome_root_constraints(versions(Some(next_version()), Some(next_version())));
    assert_eq!(
        t.verify(&chain, K_HOSTNAME, 0).0,
        ERR_CERT_AUTHORITY_INVALID
    );
    t.set_mock_chrome_root_constraints(versions(Some(cur_version()), Some(next_version())));
    assert_eq!(t.verify(&chain, K_HOSTNAME, 0).0, OK);
}

#[test]
fn chrome_root_store_constraint_name_constraints() {
    let (t, _root, chain) = crs_case();
    for (permitted, expected) in [
        (
            ["example.org", "foo.example.com"],
            ERR_CERT_AUTHORITY_INVALID,
        ),
        (["example.org", "example.com"], OK),
    ] {
        t.set_mock_chrome_root_constraints(constraints(ChromeRootCertConstraints {
            permitted_dns_names: permitted.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }));
        assert_eq!(t.verify(&chain, K_HOSTNAME, 0).0, expected);
    }
}

#[test]
fn chrome_root_store_constraint_multiple_constraints() {
    let (t, _root, chain) = crs_case();
    let (t1, t2) = (NOW - days(2), NOW - days(1));
    t.ct_policy_enforcer.is_ct_enabled.set(true);
    t.set_ct_verifier_scts(vec![sct_and_status("log1", t2, SctVerifyStatus::Ok)]);
    t.ct_policy_enforcer
        .compliance
        .set(CtPolicyCompliance::CompliesViaScts);
    t.set_mock_chrome_root_constraints(vec![
        ChromeRootCertConstraints {
            sct_not_after: Some(t1),
            ..Default::default()
        },
        ChromeRootCertConstraints {
            sct_all_after: Some(t1),
            ..Default::default()
        },
    ]);
    let (error, _) = t.verify_with(&chain, K_HOSTNAME, b"", K_SCT_LIST, 0);
    assert_eq!(error, OK);
    assert_eq!(t.ct_verifier.calls.borrow().len(), 1);
}

#[test]
fn chrome_root_store_constraint_not_enforced_if_anchor_locally_trusted() {
    let (t, _root, chain) = crs_case();
    t.set_mock_chrome_root_constraints(versions(Some(next_version()), None));
    assert_eq!(
        t.verify(&chain, K_HOSTNAME, 0).0,
        ERR_CERT_AUTHORITY_INVALID
    );
    t.system_trust_store.is_locally_trusted_root.set(true);
    assert_eq!(t.verify(&chain, K_HOSTNAME, 0).0, OK);
}

#[test]
fn chrome_root_store_constraint_not_enforced_if_anchor_additionally_trusted() {
    let (mut t, root, chain) = crs_case();
    t.initialize_verify_proc(
        &create_params(&[root.get_x509_certificate()], &[], &[]),
        None,
    );
    t.set_mock_chrome_root_constraints(versions(Some(next_version()), None));
    assert_eq!(t.verify(&chain, K_HOSTNAME, 0).0, OK);
}

/// UnknownSignatureAlgorithmTLV: an AlgorithmIdentifier whose OID BoringSSL does not know.
const UNKNOWN_SIGNATURE_ALGORITHM_TLV: &[u8] = &[
    0x30, 0x10, 0x06, 0x0c, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09, 0x00,
    0x05, 0x00,
];

/// InvalidSignatureAlgorithmTLV: a SEQUENCE ParseCertificate accepts and ParseSignatureAlgorithm refuses.
const INVALID_SIGNATURE_ALGORITHM_TLV: &[u8] = &[0x30, 0x03, 0x02, 0x01, 0x2a];

/// The signature-algorithm cases: the chain's root is a ScopedTestRoot, and `change` alters one builder.
fn signature_algorithm_case(
    chain_length: usize,
    which: usize,
    change: impl FnOnce(&CertBuilder),
) -> (NetError, CertStatus) {
    let builders = CertBuilder::create_simple_chain(chain_length, NOW);
    change(&builders[which]);
    let t = CertVerifyProcBuiltinTest::new();
    t.scoped_test_root(&builders[chain_length - 1].get_x509_certificate());
    let chain = builders[0].get_x509_certificate_chain();
    assert_eq!(chain.intermediate_buffers().len(), chain_length - 2);
    let (error, verify_result) = t.verify(&chain, K_HOSTNAME, 0);
    (error, verify_result.cert_status)
}

#[test]
fn unknown_signature_algorithm_target() {
    let (error, status) = signature_algorithm_case(3, 0, |b| {
        b.set_signature_algorithm_tlv(UNKNOWN_SIGNATURE_ALGORITHM_TLV)
    });
    assert_ne!(status & CERT_STATUS_INVALID, 0);
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn unparsable_mismatched_tbs_signature_algorithm_target() {
    let (error, status) = signature_algorithm_case(2, 0, |b| {
        b.set_tbs_signature_algorithm_tlv(INVALID_SIGNATURE_ALGORITHM_TLV)
    });
    assert_ne!(status & CERT_STATUS_INVALID, 0);
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn unknown_signature_algorithm_intermediate() {
    let (error, status) = signature_algorithm_case(3, 1, |b| {
        b.set_signature_algorithm_tlv(UNKNOWN_SIGNATURE_ALGORITHM_TLV)
    });
    assert_ne!(status & CERT_STATUS_INVALID, 0);
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn unparsable_mismatched_tbs_signature_algorithm_intermediate() {
    let (error, status) = signature_algorithm_case(3, 1, |b| {
        b.set_tbs_signature_algorithm_tlv(INVALID_SIGNATURE_ALGORITHM_TLV)
    });
    assert_ne!(status & CERT_STATUS_INVALID, 0);
    assert_eq!(error, ERR_CERT_INVALID);
}

#[test]
fn unknown_signature_algorithm_root() {
    // A trusted root's own signature is not verified.
    let (error, _) = signature_algorithm_case(3, 2, |b| {
        b.set_signature_algorithm_tlv(UNKNOWN_SIGNATURE_ALGORITHM_TLV)
    });
    assert_eq!(error, OK);
}

#[test]
fn unparsable_mismatched_tbs_signature_algorithm_root() {
    let (error, _) = signature_algorithm_case(3, 2, |b| {
        b.set_tbs_signature_algorithm_tlv(INVALID_SIGNATURE_ALGORITHM_TLV)
    });
    assert_eq!(error, OK);
}

/// CertVerifyProcBuiltinSelfSignedTest's disabled instance: CreateSelfSigned and CreateSelfSignedIPSubject.
fn self_signed(dns_name: Option<&str>, ip: Option<&[u8]>) -> Arc<X509Certificate> {
    let builders = CertBuilder::create_simple_chain(1, NOW);
    builders[0].set_validity(NOW - days(1), NOW + days(1));
    match (dns_name, ip) {
        (Some(name), None) => builders[0].set_subject_alt_name(name),
        (None, Some(ip)) => builders[0].set_subject_alt_names(&[], &[ip]),
        _ => unreachable!("one name"),
    }
    builders[0].get_x509_certificate()
}

fn assert_not_self_signed_local(result: (NetError, CertVerifyResult)) {
    let (error, verify_result) = result;
    assert_eq!(
        verify_result.cert_status & CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK,
        0
    );
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
}

#[test]
fn self_signed_cert_on_local_network_hostname() {
    let t = CertVerifyProcBuiltinTest::new();
    assert_not_self_signed_local(t.verify(
        &self_signed(Some("testurl.local"), None),
        "testurl.local",
        0,
    ));
}

#[test]
fn self_signed_cert_on_local_network_ip() {
    let t = CertVerifyProcBuiltinTest::new();
    assert_not_self_signed_local(t.verify(
        &self_signed(None, Some(&[192, 168, 0, 1])),
        "192.168.0.1",
        0,
    ));
}

#[test]
fn self_signed_cert_on_local_network_ipv6() {
    let t = CertVerifyProcBuiltinTest::new();
    let mut fc00 = [0u8; 16];
    fc00[0] = 0xfc;
    assert_not_self_signed_local(t.verify(
        &self_signed(None, Some(&fc00)),
        "fc00:0:0:0:0:0:0:0",
        0,
    ));
}

#[test]
fn non_self_signed_cert_on_local_network() {
    let t = CertVerifyProcBuiltinTest::new();
    let builders = CertBuilder::create_simple_chain(2, NOW);
    builders[0].set_validity(NOW - days(2), NOW - days(2));
    builders[0].set_subject_alt_name("testurl.local");
    assert_not_self_signed_local(t.verify(
        &builders[0].get_x509_certificate_chain(),
        "testurl.local",
        0,
    ));
}

#[test]
fn self_signed_cert_not_local_network_hostname() {
    let t = CertVerifyProcBuiltinTest::new();
    assert_not_self_signed_local(t.verify(
        &self_signed(Some("www.example.com"), None),
        "www.example.com",
        0,
    ));
}

#[test]
fn self_signed_cert_not_local_network_ip() {
    let t = CertVerifyProcBuiltinTest::new();
    assert_not_self_signed_local(t.verify(&self_signed(None, Some(&[8, 8, 8, 8])), "8.8.8.8", 0));
}

#[test]
fn self_signed_cert_not_local_network_ipv6() {
    let t = CertVerifyProcBuiltinTest::new();
    let ip = [
        0x20, 0x01, 0x48, 0x60, 0x48, 0x60, 0, 0, 0, 0, 0, 0, 0, 0, 0x88, 0x88,
    ];
    assert_not_self_signed_local(t.verify(
        &self_signed(None, Some(&ip)),
        "2001:4860:4860::8888",
        0,
    ));
}

#[test]
fn self_signed_cert_on_local_network_hostname_name_mismatch_takes_precedence() {
    let t = CertVerifyProcBuiltinTest::new();
    assert_not_self_signed_local(t.verify(
        &self_signed(Some("nottesturl.local"), None),
        "testurl.local",
        0,
    ));
}

#[test]
fn iteration_limit() {
    // A chain the path builder explores many paths of: two versions of each intermediate.
    let builders = CertBuilder::create_simple_chain(6, NOW);
    let (not_before, not_after) = (NOW - days(1), NOW + days(1));
    for builder in &builders {
        builder.set_validity(not_before, not_after);
    }
    let mut intermediates = Vec::new();
    for builder in &builders[1..] {
        intermediates.push(builder.get_cert_buffer());
        builder.set_validity(not_before, not_after + TimeDelta::from_seconds(1));
        intermediates.push(builder.get_cert_buffer());
    }
    // Those paths all end in an untrusted root; a separate valid chain is explored last, past the limit.
    let root_ok = CertBuilder::from_cert(&builders[2].get_cert_buffer(), None);
    let intermediate_ok =
        CertBuilder::from_cert(&builders[1].get_cert_buffer(), Some(root_ok.clone()));
    // A template keeps neither the subject, the SKI nor the key.
    intermediate_ok.set_subject_tlv(&builders[1].get_subject());
    intermediate_ok.set_key(builders[1].get_key());
    intermediate_ok.set_subject_key_identifier(&builders[1].get_subject_key_identifier());
    // Older than the invalid ones, so explored last.
    intermediate_ok.set_validity(
        not_before - TimeDelta::from_seconds(10),
        not_after - TimeDelta::from_seconds(10),
    );
    intermediates.push(intermediate_ok.get_cert_buffer());

    let t = CertVerifyProcBuiltinTest::new();
    t.scoped_test_root(&root_ok.get_x509_certificate());
    let chain = X509Certificate::create_from_buffer(builders[0].get_cert_buffer(), intermediates)
        .expect("a built certificate parses");
    let (error, verify_result) = t.verify(&chain, K_HOSTNAME, 0);
    // The path builder gives up before it reaches the valid path.
    assert_ne!(verify_result.cert_status & CERT_STATUS_AUTHORITY_INVALID, 0);
    assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
}
