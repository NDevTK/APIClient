//! Chromium net/cert/signed_tree_head.h and .cc at 159.0.8154.112: RFC 6962 §3.5's Signed Tree Head, version 1.

use super::signed_certificate_timestamp::DigitallySigned;
use crate::base::time::Time;

/// kSthRootHashLength.
pub const STH_ROOT_HASH_LENGTH: usize = 32;

/// SignedTreeHead. Equality is operator==: every field, the signature's parameters and data included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedTreeHead {
    pub timestamp: Time,
    pub tree_size: u64,
    pub sha256_root_hash: [u8; STH_ROOT_HASH_LENGTH],
    pub signature: DigitallySigned,
    /// RFC 6962-bis appendix A: the log this tree head belongs to.
    pub log_id: Vec<u8>,
}
