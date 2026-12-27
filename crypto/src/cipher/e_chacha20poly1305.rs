//! crypto/cipher/e_chacha20poly1305.cc's EVP_aead_chacha20_poly1305: RFC 8439 §2.8 AEAD Construction, with a tag of 16 bytes, a message at a
//! time and in place. Its stitched assembly, which does both halves at once, is not ported.

use crate::chacha::{CHACHA_BLOCK_SIZE, crypto_chacha_20};
use crate::mem::{crypto_memcmp, openssl_cleanse};
use crate::poly1305::{POLY1305_KEY_SIZE, POLY1305_TAG_SIZE, Poly1305};

/// aead_chacha20_poly1305_ctx.
pub struct ChaCha20Poly1305 {
    key: [u8; 32],
}

impl Drop for ChaCha20Poly1305 {
    fn drop(&mut self) {
        openssl_cleanse(&mut self.key);
    }
}

impl ChaCha20Poly1305 {
    pub fn new(key: &[u8; 32]) -> ChaCha20Poly1305 {
        ChaCha20Poly1305 { key: *key }
    }

    /// calc_tag.
    fn tag(
        poly_key: &[u8; POLY1305_KEY_SIZE],
        ad: &[u8],
        ciphertext: &[u8],
    ) -> [u8; POLY1305_TAG_SIZE] {
        let mut poly = Poly1305::new(poly_key);
        poly.padded(ad);
        poly.padded(ciphertext);
        let lengths = ad.len() as u128 | (ciphertext.len() as u128) << 64;
        poly.blocks(&[lengths.to_le_bytes()]);
        poly.finish(&[])
    }

    /// chacha20_poly1305_seal_scatter, or chacha20_poly1305_openv_detached's work where not `SEALS`: gives the tag of the ciphertext. The
    /// keystream of the first blocks is made with that of the block before them, which is Poly1305's key.
    fn crypt<const SEALS: bool>(
        &self,
        nonce: &[u8; 12],
        ad: &[u8],
        inout: &mut [u8],
    ) -> [u8; POLY1305_TAG_SIZE] {
        assert!(
            inout.len() as u64 <= ((1 << 32) - 1) * CHACHA_BLOCK_SIZE as u64,
            "RFC 8439 §2.8: the block counter does not come back to its start"
        );
        const FIRST: usize = 8;
        let mut first = [0; FIRST * CHACHA_BLOCK_SIZE];
        let blocks = if inout.len() > (FIRST / 2 - 1) * CHACHA_BLOCK_SIZE {
            FIRST
        } else {
            FIRST / 2
        };
        let keystream = &mut first[..blocks * CHACHA_BLOCK_SIZE];
        crypto_chacha_20(keystream, &self.key, nonce, 0);
        let (key_block, keystream) = keystream.split_at(CHACHA_BLOCK_SIZE);
        let poly_key = key_block
            .first_chunk()
            .expect("a block is longer than the key");

        let ciphertext_tag = (!SEALS).then(|| Self::tag(poly_key, ad, inout));
        let (start, rest) = inout.split_at_mut(keystream.len().min(inout.len()));
        for (byte, key_byte) in start.iter_mut().zip(keystream) {
            *byte ^= key_byte;
        }
        crypto_chacha_20(rest, &self.key, nonce, blocks as u32);
        let tag = ciphertext_tag.unwrap_or_else(|| Self::tag(poly_key, ad, inout));
        openssl_cleanse(&mut first);
        tag
    }

    /// The plaintext becomes the ciphertext, whose tag it gives.
    pub fn seal(&self, nonce: &[u8; 12], ad: &[u8], inout: &mut [u8]) -> [u8; POLY1305_TAG_SIZE] {
        self.crypt::<true>(nonce, ad, inout)
    }

    /// The ciphertext becomes the plaintext, or zeros, and false, where the tag is not the message's.
    #[must_use]
    pub fn open(
        &self,
        nonce: &[u8; 12],
        ad: &[u8],
        inout: &mut [u8],
        tag: &[u8; POLY1305_TAG_SIZE],
    ) -> bool {
        let is_it = crypto_memcmp(&self.crypt::<false>(nonce, ad, inout), tag) == 0;
        if !is_it {
            inout.fill(0);
        }
        is_it
    }
}
