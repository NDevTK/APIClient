//! How a trust anchor is trusted (BoringSSL pki/trust_store.cc): CertificateTrust, the Merkle Tree Certificates
//! anchor MtcAnchor (draft-ietf-plants-merkle-tree-certs-04 §7.1 Relying Party Configuration), TrustAnchor,
//! which verify_certificate_chain takes as the trust of a path's last certificate, and the TrustStore
//! interface the path builder asks.

use std::sync::Arc;

use super::cert_errors::CertErrors;
use super::cert_issuer_source::CertIssuerSource;
use super::merkle_tree::{Subtree, TreeHash};
use super::parse_certificate::ParseCertificateOptions;
use super::parsed_certificate::ParsedCertificate;
use super::signature_algorithm::SignatureAlgorithm;
use super::string_util::split_string;
use crate::ssl::bytestring::{
    CBS_ASN1_BITSTRING, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_GENERALIZEDTIME,
    CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, CBS_ASN1_SET, CBS_ASN1_UTF8STRING, Cbb, Cbs,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CertificateTrustType {
    /// Explicitly blocked.
    Distrusted,
    /// Unknown: inherits trust from its issuer.
    #[default]
    Unspecified,
    /// A trust anchor as RFC 5280 defines one.
    TrustedAnchor,
    /// A trust anchor or a trusted leaf, depending on context.
    TrustedAnchorOrLeaf,
    /// A directly trusted leaf.
    TrustedLeaf,
}

const UNSPECIFIED_STR: &str = "UNSPECIFIED";
const DISTRUSTED_STR: &str = "DISTRUSTED";
const TRUSTED_ANCHOR_STR: &str = "TRUSTED_ANCHOR";
const TRUSTED_ANCHOR_OR_LEAF_STR: &str = "TRUSTED_ANCHOR_OR_LEAF";
const TRUSTED_LEAF_STR: &str = "TRUSTED_LEAF";

const ENFORCE_ANCHOR_EXPIRY: &str = "enforce_anchor_expiry";
const ENFORCE_ANCHOR_CONSTRAINTS: &str = "enforce_anchor_constraints";
const REQUIRE_ANCHOR_BASIC_CONSTRAINTS: &str = "require_anchor_basic_constraints";
const REQUIRE_LEAF_SELFSIGNED: &str = "require_leaf_selfsigned";

/// CertificateTrust: the level of trust in a certificate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CertificateTrust {
    pub r#type: CertificateTrustType,
    /// The extra checks on a trust anchor; without them only its name and SPKI mean anything.
    pub enforce_anchor_expiry: bool,
    pub enforce_anchor_constraints: bool,
    /// An X.509v3 anchor must carry basicConstraints; effective only with enforce_anchor_constraints, which also
    /// requires CA=true. v1 and v2 anchors cannot carry it and are unaffected.
    pub require_anchor_basic_constraints: bool,
    /// A trusted leaf must be self-signed.
    pub require_leaf_selfsigned: bool,
}

impl CertificateTrust {
    const fn of_type(r#type: CertificateTrustType) -> Self {
        Self {
            r#type,
            enforce_anchor_expiry: false,
            enforce_anchor_constraints: false,
            require_anchor_basic_constraints: false,
            require_leaf_selfsigned: false,
        }
    }

    pub const fn for_trust_anchor() -> Self {
        Self::of_type(CertificateTrustType::TrustedAnchor)
    }

    pub const fn for_trust_anchor_or_leaf() -> Self {
        Self::of_type(CertificateTrustType::TrustedAnchorOrLeaf)
    }

    pub const fn for_trusted_leaf() -> Self {
        Self::of_type(CertificateTrustType::TrustedLeaf)
    }

    pub const fn for_unspecified() -> Self {
        Self::of_type(CertificateTrustType::Unspecified)
    }

    pub const fn for_distrusted() -> Self {
        Self::of_type(CertificateTrustType::Distrusted)
    }

    pub const fn with_enforce_anchor_expiry(self, value: bool) -> Self {
        Self {
            enforce_anchor_expiry: value,
            ..self
        }
    }

