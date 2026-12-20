//! quiche/quic/core/crypto/chacha20_poly1305_tls_decrypter_test.cc at 0b2bc13f, its vector from RFC 7539 §2.8.2,
//! which RFC 8439 §2.8.2 Example and Test Vector for AEAD_CHACHA20_POLY1305 keeps, and two altered copies.

use super::chacha20_poly1305_tls_decrypter::ChaCha20Poly1305TlsDecrypter;
use super::quic_crypter::QuicCrypter;
use super::quic_decrypter::QuicDecrypter;
use crate::quiche::quic::core::quic_data_reader::QuicDataReader;
use crate::quiche::quic::test_tools::quic_test_utils::hex_string_to_bytes;

/// A vector's strings of hexadecimal digits, the nonce `fixed` then `iv`; `pt` is None when decryption fails.
struct TestVector {
    key: &'static str,
    iv: &'static str,
    fixed: &'static str,
    aad: &'static str,
    ct: &'static str,
    pt: Option<&'static str>,
}

const TEST_VECTORS: &[TestVector] = &[
    TestVector {
        key: concat!(
            "808182838485868788898a8b8c8d8e8f",
            "909192939495969798999a9b9c9d9e9f",
        ),
        iv: "4041424344454647",
        fixed: "07000000",
        aad: "50515253c0c1c2c3c4c5c6c7",
        ct: concat!(
            "d31a8d34648e60db7b86afbc53ef7ec2",
            "a4aded51296e08fea9e2b5a736ee62d6",
            "3dbea45e8ca9671282fafb69da92728b",
            "1a71de0a9e060b2905d6a5b67ecd3b36",
            "92ddbd7f2d778b8c9803aee328091b58",
            "fab324e4fad675945585808b4831d7bc",
            "3ff4def08e4b7a9de576d26586cec64b",
            "6116",
            "1ae10b594f09e26a7e902ecbd0600691",
        ),
        pt: Some(concat!(
            "4c616469657320616e642047656e746c",
            "656d656e206f662074686520636c6173",
            "73206f66202739393a20496620492063",
            "6f756c64206f6666657220796f75206f",
            "6e6c79206f6e652074697020666f7220",
            "746865206675747572652c2073756e73",
            "637265656e20776f756c642062652069",
            "742e",
        )),
    },
    // The ciphertext's Poly1305 authenticator altered.
    TestVector {
        key: concat!(
            "808182838485868788898a8b8c8d8e8f",
            "909192939495969798999a9b9c9d9e9f",
        ),
        iv: "4041424344454647",
        fixed: "07000000",
        aad: "50515253c0c1c2c3c4c5c6c7",
        ct: concat!(
            "d31a8d34648e60db7b86afbc53ef7ec2",
            "a4aded51296e08fea9e2b5a736ee62d6",
            "3dbea45e8ca9671282fafb69da92728b",
            "1a71de0a9e060b2905d6a5b67ecd3b36",
            "92ddbd7f2d778b8c9803aee328091b58",
            "fab324e4fad675945585808b4831d7bc",
            "3ff4def08e4b7a9de576d26586cec64b",
            "6116",
            "1ae10b594f09e26a7e902eccd0600691",
        ),
        pt: None,
    },
    // The associated data altered.
    TestVector {
        key: concat!(
            "808182838485868788898a8b8c8d8e8f",
            "909192939495969798999a9b9c9d9e9f",
        ),
        iv: "4041424344454647",
        fixed: "07000000",
        aad: "60515253c0c1c2c3c4c5c6c7",
        ct: concat!(
            "d31a8d34648e60db7b86afbc53ef7ec2",
            "a4aded51296e08fea9e2b5a736ee62d6",
            "3dbea45e8ca9671282fafb69da92728b",
            "1a71de0a9e060b2905d6a5b67ecd3b36",
            "92ddbd7f2d778b8c9803aee328091b58",
            "fab324e4fad675945585808b4831d7bc",
            "3ff4def08e4b7a9de576d26586cec64b",
            "6116",
            "1ae10b594f09e26a7e902ecbd0600691",
        ),
        pt: None,
    },
];

/// DecryptWithNonce: `ciphertext` opened by `decrypter` with `nonce` as its IV and packet number 0.
fn decrypt_with_nonce(
    decrypter: &mut ChaCha20Poly1305TlsDecrypter,
    nonce: &[u8],
    associated_data: &[u8],
    ciphertext: &[u8],
) -> Option<Vec<u8>> {
    decrypter.set_iv(nonce);
    let mut output = vec![0u8; ciphertext.len()];
    let output_length = decrypter.decrypt_packet(0, associated_data, ciphertext, &mut output)?;
    output.truncate(output_length);
    Some(output)
}

#[test]
fn decrypt() {
    for (i, test_vector) in TEST_VECTORS.iter().enumerate() {
        let key = hex_string_to_bytes(test_vector.key);
        let iv = hex_string_to_bytes(test_vector.iv);
        let fixed = hex_string_to_bytes(test_vector.fixed);
        let aad = hex_string_to_bytes(test_vector.aad);
        let ct = hex_string_to_bytes(test_vector.ct);
        let pt = test_vector.pt.map(hex_string_to_bytes);

        let mut decrypter = ChaCha20Poly1305TlsDecrypter::new();
        assert!(decrypter.set_key(&key));
        let decrypted = decrypt_with_nonce(&mut decrypter, &[fixed, iv].concat(), &aad, &ct);
        if let Some(decrypted) = &decrypted {
            assert_eq!(16, ct.len() - decrypted.len());
        }
        assert_eq!(pt, decrypted, "plaintext {i}");
    }
}

#[test]
fn generate_header_protection_mask() {
    let mut decrypter = ChaCha20Poly1305TlsDecrypter::new();
    let key =
        hex_string_to_bytes("6a067f432787bd6034dd3f08f07fc9703a27e58c70e2d88d948b7f6489923cc7");
    let sample = hex_string_to_bytes("1210d91cceb45c716b023f492c29e612");
    let expected_mask = hex_string_to_bytes("1cc2cd98dc");
    let mut sample_reader = QuicDataReader::new(&sample);
    assert!(decrypter.set_header_protection_key(&key));
    let mask = decrypter.generate_header_protection_mask(&mut sample_reader);
    assert_eq!(expected_mask, mask, "header protection mask");
}
