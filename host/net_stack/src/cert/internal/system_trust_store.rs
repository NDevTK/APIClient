//! Chromium net/cert/internal/system_trust_store.h and .cc at 155.0.8059.84: SystemTrustStore, the trust store the
//! verifier builds paths against, with what it knows about where each anchor came from, and the Chrome Root
//! Store's implementation of it.

use super::trust_store_chrome::{ChromeRootCertConstraints, MtcAnchorExtraData, TrustStoreChrome};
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

/// SystemTrustStoreChromeWithUnOwnedSystemStore with no platform store, as CreateChromeOnlySystemTrustStore
/// makes it: the Chrome Root Store answers every question, and no root is locally trusted.
pub struct SystemTrustStoreChrome {
    trust_store_chrome: TrustStoreChrome,
}

/// CreateChromeOnlySystemTrustStore.
pub fn create_chrome_only_system_trust_store(
    chrome_root: TrustStoreChrome,
) -> Box<dyn SystemTrustStore> {
    Box::new(SystemTrustStoreChrome {
        trust_store_chrome: chrome_root,
    })
}

impl SystemTrustStore for SystemTrustStoreChrome {
    /// GetTrustStore: Chrome's collection holds TrustStoreChrome alone, and a collection of one store answers
    /// as that store.
    fn get_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.trust_store_chrome
    }

    fn is_known_root(&self, cert: &ParsedCertificate) -> bool {
        self.trust_store_chrome.contains(cert)
    }

    fn is_known_mtc_anchor(&self, anchor: &MtcAnchor) -> bool {
        self.trust_store_chrome.contains_mtc_anchor(anchor)
    }

    /// IsLocallyTrustedRoot: the non-CRS collection is empty without a platform store.
    fn is_locally_trusted_root(&self, _trust_anchor: &ParsedCertificate) -> bool {
        false
    }

    fn chrome_root_store_version(&self) -> i64 {
        self.trust_store_chrome.version()
    }

    fn signer_set_timestamp(&self) -> Option<Time> {
        self.trust_store_chrome.signer_set_timestamp()
    }

    fn mtc_metadata_update_time(&self) -> Option<Time> {
        self.trust_store_chrome.mtc_metadata_update_time()
    }

    fn get_chrome_root_constraints(
        &self,
        path: &CertPathBuilderResultPath,
    ) -> Vec<ChromeRootCertConstraints> {
        self.trust_store_chrome
            .get_constraints_for_cert(path)
            .to_vec()
    }

    fn get_mtc_anchor_data(&self, ca_id: &[u8]) -> Option<&MtcAnchorExtraData> {
        self.trust_store_chrome.get_mtc_anchor_data(ca_id)
    }

    fn get_mtc_mirror_key(&self, cosigner_id: &[u8]) -> Option<MtcCosigner> {
        self.trust_store_chrome.get_mtc_mirror_key(cosigner_id)
    }

    fn is_mtc_cosigner_policy_satisfied(
        &self,
        target_cert: &ParsedCertificate,
        current_time: Time,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: &[Vec<u8>],
    ) -> bool {
        self.trust_store_chrome.is_mtc_cosigner_policy_satisfied(
            target_cert,
            current_time,
            mtc_anchor,
            valid_additional_cosigners,
        )
    }

    fn get_crs_root_id_for_cert(&self, path: &CertPathBuilderResultPath) -> Option<i32> {
        self.trust_store_chrome.get_crs_root_id_for_cert(path)
    }

    fn eutl_trust_store(&mut self) -> &mut dyn TrustStore {
        self.trust_store_chrome.eutl_trust_store()
    }
}

/// This port's own: the Chrome-only store over the compiled table answers from TrustStoreChrome.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cert::chrome_root_store_inc::{CHROME_ROOT_CERT_LIST, ROOT_STORE_VERSION};
    use crate::cert::x509_util::default_parse_certificate_options;
    use crate::pki::cert_errors::CertErrors;
    use crate::pki::trust_store::CertificateTrust;
    use crate::pki::trust_store::TrustAnchor;
    use std::sync::Arc;

    #[test]
    fn chrome_only_store_answers_from_the_compiled_table() {
        let mut store = create_chrome_only_system_trust_store(TrustStoreChrome::new());
        assert_eq!(store.chrome_root_store_version(), ROOT_STORE_VERSION);
        assert_eq!(store.signer_set_timestamp(), None);
        assert_eq!(store.mtc_metadata_update_time(), None);
        for info in CHROME_ROOT_CERT_LIST {
            let cert = ParsedCertificate::create(
                Arc::from(info.root_cert_der),
                &default_parse_certificate_options(),
                &mut CertErrors::new(),
            )
            .expect("a compiled root parses");
            assert!(store.is_known_root(&cert));
            assert!(!store.is_locally_trusted_root(&cert));
            let trust = store.get_trust_store().get_trust(&cert);
            assert!(trust.is_trust_anchor());
            assert_eq!(trust.enforce_anchor_expiry, info.enforce_anchor_expiry);
            assert_eq!(
                trust.enforce_anchor_constraints,
                info.enforce_anchor_constraints
            );
            let path = CertPathBuilderResultPath {
                certs: vec![cert],
                last_cert_trust: CertificateTrust::for_trust_anchor(),
                trust_anchor: TrustAnchor::new(CertificateTrust::for_trust_anchor()),
                ..Default::default()
            };
            assert_eq!(store.get_crs_root_id_for_cert(&path), info.crs_root_id);
            assert_eq!(
                store.get_chrome_root_constraints(&path).len(),
                info.constraints.len()
            );
        }
    }
}
