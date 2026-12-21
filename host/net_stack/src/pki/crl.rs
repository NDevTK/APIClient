//! CRL parsing and checking (BoringSSL pki/crl.cc): RFC 5280 §5.1 CRL Fields, §5.2.5 Issuing Distribution
//! Point, and §6.3.3 CRL Processing for complete, direct CRLs signed by a certificate of the validated chain.
//! Delta CRLs, reason codes and indirect CRLs are not processed; a CRL that needs them answers Unknown, as
//! BoringSSL's does. Parsed views borrow from the CRL's bytes.

use std::collections::BTreeMap;

use super::cert_errors::CertErrors;
use super::general_names::GeneralNames;
use super::parse_certificate::{
    CertificateVersion, KEY_USAGE_BIT_CRL_SIGN, ParsedDistributionPoint, ParsedExtension,
    consume_extension, parse_extensions, read_utc_or_generalized_time,
};
use super::parse_values::{BitString, GeneralizedTime, parse_bool, parse_uint64};
use super::parsed_certificate::ParsedCertificateList;
use super::parser::Parser;
use super::revocation_util::check_revocation_date_valid;
use super::signature_algorithm::parse_signature_algorithm;
use super::verify_certificate_chain::VerifyCertificateChainDelegate;
use super::verify_name_match::normalize_name;
use super::verify_signed_data::verify_signed_data;
use crate::ssl::bytestring::{
    CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_GENERALIZEDTIME, CBS_ASN1_INTEGER,
    CBS_ASN1_SEQUENCE, CBS_ASN1_UTCTIME,
};

/// id-ce-issuingDistributionPoint, 2.5.29.28.
const ISSUING_DISTRIBUTION_POINT_OID: &[u8] = &[0x55, 0x1d, 0x1c];

/// CRLRevocationStatus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrlRevocationStatus {
    Good,
    Revoked,
    Unknown,
}

/// CrlVersion: a TBSCertList's version, which may only be v1 (absent) or v2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrlVersion {
    V1,
    V2,
}

/// ParsedCrlTbsCertList: a TBSCertList (§5.1). Parsing checks the version and that the times are valid DER
/// times, and nothing about their values; the other fields are unverified TLVs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedCrlTbsCertList<'a> {
    pub version: CrlVersion,
    /// signature, an AlgorithmIdentifier's TLV.
    pub signature_algorithm_tlv: &'a [u8],
    /// issuer, a Name's TLV.
    pub issuer_tlv: &'a [u8],
    pub this_update: GeneralizedTime,
    pub next_update: Option<GeneralizedTime>,
    /// revokedCertificates, the SEQUENCE OF's TLV.
    pub revoked_certificates_tlv: Option<&'a [u8]>,
    /// crlExtensions without its [0] EXPLICIT tag: the Extensions SEQUENCE's TLV. Present only in a v2 CRL.
    pub crl_extensions_tlv: Option<&'a [u8]>,
}

/// The IssuingDistributionPoint's certificate type constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainedCertsType {
    /// Neither onlyContainsUserCerts nor onlyContainsCACerts.
    AnyCerts,
    UserCerts,
    CaCerts,
}

/// NormalizeNameTLV: a Name SEQUENCE's TLV, normalized as verify_name_match compares names.
fn normalize_name_tlv(name_tlv: &[u8]) -> Option<Vec<u8>> {
    let mut parser = Parser::new(name_tlv);
    let name_rdn = parser.read_tag(CBS_ASN1_SEQUENCE)?;
    let normalized = normalize_name(name_rdn, &mut CertErrors::new())?;
    (!parser.has_more()).then_some(normalized)
}

/// ContainsExactMatchingName: whether the two lists share a name, compared byte for byte.
fn contains_exact_matching_name(a: &[&str], b: &[&str]) -> bool {
    a.iter().any(|name| b.contains(name))
}

