//! quiche/quic/core/crypto/quic_encrypter.cc at ac027f30: an encrypter of packets and of their headers'
//! protection mask, and CreateFromCipherSuite. Create, which picks gQUIC's crypters by QuicTag, is not ported.
//! EncryptPacket encrypts in place: quiche's callers either do so (EncryptInPlace) or copy the plaintext to the
//! output first (EncryptPayload), and a Rust slice cannot be both the plaintext and the output.

use super::aes_128_gcm_encrypter::Aes128GcmEncrypter;
use super::aes_256_gcm_encrypter::Aes256GcmEncrypter;
use super::chacha20_poly1305_tls_encrypter::ChaCha20Poly1305TlsEncrypter;
use super::quic_crypter::QuicCrypter;
use super::quic_decrypter::{
    TLS1_3_CK_AES_128_GCM_SHA256, TLS1_3_CK_AES_256_GCM_SHA384, TLS1_3_CK_CHACHA20_POLY1305_SHA256,
};
use crate::quiche::quic::core::quic_types::QuicPacketCount;

pub trait QuicEncrypter: QuicCrypter {
    /// EncryptPacket: the first `plaintext_length` bytes of `output` encrypted in place, the nonce made from
    /// `packet_number` and `associated_data` authenticated, followed by the tag; `output`'s length is the most
    /// the ciphertext may take. The ciphertext's length, or None on failure.
    fn encrypt_packet(
        &mut self,
        packet_number: u64,
        associated_data: &[u8],
        plaintext_length: usize,
        output: &mut [u8],
    ) -> Option<usize>;
    /// The header protection mask for a `sample` of ciphertext: at least 5 bytes, or none on failure.
    fn generate_header_protection_mask(&mut self, sample: &[u8]) -> Vec<u8>;
    /// The longest plaintext whose ciphertext takes at most `ciphertext_size` bytes.
    fn get_max_plaintext_size(&self, ciphertext_size: usize) -> usize;
    /// The ciphertext length of a plaintext of `plaintext_size` bytes.
    fn get_ciphertext_size(&self, plaintext_size: usize) -> usize;
    /// How many packets this encrypter may encrypt (RFC 9001 §6.6 Limits on AEAD Usage).
    fn get_confidentiality_limit(&self) -> QuicPacketCount;
    /// GetKey: the key, which only tests read.
    fn get_key(&self) -> &[u8];
}

/// CreateFromCipherSuite: the encrypter of `cipher_suite`, an SSL_CIPHER_get_id value. A suite QUIC does not
/// use is the caller's bug: None on the release arm.
pub fn create_from_cipher_suite(cipher_suite: u32) -> Option<Box<dyn QuicEncrypter>> {
    match cipher_suite {
        TLS1_3_CK_AES_128_GCM_SHA256 => Some(Box::new(Aes128GcmEncrypter::new())),
        TLS1_3_CK_AES_256_GCM_SHA384 => Some(Box::new(Aes256GcmEncrypter::new())),
        TLS1_3_CK_CHACHA20_POLY1305_SHA256 => Some(Box::new(ChaCha20Poly1305TlsEncrypter::new())),
        _ => {
            apiclient_check::dfail!("TLS cipher suite is unknown to QUIC");
            None
        }
    }
}

/// QuicCrypter and QuicEncrypter for `$type`, a newtype over an AesBaseEncrypter or ChaChaBaseEncrypter, whose
/// methods it delegates to.
macro_rules! impl_quic_encrypter_via_base {
    ($type:ty) => {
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

        impl $crate::quiche::quic::core::crypto::quic_encrypter::QuicEncrypter for $type {
            fn encrypt_packet(
                &mut self,
                packet_number: u64,
                associated_data: &[u8],
                plaintext_length: usize,
                output: &mut [u8],
            ) -> Option<usize> {
                self.0
                    .aead
                    .encrypt_packet(packet_number, associated_data, plaintext_length, output)
            }
            fn generate_header_protection_mask(&mut self, sample: &[u8]) -> Vec<u8> {
                self.0.generate_header_protection_mask(sample)
            }
            fn get_max_plaintext_size(&self, ciphertext_size: usize) -> usize {
                self.0.aead.get_max_plaintext_size(ciphertext_size)
            }
            fn get_ciphertext_size(&self, plaintext_size: usize) -> usize {
                self.0.aead.get_ciphertext_size(plaintext_size)
            }
            fn get_confidentiality_limit(
                &self,
            ) -> $crate::quiche::quic::core::quic_types::QuicPacketCount {
                self.0.get_confidentiality_limit()
            }
            fn get_key(&self) -> &[u8] {
                self.0.aead.get_key()
            }
        }
    };
}
pub(crate) use impl_quic_encrypter_via_base;
