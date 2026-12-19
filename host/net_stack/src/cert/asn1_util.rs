//! Chromium net/cert/asn1_util.cc at 155.0.8059.84: reading fields out of a DER Certificate (RFC 5280 §4.1
//! Basic Certificate Fields) without parsing the whole of it.

use crate::pki::parser::Parser;
use crate::ssl::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_INTEGER,
    CBS_ASN1_SEQUENCE,
};

/// SeekToIssuer: the TBSCertificate's parser positioned at the issuer; nothing may follow the Certificate.
fn seek_to_issuer(input: &[u8]) -> Option<Parser<'_>> {
    let mut parser = Parser::new(input);
    let mut certificate = parser.read_sequence()?;
    if parser.has_more() {
        return None;
    }
    let mut tbs_certificate = certificate.read_sequence()?;
    tbs_certificate.skip_optional_tag(CBS_ASN1_CONSTRUCTED | CBS_ASN1_CONTEXT_SPECIFIC)?;
    // serialNumber, then signature.
    (tbs_certificate.skip_tag(CBS_ASN1_INTEGER) && tbs_certificate.skip_tag(CBS_ASN1_SEQUENCE))
        .then_some(tbs_certificate)
}

/// SeekToSubject: the TBSCertificate's parser positioned at the subject, past issuer and validity.
fn seek_to_subject(input: &[u8]) -> Option<Parser<'_>> {
    let mut tbs_certificate = seek_to_issuer(input)?;
    (tbs_certificate.skip_tag(CBS_ASN1_SEQUENCE) && tbs_certificate.skip_tag(CBS_ASN1_SEQUENCE))
        .then_some(tbs_certificate)
}

/// SeekToSPKI: the TBSCertificate's parser positioned at the subjectPublicKeyInfo, past the subject.
fn seek_to_spki(input: &[u8]) -> Option<Parser<'_>> {
    let mut tbs_certificate = seek_to_subject(input)?;
    tbs_certificate
        .skip_tag(CBS_ASN1_SEQUENCE)
        .then_some(tbs_certificate)
}

/// ExtractSubjectFromDERCert: the element where the subject is, whatever its tag.
pub fn extract_subject_from_der_cert(cert: &[u8]) -> Option<&[u8]> {
    seek_to_subject(cert)?.read_raw_tlv()
}

/// ExtractSPKIFromDERCert: the element where the subjectPublicKeyInfo is, whatever its tag.
pub fn extract_spki_from_der_cert(cert: &[u8]) -> Option<&[u8]> {
    seek_to_spki(cert)?.read_raw_tlv()
}

/// ExtractSubjectPublicKeyFromSPKI: the contents of a SubjectPublicKeyInfo's subjectPublicKey BIT STRING, its
/// unused-bits octet first, past the algorithm (RFC 5280 §4.1). Bytes after either are not refused.
pub fn extract_subject_public_key_from_spki(spki: &[u8]) -> Option<&[u8]> {
    let mut parser = Parser::new(spki);
    let mut spki_parser = parser.read_sequence()?;
    if !spki_parser.skip_tag(CBS_ASN1_SEQUENCE) {
        return None;
    }
    spki_parser.read_tag(CBS_ASN1_BITSTRING)
}

/// ExtractSignatureAlgorithmsFromDERCert: the Certificate's signatureAlgorithm and the TBSCertificate's
/// signature element, in that order, each whatever its tag. Unlike the seeks above, bytes after the
/// Certificate are not refused.
pub fn extract_signature_algorithms_from_der_cert(cert: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut parser = Parser::new(cert);
    let mut certificate = parser.read_sequence()?;
    let mut tbs_certificate = certificate.read_sequence()?;
    tbs_certificate.skip_optional_tag(CBS_ASN1_CONSTRUCTED | CBS_ASN1_CONTEXT_SPECIFIC)?;
    if !tbs_certificate.skip_tag(CBS_ASN1_INTEGER) {
        return None;
    }
    let tbs_algorithm = tbs_certificate.read_raw_tlv()?;
    let cert_algorithm = certificate.read_raw_tlv()?;
    Some((cert_algorithm, tbs_algorithm))
}
