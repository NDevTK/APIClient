//! BoringSSL pki/parse_certificate.cc: RFC 5280 §4.1's Certificate and TBSCertificate, an Extension and the
//! Extensions SEQUENCE, and the §4.2.1 extensions whose syntax the verifier reads (basic constraints, key usage,
//! authority information access, CRL distribution points, authority and subject key identifiers). Parsing checks
//! the DER and the syntax; every value it returns borrows the input, and none is checked against anything else.

use std::collections::BTreeMap;

use super::cert_error_id::CertErrorId;
use super::cert_error_params::create_cert_error_params_1_size_t;
use super::cert_errors::{CertErrors, Severity};
use super::general_names::GeneralNames;
use super::parse_name::parse_name;
use super::parse_values::{
    BitString, GeneralizedTime, is_valid_integer, parse_bit_string, parse_bool,
    parse_generalized_time, parse_uint8, parse_utc_time,
};
use super::parser::Parser;
use super::signature_algorithm::parse_algorithm_identifier;
use crate::ssl::bytestring::{
    Asn1Tag, CBS_ASN1_BOOLEAN, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC,
    CBS_ASN1_GENERALIZEDTIME, CBS_ASN1_INTEGER, CBS_ASN1_OBJECT, CBS_ASN1_OCTETSTRING,
    CBS_ASN1_RELATIVE_OID, CBS_ASN1_UTCTIME, Cbs,
};

static CERTIFICATE_NOT_SEQUENCE: CertErrorId =
    CertErrorId::new("Failed parsing Certificate SEQUENCE");
static UNCONSUMED_DATA_INSIDE_CERTIFICATE_SEQUENCE: CertErrorId =
    CertErrorId::new("Unconsumed data inside Certificate SEQUENCE");
static UNCONSUMED_DATA_AFTER_CERTIFICATE_SEQUENCE: CertErrorId =
    CertErrorId::new("Unconsumed data after Certificate SEQUENCE");
static TBS_CERTIFICATE_NOT_SEQUENCE: CertErrorId =
    CertErrorId::new("Couldn't read tbsCertificate as SEQUENCE");
static SIGNATURE_ALGORITHM_NOT_SEQUENCE: CertErrorId =
    CertErrorId::new("Couldn't read Certificate.signatureAlgorithm as SEQUENCE");
static SIGNATURE_VALUE_NOT_BIT_STRING: CertErrorId =
    CertErrorId::new("Couldn't read Certificate.signatureValue as BIT STRING");
static UNCONSUMED_DATA_INSIDE_TBS_CERTIFICATE_SEQUENCE: CertErrorId =
    CertErrorId::new("Unconsumed data inside TBSCertificate");
static TBS_NOT_SEQUENCE: CertErrorId = CertErrorId::new("Failed parsing TBSCertificate SEQUENCE");
static FAILED_READING_VERSION: CertErrorId = CertErrorId::new("Failed reading version");
static FAILED_PARSING_VERSION: CertErrorId = CertErrorId::new("Failed parsing version");
static VERSION_EXPLICITLY_V1: CertErrorId =
    CertErrorId::new("Version explicitly V1 (should be omitted)");
static FAILED_READING_SERIAL_NUMBER: CertErrorId = CertErrorId::new("Failed reading serialNumber");
static FAILED_READING_SIGNATURE_VALUE: CertErrorId = CertErrorId::new("Failed reading signature");
static FAILED_READING_ISSUER: CertErrorId = CertErrorId::new("Failed reading issuer");
static FAILED_READING_VALIDITY: CertErrorId = CertErrorId::new("Failed reading validity");
static FAILED_PARSING_VALIDITY: CertErrorId = CertErrorId::new("Failed parsing validity");
static FAILED_READING_SUBJECT: CertErrorId = CertErrorId::new("Failed reading subject");
static FAILED_READING_SPKI: CertErrorId = CertErrorId::new("Failed reading subjectPublicKeyInfo");
static FAILED_READING_ISSUER_UNIQUE_ID: CertErrorId =
    CertErrorId::new("Failed reading issuerUniqueId");
static FAILED_PARSING_ISSUER_UNIQUE_ID: CertErrorId =
    CertErrorId::new("Failed parsing issuerUniqueId");
static ISSUER_UNIQUE_ID_NOT_EXPECTED: CertErrorId =
    CertErrorId::new("Unexpected issuerUniqueId (must be V2 or V3 certificate)");
static FAILED_READING_SUBJECT_UNIQUE_ID: CertErrorId =
    CertErrorId::new("Failed reading subjectUniqueId");
static FAILED_PARSING_SUBJECT_UNIQUE_ID: CertErrorId =
    CertErrorId::new("Failed parsing subjectUniqueId");
static SUBJECT_UNIQUE_ID_NOT_EXPECTED: CertErrorId =
    CertErrorId::new("Unexpected subjectUniqueId (must be V2 or V3 certificate)");
static FAILED_READING_EXTENSIONS: CertErrorId =
    CertErrorId::new("Failed reading extensions SEQUENCE");
static UNEXPECTED_EXTENSIONS: CertErrorId =
    CertErrorId::new("Unexpected extensions (must be V3 certificate)");
static SERIAL_NUMBER_IS_NEGATIVE: CertErrorId = CertErrorId::new("Serial number is negative");
static SERIAL_NUMBER_IS_ZERO: CertErrorId = CertErrorId::new("Serial number is zero");
static SERIAL_NUMBER_LENGTH_OVER_20: CertErrorId =
    CertErrorId::new("Serial number is longer than 20 octets");
static SERIAL_NUMBER_NOT_VALID_INTEGER: CertErrorId =
    CertErrorId::new("Serial number is not a valid INTEGER");

/// id-ce-subjectKeyIdentifier, 2.5.29.14 (RFC 5280 §4.2.1.2).
pub const SUBJECT_KEY_IDENTIFIER_OID: &[u8] = &[0x55, 0x1d, 0x0e];
/// id-ce-keyUsage, 2.5.29.15 (§4.2.1.3).
pub const KEY_USAGE_OID: &[u8] = &[0x55, 0x1d, 0x0f];
/// id-ce-subjectAltName, 2.5.29.17 (§4.2.1.6).
pub const SUBJECT_ALT_NAME_OID: &[u8] = &[0x55, 0x1d, 0x11];
/// id-ce-basicConstraints, 2.5.29.19 (§4.2.1.9).
pub const BASIC_CONSTRAINTS_OID: &[u8] = &[0x55, 0x1d, 0x13];
/// id-ce-nameConstraints, 2.5.29.30 (§4.2.1.10).
pub const NAME_CONSTRAINTS_OID: &[u8] = &[0x55, 0x1d, 0x1e];
/// id-ce-certificatePolicies, 2.5.29.32 (§4.2.1.4).
pub const CERTIFICATE_POLICIES_OID: &[u8] = &[0x55, 0x1d, 0x20];
/// id-ce-authorityKeyIdentifier, 2.5.29.35 (§4.2.1.1).
pub const AUTHORITY_KEY_IDENTIFIER_OID: &[u8] = &[0x55, 0x1d, 0x23];
/// id-ce-policyConstraints, 2.5.29.36 (§4.2.1.11).
pub const POLICY_CONSTRAINTS_OID: &[u8] = &[0x55, 0x1d, 0x24];
/// id-ce-extKeyUsage, 2.5.29.37 (§4.2.1.12).
pub const EXT_KEY_USAGE_OID: &[u8] = &[0x55, 0x1d, 0x25];
/// id-pe-authorityInfoAccess, 1.3.6.1.5.5.7.1.1 (§4.2.2.1).
pub const AUTHORITY_INFO_ACCESS_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x01];
/// id-ad-caIssuers, 1.3.6.1.5.5.7.48.2.
pub const AD_CA_ISSUERS_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x02];
/// id-ad-ocsp, 1.3.6.1.5.5.7.48.1.
pub const AD_OCSP_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01];
/// id-ce-cRLDistributionPoints, 2.5.29.31 (§4.2.1.13).
pub const CRL_DISTRIBUTION_POINTS_OID: &[u8] = &[0x55, 0x1d, 0x1f];
/// RFC 6962 §3.1's critical poison extension, 1.3.6.1.4.1.11129.2.4.3.
pub const CT_POISON_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x03];
/// XCN_OID_APPLICATION_CERT_POLICIES, Microsoft's application policies, 1.3.6.1.4.1.311.21.10.
pub const MS_APPLICATION_POLICIES_OID: &[u8] =
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x15, 0x0a];
/// GSMA RCC.16's id-participantInformation, 2.23.146.2.1.4.
pub const RCS_MLS_PARTICIPANT_INFORMATION: &[u8] = &[0x67, 0x81, 0x12, 0x02, 0x01, 0x04];
/// GSMA RCC.16's id-acsParticipantInformation, 2.23.146.2.1.5.
pub const RCS_MLS_ACS_PARTICIPANT_INFORMATION: &[u8] = &[0x67, 0x81, 0x12, 0x02, 0x01, 0x05];

