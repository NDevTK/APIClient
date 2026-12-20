//! The platform trust snapshot: what a sandboxed reader read from the OS's trust store, the input
//! PlatformTrustStore answers from (docs/net-stack-platform-trust-design.md §2.1), and its bytes. A snapshot is
//! host state a send verifies under, so it is named by the SHA-256 of its bytes, and the bytes are canonical: one
//! snapshot has one encoding, and the parse refuses every other byte string.
//!
//! The bytes are the magic `ACPT`, the version as a u16, the name match's byte, then each record as its trust
//! type's byte, its flags' byte, its issuer byte (0 or 1) and its DER as a u64 length and the bytes. Integers are
//! little-endian, as the network process protocol's are. The parse checks the framing and the tags; the DER is
//! parsed only by PlatformTrustStore, so the zone can name a snapshot without decoding a certificate.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::pki::trust_store::{CertificateTrust, CertificateTrustType};

const MAGIC: &[u8; 4] = b"ACPT";
pub const VERSION: u16 = 1;

/// How the platform's store finds the certificates whose subject is a certificate's issuer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssuerNameMatch {
    /// The issuer TLV and the subject TLV are the same bytes: TrustStoreNSS hands the raw issuer to
    /// CERT_CreateSubjectCertList, and TrustStoreWin to CertFindCertificateInStore's CERT_FIND_SUBJECT_NAME.
    Exact,
    /// The normalized names are equal: TrustStoreMac's domain caches and keychain intermediates are each a
    /// CertIssuerSourceStatic.
    Normalized,
}

/// One certificate of the platform's store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformTrustRecord {
    pub der: Arc<[u8]>,
    /// GetTrust's answer: Unspecified for a certificate the store holds only as an issuer.
    pub trust: CertificateTrust,
    /// Whether SyncGetIssuersOf returns it. Windows' Disallowed and TrustedPeople stores are not searched for
    /// issuers, and TrustStoreNSS drops a candidate that its strict-serial ParsedCertificate::Create rejects.
    pub issuer: bool,
}

/// Why a snapshot is refused. A snapshot comes from a sandboxed reader, so it is input; one the reader could not
/// have read from any OS store is refused whole. A variant holding an index names the offending record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformTrustSnapshotError {
    /// The bytes do not start with the magic and this version.
    BadHeader,
    /// The bytes end inside the header or a record.
    Truncated,
    /// The name match's byte is no IssuerNameMatch.
    UnknownNameMatch,
    /// The record's trust type, flags or issuer byte is not one this format defines, or a flag is set that its
    /// trust type does not read: an anchor's checks on a type that is no anchor, a leaf's on one that is no leaf.
    BadTrust(usize),
    /// An earlier record holds the same certificate: GetTrust has one answer per DER.
    DuplicateCertificate(usize),
    /// The record neither carries trust nor is an issuer, so it changes no answer.
    IneffectiveRecord(usize),
    /// The certificate does not parse under DefaultParseCertificateOptions, the most lenient options the
    /// verifier parses with, so no certificate the verifier holds can be it.
    UnparsableCertificate(usize),
}

/// What a platform reader read: each certificate once, ordered as the platform's SyncGetIssuersOf returns the
/// certificates of one subject. Every snapshot held is one `new` accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformTrustSnapshot {
    issuer_name_match: IssuerNameMatch,
    records: Vec<PlatformTrustRecord>,
}

const FLAG_ENFORCE_ANCHOR_EXPIRY: u8 = 1;
const FLAG_ENFORCE_ANCHOR_CONSTRAINTS: u8 = 2;
const FLAG_REQUIRE_ANCHOR_BASIC_CONSTRAINTS: u8 = 4;
const FLAG_REQUIRE_LEAF_SELFSIGNED: u8 = 8;
const ANCHOR_FLAGS: u8 = FLAG_ENFORCE_ANCHOR_EXPIRY
    | FLAG_ENFORCE_ANCHOR_CONSTRAINTS
    | FLAG_REQUIRE_ANCHOR_BASIC_CONSTRAINTS;

/// The trust types in CertificateTrustType's declaration order, which is their byte.
const TRUST_TYPES: [CertificateTrustType; 5] = [
    CertificateTrustType::Distrusted,
    CertificateTrustType::Unspecified,
    CertificateTrustType::TrustedAnchor,
    CertificateTrustType::TrustedAnchorOrLeaf,
    CertificateTrustType::TrustedLeaf,
];

fn trust_type_byte(trust_type: CertificateTrustType) -> u8 {
    TRUST_TYPES
        .iter()
        .position(|t| *t == trust_type)
        .expect("TRUST_TYPES lists every CertificateTrustType") as u8
}

