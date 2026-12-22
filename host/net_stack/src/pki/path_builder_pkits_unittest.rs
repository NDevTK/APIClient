//! BoringSSL pki/path_builder_pkits_unittest.cc at 7968531b: every PKITS suite through CertPathBuilder, with the
//! first certificate as the trust anchor, the rest but the target from a static source, and each certificate
//! but the anchor checked against the case's CRLs by CheckCRL, hard-failing as PKITS §4.4 asks. The cases
//! needing what crl.rs does not process (CRLs signed outside the chain, non-URI or relative distribution point
//! names, onlySomeReasons, indirect and delta CRLs) have BoringSSL's changed expectations.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::cert_errors::CertErrors;
use super::cert_issuer_source_static::CertIssuerSourceStatic;
use super::common_cert_errors as cert_errors;
use super::crl::{CrlRevocationStatus, check_crl};
use super::encode_values::generalized_time_to_posix_time;
use super::nist_pkits_unittest::{PkitsTestInfo, run_typed_test_suite};
use super::parse_certificate::{
    CRL_DISTRIBUTION_POINTS_OID, ParseCertificateOptions, ParsedDistributionPoint,
    parse_crl_distribution_points,
};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::path_builder::{CertPathBuilder, CertPathBuilderDelegate, CertPathBuilderResultPath};
use super::signature_algorithm::SignatureAlgorithm;
use super::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use super::trust_store::MtcAnchor;
use super::trust_store_in_memory::TrustStoreInMemory;
use super::verify_certificate_chain::{KeyPurpose, MtcCosigner, VerifyCertificateChainDelegate};
use super::verify_signed_data::{PublicKey, SignatureVerifyCache};

const ONE_YEAR: i64 = 60 * 60 * 24 * 365;

/// CrlCheckingPathBuilderDelegate: SimplePathBuilderDelegate, and after verification each certificate of a
/// valid path but a trusted anchor is checked against `der_crls`.
struct CrlCheckingPathBuilderDelegate {
    simple: SimplePathBuilderDelegate,
    der_crls: Vec<Vec<u8>>,
    verify_time: i64,
    max_age: i64,
}

