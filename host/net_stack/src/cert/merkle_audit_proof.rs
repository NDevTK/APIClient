//! Chromium net/cert/merkle_audit_proof.h and .cc at 159.0.8154.112: an audit (inclusion) proof of RFC 6962
//! §2.1.1.

/// CalculateAuditPathLength: how many nodes the audit path of leaf `leaf_index` has in a tree of `tree_size`
/// leaves, which must hold it.
pub fn calculate_audit_path_length(leaf_index: u64, tree_size: u64) -> u64 {
    assert!(
        leaf_index < tree_size,
        "leaf {leaf_index} is not in a tree of {tree_size}"
    );
    let mut length = 0;
    let mut index = leaf_index;
    let mut last_node = tree_size - 1;
    while last_node != 0 {
        if !index.is_multiple_of(2) || index != last_node {
            length += 1;
        }
        index /= 2;
        last_node /= 2;
    }
    length
}

/// MerkleAuditProof: the nodes that rebuild the root of a tree of `tree_size` from the hash of leaf
/// `leaf_index`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MerkleAuditProof {
    pub leaf_index: u64,
    /// The size of the tree whose tree head the proof is checked against.
    pub tree_size: u64,
    pub nodes: Vec<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    use super::calculate_audit_path_length;

    /// MerkleAuditProofTest.CalculatesAuditPathLengthCorrectly.
    #[test]
    fn calculates_audit_path_length_correctly() {
        // Every leaf up to a tree size of 4.
        assert_eq!(calculate_audit_path_length(0, 1), 0);
        assert_eq!(calculate_audit_path_length(0, 2), 1);
        assert_eq!(calculate_audit_path_length(1, 2), 1);
        assert_eq!(calculate_audit_path_length(0, 3), 2);
        assert_eq!(calculate_audit_path_length(1, 3), 2);
        assert_eq!(calculate_audit_path_length(2, 3), 1);
        assert_eq!(calculate_audit_path_length(0, 4), 2);
        assert_eq!(calculate_audit_path_length(1, 4), 2);
        assert_eq!(calculate_audit_path_length(2, 4), 2);
        assert_eq!(calculate_audit_path_length(3, 4), 2);
        // A larger tree's boundaries.
        assert_eq!(calculate_audit_path_length(0, 257), 9);
        assert_eq!(calculate_audit_path_length(255, 257), 9);
        assert_eq!(calculate_audit_path_length(256, 257), 1);
        // The CT over DNS draft's example.
        assert_eq!(calculate_audit_path_length(123456, 999999), 20);
        // certificate-transparency's python/ct/crypto/merkle_test.py.
        assert_eq!(calculate_audit_path_length(848049, 3630887), 22);
    }

    /// MerkleAuditProofDeathTest.DiesIfLeafIndexIsGreaterThanOrEqualToTreeSize, one case each.
    #[test]
    #[should_panic(expected = "is not in a tree of")]
    fn dies_on_an_empty_tree() {
        calculate_audit_path_length(0, 0);
    }

    #[test]
    #[should_panic(expected = "is not in a tree of")]
    fn dies_on_the_size_as_index() {
        calculate_audit_path_length(10, 10);
    }

    #[test]
    #[should_panic(expected = "is not in a tree of")]
    fn dies_past_the_tree() {
        calculate_audit_path_length(11, 10);
    }
}
