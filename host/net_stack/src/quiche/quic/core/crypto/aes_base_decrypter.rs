//! quiche/quic/core/crypto/aes_base_decrypter.cc at ac027f30: an AES-GCM decrypter with AES-based header
//! protection (RFC 9001 §5.4.3 AES-Based Header Protection).

use super::aead_base_decrypter::AeadBaseDecrypter;
use super::aead_base_encrypter::AeadAlgorithm;
use super::aes_base_encrypter::{AES_BLOCK_SIZE, AesHeaderProtectionKey};
use crate::quiche::quic::core::quic_data_reader::QuicDataReader;
use crate::quiche::quic::core::quic_types::QuicPacketCount;

/// AesBaseDecrypter.
pub struct AesBaseDecrypter {
    pub(crate) aead: AeadBaseDecrypter,
    pne_key: Option<AesHeaderProtectionKey>,
}

impl AesBaseDecrypter {
    pub fn new(
        algorithm: AeadAlgorithm,
        key_size: usize,
        auth_tag_size: usize,
        nonce_size: usize,
    ) -> Self {
        Self {
            aead: AeadBaseDecrypter::new(algorithm, key_size, auth_tag_size, nonce_size),
            pne_key: None,
        }
    }

    /// SetHeaderProtectionKey: a key of the AEAD key's length, which its caller derived; another is a bug.
    pub fn set_header_protection_key(&mut self, key: &[u8]) -> bool {
        if key.len() != self.aead.get_key_size() {
            apiclient_check::dfail!("Invalid key size for header protection");
            return false;
        }
        self.pne_key = AesHeaderProtectionKey::new(key);
        self.pne_key.is_some()
    }

    /// GenerateHeaderProtectionMask: the mask of the 16-byte sample read from `sample_reader`; none when fewer
    /// bytes remain, or before the header protection key is set.
    pub fn generate_header_protection_mask(
        &self,
        sample_reader: &mut QuicDataReader<'_>,
    ) -> Vec<u8> {
        let Some(sample) = sample_reader.read_string_piece(AES_BLOCK_SIZE) else {
            return Vec::new();
        };
        let sample = sample.try_into().expect("a 16-byte sample");
        self.pne_key
            .as_ref()
            .map_or_else(Vec::new, |pne_key| pne_key.mask(sample))
    }

    /// GetIntegrityLimit: 2^57 packets for AES-GCM with packets of at most 2^11 bytes (RFC 9001 §6.6 Limits on
    /// AEAD Usage), the AES-128 limit applied to AES-256 too as RFC 9001 recommends.
    pub fn get_integrity_limit(&self) -> QuicPacketCount {
        const _: () = assert!(
            crate::quiche::quic::core::quic_constants::MAX_INCOMING_PACKET_SIZE <= 2048,
            "This key limit requires limits on decryption payload sizes"
        );
        144115188075855872
    }
}
