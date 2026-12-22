//! Chromium net/cert/ct_serialization.cc at 159.0.8154.112: RFC 6962's TLS-encoded Certificate Transparency
//! structures (§3.2 SignedCertificateTimestamp and SignedCertificateTimestampList, §3.4 MerkleTreeLeaf, §3.5
//! TreeHeadSignature), read from what a server sent and written as the data a log's signature covers.
//!
//! An encoder answers None where BoringSSL's CBB_flush fails: a field longer than its length prefix can state.

use super::merkle_tree_leaf::MerkleTreeLeaf;
use super::signed_certificate_timestamp::{
    DigitallySigned, HashAlgorithm, Origin, SCT_VERSION_V1, SignatureAlgorithm,
    SignedCertificateTimestamp, SignedEntryData,
};
use super::signed_tree_head::SignedTreeHead;
use crate::base::time::{Time, TimeDelta};
use crate::ssl::bytestring::{Cbb, CbbResult, Cbs};

/// kLogIdLength: a log ID is a SHA-256.
const LOG_ID_LENGTH: usize = 32;

/// RFC 6962 §3.2's SignatureType.
const SIGNATURE_TYPE_CERTIFICATE_TIMESTAMP: u8 = 0;
const SIGNATURE_TYPE_TREE_HASH: u8 = 1;

/// ReadSCTList: a u16-prefixed list of u16-prefixed items, none of them empty.
fn read_sct_list<'a>(input: &mut Cbs<'a>) -> Option<Vec<&'a [u8]>> {
    let mut sct_list_data = input.get_u16_length_prefixed()?;
    let mut result = Vec::new();
    while !sct_list_data.is_empty() {
        let sct_list_item = sct_list_data.get_u16_length_prefixed()?;
        if sct_list_item.is_empty() {
            return None;
        }
        result.push(sct_list_item.data());
    }
    Some(result)
}

/// EncodeAsn1CertSignedEntry and EncodePrecertSignedEntry: the entry after its type.
fn add_signed_entry_body(input: &SignedEntryData, output: &mut Cbb) -> CbbResult {
    match input {
        SignedEntryData::X509 { leaf_certificate } => {
            output.add_u24_length_prefixed(|child| child.add_bytes(leaf_certificate))
        }
        SignedEntryData::Precert {
            issuer_key_hash,
            tbs_certificate,
        } => {
            output.add_bytes(issuer_key_hash);
            output.add_u24_length_prefixed(|child| child.add_bytes(tbs_certificate))
        }
    }
}

/// EncodeSignedEntry into a CBB: the LogEntryType, then the entry.
fn add_signed_entry(input: &SignedEntryData, output: &mut Cbb) -> CbbResult {
    output.add_u16(input.log_entry_type());
    add_signed_entry_body(input, output)
}

/// EncodeDigitallySigned into a CBB.
fn add_digitally_signed(input: &DigitallySigned, output: &mut Cbb) -> CbbResult {
    output.add_u8(input.hash_algorithm as u8);
    output.add_u8(input.signature_algorithm as u8);
    output.add_u16_length_prefixed(|child| child.add_bytes(&input.signature_data))
}

/// WriteTimeSinceEpoch: milliseconds since the Unix epoch as a u64, a negative count wrapping as C++'s
/// conversion of int64_t to uint64_t does.
fn add_time_since_epoch(timestamp: Time, output: &mut Cbb) {
    output.add_u64((timestamp - Time::UNIX_EPOCH).in_milliseconds() as u64);
}

/// ReadTimeSinceEpoch: a u64 count of milliseconds that fits int64_t, added to the Unix epoch with base::Time's
/// clamping.
fn read_time_since_epoch(input: &mut Cbs<'_>) -> Option<Time> {
    let time_since_epoch = i64::try_from(input.get_u64()?).ok()?;
    Some(Time::UNIX_EPOCH + TimeDelta::from_milliseconds(time_since_epoch))
}

/// The bytes a CBB's writer produced, or None where it failed.
fn encoded(f: impl FnOnce(&mut Cbb) -> CbbResult) -> Option<Vec<u8>> {
    let mut cbb = Cbb::new();
    f(&mut cbb).ok()?;
    Some(cbb.into_bytes())
}

/// EncodeDigitallySigned.
pub fn encode_digitally_signed(input: &DigitallySigned) -> Option<Vec<u8>> {
    encoded(|cbb| add_digitally_signed(input, cbb))
}

/// DecodeDigitallySigned: the hash and signature algorithms, each one RFC 5246 names, and the u16-prefixed
/// signature.
pub fn decode_digitally_signed(input: &mut Cbs<'_>) -> Option<DigitallySigned> {
    let hash_algorithm = input.get_u8()?;
    let signature_algorithm = input.get_u8()?;
    let signature_data = input.get_u16_length_prefixed()?;
    Some(DigitallySigned {
        hash_algorithm: HashAlgorithm::from_u8(hash_algorithm)?,
        signature_algorithm: SignatureAlgorithm::from_u8(signature_algorithm)?,
        signature_data: signature_data.data().to_vec(),
    })
}

