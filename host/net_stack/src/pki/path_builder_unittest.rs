//! BoringSSL pki/path_builder_unittest.cc at b780f192, case for case: PathBuilderMultiRootTest,
//! PathBuilderKeyRolloverTest, PathBuilderDistrustTest, PathBuilderCheckPathAfterVerificationTest,
//! PathBuilderMTCPlants04Test and PathBuilderPrioritizationTest. Each test reads its certificates from pki/testdata/path_builder_unittest.
//!
//! BoringSSL's delegates derive from SimplePathBuilderDelegate and override single methods; here one
//! TestPathBuilderDelegate wraps it with the overrides as fields. Its deadline flag is shared, since
//! TestDeadline's issuer source sets it while the builder holds the delegate.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;

use super::cert_error_id::CertErrorId;
use super::cert_errors::{CertErrors, Severity};
use super::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest, GetNextResult};
use super::cert_issuer_source_static::CertIssuerSourceStatic;
use super::certificate_policies::ANY_POLICY_OID;
use super::common_cert_errors as cert_errors;
use super::merkle_tree::{Subtree, TreeHash};
use super::mock_signature_verify_cache::MockSignatureVerifyCache;
use super::parse_certificate::ParseCertificateOptions;
use super::parse_values::GeneralizedTime;
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::path_builder::{
    CertPathBuilder, CertPathBuilderDelegate, CertPathBuilderResult, CertPathBuilderResultPath,
};
use super::signature_algorithm::SignatureAlgorithm;
use super::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use super::test_helpers::{
    VerifyCertChainTest, read_cert_from_file, read_test_data_from_pem_file,
    read_verify_cert_chain_test_from_file, required,
};
use super::trust_store::{
    LogTrustedSubtrees, MtcAnchor, MtcSpecVersion, TrustStore, TrustedSubtree,
};
use super::trust_store_collection::TrustStoreCollection;
use super::trust_store_in_memory::TrustStoreInMemory;
use super::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
    MtcCosigner, VerifyCertificateChainDelegate,
};
use super::verify_error::StatusCode;
use super::verify_signed_data::{PublicKey, SignatureVerifyCache};
use crate::ssl::bytestring::{CBS_ASN1_BITSTRING, CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbb};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// CheckPathAfterVerification's override, given the path.
type CheckPath = Box<dyn FnMut(&mut CertPathBuilderResultPath)>;

/// GetMTCCosigner's override, given the cosigner ID.
type GetMtcCosigner = Box<dyn FnMut(&[u8]) -> Option<MtcCosigner>>;

/// IsCosignatureVerificationResultAcceptable's override, given the anchor and the valid additional cosigners.
type CosignatureResult = Box<dyn FnMut(&MtcAnchor, Vec<Vec<u8>>) -> bool>;

/// TestPathBuilderDelegate, and with `check_path` set the CertPathBuilderDelegateBase subclasses that override
/// CheckPathAfterVerification. Every call of it is counted, for MockPathBuilderDelegate's expectations. The MTC
/// delegates override the two cosigner questions.
struct TestPathBuilderDelegate {
    simple: SimplePathBuilderDelegate,
    deadline_is_expired: Rc<Cell<bool>>,
    use_signature_cache: bool,
    allow_precertificate: bool,
    cache: MockSignatureVerifyCache,
    check_path: Option<CheckPath>,
    check_path_calls: usize,
    get_mtc_cosigner: Option<GetMtcCosigner>,
    cosignature_result: Option<CosignatureResult>,
}

impl TestPathBuilderDelegate {
    fn new(min_rsa_modulus_length_bits: usize, digest_policy: DigestPolicy) -> Self {
        Self {
            simple: SimplePathBuilderDelegate::new(min_rsa_modulus_length_bits, digest_policy),
            deadline_is_expired: Rc::new(Cell::new(false)),
            use_signature_cache: false,
            allow_precertificate: false,
            cache: MockSignatureVerifyCache::default(),
            check_path: None,
            check_path_calls: 0,
            get_mtc_cosigner: None,
            cosignature_result: None,
        }
    }

    /// CertPathBuilderDelegateBase and MockPathBuilderDelegate: 1024 bits, SHA-1 allowed.
    fn base() -> Self {
        Self::new(1024, DigestPolicy::WeakAllowSha1)
    }

    fn set_deadline_expired_for_testing(&self, deadline_is_expired: bool) {
        self.deadline_is_expired.set(deadline_is_expired);
    }
}

impl VerifyCertificateChainDelegate for TestPathBuilderDelegate {
    fn is_signature_algorithm_acceptable(
        &mut self,
        signature_algorithm: SignatureAlgorithm,
        errors: &mut CertErrors,
    ) -> bool {
        self.simple
            .is_signature_algorithm_acceptable(signature_algorithm, errors)
    }

    fn is_public_key_acceptable(
        &mut self,
        public_key: &PublicKey,
        errors: &mut CertErrors,
    ) -> bool {
        self.simple.is_public_key_acceptable(public_key, errors)
    }

    fn get_verify_cache(&mut self) -> Option<&mut dyn SignatureVerifyCache> {
        if self.use_signature_cache {
            Some(&mut self.cache)
        } else {
            None
        }
    }

    fn accept_pre_certificates(&mut self) -> bool {
        self.allow_precertificate
    }

    fn get_mtc_cosigner(&mut self, cosigner_id: &[u8]) -> Option<MtcCosigner> {
        match &mut self.get_mtc_cosigner {
            Some(get_mtc_cosigner) => get_mtc_cosigner(cosigner_id),
            None => self.simple.get_mtc_cosigner(cosigner_id),
        }
    }

    fn is_cosignature_verification_result_acceptable(
        &mut self,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: Vec<Vec<u8>>,
    ) -> bool {
        match &mut self.cosignature_result {
            Some(cosignature_result) => cosignature_result(mtc_anchor, valid_additional_cosigners),
            None => self.simple.is_cosignature_verification_result_acceptable(
                mtc_anchor,
                valid_additional_cosigners,
            ),
        }
    }

    fn is_debug_log_enabled(&mut self) -> bool {
        self.simple.is_debug_log_enabled()
    }

    fn debug_log(&mut self, msg: &str) {
        self.simple.debug_log(msg);
    }
}

impl CertPathBuilderDelegate for TestPathBuilderDelegate {
    fn check_path_after_verification(
        &mut self,
        _path_builder: &CertPathBuilder<'_>,
        path: &mut CertPathBuilderResultPath,
    ) {
        self.check_path_calls += 1;
        if let Some(check_path) = &mut self.check_path {
            check_path(path);
        }
    }

    fn is_deadline_expired(&mut self) -> bool {
        self.deadline_is_expired.get()
    }
}

/// AsyncCertIssuerSourceStatic::StaticAsyncRequest: one issuer per get_next. `pending_polls` is this port's
/// own: it answers Pending that many times first, as a request waiting on a fetch does.
struct StaticAsyncRequest {
    issuers: std::vec::IntoIter<Arc<ParsedCertificate>>,
    pending_polls: usize,
}

impl CertIssuerSourceRequest for StaticAsyncRequest {
    fn get_next(&mut self, out_certs: &mut ParsedCertificateList) -> GetNextResult {
        if self.pending_polls > 0 {
            self.pending_polls -= 1;
            return GetNextResult::Pending;
        }
        out_certs.extend(self.issuers.next());
        GetNextResult::Ready
    }
}

/// AsyncCertIssuerSourceStatic: answers every lookup asynchronously.
#[derive(Default)]
struct AsyncCertIssuerSourceStatic {
    static_cert_issuer_source: CertIssuerSourceStatic,
    num_async_gets: usize,
    async_get_callback: Option<Box<dyn FnMut()>>,
    pending_polls: usize,
}

impl AsyncCertIssuerSourceStatic {
    fn add_cert(&mut self, cert: Arc<ParsedCertificate>) {
        self.static_cert_issuer_source.add_cert(cert);
    }
}

impl CertIssuerSource for AsyncCertIssuerSourceStatic {
    fn sync_get_issuers_of(
        &mut self,
        _cert: &ParsedCertificate,
        _issuers: &mut ParsedCertificateList,
    ) {
    }

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        self.num_async_gets += 1;
        let mut issuers = ParsedCertificateList::new();
        self.static_cert_issuer_source
            .sync_get_issuers_of(cert, &mut issuers);
        let request = StaticAsyncRequest {
            issuers: issuers.into_iter(),
            pending_polls: self.pending_polls,
        };
        if let Some(callback) = &mut self.async_get_callback {
            callback();
        }
        Some(Box::new(request))
    }
}

/// ReadTestCert: the CERTIFICATE block of path_builder_unittest/`file_name`, parsed.
fn read_test_cert(file_name: &str) -> Arc<ParsedCertificate> {
    let blocks = read_test_data_from_pem_file(
        &format!("testdata/path_builder_unittest/{file_name}"),
        &[required("CERTIFICATE")],
    );
    let mut errors = CertErrors::new();
    ParsedCertificate::create(
        Arc::from(blocks["CERTIFICATE"].as_slice()),
        &ParseCertificateOptions::default(),
        &mut errors,
    )
    .unwrap_or_else(|| {
        panic!(
            "ParseCertificate::Create() failed:\n{}",
            errors.to_debug_string()
        )
    })
}

/// Run, for sources that never wait.
fn run(path_builder: &mut CertPathBuilder<'_>) -> CertPathBuilderResult {
    match path_builder.run() {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("no source here waits"),
    }
}

fn certs_eq(actual: &ParsedCertificateList, expected: &[&Arc<ParsedCertificate>]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!(Arc::ptr_eq(a, e), "path certificate {i} differs");
    }
}

fn assert_code(result: &CertPathBuilderResult, code: StatusCode) {
    let error = result.get_best_path_verify_error();
    assert_eq!(error.code(), code, "{}", error.diagnostic_string());
}

/// PathBuilderMultiRootTest's fixture.
struct MultiRoot {
    a_by_b: Arc<ParsedCertificate>,
    b_by_c: Arc<ParsedCertificate>,
    b_by_f: Arc<ParsedCertificate>,
    c_by_d: Arc<ParsedCertificate>,
    c_by_e: Arc<ParsedCertificate>,
    d_by_d: Arc<ParsedCertificate>,
    e_by_e: Arc<ParsedCertificate>,
    f_by_e: Arc<ParsedCertificate>,
    delegate: TestPathBuilderDelegate,
    time: GeneralizedTime,
}

impl MultiRoot {
    fn set_up() -> Self {
        Self {
            a_by_b: read_test_cert("multi-root-A-by-B.pem"),
            b_by_c: read_test_cert("multi-root-B-by-C.pem"),
            b_by_f: read_test_cert("multi-root-B-by-F.pem"),
            c_by_d: read_test_cert("multi-root-C-by-D.pem"),
            c_by_e: read_test_cert("multi-root-C-by-E.pem"),
            d_by_d: read_test_cert("multi-root-D-by-D.pem"),
            e_by_e: read_test_cert("multi-root-E-by-E.pem"),
            f_by_e: read_test_cert("multi-root-F-by-E.pem"),
            delegate: TestPathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
            time: GeneralizedTime {
                year: 2017,
                month: 3,
                day: 1,
                hours: 0,
                minutes: 0,
                seconds: 0,
            },
        }
    }
}

