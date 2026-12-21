//! OCSP (BoringSSL pki/ocsp.cc and include/openssl/pki/ocsp.h): a response (RFC 6960 §4.2.1 ASN.1
//! Specification of the OCSP Response) parsed and checked against a certificate and its issuer, and the GET
//! request a client sends for one (§4.1.1 ASN.1 Specification of the OCSP Request, appendix A.1 Request). The
//! types below are §4.2.1's unless named otherwise. Parsed views borrow from the response's bytes, and nothing
//! in them is verified until it is parsed in turn.

use std::collections::BTreeSet;
use std::sync::Arc;

use base64::Engine as _;

use super::cert_errors::{CertErrors, CertPathErrors};
use super::encode_values::encode_posix_time_as_generalized_time;
use super::extended_key_usage::OCSP_SIGNING;
use super::parse_certificate::{ParseCertificateOptions, parse_extensions};
use super::parse_values::{BitString, GeneralizedTime, parse_uint8};
use super::parsed_certificate::ParsedCertificate;
use super::parser::Parser;
use super::revocation_util::check_revocation_date_valid;
use super::signature_algorithm::{
    DigestAlgorithm, SignatureAlgorithm, parse_hash_algorithm, parse_signature_algorithm,
};
use super::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use super::trust_store::{CertificateTrust, TrustAnchor};
use super::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
    VerifyCertificateChainDelegate, verify_certificate_chain,
};
use super::verify_name_match::verify_name_match;
use super::verify_signed_data::verify_signed_data;
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::ssl::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_ENUMERATED,
    CBS_ASN1_INTEGER, CBS_ASN1_NULL, CBS_ASN1_OBJECT, CBS_ASN1_OCTETSTRING, CBS_ASN1_SEQUENCE, Cbb,
    CbbResult, Cbs,
};

/// id-pkix-ocsp-basic, 1.3.6.1.5.5.7.48.1.1.
pub const BASIC_OCSP_RESPONSE_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01, 0x01];

/// The OCSP SingleExtension carrying a Signed Certificate Timestamp list, 1.3.6.1.4.1.11129.2.4.5 (RFC 6962
/// §3.3 Including the Signed Certificate Timestamp in the TLS Handshake). CT reads it, so it is not an unhandled critical extension here.
const CT_OCSP_EXTENSION_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x05];

/// id-sha1, 1.3.14.3.2.26: the hash of a CertID this client builds.
const SHA1_OID: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];

/// SHA_DIGEST_LENGTH: a byKey ResponderID's KeyHash is a SHA-1 hash.
const SHA_DIGEST_LENGTH: usize = 20;

/// OCSPRevocationStatus, in Chrome's histogram order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcspRevocationStatus {
    Good = 0,
    Revoked = 1,
    Unknown = 2,
}

/// OCSPVerifyResult::ResponseStatus, in Chrome's histogram order: whether a response was provided, and the
/// response-level error when one was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcspVerifyResponseStatus {
    /// OCSP was not checked on this connection.
    NotChecked = 0,
    /// No response was stapled.
    Missing = 1,
    /// An up-to-date response matched the certificate.
    Provided = 2,
    /// The response's status was not successful.
    ErrorResponse = 3,
    /// producedAt is outside the certificate's validity period.
    BadProducedAt = 4,
    /// SingleResponses were present, and none matched the certificate.
    NoMatchingResponse = 5,
    /// A matching SingleResponse was expired or not yet valid.
    InvalidDate = 6,
    /// The OCSPResponse did not parse.
    ParseResponseError = 7,
    /// The ResponseData did not parse.
    ParseResponseDataError = 8,
    /// A critical extension of the ResponseData or a SingleResponse is not handled.
    UnhandledCriticalExtension = 9,
}

/// OCSPVerifyResult: a response's status, and the revocation status it gives, which is defined only when the
/// response was provided; equality compares it only then.
#[derive(Clone, Copy, Debug, Eq)]
pub struct OcspVerifyResult {
    pub response_status: OcspVerifyResponseStatus,
    /// The strictest matching CertStatus (Revoked over Unknown over Good).
    pub revocation_status: OcspRevocationStatus,
}

impl Default for OcspVerifyResult {
    fn default() -> Self {
        Self {
            response_status: OcspVerifyResponseStatus::NotChecked,
            revocation_status: OcspRevocationStatus::Unknown,
        }
    }
}

impl PartialEq for OcspVerifyResult {
    fn eq(&self, other: &Self) -> bool {
        self.response_status == other.response_status
            && (self.response_status != OcspVerifyResponseStatus::Provided
                || self.revocation_status == other.revocation_status)
    }
}

/// OCSPCertID: §4.1.1's CertID, its hashes and serial number unverified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcspCertId<'a> {
    pub hash_algorithm: DigestAlgorithm,
    pub issuer_name_hash: &'a [u8],
    pub issuer_key_hash: &'a [u8],
    /// The INTEGER's contents, not checked to be a valid INTEGER, as certificate serial numbers are not.
    pub serial_number: &'a [u8],
}

