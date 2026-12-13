//! Chromium net/cert/internal/trust_store_chrome.cc at 155.0.8059.84: TrustStoreChrome, the Chrome Root Store
//! as a trust store, with the data the store attaches to an anchor, which the verifier's delegate checks a path
//! against.
//!
//! The compiled table is cert/chrome_root_store_inc.rs, which engine/chrome_root_store.mjs generates.
//!
//! Named residual. Not covered: the SignerSet and the MTC metadata (ChromeRootStoreSignerSet,
//! ChromeRootStoreMtcMetadata, the cosigner policy), which kVerifyMTCs gates and Chrome 155 leaves off by default;
//! and CreateFromRootStoreProto, which reads a component-updated store. Next diff: signer-set-inc.cc from
//! signer_set.textproto through the generator, with the unittest's SignerSet and MTC cases. Absence shows as no MTC
//! anchor in the store and as the compiled version, ROOT_STORE_VERSION, where a component update would be newer.

use std::collections::BTreeMap;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::base::features;
use crate::base::string_number_conversions::{hex_string_to_span, string_to_int64};
use crate::base::string_split::{
    SplitResult, WhitespaceHandling, split_string_into_key_value_pairs, split_string_piece,
};
use crate::base::string_util::to_lower_ascii;
use crate::base::time::{Time, TimeDelta};
use crate::base::version::Version;
use crate::cert::chrome_root_store_inc::{
    CHROME_ROOT_CERT_LIST, EUTL_ROOT_CERT_LIST, ROOT_STORE_VERSION,
};
use crate::cert::x509_util::default_parse_certificate_options;
use crate::pki::cert_errors::CertErrors;
use crate::pki::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::path_builder::CertPathBuilderResultPath;
use crate::pki::trust_store::{CertificateTrust, MtcAnchor, TrustStore};
use crate::pki::trust_store_in_memory::TrustStoreInMemory;
use crate::pki::verify_certificate_chain::MtcCosigner;

// The SignerSet is not built, so a build that turns kVerifyMTCs on fails here rather than verifying without it.
const _: () = assert!(
    !features::VERIFY_MTCS,
    "kVerifyMTCs needs the SignerSet in TrustStoreChrome"
);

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

/// Signer: the SignerSet's entry for an MTC issuer, with the fields the verifier and TrustStoreChrome read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signer {
    /// The longest validity an MTC leaf may have.
    pub max_cert_lifetime: Option<TimeDelta>,
    /// Leaves from a log below this number are revoked.
    pub min_log_number: i32,
    /// The constraint sets of the issuer's MTC anchor.
    pub constraints: Vec<ChromeRootCertConstraints>,
    pub crs_root_id: Option<i32>,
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

/// ChromeRootStoreData::Anchor: an anchor with what the store attaches to it.
#[derive(Clone)]
pub struct Anchor {
    pub certificate: Arc<ParsedCertificate>,
    pub constraints: Vec<ChromeRootCertConstraints>,
    pub enforce_anchor_expiry: bool,
    /// The X.509 constraints the anchor's certificate encodes are enforced.
    pub enforce_anchor_constraints: bool,
    pub crs_root_id: Option<i32>,
}

/// ChromeRootStoreData: the Chrome Root Store's contents, as compiled in or given by a test.
#[derive(Clone)]
pub struct ChromeRootStoreData {
    trust_anchors: Vec<Anchor>,
    eutl_certs: Vec<Anchor>,
    version: i64,
}

impl ChromeRootStoreData {
    /// CreateFromCompiledRootStore: the compiled-in store. kVerifyMTCs is off, so it has no SignerSet.
    pub fn create_from_compiled_root_store() -> Self {
        Self::new(
            CHROME_ROOT_CERT_LIST,
            EUTL_ROOT_CERT_LIST,
            ROOT_STORE_VERSION,
        )
    }

    /// CreateForTesting.
    pub fn create_for_testing(
        certs: &[ChromeRootCertInfo],
        eutl_certs: &[&[u8]],
        version: i64,
    ) -> Self {
        Self::new(certs, eutl_certs, version)
    }

