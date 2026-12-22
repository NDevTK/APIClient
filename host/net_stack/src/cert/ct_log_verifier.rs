//! Chromium net/cert/ct_log_verifier.cc at 159.0.8154.112: one Certificate Transparency log's checks of what it
//! signed (RFC 6962 §3.2 SCTs, §3.5 tree heads) and of its Merkle proofs (§2.1.1 audit, §2.1.2 consistency).
//!
//! Named residual. Not covered: a P-224 log key, which BoringSSL's EVP_parse_public_key reads and the stack's
//! key parser refuses (ssl_privkey.rs). Next diff: P-224 in that parser, with the certificate verifier's own
//! P-224 gap. Absence shows as a log list naming a P-224 key whose log Chrome knows and this verifier skips.

use std::sync::Arc;

use super::ct_log_verifier_util::hash_nodes;
use super::ct_serialization::{
    encode_signed_entry, encode_tree_head_signature, encode_v1_sct_signed_data,
};
use super::merkle_audit_proof::MerkleAuditProof;
use super::merkle_consistency_proof::MerkleConsistencyProof;
use super::signed_certificate_timestamp::{
    DigitallySigned, HashAlgorithm, SignatureAlgorithm, SignedCertificateTimestamp, SignedEntryData,
};
use super::signed_tree_head::SignedTreeHead;
use crate::crypto::fipsmodule::digest::EvpMd;
use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::ssl::ssl_privkey::{PeerKey, evp_digest_verify, ssl_parse_peer_subject_public_key_info};

/// kSHA256EmptyStringHash.
const SHA256_EMPTY_STRING_HASH: [u8; 32] = [
    0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9, 0x24,
    0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52, 0xb8, 0x55,
];

/// CTLogVerifier: a log's key, the ID RFC 6962 §3.2 derives from it, and its description.
#[derive(Debug)]
pub struct CtLogVerifier {
    key_id: Vec<u8>,
    description: String,
    /// Always SHA-256: a log signs RSASSA-PKCS1-v1_5 or ECDSA over it, and nothing else.
    hash_algorithm: HashAlgorithm,
    signature_algorithm: SignatureAlgorithm,
    public_key: PeerKey,
}

impl CtLogVerifier {
    /// Create (and Init): a verifier for the log whose DER SubjectPublicKeyInfo is `public_key`, with nothing
    /// after it. None for a key that is not RSA of at least 2048 bits or EC.
    pub fn create(public_key: &[u8], description: String) -> Option<Arc<CtLogVerifier>> {
        let key = ssl_parse_peer_subject_public_key_info(public_key).ok()?;
        let signature_algorithm = match &key {
            PeerKey::Rsa(rsa) => {
                // EVP_PKEY_size is the modulus in bytes; 256 is a 2048-bit key.
                if rsa.size() < 256 {
                    return None;
                }
                SignatureAlgorithm::Rsa
            }
            PeerKey::EcP256(..) | PeerKey::EcP384(..) | PeerKey::EcP521(..) => {
                SignatureAlgorithm::Ecdsa
            }
            PeerKey::Ed25519(_)
            | PeerKey::MlDsa44(_)
            | PeerKey::MlDsa65(_)
            | PeerKey::MlDsa87(_) => {
                return None;
            }
        };
        Some(Arc::new(CtLogVerifier {
            key_id: sha256(public_key).to_vec(),
            description,
            hash_algorithm: HashAlgorithm::Sha256,
            signature_algorithm,
            public_key: key,
        }))
    }

    /// key_id: the SHA-256 of the log's SubjectPublicKeyInfo.
    pub fn key_id(&self) -> &[u8] {
        &self.key_id
    }

    /// description: the log's readable name.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Verify: whether `sct` is this log's, with its signature parameters, over `entry`.
    pub fn verify(&self, entry: &SignedEntryData, sct: &SignedCertificateTimestamp) -> bool {
        sct.log_id == self.key_id
            && self.signature_parameters_match(&sct.signature)
            && encode_signed_entry(entry)
                .and_then(|serialized_log_entry| {
                    encode_v1_sct_signed_data(sct.timestamp, &serialized_log_entry, &sct.extensions)
                })
                .is_some_and(|serialized_data| {
                    self.verify_signature(&serialized_data, &sct.signature.signature_data)
                })
    }

    /// VerifySignedTreeHead: whether `signed_tree_head` is this log's signed tree head, and an empty tree's
    /// root hash is the SHA-256 of the empty string.
    pub fn verify_signed_tree_head(&self, signed_tree_head: &SignedTreeHead) -> bool {
        if !self.signature_parameters_match(&signed_tree_head.signature)
            || !self.verify_signature(
                &encode_tree_head_signature(signed_tree_head),
                &signed_tree_head.signature.signature_data,
            )
        {
            return false;
        }
        signed_tree_head.tree_size != 0
            || signed_tree_head.sha256_root_hash == SHA256_EMPTY_STRING_HASH
    }

