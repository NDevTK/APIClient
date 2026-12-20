//! quiche/quic/core/crypto/quic_decrypter.h at 0b2bc13f: a decrypter of packets and of their headers' protection
//! mask. Create and CreateFromCipherSuite land with the AEADs they create. Not ported, as only gQUIC uses them:
//! SetPreliminaryKey, SetDiversificationNonce and DiversifyPreliminaryKey (the diversification nonce) and
//! GetNoncePrefix (the nonce prefix).

use super::quic_crypter::QuicCrypter;
use crate::quiche::quic::core::quic_data_reader::QuicDataReader;
use crate::quiche::quic::core::quic_types::QuicPacketCount;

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
}