    /// ChromeRootStoreData(certs, eutl_certs, certs_are_static, version): each certificate parsed, which is a
    /// CHECK since the data is compiled in. An EUTL certificate carries no constraints and no crs_root_id.
    fn new(certs: &[ChromeRootCertInfo], eutl_certs: &[&[u8]], version: i64) -> Self {
        let parse = |der: &[u8]| {
            let mut errors = CertErrors::new();
            ParsedCertificate::create(
                Arc::from(der),
                &default_parse_certificate_options(),
                &mut errors,
            )
            .unwrap_or_else(|| {
                panic!(
                    "a compiled root store certificate parses: {}",
                    errors.to_debug_string()
                )
            })
        };
        let trust_anchors = certs
            .iter()
            .map(|cert_info| Anchor {
                certificate: parse(cert_info.root_cert_der),
                constraints: cert_info
                    .constraints
                    .iter()
                    .map(ChromeRootCertConstraints::from)
                    .collect(),
                enforce_anchor_expiry: cert_info.enforce_anchor_expiry,
                enforce_anchor_constraints: cert_info.enforce_anchor_constraints,
                crs_root_id: cert_info.crs_root_id,
            })
            .collect();
        let eutl_certs = eutl_certs
            .iter()
            .map(|der| Anchor {
                certificate: parse(der),
                constraints: Vec::new(),
                enforce_anchor_expiry: false,
                enforce_anchor_constraints: false,
                crs_root_id: None,
            })
            .collect();
        Self {
            trust_anchors,
            eutl_certs,
            version,
        }
    }

    pub fn trust_anchors(&self) -> &[Anchor] {
        &self.trust_anchors
    }

    pub fn eutl_certs(&self) -> &[Anchor] {
        &self.eutl_certs
    }

    pub fn version(&self) -> i64 {
        self.version
    }
}

/// TrustStoreChrome::ConstraintOverrideMap: constraint sets by the SHA-256 of an anchor's DER, which replace the
/// store's own.
pub type ConstraintOverrideMap = BTreeMap<[u8; 32], Vec<ChromeRootCertConstraints>>;

/// TrustStoreChrome::AnchorExtraData: what a classical anchor carries beyond its bssl::CertificateTrust.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnchorExtraData {
    pub crs_root_id: Option<i32>,
    pub constraints: Vec<ChromeRootCertConstraints>,
}

/// TrustStoreChrome: the Chrome Root Store's TLS anchors as a trust store, with the EU Trusted List's
/// certificates as a second store of path-building hints.
pub struct TrustStoreChrome {
    trust_store: TrustStoreInMemory,
    /// By the anchor's DER; only anchors with a crs_root_id or constraints have an entry.
    anchor_extra_data: BTreeMap<Vec<u8>, AnchorExtraData>,
    override_constraints: ConstraintOverrideMap,
    eutl_trust_store: TrustStoreInMemory,
    version: i64,
}

impl Default for TrustStoreChrome {
    fn default() -> Self {
        Self::new()
    }
}

impl TrustStoreChrome {
    /// TrustStoreChrome(): the compiled-in store. Chrome reads constraint overrides from its
    /// --test-crs-constraints switch; the product passes Chrome no command line, so there are none, as in a
    /// Chrome started without the switch.
    pub fn new() -> Self {
        Self::from_root_store_data(
            &ChromeRootStoreData::create_from_compiled_root_store(),
            ConstraintOverrideMap::new(),
        )
    }

    /// TrustStoreChrome(root_store_data, mtc_metadata) with no MTC metadata and no overrides.
    pub fn with_root_store_data(root_store_data: &ChromeRootStoreData) -> Self {
        Self::from_root_store_data(root_store_data, ConstraintOverrideMap::new())
    }

    /// CreateTrustStoreForTesting.
    pub fn create_trust_store_for_testing(
        certs: &[ChromeRootCertInfo],
        eutl_certs: &[&[u8]],
        version: i64,
        override_constraints: ConstraintOverrideMap,
    ) -> Self {
        Self::from_root_store_data(
            &ChromeRootStoreData::create_for_testing(certs, eutl_certs, version),
            override_constraints,
        )
    }

    /// The private constructor: each anchor added with the trust its enforce flags ask, whose expiry and X.509
    /// constraints the chain verifier enforces; the other constraints are the delegate's.
    fn from_root_store_data(
        root_store_data: &ChromeRootStoreData,
        override_constraints: ConstraintOverrideMap,
    ) -> Self {
        let mut trust_store = TrustStoreInMemory::new();
        let mut anchor_extra_data = BTreeMap::new();
        for anchor in root_store_data.trust_anchors() {
            if anchor.crs_root_id.is_some() || !anchor.constraints.is_empty() {
                anchor_extra_data.insert(
                    anchor.certificate.der_cert().to_vec(),
                    AnchorExtraData {
                        crs_root_id: anchor.crs_root_id,
                        constraints: anchor.constraints.clone(),
                    },
                );
            }
            let certificate_trust = CertificateTrust::for_trust_anchor()
                .with_enforce_anchor_expiry(anchor.enforce_anchor_expiry)
                .with_enforce_anchor_constraints(anchor.enforce_anchor_constraints);
            trust_store.add_certificate(anchor.certificate.clone(), certificate_trust);
        }
        let mut eutl_trust_store = TrustStoreInMemory::new();
        for anchor in root_store_data.eutl_certs() {
            eutl_trust_store.add_trust_anchor(anchor.certificate.clone());
        }
        Self {
            trust_store,
            anchor_extra_data,
            override_constraints,
            eutl_trust_store,
            version: root_store_data.version(),
        }
    }