    pub const fn with_enforce_anchor_constraints(self, value: bool) -> Self {
        Self {
            enforce_anchor_constraints: value,
            ..self
        }
    }

    pub const fn with_require_anchor_basic_constraints(self, value: bool) -> Self {
        Self {
            require_anchor_basic_constraints: value,
            ..self
        }
    }

    pub const fn with_require_leaf_self_signed(self, value: bool) -> Self {
        Self {
            require_leaf_selfsigned: value,
            ..self
        }
    }

    pub const fn is_trust_anchor(&self) -> bool {
        matches!(
            self.r#type,
            CertificateTrustType::TrustedAnchor | CertificateTrustType::TrustedAnchorOrLeaf
        )
    }

    pub const fn is_trust_leaf(&self) -> bool {
        matches!(
            self.r#type,
            CertificateTrustType::TrustedLeaf | CertificateTrustType::TrustedAnchorOrLeaf
        )
    }

    pub const fn is_distrusted(&self) -> bool {
        matches!(self.r#type, CertificateTrustType::Distrusted)
    }

    pub const fn has_unspecified_trust(&self) -> bool {
        matches!(self.r#type, CertificateTrustType::Unspecified)
    }

    /// ToDebugString: the type's name, then "+flag" for each flag set, in declaration order.
    pub fn to_debug_string(&self) -> String {
        let mut result = match self.r#type {
            CertificateTrustType::Unspecified => UNSPECIFIED_STR,
            CertificateTrustType::Distrusted => DISTRUSTED_STR,
            CertificateTrustType::TrustedAnchor => TRUSTED_ANCHOR_STR,
            CertificateTrustType::TrustedAnchorOrLeaf => TRUSTED_ANCHOR_OR_LEAF_STR,
            CertificateTrustType::TrustedLeaf => TRUSTED_LEAF_STR,
        }
        .to_string();
        for (set, name) in [
            (self.enforce_anchor_expiry, ENFORCE_ANCHOR_EXPIRY),
            (self.enforce_anchor_constraints, ENFORCE_ANCHOR_CONSTRAINTS),
            (
                self.require_anchor_basic_constraints,
                REQUIRE_ANCHOR_BASIC_CONSTRAINTS,
            ),
            (self.require_leaf_selfsigned, REQUIRE_LEAF_SELFSIGNED),
        ] {
            if set {
                result.push('+');
                result += name;
            }
        }
        result
    }

    /// FromDebugString: the inverse of to_debug_string, names compared ASCII case-insensitively and flags in
    /// any order; None for an empty string or an unknown name.
    pub fn from_debug_string(trust_string: &str) -> Option<Self> {
        let split = split_string(trust_string, '+');
        let (first, flags) = split.split_first()?;
        let mut trust = [
            (UNSPECIFIED_STR, Self::for_unspecified()),
            (DISTRUSTED_STR, Self::for_distrusted()),
            (TRUSTED_ANCHOR_STR, Self::for_trust_anchor()),
            (TRUSTED_ANCHOR_OR_LEAF_STR, Self::for_trust_anchor_or_leaf()),
            (TRUSTED_LEAF_STR, Self::for_trusted_leaf()),
        ]
        .into_iter()
        .find(|(name, _)| first.eq_ignore_ascii_case(name))?
        .1;
        for flag in flags {
            trust = if flag.eq_ignore_ascii_case(ENFORCE_ANCHOR_EXPIRY) {
                trust.with_enforce_anchor_expiry(true)
            } else if flag.eq_ignore_ascii_case(ENFORCE_ANCHOR_CONSTRAINTS) {
                trust.with_enforce_anchor_constraints(true)
            } else if flag.eq_ignore_ascii_case(REQUIRE_ANCHOR_BASIC_CONSTRAINTS) {
                trust.with_require_anchor_basic_constraints(true)
            } else if flag.eq_ignore_ascii_case(REQUIRE_LEAF_SELFSIGNED) {
                trust.with_require_leaf_self_signed(true)
            } else {
                return None;
            };
        }
        Some(trust)
    }
}

/// TrustedSubtree: a subtree of a CA's issuance log whose hash the relying party trusts (§7.4 Trusted
/// Subtrees).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrustedSubtree {
    pub range: Subtree,
    pub hash: TreeHash,
}

