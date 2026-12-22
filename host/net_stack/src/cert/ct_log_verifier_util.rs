//! Chromium net/cert/ct_log_verifier_util.cc at 159.0.8154.112: the Merkle tree's interior hash.

use crate::crypto::fipsmodule::sha::sha256::Sha256Ctx;

/// HashNodes: SHA-256 of 0x01, `lh` and `rh` (RFC 6962 §2.1's MTH of two subtrees).
pub fn hash_nodes(lh: &[u8], rh: &[u8]) -> Vec<u8> {
    let mut hash = Sha256Ctx::sha256_init();
    hash.sha256_update(&[0x01]);
    hash.sha256_update(lh);
    hash.sha256_update(rh);
    hash.sha256_final().to_vec()
}