    /// Contains: the store holds `cert`, by DER.
    pub fn contains(&self, cert: &ParsedCertificate) -> bool {
        self.trust_store.contains(cert)
    }

    /// ContainsMTCAnchor.
    pub fn contains_mtc_anchor(&self, anchor: &MtcAnchor) -> bool {
        self.trust_store.contains_mtc_anchor(anchor)
    }

    /// GetCrsRootIdForCert: the crs_root_id of `path`'s anchor, None when unknown.
    pub fn get_crs_root_id_for_cert(&self, path: &CertPathBuilderResultPath) -> Option<i32> {
        match path.trust_anchor.mtc_anchor() {
            Some(mtc_anchor) => self.get_crs_root_id_for_mtc(mtc_anchor),
            None => self.get_crs_root_id_for_classical_cert(Self::last_cert(path)),
        }
    }

    /// GetConstraintsForCert: the constraint sets of `path`'s anchor, empty when it is unconstrained.
    pub fn get_constraints_for_cert(
        &self,
        path: &CertPathBuilderResultPath,
    ) -> &[ChromeRootCertConstraints] {
        match path.trust_anchor.mtc_anchor() {
            Some(mtc_anchor) => self.get_constraints_for_mtc(mtc_anchor),
            None => self.get_constraints_for_classical_cert(Self::last_cert(path)),
        }
    }

    /// The anchor of a classical path, its last certificate, which the path builder always supplies.
    fn last_cert(path: &CertPathBuilderResultPath) -> &ParsedCertificate {
        path.certs
            .last()
            .expect("a path the builder returns has its anchor's certificate")
    }

    fn get_crs_root_id_for_mtc(&self, mtc_anchor: &MtcAnchor) -> Option<i32> {
        self.get_mtc_anchor_data(mtc_anchor.ca_id())?
            .signer_config
            .crs_root_id
    }

    fn get_crs_root_id_for_classical_cert(&self, cert: &ParsedCertificate) -> Option<i32> {
        self.get_anchor_data(cert)?.crs_root_id
    }

    fn get_constraints_for_mtc(&self, mtc_anchor: &MtcAnchor) -> &[ChromeRootCertConstraints] {
        self.get_mtc_anchor_data(mtc_anchor.ca_id())
            .map_or(&[], |anchor_data| &anchor_data.signer_config.constraints)
    }

    /// GetConstraintsForClassicalCert: an override for the anchor's hash first, then the store's own sets.
    fn get_constraints_for_classical_cert(
        &self,
        cert: &ParsedCertificate,
    ) -> &[ChromeRootCertConstraints] {
        if !self.override_constraints.is_empty() {
            let cert_hash: [u8; 32] = Sha256::digest(cert.der_cert()).into();
            if let Some(constraints) = self.override_constraints.get(&cert_hash) {
                return constraints;
            }
        }
        self.get_anchor_data(cert)
            .map_or(&[], |anchor_data| &anchor_data.constraints)
    }

    fn get_anchor_data(&self, cert: &ParsedCertificate) -> Option<&AnchorExtraData> {
        self.anchor_extra_data.get(cert.der_cert())
    }

    /// GetMTCAnchorData: the data the SignerSet gives the MTC anchor `ca_id`. This build loads no SignerSet, so
    /// mtc_anchor_extra_data_ is empty and no anchor has data.
    pub fn get_mtc_anchor_data(&self, _ca_id: &[u8]) -> Option<&MtcAnchorExtraData> {
        None
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// signer_set_timestamp: None, since kVerifyMTCs is off.
    pub fn signer_set_timestamp(&self) -> Option<Time> {
        None
    }

    /// mtc_metadata_update_time: None, since no MTC metadata is given.
    pub fn mtc_metadata_update_time(&self) -> Option<Time> {
        None
    }

    /// GetMtcMirrorKey: the SignerSet's mirror `cosigner_id`; this build loads no SignerSet, so None.
    pub fn get_mtc_mirror_key(&self, _cosigner_id: &[u8]) -> Option<MtcCosigner> {
        None
    }

    /// IsMtcCosignerPolicySatisfied. The mirroring kill switch is set only by a component update, and Chrome
    /// CHECKs that a SignerSet was loaded before evaluating the policy; this build loads none, and with no MTC
    /// anchor in the store no path reaches here.
    pub fn is_mtc_cosigner_policy_satisfied(
        &self,
        _target_cert: &ParsedCertificate,
        _current_time: Time,
        _mtc_anchor: &MtcAnchor,
        _valid_additional_cosigners: &[Vec<u8>],
    ) -> bool {
        panic!(
            "the MTC cosigner policy is evaluated only with a SignerSet, which this build does not load"
        )
    }

    /// eutl_trust_store.
    pub fn eutl_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.eutl_trust_store
    }

