//! TrustStoreCollection (BoringSSL pki/trust_store_collection.cc): several trust stores answering as one. The
//! stores are borrowed for the collection's lifetime, as BoringSSL requires them to outlive it.

use std::sync::Arc;

use super::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::trust_store::{CertificateTrust, MtcAnchor, TrustStore};

#[derive(Default)]
pub struct TrustStoreCollection<'a> {
    stores: Vec<&'a mut dyn TrustStore>,
}

impl<'a> TrustStoreCollection<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    /// AddTrustStore: includes `store`'s results in the combined output, after those already added.
    pub fn add_trust_store(&mut self, store: &'a mut dyn TrustStore) {
        self.stores.push(store);
    }
}

impl CertIssuerSource for TrustStoreCollection<'_> {
    /// SyncGetIssuersOf: each store's issuers, in the order the stores were added.
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        for store in &mut self.stores {
            store.sync_get_issuers_of(cert, issuers);
        }
    }

    fn async_get_issuers_of(
        &mut self,
        _cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        None
    }
}

impl TrustStore for TrustStoreCollection<'_> {
    /// GetTrust: a distrust from any store wins; otherwise the last store with a specified trust answers.
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        let mut result = CertificateTrust::for_unspecified();
        for store in &mut self.stores {
            let cur_trust = store.get_trust(cert);
            if !cur_trust.has_unspecified_trust() {
                result = cur_trust;
                if result.is_distrusted() {
                    break;
                }
            }
        }
        result
    }

    /// GetTrustedMTCIssuerOf: the first store's anchor that issued `cert`.
    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        self.stores
            .iter_mut()
            .find_map(|store| store.get_trusted_mtc_issuer_of(cert))
    }
}

