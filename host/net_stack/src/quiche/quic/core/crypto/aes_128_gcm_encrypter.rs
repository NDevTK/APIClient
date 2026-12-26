//! quiche/quic/core/crypto/aes_128_gcm_encrypter.cc at ac027f30: AES-128-GCM packet protection (RFC 9001 §5.3 AEAD
//! Usage) with its header protection, a TLS 1.3 cipher suite's.

use super::aead_base_encrypter::{AUTH_TAG_SIZE, MAX_NONCE_SIZE};
use super::aes_base_encrypter::AesBaseEncrypter;
use super::quic_encrypter::impl_quic_encrypter_via_base;
use crate::crypto::fipsmodule::cipher::EvpAead;

/// kKeySize.
const KEY_SIZE: usize = 16;

pub struct Aes128GcmEncrypter(pub(crate) AesBaseEncrypter);

impl Aes128GcmEncrypter {
    pub fn new() -> Self {
        Self(AesBaseEncrypter::new(
            EvpAead::Aes128Gcm,
            KEY_SIZE,
            AUTH_TAG_SIZE,
            MAX_NONCE_SIZE,
        ))
    }
}

impl Default for Aes128GcmEncrypter {
    fn default() -> Self {
        Self::new()
    }
}

impl_quic_encrypter_via_base!(Aes128GcmEncrypter);
