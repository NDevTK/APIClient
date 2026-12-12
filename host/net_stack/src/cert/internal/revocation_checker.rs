//! Chromium net/cert/internal/revocation_checker.cc at 155.0.8059.84: checking a validated chain's revocation
//! status, through the CRLSet and through each certificate's OCSP or CRL.
//!
//! Named residual. Not covered: the stapled OCSP response, which needs pki/ocsp.cc, and online OCSP and CRL
//! checking, which needs CertNetFetcher's requests through the zone. Next diff: ocsp.rs and the zone fetcher
//! (design step 7). Absence shows as a dev build failing its debug assertion, and a release build refusing
//! the path with the error below, wherever a server staples OCSP or the flags ask for revocation checking.

use sha2::{Digest, Sha256};

use crate::base::time::Time;
use crate::cert::crl_set::{CrlSet, CrlSetResult};
use crate::pki::cert_error_id::CertErrorId;
use crate::pki::cert_errors::CertPathErrors;
use crate::pki::common_cert_errors as cert_errors;
use crate::pki::parsed_certificate::ParsedCertificateList;

/// The release arm's error where the residual above is reached; Chrome has no such error.
pub static REVOCATION_CHECK_NOT_BUILT: CertErrorId =
    CertErrorId::new("Revocation check not built: stapled OCSP or online OCSP/CRL");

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

/// CheckCertRevocation for `certs[target_cert_index]`: false, with an error in `errors`, when it fails.
fn check_cert_revocation(
    policy: &RevocationPolicy,
    stapled_ocsp_response: &[u8],
    has_issuer: bool,
    cert_errors: &mut crate::pki::cert_errors::CertErrors,
) -> bool {
    // DFAIL, a capability not built: the crate has no release gap record, so release refuses the path.
    if !stapled_ocsp_response.is_empty() && has_issuer {
        debug_assert!(
            false,
            "stapled OCSP is not built: port pki/ocsp.cc's CheckOCSP and read the server's stapled response with it"
        );
        cert_errors.add_error(&REVOCATION_CHECK_NOT_BUILT);
        return false;
    }
    if policy.check_revocation {
        debug_assert!(
            false,
            "online revocation checking is not built: build CertNetFetcher's OCSP and CRL fetches through the zone"
        );
        cert_errors.add_error(&REVOCATION_CHECK_NOT_BUILT);
        return false;
    }
    true
}

/// CheckValidatedChainRevocation: `certs` is a validated chain, leaf first. Checks run from the root towards
/// the leaf, skipping the anchor (only the CRLSet revokes an anchor), and stop at the first failure.
pub fn check_validated_chain_revocation(
    certs: &ParsedCertificateList,
    policy: &RevocationPolicy,
    stapled_leaf_ocsp_response: &[u8],
    errors: &mut CertPathErrors,
) {
    for i in (0..certs.len().saturating_sub(1)).rev() {
        let stapled_ocsp: &[u8] = if i == 0 {
            stapled_leaf_ocsp_response
        } else {
            &[]
        };
        let cert_ok = check_cert_revocation(
            policy,
            stapled_ocsp,
            i + 1 < certs.len(),
            errors.get_errors_for_cert(i),
        );
        if !cert_ok {
            debug_assert!(
                errors
                    .get_errors_for_cert(i)
                    .contains_any_error_with_severity(crate::pki::cert_errors::Severity::High)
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
        let spki_hash: [u8; 32] = Sha256::digest(cert.tbs().spki_tlv).into();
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