impl VerifyCertificateChainDelegate for CrlCheckingPathBuilderDelegate {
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
        self.simple.get_verify_cache()
    }

    fn accept_pre_certificates(&mut self) -> bool {
        self.simple.accept_pre_certificates()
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

impl CertPathBuilderDelegate for CrlCheckingPathBuilderDelegate {
    fn check_path_after_verification(
        &mut self,
        path_builder: &CertPathBuilder<'_>,
        path: &mut CertPathBuilderResultPath,
    ) {
        self.simple
            .check_path_after_verification(path_builder, path);
        if !path.is_valid() {
            return;
        }
        let certs = path.certs.clone();
        for (reverse_i, cert) in certs.iter().rev().enumerate() {
            let i = certs.len() - reverse_i - 1;
            // A trust anchor is not checked for revocation; only a CRLSet or a blocked SPKI revokes one.
            if reverse_i == 0 && path.last_cert_trust.is_trust_anchor() {
                continue;
            }
            // RFC 5280 §6.3.3 CRL Processing: a CRL from no distribution point is checked as if from one with neither reasons nor
            // cRLIssuer, named after the issuer; as only URI names are compared, an empty point is that one.
            // Of the certificate's own points, the first without reasons, else the first. (Some 4.14 cases
            // have a point per CRL, which matters only once reasons are supported.)
            let distribution_points = cert
                .get_extension(CRL_DISTRIBUTION_POINTS_OID)
                .map(|extension| {
                    parse_crl_distribution_points(extension.value)
                        .expect("a PKITS cRLDistributionPoints parses")
                })
                .unwrap_or_default();
            let fake_cert_dp = ParsedDistributionPoint::default();
            let cert_dp = distribution_points
                .iter()
                .find(|dp| dp.reasons.is_none())
                .or(distribution_points.first())
                .unwrap_or(&fake_cert_dp);
            let mut cert_good = false;
            for der_crl in &self.der_crls {
                match check_crl(
                    der_crl,
                    &certs,
                    i,
                    cert_dp,
                    self.verify_time,
                    Some(self.max_age),
                    &mut SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
                ) {
                    CrlRevocationStatus::Revoked => {
                        path.errors
                            .get_errors_for_cert(i)
                            .add_error(&cert_errors::CERTIFICATE_REVOKED);
                        return;
                    }
                    CrlRevocationStatus::Good => {
                        cert_good = true;
                        break;
                    }
                    CrlRevocationStatus::Unknown => {}
                }
            }
            // PKITS §4.4: a path is accepted only with valid, current revocation data for every certificate.
            if !cert_good {
                path.errors
                    .get_errors_for_cert(i)
                    .add_error(&cert_errors::UNABLE_TO_CHECK_REVOCATION);
            }
        }
    }

    fn is_deadline_expired(&mut self) -> bool {
        self.simple.is_deadline_expired()
    }
}

/// PathBuilderPkitsTestDelegate::RunTest.
fn run_test(cert_ders: &[Vec<u8>], crl_ders: &[Vec<u8>], orig_info: &PkitsTestInfo) {
    let mut info = orig_info.clone();
    assert!(!cert_ders.is_empty());
    let mut certs = ParsedCertificateList::new();
    for der in cert_ders {
        let mut errors = CertErrors::new();
        assert!(
            ParsedCertificate::create_and_add_to_vector(
                Arc::from(der.as_slice()),
                &ParseCertificateOptions::default(),
                &mut certs,
                &mut errors,
            ),
            "{}",
            errors.to_debug_string()
        );
    }
    // The first certificate of a PKITS chain is the trust anchor.
    let mut trust_store = TrustStoreInMemory::new();
    trust_store.add_trust_anchor(certs[0].clone());
    let mut cert_issuer_source = CertIssuerSourceStatic::new();
    for cert in &certs[1..certs.len() - 1] {
        cert_issuer_source.add_cert(cert.clone());
    }
    let target_cert = certs.last().expect("a target").clone();
    let verify_time =
        generalized_time_to_posix_time(&info.time).expect("PKITS's time is a POSIX time");
    let mut path_builder_delegate = CrlCheckingPathBuilderDelegate {
        simple: SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
        der_crls: crl_ders.to_vec(),
        verify_time,
        max_age: ONE_YEAR * 2,
    };

    match info.test_number.as_str() {
        // 4.4.19, 4.5.4 and 4.5.6: a CRL signed by a certificate outside the verified chain; 4.5.3, 4.5.4 and
        // 4.5.6: non-URI distribution point names.
        "4.4.19" | "4.5.3" | "4.5.4" | "4.5.6" => info.should_validate = false,
        // Non-URI distribution point names (.1, .4, .5), relative names (.4, .5, .7), onlySomeReasons (.18,
        // .19), and indirect CRLs (.22, .24, .25, .28, .29, .30, .33).
        "4.14.1" | "4.14.4" | "4.14.5" | "4.14.7" | "4.14.18" | "4.14.19" | "4.14.22"
        | "4.14.24" | "4.14.25" | "4.14.28" | "4.14.29" | "4.14.30" | "4.14.33" => {
            info.should_validate = false
        }
        // .1: an unhandled critical deltaCRLIndicator; .5: the base CRL's on-hold entry, which the ignored
        // delta CRL removes.
        "4.15.1" | "4.15.5" => info.should_validate = false,
        // The target is revoked only by a delta CRL, which is ignored.
        "4.15.4" => info.should_validate = true,
        _ => {}
    }

    let mut path_builder = CertPathBuilder::new(
        target_cert,
        Box::new(&mut trust_store),
        Box::new(&mut path_builder_delegate),
        info.time,
        KeyPurpose::AnyEku,
        info.initial_explicit_policy,
        &info.initial_policy_set,
        info.initial_policy_mapping_inhibit,
        info.initial_inhibit_any_policy,
    );
    path_builder.add_cert_issuer_source(Box::new(&mut cert_issuer_source));
    let result = match path_builder.run() {
        std::task::Poll::Ready(result) => result,
        std::task::Poll::Pending => panic!("a static source never waits"),
    };

    if info.should_validate != result.has_valid_path() {
        let msg: String = result
            .paths
            .iter()
            .enumerate()
            .map(|(i, path)| {
                format!(
                    "path {i} errors:\n{}\n",
                    path.errors.to_debug_string(&path.certs)
                )
            })
            .collect();
        panic!(
            "{}: should_validate {}, has_valid_path {}\n{msg}",
            info.test_number,
            info.should_validate,
            result.has_valid_path()
        );
    }
    if let Some(best) = result.get_best_valid_path() {
        let expected: BTreeSet<Vec<u8>> = info
            .user_constrained_policy_set
            .iter()
            .map(|oid| oid.to_vec())
            .collect();
        assert_eq!(
            expected, best.user_constrained_policy_set,
            "{}",
            info.test_number
        );
    }
}

/// The cases each suite runs, so a reader that dropped cases fails here rather than passing on fewer.
fn run_suite(suite: &str, expected_cases: usize) {
    assert_eq!(
        run_typed_test_suite(suite, &[], run_test),
        expected_cases,
        "{suite}"
    );
}

#[test]
fn pkits_test01_signature_verification() {
    run_suite("PkitsTest01SignatureVerification", 6);
}

#[test]
fn pkits_test02_validity_periods() {
    run_suite("PkitsTest02ValidityPeriods", 8);
}

#[test]
fn pkits_test03_verifying_name_chaining() {
    run_suite("PkitsTest03VerifyingNameChaining", 11);
}

#[test]
fn pkits_test04_basic_certificate_revocation_tests() {
    run_suite("PkitsTest04BasicCertificateRevocationTests", 21);
}

#[test]
fn pkits_test05_verifying_paths_with_self_issued_certificates() {
    run_suite("PkitsTest05VerifyingPathswithSelfIssuedCertificates", 8);
}

#[test]
fn pkits_test06_verifying_basic_constraints() {
    run_suite("PkitsTest06VerifyingBasicConstraints", 17);
}

#[test]
fn pkits_test07_key_usage() {
    run_suite("PkitsTest07KeyUsage", 5);
}

#[test]
fn pkits_test08_certificate_policies() {
    run_suite("PkitsTest08CertificatePolicies", 35);
}

#[test]
fn pkits_test09_require_explicit_policy() {
    run_suite("PkitsTest09RequireExplicitPolicy", 8);
}

#[test]
fn pkits_test10_policy_mappings() {
    run_suite("PkitsTest10PolicyMappings", 23);
}

#[test]
fn pkits_test11_inhibit_policy_mapping() {
    run_suite("PkitsTest11InhibitPolicyMapping", 11);
}

#[test]
fn pkits_test12_inhibit_any_policy() {
    run_suite("PkitsTest12InhibitAnyPolicy", 11);
}

#[test]
fn pkits_test13_name_constraints() {
    run_suite("PkitsTest13NameConstraints", 38);
}

#[test]
fn pkits_test14_distribution_points() {
    run_suite("PkitsTest14DistributionPoints", 35);
}

#[test]
fn pkits_test15_delta_crls() {
    run_suite("PkitsTest15DeltaCRLs", 10);
}

#[test]
fn pkits_test16_private_certificate_extensions() {
    run_suite("PkitsTest16PrivateCertificateExtensions", 2);
}
