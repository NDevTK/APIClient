//! Chromium net/cert/x509_util.cc at 159.0.8154.112: the certificate helpers the verifier uses.

use std::sync::Arc;

use crate::pki::cert_errors::CertErrors;
use crate::pki::parse_certificate::ParseCertificateOptions;
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};

/// DefaultParseCertificateOptions: serial numbers that are not valid INTEGERs are accepted, since serials
/// over 20 bytes are common.
pub fn default_parse_certificate_options() -> ParseCertificateOptions {
    ParseCertificateOptions {
        allow_invalid_serial_numbers: true,
    }
}

/// ParseAllValidCerts: each buffer that parses, in order; the rest are dropped.
pub fn parse_all_valid_certs(cert_buffers: &[Arc<[u8]>]) -> ParsedCertificateList {
    cert_buffers
        .iter()
        .filter_map(|buffer| {
            ParsedCertificate::create(
                buffer.clone(),
                &default_parse_certificate_options(),
                &mut CertErrors::new(),
            )
        })
        .collect()
}