/// IsSequenceTLV: `input` is one SEQUENCE and nothing else.
fn is_sequence_tlv(input: &[u8]) -> bool {
    let mut parser = Parser::new(input);
    parser.read_sequence().is_some() && !parser.has_more()
}

/// ReadSequenceTLV: the next element, whole, which must be a SEQUENCE.
fn read_sequence_tlv<'a>(parser: &mut Parser<'a>) -> Option<&'a [u8]> {
    parser.read_raw_tlv().filter(|tlv| is_sequence_tlv(tlv))
}

/// ParseVersion: `Version ::= INTEGER { v1(0), v2(1), v3(2) }`, no other value.
fn parse_version(input: &[u8]) -> Option<CertificateVersion> {
    let mut parser = Parser::new(input);
    let version = match parser.read_uint64()? {
        0 => CertificateVersion::V1,
        1 => CertificateVersion::V2,
        2 => CertificateVersion::V3,
        _ => return None,
    };
    (!parser.has_more()).then_some(version)
}

/// VerifySerialNumber: whether a CertificateSerialNumber's contents are a DER INTEGER (RFC 5280 §4.1.2.2). A
/// negative or zero serial and one longer than 20 octets are warnings, since §4.1.2.2 tells users to handle
/// non-conforming CAs' serials. With `warnings_only` an invalid INTEGER is a warning too.
pub fn verify_serial_number(value: &[u8], warnings_only: bool, errors: &mut CertErrors) -> bool {
    let severity = if warnings_only {
        Severity::Warning
    } else {
        Severity::High
    };
    let Some(negative) = is_valid_integer(value) else {
        errors.add(severity, &SERIAL_NUMBER_NOT_VALID_INTEGER, None);
        return false;
    };
    if negative {
        errors.add_warning(&SERIAL_NUMBER_IS_NEGATIVE);
    }
    if value == [0] {
        errors.add_warning(&SERIAL_NUMBER_IS_ZERO);
    }
    if value.len() > 20 {
        errors.add_warning_with(
            &SERIAL_NUMBER_LENGTH_OVER_20,
            create_cert_error_params_1_size_t("length", value.len()),
        );
    }
    true
}

/// ReadUTCOrGeneralizedTime: RFC 5280's `Time ::= CHOICE { utcTime UTCTime, generalTime GeneralizedTime }`.
pub fn read_utc_or_generalized_time(parser: &mut Parser<'_>) -> Option<GeneralizedTime> {
    match parser.read_tag_and_value()? {
        (CBS_ASN1_UTCTIME, value) => parse_utc_time(value),
        (CBS_ASN1_GENERALIZEDTIME, value) => parse_generalized_time(value),
        _ => None,
    }
}

/// ParseValidity: `Validity ::= SEQUENCE { notBefore Time, notAfter Time }`, as (notBefore, notAfter). RFC 5280
/// does not require notBefore <= notAfter, so neither does parsing; such a certificate is expired at every time.
pub fn parse_validity(validity_tlv: &[u8]) -> Option<(GeneralizedTime, GeneralizedTime)> {
    let mut parser = Parser::new(validity_tlv);
    let mut validity_parser = parser.read_sequence()?;
    let not_before = read_utc_or_generalized_time(&mut validity_parser)?;
    let not_after = read_utc_or_generalized_time(&mut validity_parser)?;
    // Validity has no extension point.
    if parser.has_more() || validity_parser.has_more() {
        return None;
    }
    Some((not_before, not_after))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParseCertificateOptions {
    /// Accept a serial number that is not a valid INTEGER, recording it as a warning.
    pub allow_invalid_serial_numbers: bool,
}

/// ParseCertificate's out-parameters: RFC 5280 §4.1's Certificate SEQUENCE, field by field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedCertificateFields<'a> {
    /// tbsCertificate: a whole SEQUENCE TLV, its contents unchecked (parse_tbs_certificate reads them).
    pub tbs_certificate_tlv: &'a [u8],
    /// signatureAlgorithm: a whole SEQUENCE TLV, its contents unchecked.
    pub signature_algorithm_tlv: &'a [u8],
    /// signatureValue: a valid BIT STRING.
    pub signature_value: BitString<'a>,
}

/// ParseCertificate: `Certificate ::= SEQUENCE { tbsCertificate, signatureAlgorithm, signatureValue }` with
/// nothing after it. Every refusal records its error.
pub fn parse_certificate<'a>(
    certificate_tlv: &'a [u8],
    errors: &mut CertErrors,
) -> Option<ParsedCertificateFields<'a>> {
    let mut parser = Parser::new(certificate_tlv);
    let Some(mut certificate_parser) = parser.read_sequence() else {
        errors.add_error(&CERTIFICATE_NOT_SEQUENCE);
        return None;
    };
    let Some(tbs_certificate_tlv) = read_sequence_tlv(&mut certificate_parser) else {
        errors.add_error(&TBS_CERTIFICATE_NOT_SEQUENCE);
        return None;
    };
    let Some(signature_algorithm_tlv) = read_sequence_tlv(&mut certificate_parser) else {
        errors.add_error(&SIGNATURE_ALGORITHM_NOT_SEQUENCE);
        return None;
    };
    let Some(signature_value) = certificate_parser.read_bit_string() else {
        errors.add_error(&SIGNATURE_VALUE_NOT_BIT_STRING);
        return None;
    };
    // Certificate has no extension point.
    if certificate_parser.has_more() {
        errors.add_error(&UNCONSUMED_DATA_INSIDE_CERTIFICATE_SEQUENCE);
        return None;
    }
    if parser.has_more() {
        errors.add_error(&UNCONSUMED_DATA_AFTER_CERTIFICATE_SEQUENCE);
        return None;
    }
    Some(ParsedCertificateFields {
        tbs_certificate_tlv,
        signature_algorithm_tlv,
        signature_value,
    })
}

/// CertificateVersion: `Version ::= INTEGER { v1(0), v2(1), v3(2) }`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CertificateVersion {
    #[default]
    V1,
    V2,
    V3,
}