/// A builder with the fixtures' policy inputs: any policy, every initial flag false, any EKU.
fn builder<'a>(
    target: &Arc<ParsedCertificate>,
    trust_store: &'a mut dyn TrustStore,
    delegate: &'a mut dyn CertPathBuilderDelegate,
    time: GeneralizedTime,
) -> CertPathBuilder<'a> {
    CertPathBuilder::new(
        target.clone(),
        Box::new(trust_store),
        Box::new(delegate),
        time,
        KeyPurpose::AnyEku,
        InitialExplicitPolicy::False,
        &BTreeSet::from([ANY_POLICY_OID]),
        InitialPolicyMappingInhibit::False,
        InitialAnyPolicyInhibit::False,
    )
}

/// The target has a trust anchor's name and key but another anchor signed it: the path ends at that signer.
#[test]
fn target_has_name_and_spki_of_trust_anchor() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.a_by_b.clone());
    trust_store.add_trust_anchor(t.b_by_f.clone());
    let result = run(&mut builder(
        &t.a_by_b,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(result.has_valid_path());
    assert_code(&result, StatusCode::PathVerified);
    certs_eq(
        &result.get_best_valid_path().unwrap().certs,
        &[&t.a_by_b, &t.b_by_f],
    );
}

/// The target's name is an anchor's, but no anchor issued it.
#[test]
fn target_with_same_name_as_trust_anchor_fails() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.a_by_b.clone());
    let result = run(&mut builder(
        &t.a_by_b,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(!result.has_valid_path());
    assert_eq!(1, result.max_depth_seen);
    assert_code(&result, StatusCode::PathNotFound);
}

/// An anchor also supplied as an intermediate does not make the builder try paths through it.
#[test]
fn self_signed_trust_anchor_supplemental_cert() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.d_by_d.clone());
    sync_certs.add_cert(t.c_by_d.clone());
    let expired_time = GeneralizedTime {
        year: 2016,
        month: 1,
        day: 1,
        hours: 0,
        minutes: 0,
        seconds: 0,
    };
    let mut path_builder = builder(&t.b_by_c, &mut trust_store, &mut t.delegate, expired_time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_eq!(1, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.b_by_c, &t.c_by_d, &t.d_by_d]);
    assert_code(&result, StatusCode::CertificateNotYetValid);
}

/// A self-signed target that is an anchor is taken as unspecified, and verifies against itself as the anchor.
#[test]
fn target_is_self_signed_trust_anchor() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.e_by_e.clone());
    trust_store.add_trust_anchor(t.f_by_e.clone());
    let result = run(&mut builder(
        &t.e_by_e,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(result.has_valid_path());
    certs_eq(
        &result.get_best_valid_path().unwrap().certs,
        &[&t.e_by_e, &t.e_by_e],
    );
    assert_code(&result, StatusCode::PathVerified);
}

#[test]
fn target_directly_signed_by_trust_anchor() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.b_by_f.clone());
    let result = run(&mut builder(
        &t.a_by_b,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(result.has_valid_path());
    certs_eq(
        &result.get_best_valid_path().unwrap().certs,
        &[&t.a_by_b, &t.b_by_f],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// Synchronous sources are asked first; a path they complete makes no asynchronous request.
#[test]
fn tries_sync_first() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.e_by_e.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_f.clone());
    sync_certs.add_cert(t.f_by_e.clone());
    let mut async_certs = AsyncCertIssuerSourceStatic::default();
    async_certs.add_cert(t.b_by_c.clone());
    async_certs.add_cert(t.c_by_e.clone());
    let result = {
        let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        run(&mut path_builder)
    };
    assert!(result.has_valid_path());
    assert_eq!(0, async_certs.num_async_gets);
    assert_code(&result, StatusCode::PathVerified);
}

/// Asynchronous requests are made to every source at once.
#[test]
fn test_async_simultaneous() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.e_by_e.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    sync_certs.add_cert(t.b_by_f.clone());
    let mut async_certs1 = AsyncCertIssuerSourceStatic::default();
    async_certs1.add_cert(t.c_by_e.clone());
    let mut async_certs2 = AsyncCertIssuerSourceStatic::default();
    async_certs2.add_cert(t.f_by_e.clone());
    let result = {
        let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut async_certs1));
        path_builder.add_cert_issuer_source(Box::new(&mut async_certs2));
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        run(&mut path_builder)
    };
    assert!(result.has_valid_path());
    assert_eq!(1, async_certs1.num_async_gets);
    assert_eq!(1, async_certs2.num_async_gets);
    assert_code(&result, StatusCode::PathVerified);
}

/// The shortest path is not required: the first one found that verifies is taken.
#[test]
fn test_long_chain() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    trust_store.add_trust_anchor(t.c_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    sync_certs.add_cert(t.c_by_d.clone());
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_eq!(3, result.get_best_valid_path().unwrap().certs.len());
    assert_code(&result, StatusCode::PathVerified);
}

/// TestBacktracking's setup: B(F) and F(E) synchronous, B(C) and C(D) asynchronous, D(D) trusted.
fn backtracking(t: &mut MultiRoot, pending_polls: usize) -> (CertPathBuilderResult, usize) {
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_f.clone());
    sync_certs.add_cert(t.f_by_e.clone());
    let mut async_certs = AsyncCertIssuerSourceStatic {
        pending_polls,
        ..Default::default()
    };
    async_certs.add_cert(t.b_by_c.clone());
    async_certs.add_cert(t.c_by_d.clone());
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
    let mut suspensions = 0;
    loop {
        match path_builder.run() {
            Poll::Ready(result) => return (result, suspensions),
            Poll::Pending => suspensions += 1,
        }
    }
}

/// The synchronous path A(B) <- B(F) <- F(E) fails, and the builder backtracks to the asynchronous one.
#[test]
fn test_backtracking() {
    let mut t = MultiRoot::set_up();
    let (result, suspensions) = backtracking(&mut t, 0);
    assert_eq!(0, suspensions);
    assert!(result.has_valid_path());
    assert_eq!(2, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_f, &t.f_by_e]);
    assert_eq!(1, result.best_result_index);
    assert!(result.paths[1].is_valid());
    certs_eq(
        &result.get_best_valid_path().unwrap().certs,
        &[&t.a_by_b, &t.b_by_c, &t.c_by_d, &t.d_by_d],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// This port's own: where BoringSSL's GetNext blocks, a pending request suspends run, and resuming gives the
/// same paths and the same iteration count, each lookup counted once.
#[test]
fn suspends_at_a_pending_request_and_resumes() {
    let mut t = MultiRoot::set_up();
    let (blocking, _) = backtracking(&mut t, 0);
    let (suspended, suspensions) = backtracking(&mut t, 3);
    // Four requests, for the issuers of F(E), B(F), A(B) and B(C) in that order, each pending three times.
    assert_eq!(12, suspensions);
    assert_eq!(blocking.iteration_count, suspended.iteration_count);
    assert_eq!(blocking.best_result_index, suspended.best_result_index);
    assert_eq!(blocking.paths.len(), suspended.paths.len());
    for (a, b) in blocking.paths.iter().zip(&suspended.paths) {
        let b_certs: Vec<&Arc<ParsedCertificate>> = b.certs.iter().collect();
        certs_eq(&a.certs, &b_certs);
        assert_eq!(
            a.errors.to_debug_string(&a.certs),
            b.errors.to_debug_string(&b.certs)
        );
    }
}

/// Only a partial path, which reached no anchor, is returned.
#[test]
fn test_only_partial_path_result() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_f.clone());
    sync_certs.add_cert(t.f_by_e.clone());
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_eq!(1, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_f, &t.f_by_e]);
    assert_code(&result, StatusCode::PathNotFound);
}

/// Two partial paths: the first stays the best.
#[test]
fn test_two_partial_path_results() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_f.clone());
    sync_certs.add_cert(t.f_by_e.clone());
    let mut async_certs = AsyncCertIssuerSourceStatic::default();
    async_certs.add_cert(t.b_by_c.clone());
    async_certs.add_cert(t.c_by_d.clone());
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_eq!(0, result.best_result_index);
    assert_eq!(2, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_f, &t.f_by_e]);
    assert!(!result.paths[1].is_valid());
    certs_eq(&result.paths[1].certs, &[&t.a_by_b, &t.b_by_c, &t.c_by_d]);
    assert_code(&result, StatusCode::PathNotFound);
}

/// A path ending in a distrusted root is preferred, as the best, over a partial one.
#[test]
fn test_distrusted_path_preferred_over_partial_path() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_distrusted_certificate_for_test(t.d_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_f.clone());
    sync_certs.add_cert(t.f_by_e.clone());
    let mut async_certs = AsyncCertIssuerSourceStatic::default();
    async_certs.add_cert(t.b_by_c.clone());
    async_certs.add_cert(t.c_by_d.clone());
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_eq!(2, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_f, &t.f_by_e]);
    assert_eq!(1, result.best_result_index);
    assert!(!result.paths[1].is_valid());
    certs_eq(
        &result.get_best_path_possibly_invalid().unwrap().certs,
        &[&t.a_by_b, &t.b_by_c, &t.c_by_d, &t.d_by_d],
    );
    assert_code(&result, StatusCode::PathNotFound);
}

/// Whichever order the source returns the issuers in, building succeeds.
#[test]
fn test_cert_issuer_ordering() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    for reverse_order in [false, true] {
        let mut certs = vec![
            t.b_by_c.clone(),
            t.b_by_f.clone(),
            t.f_by_e.clone(),
            t.c_by_d.clone(),
            t.c_by_e.clone(),
        ];
        if reverse_order {
            certs.reverse();
        }
        let mut sync_certs = CertIssuerSourceStatic::new();
        for cert in certs {
            sync_certs.add_cert(cert);
        }
        let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        let result = run(&mut path_builder);
        assert!(result.has_valid_path(), "{reverse_order}");
        certs_eq(
            &result.get_best_valid_path().unwrap().certs,
            &[&t.a_by_b, &t.b_by_c, &t.c_by_d, &t.d_by_d],
        );
        assert_code(&result, StatusCode::PathVerified);
    }
}

#[test]
fn test_iteration_limit() {
    let t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    sync_certs.add_cert(t.c_by_d.clone());
    for insufficient_limit in [true, false] {
        // StrictMock<MockPathBuilderDelegate>: CheckPathAfterVerification is called once, whether or not the
        // limit is reached.
        let mut mock_delegate = TestPathBuilderDelegate::base();
        let result = {
            let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut mock_delegate, t.time);
            path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
            // One is too few to build this path; five is enough.
            path_builder.set_iteration_limit(if insufficient_limit { 1 } else { 5 });
            run(&mut path_builder)
        };
        assert_eq!(1, mock_delegate.check_path_calls);
        assert_eq!(!insufficient_limit, result.has_valid_path());
        assert_eq!(insufficient_limit, result.exceeded_iteration_limit);
        if insufficient_limit {
            assert_eq!(2, result.iteration_count);
            assert_code(&result, StatusCode::PathIterationCountExceeded);
        } else {
            assert_eq!(3, result.iteration_count);
            assert_code(&result, StatusCode::PathVerified);
        }
    }
}

