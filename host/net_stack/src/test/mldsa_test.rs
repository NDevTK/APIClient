//! crypto's ML-DSA over the signatures of pki's test data, which are read as PEM.

use crypto::mldsa::*;

use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

/// The public key, data and signature of BoringSSL's verify_signed_data_unittest mldsa-*.pem (Wycheproof's
/// first vectors): the raw key from the SubjectPublicKeyInfo's BIT STRING.
fn pem_vector(name: &str) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let blocks = read_test_data_from_pem_file(
        &format!("testdata/verify_signed_data_unittest/{name}"),
        &[
            required("PUBLIC KEY"),
            required("DATA"),
            required("SIGNATURE"),
        ],
    );
    // A sequence of the algorithm identifier and a bit string, each outer length in two bytes, and the bit
    // string's unused-bits byte before the key.
    let spki = &blocks["PUBLIC KEY"];
    let key = spki[4 + 2 + 11 + 4 + 1..].to_vec();
    let signature = blocks["SIGNATURE"][4 + 1..].to_vec();
    (key, blocks["DATA"].clone(), signature)
}

/// Each parameter set verifies its known signature with the empty context, and refuses it with another
/// context, a context over 255 bytes, a flipped bit, a truncation or another message.
#[test]
fn verify_known_signatures() {
    type Verify = fn(&[u8], &[u8], &[u8], &[u8]) -> bool;
    let cases: [(&str, usize, Verify); 3] = [
        ("mldsa-44.pem", MLDSA44_SIGNATURE_BYTES, |k, s, m, c| {
            let key = mldsa44_parse_public_key(k).unwrap();
            assert_eq!(mldsa44_marshal_public_key(&key), k);
            mldsa44_verify(&key, s, m, c)
        }),
        ("mldsa-65.pem", MLDSA65_SIGNATURE_BYTES, |k, s, m, c| {
            let key = mldsa65_parse_public_key(k).unwrap();
            assert_eq!(mldsa65_marshal_public_key(&key), k);
            mldsa65_verify(&key, s, m, c)
        }),
        ("mldsa-87.pem", MLDSA87_SIGNATURE_BYTES, |k, s, m, c| {
            let key = mldsa87_parse_public_key(k).unwrap();
            assert_eq!(mldsa87_marshal_public_key(&key), k);
            mldsa87_verify(&key, s, m, c)
        }),
    ];
    for (name, signature_len, verify) in cases {
        let (key, data, signature) = pem_vector(name);
        assert_eq!(signature.len(), signature_len, "{name}");
        assert!(verify(&key, &signature, &data, b""), "{name}");
        assert!(!verify(&key, &signature, &data, b"ctx"), "{name}");
        assert!(!verify(&key, &signature, &data, &[0; 256]), "{name}");
        let mut flipped = signature.clone();
        flipped[0] ^= 1;
        assert!(!verify(&key, &flipped, &data, b""), "{name}");
        assert!(!verify(&key, &signature[1..], &data, b""), "{name}");
        assert!(!verify(&key, &signature, b"other", b""), "{name}");
    }
    assert!(mldsa65_parse_public_key(&[0; MLDSA65_PUBLIC_KEY_BYTES - 1]).is_none());
    assert!(mldsa65_parse_public_key(&[0; MLDSA65_PUBLIC_KEY_BYTES + 1]).is_none());
}