/// ParsedTbsCertificate: the fields of RFC 5280 §4.1's TBSCertificate, as parse_tbs_certificate checks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedTbsCertificate<'a> {
    /// v1, v2 or v3; v1 only when the field was omitted, as DER requires of the DEFAULT.
    pub version: CertificateVersion,
    /// The INTEGER's contents (1000 is {0x03, 0xe8}); a valid INTEGER unless allow_invalid_serial_numbers.
    pub serial_number: &'a [u8],
    /// signature: a whole SEQUENCE TLV, its contents unchecked.
    pub signature_algorithm_tlv: &'a [u8],
    /// issuer: a whole SEQUENCE TLV, its contents unchecked.
    pub issuer_tlv: &'a [u8],
    /// Valid DER times, in no checked order and against no clock.
    pub validity_not_before: GeneralizedTime,
    pub validity_not_after: GeneralizedTime,
    /// validity: the whole SEQUENCE TLV.
    pub validity_tlv: &'a [u8],
    /// subject: a whole SEQUENCE TLV, its contents unchecked.
    pub subject_tlv: &'a [u8],
    /// subjectPublicKeyInfo: a whole SEQUENCE TLV, its contents unchecked.
    pub spki_tlv: &'a [u8],
    /// Everything in the TBSCertificate after subjectPublicKeyInfo, unchecked.
    pub bytes_after_spki: &'a [u8],
    /// issuerUniqueID and subjectUniqueID: valid BIT STRINGs, present only in v2 or v3.
    pub issuer_unique_id: Option<BitString<'a>>,
    pub subject_unique_id: Option<BitString<'a>>,
    /// extensions: the SEQUENCE TLV inside the EXPLICIT [3], its contents unchecked; present only in v3.
    pub extensions_tlv: Option<&'a [u8]>,
}

/// ParseTbsCertificate: RFC 5280 §4.1's TBSCertificate with nothing after it.
///
/// ```text
/// TBSCertificate  ::=  SEQUENCE  {
///      version         [0]  EXPLICIT Version DEFAULT v1,
///      serialNumber         CertificateSerialNumber,
///      signature            AlgorithmIdentifier,
///      issuer               Name,
///      validity             Validity,
///      subject              Name,
///      subjectPublicKeyInfo SubjectPublicKeyInfo,
///      issuerUniqueID  [1]  IMPLICIT UniqueIdentifier OPTIONAL,
///      subjectUniqueID [2]  IMPLICIT UniqueIdentifier OPTIONAL,
///      extensions      [3]  EXPLICIT Extensions OPTIONAL }
/// ```
pub fn parse_tbs_certificate<'a>(
    tbs_tlv: &'a [u8],
    options: &ParseCertificateOptions,
    errors: &mut CertErrors,
) -> Option<ParsedTbsCertificate<'a>> {
    let mut parser = Parser::new(tbs_tlv);
    let Some(mut tbs_parser) = parser.read_sequence() else {
        errors.add_error(&TBS_NOT_SEQUENCE);
        return None;
    };

    let Some(version) =
        tbs_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)
    else {
        errors.add_error(&FAILED_READING_VERSION);
        return None;
    };
    let version = match version {
        Some(version) => {
            let Some(version) = parse_version(version) else {
                errors.add_error(&FAILED_PARSING_VERSION);
                return None;
            };
            if version == CertificateVersion::V1 {
                // v1 is the DEFAULT, so DER omits it.
                errors.add_error(&VERSION_EXPLICITLY_V1);
                return None;
            }
            version
        }
        None => CertificateVersion::V1,
    };

    let Some(serial_number) = tbs_parser.read_tag(CBS_ASN1_INTEGER) else {
        errors.add_error(&FAILED_READING_SERIAL_NUMBER);
        return None;
    };
    if !verify_serial_number(serial_number, options.allow_invalid_serial_numbers, errors)
        && !options.allow_invalid_serial_numbers
    {
        return None;
    }

    let Some(signature_algorithm_tlv) = read_sequence_tlv(&mut tbs_parser) else {
        errors.add_error(&FAILED_READING_SIGNATURE_VALUE);
        return None;
    };
    let Some(issuer_tlv) = read_sequence_tlv(&mut tbs_parser) else {
        errors.add_error(&FAILED_READING_ISSUER);
        return None;
    };
    let Some(validity_tlv) = tbs_parser.read_raw_tlv() else {
        errors.add_error(&FAILED_READING_VALIDITY);
        return None;
    };
    let Some((validity_not_before, validity_not_after)) = parse_validity(validity_tlv) else {
        errors.add_error(&FAILED_PARSING_VALIDITY);
        return None;
    };
    let Some(subject_tlv) = read_sequence_tlv(&mut tbs_parser) else {
        errors.add_error(&FAILED_READING_SUBJECT);
        return None;
    };
    let Some(spki_tlv) = read_sequence_tlv(&mut tbs_parser) else {
        errors.add_error(&FAILED_READING_SPKI);
        return None;
    };
    let bytes_after_spki = tbs_parser.remaining_bytes();

    let issuer_unique_id = read_unique_id(
        &mut tbs_parser,
        CBS_ASN1_CONTEXT_SPECIFIC | 1,
        version,
        [
            &FAILED_READING_ISSUER_UNIQUE_ID,
            &FAILED_PARSING_ISSUER_UNIQUE_ID,
            &ISSUER_UNIQUE_ID_NOT_EXPECTED,
        ],
        errors,
    )?;
    let subject_unique_id = read_unique_id(
        &mut tbs_parser,
        CBS_ASN1_CONTEXT_SPECIFIC | 2,
        version,
        [
            &FAILED_READING_SUBJECT_UNIQUE_ID,
            &FAILED_PARSING_SUBJECT_UNIQUE_ID,
            &SUBJECT_UNIQUE_ID_NOT_EXPECTED,
        ],
        errors,
    )?;

    let Some(extensions_tlv) =
        tbs_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 3)
    else {
        errors.add_error(&FAILED_READING_EXTENSIONS);
        return None;
    };
    if let Some(extensions_tlv) = extensions_tlv {
        if !is_sequence_tlv(extensions_tlv) {
            errors.add_error(&FAILED_READING_EXTENSIONS);
            return None;
        }
        if version != CertificateVersion::V3 {
            errors.add_error(&UNEXPECTED_EXTENSIONS);
            return None;
        }
    }

    // RFC 5912 gives TBSCertificate an extension point at its end, but v1 to v3, the versions parsed, put
    // nothing there.
    if tbs_parser.has_more() {
        errors.add_error(&UNCONSUMED_DATA_INSIDE_TBS_CERTIFICATE_SEQUENCE);
        return None;
    }
    if parser.has_more() {
        return None;
    }
    Some(ParsedTbsCertificate {
        version,
        serial_number,
        signature_algorithm_tlv,
        issuer_tlv,
        validity_not_before,
        validity_not_after,
        validity_tlv,
        subject_tlv,
        spki_tlv,
        bytes_after_spki,
        issuer_unique_id,
        subject_unique_id,
        extensions_tlv,
    })
}

/// issuerUniqueID or subjectUniqueID, `[n] IMPLICIT UniqueIdentifier OPTIONAL` with UniqueIdentifier a BIT
/// STRING, allowed only in v2 and v3. `ids` are the reading, parsing and version errors, in that order.
/// Some(None) when absent; None when refused, its error recorded.
fn read_unique_id<'a>(
    tbs_parser: &mut Parser<'a>,
    tag: Asn1Tag,
    version: CertificateVersion,
    ids: [&'static CertErrorId; 3],
    errors: &mut CertErrors,
) -> Option<Option<BitString<'a>>> {
    let [failed_reading, failed_parsing, not_expected] = ids;
    let Some(unique_id) = tbs_parser.read_optional_tag(tag) else {
        errors.add_error(failed_reading);
        return None;
    };
    let Some(unique_id) = unique_id else {
        return Some(None);
    };
    let Some(unique_id) = parse_bit_string(unique_id) else {
        errors.add_error(failed_parsing);
        return None;
    };
    if version == CertificateVersion::V1 {
        errors.add_error(not_expected);
        return None;
    }
    Some(Some(unique_id))
}

/// ParsedExtension: an Extension (RFC 5280 §4.1), its extnValue the OCTET STRING's contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedExtension<'a> {
    pub oid: &'a [u8],
    pub value: &'a [u8],
    pub critical: bool,
}

