//! quiche/quic/core/crypto/aead_base_encrypter.cc at ac027f30: packet protection with an AEAD, the nonce the IV
//! XORed with the packet number left-padded to the IV's length (RFC 9001 §5.3 AEAD Usage). Only the IETF nonce
//! construction is ported: gQUIC's nonce prefix (SetNoncePrefix, GetNoncePrefix) is not.

use aes_gcm::aead::{AeadInOut, KeyInit};
use aes_gcm::{Aes128Gcm, Aes256Gcm};
use chacha20poly1305::ChaCha20Poly1305;

/// kMaxKeySize and kMaxNonceSize.
pub const MAX_KEY_SIZE: usize = 32;
pub const MAX_NONCE_SIZE: usize = 12;

/// The AEAD tag every IETF QUIC packet protection algorithm appends (kAuthTagSize).
pub const AUTH_TAG_SIZE: usize = 16;

/// The EVP_AEAD a crypter seals with: EVP_aead_aes_128_gcm, EVP_aead_aes_256_gcm or EVP_aead_chacha20_poly1305.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AeadAlgorithm {
    Aes128Gcm,
    Aes256Gcm,
    ChaCha20Poly1305,
}

/// EVP_AEAD_CTX: an AEAD keyed. Its tag is AUTH_TAG_SIZE bytes, the only length the IETF crypters take.
pub(crate) enum EvpAeadCtx {
    Aes128Gcm(Box<Aes128Gcm>),
    Aes256Gcm(Box<Aes256Gcm>),
    ChaCha20Poly1305(Box<ChaCha20Poly1305>),
}

impl EvpAeadCtx {
    /// EVP_AEAD_CTX_init: None when `key` is not `algorithm`'s length.
    pub(crate) fn new(algorithm: AeadAlgorithm, key: &[u8]) -> Option<Self> {
        Some(match algorithm {
            AeadAlgorithm::Aes128Gcm => {
                Self::Aes128Gcm(Box::new(Aes128Gcm::new_from_slice(key).ok()?))
            }
            AeadAlgorithm::Aes256Gcm => {
                Self::Aes256Gcm(Box::new(Aes256Gcm::new_from_slice(key).ok()?))
            }
            AeadAlgorithm::ChaCha20Poly1305 => {
                Self::ChaCha20Poly1305(Box::new(ChaCha20Poly1305::new_from_slice(key).ok()?))
            }
        })
    }

    /// EVP_AEAD_CTX_seal in place: the first `plaintext_length` bytes of `output` encrypted, the tag after them.
    /// False when `output` has no room for the tag.
    pub(crate) fn seal(
        &self,
        nonce: &[u8; MAX_NONCE_SIZE],
        associated_data: &[u8],
        plaintext_length: usize,
        output: &mut [u8],
    ) -> bool {
        if output.len() < plaintext_length + AUTH_TAG_SIZE {
            return false;
        }
        let (plaintext, rest) = output.split_at_mut(plaintext_length);
        let nonce = (*nonce).into();
        let tag = match self {
            Self::Aes128Gcm(a) => {
                a.encrypt_inout_detached(&nonce, associated_data, plaintext.into())
            }
            Self::Aes256Gcm(a) => {
                a.encrypt_inout_detached(&nonce, associated_data, plaintext.into())
            }
            Self::ChaCha20Poly1305(a) => {
                a.encrypt_inout_detached(&nonce, associated_data, plaintext.into())
            }
        };
        let Ok(tag) = tag else {
            return false;
        };
        rest[..AUTH_TAG_SIZE].copy_from_slice(&tag);
        true
    }

    /// EVP_AEAD_CTX_open: `ciphertext`, tag last, decrypted into `output`; the plaintext's length, or None when
    /// it is not authentic, has no tag or does not fit `output`.
    pub(crate) fn open(
        &self,
        nonce: &[u8; MAX_NONCE_SIZE],
        associated_data: &[u8],
        ciphertext: &[u8],
        output: &mut [u8],
    ) -> Option<usize> {
        let plaintext_length = ciphertext.len().checked_sub(AUTH_TAG_SIZE)?;
        let (sealed, tag) = ciphertext.split_at(plaintext_length);
        let plaintext = output.get_mut(..plaintext_length)?;
        plaintext.copy_from_slice(sealed);
        let nonce = (*nonce).into();
        let tag = tag.try_into().expect("a 16-byte tag");
        let opened = match self {
            Self::Aes128Gcm(a) => {
                a.decrypt_inout_detached(&nonce, associated_data, plaintext.into(), tag)
            }
            Self::Aes256Gcm(a) => {
                a.decrypt_inout_detached(&nonce, associated_data, plaintext.into(), tag)
            }
            Self::ChaCha20Poly1305(a) => {
                a.decrypt_inout_detached(&nonce, associated_data, plaintext.into(), tag)
            }
        };
        opened.ok().map(|()| plaintext_length)
    }
}

