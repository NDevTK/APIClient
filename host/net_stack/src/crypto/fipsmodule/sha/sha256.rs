//! SHA-256 (FIPS 180-4 §6.2), as BoringSSL's crypto/fipsmodule/sha/sha256.cc.inc computes it, with SHA256()
//! from crypto/sha/sha256.cc. SHA-224, which nothing in the stack names, is not ported. The portable
//! compression is the `sha` crate's.

use crate::crypto::fipsmodule::digest::md32_common::{
    Md32Ctx, Md32Traits, crypto_md32_final, crypto_md32_update,
};

pub use sha::sha256::{K256, SHA256_CBLOCK, SHA256_INITIAL, sha256_block_data_order_nohw};

/// SHA256_DIGEST_LENGTH.
pub const SHA256_DIGEST_LENGTH: usize = 32;

/// SHA256Traits: md32_common.h's parameters for SHA-256.
pub struct Sha256Traits;

impl Md32Traits for Sha256Traits {
    type State = [u32; 8];
    fn hash_blocks(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
        sha256_block_data_order(state, blocks);
    }
}

/// SHA256_CTX, whose md_len is always SHA256_DIGEST_LENGTH here.
pub type Sha256Ctx = Md32Ctx<Sha256Traits>;

impl Sha256Ctx {
    /// SHA256_Init: FIPS 180-4 §5.3.3's initial hash value.
    pub const fn sha256_init() -> Self {
        Md32Ctx::new(SHA256_INITIAL)
    }

    /// SHA256_Update.
    pub fn sha256_update(&mut self, data: &[u8]) {
        crypto_md32_update(self, data);
    }

    /// SHA256_Final (sha256_final_impl at SHA256_DIGEST_LENGTH). Taking the context by value stands for the
    /// cleanse that follows it.
    pub fn sha256_final(mut self) -> [u8; SHA256_DIGEST_LENGTH] {
        crypto_md32_final(&mut self);
        let mut out = [0u8; SHA256_DIGEST_LENGTH];
        for (o, h) in out.as_chunks_mut::<4>().0.iter_mut().zip(&self.h) {
            *o = h.to_be_bytes();
        }
        out
    }
}

/// SHA256: the digest of `data`.
pub fn sha256(data: &[u8]) -> [u8; SHA256_DIGEST_LENGTH] {
    let mut ctx = Sha256Ctx::sha256_init();
    ctx.sha256_update(data);
    ctx.sha256_final()
}

/// sha256_block_data_order: the first block function internal.h's order finds the CPU capable of.
fn sha256_block_data_order(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
    #[cfg(target_arch = "x86_64")]
    {
        use super::asm::sha512_x86_64 as asm;
        use super::internal::*;
        if sha256_hw_capable() {
            // SAFETY: sha256_hw_capable checked the SHA extensions and SSSE3.
            return unsafe { asm::sha256_block_data_order_hw(state, blocks) };
        }
        if sha256_avx_capable() {
            // SAFETY: sha256_avx_capable checked AVX.
            return unsafe { asm::sha256_block_data_order_avx(state, blocks) };
        }
        if sha256_ssse3_capable() {
            // SAFETY: sha256_ssse3_capable checked SSSE3.
            return unsafe { asm::sha256_block_data_order_ssse3(state, blocks) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    if super::internal::sha256_hw_capable() {
        // SAFETY: sha256_hw_capable checked the SHA-256 instructions, which Rust's `sha2` feature names.
        return unsafe { super::asm::sha512_armv8::sha256_block_data_order_hw(state, blocks) };
    }
    sha256_block_data_order_nohw(state, blocks);
}
