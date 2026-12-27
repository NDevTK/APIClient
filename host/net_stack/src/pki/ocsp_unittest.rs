//! BoringSSL pki/ocsp_unittest.cc at 7968531b, case for case: CheckOCSPTest.FromFile over each file of
//! pki/testdata/ocsp_unittest, and CreateOCSPGetURLTest.Basic over each responder URL.

use std::sync::Arc;

use crate::base::base64::{Base64DecodePolicy, base64_decode};

use super::cert_errors::CertErrors;
use super::ocsp::{
    OcspRevocationStatus, OcspVerifyResponseStatus, check_ocsp, check_ocsp_der,
    create_ocsp_get_url, create_ocsp_request,
};
use super::parse_certificate::ParseCertificateOptions;
use super::parsed_certificate::ParsedCertificate;
use super::signature_algorithm::SignatureAlgorithm;
use super::test_helpers::{SigAlgCheckerDelegate, read_test_data_from_pem_file, required};

const OCSP_AGE_ONE_WEEK: i64 = 7 * 24 * 60 * 60;

/// Mar 5 00:00:00 2017 GMT.
const VERIFY_TIME: i64 = 1488672000;

fn file_path(file_name: &str) -> String {
    format!("testdata/ocsp_unittest/{file_name}")
}

/// ParseCertificate, accepting an invalid serial number for good_response_invalid_serial.
fn parse_certificate(data: &[u8]) -> Arc<ParsedCertificate> {
    let mut errors = CertErrors::new();
    let options = ParseCertificateOptions {
        allow_invalid_serial_numbers: true,
    };
    ParsedCertificate::create(Arc::from(data), &options, &mut errors)
        .unwrap_or_else(|| panic!("{}", errors.to_debug_string()))
}

use OcspRevocationStatus::{Good, Revoked, Unknown};
use OcspVerifyResponseStatus::*;

const TEST_PARAMS: &[(&str, OcspRevocationStatus, OcspVerifyResponseStatus)] = &[
    ("good_response.pem", Good, Provided),
    ("good_response_sha256.pem", Good, Provided),
    ("good_response_invalid_serial.pem", Good, Provided),
    ("no_response.pem", Unknown, NoMatchingResponse),
    ("malformed_request.pem", Unknown, ErrorResponse),
    ("bad_status.pem", Unknown, ParseResponseError),
    ("bad_ocsp_type.pem", Unknown, ParseResponseError),
    ("bad_signature.pem", Unknown, Provided),
    ("ocsp_sign_direct.pem", Good, Provided),
    ("ocsp_sign_indirect.pem", Good, Provided),
    ("ocsp_sign_indirect_missing.pem", Unknown, Provided),
    ("ocsp_sign_bad_indirect.pem", Unknown, Provided),
    (
        "ocsp_sign_bad_indirect_critical_extension.pem",
        Unknown,
        Provided,
    ),
    ("ocsp_sign_bad_indirect_wrong_issuer.pem", Unknown, Provided),
    ("ocsp_sign_bad_indirect_expired.pem", Unknown, Provided),
    ("ocsp_extra_certs.pem", Good, Provided),
    ("has_version.pem", Good, Provided),
    ("responder_name.pem", Good, Provided),
    ("responder_id.pem", Good, Provided),
    ("has_extension.pem", Good, Provided),
    ("good_response_next_update.pem", Good, Provided),
    ("revoke_response.pem", Revoked, Provided),
    ("revoke_response_reason.pem", Revoked, Provided),
    ("unknown_response.pem", Unknown, Provided),
    ("multiple_response.pem", Unknown, Provided),
    ("other_response.pem", Unknown, NoMatchingResponse),
    ("has_single_extension.pem", Good, Provided),
    (
        "has_critical_single_extension.pem",
        Unknown,
        UnhandledCriticalExtension,
    ),
    (
        "has_critical_response_extension.pem",
        Unknown,
        UnhandledCriticalExtension,
    ),
    ("has_critical_ct_extension.pem", Good, Provided),
    ("missing_response.pem", Unknown, NoMatchingResponse),
    ("stale_response.pem", Unknown, InvalidDate),
    ("future_response.pem", Unknown, InvalidDate),
    ("old_response.pem", Unknown, InvalidDate),
    ("produced_early_response.pem", Unknown, BadProducedAt),
    ("produced_late_response.pem", Unknown, BadProducedAt),
    ("invalid_response.pem", Unknown, ParseResponseError),
    ("invalid_response_data.pem", Unknown, ParseResponseDataError),
    ("multiple_response_good_revoked.pem", Revoked, Provided),
    // A SingleResponse that does not parse ends the search with none matched.
    (
        "good_response_invalid_status.pem",
        Unknown,
        NoMatchingResponse,
    ),
    (
        "revoke_response_invalid_status.pem",
        Unknown,
        NoMatchingResponse,
    ),
    (
        "unknown_response_invalid_status.pem",
        Unknown,
        NoMatchingResponse,
    ),
];

