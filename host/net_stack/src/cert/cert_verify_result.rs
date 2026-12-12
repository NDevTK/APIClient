//! Chromium net/cert/cert_verify_result.h at 155.0.8059.84: what a verification answers.
//!
//! Named residual. Not covered: ocsp_result, the stapled OCSP response's verification, whose type is
//! pki/ocsp.cc's. Next diff: ocsp.rs (design step 7). Absence shows as no stapled OCSP status beside a
//! verification's result.

use std::sync::Arc;

use super::cert_status_flags::CertStatus;
use super::ct_policy_status::{CtPolicyCompliance, CtRequirementsStatus};
use super::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use super::x509_certificate::X509Certificate;

/// CrsRootIdSpecialValues::kCrsRootIdPrivatelyTrustedRoot.
pub const CRS_ROOT_ID_PRIVATELY_TRUSTED_ROOT: i32 = 1;
/// CrsRootIdSpecialValues::kCrsRootIdUnknownId.
pub const CRS_ROOT_ID_UNKNOWN_ID: i32 = 2;

#[derive(Clone, Debug)]
pub struct CertVerifyResult {
    /// The chain verification built: the input's leaf, then the path's certificates; on failure the best
    /// partial path.
    pub verified_cert: Option<Arc<X509Certificate>>,
    /// CERT_STATUS_* bits, for verified_cert's chain.
    pub cert_status: CertStatus,
    /// SHA-256 of each SubjectPublicKeyInfo of verified_cert's chain, leaf first.
    pub public_key_hashes: Vec<[u8; 32]>,
    /// Whether the root is one of the default roots rather than one a person added.
    pub is_issued_by_known_root: bool,
    /// Every SCT provided or embedded, with its verification status.
    pub scts: SignedCertificateTimestampAndStatusList,
    pub policy_compliance: CtPolicyCompliance,
    pub ct_requirement_status: CtRequirementsStatus,
    /// The root's stable id in the Chrome Root Store, or a special value; None where the store was not used.
    pub crs_root_id: Option<i32>,
}

impl Default for CertVerifyResult {
    /// CertVerifyResult(): Reset's values, with no crs_root_id.
    fn default() -> Self {
        Self {
            verified_cert: None,
            cert_status: 0,
            public_key_hashes: Vec::new(),
            is_issued_by_known_root: false,
            scts: Vec::new(),
            policy_compliance: CtPolicyCompliance::ComplianceDetailsNotAvailable,
            ct_requirement_status: CtRequirementsStatus::NotRequired,
            crs_root_id: None,
        }
    }
}
