//! Chromium net/cert/ct_objects_extractor.cc at 159.0.8154.112: the SCT list a server delivers inside a
//! certificate (RFC 6962 §3.3's X.509v3 extension), and the log entries an SCT's signature covers (§3.2
//! signed_entry).
//!
//! Every input is server bytes, read with BoringSSL's CBS as Chrome reads them: a failure answers None.

use super::asn1_util::extract_spki_from_der_cert;
use super::signed_certificate_timestamp::SignedEntryData;
use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::ssl::bytestring::{
    Asn1Tag, CBS_ASN1_BOOLEAN, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_OBJECT,
    CBS_ASN1_OCTETSTRING, CBS_ASN1_SEQUENCE, Cbb, Cbs,
};

/// kEmbeddedSCTOid: 1.3.6.1.4.1.11129.2.4.2, the X.509v3 extension holding a SignedCertificateTimestampList.
pub const EMBEDDED_SCT_OID: &[u8] = &[0x2B, 0x06, 0x01, 0x04, 0x01, 0xD6, 0x79, 0x02, 0x04, 0x02];

/// The [n] EXPLICIT tag of a TBSCertificate's optional fields.
const fn context_constructed(n: Asn1Tag) -> Asn1Tag {
    CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | n
}

/// SkipElements: `count` elements of any tag.
fn skip_elements(cbs: &mut Cbs<'_>, count: usize) -> bool {
    (0..count).all(|_| cbs.get_any_asn1_element().is_some())
}

/// SkipOptionalElement: an element with `tag`, when the next one has it.
fn skip_optional_element(cbs: &mut Cbs<'_>, tag: Asn1Tag) -> bool {
    !cbs.peek_asn1_tag(tag) || cbs.get_asn1(tag).is_some()
}

/// SkipTBSCertificateToExtensions: `tbs_cert`, a TBSCertificate's contents, read up to its extensions
/// (RFC 5280 §4.1): the optional version, serialNumber through subjectPublicKeyInfo, and the optional unique IDs.
fn skip_tbs_certificate_to_extensions(tbs_cert: &mut Cbs<'_>) -> bool {
    skip_optional_element(tbs_cert, context_constructed(0))
        && skip_elements(tbs_cert, 6)
        && skip_optional_element(tbs_cert, CBS_ASN1_CONTEXT_SPECIFIC | 1)
        && skip_optional_element(tbs_cert, CBS_ASN1_CONTEXT_SPECIFIC | 2)
}

/// FindExtensionElement: the byte range, within `extensions` (the contents of a SEQUENCE OF Extension), of the
/// one Extension whose extnID is `oid`. None when the list is malformed, or holds it twice or not at all.
fn find_extension_element(extensions: &[u8], oid: &[u8]) -> Option<(usize, usize)> {
    let mut extensions_copy = Cbs::new(extensions);
    let mut found = None;
    while !extensions_copy.is_empty() {
        let start = extensions.len() - extensions_copy.len();
        let mut extension_element = extensions_copy.get_asn1_element(CBS_ASN1_SEQUENCE)?;
        let end = extensions.len() - extensions_copy.len();
        let mut extension = extension_element.get_asn1(CBS_ASN1_SEQUENCE)?;
        if extension.get_asn1(CBS_ASN1_OBJECT)?.data() == oid {
            if found.is_some() {
                return None;
            }
            found = Some((start, end));
        }
    }
    found
}

/// ParseSCTListFromExtensions: the encoded SCT list in the Extension `oid` of `extensions`: an OCTET STRING
/// within the extension's value, with nothing beside either.
fn parse_sct_list_from_extensions(extensions: &[u8], oid: &[u8]) -> Option<Vec<u8>> {
    let (start, end) = find_extension_element(extensions, oid)?;
    let mut extension_element = Cbs::new(&extensions[start..end]);
    let mut extension = extension_element.get_asn1(CBS_ASN1_SEQUENCE)?;
    let extension_oid = extension.get_asn1(CBS_ASN1_OBJECT)?;
    // critical, then the extnValue OCTET STRING.
    if !skip_optional_element(&mut extension, CBS_ASN1_BOOLEAN) {
        return None;
    }
    let mut value = extension.get_asn1(CBS_ASN1_OCTETSTRING)?;
    if !extension.is_empty() {
        return None;
    }
    let sct_list = value.get_asn1(CBS_ASN1_OCTETSTRING)?;
    if !value.is_empty() {
        return None;
    }
    debug_assert_eq!(
        extension_oid.data(),
        oid,
        "find_extension_element answered the extension `oid` names"
    );
    Some(sct_list.data().to_vec())
}

