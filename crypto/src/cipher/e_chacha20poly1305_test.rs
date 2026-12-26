//! BoringSSL's crypto/cipher/aead_test.cc over ChaCha20-Poly1305 at 7968531b, by the implementation that the CPU chooses. Those of its two
//! halves are compared in their own tests.

use super::e_chacha20poly1305::ChaCha20Poly1305;
use crate::file_test::FileTest;

#[test]
fn test_vectors() {
    let cases = FileTest::run(
        "crypto/cipher/test/chacha20_poly1305_tests.txt",
        include_str!("testdata/chacha20_poly1305_tests.txt"),
        |t| {
            let [key, nonce, plaintext, ad, ciphertext, tag] =
                ["KEY", "NONCE", "IN", "AD", "CT", "TAG"].map(|name| t.get_bytes(name));
            let key = ChaCha20Poly1305::new(key[..].try_into().expect("a key of 32 bytes"));
            let nonce = nonce[..].try_into().expect("a nonce of 12 bytes");
            let mut text = plaintext.clone();
            let found = key.seal(nonce, &ad, &mut text);
            // The file has tags of fewer bytes too, which are the whole one's first.
            assert_eq!((&text, &found[..tag.len()]), (&ciphertext, &tag[..]));
            assert!(key.open(nonce, &ad, &mut text, &found));
            assert_eq!(text, plaintext);
        },
    );
    assert_eq!(cases, 81, "all cases");
}

/// Each length up to where every path has run, against the two halves by their definition in RFC 8439 §2.8.
#[test]
fn lengths_are_sealed_as_defined() {
    use crate::chacha::crypto_chacha_20;
    use crate::poly1305::Poly1305;
    let (key_bytes, nonce) = ([0x42; 32], [7; 12]);
    let key = ChaCha20Poly1305::new(&key_bytes);
    for length in 0..=1700 {
        let plaintext: Vec<u8> = (0..length).map(|i| ((i * i) >> 3) as u8).collect();
        let ad = &plaintext[..length % 40];
        let mut expected = plaintext.clone();
        crypto_chacha_20(&mut expected, &key_bytes, &nonce, 1);
        let mut poly_key = [0; 32];
        crypto_chacha_20(&mut poly_key, &key_bytes, &nonce, 0);
        let mut poly = Poly1305::new(&poly_key);
        poly.padded(ad);
        poly.padded(&expected);
        let [ad_length, length_bytes] = [ad.len(), length].map(|n| (n as u64).to_le_bytes());
        poly.padded(&[ad_length, length_bytes].concat());

        let mut text = plaintext.clone();
        let tag = key.seal(&nonce, ad, &mut text);
        assert_eq!(
            (&text, tag),
            (&expected, poly.finish(&[])),
            "{length} bytes"
        );
        assert!(key.open(&nonce, ad, &mut text, &tag), "{length} bytes");
        assert_eq!(text, plaintext, "{length} bytes");
        let mut other = tag;
        other[length % 16] ^= 1 << (length % 8);
        assert!(
            !key.open(&nonce, ad, &mut expected, &other),
            "{length} bytes"
        );
        assert!(expected.iter().all(|byte| *byte == 0), "{length} bytes");
    }
}
