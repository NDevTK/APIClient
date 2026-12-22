//! net/cert/ct_serialization_unittest.cc at 159.0.8154.112, case for case, over net/test/ct_test_util's vectors.

use super::ct_serialization::*;
use super::signed_certificate_timestamp::{
    DigitallySigned, HashAlgorithm, Origin, SignatureAlgorithm, SignedEntryData,
};
use crate::base::time::{Time, TimeDelta};
use crate::ssl::bytestring::Cbs;
use crate::test::ct_test_util::*;

#[test]
fn decodes_digitally_signed() {
    let test_digitally_signed = get_test_digitally_signed();
    let mut digitally_signed = Cbs::new(&test_digitally_signed);
    let parsed = decode_digitally_signed(&mut digitally_signed).expect("decodes");
    assert_eq!(parsed.hash_algorithm, HashAlgorithm::Sha256);
    assert_eq!(parsed.signature_algorithm, SignatureAlgorithm::Ecdsa);
    // The signature follows the two algorithm bytes and its two-byte length.
    assert_eq!(parsed.signature_data, test_digitally_signed[4..]);
}

#[test]
fn fails_to_decode_partial_digitally_signed() {
    let test_digitally_signed = get_test_digitally_signed();
    let mut partial = Cbs::new(&test_digitally_signed[..test_digitally_signed.len() - 5]);
    assert!(decode_digitally_signed(&mut partial).is_none());
}

#[test]
fn encodes_digitally_signed() {
    let test_digitally_signed = get_test_digitally_signed();
    let digitally_signed = DigitallySigned {
        hash_algorithm: HashAlgorithm::Sha256,
        signature_algorithm: SignatureAlgorithm::Ecdsa,
        signature_data: test_digitally_signed[4..].to_vec(),
    };
    assert_eq!(
        encode_digitally_signed(&digitally_signed),
        Some(test_digitally_signed)
    );
}

#[test]
fn encodes_signed_entry_for_x509_cert() {
    let encoded = encode_signed_entry(&get_x509_cert_signed_entry()).expect("encodes");
    assert_eq!(encoded.len(), 718 + 5);
    // The log entry type, then the length 718, 0x2ce.
    assert_eq!(encoded[..5], *b"\x00\x00\x00\x02\xce");
}

#[test]
fn encodes_signed_entry_for_precert() {
    let entry = get_precert_signed_entry();
    let SignedEntryData::Precert {
        issuer_key_hash,
        tbs_certificate,
    } = &entry
    else {
        unreachable!("GetPrecertSignedEntry is a precert entry");
    };
    let encoded = encode_signed_entry(&entry).expect("encodes");
    assert_eq!(encoded.len(), 604);
    // The log entry type, the 32-byte issuer key hash, the TBS certificate's length (0x237) and itself.
    assert_eq!(encoded[..2], *b"\x00\x01");
    assert_eq!(encoded[2..34], *issuer_key_hash);
    assert_eq!(encoded[34..37], *b"\x00\x02\x37");
    assert_eq!(encoded[37..], **tbs_certificate);
}

#[test]
fn encodes_v1_sct_signed_data() {
    let timestamp = Time::UNIX_EPOCH + TimeDelta::from_milliseconds(1348589665525);
    let encoded = encode_v1_sct_signed_data(timestamp, b"abc", b"").expect("encodes");
    // Version, signature type, the timestamp, the entry and the empty extensions.
    assert_eq!(
        encoded,
        b"\x00\x00\x00\x00\x01\x39\xfe\x35\x3c\xf5\x61\x62\x63\x00\x00"
    );
}

#[test]
fn decodes_sct_list() {
    // "abc" and "def".
    let decoded =
        decode_sct_list(b"\x00\x0a\x00\x03\x61\x62\x63\x00\x03\x64\x65\x66").expect("decodes");
    assert_eq!(decoded, [b"abc", b"def"]);
}

#[test]
fn fails_decoding_invalid_sct_list() {
    // One item is shorter than its length says.
    assert!(decode_sct_list(b"\x00\x0a\x00\x03\x61\x62\x63\x00\x05\x64\x65\x66").is_none());
}

#[test]
fn encode_signed_certificate_timestamp_round_trips() {
    let encoded_test_sct = get_test_signed_certificate_timestamp();
    let sct =
        decode_signed_certificate_timestamp(&mut Cbs::new(&encoded_test_sct), Origin::Embedded)
            .expect("decodes");
    assert_eq!(
        encode_signed_certificate_timestamp(&sct),
        Some(encoded_test_sct)
    );
}