/// EncodeSignedEntry.
pub fn encode_signed_entry(input: &SignedEntryData) -> Option<Vec<u8>> {
    encoded(|cbb| add_signed_entry(input, cbb))
}

/// EncodeTreeLeaf: RFC 6962 §3.4's MerkleTreeLeaf, version v1 and leaf type timestamped_entry.
pub fn encode_tree_leaf(leaf: &MerkleTreeLeaf) -> Option<Vec<u8>> {
    encoded(|cbb| {
        cbb.add_u8(0);
        cbb.add_u8(0);
        add_time_since_epoch(leaf.timestamp, cbb);
        add_signed_entry(&leaf.signed_entry, cbb)?;
        cbb.add_u16_length_prefixed(|child| child.add_bytes(&leaf.extensions))
    })
}

/// EncodeV1SCTSignedData: the data an SCT's signature covers (RFC 6962 §3.2), `serialized_log_entry` being an
/// encode_signed_entry output, its type and length prefix included.
pub fn encode_v1_sct_signed_data(
    timestamp: Time,
    serialized_log_entry: &[u8],
    extensions: &[u8],
) -> Option<Vec<u8>> {
    encoded(|cbb| {
        cbb.add_u8(SCT_VERSION_V1);
        cbb.add_u8(SIGNATURE_TYPE_CERTIFICATE_TIMESTAMP);
        add_time_since_epoch(timestamp, cbb);
        cbb.add_bytes(serialized_log_entry);
        cbb.add_u16_length_prefixed(|child| child.add_bytes(extensions))
    })
}

/// EncodeTreeHeadSignature: the data a tree head's signature covers (RFC 6962 §3.5), version v1.
pub fn encode_tree_head_signature(signed_tree_head: &SignedTreeHead) -> Vec<u8> {
    let mut cbb = Cbb::new();
    cbb.add_u8(0);
    cbb.add_u8(SIGNATURE_TYPE_TREE_HASH);
    add_time_since_epoch(signed_tree_head.timestamp, &mut cbb);
    cbb.add_u64(signed_tree_head.tree_size);
    cbb.add_bytes(&signed_tree_head.sha256_root_hash);
    cbb.into_bytes()
}

/// DecodeSCTList: a SignedCertificateTimestampList with nothing after it and at least one SCT, as the items'
/// encodings.
pub fn decode_sct_list(input: &[u8]) -> Option<Vec<&[u8]>> {
    let mut input_cbs = Cbs::new(input);
    let result = read_sct_list(&mut input_cbs)?;
    (input_cbs.is_empty() && !result.is_empty()).then_some(result)
}

/// DecodeSignedCertificateTimestamp: a version 1 SCT read from the front of `input`, which bytes after it may
/// follow, as received from `origin`. Its log description is the verifier's to set.
pub fn decode_signed_certificate_timestamp(
    input: &mut Cbs<'_>,
    origin: Origin,
) -> Option<SignedCertificateTimestamp> {
    if input.get_u8()? != SCT_VERSION_V1 {
        return None;
    }
    let log_id = input.get_bytes(LOG_ID_LENGTH)?;
    let timestamp = read_time_since_epoch(input)?;
    let extensions = input.get_u16_length_prefixed()?;
    let signature = decode_digitally_signed(input)?;
    Some(SignedCertificateTimestamp {
        log_id: log_id.to_vec(),
        timestamp,
        extensions: extensions.data().to_vec(),
        signature,
        origin,
        log_description: String::new(),
    })
}

/// EncodeSignedCertificateTimestamp: `input` as RFC 6962 §3.2 encodes it. Its log ID is a SHA-256.
pub fn encode_signed_certificate_timestamp(input: &SignedCertificateTimestamp) -> Option<Vec<u8>> {
    debug_assert_eq!(
        input.log_id.len(),
        LOG_ID_LENGTH,
        "an SCT's log ID is a SHA-256"
    );
    encoded(|cbb| {
        cbb.add_u8(SCT_VERSION_V1);
        cbb.add_bytes(&input.log_id);
        add_time_since_epoch(input.timestamp, cbb);
        cbb.add_u16_length_prefixed(|child| child.add_bytes(&input.extensions))?;
        add_digitally_signed(&input.signature, cbb)
    })
}

/// EncodeSCTListForTesting: `scts`, each already encoded, as a SignedCertificateTimestampList.
pub fn encode_sct_list_for_testing(scts: &[Vec<u8>]) -> Option<Vec<u8>> {
    encoded(|cbb| {
        cbb.add_u16_length_prefixed(|list| {
            scts.iter()
                .try_for_each(|sct| list.add_u16_length_prefixed(|child| child.add_bytes(sct)))
        })
    })
}