/// ParseCrlCertificateList: `CertificateList ::= SEQUENCE { tbsCertList TBSCertList, signatureAlgorithm
/// AlgorithmIdentifier, signatureValue BIT STRING }` with nothing after it, as (tbsCertList's TLV,
/// signatureAlgorithm's TLV, signatureValue); the contents are not validated.
pub fn parse_crl_certificate_list(crl_tlv: &[u8]) -> Option<(&[u8], &[u8], BitString<'_>)> {
    let mut parser = Parser::new(crl_tlv);
    let mut certificate_list_parser = parser.read_sequence()?;
    let tbs_cert_list_tlv = certificate_list_parser.read_raw_tlv()?;
    let signature_algorithm_tlv = certificate_list_parser.read_raw_tlv()?;
    let signature_value = certificate_list_parser.read_bit_string()?;
    // CertificateList has no extension point, and the input is one CertificateList.
    if certificate_list_parser.has_more() || parser.has_more() {
        return None;
    }
    Some((tbs_cert_list_tlv, signature_algorithm_tlv, signature_value))
}

/// ParseCrlTbsCertList: `TBSCertList ::= SEQUENCE { version Version OPTIONAL, signature AlgorithmIdentifier,
/// issuer Name, thisUpdate Time, nextUpdate Time OPTIONAL, revokedCertificates SEQUENCE OF ... OPTIONAL,
/// crlExtensions [0] EXPLICIT Extensions OPTIONAL }`. A present version must be v2, as must the version of a
/// CRL with extensions.
pub fn parse_crl_tbs_cert_list(tbs_tlv: &[u8]) -> Option<ParsedCrlTbsCertList<'_>> {
    let mut parser = Parser::new(tbs_tlv);
    let mut tbs_parser = parser.read_sequence()?;
    let version = match tbs_parser.read_optional_tag(CBS_ASN1_INTEGER)? {
        Some(version_der) => {
            if parse_uint64(version_der)? != 1 {
                return None;
            }
            CrlVersion::V2
        }
        // §5.1.2.1 calls the field optional for v1 without saying an absent one means v1.
        None => CrlVersion::V1,
    };
    let signature_algorithm_tlv = tbs_parser.read_raw_tlv()?;
    let issuer_tlv = tbs_parser.read_raw_tlv()?;
    let this_update = read_utc_or_generalized_time(&mut tbs_parser)?;
    let next_update = match tbs_parser.peek_tag_and_value() {
        Some((CBS_ASN1_UTCTIME | CBS_ASN1_GENERALIZEDTIME, _)) => {
            Some(read_utc_or_generalized_time(&mut tbs_parser)?)
        }
        _ => None,
    };
    let revoked_certificates_tlv = match tbs_parser.peek_tag_and_value() {
        Some((CBS_ASN1_SEQUENCE, _)) => Some(tbs_parser.read_raw_tlv()?),
        _ => None,
    };
    let crl_extensions_tlv =
        tbs_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?;
    if crl_extensions_tlv.is_some() && version != CrlVersion::V2 {
        return None;
    }
    // Nothing may follow the fields, and the input is one TBSCertList.
    if tbs_parser.has_more() || parser.has_more() {
        return None;
    }
    Some(ParsedCrlTbsCertList {
        version,
        signature_algorithm_tlv,
        issuer_tlv,
        this_update,
        next_update,
        revoked_certificates_tlv,
        crl_extensions_tlv,
    })
}

/// A `[n] BOOLEAN DEFAULT FALSE` of the IssuingDistributionPoint: whether it is present, and an error when it
/// does not parse or is an explicit FALSE, which DER omits.
fn read_true_flag(parser: &mut Parser<'_>, tag_number: u32) -> Result<bool, ()> {
    match parser
        .read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | tag_number)
        .ok_or(())?
    {
        Some(value) => match parse_bool(value) {
            Some(true) => Ok(true),
            _ => Err(()),
        },
        None => Ok(false),
    }
}

