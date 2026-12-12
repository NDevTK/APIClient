//! BoringSSL pki/merkle_tree.rs over proof bytes a certificate carries: a tree size, a subtree, an index, a node
//! hash and a root hash, then the proof. An inclusion proof that evaluates to a hash is a consistency proof of the
//! one-entry subtree in a tree of the subtree's size, verified against that hash (§4.3.2 is §4.4.3 re-rooted).
//! A tree of up to 255 one-byte entries, with a subtree and index read from the same input, evaluates its own
//! inclusion proofs to its own subtree hashes.

#![no_main]

use apiclient_net_stack::pki::merkle_tree::{
    MerkleTree, MerkleTreeInMemory, Subtree, TreeHash, evaluate_merkle_subtree_inclusion_proof,
    verify_merkle_subtree_consistency_proof,
};

use libfuzzer_sys::fuzz_target;

fn take_u64(input: &mut &[u8]) -> Option<u64> {
    let (first, rest) = input.split_first_chunk::<8>()?;
    *input = rest;
    Some(u64::from_be_bytes(*first))
}

fn take_hash<'a>(input: &mut &'a [u8]) -> Option<&'a TreeHash> {
    let (first, rest) = input.split_first_chunk::<32>()?;
    *input = rest;
    Some(first)
}

fuzz_target!(|input: &[u8]| {
    let mut input = input;
    let (Some(n), Some(start), Some(end), Some(index), Some(node_hash), Some(root_hash)) = (
        take_u64(&mut input),
        take_u64(&mut input),
        take_u64(&mut input),
        take_u64(&mut input),
        take_hash(&mut input),
        take_hash(&mut input),
    ) else {
        return;
    };
    let proof = input;
    let subtree = Subtree { start, end };
    verify_merkle_subtree_consistency_proof(n, &subtree, proof, node_hash, root_hash);
    if let Some(computed) =
        evaluate_merkle_subtree_inclusion_proof(proof, index, node_hash, &subtree)
    {
        let leaf = Subtree {
            start: index - start,
            end: index - start + 1,
        };
        assert!(verify_merkle_subtree_consistency_proof(
            subtree.size(),
            &leaf,
            proof,
            node_hash,
            &computed
        ));
    }

    let m = n % 256;
    let entries: Vec<[u8; 1]> = (0..m).map(|i| [i as u8]).collect();
    let tree = MerkleTreeInMemory::from_entries(&entries);
    let (a, b) = (start % (m + 1), end % (m + 1));
    let subtree = Subtree {
        start: a.min(b),
        end: a.max(b),
    };
    if !subtree.is_valid() || subtree.size() == 0 {
        return;
    }
    let index = subtree.start + index % subtree.size();
    let proof = tree.subtree_inclusion_proof(index, &subtree);
    let entry_hash = tree.subtree_hash(&Subtree {
        start: index,
        end: index + 1,
    });
    assert_eq!(
        evaluate_merkle_subtree_inclusion_proof(&proof, index, &entry_hash, &subtree),
        Some(tree.subtree_hash(&subtree))
    );
});