/// ParseExtension: `Extension ::= SEQUENCE { extnID OBJECT IDENTIFIER, critical BOOLEAN DEFAULT FALSE,
/// extnValue OCTET STRING }` with nothing after it. An explicit FALSE is refused, since DER omits a DEFAULT.
pub fn parse_extension(extension_tlv: &[u8]) -> Option<ParsedExtension<'_>> {
    let mut parser = Parser::new(extension_tlv);
    let mut extension_parser = parser.read_sequence()?;
    let oid = extension_parser.read_tag(CBS_ASN1_OBJECT)?;
    let critical = match extension_parser.read_optional_tag(CBS_ASN1_BOOLEAN)? {
        Some(critical) => {
            if !parse_bool(critical)? {
                return None;
            }
            true
        }
        None => false,
    };
    let value = extension_parser.read_tag(CBS_ASN1_OCTETSTRING)?;
    // Extension has no extension point; everything goes in extnValue.
    if extension_parser.has_more() || parser.has_more() {
        return None;
    }
    Some(ParsedExtension {
        oid,
        value,
        critical,
    })
}

/// ParseExtensions: `Extensions ::= SEQUENCE SIZE (1..MAX) OF Extension`, keyed by extnID. RFC 5280 §4.2 lets
/// an extension appear at most once, so a repeated extnID is refused. Verification consumes each critical one.
pub fn parse_extensions(extensions_tlv: &[u8]) -> Option<BTreeMap<&[u8], ParsedExtension<'_>>> {
    let mut parser = Parser::new(extensions_tlv);
    let mut extensions_parser = parser.read_sequence()?;
    if !extensions_parser.has_more() {
        return None;
    }
    let mut extensions = BTreeMap::new();
    while extensions_parser.has_more() {
        let extension = parse_extension(extensions_parser.read_raw_tlv()?)?;
        if extensions.insert(extension.oid, extension).is_some() {
            return None;
        }
    }
    if parser.has_more() {
        return None;
    }
    Some(extensions)
}

/// ConsumeExtension: removes and returns the extension with extnID `oid`.
pub fn consume_extension<'a>(
    oid: &[u8],
    unconsumed_extensions: &mut BTreeMap<&'a [u8], ParsedExtension<'a>>,
) -> Option<ParsedExtension<'a>> {
    unconsumed_extensions.remove(oid)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParsedBasicConstraints {
    pub is_ca: bool,
    pub has_path_len: bool,
    /// Zero when absent.
    pub path_len: u8,
}

/// ParseBasicConstraints: `BasicConstraints ::= SEQUENCE { cA BOOLEAN DEFAULT FALSE, pathLenConstraint INTEGER
/// (0..MAX) OPTIONAL }` (RFC 5280 §4.2.1.9), pathLenConstraint at most 255. An explicit cA FALSE is accepted,
/// though DER omits a DEFAULT, because many certificates encode it.
pub fn parse_basic_constraints(basic_constraints_tlv: &[u8]) -> Option<ParsedBasicConstraints> {
    let mut parser = Parser::new(basic_constraints_tlv);
    let mut sequence_parser = parser.read_sequence()?;
    let is_ca = match sequence_parser.read_optional_tag(CBS_ASN1_BOOLEAN)? {
        Some(ca) => parse_bool(ca)?,
        None => false,
    };
    let (has_path_len, path_len) = match sequence_parser.read_optional_tag(CBS_ASN1_INTEGER)? {
        Some(encoded_path_len) => (true, parse_uint8(encoded_path_len)?),
        None => (false, 0),
    };
    if sequence_parser.has_more() || parser.has_more() {
        return None;
    }
    Some(ParsedBasicConstraints {
        is_ca,
        has_path_len,
        path_len,
    })
}

/// KeyUsageBit: a KeyUsage bit's index from the BIT STRING's most significant bit (RFC 5280 §4.2.1.3).
pub const KEY_USAGE_BIT_DIGITAL_SIGNATURE: usize = 0;
pub const KEY_USAGE_BIT_NON_REPUDIATION: usize = 1;
pub const KEY_USAGE_BIT_KEY_ENCIPHERMENT: usize = 2;
pub const KEY_USAGE_BIT_DATA_ENCIPHERMENT: usize = 3;
pub const KEY_USAGE_BIT_KEY_AGREEMENT: usize = 4;
pub const KEY_USAGE_BIT_KEY_CERT_SIGN: usize = 5;
pub const KEY_USAGE_BIT_CRL_SIGN: usize = 6;
pub const KEY_USAGE_BIT_ENCIPHER_ONLY: usize = 7;
pub const KEY_USAGE_BIT_DECIPHER_ONLY: usize = 8;

/// ParseKeyUsage: a KeyUsage BIT STRING with nothing after it and, as §4.2.1.3 requires, at least one bit set.
/// The BIT STRING's unused bits are zero, so testing whole octets is testing the used bits.
pub fn parse_key_usage(key_usage_tlv: &[u8]) -> Option<BitString<'_>> {
    let mut parser = Parser::new(key_usage_tlv);
    let key_usage = parser.read_bit_string()?;
    if parser.has_more() || key_usage.bytes().iter().all(|&b| b == 0) {
        return None;
    }
    Some(key_usage)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorityInfoAccessDescription<'a> {
    pub access_method_oid: &'a [u8],
    /// The accessLocation GeneralName's whole TLV, unchecked.
    pub access_location: &'a [u8],
}

/// ParseAuthorityInfoAccess: `AuthorityInfoAccessSyntax ::= SEQUENCE SIZE (1..MAX) OF AccessDescription`
/// (RFC 5280 §4.2.2.1), each `SEQUENCE { accessMethod OBJECT IDENTIFIER, accessLocation GeneralName }`.
/// Nothing after the outer SEQUENCE is checked, as BoringSSL checks nothing there.
pub fn parse_authority_info_access(
    authority_info_access_tlv: &[u8],
) -> Option<Vec<AuthorityInfoAccessDescription<'_>>> {
    let mut parser = Parser::new(authority_info_access_tlv);
    let mut sequence_parser = parser.read_sequence()?;
    if !sequence_parser.has_more() {
        return None;
    }
    let mut access_descriptions = Vec::new();
    while sequence_parser.has_more() {
        let mut access_description_parser = sequence_parser.read_sequence()?;
        let access_method_oid = access_description_parser.read_tag(CBS_ASN1_OBJECT)?;
        let access_location = access_description_parser.read_raw_tlv()?;
        if access_description_parser.has_more() {
            return None;
        }
        access_descriptions.push(AuthorityInfoAccessDescription {
            access_method_oid,
            access_location,
        });
    }
    Some(access_descriptions)
}

/// ParseAuthorityInfoAccessURIs: the uniformResourceIdentifier locations of the caIssuers and OCSP access
/// methods, as (caIssuers, OCSP), each checked to be ASCII and nothing more. Other methods and location types
/// are skipped.
pub fn parse_authority_info_access_uris(
    authority_info_access_tlv: &[u8],
) -> Option<(Vec<&str>, Vec<&str>)> {
    let mut ca_issuers_uris = Vec::new();
    let mut ocsp_uris = Vec::new();
    for access_description in parse_authority_info_access(authority_info_access_tlv)? {
        let mut access_location_parser = Parser::new(access_description.access_location);
        let (tag, value) = access_location_parser.read_tag_and_value()?;
        // uniformResourceIdentifier [6] IA5String
        if tag != CBS_ASN1_CONTEXT_SPECIFIC | 6 {
            continue;
        }
        if !value.is_ascii() {
            return None;
        }
        let uri = std::str::from_utf8(value).expect("ASCII is UTF-8");
        if access_description.access_method_oid == AD_CA_ISSUERS_OID {
            ca_issuers_uris.push(uri);
        } else if access_description.access_method_oid == AD_OCSP_OID {
            ocsp_uris.push(uri);
        }
    }
    Some((ca_issuers_uris, ocsp_uris))
}

