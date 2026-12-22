//! Chromium net/cert/internal/revocation_checker.cc at 159.0.8154.112: checking a validated chain's revocation
//! status, through the CRLSet and through each certificate's OCSP or CRL.
//!
//! Named residual. Not covered: online OCSP and CRL checking, which needs CertNetFetcher's requests through the
//! zone. Next diff: the zone fetcher (design step 7). Absence shows as this file's dfail! site: a dev build
//! fails, and a release build records a gap and refuses the path with the error below, wherever the flags ask for
//! revocation checking and no stapled response decides it.

use crate::base::time::{Time, TimeDelta};
use crate::cert::crl_set::{CrlSet, CrlSetResult};
use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::pki::cert_error_id::CertErrorId;
use crate::pki::cert_errors::{CertErrors, CertPathErrors, Severity};
use crate::pki::common_cert_errors as cert_errors;
use crate::pki::ocsp::{OcspRevocationStatus, OcspVerifyResult, check_ocsp};
use crate::pki::parsed_certificate::ParsedCertificateList;
use crate::pki::verify_certificate_chain::VerifyCertificateChainDelegate;

/// The release arm's error where the residual above is reached; Chrome has no such error.
pub static REVOCATION_CHECK_NOT_BUILT: CertErrorId =
    CertErrorId::new("Revocation check not built: online OCSP/CRL");

/// kMaxRevocationLeafUpdateAge: the Baseline Requirements' oldest revocation information for a leaf.
pub const MAX_REVOCATION_LEAF_UPDATE_AGE: TimeDelta = TimeDelta::from_days(7);
/// kMaxRevocationIntermediateUpdateAge: the same for an intermediate.
pub const MAX_REVOCATION_INTERMEDIATE_UPDATE_AGE: TimeDelta = TimeDelta::from_days(366);

/// RevocationPolicy: how revocation is checked for one chain. Callers set every field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RevocationPolicy {
    /// Every certificate below the anchor needs unexpired information proving it unrevoked.
    pub check_revocation: bool,
    /// Fresh OCSP responses or CRLs may be fetched.
    pub networking_allowed: bool,
    /// CRLs are checked when OCSP is absent or indeterminate.
    pub crl_allowed: bool,
    /// A certificate with no OCSP or CRL URL counts as unrevoked.
    pub allow_missing_info: bool,
    /// Any other failure to check counts as a successful check.
    pub allow_unable_to_check: bool,
    /// The Baseline Requirements' maximum ages of revocation information apply.
    pub enforce_baseline_requirements: bool,
}

/// CheckCertRevocation for `certs[target_cert_index]`: false, with an error in `cert_errors`, when it fails. A
/// stapled response is checked first, against the certificate's issuer in `certs`, and its verification is
/// written to `stapled_ocsp_verify_result`; a Good or Revoked answer from it decides.
#[allow(clippy::too_many_arguments)]
fn check_cert_revocation(
    certs: &ParsedCertificateList,
    target_cert_index: usize,
    policy: &RevocationPolicy,
    stapled_ocsp_response: &[u8],
    max_age_seconds: Option<i64>,
    current_time: Time,
    delegate: &mut dyn VerifyCertificateChainDelegate,
    cert_errors: &mut CertErrors,
    stapled_ocsp_verify_result: Option<&mut OcspVerifyResult>,
) -> bool {
    let cert = &certs[target_cert_index];
    let issuer_cert = certs.get(target_cert_index + 1);
    if !stapled_ocsp_response.is_empty()
        && let Some(issuer_cert) = issuer_cert
    {
        let result = check_ocsp(
            stapled_ocsp_response,
            cert,
            issuer_cert,
            current_time.to_time_t(),
            max_age_seconds,
            delegate,
        );
        if let Some(stapled_ocsp_verify_result) = stapled_ocsp_verify_result {
            *stapled_ocsp_verify_result = result;
        }
        match result.revocation_status {
            OcspRevocationStatus::Revoked => {
                cert_errors.add_error(&cert_errors::CERTIFICATE_REVOKED);
                return false;
            }
            OcspRevocationStatus::Good => return true,
            OcspRevocationStatus::Unknown => {}
        }
    }
    if !policy.check_revocation {
        return true;
    }
    // A capability not built: release records the crossing and refuses the path.
    apiclient_check::dfail!(
        "online revocation checking is not built: build CertNetFetcher's OCSP and CRL fetches through the zone"
    );
    cert_errors.add_error(&REVOCATION_CHECK_NOT_BUILT);
    false
}

/// CheckValidatedChainRevocation: `certs` is a validated chain, leaf first. Checks run from the root towards
/// the leaf, skipping the anchor (only the CRLSet revokes an anchor), and stop at the first failure. Only the
/// leaf has a stapled response, whose signatures `delegate`'s policy bounds; `stapled_ocsp_verify_result` is reset, then holds its verification if one was
/// checked.
pub fn check_validated_chain_revocation(
    certs: &ParsedCertificateList,
    policy: &RevocationPolicy,
    stapled_leaf_ocsp_response: &[u8],
    current_time: Time,
    delegate: &mut dyn VerifyCertificateChainDelegate,
    errors: &mut CertPathErrors,
    stapled_ocsp_verify_result: &mut OcspVerifyResult,
) {
    *stapled_ocsp_verify_result = OcspVerifyResult::default();
    for i in (0..certs.len().saturating_sub(1)).rev() {
        let stapled_ocsp: &[u8] = if i == 0 {
            stapled_leaf_ocsp_response
        } else {
            &[]
        };
        let max_age_seconds = policy.enforce_baseline_requirements.then(|| {
            if i == 0 {
                MAX_REVOCATION_LEAF_UPDATE_AGE
            } else {
                MAX_REVOCATION_INTERMEDIATE_UPDATE_AGE
            }
            .in_seconds_floored()
        });
        let cert_ok = check_cert_revocation(
            certs,
            i,
            policy,
            stapled_ocsp,
            max_age_seconds,
            current_time,
            delegate,
            errors.get_errors_for_cert(i),
            (i == 0).then_some(&mut *stapled_ocsp_verify_result),
        );
        if !cert_ok {
            debug_assert!(
                errors
                    .get_errors_for_cert(i)
                    .contains_any_error_with_severity(Severity::High),
                "a failed revocation check of certificate {i} adds a high-severity error"
            );
            break;
        }
    }
}

