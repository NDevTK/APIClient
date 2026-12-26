//! quiche/quic/core/crypto/aes_256_gcm_decrypter.cc at ac027f30: AES-256-GCM packet protection's removal (RFC 9001 §5.3
//! AEAD Usage) with its header protection, a TLS 1.3 cipher suite's.

use super::aead_base_encrypter::{AUTH_TAG_SIZE, MAX_NONCE_SIZE};
use super::aes_base_decrypter::AesBaseDecrypter;
use super::quic_decrypter::{TLS1_3_CK_AES_256_GCM_SHA384, impl_quic_decrypter_via_base};
use crate::crypto::fipsmodule::cipher::EvpAead;

/// kKeySize.
const KEY_SIZE: usize = 32;

pub struct Aes256GcmDecrypter(pub(crate) AesBaseDecrypter);

impl Aes256GcmDecrypter {
    pub fn new() -> Self {
        Self(AesBaseDecrypter::new(
            EvpAead::Aes256Gcm,
            KEY_SIZE,
            AUTH_TAG_SIZE,
            MAX_NONCE_SIZE,
        ))
    }
}

impl Default for Aes256GcmDecrypter {
    fn default() -> Self {
        Self::new()
    }
}

impl_quic_decrypter_via_base!(Aes256GcmDecrypter, TLS1_3_CK_AES_256_GCM_SHA384);