/// ParseIssuingDistributionPoint: an issuingDistributionPoint extension's value (§5.2.5), as the
/// distributionPoint's fullName, if present, and the certificate type constraint. A nameRelativeToCRLIssuer,
/// onlySomeReasons, indirectCRL or onlyContainsAttributeCerts is refused, as is an empty SEQUENCE and both
/// type flags at once.
pub fn parse_issuing_distribution_point(
    extension_value: &[u8],
) -> Option<(Option<GeneralNames<'_>>, ContainedCertsType)> {
    let mut idp_extension_value_parser = Parser::new(extension_value);
    let mut idp_parser = idp_extension_value_parser.read_sequence()?;
    // §5.2.5: a conforming CRL issuer never encodes the extension as an empty sequence.
    if !idp_parser.has_more() {
        return None;
    }
    let mut distribution_point_names = None;
    if let Some(distribution_point) =
        idp_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)?
    {
        // DistributionPointName ::= CHOICE { fullName [0] GeneralNames, nameRelativeToCRLIssuer [1] ... }, of
        // which only fullName is supported.
        let mut dp_name_parser = Parser::new(distribution_point);
        let der_full_name = dp_name_parser
            .read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)??;
        distribution_point_names = Some(GeneralNames::create_from_value(
            der_full_name,
            &mut CertErrors::new(),
        )?);
        // A CHOICE is one value.
        if dp_name_parser.has_more() {
            return None;
        }
    }
    let mut only_contains_cert_type = ContainedCertsType::AnyCerts;
    if read_true_flag(&mut idp_parser, 1).ok()? {
        only_contains_cert_type = ContainedCertsType::UserCerts;
    }
    if read_true_flag(&mut idp_parser, 2).ok()? {
        // §5.2.5: at most one of the three only-contains flags is TRUE.
        if only_contains_cert_type != ContainedCertsType::AnyCerts {
            return None;
        }
        only_contains_cert_type = ContainedCertsType::CaCerts;
    }
    // onlySomeReasons [3], indirectCRL [4] and onlyContainsAttributeCerts [5] are not supported.
    if idp_parser.has_more() {
        return None;
    }
    Some((distribution_point_names, only_contains_cert_type))
}

/// GetCRLStatusForCert: whether `cert_serial`, a serial number's INTEGER contents, is on the revoked list.
/// An absent list is Good (§5.1.2.6: an empty one is absent); an empty, malformed or trailing list, an entry
/// extension in a v1 CRL, or a critical entry extension anywhere (§5.3) is Unknown.
pub fn get_crl_status_for_cert(
    cert_serial: &[u8],
    crl_version: CrlVersion,
    revoked_certificates_tlv: Option<&[u8]>,
) -> CrlRevocationStatus {
    let Some(revoked_certificates_tlv) = revoked_certificates_tlv else {
        return CrlRevocationStatus::Good;
    };
    let mut parser = Parser::new(revoked_certificates_tlv);
    let Some(mut revoked_certificates_parser) = parser.read_sequence() else {
        return CrlRevocationStatus::Unknown;
    };
    if !revoked_certificates_parser.has_more() || parser.has_more() {
        return CrlRevocationStatus::Unknown;
    }
    let mut found_matching_serial = false;
    while revoked_certificates_parser.has_more() {
        let Some(mut crl_entry_parser) = revoked_certificates_parser.read_sequence() else {
            return CrlRevocationStatus::Unknown;
        };
        // userCertificate's INTEGER is not checked to be a valid INTEGER, as a certificate's serial number
        // is not, so that such a serial number can be listed.
        let Some(revoked_cert_serial_number) = crl_entry_parser.read_tag(CBS_ASN1_INTEGER) else {
            return CrlRevocationStatus::Unknown;
        };
        if read_utc_or_generalized_time(&mut crl_entry_parser).is_none() {
            return CrlRevocationStatus::Unknown;
        }
        if crl_entry_parser.has_more() {
            // crlEntryExtensions: only in a v2 CRL.
            if crl_version != CrlVersion::V2 {
                return CrlRevocationStatus::Unknown;
            }
            let Some(extensions) = crl_entry_parser.read_raw_tlv().and_then(parse_extensions)
            else {
                return CrlRevocationStatus::Unknown;
            };
            // §5.3: a CRL with a critical entry extension the application cannot process is not used for
            // any certificate.
            if extensions.values().any(|ext| ext.critical) {
                return CrlRevocationStatus::Unknown;
            }
        }
        if crl_entry_parser.has_more() {
            return CrlRevocationStatus::Unknown;
        }
        // A match is not returned yet: a later entry's critical extension still makes the CRL unusable.
        if revoked_cert_serial_number == cert_serial {
            found_matching_serial = true;
        }
    }
    if found_matching_serial {
        CrlRevocationStatus::Revoked
    } else {
        CrlRevocationStatus::Good
    }
}