/// LogTrustedSubtrees: one issuance log's trusted subtrees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogTrustedSubtrees {
    pub log_number: u16,
    pub trusted_subtrees: Vec<TrustedSubtree>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MtcSpecVersion {
    /// draft-ietf-plants-merkle-tree-certs-04.
    Plants04,
}

/// MTCAnchor: a trusted Merkle Tree CA, with its cosigner key and the subtrees trusted per log. It is presented
/// to the path builder as a synthetic certificate named after the CA.
pub struct MtcAnchor {
    ca_id: Vec<u8>,
    ca_signature_algorithm: SignatureAlgorithm,
    ca_key: Vec<u8>,
    synthetic_cert: Option<Arc<ParsedCertificate>>,
    trusted_subtrees: Vec<LogTrustedSubtrees>,
}

impl MtcAnchor {
    /// An anchor of spec version Plants04 for the CA whose ID has the RELATIVE-OID contents `ca_id`, cosigning
    /// with `ca_key`, a DER SubjectPublicKeyInfo, under `ca_signature_algorithm`. `log_trusted_subtrees` is
    /// sorted by log number and each log's subtrees by range, which is_valid checks, since a caller's inputs
    /// may break it.
    pub fn new(
        ca_id: &[u8],
        ca_signature_algorithm: SignatureAlgorithm,
        ca_key: Vec<u8>,
        log_trusted_subtrees: Vec<LogTrustedSubtrees>,
    ) -> Self {
        Self {
            ca_id: ca_id.to_vec(),
            ca_signature_algorithm,
            ca_key,
            synthetic_cert: create_synthetic_cert(ca_id),
            trusted_subtrees: log_trusted_subtrees,
        }
    }

    /// IsValid: the CA ID made a certificate, log numbers are positive and strictly increasing, and each log's
    /// subtrees are valid and in order.
    pub fn is_valid(&self) -> bool {
        if self.synthetic_cert.is_none() {
            return false;
        }
        let mut min_log_number = 0;
        for log in &self.trusted_subtrees {
            if log.log_number <= min_log_number {
                return false;
            }
            min_log_number = log.log_number;
            let mut min_subtree = Subtree::default();
            for subtree in &log.trusted_subtrees {
                if !subtree.range.is_valid() || subtree.range < min_subtree {
                    return false;
                }
                min_subtree = subtree.range;
            }
        }
        true
    }

    pub fn spec_version(&self) -> MtcSpecVersion {
        MtcSpecVersion::Plants04
    }

    pub fn ca_id(&self) -> &[u8] {
        &self.ca_id
    }

    pub fn ca_signature_algorithm(&self) -> SignatureAlgorithm {
        self.ca_signature_algorithm
    }

    pub fn ca_key(&self) -> &[u8] {
        &self.ca_key
    }

    /// NormalizedSubject: the synthetic certificate's; only a valid anchor has one.
    pub fn normalized_subject(&self) -> &[u8] {
        self.synthetic_cert
            .as_ref()
            .expect("only an anchor whose is_valid holds is asked for its subject")
            .normalized_subject()
    }

    /// CertTrust: an MTC anchor is a trust anchor with no extra checks.
    pub fn cert_trust(&self) -> CertificateTrust {
        CertificateTrust::for_trust_anchor()
    }

    /// AsCert: the synthetic certificate, None when the CA ID made none.
    pub fn as_cert(&self) -> Option<&Arc<ParsedCertificate>> {
        self.synthetic_cert.as_ref()
    }