/// OCSPCertStatus::RevocationReason: CRLReason (RFC 5280 §5.3.1 Reason Code). Value 7 is unused, so never parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevocationReason {
    Unspecified = 0,
    KeyCompromise = 1,
    CaCompromise = 2,
    AffiliationChanged = 3,
    Superseded = 4,
    CessationOfOperation = 5,
    CertificateHold = 6,
    RemoveFromCrl = 8,
    PrivilegeWithdrawn = 9,
    AaCompromise = 10,
}

/// OCSPCertStatus: CertStatus. The revocation time is present exactly when the status is
/// Revoked; the reason only within it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcspCertStatus {
    pub status: OcspRevocationStatus,
    pub revocation_time: Option<GeneralizedTime>,
    pub revocation_reason: Option<RevocationReason>,
}

/// OCSPSingleResponse: SingleResponse. The CertID and the extensions are unparsed TLVs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcspSingleResponse<'a> {
    pub cert_id_tlv: &'a [u8],
    pub cert_status: OcspCertStatus,
    pub this_update: GeneralizedTime,
    pub next_update: Option<GeneralizedTime>,
    /// singleExtensions without its [1] EXPLICIT tag: the Extensions SEQUENCE's TLV.
    pub extensions: Option<&'a [u8]>,
}

/// ResponderID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponderId<'a> {
    /// byName: the Name SEQUENCE's TLV.
    Name(&'a [u8]),
    /// byKey: the SHA-1 hash of the responder's public key, 20 bytes.
    KeyHash(&'a [u8]),
}

/// OCSPResponseData: ResponseData. Each response and the extensions are unparsed TLVs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcspResponseData<'a> {
    /// Always 0 (v1): no other version parses.
    pub version: u8,
    pub responder_id: ResponderId<'a>,
    pub produced_at: GeneralizedTime,
    pub responses: Vec<&'a [u8]>,
    /// responseExtensions without its [1] EXPLICIT tag: the Extensions SEQUENCE's TLV.
    pub extensions: Option<&'a [u8]>,
}

/// OCSPResponse::ResponseStatus: OCSPResponseStatus. Value 4 is unused, so never parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcspResponseStatus {
    Successful = 0,
    MalformedRequest = 1,
    InternalError = 2,
    TryLater = 3,
    SigRequired = 5,
    Unauthorized = 6,
}

/// BasicOCSPResponse: the ResponseData's unparsed TLV, its signature, and the certificates
/// that may include a delegated responder's, each an unparsed TLV.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasicOcspResponse<'a> {
    pub data: &'a [u8],
    pub signature_algorithm: SignatureAlgorithm,
    pub signature: BitString<'a>,
    pub certs: Option<Vec<&'a [u8]>>,
}

/// OCSPResponse. The BasicOCSPResponse is present exactly when the status is
/// Successful.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcspResponse<'a> {
    pub status: OcspResponseStatus,
    pub basic: Option<BasicOcspResponse<'a>>,
}

/// ParseOCSPCertID: `CertID ::= SEQUENCE { hashAlgorithm AlgorithmIdentifier, issuerNameHash OCTET STRING,
/// issuerKeyHash OCTET STRING, serialNumber CertificateSerialNumber }`, with nothing after it.
pub fn parse_ocsp_cert_id(raw_tlv: &[u8]) -> Option<OcspCertId<'_>> {
    let mut outer_parser = Parser::new(raw_tlv);
    let mut parser = outer_parser.read_sequence()?;
    if outer_parser.has_more() {
        return None;
    }
    let hash_algorithm = parse_hash_algorithm(parser.read_raw_tlv()?)?;
    let issuer_name_hash = parser.read_tag(CBS_ASN1_OCTETSTRING)?;
    let issuer_key_hash = parser.read_tag(CBS_ASN1_OCTETSTRING)?;
    let serial_number = parser.read_tag(CBS_ASN1_INTEGER)?;
    (!parser.has_more()).then_some(OcspCertId {
        hash_algorithm,
        issuer_name_hash,
        issuer_key_hash,
        serial_number,
    })
}

/// ParseRevokedInfo: the contents of `RevokedInfo ::= SEQUENCE { revocationTime GeneralizedTime,
/// revocationReason [0] EXPLICIT CRLReason OPTIONAL }`, answering the time and the reason.
fn parse_revoked_info(raw_tlv: &[u8]) -> Option<(GeneralizedTime, Option<RevocationReason>)> {
    let mut parser = Parser::new(raw_tlv);
    let revocation_time = parser.read_generalized_time()?;
    let mut revocation_reason = None;
    if let Some(reason_input) =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?
    {
        let mut reason_parser = Parser::new(reason_input);
        let reason_value = parse_uint8(reason_parser.read_tag(CBS_ASN1_ENUMERATED)?)?;
        use RevocationReason::*;
        revocation_reason = Some(match reason_value {
            0 => Unspecified,
            1 => KeyCompromise,
            2 => CaCompromise,
            3 => AffiliationChanged,
            4 => Superseded,
            5 => CessationOfOperation,
            6 => CertificateHold,
            8 => RemoveFromCrl,
            9 => PrivilegeWithdrawn,
            10 => AaCompromise,
            _ => return None,
        });
        if reason_parser.has_more() {
            return None;
        }
    }
    (!parser.has_more()).then_some((revocation_time, revocation_reason))
}

