//! Merkle Tree Certificates' subtrees and proofs (BoringSSL pki/merkle_tree.cc), after
//! draft-ietf-plants-merkle-tree-certs-07 §4 Subtrees. A proof is a concatenation of SHA-256 node hashes, as a
//! certificate carries it; a node is HASH(0x01 || left || right) and a leaf HASH(0x00 || entry) (RFC 9162 §2.1.1).

use crate::crypto::fipsmodule::sha::sha256::Sha256Ctx;
use crate::crypto::mem::crypto_memcmp;

pub const SHA256_DIGEST_LENGTH: usize = 32;

/// TreeHash: one node's SHA-256.
pub type TreeHash = [u8; SHA256_DIGEST_LENGTH];

/// The half-open interval [start, end) of tree indexes (§4.1 Definition of a Subtree). start == end is the empty
/// subtree. Ordered by start, then end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Subtree {
    pub start: u64,
    pub end: u64,
}

impl Subtree {
    pub const fn size(&self) -> u64 {
        self.end - self.start
    }

    /// A k such that [start, k) and [k, end) are valid and share no interior node; neither is empty unless this
    /// subtree has fewer than 2 elements, when k is end.
    pub const fn split(&self) -> u64 {
        let n = self.size();
        if n < 2 {
            return self.end;
        }
        self.start + pow2_smaller(n)
    }

    /// This subtree itself when it has fewer than 2 elements.
    pub const fn left(&self) -> Subtree {
        Subtree {
            start: self.start,
            end: self.split(),
        }
    }

    /// The (invalid) empty subtree at end when this one has fewer than 2 elements.
    pub const fn right(&self) -> Subtree {
        Subtree {
            start: self.split(),
            end: self.end,
        }
    }

    /// §4.1: start <= end, and no ragged left edge: the size is at most the largest power of 2 dividing start.
    pub const fn is_valid(&self) -> bool {
        if self.start > self.end {
            return false;
        }
        let n = self.size();
        let k = self.start & self.start.wrapping_neg();
        self.start == 0 || n <= k
    }

    pub const fn contains(&self, index: u64) -> bool {
        self.start <= index && index < self.end
    }

    pub const fn contains_subtree(&self, subtree: &Subtree) -> bool {
        self.start <= subtree.start && subtree.end <= self.end
    }
}

/// Pow2Smaller: the largest power of 2 strictly smaller than n, which is bit_floor(n - 1).
const fn pow2_smaller(n: u64) -> u64 {
    debug_assert!(
        n >= 2,
        "Subtree::split asks for the power of 2 below a size of at least 2"
    );
    1 << (u64::BITS - 1 - (n - 1).leading_zeros())
}

/// MerkleTree::kEmptySubtreeHash: SHA-256 of the empty string, the hash of every empty subtree.
pub const EMPTY_SUBTREE_HASH: TreeHash = [
    0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9, 0x24,
    0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52, 0xb8, 0x55,
];

/// HashNode: HASH(0x01 || left || right).
pub fn hash_node(left: &TreeHash, right: &TreeHash) -> TreeHash {
    let mut ctx = Sha256Ctx::sha256_init();
    ctx.sha256_update(&[0x01]);
    ctx.sha256_update(left);
    ctx.sha256_update(right);
    ctx.sha256_final()
}

/// HashLeaf: HASH(0x00 || entry).
pub fn hash_leaf(entry: &[u8]) -> TreeHash {
    let mut ctx = Sha256Ctx::sha256_init();
    ctx.sha256_update(&[0x00]);
    ctx.sha256_update(entry);
    ctx.sha256_final()
}

/// NextProofHash: removes the first hash from `proof`, or None when fewer than one hash's bytes are left.
fn next_proof_hash<'a>(proof: &mut &'a [u8]) -> Option<&'a TreeHash> {
    let (first, rest) = proof.split_first_chunk::<SHA256_DIGEST_LENGTH>()?;
    *proof = rest;
    Some(first)
}

