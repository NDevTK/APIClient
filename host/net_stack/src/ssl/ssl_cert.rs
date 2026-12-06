//! What the handshake reads from the server's leaf certificate before any verification, as BoringSSL's
//! ssl/ssl_cert.cc does: its public key, and whether its KeyUsage allows the key's use (RFC 5280 §4.1 Basic
//! Certificate Fields, §4.2.1.3 Key Usage). Only these fields are parsed; the certificate is otherwise opaque here.

use super::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_BOOLEAN, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC,
    CBS_ASN1_INTEGER, CBS_ASN1_OBJECT, CBS_ASN1_OCTETSTRING, CBS_ASN1_SEQUENCE, Cbs,
};
use super::ssl_privkey::{PeerKey, ssl_parse_peer_subject_public_key_info};

/// ssl_key_usage_t: KeyUsage bits by their RFC 5280 §4.2.1.3 position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyUsage {
    DigitalSignature = 0,
    KeyEncipherment = 2,
}

/// ssl_cert_skip_to_spki: a DER Certificate with nothing after it, and its TBSCertificate read up to the
/// subjectPublicKeyInfo (version, serialNumber, signature, issuer, validity and subject skipped).
fn ssl_cert_skip_to_spki(cert: &[u8]) -> Option<Cbs<'_>> {
    let mut buf = Cbs::new(cert);
    let mut toplevel = buf.get_asn1(CBS_ASN1_SEQUENCE)?;
    if !buf.is_empty() {
        return None;
    }
    let mut tbs_cert = toplevel.get_asn1(CBS_ASN1_SEQUENCE)?;
    tbs_cert.get_optional_asn1(CBS_ASN1_CONSTRUCTED | CBS_ASN1_CONTEXT_SPECIFIC)?;
    tbs_cert.get_asn1(CBS_ASN1_INTEGER)?;
    for _ in 0..4 {
        tbs_cert.get_asn1(CBS_ASN1_SEQUENCE)?;
    }
    Some(tbs_cert)
}

/// ssl_cert_parse_pubkey: the leaf's public key, or None (SSL_R_CANNOT_PARSE_LEAF_CERT, or a key type
/// ssl_parse_peer_subject_public_key_info does not take).
pub fn ssl_cert_parse_pubkey(cert: &[u8]) -> Option<PeerKey> {
    let mut tbs_cert = ssl_cert_skip_to_spki(cert)?;
    let spki = tbs_cert.get_asn1_element(CBS_ASN1_SEQUENCE)?;
    ssl_parse_peer_subject_public_key_info(spki.data())
}

/// Why ssl_cert_check_key_usage refused a certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyUsageError {
    /// SSL_R_CANNOT_PARSE_LEAF_CERT.
    CannotParseLeafCert,
    /// SSL_R_KEY_USAGE_BIT_INCORRECT.
    KeyUsageBitIncorrect,
}

/// The TBSCertificate's extensions field ([3] EXPLICIT), past subjectPublicKeyInfo and the optional
/// issuerUniqueID and subjectUniqueID; Some(None) when it is absent.
fn skip_to_extensions(cert: &[u8]) -> Option<Option<Cbs<'_>>> {
    let mut tbs_cert = ssl_cert_skip_to_spki(cert)?;
    tbs_cert.get_asn1(CBS_ASN1_SEQUENCE)?;
    tbs_cert.get_optional_asn1(CBS_ASN1_CONTEXT_SPECIFIC | 1)?;
    tbs_cert.get_optional_asn1(CBS_ASN1_CONTEXT_SPECIFIC | 2)?;
    tbs_cert.get_optional_asn1(CBS_ASN1_CONSTRUCTED | CBS_ASN1_CONTEXT_SPECIFIC | 3)
}

