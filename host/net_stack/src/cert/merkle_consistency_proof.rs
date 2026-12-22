//! Chromium net/cert/merkle_consistency_proof.h and .cc at 159.0.8154.112: a consistency proof of RFC 6962
//! §2.1.2 between two sizes of one log's tree.

/// MerkleConsistencyProof.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MerkleConsistencyProof {
    /// The log the proof came from.
    pub log_id: Vec<u8>,
    pub nodes: Vec<Vec<u8>>,
    /// The older tree's size.
    pub first_tree_size: u64,
    /// The newer tree's size.
    pub second_tree_size: u64,
}
