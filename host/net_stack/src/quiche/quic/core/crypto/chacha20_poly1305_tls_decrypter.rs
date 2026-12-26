//! quiche/quic/core/crypto/chacha20_poly1305_tls_decrypter.cc at ac027f30: ChaCha20-Poly1305 packet protection's removal (RFC 9001 §5.3
//! AEAD Usage) with its header protection, a TLS 1.3 cipher suite's.

use super::aead_base_encrypter::{AUTH_TAG_SIZE, MAX_NONCE_SIZE};
use super::chacha_base_decrypter::ChaChaBaseDecrypter;
use super::quic_decrypter::{TLS1_3_CK_CHACHA20_POLY1305_SHA256, impl_quic_decrypter_via_base};
use crate::crypto::fipsmodule::cipher::EvpAead;

/// kKeySize.
const KEY_SIZE: usize = 32;

pub struct ChaCha20Poly1305TlsDecrypter(pub(crate) ChaChaBaseDecrypter);

impl ChaCha20Poly1305TlsDecrypter {
    pub fn new() -> Self {
        Self(ChaChaBaseDecrypter::new(
            EvpAead::ChaCha20Poly1305,
            KEY_SIZE,
            AUTH_TAG_SIZE,
            MAX_NONCE_SIZE,
        ))
    }
}

impl Default for ChaCha20Poly1305TlsDecrypter {
    fn default() -> Self {
        Self::new()
    }
}

impl_quic_decrypter_via_base!(
    ChaCha20Poly1305TlsDecrypter,
    TLS1_3_CK_CHACHA20_POLY1305_SHA256
);