/// ssl_cert_check_key_usage: a certificate without a KeyUsage extension allows every use; one with it must set
/// `bit`. The extensions are read past issuerUniqueID and subjectUniqueID; the first KeyUsage decides.
pub fn ssl_cert_check_key_usage(cert: &[u8], bit: KeyUsage) -> Result<(), KeyUsageError> {
    use KeyUsageError::*;
    let Some(outer_extensions) = skip_to_extensions(cert) else {
        return Err(CannotParseLeafCert);
    };
    let Some(mut outer_extensions) = outer_extensions else {
        return Ok(());
    };
    let mut extensions = outer_extensions
        .get_asn1(CBS_ASN1_SEQUENCE)
        .ok_or(CannotParseLeafCert)?;
    // id-ce-keyUsage, 2.5.29.15.
    const KEY_USAGE_OID: [u8; 3] = [0x55, 0x1d, 0x0f];
    while !extensions.is_empty() {
        let mut read_extension = || -> Option<(Cbs<'_>, Cbs<'_>)> {
            let mut extension = extensions.get_asn1(CBS_ASN1_SEQUENCE)?;
            let oid = extension.get_asn1(CBS_ASN1_OBJECT)?;
            if extension.peek_asn1_tag(CBS_ASN1_BOOLEAN) {
                extension.get_asn1(CBS_ASN1_BOOLEAN)?;
            }
            let contents = extension.get_asn1(CBS_ASN1_OCTETSTRING)?;
            extension.is_empty().then_some((oid, contents))
        };
        let (oid, mut contents) = read_extension().ok_or(CannotParseLeafCert)?;
        if oid.data() != KEY_USAGE_OID {
            continue;
        }
        let bit_string = contents
            .get_asn1(CBS_ASN1_BITSTRING)
            .filter(|b| contents.is_empty() && b.is_valid_asn1_bitstring())
            .ok_or(CannotParseLeafCert)?;
        return if bit_string.asn1_bitstring_has_bit(bit as usize) {
            Ok(())
        } else {
            Err(KeyUsageBitIncorrect)
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::test_vector;

    /// A certificate whose TBSCertificate carries `extensions` (the [3] contents) after RFC 8448's leaf's fields.
    fn with_extensions(extensions: Option<&[u8]>) -> Vec<u8> {
        let certificate = test_vector(
            include_str!("testdata/rfc8448_simple_1rtt_messages.txt"),
            "certificate",
        );
        let leaf = &certificate[11..11 + 0x1b0];
        // The RFC's leaf: 30 82 01 ac, TBSCertificate 30 82 01 15 (...), then the signature fields.
        let mut c = Cbs::new(leaf);
        let mut top = c.get_asn1(CBS_ASN1_SEQUENCE).unwrap();
        let tbs_all = top.get_asn1(CBS_ASN1_SEQUENCE).unwrap();
        let rest = top.data();
        // The TBSCertificate's fields through subjectPublicKeyInfo, without the leaf's own extensions.
        let mut fields = tbs_all;
        fields
            .get_optional_asn1(CBS_ASN1_CONSTRUCTED | CBS_ASN1_CONTEXT_SPECIFIC)
            .unwrap();
        fields.get_asn1(CBS_ASN1_INTEGER).unwrap();
        for _ in 0..5 {
            fields.get_asn1(CBS_ASN1_SEQUENCE).unwrap();
        }
        let mut tbs = tbs_all.data()[..tbs_all.len() - fields.len()].to_vec();
        if let Some(e) = extensions {
            tbs.extend([0xa3, e.len() as u8]);
            tbs.extend(e);
        }
        let seq = |body: &[u8]| {
            let mut v = match body.len() {
                n @ 0..128 => vec![0x30, n as u8],
                n @ 128..256 => vec![0x30, 0x81, n as u8],
                n => vec![0x30, 0x82, (n >> 8) as u8, n as u8],
            };
            v.extend(body);
            v
        };
        seq(&[seq(&tbs), rest.to_vec()].concat())
    }

    #[test]
    fn key_usage() {
        assert_eq!(
            ssl_cert_check_key_usage(&with_extensions(None), KeyUsage::DigitalSignature),
            Ok(())
        );
        assert!(ssl_cert_parse_pubkey(&with_extensions(None)).is_some());
        // Extensions { basicConstraints (critical), keyUsage keyEncipherment }.
        let ext = |ku: &[u8]| {
            let mut e = vec![0x30, 0];
            e.extend([
                0x30, 0x0c, 0x06, 0x03, 0x55, 0x1d, 0x13, 0x01, 0x01, 0xff, 0x04, 0x02, 0x30, 0x00,
            ]);
            e.extend([
                0x30,
                7 + ku.len() as u8,
                0x06,
                0x03,
                0x55,
                0x1d,
                0x0f,
                0x04,
                ku.len() as u8,
            ]);
            e.extend(ku);
            e[1] = (e.len() - 2) as u8;
            e
        };
        let encipher_only = with_extensions(Some(&ext(&[0x03, 0x02, 0x05, 0x20])));
        assert_eq!(
            ssl_cert_check_key_usage(&encipher_only, KeyUsage::DigitalSignature),
            Err(KeyUsageError::KeyUsageBitIncorrect)
        );
        assert_eq!(
            ssl_cert_check_key_usage(&encipher_only, KeyUsage::KeyEncipherment),
            Ok(())
        );
        let bad_bits = with_extensions(Some(&ext(&[0x03, 0x02, 0x05, 0x21])));
        assert_eq!(
            ssl_cert_check_key_usage(&bad_bits, KeyUsage::KeyEncipherment),
            Err(KeyUsageError::CannotParseLeafCert)
        );
        let mut trailing = with_extensions(None);
        trailing.push(0);
        assert_eq!(
            ssl_cert_check_key_usage(&trailing, KeyUsage::DigitalSignature),
            Err(KeyUsageError::CannotParseLeafCert)
        );
        assert!(ssl_cert_parse_pubkey(&trailing).is_none());
    }
}