/// ParsedDistributionPoint: a DistributionPoint (RFC 5280 §4.2.1.13).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedDistributionPoint<'a> {
    /// distributionPoint's fullName.
    pub distribution_point_fullname: Option<GeneralNames<'a>>,
    /// distributionPoint's nameRelativeToCRLIssuer, the RelativeDistinguishedName's contents.
    pub distribution_point_name_relative_to_crl_issuer: Option<&'a [u8]>,
    /// reasons: the ReasonFlags BIT STRING's contents, unchecked.
    pub reasons: Option<&'a [u8]>,
    /// cRLIssuer: the GeneralNames' contents, unchecked.
    pub crl_issuer: Option<&'a [u8]>,
}

/// ParseDistributionPointName: `DistributionPointName ::= CHOICE { fullName [0] GeneralNames,
/// nameRelativeToCRLIssuer [1] RelativeDistinguishedName }`, exactly one of them.
fn parse_distribution_point_name<'a>(
    dp_name: &'a [u8],
    distribution_point: &mut ParsedDistributionPoint<'a>,
) -> Option<()> {
    let mut parser = Parser::new(dp_name);
    if let Some(full_name) =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?
    {
        // BoringSSL drops these errors too; the distribution point is refused either way.
        let mut errors = CertErrors::new();
        distribution_point.distribution_point_fullname =
            Some(GeneralNames::create_from_value(full_name, &mut errors)?);
        return (!parser.has_more()).then_some(());
    }
    let relative =
        parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1)?;
    distribution_point.distribution_point_name_relative_to_crl_issuer = Some(relative?);
    (!parser.has_more()).then_some(())
}

/// ParseAndAddDistributionPoint: `DistributionPoint ::= SEQUENCE { distributionPoint [0] DistributionPointName
/// OPTIONAL, reasons [1] ReasonFlags OPTIONAL, cRLIssuer [2] GeneralNames OPTIONAL }`, of which §4.2.1.13
/// requires distributionPoint or cRLIssuer.
fn parse_and_add_distribution_point<'a>(
    parser: &mut Parser<'a>,
    distribution_points: &mut Vec<ParsedDistributionPoint<'a>>,
) -> Option<()> {
    let mut distribution_point = ParsedDistributionPoint::default();
    let mut distrib_point_parser = parser.read_sequence()?;
    let distribution_point_name =
        distrib_point_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?;
    if let Some(name) = distribution_point_name {
        parse_distribution_point_name(name, &mut distribution_point)?;
    }
    distribution_point.reasons =
        distrib_point_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | 1)?;
    distribution_point.crl_issuer = distrib_point_parser
        .read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 2)?;
    if distribution_point_name.is_none() && distribution_point.crl_issuer.is_none() {
        return None;
    }
    if distrib_point_parser.has_more() {
        return None;
    }
    distribution_points.push(distribution_point);
    Some(())
}

/// ParseCrlDistributionPoints: a cRLDistributionPoints extension's value, `CRLDistributionPoints ::= SEQUENCE
/// SIZE (1..MAX) OF DistributionPoint` (RFC 5280 §4.2.1.13), with nothing after it.
pub fn parse_crl_distribution_points(
    extension_value: &[u8],
) -> Option<Vec<ParsedDistributionPoint<'_>>> {
    let mut extension_value_parser = Parser::new(extension_value);
    let mut distribution_points_parser = extension_value_parser.read_sequence()?;
    if extension_value_parser.has_more() || !distribution_points_parser.has_more() {
        return None;
    }
    let mut distribution_points = Vec::new();
    while distribution_points_parser.has_more() {
        parse_and_add_distribution_point(
            &mut distribution_points_parser,
            &mut distribution_points,
        )?;
    }
    Some(distribution_points)
}

/// ParsedAuthorityKeyIdentifier: an AuthorityKeyIdentifier (RFC 5280 §4.2.1.1), each field its contents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParsedAuthorityKeyIdentifier<'a> {
    pub key_identifier: Option<&'a [u8]>,
    /// The GeneralNames' contents, unchecked.
    pub authority_cert_issuer: Option<&'a [u8]>,
    /// The CertificateSerialNumber's contents, unchecked.
    pub authority_cert_serial_number: Option<&'a [u8]>,
}

/// ParseAuthorityKeyIdentifier: `AuthorityKeyIdentifier ::= SEQUENCE { keyIdentifier [0] OPTIONAL,
/// authorityCertIssuer [1] OPTIONAL, authorityCertSerialNumber [2] OPTIONAL }` with nothing after it; the
/// issuer and serial both present or both absent. An empty SEQUENCE is accepted, as RFC 5280 does not forbid it.
pub fn parse_authority_key_identifier(
    extension_value: &[u8],
) -> Option<ParsedAuthorityKeyIdentifier<'_>> {
    let mut extension_value_parser = Parser::new(extension_value);
    let mut aki_parser = extension_value_parser.read_sequence()?;
    if extension_value_parser.has_more() {
        return None;
    }
    let key_identifier = aki_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC)?;
    let authority_cert_issuer =
        aki_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1)?;
    let authority_cert_serial_number =
        aki_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | 2)?;
    if authority_cert_issuer.is_some() != authority_cert_serial_number.is_some() {
        return None;
    }
    if aki_parser.has_more() {
        return None;
    }
    Some(ParsedAuthorityKeyIdentifier {
        key_identifier,
        authority_cert_issuer,
        authority_cert_serial_number,
    })
}

/// ParseSubjectKeyIdentifier: `SubjectKeyIdentifier ::= KeyIdentifier`, an OCTET STRING with nothing after it
/// (RFC 5280 §4.2.1.2); its contents.
pub fn parse_subject_key_identifier(extension_value: &[u8]) -> Option<&[u8]> {
    let mut extension_value_parser = Parser::new(extension_value);
    let subject_key_identifier = extension_value_parser.read_tag(CBS_ASN1_OCTETSTRING)?;
    (!extension_value_parser.has_more()).then_some(subject_key_identifier)
}

/// id-rdna-trustAnchorID, 1.3.6.1.5.5.7.25.3 (draft-ietf-plants-merkle-tree-certs-07 §5.1).
pub const RDNA_TRUST_ANCHOR_ID_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x19, 0x03];

/// id-pe-mtcCertificationAuthority-SHA256, 1.3.6.1.5.5.7.1.38 (the same draft's §5.5).
pub const MTC_CERTIFICATION_AUTHORITY_SHA256_OID: &[u8] =
    &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x26];

/// ParsedMtcCaInfo: an MTC CA certificate's CA ID, from its subject, and its extension's fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedMtcCaInfo<'a> {
    /// The contents of the subject's RELATIVE-OID.
    pub ca_id: &'a [u8],
    /// The CA cosigner's AlgorithmIdentifier.
    pub ca_cosign_algorithm_tlv: &'a [u8],
    pub min_serial: u64,
    pub max_serial: u64,
}

/// ParseMtcCaInfo: `MTCCertificationAuthority ::= SEQUENCE { signature AlgorithmIdentifier, minSerial INTEGER
/// (mtcMinSerial..mtcMaxSerial), maxSerial INTEGER (mtcMinSerial..mtcMaxSerial) }`, whose `extension` must be
/// critical, and the CA ID of `subject_tlv` (draft-ietf-plants-merkle-tree-certs-07 §5.5 and §5.1).
pub fn parse_mtc_ca_info<'a>(
    extension: &ParsedExtension<'a>,
    subject_tlv: &'a [u8],
) -> Option<ParsedMtcCaInfo<'a>> {
    /// mtcMinSerial, 2^48; mtcMaxSerial, 2^64-1, is what an u64 holds.
    const MTC_MIN_SERIAL: u64 = 1 << 48;
    if !extension.critical {
        return None;
    }
    let mut extension_parser = Parser::new(extension.value);
    let mut sequence_parser = extension_parser.read_sequence()?;
    if extension_parser.has_more() {
        return None;
    }
    let ca_cosign_algorithm_tlv = sequence_parser.read_raw_tlv()?;
    parse_algorithm_identifier(ca_cosign_algorithm_tlv)?;
    let min_serial = sequence_parser.read_uint64()?;
    let max_serial = sequence_parser.read_uint64()?;
    if sequence_parser.has_more() || min_serial < MTC_MIN_SERIAL || max_serial < MTC_MIN_SERIAL {
        return None;
    }
    Some(ParsedMtcCaInfo {
        ca_id: parse_mtc_ca_subject(subject_tlv)?,
        ca_cosign_algorithm_tlv,
        min_serial,
        max_serial,
    })
}