/// §4.4.3 Verifying a Subtree Consistency Proof, steps 1 to 8, except that it returns the computed root hash
/// (sr) for the caller to compare with root_hash. Never for an empty subtree, whose root hash is not computable
/// and whose proof can only be verified. A reversed one (start > end) is input: step 1 refuses it, which is
/// where BoringSSL's release build, its `start < end` assert compiled out, refuses it too.
fn evaluate_merkle_subtree_consistency_proof(
    n: u64,
    subtree: &Subtree,
    mut proof: &[u8],
    node_hash: &TreeHash,
) -> Option<TreeHash> {
    debug_assert!(
        subtree.start != subtree.end,
        "both callers answer an empty subtree before evaluating, not {subtree:?}"
    );
    // Step 1.
    if !subtree.is_valid() || n < subtree.end {
        return None;
    }
    // Step 2: fn, sn and tn are the paths from the root to the subtree's first and last leaves and to the tree's
    // last leaf; one right shift moves each up one level.
    let mut f = subtree.start;
    let mut s = subtree.end - 1;
    let mut t = n - 1;
    if s == t {
        // Step 3.
        while f != s {
            f >>= 1;
            s >>= 1;
            t >>= 1;
        }
    } else {
        // Step 4.
        while f != s && s & 1 == 1 {
            f >>= 1;
            s >>= 1;
            t >>= 1;
        }
    }
    // Steps 5 and 6: fr and sr.
    let (mut computed_node_hash, mut computed_root_hash) = if f == s {
        (*node_hash, *node_hash)
    } else {
        let first_hash = next_proof_hash(&mut proof)?;
        (*first_hash, *first_hash)
    };
    // Step 7.
    while !proof.is_empty() {
        let p = next_proof_hash(&mut proof)?;
        // Step 7.1.
        if t == 0 {
            return None;
        }
        if s & 1 == 1 || s == t {
            // Step 7.2.
            if f < s {
                computed_node_hash = hash_node(p, &computed_node_hash);
            }
            computed_root_hash = hash_node(p, &computed_root_hash);
            while s & 1 == 0 {
                f >>= 1;
                s >>= 1;
                t >>= 1;
            }
        } else {
            // Step 7.3.
            computed_root_hash = hash_node(&computed_root_hash, p);
        }
        // Step 7.4.
        f >>= 1;
        s >>= 1;
        t >>= 1;
    }
    // Step 8, but for the root hash.
    if t != 0 {
        return None;
    }
    if crypto_memcmp(&computed_node_hash, node_hash) != 0 {
        return None;
    }
    Some(computed_root_hash)
}

/// VerifyMerkleSubtreeConsistencyProof: §4.4.3 for `subtree` of a tree over `n` elements, whose hashes are
/// `node_hash` and `root_hash`. An empty subtree is consistent exactly when its proof is empty and its hash is
/// the empty hash.
pub fn verify_merkle_subtree_consistency_proof(
    n: u64,
    subtree: &Subtree,
    proof: &[u8],
    node_hash: &TreeHash,
    root_hash: &TreeHash,
) -> bool {
    if subtree.start == subtree.end {
        return proof.is_empty() && *node_hash == EMPTY_SUBTREE_HASH;
    }
    evaluate_merkle_subtree_consistency_proof(n, subtree, proof, node_hash)
        .is_some_and(|computed_root_hash| computed_root_hash == *root_hash)
}

/// EvaluateMerkleSubtreeInclusionProof: §4.3.2 Evaluating a Subtree Inclusion Proof, the hash of `subtree`
/// that `inclusion_proof` computes for entry `index`, whose hash is `entry_hash`. None for an invalid or empty
/// subtree, an index outside it, or a malformed proof.
pub fn evaluate_merkle_subtree_inclusion_proof(
    inclusion_proof: &[u8],
    index: u64,
    entry_hash: &TreeHash,
    subtree: &Subtree,
) -> Option<TreeHash> {
    if !subtree.is_valid() || !subtree.contains(index) || subtree.start == subtree.end {
        return None;
    }
    let index = index - subtree.start;
    evaluate_merkle_subtree_consistency_proof(
        subtree.size(),
        &Subtree {
            start: index,
            end: index + 1,
        },
        inclusion_proof,
        entry_hash,
    )
}

/// MerkleTree: a tree that answers every full subtree's hash; partial subtrees are computed from them.
pub trait MerkleTree {
    /// The number of leaves.
    fn size(&self) -> u64;

    /// The hash of the full subtree [index << level, (index + 1) << level), which must end at most at size().
    fn get_node(&self, level: usize, index: u64) -> TreeHash;

