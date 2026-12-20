//! quiche/quic/core/crypto/quic_decrypter.cc at 0b2bc13f: a decrypter of packets and of their headers'
//! protection mask, and CreateFromCipherSuite. Not ported, as only gQUIC uses them: Create, which picks gQUIC's
//! crypters by QuicTag, SetPreliminaryKey, SetDiversificationNonce and DiversifyPreliminaryKey (the
//! diversification nonce) and GetNoncePrefix (the nonce prefix).

use super::aes_128_gcm_decrypter::Aes128GcmDecrypter;
use super::aes_256_gcm_decrypter::Aes256GcmDecrypter;
use super::chacha20_poly1305_tls_decrypter::ChaCha20Poly1305TlsDecrypter;
use super::quic_crypter::QuicCrypter;
use crate::quiche::quic::core::quic_data_reader::QuicDataReader;
use crate::quiche::quic::core::quic_types::QuicPacketCount;
use crate::ssl::ssl_aead_ctx::{
    TLS1_3_AES_128_GCM_SHA256, TLS1_3_AES_256_GCM_SHA384, TLS1_3_CHACHA20_POLY1305_SHA256,
};

pub trait QuicDecrypter: QuicCrypter {
    /// DecryptPacket: `ciphertext` decrypted into `output`, the nonce made from `packet_number` and
    /// `associated_data` authenticated; `output` is at least as long as `ciphertext`. The plaintext's length, or
    /// None when the ciphertext is not authentic or cannot be decrypted.
    fn decrypt_packet(
        &mut self,
        packet_number: u64,
        associated_data: &[u8],
        ciphertext: &[u8],
        output: &mut [u8],
    ) -> Option<usize>;
    /// GenerateHeaderProtectionMask: the header protection mask for a sample of ciphertext read from
    /// `sample_reader`, at least 5 bytes, or none on failure, a sample too short among them.
    fn generate_header_protection_mask(
        &mut self,
        sample_reader: &mut QuicDataReader<'_>,
    ) -> Vec<u8>;
    /// The cipher's ID, 0x03000000 ORed with its TLS cipher suite's two bytes.
    fn cipher_id(&self) -> u32;
    /// How many packets may fail to decrypt with this decrypter (RFC 9001 §6.6 Limits on AEAD Usage).
    fn get_integrity_limit(&self) -> QuicPacketCount;
    /// GetKey: the key, which only tests read.
    fn get_key(&self) -> &[u8];
}

/// TLS1_3_CK_*: SSL_CIPHER_get_id's values for the TLS 1.3 suites, 0x03000000 ORed with the suite's two bytes.
pub const TLS1_3_CK_AES_128_GCM_SHA256: u32 = 0x03000000 | TLS1_3_AES_128_GCM_SHA256 as u32;
pub const TLS1_3_CK_AES_256_GCM_SHA384: u32 = 0x03000000 | TLS1_3_AES_256_GCM_SHA384 as u32;
pub const TLS1_3_CK_CHACHA20_POLY1305_SHA256: u32 =
    0x03000000 | TLS1_3_CHACHA20_POLY1305_SHA256 as u32;

/// CreateFromCipherSuite: the decrypter of `cipher_suite`, an SSL_CIPHER_get_id value. A suite QUIC does not
/// use is the caller's bug: None on the release arm.
pub fn create_from_cipher_suite(cipher_suite: u32) -> Option<Box<dyn QuicDecrypter>> {
    match cipher_suite {
        TLS1_3_CK_AES_128_GCM_SHA256 => Some(Box::new(Aes128GcmDecrypter::new())),
        TLS1_3_CK_AES_256_GCM_SHA384 => Some(Box::new(Aes256GcmDecrypter::new())),
        TLS1_3_CK_CHACHA20_POLY1305_SHA256 => Some(Box::new(ChaCha20Poly1305TlsDecrypter::new())),
        _ => {
            apiclient_check::dfail!("TLS cipher suite is unknown to QUIC");
            None
        }
    }
}

/// QuicCrypter and QuicDecrypter for `$type`, a newtype over an AesBaseDecrypter or ChaChaBaseDecrypter, whose
/// methods it delegates to, with `$cipher_id`.
macro_rules! impl_quic_decrypter_via_base {
    ($type:ty, $cipher_id:expr) => {
        impl $crate::quiche::quic::core::crypto::quic_crypter::QuicCrypter for $type {
            fn set_key(&mut self, key: &[u8]) -> bool {
                self.0.aead.set_key(key)
            }
            fn set_iv(&mut self, iv: &[u8]) -> bool {
                self.0.aead.set_iv(iv)
            }
            fn set_header_protection_key(&mut self, key: &[u8]) -> bool {
                self.0.set_header_protection_key(key)
            }
            fn get_key_size(&self) -> usize {
                self.0.aead.get_key_size()
            }
            fn get_iv_size(&self) -> usize {
                self.0.aead.get_iv_size()
            }
        }

        impl $crate::quiche::quic::core::crypto::quic_decrypter::QuicDecrypter for $type {
            fn decrypt_packet(
                &mut self,
                packet_number: u64,
                associated_data: &[u8],
                ciphertext: &[u8],
                output: &mut [u8],
            ) -> Option<usize> {
                self.0
                    .aead
                    .decrypt_packet(packet_number, associated_data, ciphertext, output)
            }
            fn generate_header_protection_mask(
                &mut self,
                sample_reader: &mut $crate::quiche::quic::core::quic_data_reader::QuicDataReader<
                    '_,
                >,
            ) -> Vec<u8> {
                self.0.generate_header_protection_mask(sample_reader)
            }
            fn cipher_id(&self) -> u32 {
                $cipher_id
            }
            fn get_integrity_limit(
                &self,
            ) -> $crate::quiche::quic::core::quic_types::QuicPacketCount {
                self.0.get_integrity_limit()
            }
            fn get_key(&self) -> &[u8] {
                self.0.aead.get_key()
            }
        }
    };
}
pub(crate) use impl_quic_decrypter_via_base;