/// The issuingDistributionPoint checks of §6.3.3 (b)(2) for the target `target_index` of `valid_chain`, from
/// the CRL's extensions; false when the CRL does not cover the certificate or holds an unhandled critical
/// extension.
fn check_crl_extensions<'a>(
    mut extensions: BTreeMap<&'a [u8], ParsedExtension<'a>>,
    valid_chain: &ParsedCertificateList,
    target_index: usize,
    cert_dp: &ParsedDistributionPoint<'_>,
) -> bool {
    let target_cert = &valid_chain[target_index];
    if let Some(idp_extension) = consume_extension(ISSUING_DISTRIBUTION_POINT_OID, &mut extensions)
    {
        let Some((distribution_point_names, only_contains_cert_type)) =
            parse_issuing_distribution_point(idp_extension.value)
        else {
            return false;
        };
        // (b)(2)(i): the IDP's and the DP's names share one; §5.2.5 requires the identical encoding. Only
        // URIs are compared. Without a DP name the IDP would be matched against the DP's cRLIssuer, which
        // an indirect CRL needs, and indirectCRL was refused in parsing.
        if let Some(distribution_point_names) = distribution_point_names
            && !cert_dp
                .distribution_point_fullname
                .as_ref()
                .is_some_and(|fullname| {
                    contains_exact_matching_name(
                        &fullname.uniform_resource_identifiers,
                        &distribution_point_names.uniform_resource_identifiers,
                    )
                })
        {
            return false;
        }
        let is_ca = target_cert
            .basic_constraints()
            .is_some_and(|basic_constraints| basic_constraints.is_ca);
        match only_contains_cert_type {
            // (b)(2)(ii), and §5.2.5's exclusion of v1 and v2 certificates from such a CRL's scope.
            ContainedCertsType::UserCerts => {
                if is_ca
                    || matches!(
                        target_cert.tbs().version,
                        CertificateVersion::V1 | CertificateVersion::V2
                    )
                {
                    return false;
                }
            }
            // (b)(2)(iii); basicConstraints implies a v3 certificate.
            ContainedCertsType::CaCerts => {
                if !is_ca {
                    return false;
                }
            }
            // (b)(2)(iv): onlyContainsAttributeCerts was refused in parsing.
            ContainedCertsType::AnyCerts => {}
        }
    }
    !extensions.values().any(|ext| ext.critical)
}