    /// SubtreeHash: the trusted hash of exactly `target_range` in log `log_number`.
    pub fn subtree_hash(&self, log_number: u16, target_range: Subtree) -> Option<&TreeHash> {
        let subtrees = &self
            .trusted_subtrees
            .iter()
            .find(|log| log.log_number == log_number)?
            .trusted_subtrees;
        let i = subtrees.partition_point(|subtree| subtree.range < target_range);
        subtrees
            .get(i)
            .filter(|subtree| subtree.range == target_range)
            .map(|subtree| &subtree.hash)
    }

    /// TrustedSubtreesDebugString: per log, its number and the span from its first subtree's start to its last
    /// one's end.
    pub fn trusted_subtrees_debug_string(&self) -> String {
        if self.trusted_subtrees.is_empty() {
            return "none".to_string();
        }
        let mut result = String::new();
        for log in &self.trusted_subtrees {
            if !result.is_empty() {
                result += ", ";
            }
            result += &format!("log {}:", log.log_number);
            match (log.trusted_subtrees.first(), log.trusted_subtrees.last()) {
                (Some(first), Some(last)) => {
                    result += &format!(
                        "{} subtrees({}..{})",
                        log.trusted_subtrees.len(),
                        first.range.start,
                        last.range.end
                    );
                }
                _ => result += "empty",
            }
        }
        result
    }
}

/// CreateSyntheticCert: a v3 certificate whose subject is the one attribute §5.1's early experimentation
/// names, 1.3.6.1.4.1.44363.47.1 with the CA ID's dotted text as a UTF8String, and whose other fields are
/// empty or fixed. None when the CA ID is not a RELATIVE-OID.
fn create_synthetic_cert(ca_id: &[u8]) -> Option<Arc<ParsedCertificate>> {
    const TAI_ATTR_OID: &[u8] = &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0xda, 0x4b, 0x2f, 0x01];
    let ca_id_text = Cbs::new(ca_id).asn1_relative_oid_to_text()?;
    let mut cbb = Cbb::new();
    // BoringSSL BSSL_CHECKs each of these writes: the one variable part is the CA's ID, configuration.
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |cert| {
        cert.add_asn1(CBS_ASN1_SEQUENCE, |tbs_cert| {
            // version v3, whose enum value is 2.
            tbs_cert.add_asn1(
                CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED,
                |version| {
                    version.add_asn1_uint64(2);
                },
            )?;
            // serialNumber, signature and issuer.
            tbs_cert.add_asn1_uint64(0);
            tbs_cert.add_asn1(CBS_ASN1_SEQUENCE, |_| {})?;
            tbs_cert.add_asn1(CBS_ASN1_SEQUENCE, |_| {})?;
            tbs_cert.add_asn1(CBS_ASN1_SEQUENCE, |validity| {
                validity.add_asn1(CBS_ASN1_GENERALIZEDTIME, |t| {
                    t.add_bytes(b"00000101000000Z")
                })?;
                validity.add_asn1(CBS_ASN1_GENERALIZEDTIME, |t| {
                    t.add_bytes(b"99991231235960Z")
                })
            })?;
            tbs_cert.add_asn1(CBS_ASN1_SEQUENCE, |subject_seq| {
                subject_seq.add_asn1(CBS_ASN1_SET, |subject_set| {
                    subject_set.add_asn1(CBS_ASN1_SEQUENCE, |subject_log| {
                        subject_log.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(TAI_ATTR_OID))?;
                        subject_log
                            .add_asn1(CBS_ASN1_UTF8STRING, |v| v.add_bytes(ca_id_text.as_bytes()))
                    })
                })
            })?;
            // subjectPublicKeyInfo.
            tbs_cert.add_asn1(CBS_ASN1_SEQUENCE, |_| {})
        })?;
        // signatureAlgorithm, and a signature of no bits.
        cert.add_asn1(CBS_ASN1_SEQUENCE, |_| {})?;
        cert.add_asn1(CBS_ASN1_BITSTRING, |signature| signature.add_u8(0))
    })
    .expect("a CA ID's certificate fits ASN.1's four-octet lengths");
    ParsedCertificate::create(
        Arc::from(cbb.into_bytes()),
        &ParseCertificateOptions::default(),
        &mut CertErrors::new(),
    )
}

