//! Chromium net/cert/merkle_tree_leaf.h and .cc at 159.0.8154.112: RFC 6962 §3.4's MerkleTreeLeaf of a
//! certificate and one of its SCTs, and the leaf's hash.

use super::ct_objects_extractor::{get_precert_signed_entry, get_x509_signed_entry};
use super::ct_serialization::encode_tree_leaf;
use super::signed_certificate_timestamp::{Origin, SignedCertificateTimestamp, SignedEntryData};
use super::x509_certificate::X509Certificate;
use crate::base::time::Time;
use crate::crypto::fipsmodule::sha::sha256::Sha256Ctx;

/// MerkleTreeLeaf: a version 1 timestamped_entry leaf, its entry type the signed entry's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerkleTreeLeaf {
    pub signed_entry: SignedEntryData,
    /// The SCT's timestamp.
    pub timestamp: Time,
    /// The SCT's extensions.
    pub extensions: Vec<u8>,
}

/// GetMerkleTreeLeaf: the leaf `sct` stands for in its log. An embedded SCT's entry is the precertificate, which
/// needs the issuer, the first intermediate; any other SCT's is the certificate.
pub fn get_merkle_tree_leaf(
    cert: &X509Certificate,
    sct: &SignedCertificateTimestamp,
) -> Option<MerkleTreeLeaf> {
    let signed_entry = if sct.origin == Origin::Embedded {
        get_precert_signed_entry(cert.cert_buffer(), cert.intermediate_buffers().first()?)?
    } else {
        get_x509_signed_entry(cert.cert_buffer())
    };
    Some(MerkleTreeLeaf {
        signed_entry,
        timestamp: sct.timestamp,
        extensions: sct.extensions.clone(),
    })
}

/// HashMerkleTreeLeaf: SHA-256 of a zero byte then the encoded leaf (RFC 6962 §2.1); None when the leaf does not
/// encode.
pub fn hash_merkle_tree_leaf(tree_leaf: &MerkleTreeLeaf) -> Option<[u8; 32]> {
    let encoded = encode_tree_leaf(tree_leaf)?;
    let mut hasher = Sha256Ctx::sha256_init();
    hasher.sha256_update(&[0]);
    hasher.sha256_update(&encoded);
    Some(hasher.sha256_final())
}