/// ParseCertStatus: `CertStatus ::= CHOICE { good [0] IMPLICIT NULL, revoked [1] IMPLICIT RevokedInfo,
/// unknown [2] IMPLICIT UnknownInfo }`, where good and unknown are empty.
fn parse_cert_status(raw_tlv: &[u8]) -> Option<OcspCertStatus> {
    let mut parser = Parser::new(raw_tlv);
    let (status_tag, status) = parser.read_tag_and_value()?;
    let mut out = OcspCertStatus {
        status: OcspRevocationStatus::Unknown,
        revocation_time: None,
        revocation_reason: None,
    };
    if status_tag == CBS_ASN1_CONTEXT_SPECIFIC && status.is_empty() {
        out.status = OcspRevocationStatus::Good;
    } else if status_tag == CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1 {
        out.status = OcspRevocationStatus::Revoked;
        let (revocation_time, revocation_reason) = parse_revoked_info(status)?;
        out.revocation_time = Some(revocation_time);
        out.revocation_reason = revocation_reason;
    } else if status_tag != CBS_ASN1_CONTEXT_SPECIFIC | 2 || !status.is_empty() {
        return None;
    }
    (!parser.has_more()).then_some(out)
}

/// ParseOCSPSingleResponse: `SingleResponse ::= SEQUENCE { certID CertID, certStatus CertStatus, thisUpdate
/// GeneralizedTime, nextUpdate [0] EXPLICIT GeneralizedTime OPTIONAL, singleExtensions [1] EXPLICIT Extensions
/// OPTIONAL }`, with nothing after it.
pub fn parse_ocsp_single_response(raw_tlv: &[u8]) -> Option<OcspSingleResponse<'_>> {
    let mut outer_parser = Parser::new(raw_tlv);
    let mut parser = outer_parser.read_sequence()?;
    if outer_parser.has_more() {
        return None;
    }
    let cert_id_tlv = parser.read_raw_tlv()?;
    let cert_status = parse_cert_status(parser.read_raw_tlv()?)?;
    let this_update = parser.read_generalized_time()?;
    let mut next_update = None;
    if let Some(next_update_input) =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?
    {
        let mut next_update_parser = Parser::new(next_update_input);
        next_update = Some(next_update_parser.read_generalized_time()?);
        if next_update_parser.has_more() {
            return None;
        }
    }
    let extensions =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1)?;
    (!parser.has_more()).then_some(OcspSingleResponse {
        cert_id_tlv,
        cert_status,
        this_update,
        next_update,
        extensions,
    })
}

/// ParseResponderID: `ResponderID ::= CHOICE { byName [1] Name, byKey [2] KeyHash }`, a KeyHash being a SHA-1
/// OCTET STRING.
fn parse_responder_id(raw_tlv: &[u8]) -> Option<ResponderId<'_>> {
    let mut parser = Parser::new(raw_tlv);
    let (id_tag, id_input) = parser.read_tag_and_value()?;
    let id = if id_tag == CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1 {
        ResponderId::Name(id_input)
    } else if id_tag == CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 2 {
        let mut key_parser = Parser::new(id_input);
        let key_hash = key_parser.read_tag(CBS_ASN1_OCTETSTRING)?;
        if key_parser.has_more() || key_hash.len() != SHA_DIGEST_LENGTH {
            return None;
        }
        ResponderId::KeyHash(key_hash)
    } else {
        return None;
    };
    (!parser.has_more()).then_some(id)
}

/// ParseOCSPResponseData: `ResponseData ::= SEQUENCE { version [0] EXPLICIT Version DEFAULT v1, responderID
/// ResponderID, producedAt GeneralizedTime, responses SEQUENCE OF SingleResponse, responseExtensions [1]
/// EXPLICIT Extensions OPTIONAL }`, with nothing after it. Only v1 parses; an explicit v1 is accepted for compatibility,
/// although DER omits a value equal to its DEFAULT.
pub fn parse_ocsp_response_data(raw_tlv: &[u8]) -> Option<OcspResponseData<'_>> {
    let mut outer_parser = Parser::new(raw_tlv);
    let mut parser = outer_parser.read_sequence()?;
    if outer_parser.has_more() {
        return None;
    }
    let mut version = 0;
    if let Some(version_input) =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?
    {
        let mut version_parser = Parser::new(version_input);
        version = version_parser.read_uint8()?;
        if version_parser.has_more() {
            return None;
        }
    }
    if version != 0 {
        return None;
    }
    let responder_id = parse_responder_id(parser.read_raw_tlv()?)?;
    let produced_at = parser.read_generalized_time()?;
    let mut responses_parser = parser.read_sequence()?;
    let mut responses = Vec::new();
    while responses_parser.has_more() {
        responses.push(responses_parser.read_raw_tlv()?);
    }
    let extensions =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1)?;
    (!parser.has_more()).then_some(OcspResponseData {
        version,
        responder_id,
        produced_at,
        responses,
        extensions,
    })
}