/// ParseMtcCaSubject: the CA ID of a subject that is one RDN of one id-rdna-trustAnchorID attribute.
fn parse_mtc_ca_subject(subject_tlv: &[u8]) -> Option<&[u8]> {
    let rdns = parse_name(subject_tlv)?;
    let [rdn] = rdns.as_slice() else {
        return None;
    };
    let [attribute] = rdn.as_slice() else {
        return None;
    };
    (attribute.attribute_type == RDNA_TRUST_ANCHOR_ID_OID
        && attribute.value_tag == CBS_ASN1_RELATIVE_OID
        && Cbs::new(attribute.value).is_valid_asn1_relative_oid())
    .then_some(attribute.value)
}

/// pki/parse_certificate_unittest.cc at b780f192, case for case, reading pki/testdata/parse_certificate_unittest.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::general_names::{
        GENERAL_NAME_DIRECTORY_NAME, GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER,
    };
    use crate::pki::parsed_certificate::ParsedCertificate;
    use crate::pki::test_helpers::{
        optional, read_test_data_from_pem_file, required, verify_cert_errors,
    };

    fn h(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
            .collect()
    }

    /// ToString: the test files state a parsed time as this text.
    fn to_string(time: &GeneralizedTime) -> String {
        format!(
            "year={}, month={}, day={}, hours={}, minutes={}, seconds={}",
            time.year, time.month, time.day, time.hours, time.minutes, time.seconds
        )
    }

    fn get_file_path(file_name: &str) -> String {
        format!("testdata/parse_certificate_unittest/{file_name}")
    }

    /// RunCertificateTest: success is expected iff the file has a TBS CERTIFICATE block; the errors and, on
    /// success, the three fields must match the file.
    fn run_certificate_test(file_name: &str) {
        let path = get_file_path(file_name);
        let blocks = read_test_data_from_pem_file(
            &path,
            &[
                required("CERTIFICATE"),
                optional("ERRORS"),
                optional("SIGNATURE"),
                optional("SIGNATURE ALGORITHM"),
                optional("TBS CERTIFICATE"),
            ],
        );
        let block = |name: &str| blocks.get(name).map_or(&[][..], Vec::as_slice);
        let expected_result = !block("TBS CERTIFICATE").is_empty();
        let mut errors = CertErrors::new();
        let parsed = parse_certificate(block("CERTIFICATE"), &mut errors);
        assert_eq!(expected_result, parsed.is_some(), "{path}");
        verify_cert_errors(block("ERRORS"), &errors, &path);
        if let Some(parsed) = parsed {
            assert_eq!(parsed.signature_value.unused_bits(), 0, "{path}");
            assert_eq!(parsed.signature_value.bytes(), block("SIGNATURE"), "{path}");
            assert_eq!(
                parsed.signature_algorithm_tlv,
                block("SIGNATURE ALGORITHM"),
                "{path}"
            );
            assert_eq!(
                parsed.tbs_certificate_tlv,
                block("TBS CERTIFICATE"),
                "{path}"
            );
        }
    }

    #[test]
    fn parse_certificate_test() {
        for file in [
            "cert_version3.pem",
            "cert_skeleton.pem",
            "cert_not_sequence.pem",
            "cert_data_after_signature.pem",
            "cert_missing_signature.pem",
            "cert_signature_not_bit_string.pem",
            "cert_empty_sequence.pem",
            "cert_algorithm_not_sequence.pem",
        ] {
            run_certificate_test(file);
        }
    }

    /// RunTbsCertificateTestGivenVersion: success is expected iff the file has an SPKI block; the errors and,
    /// on success, every field must match the file, the validity times as ToString's text.
    fn run_tbs_certificate_test_given_version(
        file_name: &str,
        expected_version: CertificateVersion,
    ) {
        let path = get_file_path(file_name);
        let blocks = read_test_data_from_pem_file(
            &path,
            &[
                required("TBS CERTIFICATE"),
                optional("SIGNATURE ALGORITHM"),
                optional("SERIAL NUMBER"),
                optional("ISSUER"),
                optional("VALIDITY NOTBEFORE"),
                optional("VALIDITY NOTAFTER"),
                optional("SUBJECT"),
                optional("SPKI"),
                optional("ISSUER UNIQUE ID"),
                optional("SUBJECT UNIQUE ID"),
                optional("EXTENSIONS"),
                optional("ERRORS"),
            ],
        );
        let block = |name: &str| blocks.get(name).map_or(&[][..], Vec::as_slice);
        let expected_result = !block("SPKI").is_empty();
        let mut errors = CertErrors::new();
        let parsed = parse_tbs_certificate(
            block("TBS CERTIFICATE"),
            &ParseCertificateOptions::default(),
            &mut errors,
        );
        assert_eq!(expected_result, parsed.is_some(), "{path}");
        verify_cert_errors(block("ERRORS"), &errors, &path);
        let Some(parsed) = parsed else {
            return;
        };
        assert_eq!(parsed.version, expected_version, "{path}");
        assert_eq!(parsed.serial_number, block("SERIAL NUMBER"), "{path}");
        assert_eq!(
            parsed.signature_algorithm_tlv,
            block("SIGNATURE ALGORITHM"),
            "{path}"
        );
        assert_eq!(parsed.issuer_tlv, block("ISSUER"), "{path}");
        assert_eq!(
            to_string(&parsed.validity_not_before).as_bytes(),
            block("VALIDITY NOTBEFORE"),
            "{path}"
        );
        assert_eq!(
            to_string(&parsed.validity_not_after).as_bytes(),
            block("VALIDITY NOTAFTER"),
            "{path}"
        );
        assert_eq!(parsed.subject_tlv, block("SUBJECT"), "{path}");
        assert_eq!(parsed.spki_tlv, block("SPKI"), "{path}");
        assert_eq!(
            parsed.issuer_unique_id.map_or(&[][..], |b| b.bytes()),
            block("ISSUER UNIQUE ID"),
            "{path}"
        );
        assert_eq!(
            parsed.issuer_unique_id.is_some(),
            !block("ISSUER UNIQUE ID").is_empty(),
            "{path}"
        );
        assert_eq!(
            parsed.subject_unique_id.map_or(&[][..], |b| b.bytes()),
            block("SUBJECT UNIQUE ID"),
            "{path}"
        );
        assert_eq!(
            parsed.subject_unique_id.is_some(),
            !block("SUBJECT UNIQUE ID").is_empty(),
            "{path}"
        );
        assert_eq!(
            parsed.extensions_tlv.unwrap_or_default(),
            block("EXTENSIONS"),
            "{path}"
        );
        assert_eq!(
            parsed.extensions_tlv.is_some(),
            !block("EXTENSIONS").is_empty(),
            "{path}"
        );
    }

    #[test]
    fn parse_tbs_certificate_test() {
        use CertificateVersion::{V1, V2, V3};
        for (file, version) in [
            ("tbs_v3_no_optionals.pem", V3),
            ("tbs_v3_extensions.pem", V3),
            ("tbs_v1.pem", V1),
            ("tbs_explicit_v1.pem", V3),
            ("tbs_v1_extensions.pem", V3),
            ("tbs_v2_extensions.pem", V3),
            ("tbs_v2_no_optionals.pem", V2),
            ("tbs_v2_issuer_unique_id.pem", V2),
            ("tbs_v2_issuer_and_subject_unique_id.pem", V2),
            ("tbs_v3_all_optionals.pem", V3),
            ("tbs_v4.pem", V3),
            ("tbs_v3_data_after_extensions.pem", V3),
            ("tbs_v3_real.pem", V3),
            ("tbs_validity_both_utc_time.pem", V3),
            ("tbs_validity_both_generalized_time.pem", V3),
            ("tbs_validity_utc_time_and_generalized_time.pem", V3),
            ("tbs_validity_generalized_time_and_utc_time.pem", V3),
            ("tbs_validity_relaxed.pem", V3),
        ] {
            run_tbs_certificate_test_given_version(file, version);
        }
    }

    fn key_usage_bits(der: &[u8]) -> Option<[bool; 9]> {
        let key_usage = parse_key_usage(der)?;
        Some(std::array::from_fn(|bit| key_usage.asserts_bit(bit)))
    }

    #[test]
    fn parse_key_usage_test() {
        assert_eq!(key_usage_bits(&[0x03, 0x02, 0x07, 0x00]), None);
        assert_eq!(
            key_usage_bits(&[0x03, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00]),
            None
        );
        assert_eq!(
            key_usage_bits(&[0x03, 0x05, 0x00, 0x00, 0x00, 0x00, 0x02]),
            Some([false; 9])
        );
        let mut three_bits = [false; 9];
        three_bits[KEY_USAGE_BIT_DIGITAL_SIGNATURE] = true;
        three_bits[KEY_USAGE_BIT_KEY_ENCIPHERMENT] = true;
        assert_eq!(key_usage_bits(&[0x03, 0x02, 0x05, 0xa0]), Some(three_bits));
        let mut decipher_only = [false; 9];
        decipher_only[KEY_USAGE_BIT_DECIPHER_ONLY] = true;
        assert_eq!(
            key_usage_bits(&[0x03, 0x03, 0x07, 0x00, 0x80]),
            Some(decipher_only)
        );
        assert_eq!(key_usage_bits(&[0x03, 0x01, 0x00]), None);
    }

    #[test]
    fn parse_authority_info_access_basic_tests() {
        let der = h(concat!(
            "3081c3301d06082b06010505073001a411300f310d300b060355040313046f637370302206082b0601050507",
            "3002a41630143112301006035504031309636120697373756572302a06082b06010505073003861e68747470",
            "3a2f2f6e6f6e7374616e646172642e6578616d706c652e636f6d302306082b060105050730018617687474",
            "703a2f2f6f6373702e6578616d706c652e636f6d302d06082b060105050730028621687474703a2f2f7777",
            "772e6578616d706c652e636f6d2f6973737565722e637274"
        ));
        let descriptions = parse_authority_info_access(&der).unwrap();
        let expected = [
            (
                AD_OCSP_OID.to_vec(),
                h("a411300f310d300b060355040313046f637370"),
            ),
            (
                AD_CA_ISSUERS_OID.to_vec(),
                h("a41630143112301006035504031309636120697373756572"),
            ),
            (
                h("2b06010505073003"),
                h("861e687474703a2f2f6e6f6e7374616e646172642e6578616d706c652e636f6d"),
            ),
            (
                AD_OCSP_OID.to_vec(),
                h("8617687474703a2f2f6f6373702e6578616d706c652e636f6d"),
            ),
            (
                AD_CA_ISSUERS_OID.to_vec(),
                h("8621687474703a2f2f7777772e6578616d706c652e636f6d2f6973737565722e637274"),
            ),
        ];
        assert_eq!(descriptions.len(), expected.len());
        for (desc, (method, location)) in descriptions.iter().zip(&expected) {
            assert_eq!(desc.access_method_oid, method.as_slice());
            assert_eq!(desc.access_location, location.as_slice());
        }
        let (ca_issuers_uris, ocsp_uris) = parse_authority_info_access_uris(&der).unwrap();
        assert_eq!(ca_issuers_uris, ["http://www.example.com/issuer.crt"]);
        assert_eq!(ocsp_uris, ["http://ocsp.example.com"]);
    }

    #[test]
    fn parse_authority_info_access_no_ocsp_or_ca_issuers_uris() {
        let der = h("3018301606022a03a410300e310c300a06035504031303666f6f");
        let descriptions = parse_authority_info_access(&der).unwrap();
        assert_eq!(descriptions.len(), 1);
        assert_eq!(descriptions[0].access_method_oid, [0x2a, 0x03]);
        assert_eq!(
            descriptions[0].access_location,
            h("a410300e310c300a06035504031303666f6f").as_slice()
        );
        // A valid extension without the two methods still parses, to two empty lists.
        let (ca_issuers_uris, ocsp_uris) = parse_authority_info_access_uris(&der).unwrap();
        assert!(ca_issuers_uris.is_empty() && ocsp_uris.is_empty());
    }

    #[test]
    fn parse_authority_info_access_refusals() {
        for der in [
            // The second AccessDescription lacks accessLocation.
            h(concat!(
                "3031302306082b060105050730018617687474703a2f2f6f6373702e6578616d706c652e636f6d300a",
                "06082b06010505073002"
            )),
            // An AccessDescription has a third field.
            h(concat!(
                "302c302a06082b060105050730018617687474703a2f2f6f6373702e6578616d706c652e636f6d1305",
                "68656e6c6f"
            )),
            // An empty SEQUENCE.
            h("3000"),
        ] {
            assert!(parse_authority_info_access(&der).is_none());
            assert!(parse_authority_info_access_uris(&der).is_none());
        }
    }

    /// ParseCrlDistributionPointsTest::GetCrlDps: the CRL distribution points extension's value, read through
    /// ParsedCertificate.
    fn get_crl_dps(file_name: &str) -> Vec<u8> {
        let path = get_file_path(file_name);
        let blocks = read_test_data_from_pem_file(&path, &[required("CERTIFICATE")]);
        let mut errors = CertErrors::new();
        let cert = ParsedCertificate::create(
            std::sync::Arc::from(blocks["CERTIFICATE"].as_slice()),
            &ParseCertificateOptions::default(),
            &mut errors,
        )
        .expect("a ParsedCertificate");
        cert.extensions()[CRL_DISTRIBUTION_POINTS_OID]
            .value
            .to_vec()
    }

    #[test]
    fn crl_dps_one_uri_no_issuer() {
        let value = get_crl_dps("crldp_1uri_noissuer.pem");
        let dps = parse_crl_distribution_points(&value).unwrap();
        assert_eq!(dps.len(), 1);
        let fullname = dps[0].distribution_point_fullname.as_ref().unwrap();
        assert_eq!(
            fullname.present_name_types,
            GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER
        );
        assert_eq!(
            fullname.uniform_resource_identifiers,
            ["http://www.example.com/foo.crl"]
        );
        assert!(
            dps[0]
                .distribution_point_name_relative_to_crl_issuer
                .is_none()
        );
        assert!(dps[0].reasons.is_none());
        assert!(dps[0].crl_issuer.is_none());
    }

    #[test]
    fn crl_dps_three_uris_no_issuer() {
        let value = get_crl_dps("crldp_3uri_noissuer.pem");
        let dps = parse_crl_distribution_points(&value).unwrap();
        assert_eq!(dps.len(), 1);
        let fullname = dps[0].distribution_point_fullname.as_ref().unwrap();
        assert_eq!(
            fullname.present_name_types,
            GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER
        );
        assert_eq!(
            fullname.uniform_resource_identifiers,
            [
                "http://www.example.com/foo1.crl",
                "http://www.example.com/blah.crl",
                "not-even-a-url"
            ]
        );
        assert!(
            dps[0]
                .distribution_point_name_relative_to_crl_issuer
                .is_none()
        );
        assert!(dps[0].reasons.is_none());
        assert!(dps[0].crl_issuer.is_none());
    }

    #[test]
    fn crl_dps_crl_issuer_as_dirname() {
        let value = get_crl_dps("crldp_issuer_as_dirname.pem");
        let dps = parse_crl_distribution_points(&value).unwrap();
        assert_eq!(dps.len(), 1);
        let fullname = dps[0].distribution_point_fullname.as_ref().unwrap();
        assert_eq!(fullname.present_name_types, GENERAL_NAME_DIRECTORY_NAME);
        assert_eq!(
            fullname.directory_names,
            [h(concat!(
                "310b3009060355040613025553311f301d060355040a1316546573742043657274696669636174657320",
                "3230313131223020060355040b1319696e64697265637443524c204341332063524c4973737565723129",
                "302706035504031320696e6469726563742043524c20666f7220696e64697265637443524c20434133"
            ))
            .as_slice()]
        );
        assert!(
            dps[0]
                .distribution_point_name_relative_to_crl_issuer
                .is_none()
        );
        assert!(dps[0].reasons.is_none());
        assert_eq!(
            dps[0].crl_issuer.unwrap(),
            h(concat!(
                "a4543052310b3009060355040613025553311f301d060355040a13165465737420436572746966696361",
                "746573203230313131223020060355040b1319696e64697265637443524c204341332063524c49737375",
                "6572"
            ))
            .as_slice()
        );
    }

    #[test]
    fn crl_dps_fullname_as_dirname() {
        let value = get_crl_dps("crldp_full_name_as_dirname.pem");
        let dps = parse_crl_distribution_points(&value).unwrap();
        assert_eq!(dps.len(), 1);
        let fullname = dps[0].distribution_point_fullname.as_ref().unwrap();
        assert_eq!(fullname.present_name_types, GENERAL_NAME_DIRECTORY_NAME);
        assert_eq!(
            fullname.directory_names,
            [h(concat!(
                "310b3009060355040613025553311f301d060355040a1316546573742043657274696669636174657320",
                "32303131314530430603550403133c53656c662d497373756564204365727420445020666f7220426173",
                "69632053656c662d4973737565642043524c205369676e696e67204b6579204341"
            ))
            .as_slice()]
        );
        assert!(
            dps[0]
                .distribution_point_name_relative_to_crl_issuer
                .is_none()
        );
        assert!(dps[0].reasons.is_none());
        assert!(dps[0].crl_issuer.is_none());
    }

    #[test]
    fn crl_dps_relative_name_and_reasons_and_multiple_dps() {
        let der = h(concat!(
            "30373017a011a10f310d300b0603550403130443524c3181020560301ca015a013a411300f310d300b0603",
            "550403130443524c328103079f80"
        ));
        let dps = parse_crl_distribution_points(&der).unwrap();
        assert_eq!(dps.len(), 2);
        assert!(dps[0].distribution_point_fullname.is_none());
        assert_eq!(
            dps[0]
                .distribution_point_name_relative_to_crl_issuer
                .unwrap(),
            h("310d300b0603550403130443524c31").as_slice()
        );
        assert_eq!(dps[0].reasons.unwrap(), [0x05, 0x60]);
        assert!(dps[0].crl_issuer.is_none());

        let fullname = dps[1].distribution_point_fullname.as_ref().unwrap();
        assert_eq!(fullname.present_name_types, GENERAL_NAME_DIRECTORY_NAME);
        assert_eq!(
            fullname.directory_names,
            [h("310d300b0603550403130443524c32").as_slice()]
        );
        assert!(
            dps[1]
                .distribution_point_name_relative_to_crl_issuer
                .is_none()
        );
        assert_eq!(dps[1].reasons.unwrap(), [0x07, 0x9f, 0x80]);
        assert!(dps[1].crl_issuer.is_none());
    }

    #[test]
    fn crl_dps_no_distribution_point_name() {
        let der = h("301d301ba219a417301531133011060355040b130a63726c20697373756572");
        let dps = parse_crl_distribution_points(&der).unwrap();
        assert_eq!(dps.len(), 1);
        assert!(dps[0].distribution_point_fullname.is_none());
        assert!(
            dps[0]
                .distribution_point_name_relative_to_crl_issuer
                .is_none()
        );
        assert!(dps[0].reasons.is_none());
        assert_eq!(
            dps[0].crl_issuer.unwrap(),
            h("a417301531133011060355040b130a63726c20697373756572").as_slice()
        );
    }

    #[test]
    fn crl_dps_refusals() {
        // Only reasons; an empty DistributionPoint; an empty CRLDistributionPoints.
        for der in [
            &[0x30, 0x06, 0x30, 0x04, 0x81, 0x02, 0x05, 0x60][..],
            &[0x30, 0x02, 0x30, 0x00],
            &[0x30, 0x00],
        ] {
            assert!(parse_crl_distribution_points(der).is_none(), "{der:02x?}");
        }
    }

    /// ParseAuthorityKeyIdentifierTestData.
    fn aki_test_data(file_name: &str) -> Vec<u8> {
        let path =
            format!("testdata/parse_certificate_unittest/authority_key_identifier/{file_name}");
        let mut blocks =
            read_test_data_from_pem_file(&path, &[required("AUTHORITY_KEY_IDENTIFIER")]);
        blocks.remove("AUTHORITY_KEY_IDENTIFIER").expect("required")
    }

    #[test]
    fn parse_authority_key_identifier_test() {
        assert!(parse_authority_key_identifier(&[]).is_none());

        let data = aki_test_data("empty_sequence.pem");
        assert_eq!(
            parse_authority_key_identifier(&data),
            Some(ParsedAuthorityKeyIdentifier::default())
        );

        let key_id = [0xde, 0xad, 0xb0, 0x0f];
        let issuer = h("a411300f310d300b06035504030c04526f6f74");
        let serial = [0x27, 0x4f];
        let data = aki_test_data("key_identifier.pem");
        assert_eq!(
            parse_authority_key_identifier(&data)
                .unwrap()
                .key_identifier,
            Some(&key_id[..])
        );
        let data = aki_test_data("issuer_and_serial.pem");
        assert_eq!(
            parse_authority_key_identifier(&data),
            Some(ParsedAuthorityKeyIdentifier {
                key_identifier: None,
                authority_cert_issuer: Some(&issuer),
                authority_cert_serial_number: Some(&serial),
            })
        );
        let data = aki_test_data("key_identifier_and_issuer_and_serial.pem");
        assert_eq!(
            parse_authority_key_identifier(&data),
            Some(ParsedAuthorityKeyIdentifier {
                key_identifier: Some(&key_id),
                authority_cert_issuer: Some(&issuer),
                authority_cert_serial_number: Some(&serial),
            })
        );
        for file in [
            "issuer_only.pem",
            "serial_only.pem",
            "invalid_contents.pem",
            "invalid_key_identifier.pem",
            "invalid_issuer.pem",
            "invalid_serial.pem",
            "extra_contents_after_issuer_and_serial.pem",
            "extra_contents_after_extension_sequence.pem",
        ] {
            assert!(
                parse_authority_key_identifier(&aki_test_data(file)).is_none(),
                "{file}"
            );
        }
    }

    #[test]
    fn parse_subject_key_identifier_test() {
        assert!(parse_subject_key_identifier(&[]).is_none());
        assert_eq!(
            parse_subject_key_identifier(&[0x04, 0x02, 0xab, 0xcd]),
            Some(&[0xab, 0xcd][..])
        );
        assert!(parse_subject_key_identifier(&[0x04, 0x02, 0xab, 0xcd, 0x05]).is_none());
    }
}
