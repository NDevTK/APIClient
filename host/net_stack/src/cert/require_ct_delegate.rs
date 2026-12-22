//! Chromium net/cert/require_ct_delegate.cc at 159.0.8154.112: which hosts require CT.

use super::ct_policy_status::{CtPolicyCompliance, CtRequirementsStatus};
use super::x509_certificate::X509Certificate;

/// RequireCTDelegate::CTRequirementLevel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtRequirementLevel {
    /// REQUIRED: the host must supply compliant CT information.
    Required,
    /// NOT_REQUIRED.
    NotRequired,
    /// NOT_REQUIRED_APPLIES_ACROSS_NAMES: not required, for every SAN of the certificate.
    NotRequiredAppliesAcrossNames,
}

/// RequireCTDelegate: overrides the default CT requirement per host.
pub trait RequireCtDelegate {
    /// IsCTRequiredForHost: `hashes` are the chain's SPKI SHA-256 hashes, leaf first.
    fn is_ct_required_for_host(
        &self,
        hostname: &str,
        chain: &X509Certificate,
        hashes: &[[u8; 32]],
    ) -> CtRequirementLevel;
}

/// CheckCTRequirements: whether a connection to `host` with `validated_certificate_chain` misses the CT it is
/// expected to carry. Only a chain to a known root is required to; a delegate may override the requirement.
pub fn check_ct_requirements(
    delegate: Option<&dyn RequireCtDelegate>,
    host: &str,
    is_issued_by_known_root: bool,
    public_key_hashes: &[[u8; 32]],
    validated_certificate_chain: &X509Certificate,
    policy_compliance: CtPolicyCompliance,
) -> CtRequirementsStatus {
    if !is_issued_by_known_root {
        return CtRequirementsStatus::NotRequired;
    }
    // Compliance has to have been evaluated to count, so COMPLIANCE_DETAILS_NOT_AVAILABLE does not.
    if matches!(
        policy_compliance,
        CtPolicyCompliance::CompliesViaScts | CtPolicyCompliance::BuildNotTimely
    ) {
        return CtRequirementsStatus::RequirementsMet;
    }
    let ct_required = delegate.map_or(CtRequirementLevel::Required, |delegate| {
        delegate.is_ct_required_for_host(host, validated_certificate_chain, public_key_hashes)
    });
    match ct_required {
        CtRequirementLevel::Required => CtRequirementsStatus::RequirementsNotMet,
        CtRequirementLevel::NotRequired => CtRequirementsStatus::RequirementOverridden,
        CtRequirementLevel::NotRequiredAppliesAcrossNames => {
            CtRequirementsStatus::RequirementOverriddenAppliesAcrossNames
        }
    }
}