/// TrustAnchor: how a path's last certificate is trusted, with the MTC anchor it stands for, if any.
#[derive(Clone, Default)]
pub struct TrustAnchor {
    trust: CertificateTrust,
    mtc_anchor: Option<Arc<MtcAnchor>>,
}

impl TrustAnchor {
    pub fn new(trust: CertificateTrust) -> Self {
        Self {
            trust,
            mtc_anchor: None,
        }
    }

    pub fn with_mtc_anchor(trust: CertificateTrust, mtc_anchor: Arc<MtcAnchor>) -> Self {
        Self {
            trust,
            mtc_anchor: Some(mtc_anchor),
        }
    }

    /// OverrideCertTrust: the path builder's alone to call.
    pub fn override_cert_trust(&mut self, new_trust: CertificateTrust) {
        self.trust = new_trust;
    }

    pub fn cert_trust(&self) -> CertificateTrust {
        self.trust
    }

    pub fn mtc_anchor(&self) -> Option<&Arc<MtcAnchor>> {
        self.mtc_anchor.as_ref()
    }
}

/// TrustStore: a CertIssuerSource that also answers how a certificate is trusted. Its async_get_issuers_of
/// answers None, which BoringSSL makes `final` and the path builder asserts.
pub trait TrustStore: CertIssuerSource {
    /// GetTrust.
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust;

    /// GetTrustedMTCIssuerOf: the MTC anchor that issued `cert`, if the store holds one.
    fn get_trusted_mtc_issuer_of(&mut self, _cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        None
    }
}

