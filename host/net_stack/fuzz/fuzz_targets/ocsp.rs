//! BoringSSL pki/ocsp.rs over a server's stapled OCSP response and certificates: a flags byte, then
//! u16-length-prefixed DER, the response first, then the certificate and its issuer. Flags: bit 0, a one-week
//! maximum age. The whole input is also parsed as each of the response's parts.
//!
//! Nothing panics; a Good or Revoked verdict comes only with a provided response; CheckOCSP answers the same for
//! the certificates as DER and as parsed; and a successful response, and only one, carries a BasicOCSPResponse.

#![no_main]

use std::sync::Arc;

use apiclient_net_stack::pki::cert_errors::CertErrors;
use apiclient_net_stack::pki::ocsp::{
    OcspResponseStatus, OcspRevocationStatus, OcspVerifyResponseStatus, check_ocsp, check_ocsp_der,
    create_ocsp_request, parse_ocsp_cert_id, parse_ocsp_response, parse_ocsp_response_data,
    parse_ocsp_single_response,
};
use apiclient_net_stack::pki::parse_certificate::ParseCertificateOptions;
use apiclient_net_stack::pki::parsed_certificate::ParsedCertificate;
use apiclient_net_stack::pki::simple_path_builder_delegate::{
    DigestPolicy, SimplePathBuilderDelegate,
};
use apiclient_net_stack::ssl::bytestring::Cbs;

use libfuzzer_sys::fuzz_target;

/// Mar 5 00:00:00 2017 GMT, ocsp_unittest's verification time.
const VERIFY_TIME: i64 = 1488672000;

fuzz_target!(|input: &[u8]| {
    let _ = parse_ocsp_cert_id(input);
    let _ = parse_ocsp_single_response(input);
    let _ = parse_ocsp_response_data(input);
    if let Some(response) = parse_ocsp_response(input) {
        assert_eq!(
            response.status == OcspResponseStatus::Successful,
            response.basic.is_some()
        );
    }

    let mut reader = Cbs::new(input);
    let (Some(flags), Some(response), Some(cert_der), Some(issuer_der)) = (
        reader.get_u8(),
        reader.get_u16_length_prefixed(),
        reader.get_u16_length_prefixed(),
        reader.get_u16_length_prefixed(),
    ) else {
        return;
    };
    let max_age = (flags & 1 != 0).then_some(7 * 24 * 60 * 60);
    let from_der = check_ocsp_der(
        response.data(),
        cert_der.data(),
        issuer_der.data(),
        VERIFY_TIME,
        max_age,
    );
    if from_der.revocation_status != OcspRevocationStatus::Unknown {
        assert_eq!(from_der.response_status, OcspVerifyResponseStatus::Provided);
    }
    let options = ParseCertificateOptions {
        allow_invalid_serial_numbers: true,
    };
    let parse =
        |der: &[u8]| ParsedCertificate::create(Arc::from(der), &options, &mut CertErrors::new());
    let (Some(cert), Some(issuer)) = (parse(cert_der.data()), parse(issuer_der.data())) else {
        return;
    };
    let parsed = check_ocsp(
        response.data(),
        &cert,
        &issuer,
        VERIFY_TIME,
        max_age,
        &mut SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
    );
    assert_eq!(parsed.response_status, from_der.response_status);
    assert_eq!(parsed.revocation_status, from_der.revocation_status);
    let _ = create_ocsp_request(&cert, &issuer);
});