fn flags_byte(trust: &CertificateTrust) -> u8 {
    [
        (trust.enforce_anchor_expiry, FLAG_ENFORCE_ANCHOR_EXPIRY),
        (
            trust.enforce_anchor_constraints,
            FLAG_ENFORCE_ANCHOR_CONSTRAINTS,
        ),
        (
            trust.require_anchor_basic_constraints,
            FLAG_REQUIRE_ANCHOR_BASIC_CONSTRAINTS,
        ),
        (trust.require_leaf_selfsigned, FLAG_REQUIRE_LEAF_SELFSIGNED),
    ]
    .into_iter()
    .filter(|(set, _)| *set)
    .fold(0, |byte, (_, flag)| byte | flag)
}

/// The flags `trust`'s type reads: an anchor's checks only on an anchor type, a leaf's only on a leaf type.
fn flags_readable(trust: &CertificateTrust) -> u8 {
    let mut readable = 0;
    if trust.is_trust_anchor() {
        readable |= ANCHOR_FLAGS;
    }
    if trust.is_trust_leaf() {
        readable |= FLAG_REQUIRE_LEAF_SELFSIGNED;
    }
    readable
}

impl PlatformTrustSnapshot {
    /// A snapshot of `records`, or the first reason no OS store could have produced them. The certificates are
    /// not parsed here; PlatformTrustStore::new parses them.
    pub fn new(
        issuer_name_match: IssuerNameMatch,
        records: Vec<PlatformTrustRecord>,
    ) -> Result<Self, PlatformTrustSnapshotError> {
        let mut seen = BTreeSet::new();
        for (index, record) in records.iter().enumerate() {
            if flags_byte(&record.trust) & !flags_readable(&record.trust) != 0 {
                return Err(PlatformTrustSnapshotError::BadTrust(index));
            }
            if record.trust.has_unspecified_trust() && !record.issuer {
                return Err(PlatformTrustSnapshotError::IneffectiveRecord(index));
            }
            if !seen.insert(&record.der[..]) {
                return Err(PlatformTrustSnapshotError::DuplicateCertificate(index));
            }
        }
        Ok(Self {
            issuer_name_match,
            records,
        })
    }

    /// The snapshot of a platform whose person added nothing; with no records the name match decides nothing.
    pub fn empty() -> Self {
        Self {
            issuer_name_match: IssuerNameMatch::Exact,
            records: Vec::new(),
        }
    }

    pub fn issuer_name_match(&self) -> IssuerNameMatch {
        self.issuer_name_match
    }

    pub fn records(&self) -> &[PlatformTrustRecord] {
        &self.records
    }

    /// The snapshot's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.push(match self.issuer_name_match {
            IssuerNameMatch::Exact => 0,
            IssuerNameMatch::Normalized => 1,
        });
        for record in &self.records {
            out.push(trust_type_byte(record.trust.r#type));
            out.push(flags_byte(&record.trust));
            out.push(u8::from(record.issuer));
            out.extend_from_slice(&(record.der.len() as u64).to_le_bytes());
            out.extend_from_slice(&record.der);
        }
        out
    }

    /// The snapshot `bytes` encode, or why they encode none; `to_bytes` of the result is `bytes`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PlatformTrustSnapshotError> {
        let mut reader = Reader(bytes);
        if reader.take(MAGIC.len()).ok() != Some(&MAGIC[..])
            || reader.take(2).ok() != Some(&VERSION.to_le_bytes()[..])
        {
            return Err(PlatformTrustSnapshotError::BadHeader);
        }
        let issuer_name_match = match reader.byte()? {
            0 => IssuerNameMatch::Exact,
            1 => IssuerNameMatch::Normalized,
            _ => return Err(PlatformTrustSnapshotError::UnknownNameMatch),
        };
        let mut records = Vec::new();
        while !reader.0.is_empty() {
            let index = records.len();
            let (trust_type, flags, issuer) = (reader.byte()?, reader.byte()?, reader.byte()?);
            let length = u64::from_le_bytes(
                reader
                    .take(8)?
                    .try_into()
                    .expect("take answers the length it was asked"),
            );
            let der = reader.take(
                usize::try_from(length).map_err(|_| PlatformTrustSnapshotError::Truncated)?,
            )?;
            let trust_type = *TRUST_TYPES
                .get(usize::from(trust_type))
                .ok_or(PlatformTrustSnapshotError::BadTrust(index))?;
            if flags & !(ANCHOR_FLAGS | FLAG_REQUIRE_LEAF_SELFSIGNED) != 0 || issuer > 1 {
                return Err(PlatformTrustSnapshotError::BadTrust(index));
            }
            records.push(PlatformTrustRecord {
                der: Arc::from(der),
                trust: CertificateTrust {
                    r#type: trust_type,
                    enforce_anchor_expiry: flags & FLAG_ENFORCE_ANCHOR_EXPIRY != 0,
                    enforce_anchor_constraints: flags & FLAG_ENFORCE_ANCHOR_CONSTRAINTS != 0,
                    require_anchor_basic_constraints: flags & FLAG_REQUIRE_ANCHOR_BASIC_CONSTRAINTS
                        != 0,
                    require_leaf_selfsigned: flags & FLAG_REQUIRE_LEAF_SELFSIGNED != 0,
                },
                issuer: issuer == 1,
            });
        }
        Self::new(issuer_name_match, records)
    }

    /// The snapshot's name: the SHA-256 of its bytes.
    pub fn digest(&self) -> [u8; 32] {
        sha256(&self.to_bytes())
    }
}

