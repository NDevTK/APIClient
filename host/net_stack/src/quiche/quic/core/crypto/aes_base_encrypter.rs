//! quiche/quic/core/crypto/aes_base_encrypter.cc at ac027f30: an AES-GCM encrypter with AES-based header
//! protection, the mask the sample's AES-ECB encryption (RFC 9001 §5.4.3 AES-Based Header Protection).

use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes256};

use super::aead_base_encrypter::{AeadAlgorithm, AeadBaseEncrypter};
use crate::quiche::quic::core::quic_types::QuicPacketCount;

/// AES_BLOCK_SIZE, the sample's length.
pub const AES_BLOCK_SIZE: usize = 16;

/// The header protection key's AES key schedule (pne_key_).
pub(crate) enum AesHeaderProtectionKey {
    Aes128(Box<Aes128>),
    Aes256(Box<Aes256>),
}

impl AesHeaderProtectionKey {
    /// AES_set_encrypt_key: None for a key of neither 16 nor 32 bytes.
    pub(crate) fn new(key: &[u8]) -> Option<Self> {
        match key.len() {
            16 => Aes128::new_from_slice(key)
                .ok()
                .map(|k| Self::Aes128(Box::new(k))),
            32 => Aes256::new_from_slice(key)
                .ok()
                .map(|k| Self::Aes256(Box::new(k))),
            _ => None,
        }
    }

    /// AES_encrypt of one block: the mask of `sample`.
    pub(crate) fn mask(&self, sample: &[u8; AES_BLOCK_SIZE]) -> Vec<u8> {
        let mut block = Array::from(*sample);
        match self {
            Self::Aes128(k) => k.encrypt_block(&mut block),
            Self::Aes256(k) => k.encrypt_block(&mut block),
        }
        block.to_vec()
    }
}

/// AesBaseEncrypter.
pub struct AesBaseEncrypter {
    pub(crate) aead: AeadBaseEncrypter,
    pne_key: Option<AesHeaderProtectionKey>,
}

impl AesBaseEncrypter {
    pub fn new(
        algorithm: AeadAlgorithm,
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
        self.pne_key = AesHeaderProtectionKey::new(key);
        self.pne_key.is_some()
    }

    /// GenerateHeaderProtectionMask: the 16-byte mask of a 16-byte `sample`; none for another sample, or before
    /// the header protection key is set.
    pub fn generate_header_protection_mask(&self, sample: &[u8]) -> Vec<u8> {
        match (<&[u8; AES_BLOCK_SIZE]>::try_from(sample), &self.pne_key) {
            (Ok(sample), Some(pne_key)) => pne_key.mask(sample),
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
