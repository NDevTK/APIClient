//! Chromium net/cert/internal/trust_store_chrome.h at 155.0.8059.84: the data the Chrome Root Store attaches to
//! an anchor, which the verifier's delegate checks a path against.
//!
//! Named residual. Not covered: TrustStoreChrome itself, the root store table with its anchors, EUTL certs and
//! SignerSet, and Signer's fields the verifier does not read. Next diff: engine/chrome_root_store.mjs
//! generating the table (design step 5), whose store implements SystemTrustStore. Absence shows as no trust
//! store a verification outside tests can be given.

use std::collections::BTreeMap;

use crate::base::time::{Time, TimeDelta};
use crate::base::version::Version;

/// ChromeRootCertConstraints: one constraint set; a path to its anchor is accepted when it satisfies any of
/// the anchor's sets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChromeRootCertConstraints {
    /// Some SCT must be at or before this.
    pub sct_not_after: Option<Time>,
    /// Every SCT must be after this, and there must be one.
    pub sct_all_after: Option<Time>,
    /// Chrome's version must be at least this.
    pub min_version: Option<Version>,
    /// Chrome's version must be below this.
    pub max_version_exclusive: Option<Version>,
    /// The leaf's names must be within these DNS subtrees.
    pub permitted_dns_names: Vec<String>,
    /// For an MTC anchor, the leaf's serial must be at most this (the field names an older draft's index).
    pub index_not_after: Option<u64>,
    /// For an MTC anchor, the leaf's serial must be above this.
    pub index_after: Option<u64>,
    /// The leaf's notBefore must be at or before this.
    pub validity_starts_not_after: Option<Time>,
    /// The leaf's notBefore must be after this.
    pub validity_starts_after: Option<Time>,
}

/// Signer: the SignerSet's entry for an MTC issuer, with the fields the verifier reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signer {
    /// The longest validity an MTC leaf may have.
    pub max_cert_lifetime: Option<TimeDelta>,
    /// Leaves from a log below this number are revoked.
    pub min_log_number: i32,
}

/// TrustStoreChrome::MtcAnchorExtraData.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MtcAnchorExtraData {
    /// Revoked serial ranges: the end serial (exclusive) to the start serial (inclusive).
    pub revoked_serials: BTreeMap<u64, u64>,
    pub signer_config: Signer,
}