/// ParseBasicOCSPResponse: `BasicOCSPResponse ::= SEQUENCE { tbsResponseData ResponseData,
/// signatureAlgorithm AlgorithmIdentifier, signature BIT STRING, certs [0] EXPLICIT SEQUENCE OF Certificate
/// OPTIONAL }`, with nothing after it.
fn parse_basic_ocsp_response(raw_tlv: &[u8]) -> Option<BasicOcspResponse<'_>> {
    let mut outer_parser = Parser::new(raw_tlv);
    let mut parser = outer_parser.read_sequence()?;
    if outer_parser.has_more() {
        return None;
    }
    let data = parser.read_raw_tlv()?;
    let signature_algorithm = parse_signature_algorithm(parser.read_raw_tlv()?)?;
    let signature = parser.read_bit_string()?;
    let mut certs = None;
    if let Some(certs_input) =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?
    {
        let mut certs_seq_parser = Parser::new(certs_input);
        let mut certs_parser = certs_seq_parser.read_sequence()?;
        if certs_seq_parser.has_more() {
            return None;
        }
        let mut list = Vec::new();
        while certs_parser.has_more() {
            list.push(certs_parser.read_raw_tlv()?);
        }
        certs = Some(list);
    }
    (!parser.has_more()).then_some(BasicOcspResponse {
        data,
        signature_algorithm,
        signature,
        certs,
    })
}

/// ParseOCSPResponse: `OCSPResponse ::= SEQUENCE { responseStatus OCSPResponseStatus, responseBytes [0]
/// EXPLICIT ResponseBytes OPTIONAL }` with `ResponseBytes ::= SEQUENCE { responseType OBJECT IDENTIFIER,
/// response OCTET STRING }`, with nothing after it. A successful response's bytes are required and must be
/// id-pkix-ocsp-basic's DER BasicOCSPResponse; an error response's are refused.
pub fn parse_ocsp_response(raw_tlv: &[u8]) -> Option<OcspResponse<'_>> {
    let mut outer_parser = Parser::new(raw_tlv);
    let mut parser = outer_parser.read_sequence()?;
    if outer_parser.has_more() {
        return None;
    }
    use OcspResponseStatus::*;
    let status = match parse_uint8(parser.read_tag(CBS_ASN1_ENUMERATED)?)? {
        0 => Successful,
        1 => MalformedRequest,
        2 => InternalError,
        3 => TryLater,
        5 => SigRequired,
        6 => Unauthorized,
        _ => return None,
    };
    let mut basic = None;
    if status == Successful {
        let mut outer_bytes_parser =
            parser.read_constructed(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?;
        let mut bytes_parser = outer_bytes_parser.read_sequence()?;
        if outer_bytes_parser.has_more() {
            return None;
        }
        if bytes_parser.read_tag(CBS_ASN1_OBJECT)? != BASIC_OCSP_RESPONSE_OID {
            return None;
        }
        basic = Some(parse_basic_ocsp_response(
            bytes_parser.read_tag(CBS_ASN1_OCTETSTRING)?,
        )?);
        if bytes_parser.has_more() {
            return None;
        }
    }
    (!parser.has_more()).then_some(OcspResponse { status, basic })
}

/// EVP_Digest of `value` with the EVP_MD of one of the SHA digests a CertID may name.
fn digest(algorithm: DigestAlgorithm, value: &[u8]) -> Vec<u8> {
    let md = match algorithm {
        DigestAlgorithm::Sha1 => EvpMd::Sha1,
        DigestAlgorithm::Sha256 => EvpMd::Sha256,
        DigestAlgorithm::Sha384 => EvpMd::Sha384,
        DigestAlgorithm::Sha512 => EvpMd::Sha512,
        DigestAlgorithm::Md2 | DigestAlgorithm::Md4 | DigestAlgorithm::Md5 => {
            unreachable!("callers refuse {algorithm:?} before hashing")
        }
    };
    md.digest(value)
}

/// GetSubjectPublicKeyBytes: the subjectPublicKey BIT STRING's bytes from a SubjectPublicKeyInfo TLV (RFC 5280
/// §4.1 Basic Certificate Fields), which must have no unused bits. What follows the BIT STRING is not examined, as BoringSSL does not.
fn get_subject_public_key_bytes(spki_tlv: &[u8]) -> Option<&[u8]> {
    let mut outer = Cbs::new(spki_tlv);
    let mut inner = outer.get_asn1(CBS_ASN1_SEQUENCE)?;
    inner.get_asn1(CBS_ASN1_SEQUENCE)?;
    let mut spk = inner.get_asn1(CBS_ASN1_BITSTRING)?;
    (spk.get_u8()? == 0).then(|| spk.data())
}

/// CheckCertIDMatchesCertificate: `id` hashes `certificate`'s issuer name and `issuer_certificate`'s public key
/// with a SHA digest, and names `certificate`'s serial number.
fn check_cert_id_matches_certificate(
    id: &OcspCertId<'_>,
    certificate: &ParsedCertificate,
    issuer_certificate: &ParsedCertificate,
) -> bool {
    if matches!(
        id.hash_algorithm,
        DigestAlgorithm::Md2 | DigestAlgorithm::Md4 | DigestAlgorithm::Md5
    ) {
        return false;
    }
    if digest(id.hash_algorithm, certificate.tbs().issuer_tlv) != id.issuer_name_hash {
        return false;
    }
    let Some(key) = get_subject_public_key_bytes(issuer_certificate.tbs().spki_tlv) else {
        return false;
    };
    digest(id.hash_algorithm, key) == id.issuer_key_hash
        && id.serial_number == certificate.tbs().serial_number
}

