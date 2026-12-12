//! BoringSSL pki/path_builder.rs over a server's certificates: a flags byte, a UTCTime, then u16-length-prefixed
//! DER certificates, the target first and the trust anchor last; of those between, alternate ones come from a
//! static source and from a source answering asynchronously. Flags: bits 0-1, how many times each asynchronous
//! request answers Pending first; bits 2-3, the iteration limit (BoringSSL's default 20, 1, 3 or none).
//!
//! The run never panics; every path starts at the target, the best index is in range, a valid path ends at a
//! trusted certificate, the iteration count stops one past a set limit; and a run whose requests wait gives the
//! same paths, errors and iteration count as one whose requests answer at once.

#![no_main]

use std::sync::Arc;
use std::task::Poll;

use apiclient_net_stack::pki::cert_errors::CertErrors;
use apiclient_net_stack::pki::cert_issuer_source::{
    CertIssuerSource, CertIssuerSourceRequest, GetNextResult,
};
use apiclient_net_stack::pki::cert_issuer_source_static::CertIssuerSourceStatic;
use apiclient_net_stack::pki::certificate_policies::ANY_POLICY_OID;
use apiclient_net_stack::pki::parse_certificate::ParseCertificateOptions;
use apiclient_net_stack::pki::parse_values::parse_utc_time;
use apiclient_net_stack::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use apiclient_net_stack::pki::path_builder::{CertPathBuilder, CertPathBuilderResult};
use apiclient_net_stack::pki::simple_path_builder_delegate::{
    DigestPolicy, SimplePathBuilderDelegate,
};
use apiclient_net_stack::pki::trust_store_in_memory::TrustStoreInMemory;
use apiclient_net_stack::pki::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
};
use apiclient_net_stack::ssl::bytestring::Cbs;

use libfuzzer_sys::fuzz_target;

/// One issuer per get_next, after answering Pending `pending_polls` times.
struct Request {
    issuers: std::vec::IntoIter<Arc<ParsedCertificate>>,
    pending_polls: u8,
}

impl CertIssuerSourceRequest for Request {
    fn get_next(&mut self, issuers: &mut ParsedCertificateList) -> GetNextResult {
        if self.pending_polls > 0 {
            self.pending_polls -= 1;
            return GetNextResult::Pending;
        }
        issuers.extend(self.issuers.next());
        GetNextResult::Ready
    }
}

/// A static source asked only asynchronously.
struct AsyncSource {
    certs: CertIssuerSourceStatic,
    pending_polls: u8,
}

impl CertIssuerSource for AsyncSource {
    fn sync_get_issuers_of(&mut self, _: &ParsedCertificate, _: &mut ParsedCertificateList) {}

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        let mut issuers = ParsedCertificateList::new();
        self.certs.sync_get_issuers_of(cert, &mut issuers);
        Some(Box::new(Request {
            issuers: issuers.into_iter(),
            pending_polls: self.pending_polls,
        }))
    }
}

fn build(
    certs: &ParsedCertificateList,
    time: apiclient_net_stack::pki::parse_values::GeneralizedTime,
    iteration_limit: Option<u32>,
    pending_polls: u8,
) -> CertPathBuilderResult {
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(certs.last().expect("two or more certificates").clone());
    let mut sync_source = CertIssuerSourceStatic::new();
    let mut async_source = AsyncSource {
        certs: CertIssuerSourceStatic::new(),
        pending_polls,
    };
    for (i, cert) in certs[1..certs.len() - 1].iter().enumerate() {
        if i % 2 == 0 {
            sync_source.add_cert(cert.clone());
        } else {
            async_source.certs.add_cert(cert.clone());
        }
    }
    let mut path_builder = CertPathBuilder::new(
        certs[0].clone(),
        Box::new(trust_store),
        Box::new(SimplePathBuilderDelegate::new(
            1024,
            DigestPolicy::WeakAllowSha1,
        )),
        time,
        KeyPurpose::ServerAuth,
        InitialExplicitPolicy::False,
        &[ANY_POLICY_OID].into(),
        InitialPolicyMappingInhibit::False,
        InitialAnyPolicyInhibit::False,
    );
    path_builder.add_cert_issuer_source(Box::new(sync_source));
    path_builder.add_cert_issuer_source(Box::new(async_source));
    if let Some(limit) = iteration_limit {
        path_builder.set_iteration_limit(limit);
    }
    loop {
        if let Poll::Ready(result) = path_builder.run() {
            return result;
        }
    }
}

fuzz_target!(|input: &[u8]| {
    let mut cbs = Cbs::new(input);
    let (Some(flags), Some(time)) = (cbs.get_u8(), cbs.get_bytes(13)) else {
        return;
    };
    let Some(time) = parse_utc_time(time) else {
        return;
    };
    let mut certs = ParsedCertificateList::new();
    while let Some(der) = cbs.get_u16_length_prefixed() {
        let mut errors = CertErrors::new();
        if !ParsedCertificate::create_and_add_to_vector(
            Arc::from(der.data()),
            &ParseCertificateOptions::default(),
            &mut certs,
            &mut errors,
        ) {
            return;
        }
    }
    if certs.len() < 2 {
        return;
    }
    let iteration_limit = [None, Some(1), Some(3), Some(0)][usize::from((flags >> 2) & 3)];
    let result = build(&certs, time, iteration_limit, 0);
    for path in &result.paths {
        assert!(Arc::ptr_eq(&path.certs[0], &certs[0]));
    }
    assert!(result.paths.is_empty() || result.best_result_index < result.paths.len());
    if let Some(path) = result.get_best_valid_path() {
        assert!(path.get_trusted_cert().is_some());
    }
    let limit = iteration_limit.unwrap_or(20);
    if limit > 0 {
        assert!(result.iteration_count <= limit + 1);
    }
    let pending_polls = flags & 3;
    if pending_polls > 0 {
        let suspended = build(&certs, time, iteration_limit, pending_polls);
        assert_eq!(result.iteration_count, suspended.iteration_count);
        assert_eq!(result.best_result_index, suspended.best_result_index);
        assert_eq!(result.paths.len(), suspended.paths.len());
        for (a, b) in result.paths.iter().zip(&suspended.paths) {
            assert_eq!(a.certs.len(), b.certs.len());
            assert!(a.certs.iter().zip(&b.certs).all(|(x, y)| Arc::ptr_eq(x, y)));
            assert_eq!(
                a.errors.to_debug_string(&a.certs),
                b.errors.to_debug_string(&b.certs)
            );
        }
    }
});