#[test]
fn test_trivial_deadline() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.c_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    for insufficient_limit in [true, false] {
        t.delegate
            .set_deadline_expired_for_testing(insufficient_limit);
        let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        let result = run(&mut path_builder);
        drop(path_builder);
        assert_eq!(!insufficient_limit, result.has_valid_path());
        assert_eq!(insufficient_limit, result.exceeded_deadline);
        assert_eq!(t.delegate.is_deadline_expired(), insufficient_limit);
        assert_eq!(1, result.paths.len());
        if insufficient_limit {
            assert!(!result.paths[0].is_valid());
            certs_eq(&result.paths[0].certs, &[&t.a_by_b]);
            assert!(
                result.paths[0]
                    .errors
                    .contains_error(&cert_errors::DEADLINE_EXCEEDED)
            );
        } else {
            assert!(result.paths[0].is_valid());
            certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_c, &t.c_by_d]);
        }
    }
}

#[test]
fn test_verify_cache() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.c_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    assert!(t.delegate.get_verify_cache().is_none());
    t.delegate.use_signature_cache = true;
    assert!(t.delegate.get_verify_cache().is_some());
    t.delegate.use_signature_cache = false;
    assert!(t.delegate.get_verify_cache().is_none());
    t.delegate.use_signature_cache = true;
    assert!(t.delegate.get_verify_cache().is_some());
    for i in 0..3 {
        let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        let result = run(&mut path_builder);
        drop(path_builder);
        assert_eq!(1, result.paths.len());
        assert!(result.paths[0].is_valid());
        certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_c, &t.c_by_d]);
        // Two signatures per path: two misses and stores the first time, two hits each time after.
        assert_eq!(t.delegate.cache.counts(), (i * 2, 2, 2), "{i}");
        assert_code(&result, StatusCode::PathVerified);
    }
}

/// The asynchronous source expires the deadline when asked; its results are already available, so the deadline
/// is next checked with C(D) on the path.
#[test]
fn test_deadline() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    let mut async_certs = AsyncCertIssuerSourceStatic::default();
    async_certs.add_cert(t.c_by_d.clone());
    let deadline = t.delegate.deadline_is_expired.clone();
    async_certs.async_get_callback = Some(Box::new(move || deadline.set(true)));
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
    let result = run(&mut path_builder);
    drop(path_builder);
    assert!(!result.has_valid_path());
    assert!(result.exceeded_deadline);
    assert!(t.delegate.is_deadline_expired());
    assert_eq!(1, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.a_by_b, &t.b_by_c, &t.c_by_d]);
    assert!(
        result.paths[0]
            .errors
            .contains_error(&cert_errors::DEADLINE_EXCEEDED)
    );
    assert_code(&result, StatusCode::PathDeadlineExceeded);
}

#[test]
fn test_depth_limit() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.d_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    sync_certs.add_cert(t.c_by_d.clone());
    for insufficient_limit in [true, false] {
        let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        // Two is too shallow for this path; five is enough.
        path_builder.set_depth_limit(if insufficient_limit { 2 } else { 5 });
        let result = run(&mut path_builder);
        assert_eq!(!insufficient_limit, result.has_valid_path());
        assert_eq!(
            insufficient_limit,
            result.any_path_contains_error(&cert_errors::DEPTH_LIMIT_EXCEEDED)
        );
        if insufficient_limit {
            assert_eq!(2, result.max_depth_seen);
            assert_code(&result, StatusCode::PathDepthLimitReached);
        } else {
            assert_eq!(4, result.max_depth_seen);
            assert_code(&result, StatusCode::PathVerified);
        }
    }
}

/// The builder explores the four-certificate path first; a depth limit of three makes it backtrack to the
/// three-certificate one.
#[test]
fn test_depth_limit_multiple_paths() {
    let mut t = MultiRoot::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.e_by_e.clone());
    trust_store.add_trust_anchor(t.c_by_d.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.b_by_c.clone());
    sync_certs.add_cert(t.b_by_f.clone());
    sync_certs.add_cert(t.f_by_e.clone());
    let mut path_builder = builder(&t.a_by_b, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.set_depth_limit(3);
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert!(result.any_path_contains_error(&cert_errors::DEPTH_LIMIT_EXCEEDED));
    assert_eq!(result.paths.len(), 2);
    let truncated_path = &result.paths[0];
    assert!(!truncated_path.is_valid());
    assert!(
        truncated_path
            .errors
            .contains_error(&cert_errors::DEPTH_LIMIT_EXCEEDED)
    );
    certs_eq(&truncated_path.certs, &[&t.a_by_b, &t.b_by_f, &t.f_by_e]);
    let valid_path = &result.paths[1];
    assert!(valid_path.is_valid());
    assert!(
        !valid_path
            .errors
            .contains_error(&cert_errors::DEPTH_LIMIT_EXCEEDED)
    );
    certs_eq(&valid_path.certs, &[&t.a_by_b, &t.b_by_c, &t.c_by_d]);
    assert_code(&result, StatusCode::PathVerified);
}

/// A precertificate is refused unless the delegate accepts them.
#[test]
fn test_pre_certificate() {
    let mut t = MultiRoot::set_up();
    let test_dir = "testdata/path_builder_unittest/precertificate/";
    let root1 = read_cert_from_file(&format!("{test_dir}root.pem")).expect("one certificate");
    let target =
        read_cert_from_file(&format!("{test_dir}precertificate.pem")).expect("one certificate");
    let precert_time = GeneralizedTime {
        year: 2023,
        month: 10,
        day: 1,
        hours: 0,
        minutes: 0,
        seconds: 0,
    };
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(root1);
    assert!(!t.delegate.accept_pre_certificates());
    let result = run(&mut builder(
        &target,
        &mut trust_store,
        &mut t.delegate,
        precert_time,
    ));
    assert_eq!(1, result.paths.len());
    assert!(
        !result.paths[0].is_valid(),
        "{}",
        result.paths[0]
            .errors
            .to_debug_string(&result.paths[0].certs)
    );
    assert_code(&result, StatusCode::CertificateInvalid);

    t.delegate.allow_precertificate = true;
    assert!(t.delegate.accept_pre_certificates());
    let result2 = run(&mut builder(
        &target,
        &mut trust_store,
        &mut t.delegate,
        precert_time,
    ));
    assert_eq!(1, result2.paths.len());
    assert!(
        result2.paths[0].is_valid(),
        "{}",
        result2.paths[0]
            .errors
            .to_debug_string(&result2.paths[0].certs)
    );
    assert_code(&result2, StatusCode::PathVerified);
}

/// PathBuilderKeyRolloverTest's fixture, from the key-rollover .test files, at oldchain.test's time.
struct KeyRollover {
    target: Arc<ParsedCertificate>,
    oldintermediate: Arc<ParsedCertificate>,
    newintermediate: Arc<ParsedCertificate>,
    oldroot: Arc<ParsedCertificate>,
    newroot: Arc<ParsedCertificate>,
    newrootrollover: Arc<ParsedCertificate>,
    delegate: TestPathBuilderDelegate,
    time: GeneralizedTime,
}

impl KeyRollover {
    fn set_up() -> Self {
        let old = read_verify_cert_chain_test_from_file(
            "testdata/verify_certificate_chain_unittest/key-rollover/oldchain.test",
        );
        assert_eq!(3, old.chain.len());
        let long = read_verify_cert_chain_test_from_file(
            "testdata/verify_certificate_chain_unittest/key-rollover/longrolloverchain.test",
        );
        assert_eq!(5, long.chain.len());
        Self {
            target: old.chain[0].clone(),
            oldintermediate: old.chain[1].clone(),
            oldroot: old.chain[2].clone(),
            newintermediate: long.chain[1].clone(),
            newroot: long.chain[2].clone(),
            newrootrollover: long.chain[3].clone(),
            // SimplePathBuilderDelegate(1024, kWeakAllowSha1), which TestPathBuilderDelegate is unconfigured.
            delegate: TestPathBuilderDelegate::base(),
            time: old.time,
        }
    }
}