/// OCSPParseCertificate: a certificate from a response's certs, or the DER form of check_ocsp's inputs, parsed
/// permissively (an invalid serial number accepted); its parse errors are dropped.
fn ocsp_parse_certificate(der: &[u8]) -> Option<Arc<ParsedCertificate>> {
    let options = ParseCertificateOptions {
        allow_invalid_serial_numbers: true,
    };
    ParsedCertificate::create(Arc::from(der), &options, &mut CertErrors::new())
}

/// CheckResponderIDMatchesCertificate (§4.2.2.3 Basic Response): `cert`'s subject is the byName name, or the SHA-1 of
/// its public key is the byKey hash. Only each Name's first SEQUENCE is read.
fn check_responder_id_matches_certificate(id: &ResponderId<'_>, cert: &ParsedCertificate) -> bool {
    match *id {
        ResponderId::Name(name) => {
            let name_rdn = Parser::new(name).read_tag(CBS_ASN1_SEQUENCE);
            let cert_rdn = Parser::new(cert.tbs().subject_tlv).read_tag(CBS_ASN1_SEQUENCE);
            match (name_rdn, cert_rdn) {
                (Some(name_rdn), Some(cert_rdn)) => verify_name_match(name_rdn, cert_rdn),
                _ => false,
            }
        }
        ResponderId::KeyHash(key_hash) => get_subject_public_key_bytes(cert.tbs().spki_tlv)
            .is_some_and(|key| digest(DigestAlgorithm::Sha1, key) == key_hash),
    }
}

