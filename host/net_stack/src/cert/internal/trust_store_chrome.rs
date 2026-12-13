//! Chromium net/cert/internal/trust_store_chrome.h at 155.0.8059.84: the data the Chrome Root Store attaches to
//! an anchor, which the verifier's delegate checks a path against.
//!
//! The compiled table these types describe is cert/chrome_root_store_inc.rs, which engine/chrome_root_store.mjs
//! generates.
//!
//! Named residual. Not covered: TrustStoreChrome itself over the compiled table, the SignerSet, and Signer's
//! fields the verifier does not read. Next diff: TrustStoreChrome implementing SystemTrustStore (design step 5).
//! Absence shows as no trust store a verification outside tests can be given.

use std::collections::BTreeMap;

use crate::base::time::{Time, TimeDelta};
use crate::base::version::Version;

/// StaticChromeRootCertConstraints: a constraint set as the compiled table holds it (root_store.proto's
/// ConstraintSet), converted to ChromeRootCertConstraints when the store is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticChromeRootCertConstraints {
    pub sct_not_after: Option<Time>,
    pub sct_all_after: Option<Time>,
    pub min_version: Option<&'static str>,
    pub max_version_exclusive: Option<&'static str>,
    pub permitted_dns_names: &'static [&'static str],
    pub index_not_after: Option<u64>,
    pub index_after: Option<u64>,
    pub validity_starts_not_after: Option<Time>,
    pub validity_starts_after: Option<Time>,
}

/// ChromeRootCertInfo: a TLS anchor of the compiled table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeRootCertInfo {
    pub root_cert_der: &'static [u8],
    /// A path to the anchor is accepted when it satisfies any set; with none, it is unconstrained.
    pub constraints: &'static [StaticChromeRootCertConstraints],
    /// The anchor's own validity period is enforced.
    pub enforce_anchor_expiry: bool,
    /// The X.509 constraints the anchor's certificate encodes are enforced.
    pub enforce_anchor_constraints: bool,
    /// The anchor's Trust Anchor ID (draft-ietf-tls-trust-anchor-ids), a relative OID's contents; empty when
    /// it has none.
    pub trust_anchor_id: &'static [u8],
    pub crs_root_id: Option<i32>,
}

/// ChromeMtcAnchorInfo: a TLS-trusted Merkle Tree Certificate anchor of the compiled table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeMtcAnchorInfo {
    pub log_id: &'static [u8],
    pub constraints: &'static [StaticChromeRootCertConstraints],
    pub crs_root_id: Option<i32>,
}

/// The value of one hexadecimal digit of the compiled table.
const fn hex_digit(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => panic!("the compiled table's hex is lower-case digits"),
    }
}

/// The `N` bytes lower-case hex text `s` spells, evaluated at compile time for the compiled table's DER.
pub const fn hex<const N: usize>(s: &str) -> [u8; N] {
    let s = s.as_bytes();
    assert!(
        s.len() == 2 * N,
        "the compiled table's hex spells its stated length"
    );
    let mut out = [0u8; N];
    let mut i = 0;
    while i < N {
        out[i] = (hex_digit(s[2 * i]) << 4) | hex_digit(s[2 * i + 1]);
        i += 1;
    }
    out
}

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

impl From<&StaticChromeRootCertConstraints> for ChromeRootCertConstraints {
    /// ChromeRootCertConstraints(const StaticChromeRootCertConstraints&): a compiled version bound is a valid
    /// version, which the generator's input guarantees.
    fn from(constraints: &StaticChromeRootCertConstraints) -> Self {
        let version = |v: &str| {
            Version::parse(v).unwrap_or_else(|| {
                panic!("the compiled root store's version bound `{v}` is a version")
            })
        };
        Self {
            sct_not_after: constraints.sct_not_after,
            sct_all_after: constraints.sct_all_after,
            min_version: constraints.min_version.map(version),
            max_version_exclusive: constraints.max_version_exclusive.map(version),
            permitted_dns_names: constraints
                .permitted_dns_names
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            index_not_after: constraints.index_not_after,
            index_after: constraints.index_after,
            validity_starts_not_after: constraints.validity_starts_not_after,
            validity_starts_after: constraints.validity_starts_after,
        }
    }
}

/// This port's own: the compiled table holds what ChromeRootStoreData's constructor and EVRootCAMetadata()
/// require of it.
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::cert::chrome_ev_roots_inc::EV_ROOT_CA_METADATA;
    use crate::cert::chrome_root_store_inc::{
        CHROME_ROOT_CERT_LIST, CHROME_TRUSTED_MTC_ANCHOR_LIST, EUTL_ROOT_CERT_LIST,
    };
    use crate::cert::ev_root_ca_metadata::EvRootCaMetadata;
    use crate::cert::x509_util::default_parse_certificate_options;
    use crate::pki::cert_errors::CertErrors;
    use crate::pki::parsed_certificate::ParsedCertificate;

    fn parses(der: &[u8]) -> bool {
        ParsedCertificate::create(
            Arc::from(der),
            &default_parse_certificate_options(),
            &mut CertErrors::new(),
        )
        .is_some()
    }

    /// ChromeRootStoreData CHECKs that each compiled anchor and EUTL certificate parses, and its constructor
    /// converts each constraint set.
    #[test]
    fn compiled_certificates_parse_and_constraints_convert() {
        assert!(!CHROME_ROOT_CERT_LIST.is_empty());
        for info in CHROME_ROOT_CERT_LIST {
            assert!(parses(info.root_cert_der));
            for constraints in info.constraints {
                let _ = ChromeRootCertConstraints::from(constraints);
            }
        }
        for der in EUTL_ROOT_CERT_LIST {
            assert!(parses(der));
        }
        for info in CHROME_TRUSTED_MTC_ANCHOR_LIST {
            for constraints in info.constraints {
                let _ = ChromeRootCertConstraints::from(constraints);
            }
        }
    }

    /// Every EV root is a TLS anchor of the table, and the compiled metadata answers its policies.
    #[test]
    fn ev_roots_are_compiled_anchors() {
        let anchors: Vec<[u8; 32]> = CHROME_ROOT_CERT_LIST
            .iter()
            .map(|info| Sha256::digest(info.root_cert_der).into())
            .collect();
        let metadata = EvRootCaMetadata::compiled();
        // 2.23.140.1.1, the CA/Browser Forum's EV policy.
        const CABF_EV: &[u8] = &[0x67, 0x81, 0x0c, 0x01, 0x01];
        let mut cabf_roots = 0;
        for ev_root in EV_ROOT_CA_METADATA {
            assert!(anchors.contains(&ev_root.fingerprint));
            assert!((1..=2).contains(&ev_root.policy_oids.len()));
            if ev_root.policy_oids.contains(&"2.23.140.1.1") {
                assert!(metadata.has_ev_policy_oid(&ev_root.fingerprint, CABF_EV));
                cabf_roots += 1;
            }
        }
        assert!(cabf_roots > 0);
        assert!(metadata.is_ev_policy_oid(CABF_EV));
        assert!(!metadata.has_ev_policy_oid(&[0; 32], CABF_EV));
    }

    #[test]
    fn hex_decodes_lower_case_pairs() {
        assert_eq!(hex::<3>("00ff7a"), [0x00, 0xff, 0x7a]);
    }
}