/// Only the old root is trusted; the new intermediate reaches it through the rollover certificate.
#[test]
fn test_rollover_only_old_root_trusted() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.oldroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.newintermediate.clone());
    sync_certs.add_cert(t.newrootrollover.clone());
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_eq!(1, result.paths.len());
    assert_eq!(0, result.best_result_index);
    assert!(result.paths[0].is_valid());
    certs_eq(
        &result.paths[0].certs,
        &[
            &t.target,
            &t.newintermediate,
            &t.newrootrollover,
            &t.oldroot,
        ],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// Both roots trusted: the newer intermediate sorts first and reaches the new root directly.
#[test]
fn test_rollover_both_roots_trusted() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.oldroot.clone());
    trust_store.add_trust_anchor(t.newroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.oldintermediate.clone());
    sync_certs.add_cert(t.newintermediate.clone());
    sync_certs.add_cert(t.newrootrollover.clone());
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_eq!(1, result.paths.len());
    assert!(result.paths[0].is_valid());
    certs_eq(
        &result.paths[0].certs,
        &[&t.target, &t.newintermediate, &t.newroot],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// No anchor matches and there are no sources: a partial path of the target alone.
#[test]
fn test_anchors_no_match_and_no_issuer_sources() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.newroot.clone());
    let result = run(&mut builder(
        &t.target,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(!result.has_valid_path());
    assert_eq!(1, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(&result.paths[0].certs, &[&t.target]);
    assert_code(&result, StatusCode::PathNotFound);
}

/// The loop checker ends each path: newroot and newrootrollover share subject and key, so neither issues the
/// other on a path holding it.
#[test]
fn test_returns_partial_path_ended_by_loop_checker() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.newintermediate.clone());
    sync_certs.add_cert(t.newroot.clone());
    let mut rollover_certs = CertIssuerSourceStatic::new();
    rollover_certs.add_cert(t.newrootrollover.clone());
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.add_cert_issuer_source(Box::new(&mut rollover_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_eq!(2, result.paths.len());
    for (path, root) in result.paths.iter().zip([&t.newroot, &t.newrootrollover]) {
        assert!(!path.is_valid());
        certs_eq(&path.certs, &[&t.target, &t.newintermediate, root]);
        assert!(path.errors.contains_error(&cert_errors::NO_ISSUERS_FOUND));
    }
    assert_code(&result, StatusCode::PathNotFound);
}

/// Two anchors with the old intermediate's issuer name, in two stores of a collection: only one verifies.
#[test]
fn test_multiple_root_matches_only_one_works() {
    let mut t = KeyRollover::set_up();
    let mut trust_store1 = TrustStoreInMemory::new();
    let mut trust_store2 = TrustStoreInMemory::new();
    trust_store1.add_trust_anchor(t.newroot.clone());
    trust_store2.add_trust_anchor(t.oldroot.clone());
    let mut trust_store_collection = TrustStoreCollection::new();
    trust_store_collection.add_trust_store(&mut trust_store1);
    trust_store_collection.add_trust_store(&mut trust_store2);
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.oldintermediate.clone());
    let mut path_builder = builder(
        &t.target,
        &mut trust_store_collection,
        &mut t.delegate,
        t.time,
    );
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_eq!(1, result.paths.len());
    let path = &result.paths[result.best_result_index];
    assert!(path.is_valid());
    certs_eq(&path.certs, &[&t.target, &t.oldintermediate, &t.oldroot]);
    assert_code(&result, StatusCode::PathVerified);
}

/// Two failing paths through the newer certificates come first, then the rollover one verifies.
#[test]
fn test_rollover_long_chain() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.oldroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.newintermediate.clone());
    sync_certs.add_cert(t.newroot.clone());
    let mut async_certs = AsyncCertIssuerSourceStatic::default();
    async_certs.add_cert(t.newrootrollover.clone());
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_eq!(3, result.paths.len());
    assert!(!result.paths[0].is_valid());
    certs_eq(
        &result.paths[0].certs,
        &[&t.target, &t.newintermediate, &t.newroot, &t.oldroot],
    );
    assert!(!result.paths[1].is_valid());
    certs_eq(
        &result.paths[1].certs,
        &[&t.target, &t.newintermediate, &t.oldroot],
    );
    assert_eq!(2, result.best_result_index);
    assert!(result.paths[2].is_valid());
    certs_eq(
        &result.paths[2].certs,
        &[
            &t.target,
            &t.newintermediate,
            &t.newrootrollover,
            &t.oldroot,
        ],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// Checks the explored paths of ExploreAllPathsWithIterationLimit and ExplorePathsWithPathLimit: valid through
/// newroot, invalid to oldroot, valid through oldintermediate, invalid to newroot.
fn check_explored_paths(t: &KeyRollover, result: &CertPathBuilderResult, num_paths: usize) {
    let expected: [(bool, [&Arc<ParsedCertificate>; 3]); 4] = [
        (true, [&t.target, &t.newintermediate, &t.newroot]),
        (false, [&t.target, &t.newintermediate, &t.oldroot]),
        (true, [&t.target, &t.oldintermediate, &t.oldroot]),
        (false, [&t.target, &t.oldintermediate, &t.newroot]),
    ];
    for (path, (valid, certs)) in result.paths.iter().zip(&expected).take(num_paths) {
        assert_eq!(*valid, path.is_valid());
        certs_eq(&path.certs, certs);
        assert_eq!(3, result.max_depth_seen);
    }
}

#[test]
fn explore_all_paths_with_iteration_limit() {
    let mut t = KeyRollover::set_up();
    let expectations: [(u32, usize, Vec<&Arc<ParsedCertificate>>); 8] = [
        (0, 4, vec![]),
        (1, 0, vec![&t.target, &t.newintermediate]),
        (2, 1, vec![&t.target, &t.newintermediate]),
        (3, 2, vec![&t.target, &t.newintermediate]),
        (4, 2, vec![&t.target]),
        (5, 2, vec![&t.target, &t.oldintermediate]),
        (6, 3, vec![&t.target, &t.oldintermediate]),
        (7, 4, vec![&t.target, &t.oldintermediate]),
    ];
    let expectations: Vec<(u32, usize, ParsedCertificateList)> = expectations
        .into_iter()
        .map(|(l, n, p)| (l, n, p.into_iter().cloned().collect()))
        .collect();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.oldroot.clone());
    trust_store.add_trust_anchor(t.newroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.oldintermediate.clone());
    sync_certs.add_cert(t.newintermediate.clone());
    for (iteration_limit, expected_num_paths, partial_path) in &expectations {
        let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        path_builder.set_explore_all_paths(true);
        path_builder.set_iteration_limit(*iteration_limit);
        let result = run(&mut path_builder);
        drop(path_builder);
        assert_eq!(
            *expected_num_paths > 0,
            result.has_valid_path(),
            "{iteration_limit}"
        );
        if *expected_num_paths > 0 {
            assert_code(&result, StatusCode::PathVerified);
        } else {
            assert_code(&result, StatusCode::PathIterationCountExceeded);
        }
        if partial_path.is_empty() {
            assert_eq!(*expected_num_paths, result.paths.len());
        } else {
            assert_eq!(1 + expected_num_paths, result.paths.len());
            let path = result.paths.last().expect("a partial path");
            assert!(!path.is_valid());
            let expected: Vec<&Arc<ParsedCertificate>> = partial_path.iter().collect();
            certs_eq(&path.certs, &expected);
            assert!(
                path.errors
                    .contains_error(&cert_errors::ITERATION_LIMIT_EXCEEDED)
            );
        }
        check_explored_paths(&t, &result, *expected_num_paths);
    }
}

#[test]
fn explore_paths_with_path_limit() {
    let mut t = KeyRollover::set_up();
    // (valid_path_limit, expected_num_paths): no limit builds three valid paths and one partial.
    let expectations = [(0, 4), (1, 1), (2, 3), (3, 4), (4, 4), (5, 4)];
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.oldroot.clone());
    trust_store.add_trust_anchor(t.newroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.oldintermediate.clone());
    sync_certs.add_cert(t.newintermediate.clone());
    for (valid_path_limit, expected_num_paths) in expectations {
        let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
        path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
        path_builder.set_valid_path_limit(valid_path_limit);
        let result = run(&mut path_builder);
        drop(path_builder);
        assert!(result.has_valid_path());
        assert_eq!(expected_num_paths, result.paths.len(), "{valid_path_limit}");
        check_explored_paths(&t, &result, result.paths.len());
        assert_code(&result, StatusCode::PathVerified);
    }
}

/// A target that is itself an anchor is taken as unspecified, and finds no issuer.
#[test]
fn test_end_entity_is_trust_root() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.newintermediate.clone());
    let result = run(&mut builder(
        &t.newintermediate,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(!result.has_valid_path());
    assert_code(&result, StatusCode::PathNotFound);
}

/// newroot as the target, whose name and key the intermediate newrootrollover shares: the loop checker does not
/// stop it, and its signature fails.
#[test]
fn test_end_entity_has_same_name_and_spki_as_intermediate() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.oldroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.newrootrollover.clone());
    let mut path_builder = builder(&t.newroot, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_code(&result, StatusCode::CertificateInvalidSignature);
}

/// newroot as the target with newrootrollover, sharing its name and key, as the anchor.
#[test]
fn test_end_entity_has_same_name_and_spki_as_trust_anchor() {
    let mut t = KeyRollover::set_up();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.newrootrollover.clone());
    let result = run(&mut builder(
        &t.newroot,
        &mut trust_store,
        &mut t.delegate,
        t.time,
    ));
    assert!(result.has_valid_path());
    let best_result = result.get_best_valid_path().expect("a valid path");
    assert!(best_result.is_valid());
    certs_eq(&best_result.certs, &[&t.newroot, &t.newrootrollover]);
    assert_code(&result, StatusCode::PathVerified);
}

/// The same intermediate from two sources, as two objects, is tried once.
#[test]
fn test_duplicate_intermediates() {
    let mut t = KeyRollover::set_up();
    let oldintermediate_dupe = ParsedCertificate::create(
        Arc::from(t.oldintermediate.der_cert()),
        &ParseCertificateOptions::default(),
        &mut CertErrors::new(),
    )
    .expect("parses");
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.newroot.clone());
    let mut sync_certs1 = CertIssuerSourceStatic::new();
    sync_certs1.add_cert(t.oldintermediate.clone());
    let mut sync_certs2 = CertIssuerSourceStatic::new();
    sync_certs2.add_cert(oldintermediate_dupe);
    let mut async_certs = AsyncCertIssuerSourceStatic::default();
    async_certs.add_cert(t.newintermediate.clone());
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs1));
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs2));
    path_builder.add_cert_issuer_source(Box::new(&mut async_certs));
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_eq!(2, result.paths.len());
    let path0 = &result.paths[0];
    assert!(!path0.is_valid());
    assert_eq!(3, path0.certs.len());
    assert!(Arc::ptr_eq(&t.target, &path0.certs[0]));
    assert_eq!(t.oldintermediate.der_cert(), path0.certs[1].der_cert());
    assert!(Arc::ptr_eq(&t.newroot, &path0.certs[2]));
    assert_eq!(1, result.best_result_index);
    assert!(result.paths[1].is_valid());
    certs_eq(
        &result.paths[1].certs,
        &[&t.target, &t.newintermediate, &t.newroot],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// The anchor, also supplied as an intermediate as another object, is not tried again as an intermediate.
#[test]
fn test_duplicate_intermediate_and_root() {
    let mut t = KeyRollover::set_up();
    let newroot_dupe = ParsedCertificate::create(
        Arc::from(t.newroot.der_cert()),
        &ParseCertificateOptions::default(),
        &mut CertErrors::new(),
    )
    .expect("parses");
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.newroot.clone());
    let mut sync_certs = CertIssuerSourceStatic::new();
    sync_certs.add_cert(t.oldintermediate.clone());
    sync_certs.add_cert(newroot_dupe);
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut sync_certs));
    let result = run(&mut path_builder);
    assert!(!result.has_valid_path());
    assert_eq!(1, result.paths.len());
    let path = &result.paths[0];
    assert!(!path.is_valid());
    assert_eq!(3, path.certs.len());
    assert!(Arc::ptr_eq(&t.target, &path.certs[0]));
    assert!(Arc::ptr_eq(&t.oldintermediate, &path.certs[1]));
    assert_eq!(t.newroot.der_cert(), path.certs[2].der_cert());
    assert_code(&result, StatusCode::CertificateInvalidSignature);
}

/// MockCertIssuerSourceRequest under StrictMock: each get_next answers the next scripted batch; a call past the
/// script is unexpected.
struct MockCertIssuerSourceRequest {
    batches: std::vec::IntoIter<Arc<ParsedCertificate>>,
}

impl CertIssuerSourceRequest for MockCertIssuerSourceRequest {
    fn get_next(&mut self, issuers: &mut ParsedCertificateList) -> GetNextResult {
        issuers.push(
            self.batches
                .next()
                .expect("GetNext called past its expectations"),
        );
        GetNextResult::Ready
    }
}

/// MockCertIssuerSource under StrictMock: records each call with its certificate, finds nothing synchronously,
/// and hands its one request to the asynchronous lookup of `request_for`, answering None to any other.
struct MockCertIssuerSource {
    /// Each call with the DER of the certificate it was asked about.
    calls: Vec<(&'static str, Vec<u8>)>,
    request_for: Arc<ParsedCertificate>,
    request: Option<Box<dyn CertIssuerSourceRequest>>,
}

impl CertIssuerSource for MockCertIssuerSource {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        _issuers: &mut ParsedCertificateList,
    ) {
        self.calls
            .push(("SyncGetIssuersOf", cert.der_cert().to_vec()));
    }

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        self.calls
            .push(("AsyncGetIssuersOf", cert.der_cert().to_vec()));
        if std::ptr::eq(cert, &*self.request_for) {
            return Some(
                self.request
                    .take()
                    .expect("one asynchronous lookup of the target"),
            );
        }
        None
    }
}

