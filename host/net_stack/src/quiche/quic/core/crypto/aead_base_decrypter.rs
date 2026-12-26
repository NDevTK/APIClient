//! quiche/quic/core/crypto/aead_base_decrypter.cc at ac027f30: packet protection's removal with an AEAD, the
//! nonce made as the encrypter makes it (RFC 9001 §5.3 AEAD Usage). Only the IETF nonce construction is ported:
//! gQUIC's nonce prefix and its preliminary key with the diversification nonce are not.

use super::aead_base_encrypter::{AUTH_TAG_SIZE, MAX_KEY_SIZE, MAX_NONCE_SIZE, packet_nonce};
use crate::crypto::fipsmodule::cipher::{EvpAead, EvpAeadCtx};

/// AeadBaseDecrypter: an IETF QUIC decrypter's AEAD, key and IV.
pub struct AeadBaseDecrypter {
    algorithm: EvpAead,
    key_size: usize,
    auth_tag_size: usize,
    nonce_size: usize,
    key: Vec<u8>,
    iv: [u8; MAX_NONCE_SIZE],
    ctx: Option<EvpAeadCtx>,
}

impl AeadBaseDecrypter {
    pub fn new(
        algorithm: EvpAead,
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

    /// DecryptPacket: QuicDecrypter::decrypt_packet with the packet's nonce. A ciphertext shorter than the tag,
    /// or one that is not authentic, gives None; so does a decrypter with no key.
    pub fn decrypt_packet(
        &self,
        packet_number: u64,
        associated_data: &[u8],
        ciphertext: &[u8],
        output: &mut [u8],
    ) -> Option<usize> {
        if ciphertext.len() < self.auth_tag_size {
            return None;
        }
        let nonce = packet_nonce(&self.iv, packet_number);
        let (sealed, tag) = ciphertext.split_last_chunk::<AUTH_TAG_SIZE>()?;
        let plaintext = output.get_mut(..sealed.len())?;
        plaintext.copy_from_slice(sealed);
        let ctx = self.ctx.as_ref()?;
        ctx.open(&nonce, associated_data, plaintext, tag)
            .then_some(sealed.len())
    }

    pub fn get_key_size(&self) -> usize {
        self.key_size
    }

    pub fn get_iv_size(&self) -> usize {
        self.nonce_size
    }

    /// GetKey, which the tests read.
    pub fn get_key(&self) -> &[u8] {
        &self.key
    }
}
