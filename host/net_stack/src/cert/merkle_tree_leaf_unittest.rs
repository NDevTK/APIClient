//! net/cert/merkle_tree_leaf_unittest.cc at 159.0.8154.112, case for case.

use std::sync::Arc;

use super::merkle_tree_leaf::{get_merkle_tree_leaf, hash_merkle_tree_leaf};
use super::signed_certificate_timestamp::{Origin, SignedCertificateTimestamp, SignedEntryData};
use super::x509_certificate::X509Certificate;
use crate::test::cert_test_util::create_certificate_chain_from_file;
use crate::test::ct_test_util::*;

/// MerkleTreeLeafTest's fixture.
struct Fixture {
    x509_sct: SignedCertificateTimestamp,
    precert_sct: SignedCertificateTimestamp,
    test_cert: Arc<X509Certificate>,
    test_precert: Arc<X509Certificate>,
}

fn set_up() -> Fixture {
    let test_cert =
        X509Certificate::create_from_buffer(get_der_encoded_x509_cert().into(), Vec::new())
            .expect("the test certificate parses");
    let x509_sct = SignedCertificateTimestamp {
        origin: Origin::FromOcspResponse,
        ..(*get_x509_cert_sct()).clone()
    };
    let test_precert = create_certificate_chain_from_file("ct-test-embedded-cert.pem");
    assert_eq!(test_precert.intermediate_buffers().len(), 1);
    let precert_sct = SignedCertificateTimestamp {
        origin: Origin::Embedded,
        ..(*get_precert_sct()).clone()
    };
    Fixture {
        x509_sct,
        precert_sct,
        test_cert,
        test_precert,
    }
}

#[test]
fn creates_for_x509_cert() {
    let f = set_up();
    let leaf = get_merkle_tree_leaf(&f.test_cert, &f.x509_sct).expect("a leaf");
    let SignedEntryData::X509 { leaf_certificate } = &leaf.signed_entry else {
        panic!("{:?} is not an X.509 entry", leaf.signed_entry);
    };
    assert!(!leaf_certificate.is_empty());
    assert_eq!(leaf.timestamp, f.x509_sct.timestamp);
    assert_eq!(leaf.extensions, f.x509_sct.extensions);
}

#[test]
fn creates_for_precert() {
    let f = set_up();
    let leaf = get_merkle_tree_leaf(&f.test_precert, &f.precert_sct).expect("a leaf");
    let SignedEntryData::Precert {
        tbs_certificate, ..
    } = &leaf.signed_entry
    else {
        panic!("{:?} is not a precert entry", leaf.signed_entry);
    };
    assert!(!tbs_certificate.is_empty());
    assert_eq!(leaf.timestamp, f.precert_sct.timestamp);
    assert_eq!(leaf.extensions, f.precert_sct.extensions);
}

#[test]
fn does_not_create_for_embedded_sct_but_not_precert() {
    let f = set_up();
    assert!(get_merkle_tree_leaf(&f.test_cert, &f.precert_sct).is_none());
}

// The expected hashes are sha256sum of a zero byte and the leaves CtSerialization's
// EncodesLogEntryFor{X509Cert,Precert} wrote.

#[test]
fn hash_for_x509_cert() {
    assert_eq!(
        hash_merkle_tree_leaf(&get_x509_cert_tree_leaf()).map(|h| h.to_vec()),
        Some(hex_decode(
            "452da788b3b8d15872ff0bb0777354b2a7f1c1887b5633201e762ba5a4b143fc"
        ))
    );
}

#[test]
fn hash_for_precert() {
    assert_eq!(
        hash_merkle_tree_leaf(&get_precert_tree_leaf()).map(|h| h.to_vec()),
        Some(hex_decode(
            "257ae85f08810445511e35e33f7aee99ee19407971e35e95822bbf42a74be223"
        ))
    );
}