#[test]
fn decodes_signed_certificate_timestamp() {
    let encoded_test_sct = get_test_signed_certificate_timestamp();
    let sct =
        decode_signed_certificate_timestamp(&mut Cbs::new(&encoded_test_sct), Origin::Embedded)
            .expect("decodes");
    assert_eq!(sct.log_id, get_test_public_key_id());
    assert_eq!(
        sct.timestamp,
        Time::UNIX_EPOCH + TimeDelta::from_milliseconds(1365181456089)
    );
    // The signature's four bytes of algorithms and length leave 71 of signature data.
    assert_eq!(sct.signature.signature_data.len(), 71);
    assert!(sct.extensions.is_empty());
}

#[test]
fn fails_decoding_invalid_signed_certificate_timestamp() {
    // An unknown version.
    assert!(
        decode_signed_certificate_timestamp(&mut Cbs::new(b"\x02\x00"), Origin::Embedded).is_none()
    );
    // Version 1, then too little.
    assert!(
        decode_signed_certificate_timestamp(&mut Cbs::new(b"\x00\x0a\x0b\x0c"), Origin::Embedded)
            .is_none()
    );
}

#[test]
fn encodes_merkle_tree_leaf_for_x509_cert() {
    let tree_leaf = get_x509_cert_tree_leaf();
    let SignedEntryData::X509 { leaf_certificate } = &tree_leaf.signed_entry else {
        unreachable!("GetX509CertTreeLeaf is an X.509 entry");
    };
    let encoded = encode_tree_leaf(&tree_leaf).expect("encodes");
    assert_eq!(encoded.len(), 741, "Merkle tree leaf encoded incorrectly");
    assert_eq!(encoded[0..1], *b"\x00", "Version encoded incorrectly");
    assert_eq!(
        encoded[1..2],
        *b"\x00",
        "Merkle tree leaf type encoded incorrectly"
    );
    assert_eq!(
        encoded[2..10],
        *b"\x00\x00\x01\x45\x3c\x5f\xb8\x35",
        "Timestamp encoded incorrectly"
    );
    assert_eq!(
        encoded[10..12],
        *b"\x00\x00",
        "Log entry type encoded incorrectly"
    );
    assert_eq!(
        encoded[12..15],
        *b"\x00\x02\xce",
        "Certificate length encoded incorrectly"
    );
    assert_eq!(
        encoded[15..733],
        **leaf_certificate,
        "Certificate encoded incorrectly"
    );
    assert_eq!(
        encoded[733..735],
        *b"\x00\x06",
        "CT extensions length encoded incorrectly"
    );
    assert_eq!(
        encoded[735..741],
        *tree_leaf.extensions,
        "CT extensions encoded incorrectly"
    );
}

#[test]
fn encodes_merkle_tree_leaf_for_precert() {
    let tree_leaf = get_precert_tree_leaf();
    let SignedEntryData::Precert {
        issuer_key_hash,
        tbs_certificate,
    } = &tree_leaf.signed_entry
    else {
        unreachable!("GetPrecertTreeLeaf is a precert entry");
    };
    let encoded = encode_tree_leaf(&tree_leaf).expect("encodes");
    assert_eq!(encoded.len(), 622, "Merkle tree leaf encoded incorrectly");
    assert_eq!(encoded[0..1], *b"\x00", "Version encoded incorrectly");
    assert_eq!(
        encoded[1..2],
        *b"\x00",
        "Merkle tree leaf type encoded incorrectly"
    );
    assert_eq!(
        encoded[2..10],
        *b"\x00\x00\x01\x45\x3c\x5f\xb8\x35",
        "Timestamp encoded incorrectly"
    );
    assert_eq!(
        encoded[10..12],
        *b"\x00\x01",
        "Log entry type encoded incorrectly"
    );
    assert_eq!(
        encoded[12..44],
        *issuer_key_hash,
        "Issuer key hash encoded incorrectly"
    );
    assert_eq!(
        encoded[44..47],
        *b"\x00\x02\x37",
        "TBS certificate length encoded incorrectly"
    );
    assert_eq!(
        encoded[47..614],
        **tbs_certificate,
        "TBS certificate encoded incorrectly"
    );
    assert_eq!(
        encoded[614..616],
        *b"\x00\x06",
        "CT extensions length encoded incorrectly"
    );
    assert_eq!(
        encoded[616..622],
        *tree_leaf.extensions,
        "CT extensions encoded incorrectly"
    );
}

#[test]
fn encodes_valid_signed_tree_head() {
    let encoded = encode_tree_head_signature(&get_sample_signed_tree_head());
    // Version, signature type, the timestamp, the tree size and the root hash.
    let mut expected =
        b"\x00\x01\x00\x00\x01\x45\x3c\x5f\xb8\x35\x00\x00\x00\x00\x00\x00\x00\x15".to_vec();
    expected.extend_from_slice(&get_sample_sth_sha256_root_hash());
    assert_eq!(encoded, expected);
}
