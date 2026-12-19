//! net/cert/multi_log_ct_verifier_unittest.cc at 155.0.8059.84 over net/data/ssl/certificates' ct-test-embedded
//! chains. Not ported: the NetLog and histogram assertions (CheckForEmbeddedSCTInNetLog,
//! CountsSingleEmbeddedSCTInOriginsHistogram), as the stack has neither, and ExtractsSCTFromOCSPResponse, which
//! turns kCertificateTransparencyIgnoreOcspScts off and asserts only on the NetLog.

use std::sync::Arc;

use super::ct_log_verifier::CtLogVerifier;
use super::ct_verifier::CtVerifier;
use super::multi_log_ct_verifier::MultiLogCtVerifier;
use super::sct_status_flags::SctVerifyStatus;
use super::signed_certificate_timestamp::Origin;
use super::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use super::x509_certificate::X509Certificate;
use crate::base::time::{Time, TimeDelta};
use crate::test::cert_test_util::create_certificate_chain_from_file;
use crate::test::ct_test_util::*;

const LOG_DESCRIPTION: &str = "somelog";

/// The verification time: the tests' base::Time::Now(), after every test SCT.
fn now() -> Time {
    Time::from_time_t(1_765_000_000)
}

/// MultiLogCTVerifierTest's fixture.
struct Fixture {
    verifier: MultiLogCtVerifier,
    chain: Arc<X509Certificate>,
    embedded_sct_chain: Arc<X509Certificate>,
}

fn set_up() -> Fixture {
    let log = CtLogVerifier::create(&get_test_public_key(), LOG_DESCRIPTION.into())
        .expect("the test log's key");
    let chain = X509Certificate::create_from_buffer(get_der_encoded_x509_cert().into(), Vec::new())
        .expect("the test certificate parses");
    Fixture {
        verifier: MultiLogCtVerifier::new(&[log]),
        chain,
        embedded_sct_chain: create_certificate_chain_from_file("ct-test-embedded-cert.pem"),
    }
}

fn verify(
    verifier: &MultiLogCtVerifier,
    cert: &X509Certificate,
    ocsp: &[u8],
    tls: &[u8],
    current_time: Time,
) -> SignedCertificateTimestampAndStatusList {
    let mut scts = Vec::new();
    verifier.verify(cert, ocsp, tls, current_time, &mut scts);
    scts
}

/// CheckPrecertificateVerification without its NetLog half: one embedded SCT from the test log verifies.
fn check_precertificate_verification(f: &Fixture, chain: &X509Certificate) -> bool {
    let scts = verify(&f.verifier, chain, b"", b"", now());
    check_for_single_verified_sct_in_result(&scts, LOG_DESCRIPTION)
        && check_for_sct_origin(&scts, Origin::Embedded)
}

#[test]
fn verifies_embedded_sct() {
    let f = set_up();
    assert!(check_precertificate_verification(&f, &f.embedded_sct_chain));
}

#[test]
fn verifies_embedded_sct_with_pre_ca() {
    let f = set_up();
    let chain = create_certificate_chain_from_file("ct-test-embedded-with-preca-chain.pem");
    assert!(check_precertificate_verification(&f, &chain));
}

#[test]
fn verifies_embedded_sct_with_intermediate() {
    let f = set_up();
    let chain = create_certificate_chain_from_file("ct-test-embedded-with-intermediate-chain.pem");
    assert!(check_precertificate_verification(&f, &chain));
}

#[test]
fn verifies_embedded_sct_with_intermediate_and_pre_ca() {
    let f = set_up();
    let chain =
        create_certificate_chain_from_file("ct-test-embedded-with-intermediate-preca-chain.pem");
    assert!(check_precertificate_verification(&f, &chain));
}

#[test]
fn verifies_sct_over_x509_cert() {
    let f = set_up();
    let scts = verify(
        &f.verifier,
        &f.chain,
        b"",
        &get_sct_list_for_testing(),
        now(),
    );
    assert!(check_for_single_verified_sct_in_result(
        &scts,
        LOG_DESCRIPTION
    ));
    assert!(check_for_sct_origin(&scts, Origin::FromTlsExtension));
}

#[test]
fn fresh_scts_only_accepted_within_grace_period() {
    let f = set_up();
    let sct_list = get_sct_list_for_testing();

    // The SCT verifies at now().
    let scts = verify(&f.verifier, &f.chain, b"", &sct_list, now());
    assert_eq!(scts.len(), 1);
    let sct_timestamp = scts[0].sct.timestamp;

    // Issued 50 seconds in the future, it still verifies.
    let graced_scts = verify(
        &f.verifier,
        &f.chain,
        b"",
        &sct_list,
        sct_timestamp - TimeDelta::from_seconds(50),
    );
    assert_eq!(graced_scts.len(), 1);
    assert_eq!(graced_scts[0].status, SctVerifyStatus::Ok);

    // Issued 70 seconds in the future, it does not.
    let too_far_scts = verify(
        &f.verifier,
        &f.chain,
        b"",
        &sct_list,
        sct_timestamp - TimeDelta::from_seconds(70),
    );
    assert_eq!(too_far_scts.len(), 1);
    assert_eq!(too_far_scts[0].status, SctVerifyStatus::InvalidTimestamp);
}

#[test]
fn identifies_sct_from_unknown_log() {
    let f = set_up();
    let scts = verify(
        &f.verifier,
        &f.chain,
        b"",
        &get_sct_list_with_invalid_sct(),
        now(),
    );
    assert_eq!(scts.len(), 1);
    assert_eq!(scts[0].sct.log_description, "");
    assert_eq!(scts[0].status, SctVerifyStatus::LogUnknown);
}

/// IgnoresSCTFromOCSPResponseWhenFlagEnabled at the feature's default: the stapled response adds no SCT.
#[test]
fn ignores_sct_from_ocsp_response_when_flag_enabled() {
    let f = set_up();
    let subject_cert = X509Certificate::create_from_buffer(
        get_der_encoded_fake_ocsp_response_cert().into(),
        vec![get_der_encoded_fake_ocsp_response_issuer_cert().into()],
    )
    .expect("the fake OCSP certificates parse");
    let scts = verify(
        &f.verifier,
        &subject_cert,
        &get_der_encoded_fake_ocsp_response(),
        b"",
        now(),
    );
    assert!(scts.is_empty());
}