/// The unread rest of a snapshot's bytes.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], PlatformTrustSnapshotError> {
        if self.0.len() < n {
            return Err(PlatformTrustSnapshotError::Truncated);
        }
        let (taken, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, PlatformTrustSnapshotError> {
        Ok(self.take(1)?[0])
    }
}

/// This port's own: the format's bytes, its canonical round trip, and each refusal. The DER here is opaque bytes,
/// since a snapshot is framed and named without parsing a certificate.
#[cfg(test)]
mod tests {
    use super::*;

    fn record(der: &[u8], trust: CertificateTrust, issuer: bool) -> PlatformTrustRecord {
        PlatformTrustRecord {
            der: Arc::from(der),
            trust,
            issuer,
        }
    }

    /// One record of each trust Chrome 155's platform stores write.
    fn every_platform_trust() -> Vec<PlatformTrustRecord> {
        let anchor = CertificateTrust::for_trust_anchor()
            .with_enforce_anchor_constraints(true)
            .with_enforce_anchor_expiry(true);
        vec![
            // TrustStoreNSS: a CA, a peer, both, a distrust, a certificate without SSL trust.
            record(b"nss ca", anchor, true),
            record(b"nss peer", CertificateTrust::for_trusted_leaf(), true),
            record(
                b"nss both",
                CertificateTrust::for_trust_anchor_or_leaf()
                    .with_enforce_anchor_constraints(true)
                    .with_enforce_anchor_expiry(true),
                true,
            ),
            record(b"nss p", CertificateTrust::for_distrusted(), true),
            record(b"nss none", CertificateTrust::for_unspecified(), true),
            // TrustStoreWin's ROOT and TrustedPeople trust, and a Disallowed certificate, which is no issuer.
            record(
                b"win root",
                CertificateTrust::for_trust_anchor_or_leaf()
                    .with_enforce_anchor_expiry(true)
                    .with_enforce_anchor_constraints(true)
                    .with_require_leaf_self_signed(true),
                true,
            ),
            record(
                b"win people",
                CertificateTrust::for_trusted_leaf().with_require_leaf_self_signed(true),
                false,
            ),
            record(b"win disallowed", CertificateTrust::for_distrusted(), false),
            // TrustStoreMac's TRUSTED.
            record(
                b"mac trusted",
                CertificateTrust::for_trust_anchor_or_leaf()
                    .with_enforce_anchor_expiry(true)
                    .with_enforce_anchor_constraints(true)
                    .with_require_anchor_basic_constraints(true),
                true,
            ),
        ]
    }

    #[test]
    fn bytes_are_the_documented_format() {
        assert_eq!(
            PlatformTrustSnapshot::empty().to_bytes(),
            b"ACPT\x01\x00\x00"
        );
        let snapshot = PlatformTrustSnapshot::new(
            IssuerNameMatch::Normalized,
            vec![record(
                b"der",
                CertificateTrust::for_trust_anchor_or_leaf()
                    .with_enforce_anchor_expiry(true)
                    .with_require_leaf_self_signed(true),
                true,
            )],
        )
        .expect("a well-formed snapshot");
        assert_eq!(
            snapshot.to_bytes(),
            b"ACPT\x01\x00\x01\x03\x09\x01\x03\x00\x00\x00\x00\x00\x00\x00der"
        );
    }