    /// SubtreeHash: `subtree` must be valid and end at most at size().
    fn subtree_hash(&self, subtree: &Subtree) -> TreeHash {
        assert!(subtree.is_valid(), "SubtreeHash of invalid {subtree:?}");
        assert!(
            subtree.end <= self.size(),
            "SubtreeHash of {subtree:?} past the tree's end"
        );
        if subtree.size() == 0 {
            return EMPTY_SUBTREE_HASH;
        }
        // Start at the largest complete subtree on the right edge. Invariants: start <= last; subtree.start is
        // start << level; ret is the hash of [last << level, end).
        let mut start = subtree.start;
        let mut last = subtree.end - 1;
        let mut level = (last - start).trailing_ones() as usize;
        start >>= level;
        last >>= level;
        let mut ret = self.get_node(level, last);
        while start < last {
            if last & 1 == 1 {
                ret = hash_node(&self.get_node(level, last - 1), &ret);
            }
            level += 1;
            start >>= 1;
            last >>= 1;
        }
        ret
    }

    /// SubtreeInclusionProof: the inclusion proof of entry `index` in `subtree`, which must be valid, end at
    /// most at size() and contain `index`.
    fn subtree_inclusion_proof(&self, mut index: u64, subtree: &Subtree) -> Vec<u8> {
        assert!(
            subtree.is_valid(),
            "SubtreeInclusionProof in invalid {subtree:?}"
        );
        assert!(
            subtree.end <= self.size(),
            "SubtreeInclusionProof in {subtree:?} past the tree's end"
        );
        assert!(
            subtree.contains(index),
            "{subtree:?} does not contain {index}"
        );
        // Invariant: proof is the inclusion proof of the original index in [index << level,
        // min((index + 1) << level, end)).
        let mut proof = Vec::new();
        let mut start = subtree.start;
        let mut last = subtree.end - 1;
        let mut level = 0;
        while start < last {
            let neighbor = index ^ 1;
            if neighbor < last {
                proof.extend_from_slice(&self.get_node(level, neighbor));
            } else if neighbor == last {
                // The neighbor is on the right edge and may not be complete.
                proof.extend_from_slice(&self.subtree_hash(&Subtree {
                    start: last << level,
                    end: subtree.end,
                }));
            }
            level += 1;
            start >>= 1;
            index >>= 1;
            last >>= 1;
        }
        proof
    }
}

/// MerkleTreeInMemory: every full node held in memory; levels[i][j] is the hash of entries [2^i * j,
/// 2^i * (j + 1)).
#[derive(Clone, Debug)]
pub struct MerkleTreeInMemory {
    levels: Vec<Vec<TreeHash>>,
}

impl Default for MerkleTreeInMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl MerkleTreeInMemory {
    pub fn new() -> Self {
        Self {
            levels: vec![Vec::new()],
        }
    }

    pub fn from_entries<E: AsRef<[u8]>>(entries: &[E]) -> Self {
        let mut tree = Self {
            levels: vec![entries.iter().map(|e| hash_leaf(e.as_ref())).collect()],
        };
        tree.update_levels();
        tree
    }

    pub fn append(&mut self, entry: &[u8]) {
        self.levels[0].push(hash_leaf(entry));
        self.update_levels();
    }

    /// UpdateLevels: computes every full node not yet held.
    fn update_levels(&mut self) {
        let mut level = 1;
        let mut n = self.size() / 2;
        while n != 0 {
            if level == self.levels.len() {
                self.levels.push(Vec::new());
            }
            let n_usize = usize::try_from(n).expect("an in-memory level fits in memory");
            while self.levels[level].len() < n_usize {
                let i = self.levels[level].len();
                let h = hash_node(
                    &self.levels[level - 1][2 * i],
                    &self.levels[level - 1][2 * i + 1],
                );
                self.levels[level].push(h);
            }
            level += 1;
            n /= 2;
        }
    }
}

impl MerkleTree for MerkleTreeInMemory {
    fn size(&self) -> u64 {
        self.levels[0].len() as u64
    }

    fn get_node(&self, level: usize, index: u64) -> TreeHash {
        assert!(level < self.levels.len(), "no level {level} in the tree");
        let row = &self.levels[level];
        let index = usize::try_from(index).expect("an in-memory index fits in memory");
        assert!(index < row.len(), "no node {index} at level {level}");
        row[index]
    }
}

#[cfg(test)]
mod tests {
    use crate::base::base64::{Base64DecodePolicy, base64_decode};

    use super::*;
    use crate::pki::string_util::hex_encode;
    use crate::pki::test_helpers::read_test_file_to_string;
    use crate::test::file_test::FileTest;

