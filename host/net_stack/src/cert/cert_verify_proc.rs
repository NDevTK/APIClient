//! Chromium net/cert/cert_verify_proc.h at 155.0.8059.84: what every certificate verifier takes.

use std::rc::Rc;
use std::sync::Arc;

use super::require_ct_delegate::RequireCtDelegate;
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};

/// VerifyFlags.
pub type VerifyFlags = i32;
/// VERIFY_REV_CHECKING_ENABLED: soft-fail online revocation checking. No effect with
/// VERIFY_DISABLE_NETWORK_FETCHES.
pub const VERIFY_REV_CHECKING_ENABLED: VerifyFlags = 1 << 0;
/// VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS: hard-fail online revocation checking for chains to roots that
/// are not known roots. No effect with VERIFY_DISABLE_NETWORK_FETCHES.
pub const VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS: VerifyFlags = 1 << 1;
/// VERIFY_DISABLE_NETWORK_FETCHES: no AIA or revocation fetches.
pub const VERIFY_DISABLE_NETWORK_FETCHES: VerifyFlags = 1 << 2;
/// VERIFY_SXG_CT_REQUIREMENTS: Signed Exchanges' stricter CT requirements.
pub const VERIFY_SXG_CT_REQUIREMENTS: VerifyFlags = 1 << 3;

/// CIDR: an address and its netmask, each 4 or 16 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cidr {
    pub ip: Vec<u8>,
    pub mask: Vec<u8>,
}

/// CertificateWithConstraints: a certificate with name constraints given outside it.
#[derive(Clone)]
pub struct CertificateWithConstraints {
    pub certificate: Arc<ParsedCertificate>,
    pub permitted_dns_names: Vec<String>,
    pub permitted_cidrs: Vec<Cidr>,
}

/// InstanceParams: the trust configuration a verifier is created with.
#[derive(Clone, Default)]
pub struct InstanceParams {
    /// Anchors beside the system store's.
    pub additional_trust_anchors: ParsedCertificateList,
    /// Anchors whose own constraints and validity are enforced.
    pub additional_trust_anchors_with_enforced_constraints: ParsedCertificateList,
    /// Anchors with name constraints given outside them.
    pub additional_trust_anchors_with_constraints: Vec<CertificateWithConstraints>,
    /// Trusted leaves, possibly with name constraints given outside them.
    pub additional_trust_leafs: Vec<CertificateWithConstraints>,
    /// Certificates trusted as anchors or leaves, possibly with name constraints given outside them.
    pub additional_trust_anchors_and_leafs: Vec<CertificateWithConstraints>,
    /// Untrusted intermediates offered to path building.
    pub additional_untrusted_authorities: ParsedCertificateList,
    /// DER SubjectPublicKeyInfos to distrust.
    pub additional_distrusted_spkis: Vec<Vec<u8>>,
    /// Decides whether CT is required for each verification; None when CT is not enabled.
    pub require_ct_delegate: Option<Rc<dyn RequireCtDelegate>>,
}
