//! Chromium net/cert/signed_certificate_timestamp.h and .cc at 159.0.8154.112: the SignedCertificateTimestamp of
//! RFC 6962 §3.2, the DigitallySigned it carries, and the signed entry its signature covers.

use crate::base::time::Time;

/// SignedCertificateTimestamp::V1, RFC 6962 §3.2's Version v1, the only version an SCT decodes with.
pub const SCT_VERSION_V1: u8 = 0;

/// SignedEntryData: what an SCT's signature covers besides its own fields (RFC 6962 §3.2's signed_entry). An SCT
/// from the X.509 extension covers a precertificate entry, every other SCT the certificate itself; the entry is
/// rebuilt from the certificate being verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignedEntryData {
    /// LOG_ENTRY_TYPE_X509: the certificate's DER.
    X509 { leaf_certificate: Vec<u8> },
    /// LOG_ENTRY_TYPE_PRECERT: the SHA-256 of the issuer's SubjectPublicKeyInfo and the TBSCertificate without
    /// the embedded SCT list extension.
    Precert {
        issuer_key_hash: [u8; 32],
        tbs_certificate: Vec<u8>,
    },
}

impl SignedEntryData {
    /// RFC 6962 §3.1's LogEntryType: x509_entry(0) or precert_entry(1).
    pub fn log_entry_type(&self) -> u16 {
        match self {
            SignedEntryData::X509 { .. } => 0,
            SignedEntryData::Precert { .. } => 1,
        }
    }
}

/// DigitallySigned::HashAlgorithm (RFC 5246 §7.4.1.4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgorithm {
    None = 0,
    Md5 = 1,
    Sha1 = 2,
    Sha224 = 3,
    Sha256 = 4,
    Sha384 = 5,
    Sha512 = 6,
}

impl HashAlgorithm {
    /// ConvertHashAlgorithm: a value RFC 5246 names, or None.
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0 => HashAlgorithm::None,
            1 => HashAlgorithm::Md5,
            2 => HashAlgorithm::Sha1,
            3 => HashAlgorithm::Sha224,
            4 => HashAlgorithm::Sha256,
            5 => HashAlgorithm::Sha384,
            6 => HashAlgorithm::Sha512,
            _ => return None,
        })
    }
}

/// DigitallySigned::SignatureAlgorithm (RFC 5246 §7.4.1.4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureAlgorithm {
    Anonymous = 0,
    Rsa = 1,
    Dsa = 2,
    Ecdsa = 3,
}

impl SignatureAlgorithm {
    /// ConvertSignatureAlgorithm: a value RFC 5246 names, or None.
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0 => SignatureAlgorithm::Anonymous,
            1 => SignatureAlgorithm::Rsa,
            2 => SignatureAlgorithm::Dsa,
            3 => SignatureAlgorithm::Ecdsa,
            _ => return None,
        })
    }
}

/// DigitallySigned: RFC 5246 §4.7's digitally-signed element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigitallySigned {
    pub hash_algorithm: HashAlgorithm,
    pub signature_algorithm: SignatureAlgorithm,
    pub signature_data: Vec<u8>,
}

impl DigitallySigned {
    /// SignatureParametersMatch.
    pub fn signature_parameters_match(
        &self,
        hash_algorithm: HashAlgorithm,
        signature_algorithm: SignatureAlgorithm,
    ) -> bool {
        self.hash_algorithm == hash_algorithm && self.signature_algorithm == signature_algorithm
    }
}

/// SignedCertificateTimestamp::Origin: where the SCT came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Embedded,
    FromTlsExtension,
    FromOcspResponse,
}

/// SignedCertificateTimestamp, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedCertificateTimestamp {
    /// The SHA-256 of the log's DER SubjectPublicKeyInfo.
    pub log_id: Vec<u8>,
    pub timestamp: Time,
    pub extensions: Vec<u8>,
    pub signature: DigitallySigned,
    pub origin: Origin,
    /// The log's readable name; not an SCT field.
    pub log_description: String,
}

/// SCTList.
pub type SctList = Vec<std::sync::Arc<SignedCertificateTimestamp>>;