    /// SignatureParametersMatch: `signature` names this log's algorithms.
    fn signature_parameters_match(&self, signature: &DigitallySigned) -> bool {
        signature.signature_parameters_match(self.hash_algorithm, self.signature_algorithm)
    }

    /// VerifyConsistencyProof: whether `proof`, from this log, shows the tree with root `old_tree_hash` is a
    /// prefix of the one with root `new_tree_hash`, by RFC 6962-bis-12 §9.4.2's algorithm.
    pub fn verify_consistency_proof(
        &self,
        proof: &MerkleConsistencyProof,
        old_tree_hash: &[u8],
        new_tree_hash: &[u8],
    ) -> bool {
        if self.key_id != proof.log_id || proof.first_tree_size > proof.second_tree_size {
            return false;
        }
        // Trees of one size have no proof nodes, and the same root.
        if proof.first_tree_size == proof.second_tree_size {
            return proof.nodes.is_empty() && old_tree_hash == new_tree_hash;
        }
        // From an empty tree, the only proof is the empty one.
        if proof.first_tree_size == 0 {
            return proof.nodes.is_empty();
        }
        debug_assert!(
            0 < proof.first_tree_size && proof.first_tree_size < proof.second_tree_size,
            "the cases above left first {} below second {}",
            proof.first_tree_size,
            proof.second_tree_size
        );

        // 1. If "first" is an exact power of 2, "first_hash" is the first node.
        let mut iter = proof.nodes.iter();
        let first_proof_node: &[u8] = if proof.first_tree_size.is_power_of_two() {
            old_tree_hash
        } else {
            match iter.next() {
                Some(node) => node,
                None => return false,
            }
        };
        // 2. "fn" is "first - 1" and "sn" is "second - 1".
        let mut fn_ = proof.first_tree_size - 1;
        let mut sn = proof.second_tree_size - 1;
        // 3. While LSB(fn) is set, shift both right.
        while fn_ & 1 != 0 {
            fn_ >>= 1;
            sn >>= 1;
        }
        // 4. "fr" and "sr" start as the first node.
        let mut fr = first_proof_node.to_vec();
        let mut sr = first_proof_node.to_vec();
        // 5. Each later node "c":
        for c in iter {
            if sn == 0 {
                return false;
            }
            if fn_ & 1 != 0 || fn_ == sn {
                // fr = HASH(0x01 || c || fr), sr = HASH(0x01 || c || sr); then, unless LSB(fn) is set,
                // shift both right until it is or fn is 0.
                fr = hash_nodes(c, &fr);
                sr = hash_nodes(c, &sr);
                while fn_ & 1 == 0 && fn_ != 0 {
                    fn_ >>= 1;
                    sn >>= 1;
                }
            } else {
                // sr = HASH(0x01 || sr || c).
                sr = hash_nodes(&sr, c);
            }
            fn_ >>= 1;
            sn >>= 1;
        }
        // 6. fr is the first root, sr the second, and sn is 0.
        fr == old_tree_hash && sr == new_tree_hash && sn == 0
    }

    /// VerifyAuditProof: whether `proof` shows the leaf hashing to `leaf_hash` is in the tree with root
    /// `root_hash`, by RFC 6962-bis-19 §10.4.1's algorithm.
    pub fn verify_audit_proof(
        &self,
        proof: &MerkleAuditProof,
        root_hash: &[u8],
        leaf_hash: &[u8],
    ) -> bool {
        // 1. The leaf must be in the tree.
        if proof.leaf_index >= proof.tree_size {
            return false;
        }
        // 2. "fn" is "leaf_index" and "sn" is "tree_size - 1"; 3. "r" is the leaf's hash.
        let mut fn_ = proof.leaf_index;
        let mut sn = proof.tree_size - 1;
        let mut r = leaf_hash.to_vec();
        // 4. Each node "p":
        for p in &proof.nodes {
            if sn == 0 {
                return false;
            }
            if fn_ & 1 != 0 || fn_ == sn {
                // r = HASH(0x01 || p || r); then, unless LSB(fn) is set, shift both right until it is or fn is 0.
                r = hash_nodes(p, &r);
                while fn_ & 1 == 0 && fn_ != 0 {
                    fn_ >>= 1;
                    sn >>= 1;
                }
            } else {
                // r = HASH(0x01 || r || p).
                r = hash_nodes(&r, p);
            }
            fn_ >>= 1;
            sn >>= 1;
        }
        // 5. sn is 0 and r is the root.
        sn == 0 && r == root_hash
    }

    /// VerifySignature: `signature`, without DigitallySigned's encoding, over `data_to_sign` with this log's
    /// key and SHA-256 (EVP_DigestVerify).
    fn verify_signature(&self, data_to_sign: &[u8], signature: &[u8]) -> bool {
        debug_assert_eq!(
            self.hash_algorithm,
            HashAlgorithm::Sha256,
            "create admits SHA-256 logs only"
        );
        evp_digest_verify(
            &self.public_key,
            Some(EvpMd::Sha256),
            false,
            signature,
            data_to_sign,
        )
    }
}
