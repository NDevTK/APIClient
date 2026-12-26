//! quiche/quic/core/crypto/aes_base_encrypter.cc at ac027f30: an AES-GCM encrypter with AES-based header
//! protection, the mask the sample's AES-ECB encryption (RFC 9001 §5.4.3 AES-Based Header Protection).

use super::aead_base_encrypter::AeadBaseEncrypter;
use crate::crypto::fipsmodule::cipher::EvpAead;
use crate::quiche::quic::core::quic_types::QuicPacketCount;
use crypto::aes::{AES_BLOCK_SIZE, AesKey};

/// The mask of a sample: its encryption by the header protection key, whose schedule is `pne_key`.
pub(crate) fn mask(pne_key: &AesKey, sample: &[u8; AES_BLOCK_SIZE]) -> Vec<u8> {
    let mut block = *sample;
    pne_key.encrypt(&mut block);
    block.to_vec()
}

/// AesBaseEncrypter.
pub struct AesBaseEncrypter {
    pub(crate) aead: AeadBaseEncrypter,
    pne_key: Option<AesKey>,
}

impl AesBaseEncrypter {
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
        if key.len() != self.aead.get_key_size() {
            apiclient_check::dfail!(&format!(
                "Invalid key size for header protection: {}",
                key.len()
            ));
            return false;
        }
        self.pne_key = AesKey::new(key);
        self.pne_key.is_some()
    }

    /// GenerateHeaderProtectionMask: the 16-byte mask of a 16-byte `sample`; none for another sample, or before
    /// the header protection key is set.
    pub fn generate_header_protection_mask(&self, sample: &[u8]) -> Vec<u8> {
        match (<&[u8; AES_BLOCK_SIZE]>::try_from(sample), &self.pne_key) {
            (Ok(sample), Some(pne_key)) => mask(pne_key, sample),
            _ => Vec::new(),
        }
    }

    /// GetConfidentialityLimit: 2^28 packets for AES-GCM with packets of at most 2^11 bytes (RFC 9001 §6.6 Limits
    /// on AEAD Usage).
    pub fn get_confidentiality_limit(&self) -> QuicPacketCount {
        const _: () = assert!(
            crate::quiche::quic::core::quic_constants::MAX_OUTGOING_PACKET_SIZE <= 2048,
            "This key limit requires limits on encryption payload sizes"
        );
        268435456
    }
}