/// CheckChainRevocationUsingCRLSet: from the root to the leaf, each certificate's SPKI, subject, and serial
/// under its issuer's SPKI. A leaf the set covers as GOOD makes the chain GOOD, unless the set has expired at
/// `now`.
pub fn check_chain_revocation_using_crl_set(
    crl_set: &CrlSet,
    certs: &ParsedCertificateList,
    now: Time,
    errors: &mut CertPathErrors,
) -> CrlSetResult {
    let mut issuer_spki_hash = [0u8; 32];
    for (reverse_i, cert) in certs.iter().rev().enumerate() {
        let i = certs.len() - reverse_i - 1;
        let is_root = reverse_i == 0;
        let is_target = i == 0;
        let spki_hash = sha256(cert.tbs().spki_tlv);
        let mut result = crl_set.check_spki(&spki_hash);
        if result != CrlSetResult::Revoked {
            result = crl_set.check_subject(cert.tbs().subject_tlv, &spki_hash);
        }
        if result != CrlSetResult::Revoked && !is_root {
            result = crl_set.check_serial(cert.tbs().serial_number, &issuer_spki_hash);
        }
        issuer_spki_hash = spki_hash;
        match result {
            CrlSetResult::Revoked => {
                errors
                    .get_errors_for_cert(i)
                    .add_error(&cert_errors::CERTIFICATE_REVOKED);
                return CrlSetResult::Revoked;
            }
            CrlSetResult::Unknown => {}
            // Only the leaf's coverage counts: intermediates whose CRLs list nothing are pruned from the set.
            CrlSetResult::Good if is_target && !crl_set.is_expired(now) => {
                return CrlSetResult::Good;
            }
            CrlSetResult::Good => {}
        }
    }
    CrlSetResult::Unknown
}

/// This port's own: Chromium's revocation_checker_unittest.cc has no stapled OCSP case. The leaf of
/// pki/testdata/ocsp_unittest under its CA, as a validated chain, with the file's response stapled.
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::pki::ocsp::OcspVerifyResponseStatus;
    use crate::pki::parse_certificate::ParseCertificateOptions;
    use crate::pki::parsed_certificate::ParsedCertificate;
    use crate::pki::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

    /// Mar 5 00:00:00 2017 GMT, ocsp_unittest's verification time.
    const VERIFY_TIME: i64 = 1488672000;

    const NO_REVOCATION_CHECKING: RevocationPolicy = RevocationPolicy {
        check_revocation: false,
        networking_allowed: false,
        crl_allowed: false,
        allow_missing_info: true,
        allow_unable_to_check: true,
        enforce_baseline_requirements: true,
    };

    /// The chain's errors and the stapled verification for `file_name`'s response.
    fn check(file_name: &str) -> (CertPathErrors, OcspVerifyResult) {
        let blocks = read_test_data_from_pem_file(
            &format!("testdata/ocsp_unittest/{file_name}"),
            &[
                required("OCSP RESPONSE"),
                required("CA CERTIFICATE"),
                required("CERTIFICATE"),
            ],
        );
        let parse = |name: &str| {
            ParsedCertificate::create(
                Arc::from(blocks[name].as_slice()),
                &ParseCertificateOptions::default(),
                &mut CertErrors::new(),
            )
            .expect("the file's certificates parse")
        };
        let certs: ParsedCertificateList = vec![parse("CERTIFICATE"), parse("CA CERTIFICATE")];
        let mut errors = CertPathErrors::new();
        let mut result = OcspVerifyResult::default();
        check_validated_chain_revocation(
            &certs,
            &NO_REVOCATION_CHECKING,
            &blocks["OCSP RESPONSE"],
            Time::from_time_t(VERIFY_TIME),
            &mut SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
            &mut errors,
            &mut result,
        );
        (errors, result)
    }

    #[test]
    fn stapled_good_response() {
        let (errors, result) = check("good_response.pem");
        assert!(!errors.contains_any_error_with_severity(Severity::High));
        assert_eq!(OcspVerifyResponseStatus::Provided, result.response_status);
        assert_eq!(OcspRevocationStatus::Good, result.revocation_status);
    }

    #[test]
    fn stapled_revoked_response() {
        let (errors, result) = check("revoke_response.pem");
        assert!(errors.contains_error(&cert_errors::CERTIFICATE_REVOKED));
        assert_eq!(OcspVerifyResponseStatus::Provided, result.response_status);
        assert_eq!(OcspRevocationStatus::Revoked, result.revocation_status);
    }

    /// An Unknown answer falls through to the policy, which here does not require a check.
    #[test]
    fn stapled_stale_response() {
        let (errors, result) = check("stale_response.pem");
        assert!(!errors.contains_any_error_with_severity(Severity::High));
        assert_eq!(
            OcspVerifyResponseStatus::InvalidDate,
            result.response_status
        );
        assert_eq!(OcspRevocationStatus::Unknown, result.revocation_status);
    }
}
