//! Chromium net/cert/ev_root_ca_metadata.cc at 159.0.8154.112: the EV policy OIDs of the roots that issue
//! extended-validation certificates, by root fingerprint.
//! The compiled metadata is cert/chrome_ev_roots_inc.rs, generated from the Chrome Root Store's ev_policy_oids.

use std::collections::{BTreeMap, BTreeSet};

use super::chrome_ev_roots_inc::EV_ROOT_CA_METADATA;
use crate::ssl::bytestring::Cbb;

/// EVMetadata: a root's SHA-256 fingerprint and its EV policy OIDs in dotted decimal, at most two, as the
/// compiled metadata holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvMetadata {
    pub fingerprint: [u8; 32],
    pub policy_oids: &'static [&'static str],
}

/// EVRootCAMetadata. Default is an instance with no roots, which tests fill with add_ev_ca.
#[derive(Clone, Debug, Default)]
pub struct EvRootCaMetadata {
    /// A root's SHA-256 fingerprint to its EV policy OIDs, DER contents.
    ev_policy: BTreeMap<[u8; 32], Vec<Vec<u8>>>,
    policy_oids: BTreeSet<Vec<u8>>,
}

/// OIDStringToDER: None for a text that is not an OID.
fn oid_string_to_der(policy: &str) -> Option<Vec<u8>> {
    let mut cbb = Cbb::new();
    cbb.add_asn1_oid_from_text(policy.as_bytes())
        .then(|| cbb.into_bytes())
}

impl EvRootCaMetadata {
    /// EVRootCAMetadata(): every root of the compiled metadata with its policies. A compiled policy is an OID,
    /// which the generator's input guarantees.
    pub fn compiled() -> Self {
        let mut metadata = Self::default();
        for ev_root in EV_ROOT_CA_METADATA {
            for policy in ev_root.policy_oids {
                let policy_der = oid_string_to_der(policy)
                    .unwrap_or_else(|| panic!("the compiled EV policy `{policy}` is an OID"));
                metadata
                    .ev_policy
                    .entry(ev_root.fingerprint)
                    .or_default()
                    .push(policy_der.clone());
                metadata.policy_oids.insert(policy_der);
            }
        }
        metadata
    }

    /// IsEVPolicyOID: whether `policy_oid` is an EV policy of some root.
    pub fn is_ev_policy_oid(&self, policy_oid: &[u8]) -> bool {
        self.policy_oids.contains(policy_oid)
    }

    /// HasEVPolicyOID: whether the root with `fingerprint` has `policy_oid` as an EV policy.
    pub fn has_ev_policy_oid(&self, fingerprint: &[u8; 32], policy_oid: &[u8]) -> bool {
        self.ev_policy
            .get(fingerprint)
            .is_some_and(|oids| oids.iter().any(|oid| oid == policy_oid))
    }

    /// AddEVCA: adds a root with one policy, in dotted decimal; false if the root is already present or the
    /// policy is not an OID.
    pub fn add_ev_ca(&mut self, fingerprint: &[u8; 32], policy: &str) -> bool {
        if self.ev_policy.contains_key(fingerprint) {
            return false;
        }
        let Some(der_policy) = oid_string_to_der(policy) else {
            return false;
        };
        self.ev_policy
            .entry(*fingerprint)
            .or_default()
            .push(der_policy.clone());
        self.policy_oids.insert(der_policy);
        true
    }

    /// RemoveEVCA: removes a root AddEVCA added, and its first policy from the set of EV policies.
    pub fn remove_ev_ca(&mut self, fingerprint: &[u8; 32]) -> bool {
        let Some(oids) = self.ev_policy.remove(fingerprint) else {
            return false;
        };
        self.policy_oids.remove(&oids[0]);
        true
    }
}