/// VerifyAuthorizedResponderCert (§4.2.2.2 Authorized Responders): `responder_certificate` lists
/// id-kp-OCSPSigning and verifies at `verify_time_epoch_seconds` as a chain of itself and `issuer_certificate`, by
/// RFC 5280's rules and `delegate`'s policy. Its own revocation is not checked.
fn verify_authorized_responder_cert(
    responder_certificate: &Arc<ParsedCertificate>,
    issuer_certificate: &Arc<ParsedCertificate>,
    verify_time_epoch_seconds: i64,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> bool {
    let Some(verify_time) = encode_posix_time_as_generalized_time(verify_time_epoch_seconds) else {
        return false;
    };
    let mut errors = CertPathErrors::new();
    verify_certificate_chain(
        &vec![responder_certificate.clone(), issuer_certificate.clone()],
        &TrustAnchor::new(CertificateTrust::for_trust_anchor()),
        delegate,
        &verify_time,
        KeyPurpose::AnyEku,
        InitialExplicitPolicy::False,
        &BTreeSet::new(),
        InitialPolicyMappingInhibit::False,
        InitialAnyPolicyInhibit::False,
        None,
        &mut errors,
    );
    !errors.contains_high_severity_errors()
        && responder_certificate
            .extended_key_usage()
            .is_some_and(|ekus| ekus.contains(&OCSP_SIGNING))
}

/// VerifyOCSPResponseSignatureGivenCert: `cert`'s key signed the ResponseData, with an algorithm `delegate`
/// accepts.
fn verify_ocsp_response_signature_given_cert(
    response: &BasicOcspResponse<'_>,
    cert: &ParsedCertificate,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> bool {
    delegate.is_signature_algorithm_acceptable(response.signature_algorithm, &mut CertErrors::new())
        && verify_signed_data(
            response.signature_algorithm,
            response.data,
            &response.signature,
            cert.tbs().spki_tlv,
            delegate.get_verify_cache(),
        )
}

/// VerifyOCSPResponseSignature (§4.2.2.2 Authorized Responders): the responder the ResponderID names signed the response,
/// and is either `issuer_certificate` or a certificate of the response's certs it authorized for OCSP signing.
/// A certificate of certs that does not parse is skipped.
fn verify_ocsp_response_signature(
    response: &BasicOcspResponse<'_>,
    response_data: &OcspResponseData<'_>,
    issuer_certificate: &Arc<ParsedCertificate>,
    verify_time_epoch_seconds: i64,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> bool {
    if check_responder_id_matches_certificate(&response_data.responder_id, issuer_certificate)
        && verify_ocsp_response_signature_given_cert(response, issuer_certificate, delegate)
    {
        return true;
    }
    response.certs.iter().flatten().any(|responder_cert_tlv| {
        ocsp_parse_certificate(responder_cert_tlv).is_some_and(|responder| {
            check_responder_id_matches_certificate(&response_data.responder_id, &responder)
                && verify_authorized_responder_cert(
                    &responder,
                    issuer_certificate,
                    verify_time_epoch_seconds,
                    delegate,
                )
                && verify_ocsp_response_signature_given_cert(response, &responder, delegate)
        })
    })
}

/// ParseOCSPResponseDataExtensions: no ResponseData extension is handled, so a critical one fails the response.
fn parse_ocsp_response_data_extensions(
    response_extensions: &[u8],
) -> Result<(), OcspVerifyResponseStatus> {
    let extensions = parse_extensions(response_extensions)
        .ok_or(OcspVerifyResponseStatus::ParseResponseDataError)?;
    if extensions.values().any(|ext| ext.critical) {
        return Err(OcspVerifyResponseStatus::UnhandledCriticalExtension);
    }
    Ok(())
}

/// ParseOCSPSingleResponseExtensions: no SingleResponse extension is handled but CT's SCT list, which CT reads
/// whether or not it is marked critical; any other critical one fails the response.
fn parse_ocsp_single_response_extensions(
    single_extensions: &[u8],
) -> Result<(), OcspVerifyResponseStatus> {
    let extensions = parse_extensions(single_extensions)
        .ok_or(OcspVerifyResponseStatus::ParseResponseDataError)?;
    if extensions
        .values()
        .any(|ext| ext.oid != CT_OCSP_EXTENSION_OID && ext.critical)
    {
        return Err(OcspVerifyResponseStatus::UnhandledCriticalExtension);
    }
    Ok(())
}

/// GetRevocationStatusForCert: the strictest status (Revoked over Unknown over Good) of the up-to-date
/// SingleResponses whose CertID matches `cert`, with Provided; otherwise Unknown, with InvalidDate when only
/// out-of-date ones matched and NoMatchingResponse when none did. A SingleResponse or CertID that does not
/// parse, or an unhandled critical extension, ends the search with Unknown and the details found so far.
fn get_revocation_status_for_cert(
    response_data: &OcspResponseData<'_>,
    cert: &ParsedCertificate,
    issuer_certificate: &ParsedCertificate,
    verify_time_epoch_seconds: i64,
    max_age_seconds: Option<i64>,
    response_details: &mut OcspVerifyResponseStatus,
) -> OcspRevocationStatus {
    let mut result = OcspRevocationStatus::Unknown;
    *response_details = OcspVerifyResponseStatus::NoMatchingResponse;
    for single_response_der in &response_data.responses {
        let Some(single_response) = parse_ocsp_single_response(single_response_der) else {
            return OcspRevocationStatus::Unknown;
        };
        if let Some(extensions) = single_response.extensions
            && let Err(details) = parse_ocsp_single_response_extensions(extensions)
        {
            *response_details = details;
            return OcspRevocationStatus::Unknown;
        }
        let Some(cert_id) = parse_ocsp_cert_id(single_response.cert_id_tlv) else {
            return OcspRevocationStatus::Unknown;
        };
        if !check_cert_id_matches_certificate(&cert_id, cert, issuer_certificate) {
            continue;
        }
        // An up-to-date matching response takes precedence over an out-of-date one.
        if !check_revocation_date_valid(
            &single_response.this_update,
            single_response.next_update.as_ref(),
            verify_time_epoch_seconds,
            max_age_seconds,
        ) {
            if *response_details != OcspVerifyResponseStatus::Provided {
                *response_details = OcspVerifyResponseStatus::InvalidDate;
            }
            continue;
        }
        if *response_details != OcspVerifyResponseStatus::Provided
            || result == OcspRevocationStatus::Good
            || single_response.cert_status.status == OcspRevocationStatus::Revoked
        {
            result = single_response.cert_status.status;
        }
        *response_details = OcspVerifyResponseStatus::Provided;
    }
    result
}

/// CheckOCSP's shared body: the response's revocation status for the certificate, and its details. The
/// signature is checked last, so a response whose signature fails keeps the details of its SingleResponses.
fn check_ocsp_internal(
    raw_response: &[u8],
    certificate: Option<&ParsedCertificate>,
    issuer_certificate: Option<&Arc<ParsedCertificate>>,
    verify_time_epoch_seconds: i64,
    max_age_seconds: Option<i64>,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> OcspVerifyResult {
    let unknown = |response_status| OcspVerifyResult {
        response_status,
        revocation_status: OcspRevocationStatus::Unknown,
    };
    if raw_response.is_empty() {
        return unknown(OcspVerifyResponseStatus::Missing);
    }
    let Some(response) = parse_ocsp_response(raw_response) else {
        return unknown(OcspVerifyResponseStatus::ParseResponseError);
    };
    // RFC 6960 §2.3 Exception Cases: an unsuccessful response is an unsigned error message.
    let Some(basic) = response.basic else {
        debug_assert!(
            response.status != OcspResponseStatus::Successful,
            "parse_ocsp_response answers a successful response with its BasicOCSPResponse"
        );
        return unknown(OcspVerifyResponseStatus::ErrorResponse);
    };
    let Some(response_data) = parse_ocsp_response_data(basic.data) else {
        return unknown(OcspVerifyResponseStatus::ParseResponseDataError);
    };
    if let Some(extensions) = response_data.extensions
        && let Err(details) = parse_ocsp_response_data_extensions(extensions)
    {
        return unknown(details);
    }
    let (Some(certificate), Some(issuer_certificate)) = (certificate, issuer_certificate) else {
        return unknown(OcspVerifyResponseStatus::NotChecked);
    };
    if response_data.produced_at < certificate.tbs().validity_not_before
        || response_data.produced_at > certificate.tbs().validity_not_after
    {
        return unknown(OcspVerifyResponseStatus::BadProducedAt);
    }
    let mut response_status = OcspVerifyResponseStatus::NotChecked;
    let revocation_status = get_revocation_status_for_cert(
        &response_data,
        certificate,
        issuer_certificate,
        verify_time_epoch_seconds,
        max_age_seconds,
        &mut response_status,
    );
    if !verify_ocsp_response_signature(
        &basic,
        &response_data,
        issuer_certificate,
        verify_time_epoch_seconds,
        delegate,
    ) {
        return unknown(response_status);
    }
    OcspVerifyResult {
        response_status,
        revocation_status,
    }
}

/// CheckOCSP: the revocation status `raw_response`, a DER OCSPResponse, gives `certificate`, which
/// `issuer_certificate` issued on a path already verified: Good or Revoked only from an up-to-date, matching
/// and correctly signed response, Unknown otherwise, with the response's status beside it. A response older than
/// `max_age_seconds` (from its thisUpdate) is out of date. `delegate` states which signature algorithms the
/// response and an authorized responder's certificate may use, and holds the signature cache.
pub fn check_ocsp(
    raw_response: &[u8],
    certificate: &ParsedCertificate,
    issuer_certificate: &Arc<ParsedCertificate>,
    verify_time_epoch_seconds: i64,
    max_age_seconds: Option<i64>,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> OcspVerifyResult {
    check_ocsp_internal(
        raw_response,
        Some(certificate),
        Some(issuer_certificate),
        verify_time_epoch_seconds,
        max_age_seconds,
        delegate,
    )
}

/// CheckOCSP over DER certificates, parsed as a response's certs are; NotChecked when either does not parse.
/// SHA-1 signatures are accepted.
pub fn check_ocsp_der(
    raw_response: &[u8],
    certificate_der: &[u8],
    issuer_certificate_der: &[u8],
    verify_time_epoch_seconds: i64,
    max_age_seconds: Option<i64>,
) -> OcspVerifyResult {
    check_ocsp_internal(
        raw_response,
        ocsp_parse_certificate(certificate_der).as_deref(),
        ocsp_parse_certificate(issuer_certificate_der).as_ref(),
        verify_time_epoch_seconds,
        max_age_seconds,
        &mut SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
    )
}

/// AppendHashAsOctetString: the SHA-1 of `value` as an OCTET STRING.
fn append_sha1_as_octet_string(cbb: &mut Cbb, value: &[u8]) -> CbbResult {
    cbb.add_asn1(CBS_ASN1_OCTETSTRING, |octet_string| {
        octet_string.add_bytes(&EvpMd::Sha1.digest(value));
    })
}

/// CreateOCSPRequest: an unsigned OCSPRequest for `cert`, with no version, requestorName or
/// extensions and one Request whose CertID hashes with SHA-1. The hash's AlgorithmIdentifier carries NULL
/// parameters, as EVP_marshal_digest_algorithm writes them (and as OpenSSL and Go do). None when the issuer's
/// key has unused bits or an element outgrows a DER length.
pub fn create_ocsp_request(
    cert: &ParsedCertificate,
    issuer: &ParsedCertificate,
) -> Option<Vec<u8>> {
    let key = get_subject_public_key_bytes(issuer.tbs().spki_tlv)?;
    let mut cbb = Cbb::new();
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |ocsp_request| {
        ocsp_request.add_asn1(CBS_ASN1_SEQUENCE, |tbs_request| {
            tbs_request.add_asn1(CBS_ASN1_SEQUENCE, |request_list| {
                request_list.add_asn1(CBS_ASN1_SEQUENCE, |request| {
                    request.add_asn1(CBS_ASN1_SEQUENCE, |req_cert| {
                        req_cert.add_asn1(CBS_ASN1_SEQUENCE, |algorithm| {
                            algorithm.add_asn1(CBS_ASN1_OBJECT, |oid| oid.add_bytes(SHA1_OID))?;
                            algorithm.add_asn1(CBS_ASN1_NULL, |_| ())
                        })?;
                        append_sha1_as_octet_string(req_cert, issuer.tbs().subject_tlv)?;
                        append_sha1_as_octet_string(req_cert, key)?;
                        req_cert.add_asn1(CBS_ASN1_INTEGER, |serial_number| {
                            serial_number.add_bytes(cert.tbs().serial_number);
                        })
                    })
                })
            })
        })
    })
    .ok()?;
    Some(cbb.into_bytes())
}

/// CreateOCSPGetURL (appendix A.1 Request): `{url}/{url-encoding of base-64 encoding of the DER encoding of
/// the OCSPRequest}`. Every non-alphanumeric base-64 character is escaped, as RFC 5019 §5 Transport Profile's example does, and the
/// slash is added even after a URL ending in one, as the form says.
pub fn create_ocsp_get_url(
    cert: &ParsedCertificate,
    issuer: &ParsedCertificate,
    ocsp_responder_url: &str,
) -> Option<String> {
    let ocsp_request_der = create_ocsp_request(cert, issuer)?;
    let b64_encoded = base64::engine::general_purpose::STANDARD
        .encode(ocsp_request_der)
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    Some(format!("{ocsp_responder_url}/{b64_encoded}"))
}

/// This port's own: two rules ocsp_unittest's files do not reach, over SingleResponses built from
/// good_response.pem's own CertID and thisUpdate.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

    /// Mar 5 00:00:00 2017 GMT, ocsp_unittest's verification time.
    const VERIFY_TIME: i64 = 1488672000;

    /// good_response.pem's certificate and issuer, and its one SingleResponse's CertID and thisUpdate TLVs.
    struct Fixture {
        cert: Arc<ParsedCertificate>,
        issuer: Arc<ParsedCertificate>,
        cert_id_tlv: Vec<u8>,
        this_update_tlv: Vec<u8>,
    }

    fn fixture() -> Fixture {
        let blocks = read_test_data_from_pem_file(
            "testdata/ocsp_unittest/good_response.pem",
            &[
                required("OCSP RESPONSE"),
                required("CA CERTIFICATE"),
                required("CERTIFICATE"),
            ],
        );
        let response = parse_ocsp_response(&blocks["OCSP RESPONSE"]).expect("the response parses");
        let basic = response.basic.expect("a successful response");
        let data = parse_ocsp_response_data(basic.data).expect("its ResponseData parses");
        assert_eq!(data.responses.len(), 1);
        let mut outer = Parser::new(data.responses[0]);
        let mut single = outer.read_sequence().expect("a SingleResponse");
        let cert_id_tlv = single.read_raw_tlv().expect("certID").to_vec();
        single.read_raw_tlv().expect("certStatus");
        let this_update_tlv = single.read_raw_tlv().expect("thisUpdate").to_vec();
        Fixture {
            cert: ocsp_parse_certificate(&blocks["CERTIFICATE"]).expect("the certificate parses"),
            issuer: ocsp_parse_certificate(&blocks["CA CERTIFICATE"]).expect("the issuer parses"),
            cert_id_tlv,
            this_update_tlv,
        }
    }

    /// A SingleResponse with the fixture's CertID and thisUpdate and the CertStatus TLV `status`.
    fn single_response(f: &Fixture, status: &[u8]) -> Vec<u8> {
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |single| {
            single.add_bytes(&f.cert_id_tlv);
            single.add_bytes(status);
            single.add_bytes(&f.this_update_tlv);
        })
        .expect("a small SingleResponse");
        cbb.into_bytes()
    }

    /// revoked [1] IMPLICIT RevokedInfo, revoked at thisUpdate, with `reason` as its CRLReason when present.
    fn revoked(f: &Fixture, reason: Option<u8>) -> Vec<u8> {
        let mut cbb = Cbb::new();
        cbb.add_asn1(
            CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1,
            |info| {
                info.add_bytes(&f.this_update_tlv);
                if let Some(reason) = reason {
                    info.add_asn1(
                        CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED,
                        |explicit| {
                            explicit.add_asn1(CBS_ASN1_ENUMERATED, |value| value.add_u8(reason))
                        },
                    )?;
                }
                Ok(())
            },
        )
        .expect("a small RevokedInfo");
        cbb.into_bytes()
    }

    /// unknown [2] IMPLICIT NULL.
    const UNKNOWN: &[u8] = &[0x82, 0x00];

    /// CRLReason 7 is unused (RFC 5280 §5.3.1 Reason Code), so a RevokedInfo naming it does not parse; its
    /// neighbours do.
    #[test]
    fn crl_reason_seven_is_refused() {
        let f = fixture();
        let reason = |value| {
            parse_ocsp_single_response(&single_response(&f, &revoked(&f, Some(value))))
                .map(|single| single.cert_status.revocation_reason)
        };
        assert_eq!(reason(6), Some(Some(RevocationReason::CertificateHold)));
        assert_eq!(reason(7), None);
        assert_eq!(reason(8), Some(Some(RevocationReason::RemoveFromCrl)));
        assert_eq!(reason(11), None);
    }

    /// Of several up-to-date matching SingleResponses the strictest status wins, Revoked over Unknown, in
    /// either order.
    #[test]
    fn revoked_outranks_an_earlier_unknown() {
        let f = fixture();
        let unknown = single_response(&f, UNKNOWN);
        let revoked = single_response(&f, &revoked(&f, None));
        for responses in [[&unknown, &revoked], [&revoked, &unknown]] {
            let data = OcspResponseData {
                version: 0,
                responder_id: ResponderId::KeyHash(&[0; SHA_DIGEST_LENGTH]),
                // Not read when choosing among the SingleResponses.
                produced_at: GeneralizedTime {
                    year: 2017,
                    month: 3,
                    day: 1,
                    hours: 0,
                    minutes: 0,
                    seconds: 0,
                },
                responses: responses.iter().map(|r| r.as_slice()).collect(),
                extensions: None,
            };
            let mut details = OcspVerifyResponseStatus::NotChecked;
            let status = get_revocation_status_for_cert(
                &data,
                &f.cert,
                &f.issuer,
                VERIFY_TIME,
                Some(7 * 24 * 60 * 60),
                &mut details,
            );
            assert_eq!(status, OcspRevocationStatus::Revoked);
            assert_eq!(details, OcspVerifyResponseStatus::Provided);
        }
    }
}