/// The contents of the extensions of `tbs_cert`, a TBSCertificate's contents read to them, which must be the
/// last field.
fn read_extensions<'a>(tbs_cert: &mut Cbs<'a>) -> Option<&'a [u8]> {
    let mut extensions_wrap = tbs_cert.get_asn1(context_constructed(3))?;
    let extensions = extensions_wrap.get_asn1(CBS_ASN1_SEQUENCE)?;
    (extensions_wrap.is_empty() && tbs_cert.is_empty()).then_some(extensions.data())
}

/// The contents of a DER Certificate's TBSCertificate, with nothing after the Certificate.
fn read_tbs_certificate(cert: &[u8]) -> Option<Cbs<'_>> {
    let mut cert_cbs = Cbs::new(cert);
    let mut cert_body = cert_cbs.get_asn1(CBS_ASN1_SEQUENCE)?;
    if !cert_cbs.is_empty() {
        return None;
    }
    cert_body.get_asn1(CBS_ASN1_SEQUENCE)
}

/// ExtractEmbeddedSCTList: the encoded SignedCertificateTimestampList of `cert`'s embedded SCT extension, for
/// decode_sct_list.
pub fn extract_embedded_sct_list(cert: &[u8]) -> Option<Vec<u8>> {
    let mut tbs_cert = read_tbs_certificate(cert)?;
    if !skip_tbs_certificate_to_extensions(&mut tbs_cert) {
        return None;
    }
    let extensions = read_extensions(&mut tbs_cert)?;
    parse_sct_list_from_extensions(extensions, EMBEDDED_SCT_OID)
}

/// GetPrecertSignedEntry: the precert_entry of `leaf`, which must carry the embedded SCT extension: its
/// TBSCertificate without that extension, and the SHA-256 of `issuer`'s SubjectPublicKeyInfo.
pub fn get_precert_signed_entry(leaf: &[u8], issuer: &[u8]) -> Option<SignedEntryData> {
    let tbs_cert_copy = read_tbs_certificate(leaf)?;
    let mut tbs_cert = tbs_cert_copy;
    if !skip_tbs_certificate_to_extensions(&mut tbs_cert) {
        return None;
    }
    // Everything parsed or skipped so far is copied as it is.
    let before_extensions = &tbs_cert_copy.data()[..tbs_cert_copy.len() - tbs_cert.len()];
    let extensions = read_extensions(&mut tbs_cert)?;
    let (sct_start, sct_end) = find_extension_element(extensions, EMBEDDED_SCT_OID)?;

    let mut cbb = Cbb::new();
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |new_tbs_cert| {
        new_tbs_cert.add_bytes(before_extensions);
        new_tbs_cert.add_asn1(context_constructed(3), |new_extensions_wrap| {
            new_extensions_wrap.add_asn1(CBS_ASN1_SEQUENCE, |new_extensions| {
                new_extensions.add_bytes(&extensions[..sct_start]);
                new_extensions.add_bytes(&extensions[sct_end..]);
            })
        })
    })
    .ok()?;

    let issuer_key = extract_spki_from_der_cert(issuer)?;
    Some(SignedEntryData::Precert {
        issuer_key_hash: sha256(issuer_key),
        tbs_certificate: cbb.into_bytes(),
    })
}

/// GetX509SignedEntry: the x509_entry of `leaf`, its DER as it is.
pub fn get_x509_signed_entry(leaf: &[u8]) -> SignedEntryData {
    SignedEntryData::X509 {
        leaf_certificate: leaf.to_vec(),
    }
}
