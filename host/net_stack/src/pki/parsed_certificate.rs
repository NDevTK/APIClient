//! ParsedCertificate (BoringSSL pki/parsed_certificate.cc): a certificate parsed once into the fields and
//! extensions verification reads. It owns its DER, as a CRYPTO_BUFFER does, and every parsed view borrows from
//! it, so a ParsedCertificate can be shared and kept across a suspended verification.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::cert_error_id::CertErrorId;
use super::cert_errors::CertErrors;
use super::certificate_policies::{
    INHIBIT_ANY_POLICY_OID, POLICY_MAPPINGS_OID, ParsedPolicyConstraints, ParsedPolicyMapping,
    parse_certificate_policies_extension_oids, parse_inhibit_any_policy, parse_policy_constraints,
    parse_policy_mappings,
};
use super::extended_key_usage::parse_eku_extension;
use super::general_names::GeneralNames;
use super::name_constraints::NameConstraints;
use super::parse_certificate::{
    AUTHORITY_INFO_ACCESS_OID, AUTHORITY_KEY_IDENTIFIER_OID, BASIC_CONSTRAINTS_OID,
    CERTIFICATE_POLICIES_OID, EXT_KEY_USAGE_OID, KEY_USAGE_OID,
    MTC_CERTIFICATION_AUTHORITY_SHA256_OID, NAME_CONSTRAINTS_OID, POLICY_CONSTRAINTS_OID,
    ParseCertificateOptions, ParsedAuthorityKeyIdentifier, ParsedBasicConstraints, ParsedExtension,
    ParsedMtcCaInfo, ParsedTbsCertificate, SUBJECT_ALT_NAME_OID, SUBJECT_KEY_IDENTIFIER_OID,
    parse_authority_info_access_uris, parse_authority_key_identifier, parse_basic_constraints,
    parse_certificate, parse_extensions, parse_key_usage, parse_mtc_ca_info,
    parse_subject_key_identifier, parse_tbs_certificate,
};
use super::parse_values::BitString;
use super::parser::Parser;
use super::signature_algorithm::{SignatureAlgorithm, parse_signature_algorithm};
use super::verify_name_match::normalize_name;
use crypto::bytestring::CBS_ASN1_SEQUENCE;

static FAILED_PARSING_CERTIFICATE: CertErrorId = CertErrorId::new("Failed parsing Certificate");
static FAILED_PARSING_TBS_CERTIFICATE: CertErrorId =
    CertErrorId::new("Failed parsing TBSCertificate");
static FAILED_READING_ISSUER_OR_SUBJECT: CertErrorId =
    CertErrorId::new("Failed reading issuer or subject");
static FAILED_NORMALIZING_SUBJECT: CertErrorId = CertErrorId::new("Failed normalizing subject");
static FAILED_NORMALIZING_ISSUER: CertErrorId = CertErrorId::new("Failed normalizing issuer");
static FAILED_PARSING_EXTENSIONS: CertErrorId = CertErrorId::new("Failed parsing extensions");
static FAILED_PARSING_BASIC_CONSTRAINTS: CertErrorId =
    CertErrorId::new("Failed parsing basic constraints");
static FAILED_PARSING_KEY_USAGE: CertErrorId = CertErrorId::new("Failed parsing key usage");
static FAILED_PARSING_EKU: CertErrorId = CertErrorId::new("Failed parsing extended key usage");
static FAILED_PARSING_SUBJECT_ALT_NAME: CertErrorId =
    CertErrorId::new("Failed parsing subjectAltName");
static SUBJECT_ALT_NAME_NOT_CRITICAL: CertErrorId =
    CertErrorId::new("Empty subject and subjectAltName is not critical");
static FAILED_PARSING_NAME_CONSTRAINTS: CertErrorId =
    CertErrorId::new("Failed parsing name constraints");
static FAILED_PARSING_AIA: CertErrorId = CertErrorId::new("Failed parsing authority info access");
static FAILED_PARSING_POLICIES: CertErrorId =
    CertErrorId::new("Failed parsing certificate policies");
static FAILED_PARSING_POLICY_CONSTRAINTS: CertErrorId =
    CertErrorId::new("Failed parsing policy constraints");
static FAILED_PARSING_POLICY_MAPPINGS: CertErrorId =
    CertErrorId::new("Failed parsing policy mappings");
static FAILED_PARSING_INHIBIT_ANY_POLICY: CertErrorId =
    CertErrorId::new("Failed parsing inhibit any policy");
static FAILED_PARSING_AUTHORITY_KEY_IDENTIFIER: CertErrorId =
    CertErrorId::new("Failed parsing authority key identifier");
static FAILED_PARSING_SUBJECT_KEY_IDENTIFIER: CertErrorId =
    CertErrorId::new("Failed parsing subject key identifier");
static FAILED_PARSING_MTC_CA_INFO: CertErrorId = CertErrorId::new("Failed parsing MTC CA info");

