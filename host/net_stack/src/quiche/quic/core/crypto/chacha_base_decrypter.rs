//! quiche/quic/core/crypto/chacha_base_decrypter.cc at 0b2bc13f: a ChaCha20-Poly1305 decrypter with
//! ChaCha20-based header protection (RFC 9001 §5.4.4 ChaCha20-Based Header Protection).

use super::aead_base_decrypter::AeadBaseDecrypter;
use super::aead_base_encrypter::AeadAlgorithm;
use super::chacha_base_encrypter::{CHACHA_SAMPLE_SIZE, chacha_header_protection_mask};
use crate::quiche::quic::core::quic_data_reader::QuicDataReader;
use crate::quiche::quic::core::quic_types::QuicPacketCount;

/// ChaChaBaseDecrypter.
pub struct ChaChaBaseDecrypter {
    pub(crate) aead: AeadBaseDecrypter,
    pne_key: Option<[u8; 32]>,
}

impl ChaChaBaseDecrypter {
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
        let Ok(key) = <[u8; 32]>::try_from(key) else {
            apiclient_check::dfail!("Invalid key size for header protection");
            return false;
        };
        self.pne_key = Some(key);
        true
    }

    /// GenerateHeaderProtectionMask: the mask of the 16-byte sample read from `sample_reader`; none when fewer
    /// bytes remain, or before the header protection key is set.
    pub fn generate_header_protection_mask(
        &self,
        sample_reader: &mut QuicDataReader<'_>,
    ) -> Vec<u8> {
        let Some(sample) = sample_reader.read_string_piece(CHACHA_SAMPLE_SIZE) else {
            return Vec::new();
        };
        let sample = sample.try_into().expect("a 16-byte sample");
        self.pne_key.as_ref().map_or_else(Vec::new, |pne_key| {
            chacha_header_protection_mask(pne_key, sample)
        })
    }

    /// ChaCha20Poly1305TlsDecrypter::GetIntegrityLimit, the only ChaCha decrypter ported: 2^36 packets (RFC 9001
    /// §6.6 Limits on AEAD Usage).
    pub fn get_integrity_limit(&self) -> QuicPacketCount {
        const _: () = assert!(
            crate::quiche::quic::core::quic_constants::MAX_INCOMING_PACKET_SIZE < 16384,
            "This key limit requires limits on decryption payload sizes"
        );
        68719476736
    }
}
