//! quiche/quic/core/crypto/chacha_base_encrypter.cc at ac027f30: a ChaCha20-Poly1305 encrypter with
//! ChaCha20-based header protection, the mask five bytes of keystream whose counter is the sample's first four
//! bytes, little endian, and whose nonce is the rest (RFC 9001 §5.4.4 ChaCha20-Based Header Protection).

use super::aead_base_encrypter::AeadBaseEncrypter;
use crate::crypto::chacha::crypto_chacha_20;
use crate::crypto::fipsmodule::cipher::EvpAead;
use crate::quiche::quic::core::quic_types::QuicPacketCount;

/// The sample's length.
pub const CHACHA_SAMPLE_SIZE: usize = 16;

/// The mask of `sample` under `pne_key`.
pub(crate) fn chacha_header_protection_mask(
    pne_key: &[u8; 32],
    sample: &[u8; CHACHA_SAMPLE_SIZE],
) -> Vec<u8> {
    let counter = u32::from_le_bytes(sample[..4].try_into().expect("four bytes"));
    let nonce = sample[4..].try_into().expect("twelve bytes");
    let mut out = vec![0u8; 5];
    crypto_chacha_20(&mut out, pne_key, &nonce, counter);
    out
}

/// ChaChaBaseEncrypter.
pub struct ChaChaBaseEncrypter {
    pub(crate) aead: AeadBaseEncrypter,
    pne_key: Option<[u8; 32]>,
}

impl ChaChaBaseEncrypter {
    pub fn new(
        algorithm: EvpAead,
        key_size: usize,
        auth_tag_size: usize,
        nonce_size: usize,
    ) -> Self {
        Self {
            aead: AeadBaseEncrypter::new(algorithm, key_size, auth_tag_size, nonce_size),
            pne_key: None,
        }
    }

    /// SetHeaderProtectionKey: a key of the AEAD key's length, which its caller derived; another is a bug.
    pub fn set_header_protection_key(&mut self, key: &[u8]) -> bool {
        let Ok(key) = <[u8; 32]>::try_from(key) else {
            apiclient_check::dfail!("Invalid key size for header protection");
            return false;
        };
        self.pne_key = Some(key);
        true
    }

    /// GenerateHeaderProtectionMask: the 5-byte mask of a 16-byte `sample`; none for another sample, or before the
    /// header protection key is set.
    pub fn generate_header_protection_mask(&self, sample: &[u8]) -> Vec<u8> {
        match (<&[u8; CHACHA_SAMPLE_SIZE]>::try_from(sample), &self.pne_key) {
            (Ok(sample), Some(pne_key)) => chacha_header_protection_mask(pne_key, sample),
            _ => Vec::new(),
        }
    }

    /// ChaCha20Poly1305TlsEncrypter::GetConfidentialityLimit, the only ChaCha encrypter ported: unbounded, the
    /// limit exceeding the 2^62 packets a connection can number (RFC 9001 §6.6 Limits on AEAD Usage).
    pub fn get_confidentiality_limit(&self) -> QuicPacketCount {
        QuicPacketCount::MAX
    }
}