    /// The test's SubtreeConsistencyProof: the recursive generation of §4.4.1 Generating a Subtree Consistency
    /// Proof, for `subtree` within `tree`.
    fn subtree_consistency_proof(
        mt: &dyn MerkleTree,
        mut subtree: Subtree,
        tree: &Subtree,
        mut known_hash: bool,
    ) -> Vec<u8> {
        assert!(subtree.is_valid());
        assert!(tree.is_valid());
        assert!(tree.contains_subtree(&subtree));
        if subtree.size() == 0 {
            return Vec::new();
        }
        if subtree == *tree {
            if known_hash {
                return Vec::new();
            }
            return mt.subtree_hash(&subtree).to_vec();
        }
        let k = tree.split();
        let (subproof_tree, mth_tree) = if subtree.end <= k {
            (tree.left(), tree.right())
        } else if subtree.start >= k {
            (tree.right(), tree.left())
        } else {
            subtree.start = k;
            known_hash = false;
            (tree.right(), tree.left())
        };
        let mut subproof = subtree_consistency_proof(mt, subtree, &subproof_tree, known_hash);
        subproof.extend_from_slice(&mt.subtree_hash(&mth_tree));
        subproof
    }

    fn consistency_proof(mt: &dyn MerkleTree, subtree: Subtree, tree: &Subtree) -> Vec<u8> {
        subtree_consistency_proof(mt, subtree, tree, true)
    }

    /// MakeTestEntries: `label` followed by i as 8 little-endian bytes.
    fn make_test_entries(label: &str, n: u64) -> Vec<Vec<u8>> {
        (0..n)
            .map(|i| {
                let mut entry = label.as_bytes().to_vec();
                entry.extend_from_slice(&i.to_le_bytes());
                entry
            })
            .collect()
    }

    /// MakeAccumulatedTestEntries: the one-byte entries 0..n, n at most 256.
    fn make_accumulated_test_entries(n: usize) -> Vec<Vec<u8>> {
        (0..n)
            .map(|i| vec![u8::try_from(i).expect("n is at most 256")])
            .collect()
    }

    fn concat_proof(proof: &[TreeHash]) -> Vec<u8> {
        proof.concat()
    }

    fn st(start: u64, end: u64) -> Subtree {
        Subtree { start, end }
    }

    fn proof_hex(proof: &[u8]) -> String {
        proof
            .chunks(SHA256_DIGEST_LENGTH)
            .map(|p| format!(" {}", hex_encode(p)))
            .collect()
    }

    /// The SHA-256 the accumulated tests compare against.
    fn sha256_hex(lines: &str) -> String {
        hex_encode(&crate::crypto::fipsmodule::sha::sha256::sha256(
            lines.as_bytes(),
        ))
    }

    #[test]
    fn subtree_is_valid() {
        assert!(st(0, 0).is_valid());
        assert!(!st(1, 0).is_valid());
        assert!(st(0, u64::MAX).is_valid());
        assert!(st(4, 8).is_valid());
        assert!(!st(4, 9).is_valid());
        assert!(st(4, 6).is_valid());
        assert!(st(0, 6).is_valid());
    }

    #[test]
    fn subtree_split() {
        assert_eq!(st(24601, 24601).split(), 24601);
        assert_eq!(st(1336, 1337).split(), 1337);
        assert_eq!(st(42, 44).split(), 43);
        assert_eq!(st(0, 31).split(), 16);
        assert_eq!(st(64, 128).split(), 96);
        assert_eq!(st(0, 257).split(), 256);
        assert_eq!(st(0, u64::MAX).split(), 1 << 63);
        assert_eq!(st(u64::MAX - 3, u64::MAX).split(), u64::MAX - 1);
    }

    /// AccumulatedSubtreeHashes: every valid [start, end) with end < 131 over 256 one-byte entries, one line
    /// each, hashed together.
    #[test]
    fn accumulated_subtree_hashes() {
        let tree = MerkleTreeInMemory::from_entries(&make_accumulated_test_entries(256));
        let mut lines = String::new();
        for end in 0..131 {
            for start in 0..end + 1 {
                let subtree = st(start, end);
                if !subtree.is_valid() {
                    continue;
                }
                let hash = hex_encode(&tree.subtree_hash(&subtree));
                lines += &format!("[{start}, {end}) {}\n", hash.to_lowercase());
            }
        }
        assert_eq!(
            sha256_hex(&lines),
            "B82806AD4265BB151C1119C0F4DB437BB4D1A1F887B3A7FBA1CD4EBF552E3E81"
        );
    }