    #[test]
    fn round_trip_is_canonical_and_named_by_sha256() {
        for issuer_name_match in [IssuerNameMatch::Exact, IssuerNameMatch::Normalized] {
            let snapshot = PlatformTrustSnapshot::new(issuer_name_match, every_platform_trust())
                .expect("a well-formed snapshot");
            let bytes = snapshot.to_bytes();
            let parsed = PlatformTrustSnapshot::from_bytes(&bytes).expect("its own bytes parse");
            assert_eq!(parsed, snapshot);
            assert_eq!(parsed.to_bytes(), bytes);
            let digest: [u8; 32] = sha256(&bytes);
            assert_eq!(snapshot.digest(), digest);
        }
        // One flag apart is another snapshot.
        let mut records = every_platform_trust();
        records[0].trust.enforce_anchor_expiry = false;
        let other =
            PlatformTrustSnapshot::new(IssuerNameMatch::Exact, records).expect("well formed");
        let snapshot = PlatformTrustSnapshot::new(IssuerNameMatch::Exact, every_platform_trust())
            .expect("well formed");
        assert_ne!(other.digest(), snapshot.digest());
    }

    #[test]
    fn records_no_store_could_produce_are_refused() {
        use PlatformTrustSnapshotError::*;
        let new = |records| PlatformTrustSnapshot::new(IssuerNameMatch::Exact, records).err();
        let anchor = CertificateTrust::for_trust_anchor();
        assert_eq!(
            new(vec![
                record(b"a", anchor, true),
                record(b"a", CertificateTrust::for_distrusted(), false),
            ]),
            Some(DuplicateCertificate(1))
        );
        assert_eq!(
            new(vec![record(
                b"a",
                CertificateTrust::for_unspecified(),
                false
            )]),
            Some(IneffectiveRecord(0))
        );
        for meaningless in [
            CertificateTrust::for_distrusted().with_enforce_anchor_expiry(true),
            CertificateTrust::for_unspecified().with_require_leaf_self_signed(true),
            anchor.with_require_leaf_self_signed(true),
            CertificateTrust::for_trusted_leaf().with_enforce_anchor_constraints(true),
            CertificateTrust::for_trusted_leaf().with_require_anchor_basic_constraints(true),
        ] {
            assert_eq!(
                new(vec![
                    record(b"a", anchor, true),
                    record(b"b", meaningless, true)
                ]),
                Some(BadTrust(1)),
                "{}",
                meaningless.to_debug_string()
            );
        }
        assert_eq!(new(Vec::new()), None);
    }

    #[test]
    fn malformed_bytes_are_refused() {
        use PlatformTrustSnapshotError::*;
        let parse = |bytes: &[u8]| PlatformTrustSnapshot::from_bytes(bytes).err();
        // A record of type TrustedAnchor with no flags, an issuer, and the one-byte DER `a`.
        let header = b"ACPT\x01\x00\x00";
        let a = b"\x02\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00a";
        let with = |record: &[u8]| [&header[..], record].concat();
        assert_eq!(parse(&with(a)), None);
        assert_eq!(parse(b"ACPX\x01\x00\x00"), Some(BadHeader));
        assert_eq!(parse(b"ACPT\x02\x00\x00"), Some(BadHeader));
        assert_eq!(parse(b"ACPT\x01"), Some(BadHeader));
        assert_eq!(parse(b"ACPT\x01\x00"), Some(Truncated));
        assert_eq!(parse(b"ACPT\x01\x00\x02"), Some(UnknownNameMatch));
        for cut in 1..a.len() {
            assert_eq!(parse(&with(&a[..cut])), Some(Truncated), "cut at {cut}");
        }
        assert_eq!(
            parse(&with(b"\x02\x00\x01\xff\xff\xff\xff\xff\xff\xff\xffa")),
            Some(Truncated)
        );
        assert_eq!(
            parse(&with(b"\x05\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00a")),
            Some(BadTrust(0))
        );
        assert_eq!(
            parse(&with(b"\x02\x10\x01\x01\x00\x00\x00\x00\x00\x00\x00a")),
            Some(BadTrust(0))
        );
        assert_eq!(
            parse(&with(b"\x02\x08\x01\x01\x00\x00\x00\x00\x00\x00\x00a")),
            Some(BadTrust(0))
        );
        assert_eq!(
            parse(&with(b"\x02\x00\x02\x01\x00\x00\x00\x00\x00\x00\x00a")),
            Some(BadTrust(0))
        );
        assert_eq!(
            parse(&with(&[&a[..], &a[..]].concat())),
            Some(DuplicateCertificate(1))
        );
        assert_eq!(
            parse(&with(b"\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00a")),
            Some(IneffectiveRecord(0))
        );
    }
}