/// ParsedCertificateList: a chain, target first.
pub type ParsedCertificateList = Vec<Arc<ParsedCertificate>>;

/// The parsed fields, borrowing the certificate's DER. An extension's entry is present exactly when the
/// certificate carries it, and then it parsed.
struct Fields<'a> {
    cert: &'a [u8],
    tbs_certificate_tlv: &'a [u8],
    signature_algorithm_tlv: &'a [u8],
    signature_value: BitString<'a>,
    tbs: ParsedTbsCertificate<'a>,
    signature_algorithm: Option<SignatureAlgorithm>,
    normalized_subject: Vec<u8>,
    normalized_issuer: Vec<u8>,
    basic_constraints: Option<ParsedBasicConstraints>,
    key_usage: Option<BitString<'a>>,
    extended_key_usage: Option<Vec<&'a [u8]>>,
    subject_alt_names_extension: Option<ParsedExtension<'a>>,
    subject_alt_names: Option<GeneralNames<'a>>,
    name_constraints: Option<NameConstraints<'a>>,
    authority_info_access_extension: Option<ParsedExtension<'a>>,
    ca_issuers_uris: Vec<&'a str>,
    ocsp_uris: Vec<&'a str>,
    policy_oids: Option<Vec<&'a [u8]>>,
    policy_constraints: Option<ParsedPolicyConstraints>,
    policy_mappings: Option<Vec<ParsedPolicyMapping<'a>>>,
    inhibit_any_policy: Option<u8>,
    authority_key_identifier: Option<ParsedAuthorityKeyIdentifier<'a>>,
    subject_key_identifier: Option<&'a [u8]>,
    mtc_ca_info: Option<ParsedMtcCaInfo<'a>>,
    extensions: BTreeMap<&'a [u8], ParsedExtension<'a>>,
}

/// GetSequenceValue: the contents of `tlv`, which is one SEQUENCE.
fn get_sequence_value(tlv: &[u8]) -> Option<&[u8]> {
    let mut parser = Parser::new(tlv);
    let value = parser.read_tag(CBS_ASN1_SEQUENCE)?;
    (!parser.has_more()).then_some(value)
}

/// Records `id` and answers None, as each of Create's refusals does after its parser's own errors.
fn refuse<T>(errors: &mut CertErrors, id: &'static CertErrorId) -> Option<T> {
    errors.add_error(id);
    None
}

