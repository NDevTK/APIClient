//! BoringSSL pki/verify_certificate_chain_pkits_unittest.cc at b780f192: the PKITS suites that need no CRL,
//! through VerifyCertificateChain with the first certificate as the trust anchor. 4.7.4 and 4.7.5 are disabled
//! there, since they need CRL checking, and are disabled here by the same names.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::cert_errors::{CertErrors, CertPathErrors};
use super::nist_pkits_unittest::{PkitsTestInfo, run_typed_test_suite};
use super::parse_certificate::ParseCertificateOptions;
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use super::test_helpers::{read_test_file_to_string, verify_cert_path_errors};
use super::trust_store::{CertificateTrust, TrustAnchor};
use super::verify_certificate_chain::{KeyPurpose, verify_certificate_chain};

/// VerifyCertificateChainPkitsTestDelegate::RunTest. PKITS lists a chain from the trust anchor to the target,
/// and VerifyCertificateChain takes it target first. A case expected to fail compares its errors with
/// verify_certificate_chain_unittest/pkits_errors/<test number>.txt.
fn run_test(cert_ders: &[Vec<u8>], _crl_ders: &[Vec<u8>], info: &PkitsTestInfo) {
    assert!(!cert_ders.is_empty());
    let mut input_chain = ParsedCertificateList::new();
    let mut parsing_errors = CertErrors::new();
    for der in cert_ders.iter().rev() {
        assert!(
            ParsedCertificate::create_and_add_to_vector(
                Arc::from(der.as_slice()),
                &ParseCertificateOptions::default(),
                &mut input_chain,
                &mut parsing_errors,
            ),
            "{}",
            parsing_errors.to_debug_string()
        );
    }
    let mut path_builder_delegate =
        SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1);
    let mut user_constrained_policy_set = BTreeSet::new();
    let mut path_errors = CertPathErrors::new();
    let trust_anchor = TrustAnchor::new(CertificateTrust::for_trust_anchor());
    verify_certificate_chain(
        &input_chain,
        &trust_anchor,
        &mut path_builder_delegate,
        &info.time,
        KeyPurpose::AnyEku,
        info.initial_explicit_policy,
        &info.initial_policy_set,
        info.initial_policy_mapping_inhibit,
        info.initial_inhibit_any_policy,
        Some(&mut user_constrained_policy_set),
        &mut path_errors,
    );
    let did_succeed = !path_errors.contains_high_severity_errors();
    assert_eq!(info.should_validate, did_succeed, "{}", info.test_number);
    assert_eq!(
        info.user_constrained_policy_set, user_constrained_policy_set,
        "{}",
        info.test_number
    );
    if !info.should_validate && !did_succeed {
        let errors_file_path = format!(
            "testdata/verify_certificate_chain_unittest/pkits_errors/{}.txt",
            info.test_number
        );
        let expected_errors = read_test_file_to_string(&errors_file_path);
        verify_cert_path_errors(
            &expected_errors,
            &path_errors,
            &input_chain,
            &errors_file_path,
        );
    } else if !did_succeed {
        assert_eq!("", path_errors.to_debug_string(&input_chain));
    }
}

/// The cases each suite runs, so a reader that dropped cases fails here rather than passing on fewer.
fn run_suite(suite: &str, disabled: &[&str], expected_cases: usize) {
    assert_eq!(
        run_typed_test_suite(suite, disabled, run_test),
        expected_cases,
        "{suite}"
    );
}

#[test]
fn pkits_test01_signature_verification() {
    run_suite("PkitsTest01SignatureVerification", &[], 6);
}

#[test]
fn pkits_test02_validity_periods() {
    run_suite("PkitsTest02ValidityPeriods", &[], 8);
}

#[test]
fn pkits_test03_verifying_name_chaining() {
    run_suite("PkitsTest03VerifyingNameChaining", &[], 11);
}

#[test]
fn pkits_test06_verifying_basic_constraints() {
    run_suite("PkitsTest06VerifyingBasicConstraints", &[], 17);
}

#[test]
fn pkits_test07_key_usage() {
    run_suite(
        "PkitsTest07KeyUsage",
        &[
            "Section7InvalidkeyUsageCriticalcRLSignFalseTest4",
            "Section7InvalidkeyUsageNotCriticalcRLSignFalseTest5",
        ],
        3,
    );
}

#[test]
fn pkits_test08_certificate_policies() {
    run_suite("PkitsTest08CertificatePolicies", &[], 35);
}

#[test]
fn pkits_test09_require_explicit_policy() {
    run_suite("PkitsTest09RequireExplicitPolicy", &[], 8);
}

#[test]
fn pkits_test10_policy_mappings() {
    run_suite("PkitsTest10PolicyMappings", &[], 23);
}

#[test]
fn pkits_test11_inhibit_policy_mapping() {
    run_suite("PkitsTest11InhibitPolicyMapping", &[], 11);
}

#[test]
fn pkits_test12_inhibit_any_policy() {
    run_suite("PkitsTest12InhibitAnyPolicy", &[], 11);
}

#[test]
fn pkits_test13_name_constraints() {
    run_suite("PkitsTest13NameConstraints", &[], 38);
}

#[test]
fn pkits_test16_private_certificate_extensions() {
    run_suite("PkitsTest16PrivateCertificateExtensions", &[], 2);
}
