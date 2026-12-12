//! BoringSSL pki/path_builder_verify_certificate_chain_unittest.cc at b780f192: the
//! VerifyCertificateChainSingleRootTest cases through CertPathBuilder, with the chain's last certificate in a
//! TrustStoreInMemory and the rest in a CertIssuerSourceStatic. Each compares only whether a valid path was
//! found, and its policy set, since the errors of a built path differ from the chain's.

use std::task::Poll;

use super::cert_issuer_source_static::CertIssuerSourceStatic;
use super::path_builder::CertPathBuilder;
use super::simple_path_builder_delegate::SimplePathBuilderDelegate;
use super::test_helpers::{VerifyCertChainTest, verify_user_constrained_policy_set};
use super::trust_store_in_memory::TrustStoreInMemory;
use super::verify_certificate_chain_typed_unittest::verify_certificate_chain_single_root_tests;

/// PathBuilderTestDelegate::Verify.
fn verify(test: &VerifyCertChainTest, test_file_path: &str) {
    let mut path_builder_delegate = SimplePathBuilderDelegate::new(1024, test.digest_policy);
    let target = test.chain.first().expect("a chain is not empty").clone();
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_certificate(
        test.chain.last().expect("a chain is not empty").clone(),
        test.last_cert_trust,
    );
    let mut intermediate_cert_issuer_source = CertIssuerSourceStatic::new();
    for cert in &test.chain[1..] {
        intermediate_cert_issuer_source.add_cert(cert.clone());
    }
    let mut path_builder = CertPathBuilder::new(
        target,
        Box::new(&mut trust_store),
        Box::new(&mut path_builder_delegate),
        test.time,
        test.key_purpose,
        test.initial_explicit_policy,
        &test.user_initial_policy_set,
        test.initial_policy_mapping_inhibit,
        test.initial_any_policy_inhibit,
    );
    path_builder.add_cert_issuer_source(Box::new(&mut intermediate_cert_issuer_source));
    let Poll::Ready(result) = path_builder.run() else {
        panic!("static sources never wait");
    };
    assert_eq!(
        !test.has_high_severity_errors(),
        result.has_valid_path(),
        "{test_file_path}"
    );
    if let Some(path) = result.get_best_valid_path() {
        let set = path
            .user_constrained_policy_set
            .iter()
            .map(Vec::as_slice)
            .collect();
        verify_user_constrained_policy_set(
            &test.expected_user_constrained_policy_set,
            &set,
            test_file_path,
        );
    }
}

verify_certificate_chain_single_root_tests!(verify);