    /// GetTrustAnchorIDsFromCompiledInRootStore: the Trust Anchor IDs of the compiled-in anchors, or of
    /// `cert_list_for_testing` when it is not empty.
    pub fn get_trust_anchor_ids_from_compiled_in_root_store(
        cert_list_for_testing: &[ChromeRootCertInfo],
    ) -> Vec<Vec<u8>> {
        let list = if cert_list_for_testing.is_empty() {
            CHROME_ROOT_CERT_LIST
        } else {
            cert_list_for_testing
        };
        list.iter()
            .filter(|anchor| !anchor.trust_anchor_id.is_empty())
            .map(|anchor| anchor.trust_anchor_id.to_vec())
            .collect()
    }

    /// ParseCrsConstraintsSwitch: the --test-crs-constraints format, `hashes:constraints` specifications joined by
    /// `+`, where hashes are comma-separated hex SHA-256s and constraints are comma-separated `name=value`. A
    /// malformed hash or constraint is skipped; a specification with no valid hash is dropped; each
    /// specification adds one set to each of its roots.
    pub fn parse_crs_constraints_switch(switch_value: &str) -> ConstraintOverrideMap {
        let mut constraints = ConstraintOverrideMap::new();
        let (_, roots_and_constraints_pairs) =
            split_string_into_key_value_pairs(switch_value, ':', '+');
        for (root_hashes_hex, root_constraints) in &roots_and_constraints_pairs {
            let mut root_hashes = Vec::new();
            for root_hash_hex in split_string_piece(
                root_hashes_hex,
                ",",
                WhitespaceHandling::TrimWhitespace,
                SplitResult::WantNonempty,
            ) {
                let mut root_hash = [0u8; 32];
                if hex_string_to_span(root_hash_hex, &mut root_hash) {
                    root_hashes.push(root_hash);
                }
            }
            if root_hashes.is_empty() {
                continue;
            }
            let mut constraint = ChromeRootCertConstraints::default();
            let (_, constraint_value_pairs) =
                split_string_into_key_value_pairs(root_constraints, '=', ',');
            for (constraint_name, constraint_value) in &constraint_value_pairs {
                let seconds = || match string_to_int64(constraint_value) {
                    (value, true) => Some(Time::UNIX_EPOCH + TimeDelta::from_seconds(value)),
                    (_, false) => None,
                };
                match to_lower_ascii(constraint_name).as_str() {
                    "sctnotafter" => {
                        if let Some(time) = seconds() {
                            constraint.sct_not_after = Some(time);
                        }
                    }
                    "sctallafter" => {
                        if let Some(time) = seconds() {
                            constraint.sct_all_after = Some(time);
                        }
                    }
                    "minversion" => {
                        if let Some(version) = Version::parse(constraint_value) {
                            constraint.min_version = Some(version);
                        }
                    }
                    "maxversionexclusive" => {
                        if let Some(version) = Version::parse(constraint_value) {
                            constraint.max_version_exclusive = Some(version);
                        }
                    }
                    "dns" => constraint
                        .permitted_dns_names
                        .push(constraint_value.clone()),
                    _ => {}
                }
            }
            for root_hash in root_hashes {
                constraints
                    .entry(root_hash)
                    .or_default()
                    .push(constraint.clone());
            }
        }
        constraints
    }
}

impl CertIssuerSource for TrustStoreChrome {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        self.trust_store.sync_get_issuers_of(cert, issuers);
    }

    fn async_get_issuers_of(
        &mut self,
        _cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        None
    }
}

impl TrustStore for TrustStoreChrome {
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        self.trust_store.get_trust(cert)
    }

    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        self.trust_store.get_trusted_mtc_issuer_of(cert)
    }
}

/// This port's own: the compiled table holds what ChromeRootStoreData's constructor and EVRootCAMetadata()
/// require of it.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cert::chrome_ev_roots_inc::EV_ROOT_CA_METADATA;
    use crate::cert::chrome_root_store_inc::CHROME_TRUSTED_MTC_ANCHOR_LIST;
    use crate::cert::ev_root_ca_metadata::EvRootCaMetadata;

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