/// ParsedCertificate::Create's body over the borrowed DER.
fn parse<'a>(
    cert: &'a [u8],
    options: &ParseCertificateOptions,
    errors: &mut CertErrors,
) -> Option<Fields<'a>> {
    let Some(certificate) = parse_certificate(cert, errors) else {
        return refuse(errors, &FAILED_PARSING_CERTIFICATE);
    };
    let Some(tbs) = parse_tbs_certificate(certificate.tbs_certificate_tlv, options, errors) else {
        return refuse(errors, &FAILED_PARSING_TBS_CERTIFICATE);
    };
    let Some(subject_value) = get_sequence_value(tbs.subject_tlv) else {
        return refuse(errors, &FAILED_READING_ISSUER_OR_SUBJECT);
    };
    let Some(normalized_subject) = normalize_name(subject_value, errors) else {
        return refuse(errors, &FAILED_NORMALIZING_SUBJECT);
    };
    let Some(issuer_value) = get_sequence_value(tbs.issuer_tlv) else {
        return refuse(errors, &FAILED_READING_ISSUER_OR_SUBJECT);
    };
    let Some(normalized_issuer) = normalize_name(issuer_value, errors) else {
        return refuse(errors, &FAILED_NORMALIZING_ISSUER);
    };
    let mut fields = Fields {
        cert,
        tbs_certificate_tlv: certificate.tbs_certificate_tlv,
        signature_algorithm_tlv: certificate.signature_algorithm_tlv,
        signature_value: certificate.signature_value,
        tbs,
        signature_algorithm: parse_signature_algorithm(certificate.signature_algorithm_tlv),
        normalized_subject,
        normalized_issuer,
        basic_constraints: None,
        key_usage: None,
        extended_key_usage: None,
        subject_alt_names_extension: None,
        subject_alt_names: None,
        name_constraints: None,
        authority_info_access_extension: None,
        ca_issuers_uris: Vec::new(),
        ocsp_uris: Vec::new(),
        policy_oids: None,
        policy_constraints: None,
        policy_mappings: None,
        inhibit_any_policy: None,
        authority_key_identifier: None,
        subject_key_identifier: None,
        mtc_ca_info: None,
        extensions: BTreeMap::new(),
    };
    let Some(extensions_tlv) = tbs.extensions_tlv else {
        return Some(fields);
    };
    let Some(extensions) = parse_extensions(extensions_tlv) else {
        return refuse(errors, &FAILED_PARSING_EXTENSIONS);
    };
    fields.extensions = extensions;
    let extension = |oid: &[u8]| fields.extensions.get(oid).copied();

    if let Some(e) = extension(BASIC_CONSTRAINTS_OID) {
        let Some(v) = parse_basic_constraints(e.value) else {
            return refuse(errors, &FAILED_PARSING_BASIC_CONSTRAINTS);
        };
        fields.basic_constraints = Some(v);
    }
    if let Some(e) = extension(KEY_USAGE_OID) {
        let Some(v) = parse_key_usage(e.value) else {
            return refuse(errors, &FAILED_PARSING_KEY_USAGE);
        };
        fields.key_usage = Some(v);
    }
    if let Some(e) = extension(EXT_KEY_USAGE_OID) {
        let Some(v) = parse_eku_extension(e.value) else {
            return refuse(errors, &FAILED_PARSING_EKU);
        };
        fields.extended_key_usage = Some(v);
    }
    if let Some(e) = extension(SUBJECT_ALT_NAME_OID) {
        fields.subject_alt_names_extension = Some(e);
        let Some(v) = GeneralNames::create(e.value, errors) else {
            return refuse(errors, &FAILED_PARSING_SUBJECT_ALT_NAME);
        };
        fields.subject_alt_names = Some(v);
        // RFC 5280 §4.1.2.6 Subject: naming information only in the subjectAltName needs an empty subject
        // and a critical subjectAltName.
        if subject_value.is_empty() && !e.critical {
            return refuse(errors, &SUBJECT_ALT_NAME_NOT_CRITICAL);
        }
    }
    if let Some(e) = extension(NAME_CONSTRAINTS_OID) {
        let Some(v) = NameConstraints::create(e.value, e.critical, errors) else {
            return refuse(errors, &FAILED_PARSING_NAME_CONSTRAINTS);
        };
        fields.name_constraints = Some(v);
    }
    if let Some(e) = extension(AUTHORITY_INFO_ACCESS_OID) {
        fields.authority_info_access_extension = Some(e);
        let Some((ca_issuers_uris, ocsp_uris)) = parse_authority_info_access_uris(e.value) else {
            return refuse(errors, &FAILED_PARSING_AIA);
        };
        fields.ca_issuers_uris = ca_issuers_uris;
        fields.ocsp_uris = ocsp_uris;
    }
    if let Some(e) = extension(CERTIFICATE_POLICIES_OID) {
        let Some(v) = parse_certificate_policies_extension_oids(e.value, false, errors) else {
            return refuse(errors, &FAILED_PARSING_POLICIES);
        };
        fields.policy_oids = Some(v);
    }
    if let Some(e) = extension(POLICY_CONSTRAINTS_OID) {
        let Some(v) = parse_policy_constraints(e.value) else {
            return refuse(errors, &FAILED_PARSING_POLICY_CONSTRAINTS);
        };
        fields.policy_constraints = Some(v);
    }
    if let Some(e) = extension(POLICY_MAPPINGS_OID) {
        let Some(v) = parse_policy_mappings(e.value) else {
            return refuse(errors, &FAILED_PARSING_POLICY_MAPPINGS);
        };
        fields.policy_mappings = Some(v);
    }
    if let Some(e) = extension(INHIBIT_ANY_POLICY_OID) {
        let Some(v) = parse_inhibit_any_policy(e.value) else {
            return refuse(errors, &FAILED_PARSING_INHIBIT_ANY_POLICY);
        };
        fields.inhibit_any_policy = Some(v);
    }
    if let Some(e) = extension(SUBJECT_KEY_IDENTIFIER_OID) {
        let Some(v) = parse_subject_key_identifier(e.value) else {
            return refuse(errors, &FAILED_PARSING_SUBJECT_KEY_IDENTIFIER);
        };
        fields.subject_key_identifier = Some(v);
    }
    if let Some(e) = extension(AUTHORITY_KEY_IDENTIFIER_OID) {
        let Some(v) = parse_authority_key_identifier(e.value) else {
            return refuse(errors, &FAILED_PARSING_AUTHORITY_KEY_IDENTIFIER);
        };
        fields.authority_key_identifier = Some(v);
    }
    if let Some(e) = extension(MTC_CERTIFICATION_AUTHORITY_SHA256_OID) {
        let Some(v) = parse_mtc_ca_info(&e, tbs.subject_tlv) else {
            return refuse(errors, &FAILED_PARSING_MTC_CA_INFO);
        };
        fields.mtc_ca_info = Some(v);
    }
    Some(fields)
}

pub struct ParsedCertificate {
    /// What `get` gives, for no longer than this lives. It borrows from `cert_data`, so it comes first, to be dropped first.
    fields: Fields<'static>,
    /// The CRYPTO_BUFFER.
    cert_data: Arc<[u8]>,
}

