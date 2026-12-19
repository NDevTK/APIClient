//! net/cert/ct_objects_extractor_unittest.cc at 155.0.8059.84, case for case, over net/data/ssl/certificates'
//! ct-test-embedded-cert.pem and ct-test-embedded-with-uids.pem and net/test/ct_test_util's vectors.

use std::sync::Arc;

use super::ct_log_verifier::CtLogVerifier;
use super::ct_objects_extractor::{
    extract_embedded_sct_list, extract_sct_list_from_ocsp_response, get_precert_signed_entry,
    get_x509_signed_entry,
};
use super::ct_serialization::{decode_sct_list, decode_signed_certificate_timestamp};
use super::signed_certificate_timestamp::{Origin, SignedCertificateTimestamp, SignedEntryData};
use super::x509_certificate::X509Certificate;
use crate::base::time::{Time, TimeDelta};
use crate::ssl::bytestring::Cbs;
use crate::test::cert_test_util::create_certificate_list_from_file;
use crate::test::ct_test_util::{
    get_default_issuer_key_hash, get_der_encoded_fake_ocsp_response,
    get_der_encoded_fake_ocsp_response_cert, get_der_encoded_fake_ocsp_response_issuer_cert,
    get_der_encoded_x509_cert, get_fake_ocsp_extension_value, get_test_public_key,
    get_test_public_key_id, get_x509_cert_sct,
};

/// CTObjectsExtractorTest's fixture.
struct Fixture {
    precert_chain: Vec<Arc<X509Certificate>>,
    test_cert: Arc<X509Certificate>,
    log: Arc<CtLogVerifier>,
}

fn set_up() -> Fixture {
    let precert_chain = create_certificate_list_from_file("ct-test-embedded-cert.pem");
    assert_eq!(precert_chain.len(), 2);
    let test_cert =
        X509Certificate::create_from_buffer(get_der_encoded_x509_cert().into(), Vec::new())
            .expect("the test certificate parses");
    let log = CtLogVerifier::create(&get_test_public_key(), "testlog".into())
        .expect("the test log's key");
    Fixture {
        precert_chain,
        test_cert,
        log,
    }
}

/// ExtractEmbeddedSCT: the one SCT `cert` embeds.
fn extract_embedded_sct(cert: &X509Certificate) -> SignedCertificateTimestamp {
    let sct_list = extract_embedded_sct_list(cert.cert_buffer()).expect("an embedded list");
    let parsed_scts = decode_sct_list(&sct_list).expect("the list decodes");
    assert_eq!(parsed_scts.len(), 1);
    decode_signed_certificate_timestamp(&mut Cbs::new(parsed_scts[0]), Origin::Embedded)
        .expect("the SCT decodes")
}

#[test]
fn extracts_embedded_sct() {
    let f = set_up();
    let sct = extract_embedded_sct(&f.precert_chain[0]);
    assert_eq!(sct.log_id, get_test_public_key_id());
    assert_eq!(
        sct.timestamp,
        Time::UNIX_EPOCH + TimeDelta::from_milliseconds(1365181456275)
    );
}

/// The extractor skips issuerUniqueID and subjectUniqueID (crbug.com/1199744).
#[test]
fn extract_embedded_sct_list_with_uids() {
    let certs = create_certificate_list_from_file("ct-test-embedded-with-uids.pem");
    assert_eq!(certs.len(), 1);
    let sct = extract_embedded_sct(&certs[0]);
    assert_eq!(sct.log_id, get_test_public_key_id());
    assert_eq!(
        sct.timestamp,
        Time::UNIX_EPOCH + TimeDelta::from_milliseconds(1365181456275)
    );
}

#[test]
fn extract_precert() {
    let f = set_up();
    let entry = get_precert_signed_entry(
        f.precert_chain[0].cert_buffer(),
        f.precert_chain[1].cert_buffer(),
    )
    .expect("a precert entry");
    let SignedEntryData::Precert {
        issuer_key_hash, ..
    } = entry
    else {
        panic!("{entry:?} is not a precert entry");
    };
    assert_eq!(issuer_key_hash[..], get_default_issuer_key_hash());
}

#[test]
fn extract_ordinary_x509_cert() {
    let f = set_up();
    let entry = get_x509_signed_entry(f.test_cert.cert_buffer());
    let SignedEntryData::X509 { leaf_certificate } = entry else {
        panic!("{entry:?} is not an X.509 entry");
    };
    // 718 bytes, as in the serialization tests.
    assert_eq!(leaf_certificate.len(), 718);
}

/// The embedded SCT verifies.
#[test]
fn extracted_sct_verifies() {
    let f = set_up();
    let sct = extract_embedded_sct(&f.precert_chain[0]);
    let entry = get_precert_signed_entry(
        f.precert_chain[0].cert_buffer(),
        f.precert_chain[1].cert_buffer(),
    )
    .expect("a precert entry");
    assert!(f.log.verify(&entry, &sct));
}

/// An SCT delivered beside an ordinary certificate verifies over its X.509 entry.
#[test]
fn complementary_sct_verifies() {
    let f = set_up();
    let sct = get_x509_cert_sct();
    let entry = get_x509_signed_entry(f.test_cert.cert_buffer());
    assert!(f.log.verify(&entry, &sct));
}

fn fake_ocsp_certificate(der: Vec<u8>) -> Arc<X509Certificate> {
    X509Certificate::create_from_buffer(der.into(), Vec::new())
        .expect("the fake OCSP certificates parse")
}

/// ExtractSCTListFromOCSPResponse: the extractor parses OCSP responses.
#[test]
fn extracts_sct_list_from_ocsp_response() {
    let subject_cert = fake_ocsp_certificate(get_der_encoded_fake_ocsp_response_cert());
    let issuer_cert = fake_ocsp_certificate(get_der_encoded_fake_ocsp_response_issuer_cert());
    let fake_sct_list = get_fake_ocsp_extension_value();
    assert!(!fake_sct_list.is_empty());
    assert_eq!(
        extract_sct_list_from_ocsp_response(
            issuer_cert.cert_buffer(),
            subject_cert.serial_number(),
            &get_der_encoded_fake_ocsp_response(),
        ),
        Some(fake_sct_list)
    );
}

/// The serial number must match.
#[test]
fn extract_sct_list_from_ocsp_response_matches_serial() {
    let f = set_up();
    let issuer_cert = fake_ocsp_certificate(get_der_encoded_fake_ocsp_response_issuer_cert());
    assert_eq!(
        extract_sct_list_from_ocsp_response(
            issuer_cert.cert_buffer(),
            f.test_cert.serial_number(),
            &get_der_encoded_fake_ocsp_response(),
        ),
        None
    );
}

/// The issuer must match: the test certificate did not issue the subject.
#[test]
fn extract_sct_list_from_ocsp_response_matches_issuer() {
    let f = set_up();
    let subject_cert = fake_ocsp_certificate(get_der_encoded_fake_ocsp_response_cert());
    assert_eq!(
        extract_sct_list_from_ocsp_response(
            f.test_cert.cert_buffer(),
            subject_cert.serial_number(),
            &get_der_encoded_fake_ocsp_response(),
        ),
        None
    );
}
