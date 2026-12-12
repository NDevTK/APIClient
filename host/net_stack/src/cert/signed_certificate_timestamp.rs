//! Chromium net/cert/signed_certificate_timestamp.h at 155.0.8059.84: the SignedCertificateTimestamp of RFC 6962
//! §3.2, as the CT verifier hands it to the verifier.

use crate::base::time::Time;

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

/// DigitallySigned::SignatureAlgorithm (RFC 5246 §7.4.1.4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureAlgorithm {
    Anonymous = 0,
    Rsa = 1,
    Dsa = 2,
    Ecdsa = 3,
}

/// DigitallySigned: RFC 5246 §4.7's digitally-signed element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigitallySigned {
    pub hash_algorithm: HashAlgorithm,
    pub signature_algorithm: SignatureAlgorithm,
    pub signature_data: Vec<u8>,
}

/// SignedCertificateTimestamp::Origin: where the SCT came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Embedded,
    FromTlsExtension,
    FromOcspResponse,
}

/// SignedCertificateTimestamp. Only version 1 exists.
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