    /// AccumulatedSubtreeInclusionProofs.
    #[test]
    fn accumulated_subtree_inclusion_proofs() {
        let tree = MerkleTreeInMemory::from_entries(&make_accumulated_test_entries(256));
        let mut lines = String::new();
        for end in 0..131 {
            for start in 0..end + 1 {
                let subtree = st(start, end);
                if !subtree.is_valid() {
                    continue;
                }
                for index in start..end {
                    let proof = tree.subtree_inclusion_proof(index, &subtree);
                    lines += &format!(
                        "{index} [{start}, {end}){}\n",
                        proof_hex(&proof).to_lowercase()
                    );
                }
            }
        }
        assert_eq!(
            sha256_hex(&lines),
            "AC2A8F989E44D99E399DB448050FF5F19757DF53CFB716AA81015D3955D8163F"
        );
    }

    /// AccumulatedSubtreeConsistencyProofs.
    #[test]
    fn accumulated_subtree_consistency_proofs() {
        let tree = MerkleTreeInMemory::from_entries(&make_accumulated_test_entries(256));
        let mut lines = String::new();
        for n in 0..131 {
            let final_tree = st(0, n);
            for end in 0..n + 1 {
                for start in 0..end + 1 {
                    let subtree = st(start, end);
                    if !subtree.is_valid() {
                        continue;
                    }
                    let proof = consistency_proof(&tree, subtree, &final_tree);
                    lines += &format!("[{start}, {end}) {n}{}\n", proof_hex(&proof).to_lowercase());
                }
            }
        }
        assert_eq!(
            sha256_hex(&lines),
            "10FA99B37BF9BF9FFA26B412FBD98BD75363256D0B75D61BC4538B9C9C5A0A74"
        );
    }

    #[test]
    fn verify_subtree_inclusion_proof() {
        let tree = MerkleTreeInMemory::from_entries(&make_test_entries("label", 847));

        let index = 0;
        let node_hash = tree.subtree_hash(&st(index, index + 1));
        let subtree = st(0, 16);
        let proof = tree.subtree_inclusion_proof(index, &subtree);
        assert!(verify_merkle_subtree_consistency_proof(
            subtree.end,
            &st(index, index + 1),
            &proof,
            &node_hash,
            &tree.subtree_hash(&subtree)
        ));
        let root_hash =
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &node_hash, &subtree);
        assert_eq!(root_hash, Some(tree.subtree_hash(&subtree)));