impl ParsedCertificate {
    /// Create: parses `cert_data`, a DER Certificate, with its standard fields and the extensions verification
    /// reads. None when any of those does not parse; `errors` records why either way.
    pub fn create(
        cert_data: Arc<[u8]>,
        options: &ParseCertificateOptions,
        errors: &mut CertErrors,
    ) -> Option<Arc<Self>> {
        // SAFETY: the bytes are on the heap behind an Arc that this keeps for as long as it lives and never hands out to be changed, so they
        // neither move nor end before `fields`, whose lifetime `get` cuts down to this one's.
        let cert: &'static [u8] = unsafe { &*std::ptr::from_ref(&*cert_data) };
        Some(Arc::new(Self {
            fields: parse(cert, options, errors)?,
            cert_data,
        }))
    }

    /// CreateAndAddToVector: create, appending to `chain` on success; `chain` is unchanged otherwise.
    pub fn create_and_add_to_vector(
        cert_data: Arc<[u8]>,
        options: &ParseCertificateOptions,
        chain: &mut ParsedCertificateList,
        errors: &mut CertErrors,
    ) -> bool {
        let Some(cert) = Self::create(cert_data, options, errors) else {
            return false;
        };
        chain.push(cert);
        true
    }

    fn get(&self) -> &Fields<'_> {
        &self.fields
    }

    /// The DER-encoded certificate.
    pub fn der_cert(&self) -> &[u8] {
        self.get().cert
    }

    /// The buffer backing this certificate.
    pub fn cert_buffer(&self) -> &Arc<[u8]> {
        &self.cert_data
    }

    pub fn tbs_certificate_tlv(&self) -> &[u8] {
        self.get().tbs_certificate_tlv
    }

    pub fn signature_algorithm_tlv(&self) -> &[u8] {
        self.get().signature_algorithm_tlv
    }

    pub fn signature_value(&self) -> &BitString<'_> {
        &self.get().signature_value
    }

    pub fn tbs(&self) -> &ParsedTbsCertificate<'_> {
        &self.get().tbs
    }

    /// The Certificate's signatureAlgorithm (not the TBSCertificate's); None when unrecognised.
    pub fn signature_algorithm(&self) -> Option<SignatureAlgorithm> {
        self.get().signature_algorithm
    }

    /// The subject's whole SEQUENCE TLV.
    pub fn subject_tlv(&self) -> &[u8] {
        self.get().tbs.subject_tlv
    }

    /// The subject normalized for comparison (verify_name_match's NormalizeName), without the SEQUENCE tag.
    pub fn normalized_subject(&self) -> &[u8] {
        &self.get().normalized_subject
    }

    /// The issuer's whole SEQUENCE TLV.
    pub fn issuer_tlv(&self) -> &[u8] {
        self.get().tbs.issuer_tlv
    }

    /// The issuer normalized as normalized_subject is.
    pub fn normalized_issuer(&self) -> &[u8] {
        &self.get().normalized_issuer
    }

    pub fn basic_constraints(&self) -> Option<&ParsedBasicConstraints> {
        self.get().basic_constraints.as_ref()
    }

    pub fn key_usage(&self) -> Option<&BitString<'_>> {
        self.get().key_usage.as_ref()
    }

    /// The KeyPurposeId OIDs, in the certificate's order.
    pub fn extended_key_usage(&self) -> Option<&[&[u8]]> {
        self.get().extended_key_usage.as_deref()
    }

    pub fn subject_alt_names_extension(&self) -> Option<&ParsedExtension<'_>> {
        self.get().subject_alt_names_extension.as_ref()
    }

    pub fn subject_alt_names(&self) -> Option<&GeneralNames<'_>> {
        self.get().subject_alt_names.as_ref()
    }

    pub fn name_constraints(&self) -> Option<&NameConstraints<'_>> {
        self.get().name_constraints.as_ref()
    }

    pub fn authority_info_access_extension(&self) -> Option<&ParsedExtension<'_>> {
        self.get().authority_info_access_extension.as_ref()
    }

    /// The caIssuers URIs of the AuthorityInfoAccess extension; other access descriptions are not kept.
    pub fn ca_issuers_uris(&self) -> &[&str] {
        &self.get().ca_issuers_uris
    }

    /// The OCSP URIs of the AuthorityInfoAccess extension.
    pub fn ocsp_uris(&self) -> &[&str] {
        &self.get().ocsp_uris
    }

    /// The certificatePolicies OIDs, sorted and without duplicates.
    pub fn policy_oids(&self) -> Option<&[&[u8]]> {
        self.get().policy_oids.as_deref()
    }

    pub fn policy_constraints(&self) -> Option<&ParsedPolicyConstraints> {
        self.get().policy_constraints.as_ref()
    }

    pub fn policy_mappings(&self) -> Option<&[ParsedPolicyMapping<'_>]> {
        self.get().policy_mappings.as_deref()
    }

    pub fn inhibit_any_policy(&self) -> Option<u8> {
        self.get().inhibit_any_policy
    }

    pub fn authority_key_identifier(&self) -> Option<&ParsedAuthorityKeyIdentifier<'_>> {
        self.get().authority_key_identifier.as_ref()
    }

    pub fn subject_key_identifier(&self) -> Option<&[u8]> {
        self.get().subject_key_identifier
    }

    /// The MTC CA extension and CA ID (draft-ietf-plants-merkle-tree-certs-07 §5.5), if the certificate has the
    /// extension.
    pub fn mtc_ca_info(&self) -> Option<&ParsedMtcCaInfo<'_>> {
        self.get().mtc_ca_info.as_ref()
    }

    /// Every extension, keyed by extnID.
    pub fn extensions(&self) -> &BTreeMap<&[u8], ParsedExtension<'_>> {
        &self.get().extensions
    }

    /// GetExtension: the extension with extnID `extension_oid`.
    pub fn get_extension(&self, extension_oid: &[u8]) -> Option<ParsedExtension<'_>> {
        self.get().extensions.get(extension_oid).copied()
    }
}

