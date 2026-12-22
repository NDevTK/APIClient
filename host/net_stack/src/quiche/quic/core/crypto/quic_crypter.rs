//! quiche/quic/core/crypto/quic_crypter.h at ac027f30: what packet protection's encrypters and decrypters share,
//! the keys RFC 9001 §5.1 Packet Protection Keys derives. Only IETF QUIC's nonce construction is ported: the
//! packet protection IV XORed with the packet number (RFC 9001 §5.3 AEAD Usage). SetNoncePrefix,
//! SetNoncePrefixOrIV and GetNoncePrefixSize are gQUIC's nonce prefix, which Chrome's client never uses.

pub trait QuicCrypter {
    /// Sets the AEAD key, the client or server write key; false when it does not suit the algorithm.
    fn set_key(&mut self, key: &[u8]) -> bool;
    /// Sets the packet protection IV the nonce is made from; false when it does not suit the algorithm.
    fn set_iv(&mut self, iv: &[u8]) -> bool;
    /// Sets the header protection key (RFC 9001 §5.4 Header Protection); false when it does not suit.
    fn set_header_protection_key(&mut self, key: &[u8]) -> bool;
    /// The bytes of key, and of IV, the algorithm takes, which the key schedule derives.
    fn get_key_size(&self) -> usize;
    fn get_iv_size(&self) -> usize;
}