/// TestMultipleAsyncIssuersFromSingleSource and TestDuplicateAsyncIntermediates: the target's request answers
/// `batches`; the calls the source sees, in order, are those the StrictMock expectations allow, which also
/// shows the builder asks nothing it should not (no asynchronous lookup of newintermediate, whose issuer the
/// trust store answers).
fn multiple_async_batches(t: &mut KeyRollover, batches: Vec<Arc<ParsedCertificate>>) {
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(t.newroot.clone());
    let mut cert_issuer_source = MockCertIssuerSource {
        calls: Vec::new(),
        request_for: t.target.clone(),
        request: Some(Box::new(MockCertIssuerSourceRequest {
            batches: batches.into_iter(),
        })),
    };
    let mut path_builder = builder(&t.target, &mut trust_store, &mut t.delegate, t.time);
    path_builder.add_cert_issuer_source(Box::new(&mut cert_issuer_source));
    let result = run(&mut path_builder);
    drop(path_builder);
    let calls: Vec<(&str, &[u8])> = cert_issuer_source
        .calls
        .iter()
        .map(|(call, der)| (*call, der.as_slice()))
        .collect();
    assert_eq!(
        calls,
        [
            ("SyncGetIssuersOf", t.target.der_cert()),
            ("AsyncGetIssuersOf", t.target.der_cert()),
            ("SyncGetIssuersOf", t.oldintermediate.der_cert()),
            ("AsyncGetIssuersOf", t.oldintermediate.der_cert()),
            ("SyncGetIssuersOf", t.newintermediate.der_cert()),
        ]
    );
    assert!(result.has_valid_path());
    assert_eq!(2, result.paths.len());
    // target <- oldintermediate <- newroot fails: oldroot signed oldintermediate.
    assert!(!result.paths[0].is_valid());
    certs_eq(
        &result.paths[0].certs,
        &[&t.target, &t.oldintermediate, &t.newroot],
    );
    // The last batch gives target <- newintermediate <- newroot.
    assert!(result.paths[1].is_valid());
    certs_eq(
        &result.paths[1].certs,
        &[&t.target, &t.newintermediate, &t.newroot],
    );
    assert_code(&result, StatusCode::PathVerified);
}

/// One source answering in two asynchronous batches.
#[test]
fn test_multiple_async_issuers_from_single_source() {
    let mut t = KeyRollover::set_up();
    let batches = vec![t.oldintermediate.clone(), t.newintermediate.clone()];
    multiple_async_batches(&mut t, batches);
}

/// The same intermediate twice, as another object, from a request: it is tried once.
#[test]
fn test_duplicate_async_intermediates() {
    let mut t = KeyRollover::set_up();
    let oldintermediate_dupe = ParsedCertificate::create(
        Arc::from(t.oldintermediate.der_cert()),
        &ParseCertificateOptions::default(),
        &mut CertErrors::new(),
    )
    .expect("parses");
    let batches = vec![
        t.oldintermediate.clone(),
        oldintermediate_dupe,
        t.newintermediate.clone(),
    ];
    multiple_async_batches(&mut t, batches);
}

/// PathBuilderSimpleChainTest's fixture: target-and-intermediate/main.test.
fn simple_chain() -> VerifyCertChainTest {
    let test = read_verify_cert_chain_test_from_file(
        "testdata/verify_certificate_chain_unittest/target-and-intermediate/main.test",
    );
    assert_eq!(3, test.chain.len());
    test
}

/// RunPathBuilder: the chain's target with its intermediate from a static source, the root trusted unless it is
/// `distrusted_cert`, which is distrusted; `delegate`, or SimplePathBuilderDelegate(1024, kWeakAllowSha1).
fn run_simple_chain(
    test: &VerifyCertChainTest,
    distrusted_cert: Option<&Arc<ParsedCertificate>>,
    delegate: Option<&mut TestPathBuilderDelegate>,
) -> CertPathBuilderResult {
    let root = test.chain.last().expect("three certificates");
    let mut trust_store = TrustStoreInMemory::new();
    if !distrusted_cert.is_some_and(|d| Arc::ptr_eq(d, root)) {
        trust_store.add_trust_anchor(root.clone());
    }
    if let Some(distrusted_cert) = distrusted_cert {
        trust_store.add_distrusted_certificate_for_test(distrusted_cert.clone());
    }
    let mut intermediates = CertIssuerSourceStatic::new();
    intermediates.add_cert(test.chain[1].clone());
    let mut default_delegate = TestPathBuilderDelegate::base();
    let delegate = delegate.unwrap_or(&mut default_delegate);
    let mut path_builder = builder(&test.chain[0], &mut trust_store, delegate, test.time);
    path_builder.add_cert_issuer_source(Box::new(&mut intermediates));
    run(&mut path_builder)
}

/// PathBuilderDistrustTest.TargetIntermediateRoot: building fails when the target, intermediate or root is
/// distrusted, stopping at it. (BoringSSL calls ContainsError(kDistrustedByTrustStore) there without checking
/// the answer; so does this port, which checks only the high-severity error.)
#[test]
fn distrust_target_intermediate_root() {
    let test = simple_chain();
    // Control: nothing distrusted builds the chain read from the file.
    let result = run_simple_chain(&test, None, None);
    assert!(result.has_valid_path());
    let expected: Vec<&Arc<ParsedCertificate>> = test.chain.iter().collect();
    certs_eq(&result.get_best_valid_path().unwrap().certs, &expected);
    for blocked in 0..3 {
        let result = run_simple_chain(&test, Some(&test.chain[blocked]), None);
        assert!(!result.has_valid_path());
        assert!(result.best_result_index < result.paths.len());
        let best_path = &result.paths[result.best_result_index];
        // The chain stops at the blocked certificate.
        certs_eq(&best_path.certs, &expected[..=blocked]);
        assert!(best_path.errors.contains_high_severity_errors());
    }
}

/// PathBuilderCheckPathAfterVerificationTest.NoOpToValidPath: the hook is called once.
#[test]
fn check_path_no_op_to_valid_path() {
    let test = simple_chain();
    let mut delegate = TestPathBuilderDelegate::base();
    let result = run_simple_chain(&test, None, Some(&mut delegate));
    assert_eq!(1, delegate.check_path_calls);
    assert!(result.has_valid_path());
}

static WARNING_FROM_DELEGATE: CertErrorId = CertErrorId::new("Warning from delegate");
static ERROR_FROM_DELEGATE: CertErrorId = CertErrorId::new("Error from delegate");

/// AddWarningPathBuilderDelegate: a warning on certificate 1.
fn add_warning_delegate() -> TestPathBuilderDelegate {
    let mut delegate = TestPathBuilderDelegate::base();
    delegate.check_path = Some(Box::new(|path: &mut CertPathBuilderResultPath| {
        path.errors
            .get_errors_for_cert(1)
            .add_warning(&WARNING_FROM_DELEGATE);
    }));
    delegate
}

#[test]
fn check_path_adds_warning_to_valid_path() {
    let test = simple_chain();
    let mut delegate = add_warning_delegate();
    let result = run_simple_chain(&test, None, Some(&mut delegate));
    assert!(result.has_valid_path());
    let cert1_errors = result
        .get_best_valid_path()
        .unwrap()
        .errors
        .errors_for_cert(1)
        .expect("certificate 1 has errors");
    assert!(cert1_errors.contains_error_with_severity(&WARNING_FROM_DELEGATE, Severity::Warning));
    // A warning does not change the VerifyError.
    assert_code(&result, StatusCode::PathVerified);
}

