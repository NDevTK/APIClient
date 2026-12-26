//! BoringSSL's crypto/fipsmodule/cipher/aead.cc.inc: EVP_AEAD_CTX over the AEADs that TLS and QUIC take, each with a nonce of 12 bytes and a
//! tag of 16, sealing and opening in place.

use chacha20poly1305::ChaCha20Poly1305;
use chacha20poly1305::aead::{AeadInOut, KeyInit};

use crypto::aes::gcm::AesGcm;

pub const AEAD_NONCE_SIZE: usize = 12;
pub const AEAD_TAG_SIZE: usize = 16;

/// EVP_AEAD: EVP_aead_aes_128_gcm, EVP_aead_aes_256_gcm and EVP_aead_chacha20_poly1305.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvpAead {
    Aes128Gcm,
    Aes256Gcm,
    ChaCha20Poly1305,
}

impl EvpAead {
    /// EVP_AEAD_key_length.
    pub fn key_length(self) -> usize {
        match self {
            EvpAead::Aes128Gcm => 16,
            EvpAead::Aes256Gcm | EvpAead::ChaCha20Poly1305 => 32,
        }
    }
}

/// EVP_AEAD_CTX: an AEAD with its key.
pub enum EvpAeadCtx {
    AesGcm(Box<AesGcm>),
    ChaCha20Poly1305(Box<ChaCha20Poly1305>),
}

impl EvpAeadCtx {
    /// EVP_AEAD_CTX_init: none for a key that has not the AEAD's length.
    pub fn new(aead: EvpAead, key: &[u8]) -> Option<EvpAeadCtx> {
        if key.len() != aead.key_length() {
            return None;
        }
        Some(match aead {
            EvpAead::Aes128Gcm | EvpAead::Aes256Gcm => {
                EvpAeadCtx::AesGcm(Box::new(AesGcm::new(key)?))
            }
            EvpAead::ChaCha20Poly1305 => {
                EvpAeadCtx::ChaCha20Poly1305(Box::new(ChaCha20Poly1305::new_from_slice(key).ok()?))
            }
        })
    }

    /// EVP_AEAD_CTX_seal_scatter: the plaintext becomes the ciphertext, whose tag it gives.
    pub fn seal(
        &self,
        nonce: &[u8; AEAD_NONCE_SIZE],
        ad: &[u8],
        inout: &mut [u8],
    ) -> [u8; AEAD_TAG_SIZE] {
        match self {
            EvpAeadCtx::AesGcm(gcm) => gcm.seal(nonce, ad, inout),
            EvpAeadCtx::ChaCha20Poly1305(of) => of
                .encrypt_inout_detached(&(*nonce).into(), ad, inout.into())
                .expect("a message shorter than 2^38 bytes")
                .into(),
        }
    }

    /// EVP_AEAD_CTX_open_gather: the ciphertext becomes the plaintext. False where the tag is not the message's, and nothing of it is then
    /// left in `inout`.
    #[must_use]
    pub fn open(
        &self,
        nonce: &[u8; AEAD_NONCE_SIZE],
        ad: &[u8],
        inout: &mut [u8],
        tag: &[u8; AEAD_TAG_SIZE],
    ) -> bool {
        match self {
            EvpAeadCtx::AesGcm(gcm) => gcm.open(nonce, ad, inout, tag),
            EvpAeadCtx::ChaCha20Poly1305(of) => {
                let (nonce, tag) = ((*nonce).into(), (*tag).into());
                let opened = of.decrypt_inout_detached(&nonce, ad, (&mut *inout).into(), &tag);
                if opened.is_err() {
                    inout.fill(0);
                }
                opened.is_ok()
            }
        }
    }

    /// EVP_AEAD_CTX_seal of a message of its own: the ciphertext with the tag behind it.
    pub fn seal_vec(&self, nonce: &[u8; AEAD_NONCE_SIZE], ad: &[u8], text: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(text.len() + AEAD_TAG_SIZE);
        out.extend_from_slice(text);
        let tag = self.seal(nonce, ad, &mut out);
        out.extend_from_slice(&tag);
        out
    }

    /// EVP_AEAD_CTX_open of one: none where it is not authentic or shorter than a tag.
    pub fn open_vec(
        &self,
        nonce: &[u8; AEAD_NONCE_SIZE],
        ad: &[u8],
        sealed: &[u8],
    ) -> Option<Vec<u8>> {
        let (text, tag) = sealed.split_last_chunk::<AEAD_TAG_SIZE>()?;
        let mut out = text.to_vec();
        self.open(nonce, ad, &mut out, tag).then_some(out)
    }
}
