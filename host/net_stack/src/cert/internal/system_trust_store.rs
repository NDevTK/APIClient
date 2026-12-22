//! Chromium net/cert/internal/system_trust_store.h and .cc at 159.0.8154.112: SystemTrustStore, the trust store the
//! verifier builds paths against, with what it knows about where each anchor came from, and the Chrome Root
//! Store's implementation of it over the platform's own trust settings.

use std::sync::Arc;

use super::platform_trust_store::PlatformTrustStore;
use super::trust_store_chrome::{ChromeRootCertConstraints, MtcAnchorExtraData, TrustStoreChrome};
use crate::base::time::Time;
use crate::pki::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::path_builder::CertPathBuilderResultPath;
use crate::pki::trust_store::{CertificateTrust, MtcAnchor, TrustStore};
use crate::pki::trust_store_collection::TrustStoreCollection;
use crate::pki::verify_certificate_chain::MtcCosigner;

/// SystemTrustStore, as a Chrome Root Store build declares it.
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

/// SystemTrustStoreChrome: the person's own trust settings from the platform store and the publicly trusted roots
/// from the Chrome Root Store, as CreateSslSystemTrustStoreChromeRoot composes them on Linux, Windows and macOS.
pub struct SystemTrustStoreChrome {
    stores: PlatformThenChrome,
}

/// CreateSslSystemTrustStoreChromeRoot, over the platform store a snapshot made rather than one that asks the OS.
pub fn create_ssl_system_trust_store_chrome_root(
    chrome_root: TrustStoreChrome,
    platform: PlatformTrustStore,
) -> Box<dyn SystemTrustStore> {
    Box::new(SystemTrustStoreChrome {
        stores: PlatformThenChrome {
            platform,
            chrome: chrome_root,
        },
    })
}

/// trust_store_collection_: the platform store, then the Chrome Root Store, in the order system_trust_store.cc adds
/// them. TrustStoreCollection decides each answer, so a distrust from either store wins, and otherwise the Chrome
/// Root Store's trust overrides the platform's.
struct PlatformThenChrome {
    platform: PlatformTrustStore,
    chrome: TrustStoreChrome,
}

impl PlatformThenChrome {
    fn collection(&mut self) -> TrustStoreCollection<'_> {
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut self.platform);
        collection.add_trust_store(&mut self.chrome);
        collection
    }
}

impl CertIssuerSource for PlatformThenChrome {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        self.collection().sync_get_issuers_of(cert, issuers);
    }

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        self.collection().async_get_issuers_of(cert)
    }
}

impl TrustStore for PlatformThenChrome {
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        self.collection().get_trust(cert)
    }

    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        self.collection().get_trusted_mtc_issuer_of(cert)
    }
}

impl SystemTrustStore for SystemTrustStoreChrome {
    fn get_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.stores
    }

    fn is_known_root(&self, cert: &ParsedCertificate) -> bool {
        self.stores.chrome.contains(cert)
    }

    fn is_known_mtc_anchor(&self, anchor: &MtcAnchor) -> bool {
        self.stores.chrome.contains_mtc_anchor(anchor)
    }

    /// IsLocallyTrustedRoot: non_crs_trust_store_collection_ holds the platform store alone, and a collection of
    /// one store answers as that store.
    fn is_locally_trusted_root(&self, trust_anchor: &ParsedCertificate) -> bool {
        self.stores.platform.trust(trust_anchor).is_trust_anchor()
    }

    fn chrome_root_store_version(&self) -> i64 {
        self.stores.chrome.version()
    }

    fn signer_set_timestamp(&self) -> Option<Time> {
        self.stores.chrome.signer_set_timestamp()
    }

    fn mtc_metadata_update_time(&self) -> Option<Time> {
        self.stores.chrome.mtc_metadata_update_time()
    }

    fn get_chrome_root_constraints(
        &self,
        path: &CertPathBuilderResultPath,
    ) -> Vec<ChromeRootCertConstraints> {
        self.stores.chrome.get_constraints_for_cert(path).to_vec()
    }

    fn get_mtc_anchor_data(&self, ca_id: &[u8]) -> Option<&MtcAnchorExtraData> {
        self.stores.chrome.get_mtc_anchor_data(ca_id)
    }

    fn get_mtc_mirror_key(&self, cosigner_id: &[u8]) -> Option<MtcCosigner> {
        self.stores.chrome.get_mtc_mirror_key(cosigner_id)
    }

    fn is_mtc_cosigner_policy_satisfied(
        &self,
        target_cert: &ParsedCertificate,
        current_time: Time,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: &[Vec<u8>],
    ) -> bool {
        self.stores.chrome.is_mtc_cosigner_policy_satisfied(
            target_cert,
            current_time,
            mtc_anchor,
            valid_additional_cosigners,
        )
    }

    fn get_crs_root_id_for_cert(&self, path: &CertPathBuilderResultPath) -> Option<i32> {
        self.stores.chrome.get_crs_root_id_for_cert(path)
    }

    fn eutl_trust_store(&mut self) -> &mut dyn TrustStore {
        self.stores.chrome.eutl_trust_store()
    }
}
