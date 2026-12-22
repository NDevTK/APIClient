//! Chromium net/cert/ct_policy_status.h at 159.0.8154.112: how a path stands against the CT policy.

/// CTPolicyCompliance: the connection's compliance with the CT policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtPolicyCompliance {
    /// CT_POLICY_COMPLIES_VIA_SCTS.
    CompliesViaScts,
    /// CT_POLICY_NOT_ENOUGH_SCTS.
    NotEnoughScts,
    /// CT_POLICY_NOT_DIVERSE_SCTS.
    NotDiverseScts,
    /// CT_POLICY_BUILD_NOT_TIMELY: log information may be out of date.
    BuildNotTimely,
    /// CT_POLICY_COMPLIANCE_DETAILS_NOT_AVAILABLE.
    ComplianceDetailsNotAvailable,
}

/// CTRequirementsStatus: whether a path met CT requirements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtRequirementsStatus {
    /// CT_NOT_REQUIRED.
    NotRequired,
    /// CT_REQUIREMENTS_MET.
    RequirementsMet,
    /// CT_REQUIREMENTS_NOT_MET.
    RequirementsNotMet,
    /// CT_REQUIREMENT_OVERRIDDEN: not met, and the delegate allowed it.
    RequirementOverridden,
    /// CT_REQUIREMENT_OVERRIDDEN_APPLIES_ACROSS_NAMES: as RequirementOverridden, for every SAN of the leaf.
    RequirementOverriddenAppliesAcrossNames,
}
