//! CertIssuerSourceStatic (BoringSSL pki/cert_issuer_source_static.cc): a fixed set of certificates, such as the
//! intermediates a server sent, answered synchronously by normalized subject.
//!
//! Each subject's certificates are a list in insertion order, which is what Chrome 155's libc++ (97b436da, its
//! DEPS libcxx_revision) unordered_multimap returns for equal keys; the path builder's stable sort keeps that
//! order among equally ranked issuers.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};

#[derive(Default)]
pub struct CertIssuerSourceStatic {
    /// Normalized subject to the certificates with it, in insertion order.
    intermediates: BTreeMap<Vec<u8>, Vec<Arc<ParsedCertificate>>>,
    size: usize,
}

impl CertIssuerSourceStatic {
    pub fn new() -> Self {
        Self::default()
    }

    /// AddCert: `cert` is among the certificates this source provides.
    pub fn add_cert(&mut self, cert: Arc<ParsedCertificate>) {
        self.intermediates
            .entry(cert.normalized_subject().to_vec())
            .or_default()
            .push(cert);
        self.size += 1;
    }

    pub fn clear(&mut self) {
        self.intermediates.clear();
        self.size = 0;
    }

    /// Certs: every certificate added. BoringSSL's order across subjects is its hash map's, which no caller may
    /// rely on; here it is by subject.
    pub fn certs(&self) -> ParsedCertificateList {
        self.intermediates.values().flatten().cloned().collect()
    }

    pub fn size(&self) -> usize {
        self.size
    }
}

impl CertIssuerSource for CertIssuerSourceStatic {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        if let Some(certs) = self.intermediates.get(cert.normalized_issuer()) {
            issuers.extend(certs.iter().cloned());
        }
    }

    /// AsyncGetIssuersOf: a static source never answers asynchronously.
    fn async_get_issuers_of(
        &mut self,
        _cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        None
    }
}

