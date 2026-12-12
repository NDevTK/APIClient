//! TrustStoreInMemory (BoringSSL pki/trust_store_in_memory.cc): a set of certificates with their trust, the MTC
//! anchors, and distrusted SPKIs.
//!
//! BoringSSL keys its certificates on an unordered_multimap from normalized subject. Chrome 155 builds it with
//! libc++ at 97b436da (its DEPS libcxx_revision), whose __node_insert_multi_prepare inserts after the last equal
//! key and whose rehash moves equal runs whole, so equal keys come back in insertion order; the path builder's
//! stable sort keeps that order among equally ranked issuers. Each subject's entries are a list in insertion
//! order here.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::trust_store::{CertificateTrust, MtcAnchor, TrustStore};

struct Entry {
    cert: Arc<ParsedCertificate>,
    trust: CertificateTrust,
}

#[derive(Default)]
pub struct TrustStoreInMemory {
    /// Normalized subject to its entries, in insertion order.
    entries: BTreeMap<Vec<u8>, Vec<Entry>>,
    /// Normalized subject of an anchor's synthetic certificate to the anchor.
    trusted_mtc_anchors: BTreeMap<Vec<u8>, Arc<MtcAnchor>>,
    distrusted_spkis: BTreeSet<Vec<u8>>,
}

impl TrustStoreInMemory {
    pub fn new() -> Self {
        Self::default()
    }

    /// IsEmpty: no certificates and no MTC anchors; distrusted SPKIs do not count, as in BoringSSL.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.trusted_mtc_anchors.is_empty()
    }

    /// Clear: drops the certificates and MTC anchors, and keeps the distrusted SPKIs, as BoringSSL does.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.trusted_mtc_anchors.clear();
    }

    /// AddCertificate: trusted and distrusted certificates both match by full DER.
    pub fn add_certificate(&mut self, cert: Arc<ParsedCertificate>, trust: CertificateTrust) {
        self.entries
            .entry(cert.normalized_subject().to_vec())
            .or_default()
            .push(Entry { cert, trust });
    }

    /// AddTrustAnchor: only the anchor's SPKI and subject are used in verification.
    pub fn add_trust_anchor(&mut self, cert: Arc<ParsedCertificate>) {
        self.add_certificate(cert, CertificateTrust::for_trust_anchor());
    }

    pub fn add_trust_anchor_with_expiration(&mut self, cert: Arc<ParsedCertificate>) {
        self.add_certificate(
            cert,
            CertificateTrust::for_trust_anchor().with_enforce_anchor_expiry(true),
        );
    }

    pub fn add_trust_anchor_with_constraints(&mut self, cert: Arc<ParsedCertificate>) {
        self.add_certificate(
            cert,
            CertificateTrust::for_trust_anchor().with_enforce_anchor_constraints(true),
        );
    }

    /// AddDistrustedCertificateForTest: distrust by exact DER.
    pub fn add_distrusted_certificate_for_test(&mut self, cert: Arc<ParsedCertificate>) {
        self.add_certificate(cert, CertificateTrust::for_distrusted());
    }

    /// AddDistrustedCertificateBySPKI: overrides any other trust of a certificate with this SPKI.
    pub fn add_distrusted_certificate_by_spki(&mut self, spki: Vec<u8>) {
        self.distrusted_spkis.insert(spki);
    }

    pub fn add_certificate_with_unspecified_trust(&mut self, cert: Arc<ParsedCertificate>) {
        self.add_certificate(cert, CertificateTrust::for_unspecified());
    }

    /// AddMTCTrustAnchor: false for an invalid anchor, or one whose CA ID the store already holds.
    #[must_use]
    pub fn add_mtc_trust_anchor(&mut self, mtc_anchor: Arc<MtcAnchor>) -> bool {
        if !mtc_anchor.is_valid() {
            return false;
        }
        let subject = mtc_anchor.normalized_subject().to_vec();
        if self.trusted_mtc_anchors.contains_key(&subject) {
            return false;
        }
        self.trusted_mtc_anchors.insert(subject, mtc_anchor);
        true
    }

    /// Contains: the store holds `cert`, by DER; MTC anchors are asked with contains_mtc_anchor.
    pub fn contains(&self, cert: &ParsedCertificate) -> bool {
        self.get_entry(cert).is_some()
    }

    /// ContainsMTCAnchor: an anchor with the same CA ID, whose synthetic certificate's subject is the key.
    pub fn contains_mtc_anchor(&self, anchor: &MtcAnchor) -> bool {
        self.trusted_mtc_anchors
            .contains_key(anchor.normalized_subject())
    }

    /// GetEntry: the first entry for `cert`'s subject that is `cert` or has its DER.
    fn get_entry(&self, cert: &ParsedCertificate) -> Option<&Entry> {
        self.entries
            .get(cert.normalized_subject())?
            .iter()
            .find(|e| std::ptr::eq(cert, &*e.cert) || cert.der_cert() == e.cert.der_cert())
    }
}