/// pki/trust_store_collection_unittest.cc at b780f192, case for case.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::cert_errors::CertErrors;
    use crate::pki::parse_certificate::ParseCertificateOptions;
    use crate::pki::signature_algorithm::SignatureAlgorithm;
    use crate::pki::test_helpers::read_cert_chain_from_file;
    use crate::pki::trust_store_in_memory::TrustStoreInMemory;

    /// TrustStoreCollectionTest's fixture, from the key-rollover chains.
    struct Certs {
        oldroot: Arc<ParsedCertificate>,
        newroot: Arc<ParsedCertificate>,
        newrootrollover: Arc<ParsedCertificate>,
        target: Arc<ParsedCertificate>,
        oldintermediate: Arc<ParsedCertificate>,
        newintermediate: Arc<ParsedCertificate>,
    }

    fn certs() -> Certs {
        let chain = read_cert_chain_from_file(
            "testdata/verify_certificate_chain_unittest/key-rollover/oldchain.pem",
        );
        assert_eq!(3, chain.len());
        let long = read_cert_chain_from_file(
            "testdata/verify_certificate_chain_unittest/key-rollover/longrolloverchain.pem",
        );
        assert_eq!(5, long.len());
        Certs {
            target: chain[0].clone(),
            oldintermediate: chain[1].clone(),
            oldroot: chain[2].clone(),
            newintermediate: long[1].clone(),
            newroot: long[2].clone(),
            newrootrollover: long[3].clone(),
        }
    }

    fn debug(trust: CertificateTrust) -> String {
        trust.to_debug_string()
    }

    #[test]
    fn no_stores() {
        let c = certs();
        let mut issuers = ParsedCertificateList::new();
        let mut collection = TrustStoreCollection::new();
        collection.sync_get_issuers_of(&c.target, &mut issuers);
        assert!(issuers.is_empty());
    }

    #[test]
    fn one_store() {
        let c = certs();
        let mut issuers = ParsedCertificateList::new();
        let mut in_memory = TrustStoreInMemory::new();
        in_memory.add_trust_anchor(c.newroot.clone());
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut in_memory);
        collection.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(1, issuers.len());
        assert!(Arc::ptr_eq(&c.newroot, &issuers[0]));
        assert_eq!(
            debug(CertificateTrust::for_trust_anchor()),
            debug(collection.get_trust(&c.newroot))
        );
        assert_eq!(
            debug(CertificateTrust::for_unspecified()),
            debug(collection.get_trust(&c.oldroot))
        );
    }

    /// SyncGetIssuersOf appends to its output rather than assigning it.
    #[test]
    fn output_vectors_appended_to() {
        let c = certs();
        // Three entries already present; a default shared_ptr is null in BoringSSL, any certificate here.
        let mut issuers = vec![c.target.clone(); 3];
        let mut in_memory = TrustStoreInMemory::new();
        in_memory.add_trust_anchor(c.newroot.clone());
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut in_memory);
        collection.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(4, issuers.len());
        assert!(Arc::ptr_eq(&c.newroot, &issuers[3]));
        assert_eq!(
            debug(CertificateTrust::for_trust_anchor()),
            debug(collection.get_trust(&c.newroot))
        );
        assert_eq!(
            debug(CertificateTrust::for_unspecified()),
            debug(collection.get_trust(&c.newrootrollover))
        );
    }

    #[test]
    fn two_stores() {
        let c = certs();
        let mut issuers = ParsedCertificateList::new();
        let mut in_memory1 = TrustStoreInMemory::new();
        let mut in_memory2 = TrustStoreInMemory::new();
        in_memory1.add_trust_anchor(c.newroot.clone());
        in_memory2.add_trust_anchor(c.oldroot.clone());
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut in_memory1);
        collection.add_trust_store(&mut in_memory2);
        collection.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(2, issuers.len());
        assert!(Arc::ptr_eq(&c.newroot, &issuers[0]));
        assert!(Arc::ptr_eq(&c.oldroot, &issuers[1]));
        assert_eq!(
            debug(CertificateTrust::for_trust_anchor()),
            debug(collection.get_trust(&c.newroot))
        );
        assert_eq!(
            debug(CertificateTrust::for_trust_anchor()),
            debug(collection.get_trust(&c.oldroot))
        );
        assert_eq!(
            debug(CertificateTrust::for_unspecified()),
            debug(collection.get_trust(&c.newrootrollover))
        );
    }

    /// Trusted in one store and distrusted in the other.
    #[test]
    fn distrust_takes_priority() {
        let c = certs();
        let mut in_memory1 = TrustStoreInMemory::new();
        let mut in_memory2 = TrustStoreInMemory::new();
        in_memory1.add_trust_anchor(c.newroot.clone());
        in_memory2.add_distrusted_certificate_for_test(c.newroot.clone());
        in_memory1.add_distrusted_certificate_for_test(c.oldintermediate.clone());
        in_memory2.add_trust_anchor(c.oldintermediate.clone());
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut in_memory1);
        collection.add_trust_store(&mut in_memory2);
        assert_eq!(
            debug(CertificateTrust::for_distrusted()),
            debug(collection.get_trust(&c.newroot))
        );
        assert_eq!(
            debug(CertificateTrust::for_distrusted()),
            debug(collection.get_trust(&c.oldintermediate))
        );
        assert_eq!(
            debug(CertificateTrust::for_unspecified()),
            debug(collection.get_trust(&c.newrootrollover))
        );
    }

    /// TrustStoreCollectionMtcTest's fixture: verify_unittest/mtc-leaf.pem and two copies whose issuer CA ID
    /// is rewritten. These need not verify; they only differ in issuer.
    fn mtc_leaves() -> [Arc<ParsedCertificate>; 3] {
        let chain = read_cert_chain_from_file("testdata/verify_unittest/mtc-leaf.pem");
        assert_eq!(1, chain.len());
        let mtc_leaf = chain[0].clone();
        let modify_leaf_with_issuer_ca_id = |new_ca_id: &str| {
            // The CA ID in mtc-leaf.pem's issuer name.
            const CA_ID_STR: &str = "32473.1";
            assert_eq!(
                new_ca_id.len(),
                CA_ID_STR.len(),
                "invalid replacement string"
            );
            let mut leaf_der2 = mtc_leaf.der_cert().to_vec();
            let at = leaf_der2
                .windows(CA_ID_STR.len())
                .position(|w| w == CA_ID_STR.as_bytes())
                .expect("CA id not found");
            leaf_der2[at..at + CA_ID_STR.len()].copy_from_slice(new_ca_id.as_bytes());
            let mut errors = CertErrors::new();
            ParsedCertificate::create(
                Arc::from(leaf_der2),
                &ParseCertificateOptions::default(),
                &mut errors,
            )
            .unwrap_or_else(|| panic!("{}", errors.to_debug_string()))
        };
        let mtc_leaf2 = modify_leaf_with_issuer_ca_id("32473.2");
        let mtc_leaf3 = modify_leaf_with_issuer_ca_id("32473.3");
        [mtc_leaf, mtc_leaf2, mtc_leaf3]
    }

    #[test]
    fn mtc_no_stores() {
        let [mtc_leaf, _, _] = mtc_leaves();
        let mut collection = TrustStoreCollection::new();
        assert!(collection.get_trusted_mtc_issuer_of(&mtc_leaf).is_none());
    }

    #[test]
    fn mtc_two_stores() {
        let [mtc_leaf, mtc_leaf2, mtc_leaf3] = mtc_leaves();
        // The ca_key need not be valid for this test.
        let anchor = |ca_id: &[u8]| {
            Arc::new(MtcAnchor::new(
                ca_id,
                SignatureAlgorithm::Mldsa44,
                Vec::new(),
                Vec::new(),
            ))
        };
        let mtc_anchor1 = anchor(&[0x81, 0xfd, 0x59, 0x01]);
        let mtc_anchor2 = anchor(&[0x81, 0xfd, 0x59, 0x02]);
        let mut in_memory1 = TrustStoreInMemory::new();
        let mut in_memory2 = TrustStoreInMemory::new();
        assert!(in_memory1.add_mtc_trust_anchor(mtc_anchor1.clone()));
        assert!(in_memory2.add_mtc_trust_anchor(mtc_anchor2.clone()));
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut in_memory1);
        collection.add_trust_store(&mut in_memory2);
        let found = collection.get_trusted_mtc_issuer_of(&mtc_leaf);
        assert!(Arc::ptr_eq(
            &mtc_anchor1,
            &found.expect("anchor 1 issued mtc_leaf")
        ));
        let found = collection.get_trusted_mtc_issuer_of(&mtc_leaf2);
        assert!(Arc::ptr_eq(
            &mtc_anchor2,
            &found.expect("anchor 2 issued mtc_leaf2")
        ));
        assert!(collection.get_trusted_mtc_issuer_of(&mtc_leaf3).is_none());
    }
}