/// pki/cert_issuer_source_static_unittest.cc at b780f192 with the typed suites it instantiates from
/// cert_issuer_source_sync_unittest.h (CertIssuerSourceSyncTest and CertIssuerSourceSyncNormalizationTest;
/// CertIssuerSourceSyncNotNormalizedTest is left uninstantiated there), case for case.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::cert_errors::CertErrors;
    use crate::pki::parse_certificate::ParseCertificateOptions;
    use crate::pki::test_helpers::{read_cert_from_file, read_test_data_from_pem_file, required};

    /// ReadTestCert: the file's CERTIFICATE block, parsed.
    fn read_test_cert(file_name: &str) -> Arc<ParsedCertificate> {
        let path = format!("testdata/cert_issuer_source_static_unittest/{file_name}");
        let blocks = read_test_data_from_pem_file(&path, &[required("CERTIFICATE")]);
        let mut errors = CertErrors::new();
        ParsedCertificate::create(
            Arc::from(blocks["CERTIFICATE"].as_slice()),
            &ParseCertificateOptions::default(),
            &mut errors,
        )
        .unwrap_or_else(|| {
            panic!(
                "ParsedCertificate::Create() failed:\n{}",
                errors.to_debug_string()
            )
        })
    }

    /// CertIssuerSourceSyncTest's fixture, with CertIssuerSourceStaticTestDelegate's source.
    struct SyncTest {
        source: CertIssuerSourceStatic,
        root: Arc<ParsedCertificate>,
        i1_1: Arc<ParsedCertificate>,
        i1_2: Arc<ParsedCertificate>,
        i2: Arc<ParsedCertificate>,
        i3_1: Arc<ParsedCertificate>,
        i3_2: Arc<ParsedCertificate>,
        c1: Arc<ParsedCertificate>,
        c2: Arc<ParsedCertificate>,
        d: Arc<ParsedCertificate>,
        e1: Arc<ParsedCertificate>,
        e2: Arc<ParsedCertificate>,
    }

    impl SyncTest {
        fn set_up() -> Self {
            Self {
                source: CertIssuerSourceStatic::new(),
                root: read_test_cert("root.pem"),
                i1_1: read_test_cert("i1_1.pem"),
                i1_2: read_test_cert("i1_2.pem"),
                i2: read_test_cert("i2.pem"),
                i3_1: read_test_cert("i3_1.pem"),
                i3_2: read_test_cert("i3_2.pem"),
                c1: read_test_cert("c1.pem"),
                c2: read_test_cert("c2.pem"),
                d: read_test_cert("d.pem"),
                e1: read_test_cert("e1.pem"),
                e2: read_test_cert("e2.pem"),
            }
        }

        fn add_all_certs(&mut self) {
            for cert in [
                &self.root, &self.i1_1, &self.i1_2, &self.i2, &self.i3_1, &self.i3_2, &self.c1,
                &self.c2, &self.d, &self.e1, &self.e2,
            ] {
                self.source.add_cert(cert.clone());
            }
        }

        /// IssuersMatch: the source's issuers of `cert` are `expected_matches`, compared as sorted DER.
        fn issuers_match(
            &mut self,
            cert: &ParsedCertificate,
            expected_matches: &[&Arc<ParsedCertificate>],
        ) {
            let mut matches = ParsedCertificateList::new();
            self.source.sync_get_issuers_of(cert, &mut matches);
            let mut der_result_matches: Vec<&[u8]> = matches.iter().map(|c| c.der_cert()).collect();
            der_result_matches.sort();
            let mut der_expected_matches: Vec<&[u8]> =
                expected_matches.iter().map(|c| c.der_cert()).collect();
            der_expected_matches.sort();
            assert_eq!(der_expected_matches, der_result_matches);
        }
    }

    #[test]
    fn no_match() {
        let mut t = SyncTest::set_up();
        t.source.add_cert(t.root.clone());
        let c1 = t.c1.clone();
        t.issuers_match(&c1, &[]);
    }

    #[test]
    fn one_match() {
        let mut t = SyncTest::set_up();
        t.add_all_certs();
        let (i1_1, root, d, i2) = (t.i1_1.clone(), t.root.clone(), t.d.clone(), t.i2.clone());
        t.issuers_match(&i1_1, &[&root]);
        t.issuers_match(&d, &[&i2]);
    }

    #[test]
    fn multiple_matches() {
        let mut t = SyncTest::set_up();
        t.add_all_certs();
        let (e1, e2, i3_1, i3_2) = (t.e1.clone(), t.e2.clone(), t.i3_1.clone(), t.i3_2.clone());
        t.issuers_match(&e1, &[&i3_1, &i3_2]);
        t.issuers_match(&e2, &[&i3_1, &i3_2]);
    }

    /// The issuer of a self-issued certificate is that certificate, when the source holds it.
    #[test]
    fn self_issued() {
        let mut t = SyncTest::set_up();
        t.add_all_certs();
        let root = t.root.clone();
        t.issuers_match(&root, &[&root]);
    }

    #[test]
    fn is_not_async() {
        let mut t = SyncTest::set_up();
        t.source.add_cert(t.i1_1.clone());
        assert!(t.source.async_get_issuers_of(&t.c1).is_none());
    }

    /// CertIssuerSourceSyncNormalizationTest: issuers match after UTF-8 normalization.
    #[test]
    fn multiple_matches_after_normalization() {
        let mut t = SyncTest::set_up();
        t.add_all_certs();
        let (c1, c2, i1_1, i1_2) = (t.c1.clone(), t.c2.clone(), t.i1_1.clone(), t.i1_2.clone());
        t.issuers_match(&c1, &[&i1_1, &i1_2]);
        t.issuers_match(&c2, &[&i1_1, &i1_2]);
    }

    #[test]
    fn add_certs_get_certs_and_clear() {
        let test_dir = "testdata/cert_issuer_source_static_unittest/";
        let cert1 = read_cert_from_file(&format!("{test_dir}root.pem")).expect("one certificate");
        let cert2 = read_cert_from_file(&format!("{test_dir}i1_1.pem")).expect("one certificate");
        let cert3 = read_cert_from_file(&format!("{test_dir}i1_2.pem")).expect("one certificate");
        // UnorderedElementsAre, by identity.
        let unordered = |certs: ParsedCertificateList, expected: &[&Arc<ParsedCertificate>]| {
            assert_eq!(certs.len(), expected.len());
            for e in expected {
                assert!(certs.iter().any(|c| Arc::ptr_eq(c, e)));
            }
        };
        let mut source = CertIssuerSourceStatic::new();
        assert!(source.certs().is_empty());
        assert_eq!(source.size(), 0);
        source.add_cert(cert1.clone());
        unordered(source.certs(), &[&cert1]);
        assert_eq!(source.size(), 1);
        source.add_cert(cert2.clone());
        unordered(source.certs(), &[&cert1, &cert2]);
        assert_eq!(source.size(), 2);
        source.add_cert(cert3.clone());
        unordered(source.certs(), &[&cert1, &cert2, &cert3]);
        assert_eq!(source.size(), 3);
        source.clear();
        assert!(source.certs().is_empty());
        assert_eq!(source.size(), 0);
    }
}