/// trust_store.cc has no unittest at b780f192: trust_store_in_memory's and trust_store_collection's unittests
/// compare ToDebugString results, nothing in pki/ calls FromDebugString, and MTCAnchor is exercised by
/// path_builder_unittest's PathBuilderMTCPlants04Test. These tests are this port's own.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

    #[test]
    fn debug_string_round_trips() {
        let types = [
            (CertificateTrust::for_unspecified(), "UNSPECIFIED"),
            (CertificateTrust::for_distrusted(), "DISTRUSTED"),
            (CertificateTrust::for_trust_anchor(), "TRUSTED_ANCHOR"),
            (
                CertificateTrust::for_trust_anchor_or_leaf(),
                "TRUSTED_ANCHOR_OR_LEAF",
            ),
            (CertificateTrust::for_trusted_leaf(), "TRUSTED_LEAF"),
        ];
        for (trust, name) in types {
            for flags in 0..16 {
                let trust = trust
                    .with_enforce_anchor_expiry(flags & 1 != 0)
                    .with_enforce_anchor_constraints(flags & 2 != 0)
                    .with_require_anchor_basic_constraints(flags & 4 != 0)
                    .with_require_leaf_self_signed(flags & 8 != 0);
                let s = trust.to_debug_string();
                assert!(s.starts_with(name), "{s}");
                assert_eq!(
                    s.matches('+').count(),
                    (flags as u32).count_ones() as usize,
                    "{s}"
                );
                assert_eq!(CertificateTrust::from_debug_string(&s), Some(trust), "{s}");
                assert_eq!(
                    CertificateTrust::from_debug_string(&s.to_lowercase()),
                    Some(trust),
                    "{s}"
                );
            }
        }
        assert_eq!(
            CertificateTrust::for_trust_anchor()
                .with_enforce_anchor_expiry(true)
                .with_require_leaf_self_signed(true)
                .to_debug_string(),
            "TRUSTED_ANCHOR+enforce_anchor_expiry+require_leaf_selfsigned"
        );
        assert_eq!(
            CertificateTrust::from_debug_string(
                "trusted_anchor+require_leaf_selfsigned+enforce_anchor_expiry"
            ),
            Some(
                CertificateTrust::for_trust_anchor()
                    .with_enforce_anchor_expiry(true)
                    .with_require_leaf_self_signed(true)
            )
        );
    }

    #[test]
    fn from_debug_string_refuses() {
        for s in [
            "",
            "+",
            "TRUSTED",
            "TRUSTED_ANCHOR+",
            "TRUSTED_ANCHOR+enforce_anchor",
            "+enforce_anchor_expiry",
            "TRUSTED_ANCHOR enforce_anchor_expiry",
        ] {
            assert_eq!(CertificateTrust::from_debug_string(s), None, "{s:?}");
        }
    }

    #[test]
    fn predicates() {
        let rows = [
            (
                CertificateTrust::for_distrusted(),
                [false, false, true, false],
            ),
            (
                CertificateTrust::for_unspecified(),
                [false, false, false, true],
            ),
            (
                CertificateTrust::for_trust_anchor(),
                [true, false, false, false],
            ),
            (
                CertificateTrust::for_trust_anchor_or_leaf(),
                [true, true, false, false],
            ),
            (
                CertificateTrust::for_trusted_leaf(),
                [false, true, false, false],
            ),
        ];
        for (trust, expected) in rows {
            assert_eq!(
                [
                    trust.is_trust_anchor(),
                    trust.is_trust_leaf(),
                    trust.is_distrusted(),
                    trust.has_unspecified_trust()
                ],
                expected,
                "{trust:?}"
            );
        }
        assert_eq!(
            CertificateTrust::default(),
            CertificateTrust::for_unspecified()
        );
    }

    /// PathBuilderMTCPlants04Test's CA ID, 32473.1.
    const CA_ID: &[u8] = &[0x81, 0xfd, 0x59, 0x01];

    fn subtree(start: u64, end: u64, fill: u8) -> TrustedSubtree {
        TrustedSubtree {
            range: Subtree { start, end },
            hash: [fill; 32],
        }
    }

    fn log(log_number: u16, trusted_subtrees: Vec<TrustedSubtree>) -> LogTrustedSubtrees {
        LogTrustedSubtrees {
            log_number,
            trusted_subtrees,
        }
    }

    /// The synthetic certificate is named as an MTC's issuer is: its normalized subject is the normalized
    /// issuer of path_builder_unittest/mtc_plants04/mtc-leaf.pem, which TrustStoreInMemory matches on.
    #[test]
    fn mtc_anchor_names_its_certificates_issuer() {
        let anchor = MtcAnchor::new(CA_ID, SignatureAlgorithm::Mldsa44, Vec::new(), Vec::new());
        assert!(anchor.is_valid());
        assert_eq!(anchor.spec_version(), MtcSpecVersion::Plants04);
        assert_eq!(anchor.cert_trust(), CertificateTrust::for_trust_anchor());
        let cert = anchor.as_cert().expect("a synthetic certificate");
        assert_eq!(cert.normalized_subject(), anchor.normalized_subject());
        assert!(cert.signature_algorithm().is_none());

        let blocks = read_test_data_from_pem_file(
            "testdata/path_builder_unittest/mtc_plants04/mtc-leaf.pem",
            &[required("CERTIFICATE")],
        );
        let leaf = ParsedCertificate::create(
            Arc::from(blocks["CERTIFICATE"].as_slice()),
            &ParseCertificateOptions::default(),
            &mut CertErrors::new(),
        )
        .expect("mtc-leaf.pem parses");
        assert_eq!(leaf.normalized_issuer(), anchor.normalized_subject());

        let other = MtcAnchor::new(
            &[0x81, 0xfd, 0x59, 0x02],
            SignatureAlgorithm::Mldsa44,
            Vec::new(),
            Vec::new(),
        );
        assert_ne!(leaf.normalized_issuer(), other.normalized_subject());
    }

    #[test]
    fn mtc_anchor_validity() {
        let valid = |subtrees: Vec<LogTrustedSubtrees>| {
            MtcAnchor::new(CA_ID, SignatureAlgorithm::Mldsa44, Vec::new(), subtrees).is_valid()
        };
        assert!(valid(vec![log(1, vec![subtree(0, 10, 1)])]));
        assert!(valid(vec![
            log(1, vec![subtree(0, 8, 1), subtree(8, 10, 2)]),
            log(3, vec![])
        ]));
        assert!(valid(vec![log(
            1,
            vec![subtree(0, 8, 1), subtree(0, 8, 2)]
        )]));
        assert!(!valid(vec![log(0, vec![])]));
        assert!(!valid(vec![log(2, vec![]), log(1, vec![])]));
        assert!(!valid(vec![log(2, vec![]), log(2, vec![])]));
        assert!(!valid(vec![log(
            1,
            vec![subtree(8, 10, 1), subtree(0, 8, 2)]
        )]));
        assert!(!valid(vec![log(1, vec![subtree(4, 9, 1)])]));
        let not_an_id = MtcAnchor::new(
            &[0x80, 0x01],
            SignatureAlgorithm::Mldsa44,
            Vec::new(),
            Vec::new(),
        );
        assert!(!not_an_id.is_valid());
        assert!(not_an_id.as_cert().is_none());
        assert!(
            !MtcAnchor::new(&[], SignatureAlgorithm::Mldsa44, Vec::new(), Vec::new()).is_valid()
        );
    }

    #[test]
    fn mtc_anchor_subtree_hash() {
        let anchor = MtcAnchor::new(
            CA_ID,
            SignatureAlgorithm::Mldsa44,
            Vec::new(),
            vec![
                log(
                    1,
                    vec![subtree(0, 8, 1), subtree(8, 10, 2), subtree(16, 32, 3)],
                ),
                log(4, vec![subtree(0, 10, 4)]),
            ],
        );
        assert!(anchor.is_valid());
        let range = |start, end| Subtree { start, end };
        assert_eq!(anchor.subtree_hash(1, range(0, 8)), Some(&[1; 32]));
        assert_eq!(anchor.subtree_hash(1, range(8, 10)), Some(&[2; 32]));
        assert_eq!(anchor.subtree_hash(1, range(16, 32)), Some(&[3; 32]));
        assert_eq!(anchor.subtree_hash(4, range(0, 10)), Some(&[4; 32]));
        assert_eq!(anchor.subtree_hash(1, range(0, 10)), None);
        assert_eq!(anchor.subtree_hash(1, range(8, 9)), None);
        assert_eq!(anchor.subtree_hash(1, range(32, 64)), None);
        assert_eq!(anchor.subtree_hash(2, range(0, 8)), None);
        assert_eq!(
            anchor.trusted_subtrees_debug_string(),
            "log 1:3 subtrees(0..32), log 4:1 subtrees(0..10)"
        );
        let anchor = MtcAnchor::new(
            CA_ID,
            SignatureAlgorithm::Mldsa44,
            Vec::new(),
            vec![log(2, vec![])],
        );
        assert_eq!(anchor.trusted_subtrees_debug_string(), "log 2:empty");
        let anchor = MtcAnchor::new(CA_ID, SignatureAlgorithm::Mldsa44, Vec::new(), Vec::new());
        assert_eq!(anchor.trusted_subtrees_debug_string(), "none");
    }

    #[test]
    fn trust_anchor() {
        let anchor = TrustAnchor::default();
        assert!(anchor.cert_trust().has_unspecified_trust());
        assert!(anchor.mtc_anchor().is_none());
        let mut anchor = TrustAnchor::new(CertificateTrust::for_trust_anchor());
        assert!(anchor.cert_trust().is_trust_anchor());
        anchor.override_cert_trust(CertificateTrust::for_distrusted());
        assert!(anchor.cert_trust().is_distrusted());
        let mtc = Arc::new(MtcAnchor::new(
            CA_ID,
            SignatureAlgorithm::Mldsa44,
            Vec::new(),
            Vec::new(),
        ));
        let anchor = TrustAnchor::with_mtc_anchor(mtc.cert_trust(), mtc.clone());
        assert!(Arc::ptr_eq(
            anchor.mtc_anchor().expect("an MTC anchor"),
            &mtc
        ));
    }
}
