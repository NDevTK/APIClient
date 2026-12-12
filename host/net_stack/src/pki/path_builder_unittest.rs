//! BoringSSL pki/path_builder_unittest.cc at b780f192, case for case: PathBuilderMultiRootTest. Each test
//! reads its certificates from pki/testdata/path_builder_unittest.
//!
//! BoringSSL's delegates derive from SimplePathBuilderDelegate and override single methods; here one
//! TestPathBuilderDelegate wraps it with the overrides as fields. Its deadline flag is shared, since
//! TestDeadline's issuer source sets it while the builder holds the delegate.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;

use super::cert_errors::CertErrors;
use super::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest, GetNextResult};
use super::cert_issuer_source_static::CertIssuerSourceStatic;
use super::certificate_policies::ANY_POLICY_OID;
use super::common_cert_errors as cert_errors;
use super::mock_signature_verify_cache::MockSignatureVerifyCache;
use super::parse_certificate::ParseCertificateOptions;
use super::parse_values::GeneralizedTime;
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::path_builder::{
    CertPathBuilder, CertPathBuilderDelegate, CertPathBuilderResult, CertPathBuilderResultPath,
};
use super::signature_algorithm::SignatureAlgorithm;
use super::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use super::test_helpers::{read_cert_from_file, read_test_data_from_pem_file, required};
use super::trust_store::MtcAnchor;
use super::trust_store_in_memory::TrustStoreInMemory;
use super::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
    MtcCosigner, VerifyCertificateChainDelegate,
};
use super::verify_error::StatusCode;
use super::verify_signed_data::{PublicKey, SignatureVerifyCache};

/// CheckPathAfterVerification's override, given the path.
type CheckPath = Box<dyn FnMut(&mut CertPathBuilderResultPath)>;

/// TestPathBuilderDelegate, and with `check_path` set the CertPathBuilderDelegateBase subclasses that override
/// CheckPathAfterVerification. Every call of it is counted, for MockPathBuilderDelegate's expectations.
struct TestPathBuilderDelegate {
    simple: SimplePathBuilderDelegate,
    deadline_is_expired: Rc<Cell<bool>>,
    use_signature_cache: bool,
    allow_precertificate: bool,
    cache: MockSignatureVerifyCache,
    check_path: Option<CheckPath>,
    check_path_calls: usize,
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
        self.simple.get_mtc_cosigner(cosigner_id)
    }

    fn is_cosignature_verification_result_acceptable(
        &mut self,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: Vec<Vec<u8>>,
    ) -> bool {
        self.simple
            .is_cosignature_verification_result_acceptable(mtc_anchor, valid_additional_cosigners)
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
    trust_store: &'a mut TrustStoreInMemory,
    delegate: &'a mut TestPathBuilderDelegate,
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
