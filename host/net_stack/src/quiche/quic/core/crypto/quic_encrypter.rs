//! quiche/quic/core/crypto/quic_encrypter.h at 0b2bc13f: an encrypter of packets and of their headers'
//! protection mask. Create and CreateFromCipherSuite land with the AEADs they create. EncryptPacket encrypts in
//! place: quiche's callers either do so (EncryptInPlace) or copy the plaintext to the output first
//! (EncryptPayload), and a Rust slice cannot be both the plaintext and the output.

use super::quic_crypter::QuicCrypter;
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
}