        // A subtree that does not start at 0.
        let index = 845;
        let node_hash = tree.subtree_hash(&st(index, index + 1));
        let subtree = st(840, 847);
        let proof = tree.subtree_inclusion_proof(index, &subtree);
        assert!(verify_merkle_subtree_consistency_proof(
            subtree.size(),
            &st(index - subtree.start, index - subtree.start + 1),
            &proof,
            &node_hash,
            &tree.subtree_hash(&subtree)
        ));
        let root_hash =
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &node_hash, &subtree);
        assert_eq!(root_hash, Some(tree.subtree_hash(&subtree)));
    }

    /// Not in merkle_tree_unittest: a proof that ends below the root fails step 8's check that tn is 0, which no
    /// BoringSSL case reaches without also failing the hash comparison.
    #[test]
    fn inclusion_proof_short_of_the_root() {
        let tree = MerkleTreeInMemory::from_entries(&make_test_entries("label", 847));
        let subtree = st(0, 16);
        let proof = tree.subtree_inclusion_proof(0, &subtree);
        assert_eq!(proof.len(), 4 * SHA256_DIGEST_LENGTH);
        let entry_hash = tree.subtree_hash(&st(0, 1));
        let short = &proof[..proof.len() - SHA256_DIGEST_LENGTH];
        assert!(evaluate_merkle_subtree_inclusion_proof(short, 0, &entry_hash, &subtree).is_none());
    }

    /// Not in merkle_tree_unittest: a reversed subtree is refused as BoringSSL's release build refuses it, by
    /// step 1's validity check, whatever the proof and hashes.
    #[test]
    fn reversed_subtree_is_refused() {
        let tree = MerkleTreeInMemory::from_entries(&make_test_entries("label", 16));
        let proof = tree.subtree_inclusion_proof(0, &st(0, 8));
        let node_hash = tree.subtree_hash(&st(0, 1));
        let root_hash = tree.subtree_hash(&st(0, 8));
        assert!(verify_merkle_subtree_consistency_proof(
            8,
            &st(0, 1),
            &proof,
            &node_hash,
            &root_hash
        ));
        assert!(!verify_merkle_subtree_consistency_proof(
            8,
            &st(1, 0),
            &proof,
            &node_hash,
            &root_hash
        ));
        assert!(!verify_merkle_subtree_consistency_proof(
            8,
            &st(1, 0),
            &[],
            &EMPTY_SUBTREE_HASH,
            &EMPTY_SUBTREE_HASH
        ));
        assert!(
            evaluate_merkle_subtree_inclusion_proof(&proof, 0, &node_hash, &st(8, 0)).is_none()
        );
    }

    #[test]
    fn subtree_inclusion_proof_invalid_args() {
        let tree = MerkleTreeInMemory::from_entries(&make_test_entries("label", 847));
        let index = 845;
        let node_hash = tree.subtree_hash(&st(index, index + 1));
        let subtree = st(840, 847);
        let proof = tree.subtree_inclusion_proof(index, &subtree);

        // A wrong node hash still computes a root hash, which does not match.
        let wrong_node_hash = tree.subtree_hash(&st(index + 1, index + 2));
        let root_hash =
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &wrong_node_hash, &subtree);
        assert!(root_hash.is_some());
        assert_ne!(root_hash, Some(tree.subtree_hash(&subtree)));

        assert!(
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &node_hash, &st(840, 849))
                .is_none()
        );
        assert!(
            evaluate_merkle_subtree_inclusion_proof(&proof, 848, &node_hash, &st(840, 847))
                .is_none()
        );
    }

    /// SubtreeConsistencyProofRFC9162: the inclusion and consistency proofs of RFC 9162 §2.1.5's example tree of
    /// 7 leaves.
    #[test]
    fn subtree_consistency_proof_rfc9162() {
        let tree = MerkleTreeInMemory::from_entries(&make_test_entries("label", 7));
        let final_tree = st(0, 7);
        let b = tree.subtree_hash(&st(1, 2));
        let c = tree.subtree_hash(&st(2, 3));
        let d = tree.subtree_hash(&st(3, 4));
        let f = tree.subtree_hash(&st(5, 6));
        let g = tree.subtree_hash(&st(0, 2));
        let h = tree.subtree_hash(&st(2, 4));
        let i = tree.subtree_hash(&st(4, 6));
        let j = tree.subtree_hash(&st(6, 7));
        let k = tree.subtree_hash(&st(0, 4));
        let l = tree.subtree_hash(&st(4, 7));

        assert_eq!(
            tree.subtree_inclusion_proof(0, &final_tree),
            concat_proof(&[b, h, l])
        );
        assert_eq!(
            tree.subtree_inclusion_proof(3, &final_tree),
            concat_proof(&[c, g, l])
        );
        assert_eq!(
            tree.subtree_inclusion_proof(4, &final_tree),
            concat_proof(&[f, j, k])
        );
        assert_eq!(
            tree.subtree_inclusion_proof(6, &final_tree),
            concat_proof(&[i, k])
        );

        let hash0_subtree = st(0, 3);
        let hash1_subtree = st(0, 4);
        assert_eq!(tree.subtree_hash(&hash1_subtree), k);
        let hash2_subtree = st(0, 6);
        assert_eq!(
            consistency_proof(&tree, hash0_subtree, &final_tree),
            concat_proof(&[c, d, g, l])
        );
        assert_eq!(
            consistency_proof(&tree, hash1_subtree, &final_tree),
            concat_proof(&[l])
        );
        assert_eq!(
            consistency_proof(&tree, hash2_subtree, &final_tree),
            concat_proof(&[i, j, k])
        );
    }

    #[test]
    fn valid_proofs_test() {
        let n = 4;
        let full_tree = st(0, n);
        let tree = MerkleTreeInMemory::from_entries(&make_test_entries("label", n));
        let tree_hash = tree.subtree_hash(&full_tree);
        let subtree = st(0, 3);
        assert!(subtree.is_valid());
        let subtree_hash = tree.subtree_hash(&subtree);
        let proof = consistency_proof(&tree, subtree, &full_tree);
        assert!(verify_merkle_subtree_consistency_proof(
            n,
            &subtree,
            &proof,
            &subtree_hash,
            &tree_hash
        ));
    }

    /// ValidProofs: every consistency proof in trees of fewer than 129 entries and every inclusion proof in
    /// subtrees ending at most at 129, over a tree built at once and one built by appending.
    #[test]
    fn valid_proofs() {
        for incremental in [false, true] {
            let limit = 129;
            let entries = make_test_entries("label", limit);
            let tree = if incremental {
                let mut tree = MerkleTreeInMemory::new();
                for entry in &entries {
                    tree.append(entry);
                }
                tree
            } else {
                MerkleTreeInMemory::from_entries(&entries)
            };

            for n in 0..limit {
                let full_tree = st(0, n);
                let tree_hash = tree.subtree_hash(&full_tree);
                for end in 0..=n {
                    for start in 0..end {
                        let subtree = st(start, end);
                        if !subtree.is_valid() {
                            continue;
                        }
                        let subtree_hash = tree.subtree_hash(&subtree);
                        let proof = consistency_proof(&tree, subtree, &full_tree);
                        assert!(
                            verify_merkle_subtree_consistency_proof(
                                n,
                                &subtree,
                                &proof,
                                &subtree_hash,
                                &tree_hash
                            ),
                            "incremental {incremental}, tree n={n}, start: {start}, end: {end}"
                        );
                    }
                }
            }

            for end in 0..=limit {
                for start in 0..end {
                    let subtree = st(start, end);
                    if !subtree.is_valid() {
                        continue;
                    }
                    for index in start..end {
                        let subtree_hash = tree.subtree_hash(&subtree);
                        let entry_hash = tree.subtree_hash(&st(index, index + 1));
                        let proof = tree.subtree_inclusion_proof(index, &subtree);
                        let computed_hash = evaluate_merkle_subtree_inclusion_proof(
                            &proof,
                            index,
                            &entry_hash,
                            &subtree,
                        );
                        assert_eq!(
                            computed_hash,
                            Some(subtree_hash),
                            "incremental {incremental}, index: {index}, start: {start}, end: {end}"
                        );
                        // An inclusion proof is a consistency proof of a one-entry subtree.
                        let proof2 = consistency_proof(&tree, st(index, index + 1), &subtree);
                        assert_eq!(proof, proof2);
                    }
                }
            }
        }
    }

    /// MerkleTreeLarge: 2^64 - 1 copies of one entry, so every node at a level has one hash.
    struct MerkleTreeLarge {
        levels: [TreeHash; 64],
    }

    impl MerkleTreeLarge {
        fn new(entry: &[u8]) -> Self {
            let mut levels = [[0; SHA256_DIGEST_LENGTH]; 64];
            levels[0] = hash_leaf(entry);
            for i in 1..levels.len() {
                levels[i] = hash_node(&levels[i - 1], &levels[i - 1]);
            }
            Self { levels }
        }
    }

    impl MerkleTree for MerkleTreeLarge {
        fn size(&self) -> u64 {
            u64::MAX
        }

        fn get_node(&self, level: usize, _index: u64) -> TreeHash {
            assert!(level < 64);
            self.levels[level]
        }
    }

    #[test]
    fn very_large_proofs() {
        let tree = MerkleTreeLarge::new(b"entry");
        let fullest_tree = st(0, u64::MAX);
        let root_hash = tree.subtree_hash(&fullest_tree);
        let test_subtrees = [
            fullest_tree,
            st(0, 1),
            st(0, 1 << 63),
            st(1 << 63, u64::MAX),
            st(u64::MAX - 1, u64::MAX),
        ];
        for subtree in test_subtrees {
            let proof = consistency_proof(&tree, subtree, &fullest_tree);
            assert!(
                verify_merkle_subtree_consistency_proof(
                    fullest_tree.end,
                    &subtree,
                    &proof,
                    &tree.subtree_hash(&subtree),
                    &root_hash
                ),
                "{subtree:?}"
            );
        }
    }

    fn base64_hash(t: &FileTest, key: &str) -> TreeHash {
        base64_decode(t.get(key).as_ref(), Base64DecodePolicy::Strict)
            .expect("base64")
            .try_into()
            .expect("a SHA-256 hash")
    }

    fn base64_bytes(t: &FileTest, key: &str) -> Vec<u8> {
        base64_decode(t.get(key).as_ref(), Base64DecodePolicy::Strict).expect("base64")
    }

    /// InclusionProofFileTest over one case; a truncated, extended or bit-flipped proof does not compute the
    /// subtree's hash.
    fn inclusion_proof_file_test(t: &FileTest) {
        let index = t.get_u64("Index");
        let subtree = st(t.get_u64("Start"), t.get_u64("End"));
        let entry_hash = base64_hash(t, "EntryHash");
        let subtree_hash = base64_hash(t, "SubtreeHash");
        let mut proof = base64_bytes(t, "Proof");

        let computed_hash =
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &entry_hash, &subtree);
        assert_eq!(computed_hash, Some(subtree_hash));

        let original_proof_size = proof.len();
        assert!(
            evaluate_merkle_subtree_inclusion_proof(
                &proof[original_proof_size - 1..],
                index,
                &entry_hash,
                &subtree
            )
            .is_none()
        );
        assert!(
            evaluate_merkle_subtree_inclusion_proof(
                &proof[original_proof_size - SHA256_DIGEST_LENGTH..],
                index,
                &entry_hash,
                &subtree
            )
            .is_none()
        );

        proof.resize(original_proof_size + SHA256_DIGEST_LENGTH, 0);
        assert!(
            evaluate_merkle_subtree_inclusion_proof(
                &proof[original_proof_size + 1..],
                index,
                &entry_hash,
                &subtree
            )
            .is_none()
        );
        assert!(
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &entry_hash, &subtree).is_none()
        );

        proof.truncate(original_proof_size);
        proof[0] ^= 1;
        let computed_hash =
            evaluate_merkle_subtree_inclusion_proof(&proof, index, &entry_hash, &subtree);
        assert!(computed_hash.is_some());
        assert_ne!(computed_hash, Some(subtree_hash));
    }

    /// LargeInclusionProofs: crypto/x509/test/mtc/large_merkle_tree_inclusion_proof_tests.txt.
    #[test]
    fn large_inclusion_proofs() {
        let cases = FileTest::run(
            "testdata/mtc/large_merkle_tree_inclusion_proof_tests.txt",
            &read_test_file_to_string("testdata/mtc/large_merkle_tree_inclusion_proof_tests.txt"),
            inclusion_proof_file_test,
        );
        assert_eq!(cases, 24);
    }

    /// ConsistencyProofFileTest over one case; a truncated or extended proof, or a bit-flipped subtree hash,
    /// fails.
    fn consistency_proof_file_test(t: &FileTest) {
        let subtree = st(t.get_u64("Start"), t.get_u64("End"));
        let tree_size = t.get_u64("TreeSize");
        let mut subtree_hash = base64_hash(t, "SubtreeHash");
        let tree_hash = base64_hash(t, "TreeHash");
        let mut proof = if t.has_attribute("ProofEmpty") {
            Vec::new()
        } else {
            base64_bytes(t, "Proof")
        };

        assert!(verify_merkle_subtree_consistency_proof(
            tree_size,
            &subtree,
            &proof,
            &subtree_hash,
            &tree_hash
        ));

        let original_proof_size = proof.len();
        if original_proof_size > 0 {
            assert!(!verify_merkle_subtree_consistency_proof(
                tree_size,
                &subtree,
                &proof[original_proof_size - 1..],
                &subtree_hash,
                &tree_hash
            ));
            assert!(!verify_merkle_subtree_consistency_proof(
                tree_size,
                &subtree,
                &proof[original_proof_size - SHA256_DIGEST_LENGTH..],
                &subtree_hash,
                &tree_hash
            ));
        }

        proof.resize(original_proof_size + SHA256_DIGEST_LENGTH, 0);
        assert!(!verify_merkle_subtree_consistency_proof(
            tree_size,
            &subtree,
            &proof[original_proof_size + 1..],
            &subtree_hash,
            &tree_hash
        ));
        assert!(!verify_merkle_subtree_consistency_proof(
            tree_size,
            &subtree,
            &proof,
            &subtree_hash,
            &tree_hash
        ));

        proof.truncate(original_proof_size);
        subtree_hash[0] ^= 1;
        assert!(!verify_merkle_subtree_consistency_proof(
            tree_size,
            &subtree,
            &proof,
            &subtree_hash,
            &tree_hash
        ));
    }

    /// LargeConsistencyProofs: crypto/x509/test/mtc/large_merkle_tree_consistency_proof_tests.txt.
    #[test]
    fn large_consistency_proofs() {
        let cases = FileTest::run(
            "testdata/mtc/large_merkle_tree_consistency_proof_tests.txt",
            &read_test_file_to_string("testdata/mtc/large_merkle_tree_consistency_proof_tests.txt"),
            consistency_proof_file_test,
        );
        assert_eq!(cases, 21);
    }
}