impl CertIssuerSource for TrustStoreInMemory {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        if let Some(entries) = self.entries.get(cert.normalized_issuer()) {
            issuers.extend(entries.iter().map(|e| e.cert.clone()));
        }
    }

    fn async_get_issuers_of(
        &mut self,
        _cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        None
    }
}

impl TrustStore for TrustStoreInMemory {
    /// GetTrust: SPKI distrust first, then the certificate's own entry.
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        if self.distrusted_spkis.contains(cert.tbs().spki_tlv) {
            return CertificateTrust::for_distrusted();
        }
        self.get_entry(cert)
            .map_or(CertificateTrust::for_unspecified(), |e| e.trust)
    }

    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        self.trusted_mtc_anchors
            .get(cert.normalized_issuer())
            .cloned()
    }
}

/// pki/trust_store_in_memory_unittest.cc at b780f192, case for case.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::merkle_tree::Subtree;
    use crate::pki::signature_algorithm::SignatureAlgorithm;
    use crate::pki::test_helpers::read_cert_chain_from_file;
    use crate::pki::trust_store::{LogTrustedSubtrees, TrustedSubtree};

    /// TrustStoreInMemoryTest's fixture, from the key-rollover chains; the target and intermediates it also
    /// reads go unused by these tests.
    struct KeyRolloverCerts {
        oldroot: Arc<ParsedCertificate>,
        newroot: Arc<ParsedCertificate>,
        newrootrollover: Arc<ParsedCertificate>,
    }

    fn key_rollover_certs() -> KeyRolloverCerts {
        let chain = read_cert_chain_from_file(
            "testdata/verify_certificate_chain_unittest/key-rollover/oldchain.pem",
        );
        assert_eq!(3, chain.len());
        let long = read_cert_chain_from_file(
            "testdata/verify_certificate_chain_unittest/key-rollover/longrolloverchain.pem",
        );
        assert_eq!(5, long.len());
        KeyRolloverCerts {
            oldroot: chain[2].clone(),
            newroot: long[2].clone(),
            newrootrollover: long[3].clone(),
        }
    }

    fn subtree(start: u64, end: u64) -> TrustedSubtree {
        TrustedSubtree {
            range: Subtree { start, end },
            hash: Default::default(),
        }
    }

    fn logs(entries: &[(u16, &[TrustedSubtree])]) -> Vec<LogTrustedSubtrees> {
        entries
            .iter()
            .map(|(log_number, subtrees)| LogTrustedSubtrees {
                log_number: *log_number,
                trusted_subtrees: subtrees.to_vec(),
            })
            .collect()
    }

    /// An anchor whose ca_key need not be valid for these tests.
    fn anchor(ca_id: &[u8], subtrees: Vec<LogTrustedSubtrees>) -> Arc<MtcAnchor> {
        Arc::new(MtcAnchor::new(
            ca_id,
            SignatureAlgorithm::Mldsa44,
            Vec::new(),
            subtrees,
        ))
    }

    #[test]
    fn one_root_trusted() {
        let c = key_rollover_certs();
        let mut in_memory = TrustStoreInMemory::new();
        in_memory.add_trust_anchor(c.newroot.clone());
        assert_eq!(
            CertificateTrust::for_trust_anchor().to_debug_string(),
            in_memory.get_trust(&c.newroot).to_debug_string()
        );
        assert_eq!(
            CertificateTrust::for_unspecified().to_debug_string(),
            in_memory.get_trust(&c.oldroot).to_debug_string()
        );
    }

    #[test]
    fn distrust_by_spki() {
        let c = key_rollover_certs();
        let mut in_memory = TrustStoreInMemory::new();
        in_memory.add_distrusted_certificate_by_spki(c.newroot.tbs().spki_tlv.to_vec());
        assert_eq!(
            CertificateTrust::for_distrusted().to_debug_string(),
            in_memory.get_trust(&c.newroot).to_debug_string()
        );
        assert_eq!(
            CertificateTrust::for_unspecified().to_debug_string(),
            in_memory.get_trust(&c.oldroot).to_debug_string()
        );
        // newrootrollover has the same key.
        assert_eq!(
            CertificateTrust::for_distrusted().to_debug_string(),
            in_memory.get_trust(&c.newrootrollover).to_debug_string()
        );
    }

    #[test]
    fn distrust_by_spki_overrides_trust() {
        let c = key_rollover_certs();
        let mut in_memory = TrustStoreInMemory::new();
        in_memory.add_trust_anchor(c.newroot.clone());
        in_memory.add_distrusted_certificate_by_spki(c.newroot.tbs().spki_tlv.to_vec());
        assert_eq!(
            CertificateTrust::for_distrusted().to_debug_string(),
            in_memory.get_trust(&c.newroot).to_debug_string()
        );
    }

    #[test]
    fn is_empty_clear() {
        let c = key_rollover_certs();
        let mut in_memory = TrustStoreInMemory::new();
        assert!(in_memory.is_empty());
        in_memory.add_trust_anchor(c.oldroot.clone());
        assert!(!in_memory.is_empty());
        in_memory.clear();
        assert!(in_memory.is_empty());
        // A relative OID of 42.
        let mtc_anchor = anchor(&[42], Vec::new());
        assert!(mtc_anchor.is_valid());
        assert!(in_memory.add_mtc_trust_anchor(mtc_anchor));
        assert!(!in_memory.is_empty());
        in_memory.clear();
        assert!(in_memory.is_empty());
    }

    #[test]
    fn mtc_anchors() {
        let mut in_memory = TrustStoreInMemory::new();
        const VALID_CA_ID: &[u8] = &[42];
        const VALID_CA_ID_2: &[u8] = &[43];
        let (a, b, c) = (subtree(0, 4), subtree(0, 6), subtree(8, 9));
        let valid_subtrees = logs(&[(1, &[a, b, c])]);
        {
            let valid_anchor = anchor(VALID_CA_ID, valid_subtrees.clone());
            assert!(valid_anchor.is_valid());
            assert_eq!(valid_anchor.ca_id(), VALID_CA_ID);
            assert!(in_memory.add_mtc_trust_anchor(valid_anchor));
        }
        {
            // Another anchor with the same CA ID.
            let a = anchor(VALID_CA_ID, logs(&[(1, &[subtree(16, 17)])]));
            assert!(a.is_valid());
            assert!(!in_memory.add_mtc_trust_anchor(a));
        }
        {
            // The high bit says more bytes follow, and none do.
            let invalid_anchor = anchor(&[255], valid_subtrees.clone());
            assert!(!invalid_anchor.is_valid());
            assert!(!in_memory.add_mtc_trust_anchor(invalid_anchor));
        }
        for invalid in [
            logs(&[(1, &[b, a, c])]),
            logs(&[(1, &[subtree(4, 9)])]),
            logs(&[(2, &[a]), (1, &[b])]),
            logs(&[(1, &[a]), (1, &[b])]),
        ] {
            let invalid_anchor = anchor(VALID_CA_ID_2, invalid);
            assert!(!invalid_anchor.is_valid());
            assert!(!in_memory.add_mtc_trust_anchor(invalid_anchor));
        }
        {
            let valid_anchor = anchor(VALID_CA_ID_2, logs(&[(1, &[a, c]), (2, &[b])]));
            assert!(valid_anchor.is_valid());
            assert!(in_memory.add_mtc_trust_anchor(valid_anchor));
        }
    }

    #[test]
    fn contains_mtc_anchor() {
        let mut in_memory1 = TrustStoreInMemory::new();
        let mut in_memory2 = TrustStoreInMemory::new();
        let anchor1 = anchor(&[42], Vec::new());
        let anchor1_dup = anchor(&[42], Vec::new());
        let anchor2 = anchor(&[43], Vec::new());
        let anchor2_dup = anchor(&[43], Vec::new());
        assert!(in_memory1.add_mtc_trust_anchor(anchor1.clone()));
        assert!(in_memory2.add_mtc_trust_anchor(anchor2.clone()));
        assert!(in_memory1.contains_mtc_anchor(&anchor1));
        assert!(in_memory1.contains_mtc_anchor(&anchor1_dup));
        assert!(!in_memory1.contains_mtc_anchor(&anchor2));
        assert!(in_memory2.contains_mtc_anchor(&anchor2));
        assert!(in_memory2.contains_mtc_anchor(&anchor2_dup));
        assert!(!in_memory2.contains_mtc_anchor(&anchor1));
    }
}
