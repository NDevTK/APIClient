//! Chromium net/cert/ev_root_ca_metadata.cc at 155.0.8059.84: the EV policy OIDs of the roots that issue
//! extended-validation certificates, by root fingerprint.
//!
//! Named residual. Not covered: the metadata Chrome compiles in (kEvRootCaMetadata, generated from the Chrome
//! Root Store's ev_policy_oids). Next diff: the generated root store table (design step 5) builds the
//! instance the verifier is given. Absence shows as no chain outside tests verifying as EV, so no
//! CERT_STATUS_IS_EV where Chrome sets it.

use std::collections::{BTreeMap, BTreeSet};

use crate::ssl::bytestring::Cbb;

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
