//! Chromium net/cert/internal/platform_trust_store.h at 159.0.8154.112: the person's own trust settings, which
//! SystemTrustStoreChrome asks before the Chrome Root Store. Chromium's implementations (TrustStoreNSS,
//! TrustStoreWin, TrustStoreMac) ask the OS on every GetTrust and SyncGetIssuersOf. Each of their answers is a
//! function of the certificate's DER and the OS store's contents, so here a sandboxed reader per OS writes, for
//! every certificate the OS store holds, GetTrust's answer and whether SyncGetIssuersOf returns it, and this one
//! store answers from that snapshot on every platform.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::platform_trust_snapshot::{
    IssuerNameMatch, PlatformTrustSnapshot, PlatformTrustSnapshotError,
};
use crate::cert::x509_util::default_parse_certificate_options;
use crate::pki::cert_errors::CertErrors;
use crate::pki::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::trust_store::{CertificateTrust, TrustStore};

impl IssuerNameMatch {
    /// The key a candidate issuer is filed under.
    fn subject_key(self, cert: &ParsedCertificate) -> &[u8] {
        match self {
            Self::Exact => cert.subject_tlv(),
            Self::Normalized => cert.normalized_subject(),
        }
    }

    /// The key `cert`'s issuers are looked up by.
    fn issuer_key(self, cert: &ParsedCertificate) -> &[u8] {
        match self {
            Self::Exact => cert.issuer_tlv(),
            Self::Normalized => cert.normalized_issuer(),
        }
    }
}

/// A TrustStore over a PlatformTrustSnapshot: GetTrust by exact DER, SyncGetIssuersOf by the snapshot's name
/// match, in record order.
pub struct PlatformTrustStore {
    issuer_name_match: IssuerNameMatch,
    /// Every record's certificate, by DER, with its trust.
    trust: BTreeMap<Arc<[u8]>, CertificateTrust>,
    /// The issuer records' certificates, filed by IssuerNameMatch::subject_key, each list in record order.
    issuers: BTreeMap<Vec<u8>, ParsedCertificateList>,
}

impl PlatformTrustStore {
    /// The store `snapshot` describes, or UnparsableCertificate naming the first record whose certificate does
    /// not parse; the snapshot's other rules held when it was made.
    pub fn new(snapshot: &PlatformTrustSnapshot) -> Result<Self, PlatformTrustSnapshotError> {
        let mut store = Self {
            issuer_name_match: snapshot.issuer_name_match(),
            trust: BTreeMap::new(),
            issuers: BTreeMap::new(),
        };
        for (index, record) in snapshot.records().iter().enumerate() {
            let cert = ParsedCertificate::create(
                record.der.clone(),
                &default_parse_certificate_options(),
                &mut CertErrors::new(),
            )
            .ok_or(PlatformTrustSnapshotError::UnparsableCertificate(index))?;
            let earlier = store.trust.insert(record.der.clone(), record.trust);
            debug_assert!(
                earlier.is_none(),
                "PlatformTrustSnapshot::new refuses a certificate held twice, as record {index} is"
            );
            if record.issuer {
                let key = store.issuer_name_match.subject_key(&cert).to_vec();
                store.issuers.entry(key).or_default().push(cert);
            }
        }
        Ok(store)
    }

    /// The store of a platform whose person added nothing.
    pub fn empty() -> Self {
        Self::new(&PlatformTrustSnapshot::empty())
            .expect("an empty snapshot holds no certificate to parse")
    }

    /// GetTrust: the record's trust for a certificate with `cert`'s DER, Unspecified when there is none.
    pub fn trust(&self, cert: &ParsedCertificate) -> CertificateTrust {
        self.trust
            .get(cert.der_cert())
            .copied()
            .unwrap_or(CertificateTrust::for_unspecified())
    }
}

impl CertIssuerSource for PlatformTrustStore {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        if let Some(found) = self.issuers.get(self.issuer_name_match.issuer_key(cert)) {
            issuers.extend(found.iter().cloned());
        }
    }

    fn async_get_issuers_of(
        &mut self,
        _cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        None
    }
}

