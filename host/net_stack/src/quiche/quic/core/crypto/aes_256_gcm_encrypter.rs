//! quiche/quic/core/crypto/aes_256_gcm_encrypter.cc at 0b2bc13f: AES-256-GCM packet protection (RFC 9001 §5.3 AEAD
//! Usage) with its header protection, a TLS 1.3 cipher suite's.

use super::aead_base_encrypter::{AUTH_TAG_SIZE, AeadAlgorithm, MAX_NONCE_SIZE};
use super::aes_base_encrypter::AesBaseEncrypter;
use super::quic_encrypter::impl_quic_encrypter_via_base;

/// kKeySize.
const KEY_SIZE: usize = 32;

pub struct Aes256GcmEncrypter(pub(crate) AesBaseEncrypter);

impl Aes256GcmEncrypter {
    pub fn new() -> Self {
        Self(AesBaseEncrypter::new(
            AeadAlgorithm::Aes256Gcm,
            KEY_SIZE,
            AUTH_TAG_SIZE,
            MAX_NONCE_SIZE,
        ))
    }
}

impl Default for Aes256GcmEncrypter {
    fn default() -> Self {
        Self::new()
    }
}

impl_quic_encrypter_via_base!(Aes256GcmEncrypter);
