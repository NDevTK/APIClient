//! Chromium net/cert/internal/system_trust_store.h at 155.0.8059.84: SystemTrustStore, the trust store the
//! verifier builds paths against, with what it knows about where each anchor came from.

use super::trust_store_chrome::{ChromeRootCertConstraints, MtcAnchorExtraData};
use crate::base::time::Time;
use crate::pki::parsed_certificate::ParsedCertificate;
use crate::pki::path_builder::CertPathBuilderResultPath;
use crate::pki::trust_store::{MtcAnchor, TrustStore};
use crate::pki::verify_certificate_chain::MtcCosigner;

/// SystemTrustStore, as a Chrome Root Store build declares it. The platform store, which holds roots the
/// person installed, has no counterpart: the product has none.
pub trait SystemTrustStore {
    /// GetTrustStore: the store the path builder uses.
    fn get_trust_store(&mut self) -> &mut dyn TrustStore;

    /// IsKnownRoot: whether `cert` is one of the default anchors rather than one a person added.
    fn is_known_root(&self, cert: &ParsedCertificate) -> bool;

    /// IsKnownMtcAnchor.
    fn is_known_mtc_anchor(&self, anchor: &MtcAnchor) -> bool;

    /// IsLocallyTrustedRoot: whether `trust_anchor` is trusted by the person's own store.
    fn is_locally_trusted_root(&self, trust_anchor: &ParsedCertificate) -> bool;

    /// chrome_root_store_version: 0 when the Chrome Root Store is not in use.
    fn chrome_root_store_version(&self) -> i64;

    /// signer_set_timestamp: None without MTC support.
    fn signer_set_timestamp(&self) -> Option<Time>;

    /// mtc_metadata_update_time: None without the MTC metadata component.
    fn mtc_metadata_update_time(&self) -> Option<Time>;

    /// GetChromeRootConstraints: the constraint sets of `path`'s anchor, empty when it is unconstrained.
    fn get_chrome_root_constraints(
        &self,
        path: &CertPathBuilderResultPath,
    ) -> Vec<ChromeRootCertConstraints>;

    /// GetMTCAnchorData.
    fn get_mtc_anchor_data(&self, ca_id: &[u8]) -> Option<&MtcAnchorExtraData>;

    /// GetMtcMirrorKey.
    fn get_mtc_mirror_key(&self, cosigner_id: &[u8]) -> Option<MtcCosigner>;

    /// IsMtcCosignerPolicySatisfied.
    fn is_mtc_cosigner_policy_satisfied(
        &self,
        target_cert: &ParsedCertificate,
        current_time: Time,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: &[Vec<u8>],
    ) -> bool;

    /// GetCrsRootIdForCert: None when unknown.
    fn get_crs_root_id_for_cert(&self, path: &CertPathBuilderResultPath) -> Option<i32>;

    /// eutl_trust_store: the EU Trusted List's certificates, path-building hints under kVerifyQWACs.
    fn eutl_trust_store(&mut self) -> &mut dyn TrustStore;
}
