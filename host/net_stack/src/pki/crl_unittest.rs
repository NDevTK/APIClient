//! BoringSSL pki/crl_unittest.cc at 7968531b, case for case: CheckCRLTest.FromFile over each file of
//! pki/testdata/crl_unittest, whose name's prefix gives the expected status: good, revoked, and otherwise
//! (bad, invalid) unknown.

use std::sync::Arc;

use super::cert_errors::CertErrors;
use super::crl::{CrlRevocationStatus, check_crl};
use super::parse_certificate::{
    CRL_DISTRIBUTION_POINTS_OID, ParseCertificateOptions, ParsedDistributionPoint,
    parse_crl_distribution_points,
};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::signature_algorithm::SignatureAlgorithm;
use super::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use super::test_helpers::{
    SigAlgCheckerDelegate, optional, read_cert_chain_from_file, read_test_data_from_pem_file,
    read_test_file, required,
};
use super::verify_certificate_chain::VerifyCertificateChainDelegate;

const AGE_ONE_WEEK: i64 = 7 * 24 * 60 * 60;

const TEST_PARAMS: &[&str] = &[
    "good.pem",
    "good_issuer_name_normalization.pem",
    "good_issuer_no_keyusage.pem",
    "good_no_nextupdate.pem",
    "good_fake_extension.pem",
    "good_fake_extension_no_nextupdate.pem",
    "good_generalizedtime.pem",
    "good_no_version.pem",
    "good_no_crldp.pem",
    "good_key_rollover.pem",
    "good_idp_contains_uri.pem",
    "good_idp_onlycontainsusercerts.pem",
    "good_idp_onlycontainsusercerts_no_basic_constraints.pem",
    "good_idp_onlycontainscacerts.pem",
    "good_idp_uri_and_onlycontainsusercerts.pem",
    "good_idp_uri_and_onlycontainscacerts.pem",
    "revoked.pem",
    "revoked_no_nextupdate.pem",
    "revoked_fake_crlentryextension.pem",
    "revoked_generalized_revocationdate.pem",
    "revoked_key_rollover.pem",
    "bad_crldp_has_crlissuer.pem",
    "bad_fake_critical_extension.pem",
    "bad_fake_critical_crlentryextension.pem",
    "bad_signature.pem",
    "bad_thisupdate_in_future.pem",
    "bad_thisupdate_too_old.pem",
    "bad_nextupdate_too_old.pem",
    "bad_wrong_issuer.pem",
    "bad_key_rollover_signature.pem",
    "bad_idp_contains_wrong_uri.pem",
    "bad_idp_indirectcrl.pem",
    "bad_idp_onlycontainsusercerts.pem",
    "bad_idp_onlycontainscacerts.pem",
    "bad_idp_onlycontainscacerts_no_basic_constraints.pem",
    "bad_idp_uri_and_onlycontainsusercerts.pem",
    "bad_idp_uri_and_onlycontainscacerts.pem",
    "invalid_mismatched_signature_algorithm.pem",
    "invalid_revoked_empty_sequence.pem",
    "invalid_v1_with_extension.pem",
    "invalid_v1_with_crlentryextension.pem",
    "invalid_v1_explicit.pem",
    "invalid_v3.pem",
    "invalid_issuer_keyusage_no_crlsign.pem",
    "invalid_key_rollover_issuer_keyusage_no_crlsign.pem",
    "invalid_garbage_version.pem",
    "invalid_garbage_tbs_signature_algorithm.pem",
    "invalid_garbage_issuer_name.pem",
    "invalid_garbage_thisupdate.pem",
    "invalid_garbage_after_thisupdate.pem",
    "invalid_garbage_after_nextupdate.pem",
    "invalid_garbage_after_revokedcerts.pem",
    "invalid_garbage_after_extensions.pem",
    "invalid_garbage_tbscertlist.pem",
    "invalid_garbage_signaturealgorithm.pem",
    "invalid_garbage_signaturevalue.pem",
    "invalid_garbage_after_signaturevalue.pem",
    "invalid_garbage_revoked_serial_number.pem",
    "invalid_garbage_revocationdate.pem",
    "invalid_garbage_after_revocationdate.pem",
    "invalid_garbage_after_crlentryextensions.pem",
    "invalid_garbage_crlentry.pem",
    "invalid_idp_dpname_choice_extra_data.pem",
    "invalid_idp_empty_sequence.pem",
    "invalid_idp_onlycontains_user_and_ca_certs.pem",
    "invalid_idp_onlycontainsusercerts_v1_leaf.pem",
];

fn parse_certificate(data: &[u8]) -> Arc<ParsedCertificate> {
    let mut errors = CertErrors::new();
    ParsedCertificate::create(
        Arc::from(data),
        &ParseCertificateOptions::default(),
        &mut errors,
    )
    .unwrap_or_else(|| panic!("{}", errors.to_debug_string()))
}