/// FromFile for one file: CheckOCSP's two answers, and CreateOCSPRequest against the file's request. Each
/// difference is returned.
fn from_file(
    file_name: &str,
    expected_revocation_status: OcspRevocationStatus,
    expected_response_status: OcspVerifyResponseStatus,
) -> Vec<String> {
    let blocks = read_test_data_from_pem_file(
        &file_path(file_name),
        &[
            required("OCSP RESPONSE"),
            required("CA CERTIFICATE"),
            required("CERTIFICATE"),
            required("OCSP REQUEST"),
        ],
    );
    let result = check_ocsp_der(
        &blocks["OCSP RESPONSE"],
        &blocks["CERTIFICATE"],
        &blocks["CA CERTIFICATE"],
        VERIFY_TIME,
        Some(OCSP_AGE_ONE_WEEK),
    );
    let mut failures = Vec::new();
    if result.revocation_status != expected_revocation_status
        || result.response_status != expected_response_status
    {
        failures.push(format!(
            "{file_name}: {:?} {:?}, expected {expected_revocation_status:?} {expected_response_status:?}",
            result.revocation_status, result.response_status
        ));
    }
    let cert = parse_certificate(&blocks["CERTIFICATE"]);
    let issuer = parse_certificate(&blocks["CA CERTIFICATE"]);
    let encoded_request = create_ocsp_request(&cert, &issuer).expect("CreateOCSPRequest succeeds");
    if encoded_request != blocks["OCSP REQUEST"] {
        failures.push(format!(
            "{file_name}: CreateOCSPRequest differs from the file's OCSP REQUEST"
        ));
    }
    failures
}

#[test]
fn check_ocsp_from_file() {
    let failures: Vec<String> = TEST_PARAMS
        .iter()
        .flat_map(|&(file, revocation, response)| from_file(file, revocation, response))
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// CheckOCSPDelegateTest.FromFile: the delegate's algorithms bound the response's signature and, for an
/// authorized responder, its certificate's. good_response.pem is signed with SHA-1, good_response_sha256.pem with
/// SHA-256, and ocsp_sign_indirect.pem with SHA-1 by a responder whose certificate is signed with SHA-256.
#[test]
fn check_ocsp_delegate_from_file() {
    use SignatureAlgorithm::{RsaPkcs1Sha1, RsaPkcs1Sha256};
    for (file_name, allowed, expected_revocation_status) in [
        ("good_response.pem", &[RsaPkcs1Sha1][..], Good),
        ("good_response.pem", &[RsaPkcs1Sha256], Unknown),
        ("good_response_sha256.pem", &[RsaPkcs1Sha1], Unknown),
        ("good_response_sha256.pem", &[RsaPkcs1Sha256], Good),
        (
            "ocsp_sign_indirect.pem",
            &[RsaPkcs1Sha1, RsaPkcs1Sha256],
            Good,
        ),
        ("ocsp_sign_indirect.pem", &[RsaPkcs1Sha1], Unknown),
    ] {
        let blocks = read_test_data_from_pem_file(
            &file_path(file_name),
            &[
                required("OCSP RESPONSE"),
                required("CA CERTIFICATE"),
                required("CERTIFICATE"),
            ],
        );
        let result = check_ocsp(
            &blocks["OCSP RESPONSE"],
            &parse_certificate(&blocks["CERTIFICATE"]),
            &parse_certificate(&blocks["CA CERTIFICATE"]),
            VERIFY_TIME,
            Some(OCSP_AGE_ONE_WEEK),
            &mut SigAlgCheckerDelegate::new(allowed),
        );
        assert_eq!(
            result.revocation_status, expected_revocation_status,
            "{file_name} with {allowed:?}"
        );
        assert_eq!(result.response_status, Provided, "{file_name}");
    }
}

/// kGetURLTestParams, whose fourth and fifth strings are one by C++ literal concatenation (no comma between
/// them), so the suite has four cases.
const GET_URL_TEST_PARAMS: &[&str] = &[
    "http://www.example.com/",
    "http://www.example.com/path/",
    "http://www.example.com/path",
    "http://www.example.com/path?queryhttp://user:pass@www.example.com/path?query",
];

#[test]
fn create_ocsp_get_url_basic() {
    let blocks = read_test_data_from_pem_file(
        &file_path("good_response.pem"),
        &[
            required("CA CERTIFICATE"),
            required("CERTIFICATE"),
            required("OCSP REQUEST"),
        ],
    );
    let cert = parse_certificate(&blocks["CERTIFICATE"]);
    let issuer = parse_certificate(&blocks["CA CERTIFICATE"]);
    for &param in GET_URL_TEST_PARAMS {
        let url = create_ocsp_get_url(&cert, &issuer, param).expect("CreateOCSPGetURL succeeds");
        // The reverse of the encoding: a known-answer test would be stronger.
        let b64 = url[param.len() + 1..]
            .replace("%2B", "+")
            .replace("%2F", "/")
            .replace("%3D", "=");
        let decoded = base64_decode(b64.as_ref(), Base64DecodePolicy::Strict)
            .expect("the URL's path is base-64");
        assert_eq!(blocks["OCSP REQUEST"], decoded, "{param}");
    }
}
