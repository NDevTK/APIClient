//! quiche/quic/core/crypto/chacha20_poly1305_tls_encrypter_test.cc at ac027f30, its vector from RFC 7539 §2.8.2,
//! which RFC 8439 §2.8.2 Example and Test Vector for AEAD_CHACHA20_POLY1305 keeps.

use super::chacha20_poly1305_tls_decrypter::ChaCha20Poly1305TlsDecrypter;
use super::chacha20_poly1305_tls_encrypter::ChaCha20Poly1305TlsEncrypter;
use super::quic_crypter::QuicCrypter;
use super::quic_decrypter::QuicDecrypter;
use super::quic_encrypter::QuicEncrypter;
use crate::quiche::quic::test_tools::quic_test_utils::hex_string_to_bytes;

/// A vector's strings of hexadecimal digits; the nonce is `fixed` then `iv`.
struct TestVector {
    key: &'static str,
    pt: &'static str,
    iv: &'static str,
    fixed: &'static str,
    aad: &'static str,
    ct: &'static str,
}

const TEST_VECTORS: &[TestVector] = &[TestVector {
    key: concat!(
        "808182838485868788898a8b8c8d8e8f",
        "909192939495969798999a9b9c9d9e9f",
    ),
    pt: concat!(
        "4c616469657320616e642047656e746c",
        "656d656e206f662074686520636c6173",
        "73206f66202739393a20496620492063",
        "6f756c64206f6666657220796f75206f",
        "6e6c79206f6e652074697020666f7220",
        "746865206675747572652c2073756e73",
        "637265656e20776f756c642062652069",
        "742e",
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
}];

/// EncryptWithNonce: `plaintext` sealed by `encrypter` with `nonce`, its tag after it.
fn encrypt_with_nonce(
    encrypter: &ChaCha20Poly1305TlsEncrypter,
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Vec<u8>> {
    let mut ciphertext = plaintext.to_vec();
    ciphertext.resize(encrypter.get_ciphertext_size(plaintext.len()), 0);
    encrypter
        .0
        .aead
        .encrypt(
            nonce.try_into().ok()?,
            associated_data,
            plaintext.len(),
            &mut ciphertext,
        )
        .then_some(ciphertext)
}

#[test]
fn encrypt_then_decrypt() {
    let mut encrypter = ChaCha20Poly1305TlsEncrypter::new();
    let mut decrypter = ChaCha20Poly1305TlsDecrypter::new();
    let key = hex_string_to_bytes(TEST_VECTORS[0].key);
    assert!(encrypter.set_key(&key));
    assert!(decrypter.set_key(&key));
    assert!(encrypter.set_iv(b"abcdefghijkl"));
    assert!(decrypter.set_iv(b"abcdefghijkl"));

    let packet_number = 0x123456789ABC;
    let associated_data = b"associated_data";
    let plaintext = b"plaintext";
    let mut encrypted = [0u8; 1024];
    encrypted[..plaintext.len()].copy_from_slice(plaintext);
    let len = encrypter
        .encrypt_packet(
            packet_number,
            associated_data,
            plaintext.len(),
            &mut encrypted,
        )
        .expect("the packet encrypts");
    let ciphertext = &encrypted[..len];
    let mut decrypted = [0u8; 1024];
    assert!(
        decrypter
            .decrypt_packet(packet_number, associated_data, ciphertext, &mut decrypted)
            .is_some()
    );
}

#[test]
fn encrypt() {
    for (i, test_vector) in TEST_VECTORS.iter().enumerate() {
        let key = hex_string_to_bytes(test_vector.key);
        let pt = hex_string_to_bytes(test_vector.pt);
        let iv = hex_string_to_bytes(test_vector.iv);
        let fixed = hex_string_to_bytes(test_vector.fixed);
        let aad = hex_string_to_bytes(test_vector.aad);
        let ct = hex_string_to_bytes(test_vector.ct);

        let mut encrypter = ChaCha20Poly1305TlsEncrypter::new();
        assert!(encrypter.set_key(&key));
        let encrypted = encrypt_with_nonce(&encrypter, &[fixed, iv].concat(), &aad, &pt)
            .expect("the vector encrypts");
        assert_eq!(16, ct.len() - pt.len());
        assert_eq!(16, encrypted.len() - pt.len());
        assert_eq!(ct, encrypted, "ciphertext {i}");
    }
}

#[test]
fn get_max_plaintext_size() {
    let encrypter = ChaCha20Poly1305TlsEncrypter::new();
    assert_eq!(1000, encrypter.get_max_plaintext_size(1016));
    assert_eq!(100, encrypter.get_max_plaintext_size(116));
    assert_eq!(10, encrypter.get_max_plaintext_size(26));
}

#[test]
fn get_ciphertext_size() {
    let encrypter = ChaCha20Poly1305TlsEncrypter::new();
    assert_eq!(1016, encrypter.get_ciphertext_size(1000));
    assert_eq!(116, encrypter.get_ciphertext_size(100));
    assert_eq!(26, encrypter.get_ciphertext_size(10));
}

#[test]
fn generate_header_protection_mask() {
    let mut encrypter = ChaCha20Poly1305TlsEncrypter::new();
    let key =
        hex_string_to_bytes("6a067f432787bd6034dd3f08f07fc9703a27e58c70e2d88d948b7f6489923cc7");
    let sample = hex_string_to_bytes("1210d91cceb45c716b023f492c29e612");
    let expected_mask = hex_string_to_bytes("1cc2cd98dc");
    assert!(encrypter.set_header_protection_key(&key));
    let mask = encrypter.generate_header_protection_mask(&sample);
    assert_eq!(expected_mask, mask, "header protection mask");
}
