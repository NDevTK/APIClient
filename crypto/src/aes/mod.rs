//! BoringSSL's crypto/fipsmodule/aes at 7968531b: AES (FIPS 197), its CBC and CTR modes and GCM (gcm.cc.inc), with the AES instructions of
//! the CPU where it has them and in constant time without them. The vector permutation AES of old CPUs (vpaes) is not ported: they run the
//! bitsliced one, which is as constant in time and slower. A key of 192 bits is not ported.

mod aes_nohw;
#[cfg(test)]
mod aes_test;
pub mod gcm;
mod gcm_nohw;
pub mod key_wrap;

use crate::asm::aes::AesHw;
use crate::mem::openssl_cleanse;

pub const AES_BLOCK_SIZE: usize = 16;

type Block = [u8; AES_BLOCK_SIZE];

/// AES_KEY: the round keys, in the form of the code that made them: the standard's bytes for the CPU's instructions and the compact
/// representation for aes_nohw. BoringSSL's OPENSSL_free wipes a freed context, and this wipes itself.
pub struct AesKey {
    pub(crate) rd_key: [Block; 15],
    pub(crate) rounds: usize,
    /// The CPU's instructions, where they made it.
    hw: Option<AesHw>,
}

impl Drop for AesKey {
    fn drop(&mut self) {
        openssl_cleanse(self.rd_key.as_flattened_mut());
    }
}

/// CRYPTO_xor16: `b` into `a`.
#[inline(always)]
fn xor16(a: &mut Block, b: &Block) {
    *a = (u128::from_ne_bytes(*a) ^ u128::from_ne_bytes(*b)).to_ne_bytes();
}

impl AesKey {
    pub(crate) fn empty(rounds: usize) -> AesKey {
        AesKey {
            rd_key: [[0; AES_BLOCK_SIZE]; 15],
            rounds,
            hw: None,
        }
    }

    /// AES_set_encrypt_key: none for a key of neither 16 nor 32 bytes. The same schedule decrypts.
    pub fn new(key: &[u8]) -> Option<AesKey> {
        AesKey::with(AesHw::detect(), key)
    }

    /// The same as a CPU without the instructions does it, for the check that it takes the same time for each key.
    pub fn portable(key: &[u8]) -> Option<AesKey> {
        AesKey::with(None, key)
    }

    fn with(hw: Option<AesHw>, key: &[u8]) -> Option<AesKey> {
        let made = if let Ok(key) = key.try_into() {
            match hw {
                Some(hw) => hw.set_encrypt_key_128(key),
                None => aes_nohw::setup_key_128(key),
            }
        } else {
            let key = key.try_into().ok()?;
            match hw {
                Some(hw) => hw.set_encrypt_key_256(key),
                None => aes_nohw::setup_key_256(key),
            }
        };
        let mut made = made;
        made.hw = hw;
        Some(made)
    }

    /// AES_encrypt.
    pub fn encrypt(&self, block: &mut Block) {
        match self.hw {
            Some(hw) => hw.encrypt(self, block),
            None => aes_nohw::encrypt(self, block),
        }
    }

    /// AES_decrypt.
    pub fn decrypt(&self, block: &mut Block) {
        self.cbc_decrypt(&[0; AES_BLOCK_SIZE], std::slice::from_mut(block));
    }

    /// aes_ctr32_encrypt_blocks: the blocks XORed with the encryptions of the counter blocks from `ivec` on, whose last 32 bits count and wrap.
    pub fn ctr32_encrypt_blocks(&self, ivec: &Block, blocks: &mut [Block]) {
        match self.hw {
            Some(hw) => hw.ctr32_encrypt_blocks(self, ivec, blocks),
            None => aes_nohw::ctr32_encrypt_blocks(self, ivec, blocks),
        }
    }

    /// CTR of whole blocks where the last `bits` bits of the counter block count, from 1 to 128, and wrap (SP 800-38A Appendix B.1 The Standard
    /// Incrementing Function): gives the counter block to go on from.
    pub fn ctr_encrypt_blocks(&self, ivec: &Block, bits: u32, blocks: &mut [Block]) -> Block {
        assert!((1..=128).contains(&bits), "{bits} bits of a counter block");
        let mask = u128::MAX >> (128 - bits);
        let mut counter = u128::from_be_bytes(*ivec);
        let mut blocks = blocks;
        while !blocks.is_empty() {
            // How many there are to where the last 32 bits wrap, or the counter where it is shorter.
            let low = mask.min(u128::from(u32::MAX));
            let count = blocks.len().min((low - (counter & low) + 1) as usize);
            let (now, rest) = blocks.split_at_mut(count);
            self.ctr32_encrypt_blocks(&counter.to_be_bytes(), now);
            counter = (counter & !mask) | (counter.wrapping_add(count as u128) & mask);
            blocks = rest;
        }
        counter.to_be_bytes()
    }

    /// AES_cbc_encrypt, encrypting whole blocks: gives the block to go on from.
    pub fn cbc_encrypt(&self, ivec: &Block, blocks: &mut [Block]) -> Block {
        match self.hw {
            Some(hw) => hw.cbc_encrypt(self, ivec, blocks),
            None => aes_nohw::cbc_encrypt(self, ivec, blocks),
        }
        *blocks.last().unwrap_or(ivec)
    }

    /// AES_cbc_encrypt, decrypting whole blocks: gives the block to go on from.
    pub fn cbc_decrypt(&self, ivec: &Block, blocks: &mut [Block]) -> Block {
        let last = *blocks.last().unwrap_or(ivec);
        match self.hw {
            Some(hw) => hw.cbc_decrypt(self, ivec, blocks),
            None => aes_nohw::cbc_decrypt(self, ivec, blocks),
        }
        last
    }
}