/// FromFile for one file: the CRL against the certificate and its issuers, then again with an unrelated
/// certificate in front and the target at index 1, which checks target_cert_index is honoured. Each status
/// that differs from the expected one is returned.
fn from_file(file_name: &str) -> Vec<String> {
    let blocks = read_test_data_from_pem_file(
        &format!("testdata/crl_unittest/{file_name}"),
        &[
            required("CRL"),
            optional("CA CERTIFICATE 2"),
            required("CA CERTIFICATE"),
            required("CERTIFICATE"),
        ],
    );
    let cert = parse_certificate(&blocks["CERTIFICATE"]);
    let mut certs: ParsedCertificateList =
        vec![cert.clone(), parse_certificate(&blocks["CA CERTIFICATE"])];
    if let Some(ca_data_2) = blocks.get("CA CERTIFICATE 2") {
        certs.push(parse_certificate(ca_data_2));
    }

    // Each target has at most one CRL distribution point. Without one the CRL is checked against a
    // synthesized empty distribution point, since some cases need a v1 certificate, which has no extensions.
    let mut cert_dp = ParsedDistributionPoint::default();
    if let Some(crl_dp_extension) = cert.get_extension(CRL_DISTRIBUTION_POINTS_OID) {
        let distribution_points = parse_crl_distribution_points(crl_dp_extension.value)
            .expect("the target's cRLDistributionPoints parses");
        assert!(distribution_points.len() <= 1);
        if let Some(distribution_point) = distribution_points.into_iter().next() {
            cert_dp = distribution_point;
        }
    }

    // Mar 9 00:00:00 2017 GMT
    const VERIFY_TIME: i64 = 1489017600;
    let expected_revocation_status = if file_name.starts_with("good") {
        CrlRevocationStatus::Good
    } else if file_name.starts_with("revoked") {
        CrlRevocationStatus::Revoked
    } else {
        CrlRevocationStatus::Unknown
    };
    let crl_data = &blocks["CRL"];
    let mut failures = Vec::new();
    let mut check = |certs: &ParsedCertificateList,
                     target_cert_index: usize,
                     delegate: &mut dyn VerifyCertificateChainDelegate,
                     expected_revocation_status: CrlRevocationStatus| {
        let revocation_status = check_crl(
            crl_data,
            certs,
            target_cert_index,
            &cert_dp,
            VERIFY_TIME,
            Some(AGE_ONE_WEEK),
            delegate,
        );
        if revocation_status != expected_revocation_status {
            failures.push(format!(
                "{file_name} at index {target_cert_index}: {revocation_status:?}, expected \
                 {expected_revocation_status:?}"
            ));
        }
    };
    let mut default_delegate = SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1);
    check(&certs, 0, &mut default_delegate, expected_revocation_status);
    let other_certs =
        read_cert_chain_from_file("testdata/parse_certificate_unittest/cert_version3.pem");
    certs.insert(0, other_certs[0].clone());
    check(&certs, 1, &mut default_delegate, expected_revocation_status);
    // Every file's CRL is signed with SHA-256, so a delegate without it gives no status.
    use SignatureAlgorithm::{EcdsaSha256, RsaPkcs1Sha256, RsaPssSha256};
    let sha256 = [RsaPkcs1Sha256, EcdsaSha256, RsaPssSha256];
    let mut allow_sha256 = SigAlgCheckerDelegate::new(&sha256);
    check(&certs, 1, &mut allow_sha256, expected_revocation_status);
    let mut disallow_sha256 = SigAlgCheckerDelegate::new(&[]);
    check(
        &certs,
        1,
        &mut disallow_sha256,
        CrlRevocationStatus::Unknown,
    );
    failures
}

#[test]
fn check_crl_from_file() {
    let failures: Vec<String> = TEST_PARAMS.iter().flat_map(|f| from_file(f)).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// This port's own: CheckCRL looks for the CRL's signer only above the target, so a self-issued certificate's
/// CRL does not cover that certificate. PKITS's trust anchor signs TrustAnchorRootCRL: it covers GoodCACert, the
/// certificate below the anchor, and is Unknown for the anchor itself as the target.
#[test]
fn check_crl_signer_is_above_the_target() {
    let read = |name: &str| {
        parse_certificate(&read_test_file(&format!(
            "testdata/nist-pkits/certs/{name}.crt"
        )))
    };
    let crl = read_test_file("testdata/nist-pkits/crls/TrustAnchorRootCRL.crl");
    let certs: ParsedCertificateList = vec![read("GoodCACert"), read("TrustAnchorRootCertificate")];
    let cert_dp = ParsedDistributionPoint::default();
    // 2011-04-15 00:00:00 UTC, within the CRL's thisUpdate and nextUpdate.
    const VERIFY_TIME: i64 = 1302825600;
    let mut delegate = SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1);
    for (target, expected) in [
        (0, CrlRevocationStatus::Good),
        (1, CrlRevocationStatus::Unknown),
    ] {
        assert_eq!(
            expected,
            check_crl(
                &crl,
                &certs,
                target,
                &cert_dp,
                VERIFY_TIME,
                None,
                &mut delegate
            )
        );
    }
}