/// TestVerifyErrorMapping: each error id, added to the valid path's certificate 1, maps to its status.
#[test]
fn check_path_test_verify_error_mapping() {
    use StatusCode as S;
    use cert_errors::*;
    let all_errors: [(&'static CertErrorId, StatusCode); 39] = [
        (&INTERNAL_ERROR, S::VerificationFailure),
        (&VALIDITY_FAILED_NOT_AFTER, S::CertificateExpired),
        (&VALIDITY_FAILED_NOT_BEFORE, S::CertificateNotYetValid),
        (&DISTRUSTED_BY_TRUST_STORE, S::PathNotFound),
        (&SIGNATURE_ALGORITHM_MISMATCH, S::CertificateInvalid),
        (&CHAIN_IS_EMPTY, S::VerificationFailure),
        (&UNCONSUMED_CRITICAL_EXTENSION, S::CertificateInvalid),
        (&KEY_CERT_SIGN_BIT_NOT_SET, S::CertificateInvalid),
        (&MAX_PATH_LENGTH_VIOLATED, S::PathNotFound),
        (&BASIC_CONSTRAINTS_INDICATES_NOT_CA, S::CertificateInvalid),
        (&TARGET_CERT_SHOULD_NOT_BE_CA, S::CertificateInvalid),
        (&MISSING_BASIC_CONSTRAINTS, S::CertificateInvalid),
        (&NOT_PERMITTED_BY_NAME_CONSTRAINTS, S::CertificateInvalid),
        (&TOO_MANY_NAME_CONSTRAINT_CHECKS, S::CertificateInvalid),
        (&SUBJECT_DOES_NOT_MATCH_ISSUER, S::PathNotFound),
        (&VERIFY_SIGNED_DATA_FAILED, S::CertificateInvalidSignature),
        (
            &SIGNATURE_ALGORITHMS_DIFFERENT_ENCODING,
            S::CertificateInvalid,
        ),
        (&EKU_LACKS_SERVER_AUTH, S::CertificateNoMatchingEku),
        (
            &EKU_LACKS_SERVER_AUTH_BUT_HAS_ANY_EKU,
            S::CertificateNoMatchingEku,
        ),
        (&EKU_LACKS_CLIENT_AUTH, S::CertificateNoMatchingEku),
        (
            &EKU_LACKS_CLIENT_AUTH_BUT_HAS_ANY_EKU,
            S::CertificateNoMatchingEku,
        ),
        (
            &EKU_LACKS_CLIENT_AUTH_OR_SERVER_AUTH,
            S::CertificateNoMatchingEku,
        ),
        (&EKU_HAS_PROHIBITED_OCSP_SIGNING, S::CertificateInvalid),
        (&EKU_HAS_PROHIBITED_TIME_STAMPING, S::CertificateInvalid),
        (&EKU_HAS_PROHIBITED_CODE_SIGNING, S::CertificateInvalid),
        (&EKU_NOT_PRESENT, S::CertificateInvalid),
        (&CERT_IS_NOT_TRUST_ANCHOR, S::PathNotFound),
        (&NO_VALID_POLICY, S::CertificateInvalid),
        (&POLICY_MAPPING_ANY_POLICY, S::CertificateInvalid),
        (&FAILED_PARSING_SPKI, S::CertificateInvalid),
        (
            &UNACCEPTABLE_SIGNATURE_ALGORITHM,
            S::CertificateUnsupportedSignatureAlgorithm,
        ),
        (&UNACCEPTABLE_PUBLIC_KEY, S::CertificateUnsupportedKey),
        (&CERTIFICATE_REVOKED, S::CertificateRevoked),
        (
            &NO_REVOCATION_MECHANISM,
            S::CertificateNoRevocationMechanism,
        ),
        (
            &UNABLE_TO_CHECK_REVOCATION,
            S::CertificateUnableToCheckRevocation,
        ),
        (&NO_ISSUERS_FOUND, S::PathNotFound),
        (&DEADLINE_EXCEEDED, S::PathDeadlineExceeded),
        (&ITERATION_LIMIT_EXCEEDED, S::PathIterationCountExceeded),
        (&DEPTH_LIMIT_EXCEEDED, S::PathDepthLimitReached),
    ];
    let test = simple_chain();
    for (internal_error, code) in all_errors {
        let mut delegate = add_warning_delegate();
        let mut result = run_simple_chain(&test, None, Some(&mut delegate));
        assert!(result.has_valid_path());
        let best = result.best_result_index;
        result.paths[best]
            .errors
            .get_errors_for_cert(1)
            .add_error(internal_error);
        assert_code(&result, code);
    }
}

#[test]
fn check_path_test_verify_error_multiple_mapping() {
    let test = simple_chain();
    let mut delegate = add_warning_delegate();
    let mut result = run_simple_chain(&test, None, Some(&mut delegate));
    assert!(result.has_valid_path());
    let best = result.best_result_index;
    let errors = result.paths[best].errors.get_errors_for_cert(1);
    errors.add_error(&cert_errors::EKU_NOT_PRESENT);
    errors.add_error(&cert_errors::NO_VALID_POLICY);
    assert_code(&result, StatusCode::PathMultipleErrors);
}

/// AddErrorPathBuilderDelegate: an error on certificate 2 fails the path, as CERTIFICATE_INVALID.
#[test]
fn check_path_adds_error_to_valid_path() {
    let test = simple_chain();
    let mut delegate = TestPathBuilderDelegate::base();
    delegate.check_path = Some(Box::new(|path: &mut CertPathBuilderResultPath| {
        path.errors
            .get_errors_for_cert(2)
            .add_error(&ERROR_FROM_DELEGATE);
    }));
    let result = run_simple_chain(&test, None, Some(&mut delegate));
    assert!(!result.has_valid_path());
    assert!(result.best_result_index < result.paths.len());
    let failed_path = &result.paths[result.best_result_index];
    let cert2_errors = failed_path
        .errors
        .errors_for_cert(2)
        .expect("certificate 2 has errors");
    assert!(cert2_errors.contains_error(&ERROR_FROM_DELEGATE));
    assert_code(&result, StatusCode::CertificateInvalid);
}

/// AddOtherErrorPathBuilderDelegate: an error not tied to a certificate maps to VERIFICATION_FAILURE.
#[test]
fn check_path_adds_error_to_other_errors() {
    let test = simple_chain();
    let mut delegate = TestPathBuilderDelegate::base();
    delegate.check_path = Some(Box::new(|path: &mut CertPathBuilderResultPath| {
        path.errors
            .get_other_errors()
            .add_error(&ERROR_FROM_DELEGATE);
    }));
    let result = run_simple_chain(&test, None, Some(&mut delegate));
    assert!(!result.has_valid_path());
    assert!(result.best_result_index < result.paths.len());
    let failed_path = &result.paths[result.best_result_index];
    assert!(
        failed_path
            .errors
            .other_errors()
            .contains_error(&ERROR_FROM_DELEGATE)
    );
    assert_code(&result, StatusCode::VerificationFailure);
}

/// The hook is called once on a path already invalid: the intermediate is distrusted.
#[test]
fn check_path_noop_to_already_invalid_path() {
    let test = simple_chain();
    let mut delegate = TestPathBuilderDelegate::base();
    let result = run_simple_chain(&test, Some(&test.chain[1]), Some(&mut delegate));
    assert_eq!(1, delegate.check_path_calls);
    assert!(!result.has_valid_path());
    assert_code(&result, StatusCode::PathNotFound);
}

/// SetsDelegateDataPathBuilderDelegate: the delegate's data rides on the path.
#[test]
fn check_path_sets_delegate_data() {
    struct DelegateData {
        value: i32,
    }
    let test = simple_chain();
    let mut delegate = TestPathBuilderDelegate::base();
    delegate.check_path = Some(Box::new(|path: &mut CertPathBuilderResultPath| {
        path.delegate_data = Some(Box::new(DelegateData { value: 0xB33F }));
    }));
    let result = run_simple_chain(&test, None, Some(&mut delegate));
    assert!(result.has_valid_path());
    let data = result
        .get_best_valid_path()
        .unwrap()
        .delegate_data
        .as_ref()
        .and_then(|d| d.downcast_ref::<DelegateData>())
        .expect("the delegate set its data");
    assert_eq!(0xB33F, data.value);
}

/// ExportPublicKeyFromSeed: the ML-DSA-44 public key that ML-DSA.KeyGen_internal derives from `seed`, as
/// EVP_PKEY_from_private_seed does, marshalled as p_mldsa.cc's EncodePublic writes it: SEQUENCE { SEQUENCE {
/// id-ml-dsa-44 }, BIT STRING { the encoded key } }, the algorithm's parameters absent.
fn export_public_key_from_seed(seed: &[u8; 32]) -> Vec<u8> {
    use ml_dsa::Keypair;
    const OID_ML_DSA_44: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11];
    let key = ml_dsa::SigningKey::<ml_dsa::MlDsa44>::from_seed(&ml_dsa::Seed::from(*seed));
    let public_key = key.verifying_key().encode();
    let mut spki = Cbb::new();
    spki.add_asn1(CBS_ASN1_SEQUENCE, |spki| {
        spki.add_asn1(CBS_ASN1_SEQUENCE, |algorithm| {
            algorithm.add_asn1(CBS_ASN1_OBJECT, |oid| oid.add_bytes(OID_ML_DSA_44))
        })?;
        spki.add_asn1(CBS_ASN1_BITSTRING, |key_bitstring| {
            key_bitstring.add_u8(0);
            key_bitstring.add_bytes(&public_key);
        })
    })
    .expect("an ML-DSA-44 key fits a DER length");
    spki.into_bytes()
}

/// MTCCosignerNotCalledPathBuilderDelegate, a plain mock: GetMTCCosigner fails the test, and
/// IsCosignatureVerificationResultAcceptable answers gmock's default for an uninteresting call, false.
fn mtc_cosigner_not_called_delegate() -> TestPathBuilderDelegate {
    let mut delegate = TestPathBuilderDelegate::base();
    delegate.get_mtc_cosigner = Some(Box::new(|cosigner_id: &[u8]| {
        panic!("GetMTCCosigner({cosigner_id:02x?}) is not called")
    }));
    delegate.cosignature_result = Some(Box::new(|_: &MtcAnchor, _: Vec<Vec<u8>>| false));
    delegate
}

/// EXPECT_CALL(IsCosignatureVerificationResultAcceptable(`anchor`, ElementsAre(`valid_cosigners`))) answering
/// `answer`.
struct CosignatureExpectation {
    anchor: Arc<MtcAnchor>,
    valid_cosigners: Vec<Vec<u8>>,
    answer: bool,
}

/// StrictMock<MtcCosignersPathBuilderDelegate>: GetMTCCosigner answers from `cosigners`; a call of
/// IsCosignatureVerificationResultAcceptable not matching `expectation`, or any call without one, fails the test.
/// The returned count is of the matching calls, for WillOnce's.
fn mtc_cosigners_delegate(
    cosigners: BTreeMap<Vec<u8>, MtcCosigner>,
    expectation: Option<CosignatureExpectation>,
) -> (TestPathBuilderDelegate, Rc<Cell<usize>>) {
    let calls = Rc::new(Cell::new(0));
    let mut delegate = TestPathBuilderDelegate::base();
    delegate.get_mtc_cosigner = Some(Box::new(move |cosigner_id: &[u8]| {
        cosigners.get(cosigner_id).cloned()
    }));
    let counted = calls.clone();
    delegate.cosignature_result = Some(Box::new(
        move |mtc_anchor: &MtcAnchor, valid_additional_cosigners: Vec<Vec<u8>>| {
            let expectation = expectation
                .as_ref()
                .expect("IsCosignatureVerificationResultAcceptable is not called");
            assert!(
                std::ptr::eq(mtc_anchor, &*expectation.anchor),
                "the anchor differs"
            );
            assert_eq!(expectation.valid_cosigners, valid_additional_cosigners);
            counted.set(counted.get() + 1);
            expectation.answer
        },
    ));
    (delegate, calls)
}

/// PathBuilderMTCPlants04Test's fixture: the CA's anchors with a trusted subtree, under the key its seed derives
/// and under another seed's, with a wrong subtree hash, and with no subtrees under either key.
struct MtcPlants04 {
    mtc_anchor: Arc<MtcAnchor>,
    mtc_anchor_wrong_key: Arc<MtcAnchor>,
    mtc_anchor_wrong_subtree_hash: Arc<MtcAnchor>,
    mtc_anchor_no_subtrees: Arc<MtcAnchor>,
    mtc_anchor_no_subtrees_wrong_key: Arc<MtcAnchor>,
}

impl MtcPlants04 {
    fn set_up() -> Self {
        let subtree_hash = STANDARD
            .decode("ir6iVcgTrbuHdXB3lKGny6VKSlE1OB5Q+LrtdFH+qIE=")
            .expect("base64");
        let subtrees = |hash: TreeHash| {
            vec![LogTrustedSubtrees {
                log_number: 1,
                trusted_subtrees: vec![TrustedSubtree {
                    range: Subtree { start: 0, end: 10 },
                    hash,
                }],
            }]
        };
        let subtrees1 = subtrees(subtree_hash.try_into().expect("a SHA-256 hash"));
        let subtrees2 = subtrees([1; 32]);
        const CA_ID: &[u8] = &[0x81, 0xfd, 0x59, 0x01];
        // With ML-DSA the private key's seed is far more compact than the public key.
        let ca_private_key_seed: [u8; 32] = std::array::from_fn(|i| i as u8);
        let spki = export_public_key_from_seed(&ca_private_key_seed);
        let spki2 = export_public_key_from_seed(&[0; 32]);
        let anchor = |spki: &Vec<u8>, subtrees: &Vec<LogTrustedSubtrees>| {
            let anchor = Arc::new(MtcAnchor::new(
                CA_ID,
                SignatureAlgorithm::Mldsa44,
                spki.clone(),
                subtrees.clone(),
            ));
            assert_eq!(anchor.spec_version(), MtcSpecVersion::Plants04);
            anchor
        };
        Self {
            mtc_anchor: anchor(&spki, &subtrees1),
            mtc_anchor_wrong_key: anchor(&spki2, &subtrees1),
            mtc_anchor_wrong_subtree_hash: anchor(&spki, &subtrees2),
            mtc_anchor_no_subtrees: anchor(&spki, &Vec::new()),
            mtc_anchor_no_subtrees_wrong_key: anchor(&spki2, &Vec::new()),
        }
    }

    fn trust_store(anchor: &Arc<MtcAnchor>) -> TrustStoreInMemory {
        let mut trust_store = TrustStoreInMemory::new();
        assert!(trust_store.add_mtc_trust_anchor(anchor.clone()));
        trust_store
    }
}

/// RunPathBuilder: `leaf` at its notBefore, with `delegate` or SimplePathBuilderDelegate(2048, kStrong).
fn run_mtc(
    leaf: &Arc<ParsedCertificate>,
    trust_store: &mut TrustStoreInMemory,
    intermediates: Option<&mut CertIssuerSourceStatic>,
    delegate: Option<&mut TestPathBuilderDelegate>,
) -> CertPathBuilderResult {
    let mut default_delegate = TestPathBuilderDelegate::new(2048, DigestPolicy::Strong);
    let delegate = delegate.unwrap_or(&mut default_delegate);
    let time = leaf.tbs().validity_not_before;
    let mut path_builder = builder(leaf, trust_store, delegate, time);
    if let Some(intermediates) = intermediates {
        path_builder.add_cert_issuer_source(Box::new(intermediates));
    }
    run(&mut path_builder)
}

