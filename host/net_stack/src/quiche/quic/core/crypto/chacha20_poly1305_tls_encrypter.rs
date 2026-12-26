//! quiche/quic/core/crypto/chacha20_poly1305_tls_encrypter.cc at ac027f30: ChaCha20-Poly1305 packet protection (RFC 9001 §5.3 AEAD
//! Usage) with its header protection, a TLS 1.3 cipher suite's.

use super::aead_base_encrypter::{AUTH_TAG_SIZE, MAX_NONCE_SIZE};
use super::chacha_base_encrypter::ChaChaBaseEncrypter;
use super::quic_encrypter::impl_quic_encrypter_via_base;
use crate::crypto::fipsmodule::cipher::EvpAead;

/// kKeySize.
const KEY_SIZE: usize = 32;

pub struct ChaCha20Poly1305TlsEncrypter(pub(crate) ChaChaBaseEncrypter);

impl ChaCha20Poly1305TlsEncrypter {
    pub fn new() -> Self {
        Self(ChaChaBaseEncrypter::new(
            EvpAead::ChaCha20Poly1305,
            KEY_SIZE,
            AUTH_TAG_SIZE,
            MAX_NONCE_SIZE,
        ))
    }
}

impl Default for ChaCha20Poly1305TlsEncrypter {
    fn default() -> Self {
        Self::new()
    }
}

impl_quic_encrypter_via_base!(ChaCha20Poly1305TlsEncrypter);