/// CheckCRL: the revocation status of `valid_chain[target_cert_index]`, a certificate that passed path
/// validation, from the DER CRL `raw_crl` for its distribution point `cert_dp` (one the caller synthesizes as
/// §6.3.3 says when the CRL came from elsewhere), at `verify_time_epoch_seconds`, refusing a CRL whose
/// thisUpdate is more than `max_age_seconds` old or whose signature algorithm `delegate` does not accept. Good or Revoked only when the CRL is valid, covers the
/// certificate and is signed by a later certificate of the chain whose name is its issuer's.
pub fn check_crl(
    raw_crl: &[u8],
    valid_chain: &ParsedCertificateList,
    target_cert_index: usize,
    cert_dp: &ParsedDistributionPoint<'_>,
    verify_time_epoch_seconds: i64,
    max_age_seconds: Option<i64>,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> CrlRevocationStatus {
    assert!(
        target_cert_index < valid_chain.len(),
        "target_cert_index {target_cert_index} indexes the {}-certificate chain",
        valid_chain.len()
    );
    // A distribution point for a subset of reasons is skipped: §6.3.3 needs a CRL covering all of them.
    // Indirect CRLs (cRLIssuer) are not supported.
    if cert_dp.reasons.is_some() || cert_dp.crl_issuer.is_some() {
        return CrlRevocationStatus::Unknown;
    }
    let target_cert = &valid_chain[target_cert_index];

    // (a): the caller supplies a current complete CRL; this checks only its dates, not a delta CRL.
    let Some((tbs_cert_list_tlv, signature_algorithm_tlv, signature_value)) =
        parse_crl_certificate_list(raw_crl)
    else {
        return CrlRevocationStatus::Unknown;
    };
    let Some(tbs_cert_list) = parse_crl_tbs_cert_list(tbs_cert_list_tlv) else {
        return CrlRevocationStatus::Unknown;
    };
    // §5.1.1.2: signatureAlgorithm is the tbsCertList's signature field's algorithm.
    let Some(signature_algorithm) = parse_signature_algorithm(signature_algorithm_tlv) else {
        return CrlRevocationStatus::Unknown;
    };
    if !delegate.is_signature_algorithm_acceptable(signature_algorithm, &mut CertErrors::new())
        || parse_signature_algorithm(tbs_cert_list.signature_algorithm_tlv)
            != Some(signature_algorithm)
    {
        return CrlRevocationStatus::Unknown;
    }
    // (a)(1)'s dates, without fetching a newer CRL.
    if !check_revocation_date_valid(
        &tbs_cert_list.this_update,
        tbs_cert_list.next_update.as_ref(),
        verify_time_epoch_seconds,
        max_age_seconds,
    ) {
        return CrlRevocationStatus::Unknown;
    }

    // (b)(1): the CRL's issuer is the certificate's. The names are compared normalized although §4.2.1.13,
    // §5.2.5 and §5.3.3 require identical encodings elsewhere, since (b)(1) says only "matches" and NIST PKITS
    // needs normalization.
    let Some(normalized_crl_issuer) = normalize_name_tlv(tbs_cert_list.issuer_tlv) else {
        return CrlRevocationStatus::Unknown;
    };
    if normalized_crl_issuer != target_cert.normalized_issuer() {
        return CrlRevocationStatus::Unknown;
    }
    if let Some(crl_extensions_tlv) = tbs_cert_list.crl_extensions_tlv {
        let Some(extensions) = parse_extensions(crl_extensions_tlv) else {
            return CrlRevocationStatus::Unknown;
        };
        if !check_crl_extensions(extensions, valid_chain, target_cert_index, cert_dp) {
            return CrlRevocationStatus::Unknown;
        }
    }

    // (f) and (g): a direct CRL, signed by a certificate of the validated chain above the target, which
    // therefore chains to the same anchor. Starting above the target keeps a self-issued certificate from
    // covering itself, as BoringSSL does.
    for issuer_cert in &valid_chain[target_cert_index + 1..] {
        if normalized_crl_issuer != issuer_cert.normalized_subject() {
            continue;
        }
        // (f): a keyUsage, if present, asserts cRLSign.
        if issuer_cert
            .key_usage()
            .is_some_and(|key_usage| !key_usage.asserts_bit(KEY_USAGE_BIT_CRL_SIGN))
        {
            continue;
        }
        if !verify_signed_data(
            signature_algorithm,
            tbs_cert_list_tlv,
            &signature_value,
            issuer_cert.tbs().spki_tlv,
            delegate.get_verify_cache(),
        ) {
            continue;
        }
        // (j): the CRL is valid and covers the target; look for its serial number.
        return get_crl_status_for_cert(
            target_cert.tbs().serial_number,
            tbs_cert_list.version,
            tbs_cert_list.revoked_certificates_tlv,
        );
    }
    // No certificate of the chain issued and signed the CRL.
    CrlRevocationStatus::Unknown
}
