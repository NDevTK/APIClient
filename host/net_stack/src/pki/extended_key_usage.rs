//! Extended key usage (BoringSSL pki/extended_key_usage.cc): RFC 5280 §4.2.1.12's ExtKeyUsageSyntax and the
//! KeyPurposeId OIDs the verifier compares against. Each OID is its DER contents, without tag or length.

use super::parser::Parser;
use crate::ssl::bytestring::CBS_ASN1_OBJECT;

/// anyExtendedKeyUsage, 2.5.29.37.0.
pub const ANY_EKU: &[u8] = &[0x55, 0x1d, 0x25, 0x00];
/// id-kp-serverAuth, 1.3.6.1.5.5.7.3.1.
pub const SERVER_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];
/// id-kp-clientAuth, 1.3.6.1.5.5.7.3.2.
pub const CLIENT_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02];
/// id-kp-codeSigning, 1.3.6.1.5.5.7.3.3.
pub const CODE_SIGNING: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x03];
/// id-kp-emailProtection, 1.3.6.1.5.5.7.3.4.
pub const EMAIL_PROTECTION: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x04];
/// id-kp-timeStamping, 1.3.6.1.5.5.7.3.8.
pub const TIME_STAMPING: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x08];
/// id-kp-OCSPSigning, 1.3.6.1.5.5.7.3.9.
pub const OCSP_SIGNING: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x09];
/// id-kp-documentSigning, 1.3.6.1.5.5.7.3.36 (RFC 9336).
pub const DOCUMENT_SIGNING: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x24];
/// id-kp-rcsMlsClient, 2.23.146.2.1.3.
pub const RCS_MLS_CLIENT: &[u8] = &[0x67, 0x81, 0x12, 0x02, 0x01, 0x03];

/// ParseEKUExtension: the KeyPurposeId OIDs of an extKeyUsage extension's value, `SEQUENCE SIZE (1..MAX) OF
/// KeyPurposeId` with nothing after it, in the order and multiplicity the certificate lists them.
pub fn parse_eku_extension(extension_value: &[u8]) -> Option<Vec<&[u8]>> {
    let mut extension_parser = Parser::new(extension_value);
    let mut sequence_parser = extension_parser.read_sequence()?;
    if !sequence_parser.has_more() {
        return None;
    }
    let mut eku_oids = Vec::new();
    while sequence_parser.has_more() {
        eku_oids.push(sequence_parser.read_tag(CBS_ASN1_OBJECT)?);
    }
    if extension_parser.has_more() {
        return None;
    }
    Some(eku_oids)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ParseEKUExtension: several purposes are read.
    #[test]
    fn parse_eku_extension_reads_each_oid() {
        let raw_extension_value = [
            0x30, 0x14, 0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01, 0x06, 0x08,
            0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02,
        ];
        let ekus = parse_eku_extension(&raw_extension_value).expect("parses");
        assert_eq!(ekus.len(), 2);
        assert!(ekus.contains(&SERVER_AUTH));
        assert!(ekus.contains(&CLIENT_AUTH));
    }

    /// RepeatedOid: a purpose listed twice is not an error.
    #[test]
    fn repeated_oid() {
        let extension_bytes = [
            0x30, 0x14, 0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01, 0x06, 0x08,
            0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01,
        ];
        let ekus = parse_eku_extension(&extension_bytes).expect("parses");
        assert_eq!(ekus.len(), 2);
        for eku in ekus {
            assert_eq!(eku, SERVER_AUTH);
        }
    }

    /// ParseEKUExtensionGracefullyHandlesPrivateOids.
    #[test]
    fn parse_eku_extension_gracefully_handles_private_oids() {
        let extension_bytes = [
            0x30, 0x13, 0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01, 0x06, 0x07,
            0x2B, 0x06, 0x01, 0x04, 0x01, 0xD6, 0x79,
        ];
        let ekus = parse_eku_extension(&extension_bytes).expect("parses");
        assert_eq!(ekus.len(), 2);
        assert!(ekus.contains(&SERVER_AUTH));
        let google_oid: &[u8] = &[0x2B, 0x06, 0x01, 0x04, 0x01, 0xD6, 0x79];
        assert!(ekus.contains(&google_oid));
    }

    /// ExtraData: an element after the SEQUENCE is refused.
    #[test]
    fn extra_data() {
        let extra_data = [
            0x30, 0x14, 0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01, 0x06, 0x08,
            0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02, 0x02, 0x01, 0x01,
        ];
        assert!(parse_eku_extension(&extra_data).is_none());
    }

    /// NotAnOid: a non-OID element inside the SEQUENCE is refused.
    #[test]
    fn not_an_oid() {
        let not_an_oid = [
            0x30, 0x0d, 0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01, 0x02, 0x01,
            0x01,
        ];
        assert!(parse_eku_extension(&not_an_oid).is_none());
    }

    /// NotASequence: a bare OID is refused.
    #[test]
    fn not_a_sequence() {
        let not_a_sequence = [0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];
        assert!(parse_eku_extension(&not_a_sequence).is_none());
    }

    /// EmptySequence: SIZE (1..MAX) refuses an empty SEQUENCE.
    #[test]
    fn empty_sequence() {
        assert!(parse_eku_extension(&[0x30, 0x00]).is_none());
    }

    /// EmptyExtension.
    #[test]
    fn empty_extension() {
        assert!(parse_eku_extension(&[]).is_none());
    }
}