/// The best path is invalid with `error`.
fn expect_best_path_error(result: &CertPathBuilderResult, error: &'static CertErrorId) {
    assert!(!result.has_valid_path());
    let best = result
        .get_best_path_possibly_invalid()
        .expect("a best path");
    assert!(
        best.errors.contains_error(error),
        "{}",
        best.errors.to_debug_string(&best.certs)
    );
}

/// A signatureless certificate verifies against a trusted subtree under either key, and fails with no subtrees;
/// a standalone one also verifies by its CA cosignature, and only under the CA's key. A wrong subtree hash, a
/// missing, duplicated or misordered CA cosignature fail.
#[test]
fn mtc_plants04_verification() {
    let t = MtcPlants04::set_up();
    let signatureless_leaf = read_test_cert("mtc_plants04/mtc-leaf.pem");
    let standalone_leaf = read_test_cert("mtc_plants04/mtc-leaf-standalone.pem");
    let mut trust_store_with_subtrees = MtcPlants04::trust_store(&t.mtc_anchor);
    let mut trust_store_with_subtrees_wrong_key = MtcPlants04::trust_store(&t.mtc_anchor_wrong_key);
    let mut trust_store_wrong_subtreehash =
        MtcPlants04::trust_store(&t.mtc_anchor_wrong_subtree_hash);
    let mut trust_store_no_subtrees = MtcPlants04::trust_store(&t.mtc_anchor_no_subtrees);
    let mut trust_store_no_subtrees_wrong_key =
        MtcPlants04::trust_store(&t.mtc_anchor_no_subtrees_wrong_key);

    let mut not_called = mtc_cosigner_not_called_delegate();
    // WillRepeatedly: any number of calls.
    let (mut no_cosigners, _) = mtc_cosigners_delegate(
        BTreeMap::new(),
        Some(CosignatureExpectation {
            anchor: t.mtc_anchor_no_subtrees.clone(),
            valid_cosigners: Vec::new(),
            answer: true,
        }),
    );

    // A trusted subtree: no cosignature is checked, whatever the anchor's key.
    let result = run_mtc(
        &signatureless_leaf,
        &mut trust_store_with_subtrees,
        None,
        Some(&mut not_called),
    );
    assert!(result.has_valid_path());
    let result = run_mtc(
        &signatureless_leaf,
        &mut trust_store_with_subtrees_wrong_key,
        None,
        Some(&mut not_called),
    );
    assert!(result.has_valid_path());

    // No subtrees: a signatureless certificate has nothing to verify.
    let result = run_mtc(
        &signatureless_leaf,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut not_called),
    );
    expect_best_path_error(&result, &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED);
    let result = run_mtc(
        &signatureless_leaf,
        &mut trust_store_no_subtrees_wrong_key,
        None,
        Some(&mut not_called),
    );
    expect_best_path_error(&result, &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED);

    // A standalone certificate against a trusted subtree, whatever the anchor's key.
    let result = run_mtc(
        &standalone_leaf,
        &mut trust_store_with_subtrees,
        None,
        Some(&mut not_called),
    );
    assert!(result.has_valid_path());
    let result = run_mtc(
        &standalone_leaf,
        &mut trust_store_with_subtrees_wrong_key,
        None,
        Some(&mut not_called),
    );
    assert!(result.has_valid_path());

    // Without subtrees, only under the CA's key.
    let result = run_mtc(
        &standalone_leaf,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut no_cosigners),
    );
    assert!(result.has_valid_path());
    let result = run_mtc(
        &standalone_leaf,
        &mut trust_store_no_subtrees_wrong_key,
        None,
        Some(&mut no_cosigners),
    );
    expect_best_path_error(&result, &cert_errors::VERIFY_SIGNED_DATA_FAILED);

    // A wrong subtree hash fails both.
    let result = run_mtc(
        &signatureless_leaf,
        &mut trust_store_wrong_subtreehash,
        None,
        Some(&mut not_called),
    );
    expect_best_path_error(&result, &cert_errors::VERIFY_SIGNED_DATA_FAILED);
    let result = run_mtc(
        &standalone_leaf,
        &mut trust_store_wrong_subtreehash,
        None,
        Some(&mut not_called),
    );
    expect_best_path_error(&result, &cert_errors::VERIFY_SIGNED_DATA_FAILED);

    // Three cosigners, the CA's valid among them: the unknown ones are ignored.
    let standalone_leaf_3_cosigners =
        read_test_cert("mtc_plants04/mtc-leaf-standalone-3cosigners.pem");
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut no_cosigners),
    );
    assert!(result.has_valid_path());
    // But not under a wrong CA key.
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees_wrong_key,
        None,
        Some(&mut no_cosigners),
    );
    expect_best_path_error(&result, &cert_errors::VERIFY_SIGNED_DATA_FAILED);

    // A cosigner but not the CA, the CA twice, and cosigners out of order.
    for file in [
        "mtc_plants04/mtc-leaf-standalone-no_ca_signer.pem",
        "mtc_plants04/mtc-leaf-standalone-duplicate_ca_signer.pem",
        "mtc_plants04/mtc-leaf-standalone-cosigner_wrong_order.pem",
    ] {
        let leaf = read_test_cert(file);
        let result = run_mtc(
            &leaf,
            &mut trust_store_no_subtrees,
            None,
            Some(&mut no_cosigners),
        );
        expect_best_path_error(&result, &cert_errors::VERIFY_SIGNED_DATA_FAILED);
    }
}

/// The valid additional cosigners reach IsCosignatureVerificationResultAcceptable only after a valid CA
/// cosignature, and its answer decides the path.
#[test]
fn mtc_plants04_cosignature_verification() {
    let t = MtcPlants04::set_up();
    let cosigner_id_1 = vec![0x81, 0xfd, 0x59, 0x00];
    let cosigner_private_key_seed_1: [u8; 32] = std::array::from_fn(|i| {
        if i < 17 {
            0xaa
        } else if i == 17 {
            0xa1
        } else {
            0x11
        }
    });
    let cosigner_id_2 = vec![0x81, 0xfd, 0x59, 0x02];
    let cosigner_private_key_seed_2: [u8; 32] =
        std::array::from_fn(|i| if i < 16 { 0xaa } else { 0x22 });
    let cosigner = |seed: &[u8; 32]| MtcCosigner {
        signature_algorithm: SignatureAlgorithm::Mldsa44,
        key: export_public_key_from_seed(seed),
    };
    let cosigners = |key_1: &[u8; 32], key_2: &[u8; 32]| {
        BTreeMap::from([
            (cosigner_id_1.clone(), cosigner(key_1)),
            (cosigner_id_2.clone(), cosigner(key_2)),
        ])
    };
    let expect = |valid_cosigners: Vec<Vec<u8>>, answer: bool| {
        Some(CosignatureExpectation {
            anchor: t.mtc_anchor_no_subtrees.clone(),
            valid_cosigners,
            answer,
        })
    };
    let mut trust_store_no_subtrees = MtcPlants04::trust_store(&t.mtc_anchor_no_subtrees);
    let mut trust_store_no_subtrees_wrong_key =
        MtcPlants04::trust_store(&t.mtc_anchor_no_subtrees_wrong_key);
    let standalone_leaf_3_cosigners =
        read_test_cert("mtc_plants04/mtc-leaf-standalone-3cosigners.pem");
    let (seed_1, seed_2) = (&cosigner_private_key_seed_1, &cosigner_private_key_seed_2);

    // Both cosigners valid: their IDs are passed, and the path verifies.
    let (mut delegate, calls) = mtc_cosigners_delegate(
        cosigners(seed_1, seed_2),
        expect(vec![cosigner_id_1.clone(), cosigner_id_2.clone()], true),
    );
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut delegate),
    );
    assert!(result.has_valid_path());
    assert_eq!(1, calls.get());

    // A wrong CA key fails before the delegate is asked.
    let (mut delegate, _) = mtc_cosigners_delegate(cosigners(seed_1, seed_2), None);
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees_wrong_key,
        None,
        Some(&mut delegate),
    );
    expect_best_path_error(&result, &cert_errors::VERIFY_SIGNED_DATA_FAILED);

    // The CA's cosignature valid and neither other: the delegate is asked with none.
    let (mut delegate, calls) =
        mtc_cosigners_delegate(cosigners(seed_2, seed_1), expect(Vec::new(), true));
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut delegate),
    );
    assert!(result.has_valid_path());
    assert_eq!(1, calls.get());

    // One valid and one not: the delegate is asked with the valid one.
    let (mut delegate, calls) = mtc_cosigners_delegate(
        cosigners(seed_2, seed_2),
        expect(vec![cosigner_id_2.clone()], true),
    );
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut delegate),
    );
    assert!(result.has_valid_path());
    assert_eq!(1, calls.get());

    // Valid cosigners the delegate refuses.
    let (mut delegate, calls) = mtc_cosigners_delegate(
        cosigners(seed_1, seed_2),
        expect(vec![cosigner_id_1.clone(), cosigner_id_2.clone()], false),
    );
    let result = run_mtc(
        &standalone_leaf_3_cosigners,
        &mut trust_store_no_subtrees,
        None,
        Some(&mut delegate),
    );
    expect_best_path_error(
        &result,
        &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
    );
    assert_eq!(1, calls.get());
}

/// An MTC path is valid with no delegate, and an error the delegate adds to the other errors maps to
/// VERIFICATION_FAILURE.
#[test]
fn mtc_plants04_check_path_after_verification() {
    let t = MtcPlants04::set_up();
    let mtc_leaf = read_test_cert("mtc_plants04/mtc-leaf.pem");
    let mut in_memory = MtcPlants04::trust_store(&t.mtc_anchor);
    let result = run_mtc(&mtc_leaf, &mut in_memory, None, None);
    assert!(result.has_valid_path());

    let mut delegate = TestPathBuilderDelegate::base();
    delegate.check_path = Some(Box::new(|path: &mut CertPathBuilderResultPath| {
        path.errors
            .get_other_errors()
            .add_error(&ERROR_FROM_DELEGATE);
    }));
    let result = run_mtc(&mtc_leaf, &mut in_memory, None, Some(&mut delegate));
    assert!(!result.has_valid_path());
    assert!(result.best_result_index < result.paths.len());
    let failed_path = &result.paths[result.best_result_index];
    assert!(
        failed_path
            .errors
            .other_errors()
            .contains_error(&ERROR_FROM_DELEGATE)
    );
    assert_code(&result, StatusCode::VerificationFailure);
}