/// The nonce of `packet_number`: `iv` with the packet number, big endian, XORed into its last 8 bytes.
pub(crate) fn packet_nonce(iv: &[u8; MAX_NONCE_SIZE], packet_number: u64) -> [u8; MAX_NONCE_SIZE] {
    let mut nonce = *iv;
    let prefix_len = MAX_NONCE_SIZE - 8;
    for (byte, pn_byte) in nonce[prefix_len..]
        .iter_mut()
        .zip(packet_number.to_be_bytes())
    {
        *byte ^= pn_byte;
    }
    nonce
}

/// AeadBaseEncrypter: an IETF QUIC encrypter's AEAD, key and IV.
pub struct AeadBaseEncrypter {
    algorithm: AeadAlgorithm,
    key_size: usize,
    auth_tag_size: usize,
    nonce_size: usize,
    key: Vec<u8>,
    iv: [u8; MAX_NONCE_SIZE],
    ctx: Option<EvpAeadCtx>,
}

impl AeadBaseEncrypter {
    pub fn new(
        algorithm: AeadAlgorithm,
        key_size: usize,
        auth_tag_size: usize,
        nonce_size: usize,
    ) -> Self {
        assert!(key_size <= MAX_KEY_SIZE, "key size too big");
        assert_eq!(
            MAX_NONCE_SIZE, nonce_size,
            "an IETF nonce is the IV's length"
        );
        assert_eq!(
            AUTH_TAG_SIZE, auth_tag_size,
            "an IETF crypter's tag is 16 bytes"
        );
        Self {
            algorithm,
            key_size,
            auth_tag_size,
            nonce_size,
            key: Vec::new(),
            iv: [0; MAX_NONCE_SIZE],
            ctx: None,
        }
    }

    /// SetKey: false when `key` is not the algorithm's length, which its caller derived and so is a bug.
    pub fn set_key(&mut self, key: &[u8]) -> bool {
        debug_assert_eq!(self.key_size, key.len(), "a key of the AEAD's length");
        if key.len() != self.key_size {
            return false;
        }
        self.key = key.to_vec();
        self.ctx = EvpAeadCtx::new(self.algorithm, key);
        self.ctx.is_some()
    }

    /// SetIV: false when `iv` is not the nonce's length, which its caller derived and so is a bug.
    pub fn set_iv(&mut self, iv: &[u8]) -> bool {
        debug_assert_eq!(self.nonce_size, iv.len(), "an IV of the nonce's length");
        let Ok(iv) = <[u8; MAX_NONCE_SIZE]>::try_from(iv) else {
            return false;
        };
        self.iv = iv;
        true
    }

    /// Encrypt: the first `plaintext_length` bytes of `output` sealed with `nonce` in place, the tag after them.
    pub fn encrypt(
        &self,
        nonce: &[u8; MAX_NONCE_SIZE],
        associated_data: &[u8],
        plaintext_length: usize,
        output: &mut [u8],
    ) -> bool {
        self.ctx
            .as_ref()
            .is_some_and(|ctx| ctx.seal(nonce, associated_data, plaintext_length, output))
    }

    /// EncryptPacket: QuicEncrypter::encrypt_packet with the packet's nonce.
    pub fn encrypt_packet(
        &self,
        packet_number: u64,
        associated_data: &[u8],
        plaintext_length: usize,
        output: &mut [u8],
    ) -> Option<usize> {
        let ciphertext_size = self.get_ciphertext_size(plaintext_length);
        if output.len() < ciphertext_size {
            return None;
        }
        let nonce = packet_nonce(&self.iv, packet_number);
        self.encrypt(&nonce, associated_data, plaintext_length, output)
            .then_some(ciphertext_size)
    }

    pub fn get_key_size(&self) -> usize {
        self.key_size
    }

    pub fn get_iv_size(&self) -> usize {
        self.nonce_size
    }

    pub fn get_max_plaintext_size(&self, ciphertext_size: usize) -> usize {
        ciphertext_size - ciphertext_size.min(self.auth_tag_size)
    }

    pub fn get_ciphertext_size(&self, plaintext_size: usize) -> usize {
        plaintext_size + self.auth_tag_size
    }

    /// GetKey, which the tests read.
    pub fn get_key(&self) -> &[u8] {
        &self.key
    }
}