impl std::fmt::Debug for ParsedCertificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParsedCertificate")
            .field("der_cert", &self.der_cert())
            .finish_non_exhaustive()
    }
}

/// pki/parsed_certificate_unittest.cc at 7968531b, case for case, reading pki/testdata/parse_certificate_unittest.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{
        optional, read_test_data_from_pem_file, required, verify_cert_errors,
    };

    /// ParseCertificateFromFile: the file's CERTIFICATE parsed, its errors compared with the ERRORS block when
    /// `options` is the default, against which the blocks are baselined. A failure records some error.
    fn parse_certificate_from_file(
        file_name: &str,
        options: ParseCertificateOptions,
    ) -> Option<Arc<ParsedCertificate>> {
        let path = format!("testdata/parse_certificate_unittest/{file_name}");
        let blocks =
            read_test_data_from_pem_file(&path, &[required("CERTIFICATE"), optional("ERRORS")]);
        let mut errors = CertErrors::new();
        let cert = ParsedCertificate::create(
            Arc::from(blocks["CERTIFICATE"].as_slice()),
            &options,
            &mut errors,
        );
        if !options.allow_invalid_serial_numbers {
            let expected = blocks.get("ERRORS").map_or(&[][..], Vec::as_slice);
            verify_cert_errors(expected, &errors, &path);
        }
        if cert.is_none() {
            assert!(!errors.to_debug_string().is_empty(), "{path}");
        }
        cert
    }

    fn parse(file_name: &str) -> Option<Arc<ParsedCertificate>> {
        parse_certificate_from_file(file_name, ParseCertificateOptions::default())
    }

    /// 1.2.840.113554.4.1.72585.0 (https://davidben.net/oid).
    const DAVID_BEN_OID: &[u8] = &[
        0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09, 0x00,
    ];

    #[test]
    fn extension_critical() {
        let cert = parse("extension_critical.pem").unwrap();
        let extension = cert.get_extension(DAVID_BEN_OID).unwrap();
        assert!(extension.critical);
        assert_eq!(extension.oid, DAVID_BEN_OID);
        assert_eq!(extension.value, [0x30, 0x00]);
    }

    #[test]
    fn extension_not_critical() {
        let cert = parse("extension_not_critical.pem").unwrap();
        let extension = cert.get_extension(DAVID_BEN_OID).unwrap();
        assert!(!extension.critical);
        assert_eq!(extension.oid, DAVID_BEN_OID);
        assert_eq!(extension.value, [0x30, 0x00]);
    }

    /// A TEST whose file is refused.
    macro_rules! refused {
        ($($name:ident: $file:literal,)*) => {$(
            #[test]
            fn $name() {
                assert!(parse($file).is_none());
            }
        )*};
    }

    refused! {
        extension_critical_0: "extension_critical_0.pem",
        extension_critical_3: "extension_critical_3.pem",
        extensions_empty_sequence: "extensions_empty_sequence.pem",
        extensions_not_sequence: "extensions_not_sequence.pem",
        extensions_data_after_sequence: "extensions_data_after_sequence.pem",
        extensions_duplicate_key_usage: "extensions_duplicate_key_usage.pem",
        bad_key_usage: "bad_key_usage.pem",
        bad_policy_qualifiers: "bad_policy_qualifiers.pem",
        bad_validity: "bad_validity.pem",
        issuer_bad_printable_string: "issuer_bad_printable_string.pem",
        name_constraints_bad_ip: "name_constraints_bad_ip.pem",
        policy_qualifiers_empty_sequence: "policy_qualifiers_empty_sequence.pem",
        subject_blank_subject_alt_name_not_critical: "subject_blank_subjectaltname_not_critical.pem",
        subject_not_ascii: "subject_not_ascii.pem",
        subject_not_printable_string: "subject_not_printable_string.pem",
        subject_alt_name_bad_ip: "subjectaltname_bad_ip.pem",
        subject_alt_name_dns_not_ascii: "subjectaltname_dns_not_ascii.pem",
        subject_alt_name_general_names_empty_sequence: "subjectaltname_general_names_empty_sequence.pem",
        subject_alt_name_trailing_data: "subjectaltname_trailing_data.pem",
        v1_explicit_version: "v1_explicit_version.pem",
        basic_constraints_pathlen_256: "basic_constraints_pathlen_256.pem",
        basic_constraints_negative_path: "basic_constraints_negative_path.pem",
        basic_constraints_path_too_large: "basic_constraints_path_too_large.pem",
        basic_constraints_unconsumed_data: "basic_constraints_unconsumed_data.pem",
        policy_constraints_empty: "policy_constraints_empty.pem",
        serial_not_number: "serial_not_number.pem",
        subject_key_identifier_not_octet_string: "subject_key_identifier_not_octet_string.pem",
        authority_key_identifier_not_sequence: "authority_key_identifier_not_sequence.pem",
    }

    /// BadSignatureAlgorithmOid: an unknown signatureAlgorithm OID still parses.
    #[test]
    fn bad_signature_algorithm_oid() {
        let cert = parse("bad_signature_algorithm_oid.pem").unwrap();
        assert!(cert.signature_algorithm().is_none());
    }

    /// FailedSignatureAlgorithm: unexpected parameters still parse.
    #[test]
    fn failed_signature_algorithm() {
        let cert = parse("failed_signature_algorithm.pem").unwrap();
        assert!(cert.signature_algorithm().is_none());
    }

    #[test]
    fn extended_key_usage() {
        let cert = parse("extended_key_usage.pem").unwrap();
        assert_eq!(cert.extensions().len(), 4);
        let extension = cert.get_extension(EXT_KEY_USAGE_OID).unwrap();
        assert!(!extension.critical);
        assert_eq!(extension.value.len(), 45);
        assert_eq!(cert.extended_key_usage().unwrap().len(), 4);
    }

    #[test]
    fn key_usage() {
        let cert = parse("key_usage.pem").unwrap();
        let key_usage = cert.key_usage().unwrap();
        assert_eq!(key_usage.unused_bits(), 5);
        assert_eq!(key_usage.bytes(), [0xA0]);
        assert!(key_usage.asserts_bit(0));
        assert!(!key_usage.asserts_bit(1));
        assert!(key_usage.asserts_bit(2));
    }

    #[test]
    fn policies() {
        let cert = parse("policies.pem").unwrap();
        assert_eq!(cert.extensions().len(), 4);
        let extension = cert.get_extension(CERTIFICATE_POLICIES_OID).unwrap();
        assert!(!extension.critical);
        assert_eq!(extension.value.len(), 95);
        assert_eq!(cert.policy_oids().unwrap().len(), 2);
    }

    #[test]
    fn subject_alt_name() {
        assert!(
            parse("subject_alt_name.pem")
                .unwrap()
                .subject_alt_names()
                .is_some()
        );
    }

    #[test]
    fn extensions_real() {
        let cert = parse("extensions_real.pem").unwrap();
        assert_eq!(cert.extensions().len(), 7);
        assert!(cert.key_usage().is_some());
        assert!(cert.basic_constraints().is_some());
        assert!(cert.authority_info_access_extension().is_some());
        assert!(cert.policy_oids().is_some());

        let aki = cert.authority_key_identifier().unwrap();
        assert_eq!(
            aki.key_identifier.unwrap(),
            [
                0xc0, 0x7a, 0x98, 0x68, 0x8d, 0x89, 0xfb, 0xab, 0x05, 0x64, 0x0c, 0x11, 0x7d, 0xaa,
                0x7d, 0x65, 0xb8, 0xca, 0xcc, 0x4e,
            ]
        );
        assert!(aki.authority_cert_issuer.is_none());
        assert!(aki.authority_cert_serial_number.is_none());
        assert_eq!(
            cert.subject_key_identifier().unwrap(),
            [
                0x4a, 0xdd, 0x06, 0x16, 0x1b, 0xbc, 0xf6, 0x68, 0xb5, 0x76, 0xf5, 0x81, 0xb6, 0xbb,
                0x62, 0x1a, 0xba, 0x5a, 0x81, 0x2f,
            ]
        );
        let extension = cert.get_extension(CERTIFICATE_POLICIES_OID).unwrap();
        assert!(!extension.critical);
        assert_eq!(extension.value.len(), 16);
    }

    /// A TEST whose file's BasicConstraints parse to (is_ca, has_path_len, path_len).
    macro_rules! basic_constraints {
        ($($name:ident: $file:literal => $is_ca:expr, $has_path_len:expr, $path_len:expr;)*) => {$(
            #[test]
            fn $name() {
                let cert = parse($file).unwrap();
                let expected = ParsedBasicConstraints {
                    is_ca: $is_ca,
                    has_path_len: $has_path_len,
                    path_len: $path_len,
                };
                assert_eq!(cert.basic_constraints(), Some(&expected));
            }
        )*};
    }

    basic_constraints! {
        basic_constraints_not_ca: "basic_constraints_not_ca.pem" => false, false, 0;
        basic_constraints_ca_no_path: "basic_constraints_ca_no_path.pem" => true, false, 0;
        basic_constraints_ca_path_9: "basic_constraints_ca_path_9.pem" => true, true, 9;
        basic_constraints_pathlen_255: "basic_constraints_pathlen_255.pem" => true, true, 255;
        basic_constraints_ca_false: "basic_constraints_ca_false.pem" => false, false, 0;
        basic_constraints_path_len_but_not_ca: "basic_constraints_pathlen_not_ca.pem" => false, true, 1;
    }

    /// A TEST whose file's PolicyConstraints parse to (requireExplicitPolicy, inhibitPolicyMapping).
    macro_rules! policy_constraints {
        ($($name:ident: $file:literal => $require:expr, $inhibit:expr;)*) => {$(
            #[test]
            fn $name() {
                let cert = parse($file).unwrap();
                let expected = ParsedPolicyConstraints {
                    require_explicit_policy: $require,
                    inhibit_policy_mapping: $inhibit,
                };
                assert_eq!(cert.policy_constraints(), Some(&expected));
            }
        )*};
    }

    policy_constraints! {
        policy_constraints_require: "policy_constraints_require.pem" => Some(3), None;
        policy_constraints_inhibit: "policy_constraints_inhibit.pem" => None, Some(1);
        policy_constraints_inhibit_require: "policy_constraints_inhibit_require.pem" => Some(5), Some(2);
    }

    /// A TEST whose file's serialNumber contents are as given.
    macro_rules! serial_number {
        ($($name:ident: $file:literal => $expected:expr;)*) => {$(
            #[test]
            fn $name() {
                let expected: Vec<u8> = $expected;
                assert_eq!(parse($file).unwrap().tbs().serial_number, expected.as_slice());
            }
        )*};
    }

    serial_number! {
        serial_number_zero_padded: "serial_zero_padded.pem" => vec![0x00, 0x80, 0x01];
        serial_number_zero_padded_21_bytes_long: "serial_zero_padded_21_bytes.pem" =>
            [0x00, 0x80].into_iter().chain(0x01..=0x13).collect();
        serial_number_negative: "serial_negative.pem" => vec![0x80, 0x01];
        serial_number_37_bytes_long: "serial_37_bytes.pem" => (0x01..=0x25).collect();
        serial_number_zero: "serial_zero.pem" => vec![0x00];
    }

    #[test]
    fn serial_not_minimal() {
        assert!(parse("serial_not_minimal.pem").is_none());
        let options = ParseCertificateOptions {
            allow_invalid_serial_numbers: true,
        };
        let cert = parse_certificate_from_file("serial_not_minimal.pem", options).unwrap();
        assert_eq!(cert.tbs().serial_number, [0x00, 0x01]);
    }

    #[test]
    fn inhibit_any_policy() {
        let cert = parse("inhibit_any_policy.pem").unwrap();
        let extension = cert.get_extension(INHIBIT_ANY_POLICY_OID).unwrap();
        assert_eq!(parse_inhibit_any_policy(extension.value), Some(3));
    }

    /// CreateAndAddToVector leaves the chain unchanged on a refusal.
    #[test]
    fn create_and_add_to_vector() {
        let read = |file: &str| {
            let path = format!("testdata/parse_certificate_unittest/{file}");
            let blocks = read_test_data_from_pem_file(&path, &[required("CERTIFICATE")]);
            Arc::<[u8]>::from(blocks["CERTIFICATE"].as_slice())
        };
        let options = ParseCertificateOptions::default();
        let mut chain = ParsedCertificateList::new();
        let mut errors = CertErrors::new();
        assert!(ParsedCertificate::create_and_add_to_vector(
            read("key_usage.pem"),
            &options,
            &mut chain,
            &mut errors
        ));
        assert!(!ParsedCertificate::create_and_add_to_vector(
            read("bad_key_usage.pem"),
            &options,
            &mut chain,
            &mut errors
        ));
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].der_cert(), &*read("key_usage.pem"));
    }

    /// ReadCryptoX509MTCTestCert: crypto/x509/test/mtc's `file_name`, parsed, or its errors.
    fn read_mtc_test_cert(file_name: &str) -> Result<Arc<ParsedCertificate>, String> {
        let blocks = read_test_data_from_pem_file(
            &format!("testdata/mtc/{file_name}"),
            &[required("CERTIFICATE")],
        );
        let mut errors = CertErrors::new();
        ParsedCertificate::create(
            Arc::from(blocks["CERTIFICATE"].as_slice()),
            &ParseCertificateOptions::default(),
            &mut errors,
        )
        .ok_or_else(|| errors.to_debug_string())
    }

    /// The AlgorithmIdentifier of id-ml-dsa-44.
    const MLDSA44_ALGORITHM_IDENTIFIER: &[u8] = &[
        0x30, 11, 0x06, 9, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11,
    ];

    /// NoMtcCaExtension and MtcCaExtension; and MtcCaExtensionLongCAId, as libpki does not bound the CA ID.
    #[test]
    fn mtc_ca_extension() {
        assert!(parse("cert_version3.pem").unwrap().mtc_ca_info().is_none());
        let cert = read_mtc_test_cert("ca_cert.pem").unwrap();
        assert_eq!(
            cert.mtc_ca_info(),
            Some(&ParsedMtcCaInfo {
                ca_id: &[0x81, 0xfd, 0x59, 0x01],
                ca_cosign_algorithm_tlv: MLDSA44_ALGORITHM_IDENTIFIER,
                min_serial: (1 << 48) + 8,
                max_serial: (1 << 48) + 4096,
            })
        );
        let cert = read_mtc_test_cert("ca_id_too_long/ca_cert.pem").unwrap();
        assert_eq!(cert.mtc_ca_info().unwrap().ca_id.len(), 36);
    }

    /// MtcCaExtensionTrailingData and MtcCaExtensionMinSerialTooLow.
    #[test]
    fn mtc_ca_extension_malformed() {
        for file in [
            "ca_ext_trailing_data/ca_cert.pem",
            "ca_min_serial_too_low/ca_cert.pem",
        ] {
            assert_eq!(
                read_mtc_test_cert(file).err().as_deref(),
                Some("ERROR: Failed parsing MTC CA info\n"),
                "{file}"
            );
        }
    }

    /// MtcCaExtensionUnrecognizedOid: a draft-05 CA, and a draft-07 one under draft-05's extension OID.
    #[test]
    fn mtc_ca_extension_unrecognized_oid() {
        for file in [
            "old_draft_version/ca_cert.pem",
            "ca_ext_oid_wrong/ca_cert.pem",
        ] {
            let cert = read_mtc_test_cert(file).unwrap();
            assert!(cert.mtc_ca_info().is_none(), "{file}");
        }
    }

    /// ParseMtcCaExtensionTest: Valid, NotCritical and BadSubject, whose subjects have an invalid RELATIVE-OID, a
    /// UTF8String (draft-05's encoding), two RDNs, and one RDN of two attributes.
    #[test]
    fn parse_mtc_ca_extension() {
        fn tlv(tag: u8, contents: &[u8]) -> Vec<u8> {
            let mut out = vec![tag, u8::try_from(contents.len()).unwrap()];
            out.extend_from_slice(contents);
            out
        }
        let attribute = |tag: u8, value: &[u8]| {
            tlv(
                0x30,
                &[
                    tlv(0x06, &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x19, 0x03]),
                    tlv(tag, value),
                ]
                .concat(),
            )
        };
        let name = |rdns: &[Vec<u8>]| tlv(0x30, &rdns.concat());
        let subject = name(&[tlv(0x31, &attribute(0x0d, &[1]))]);
        let value = tlv(
            0x30,
            &[
                MLDSA44_ALGORITHM_IDENTIFIER.to_vec(),
                tlv(0x02, &[1, 0, 0, 0, 0, 0, 0]),
                tlv(0x02, &[1, 0, 0, 0, 0, 0, 1]),
            ]
            .concat(),
        );
        let extension = |critical| ParsedExtension {
            oid: MTC_CERTIFICATION_AUTHORITY_SHA256_OID,
            value: &value,
            critical,
        };
        assert_eq!(
            parse_mtc_ca_info(&extension(true), &subject),
            Some(ParsedMtcCaInfo {
                ca_id: &[1],
                ca_cosign_algorithm_tlv: MLDSA44_ALGORITHM_IDENTIFIER,
                min_serial: 1 << 48,
                max_serial: (1 << 48) + 1,
            })
        );
        assert_eq!(parse_mtc_ca_info(&extension(false), &subject), None);
        let (one, two) = (attribute(0x0d, &[1]), attribute(0x0d, &[2]));
        for bad_subject in [
            name(&[tlv(0x31, &attribute(0x0d, &[0x80, 0x01]))]),
            name(&[tlv(0x31, &attribute(0x0c, b"1"))]),
            name(&[tlv(0x31, &one), tlv(0x31, &two)]),
            name(&[tlv(0x31, &[one.clone(), two.clone()].concat())]),
        ] {
            assert_eq!(parse_mtc_ca_info(&extension(true), &bad_subject), None);
        }
    }
}