/// An MTC anchor issues only the path's target: its intermediate verifies as a target, and a leaf beneath that
/// intermediate violates the path length.
#[test]
fn mtc_plants04_path_length() {
    let t = MtcPlants04::set_up();
    let leaf = read_test_cert("mtc_plants04/leaf.pem");
    let ica = read_test_cert("mtc_plants04/mtc-ica.pem");

    // The leaf verifies with the intermediate as the anchor.
    let mut in_memory = TrustStoreInMemory::new();
    in_memory.add_trust_anchor(ica.clone());
    assert!(run_mtc(&leaf, &mut in_memory, None, None).has_valid_path());

    // The intermediate, as the target, verifies under the MTC anchor.
    let mut in_memory = MtcPlants04::trust_store(&t.mtc_anchor);
    assert!(run_mtc(&ica, &mut in_memory, None, None).has_valid_path());

    // The leaf does not verify under the MTC anchor.
    let mut in_memory = MtcPlants04::trust_store(&t.mtc_anchor);
    let mut intermediates = CertIssuerSourceStatic::new();
    intermediates.add_cert(ica.clone());
    let result = run_mtc(&leaf, &mut in_memory, Some(&mut intermediates), None);
    assert!(!result.has_valid_path());
    assert_code(&result, StatusCode::PathNotFound);
    let path = result
        .get_best_path_possibly_invalid()
        .expect("a best path");
    certs_eq(
        &path.certs,
        &[
            &leaf,
            &ica,
            t.mtc_anchor.as_cert().expect("a synthetic certificate"),
        ],
    );
    assert!(
        path.errors
            .contains_error(&cert_errors::MAX_PATH_LENGTH_VIOLATED)
    );
}

/// Each path's validity and certificates, in order, and no others.
fn expect_paths(result: &CertPathBuilderResult, expected: &[(bool, &[&Arc<ParsedCertificate>])]) {
    assert_eq!(expected.len(), result.paths.len());
    for (path, (valid, certs)) in result.paths.iter().zip(expected) {
        assert_eq!(*valid, path.is_valid());
        certs_eq(&path.certs, certs);
    }
}

/// PathBuilderPrioritizationTest's certificates under path_builder_unittest/`dir`.
fn read_dir_cert(dir: &str, name: &str) -> Arc<ParsedCertificate> {
    read_cert_from_file(&format!("testdata/path_builder_unittest/{dir}/{name}.pem"))
        .expect("one certificate")
}

const PRIORITIZATION_TIME: GeneralizedTime = GeneralizedTime {
    year: 2017,
    month: 3,
    day: 1,
    hours: 0,
    minutes: 0,
    seconds: 0,
};

/// With the root distrusted every path is tried: the later notBefore first, then the later notAfter, whatever
/// the input order.
#[test]
fn date_prioritization() {
    let cert = |name| read_dir_cert("validity_date_prioritization", name);
    let (root, int_ac, int_ad, int_bc, int_bd, target) = (
        cert("root"),
        cert("int_ac"),
        cert("int_ad"),
        cert("int_bc"),
        cert("int_bd"),
        cert("target"),
    );
    let mut delegate = TestPathBuilderDelegate::base();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_distrusted_certificate_for_test(root.clone());
    for reverse_input_order in [false, true] {
        let mut order = [&int_ac, &int_ad, &int_bc, &int_bd];
        if reverse_input_order {
            order.reverse();
        }
        let mut intermediates = CertIssuerSourceStatic::new();
        for cert in order {
            intermediates.add_cert(cert.clone());
        }
        let mut path_builder = builder(
            &target,
            &mut trust_store,
            &mut delegate,
            PRIORITIZATION_TIME,
        );
        path_builder.add_cert_issuer_source(Box::new(&mut intermediates));
        let result = run(&mut path_builder);
        assert!(!result.has_valid_path());
        assert_code(&result, StatusCode::PathNotFound);
        expect_paths(
            &result,
            &[
                (false, &[&target, &int_bd, &root]),
                (false, &[&target, &int_bc, &root]),
                (false, &[&target, &int_ad, &root]),
                (false, &[&target, &int_ac, &root]),
            ],
        );
    }
}

/// A matching subjectKeyIdentifier first, then none, then a different one; dates order each pair.
#[test]
fn key_id_prioritization() {
    let cert = |name| read_dir_cert("key_id_prioritization", name);
    let root = cert("root");
    let (matching_a, matching_b) = (cert("int_matching_ski_a"), cert("int_matching_ski_b"));
    let (no_ski_a, no_ski_b) = (cert("int_no_ski_a"), cert("int_no_ski_b"));
    let (different_a, different_b) = (cert("int_different_ski_a"), cert("int_different_ski_b"));
    let target = cert("target");
    let mut delegate = TestPathBuilderDelegate::base();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_distrusted_certificate_for_test(root.clone());
    for reverse_input_order in [false, true] {
        let mut order = [
            &matching_a,
            &matching_b,
            &no_ski_a,
            &no_ski_b,
            &different_a,
            &different_b,
        ];
        if reverse_input_order {
            order.reverse();
        }
        let mut intermediates = CertIssuerSourceStatic::new();
        for cert in order {
            intermediates.add_cert(cert.clone());
        }
        let mut path_builder = builder(
            &target,
            &mut trust_store,
            &mut delegate,
            PRIORITIZATION_TIME,
        );
        path_builder.add_cert_issuer_source(Box::new(&mut intermediates));
        let result = run(&mut path_builder);
        assert!(!result.has_valid_path());
        expect_paths(
            &result,
            &[
                (false, &[&target, &matching_b, &root]),
                (false, &[&target, &matching_a, &root]),
                (false, &[&target, &no_ski_b, &root]),
                (false, &[&target, &no_ski_a, &root]),
                (false, &[&target, &different_b, &root]),
                (false, &[&target, &different_a, &root]),
            ],
        );
    }
}

/// Trust and key ID together: trusted matching or without data, then unspecified matching or without data,
/// then a trusted mismatch, an unspecified mismatch, and the distrusted last.
#[test]
fn trust_and_key_id_prioritization() {
    let cert = |name| read_dir_cert("key_id_prioritization", name);
    let root = cert("root");
    let trusted_and_matching = cert("int_matching_ski_a");
    let matching = cert("int_matching_ski_b");
    let distrusted_and_matching = cert("int_matching_ski_c");
    let trusted_and_no_match_data = cert("int_no_ski_a");
    let no_match_data = cert("int_no_ski_b");
    let distrusted_and_no_match_data = cert("int_no_ski_c");
    let trusted_and_mismatch = cert("int_different_ski_a");
    let mismatch = cert("int_different_ski_b");
    let distrusted_and_mismatch = cert("int_different_ski_c");
    let target = cert("target");
    let mut delegate = TestPathBuilderDelegate::base();
    for reverse_input_order in [false, true] {
        let mut trust_store = TrustStoreInMemory::new();
        if reverse_input_order {
            trust_store.add_trust_anchor(trusted_and_matching.clone());
            trust_store.add_certificate_with_unspecified_trust(matching.clone());
            trust_store.add_distrusted_certificate_for_test(distrusted_and_matching.clone());
            trust_store.add_trust_anchor(trusted_and_no_match_data.clone());
            trust_store.add_certificate_with_unspecified_trust(no_match_data.clone());
            trust_store.add_distrusted_certificate_for_test(distrusted_and_no_match_data.clone());
            trust_store.add_trust_anchor(trusted_and_mismatch.clone());
            trust_store.add_certificate_with_unspecified_trust(mismatch.clone());
            trust_store.add_distrusted_certificate_for_test(distrusted_and_mismatch.clone());
        } else {
            trust_store.add_distrusted_certificate_for_test(distrusted_and_matching.clone());
            trust_store.add_certificate_with_unspecified_trust(no_match_data.clone());
            trust_store.add_trust_anchor(trusted_and_no_match_data.clone());
            trust_store.add_trust_anchor(trusted_and_matching.clone());
            trust_store.add_certificate_with_unspecified_trust(matching.clone());
            trust_store.add_certificate_with_unspecified_trust(mismatch.clone());
            trust_store.add_distrusted_certificate_for_test(distrusted_and_no_match_data.clone());
            trust_store.add_trust_anchor(trusted_and_mismatch.clone());
            trust_store.add_distrusted_certificate_for_test(distrusted_and_mismatch.clone());
        }
        // The root distrusted too, so paths through an unspecified intermediate are reported.
        trust_store.add_distrusted_certificate_for_test(root.clone());
        let mut path_builder = builder(
            &target,
            &mut trust_store,
            &mut delegate,
            PRIORITIZATION_TIME,
        );
        path_builder.set_valid_path_limit(0);
        let result = run(&mut path_builder);
        assert!(result.has_valid_path());
        expect_paths(
            &result,
            &[
                (true, &[&target, &trusted_and_matching]),
                (true, &[&target, &trusted_and_no_match_data]),
                (false, &[&target, &matching, &root]),
                (false, &[&target, &no_match_data, &root]),
                // Trusted, but with the wrong key.
                (false, &[&target, &trusted_and_mismatch]),
                (false, &[&target, &mismatch, &root]),
                (false, &[&target, &distrusted_and_matching]),
                (false, &[&target, &distrusted_and_no_match_data]),
                (false, &[&target, &distrusted_and_mismatch]),
            ],
        );
    }
}

/// authorityKeyIdentifier's issuer name and serial are not used in prioritization: dates decide, in the
/// reverse of what that would give.
#[test]
fn key_id_name_and_serial_prioritization() {
    let cert = |name| read_dir_cert("key_id_name_and_serial_prioritization", name);
    let (root, root2) = (cert("root"), cert("root2"));
    let (int_matching, int_match_name_only, int_mismatch) = (
        cert("int_matching"),
        cert("int_match_name_only"),
        cert("int_mismatch"),
    );
    let target = cert("target");
    let mut delegate = TestPathBuilderDelegate::base();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_distrusted_certificate_for_test(root.clone());
    trust_store.add_distrusted_certificate_for_test(root2.clone());
    for reverse_input_order in [false, true] {
        let mut order = [&int_matching, &int_match_name_only, &int_mismatch];
        if reverse_input_order {
            order.reverse();
        }
        let mut intermediates = CertIssuerSourceStatic::new();
        for cert in order {
            intermediates.add_cert(cert.clone());
        }
        let mut path_builder = builder(
            &target,
            &mut trust_store,
            &mut delegate,
            PRIORITIZATION_TIME,
        );
        path_builder.add_cert_issuer_source(Box::new(&mut intermediates));
        let result = run(&mut path_builder);
        assert!(!result.has_valid_path());
        assert_code(&result, StatusCode::PathNotFound);
        expect_paths(
            &result,
            &[
                (false, &[&target, &int_mismatch, &root2]),
                (false, &[&target, &int_match_name_only, &root]),
                (false, &[&target, &int_matching, &root]),
            ],
        );
    }
}

/// A self-issued root is preferred over a cross-signed one with a later notBefore.
#[test]
fn self_issued_prioritization() {
    let cert = |name| read_dir_cert("self_issued_prioritization", name);
    let (root1, root1_cross, target) = (cert("root1"), cert("root1_cross"), cert("target"));
    let mut delegate = TestPathBuilderDelegate::base();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(root1.clone());
    trust_store.add_trust_anchor(root1_cross.clone());
    let mut path_builder = builder(
        &target,
        &mut trust_store,
        &mut delegate,
        PRIORITIZATION_TIME,
    );
    path_builder.set_valid_path_limit(0);
    let result = run(&mut path_builder);
    assert!(result.has_valid_path());
    assert_code(&result, StatusCode::PathVerified);
    expect_paths(
        &result,
        &[(true, &[&target, &root1]), (true, &[&target, &root1_cross])],
    );
}