/// GetTrustedMTCIssuerOf keeps the trait's None: TrustStoreNSS, TrustStoreWin and TrustStoreMac hold no MTC anchor.
impl TrustStore for PlatformTrustStore {
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        self.trust(cert)
    }
}

/// BoringSSL pki/trust_store_collection_unittest.cc at 7968531b, case for case, its TrustStoreInMemory stores
/// PlatformTrustStores whose records are all issuers; an issuer comes back as a certificate parsed from the
/// snapshot, so it is compared by DER. Then this port's own cases for the snapshot's rules.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::time::Time;
    use crate::cert::internal::platform_trust_snapshot::PlatformTrustRecord;
    use crate::pki::test_helpers::read_cert_chain_from_file;
    use crate::pki::trust_store_collection::TrustStoreCollection;
    use crate::ssl::bytestring::{CBS_ASN1_PRINTABLESTRING, CBS_ASN1_UTF8STRING};
    use crate::test::cert_builder::{CertBuilder, build_name_with_common_name_of_type};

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

    fn record(
        cert: &ParsedCertificate,
        trust: CertificateTrust,
        issuer: bool,
    ) -> PlatformTrustRecord {
        PlatformTrustRecord {
            der: cert.cert_buffer().clone(),
            trust,
            issuer,
        }
    }

    fn snapshot(
        issuer_name_match: IssuerNameMatch,
        records: Vec<PlatformTrustRecord>,
    ) -> PlatformTrustSnapshot {
        PlatformTrustSnapshot::new(issuer_name_match, records).expect("a well-formed snapshot")
    }

    /// A store of trust anchors and distrusted certificates, every one an issuer, as TrustStoreInMemory holds them.
    fn store(
        anchors: &[&Arc<ParsedCertificate>],
        distrusted: &[&Arc<ParsedCertificate>],
    ) -> PlatformTrustStore {
        let records = anchors
            .iter()
            .map(|c| record(c, CertificateTrust::for_trust_anchor(), true))
            .chain(
                distrusted
                    .iter()
                    .map(|c| record(c, CertificateTrust::for_distrusted(), true)),
            )
            .collect();
        PlatformTrustStore::new(&snapshot(IssuerNameMatch::Exact, records))
            .expect("a well-formed snapshot")
    }

    fn ders(certs: &[Arc<ParsedCertificate>]) -> Vec<&[u8]> {
        certs.iter().map(|c| c.der_cert()).collect()
    }

    fn debug(trust: CertificateTrust) -> String {
        trust.to_debug_string()
    }

    #[test]
    fn one_store() {
        let c = certs();
        let mut issuers = ParsedCertificateList::new();
        let mut platform = store(&[&c.newroot], &[]);
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut platform);
        collection.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(ders(&issuers), [c.newroot.der_cert()]);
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
        let mut issuers = vec![c.target.clone(); 3];
        let mut platform = store(&[&c.newroot], &[]);
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut platform);
        collection.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(4, issuers.len());
        assert_eq!(c.newroot.der_cert(), issuers[3].der_cert());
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
        let mut platform1 = store(&[&c.newroot], &[]);
        let mut platform2 = store(&[&c.oldroot], &[]);
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut platform1);
        collection.add_trust_store(&mut platform2);
        collection.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(ders(&issuers), [c.newroot.der_cert(), c.oldroot.der_cert()]);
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
        let mut platform1 = store(&[&c.newroot], &[&c.oldintermediate]);
        let mut platform2 = store(&[&c.oldintermediate], &[&c.newroot]);
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut platform1);
        collection.add_trust_store(&mut platform2);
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

    /// This port's own: a subject's issuers come back in record order, which the reader writes as the platform's
    /// own SyncGetIssuersOf returns them.
    #[test]
    fn issuers_in_record_order() {
        let c = certs();
        assert_eq!(c.newroot.subject_tlv(), c.oldroot.subject_tlv());
        for order in [[&c.newroot, &c.oldroot], [&c.oldroot, &c.newroot]] {
            let mut issuers = ParsedCertificateList::new();
            store(&order, &[]).sync_get_issuers_of(&c.newintermediate, &mut issuers);
            assert_eq!(ders(&issuers), [order[0].der_cert(), order[1].der_cert()]);
        }
    }

    /// This port's own: a record that is not an issuer, as Windows' Disallowed and TrustedPeople certificates are,
    /// answers GetTrust and is never returned as an issuer; an issuer-only record answers Unspecified.
    #[test]
    fn trust_and_issuer_are_independent() {
        let c = certs();
        let mut platform = PlatformTrustStore::new(&snapshot(
            IssuerNameMatch::Exact,
            vec![
                record(&c.newroot, CertificateTrust::for_distrusted(), false),
                record(&c.oldroot, CertificateTrust::for_unspecified(), true),
            ],
        ))
        .expect("a well-formed snapshot");
        let mut issuers = ParsedCertificateList::new();
        platform.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert_eq!(ders(&issuers), [c.oldroot.der_cert()]);
        assert!(platform.get_trust(&c.newroot).is_distrusted());
        assert!(platform.get_trust(&c.oldroot).has_unspecified_trust());
        assert!(platform.get_trusted_mtc_issuer_of(&c.target).is_none());
    }

    /// This port's own: an issuer named by the same normalized name in other bytes, a UTF8String CN against a
    /// PrintableString one, is found under Normalized and not under Exact.
    #[test]
    fn issuer_name_match() {
        let (leaf, root) = CertBuilder::create_simple_chain2(Time::from_time_t(1_765_000_000));
        root.set_subject_tlv(&build_name_with_common_name_of_type(
            "Root",
            CBS_ASN1_UTF8STRING,
        ));
        let leaf = ParsedCertificate::create(
            leaf.get_cert_buffer(),
            &default_parse_certificate_options(),
            &mut CertErrors::new(),
        )
        .expect("a built certificate parses");
        let printable = CertBuilder::from_cert(&root.get_cert_buffer(), None);
        printable.set_subject_tlv(&build_name_with_common_name_of_type(
            "Root",
            CBS_ASN1_PRINTABLESTRING,
        ));
        let printable = ParsedCertificate::create(
            printable.get_cert_buffer(),
            &default_parse_certificate_options(),
            &mut CertErrors::new(),
        )
        .expect("a built certificate parses");
        assert_ne!(printable.subject_tlv(), leaf.issuer_tlv());
        assert_eq!(printable.normalized_subject(), leaf.normalized_issuer());

        for (issuer_name_match, found) in [
            (IssuerNameMatch::Exact, 0),
            (IssuerNameMatch::Normalized, 1),
        ] {
            let mut platform = PlatformTrustStore::new(&snapshot(
                issuer_name_match,
                vec![record(
                    &printable,
                    CertificateTrust::for_trust_anchor(),
                    true,
                )],
            ))
            .expect("a well-formed snapshot");
            let mut issuers = ParsedCertificateList::new();
            platform.sync_get_issuers_of(&leaf, &mut issuers);
            assert_eq!(issuers.len(), found, "{issuer_name_match:?}");
        }
    }

    /// This port's own: a certificate DefaultParseCertificateOptions rejects is refused by its index, and the
    /// empty snapshot makes a store.
    #[test]
    fn unparsable_certificates_are_refused() {
        let c = certs();
        let anchor = CertificateTrust::for_trust_anchor();
        let garbage = PlatformTrustRecord {
            der: Arc::from(&b"\x30\x00"[..]),
            trust: anchor,
            issuer: false,
        };
        assert_eq!(
            PlatformTrustStore::new(&snapshot(
                IssuerNameMatch::Exact,
                vec![record(&c.newroot, anchor, true), garbage]
            ))
            .err(),
            Some(PlatformTrustSnapshotError::UnparsableCertificate(1))
        );
        let mut empty = PlatformTrustStore::empty();
        let mut issuers = ParsedCertificateList::new();
        empty.sync_get_issuers_of(&c.newintermediate, &mut issuers);
        assert!(issuers.is_empty());
        assert!(empty.get_trust(&c.newroot).has_unspecified_trust());
    }
}
