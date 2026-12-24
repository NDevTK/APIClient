//! SHA-1 (FIPS 180-4 §6.1), as BoringSSL's crypto/fipsmodule/sha/sha1.cc.inc computes it, with SHA1() and
//! SHA1_Transform from crypto/sha/sha1.cc. The portable compression is the `sha` crate's.

use crate::crypto::fipsmodule::digest::md32_common::{
    Md32Ctx, Md32Traits, crypto_md32_final, crypto_md32_update,
};

pub use sha::sha1::{SHA_CBLOCK, SHA1_INITIAL, sha1_block_data_order_nohw};

/// SHA_DIGEST_LENGTH.
pub const SHA_DIGEST_LENGTH: usize = 20;

/// SHA1Traits: md32_common.h's parameters for SHA-1.
pub struct Sha1Traits;

impl Md32Traits for Sha1Traits {
    type State = [u32; 5];
    fn hash_blocks(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
        sha1_block_data_order(state, blocks);
    }
}

/// SHA_CTX.
pub type ShaCtx = Md32Ctx<Sha1Traits>;

impl ShaCtx {
    /// SHA1_Init: FIPS 180-4 §5.3.1's initial hash value.
    pub const fn sha1_init() -> Self {
        Md32Ctx::new(SHA1_INITIAL)
    }

    /// SHA1_Update.
    pub fn sha1_update(&mut self, data: &[u8]) {
        crypto_md32_update(self, data);
    }

    /// SHA1_Final. Taking the context by value stands for the cleanse that follows it.
    pub fn sha1_final(mut self) -> [u8; SHA_DIGEST_LENGTH] {
        crypto_md32_final(&mut self);
        sha1_output_state(&self.h)
    }

    /// SHA1_Transform: runs the block function on `block` alone, with no padding and no length count.
    pub fn sha1_transform(&mut self, block: &[u8; SHA_CBLOCK]) {
        sha1_block_data_order(&mut self.h, core::slice::from_ref(block));
    }
}

/// SHA1: the digest of `data`.
pub fn sha1(data: &[u8]) -> [u8; SHA_DIGEST_LENGTH] {
    let mut ctx = ShaCtx::sha1_init();
    ctx.sha1_update(data);
    ctx.sha1_final()
}

/// sha1_output_state: the chaining value as the big-endian digest.
pub fn sha1_output_state(h: &[u32; 5]) -> [u8; SHA_DIGEST_LENGTH] {
    let mut out = [0u8; SHA_DIGEST_LENGTH];
    for (o, h) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *o = h.to_be_bytes();
    }
    out
}

/// sha1_block_data_order: the first block function internal.h's order finds the CPU capable of.
fn sha1_block_data_order(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    #[cfg(target_arch = "x86_64")]
    {
        use super::asm::sha1_x86_64 as asm;
        use super::internal::*;
        if sha1_hw_capable() {
            // SAFETY: sha1_hw_capable checked the SHA extensions and SSSE3.
            return unsafe { asm::sha1_block_data_order_hw(state, blocks) };
        }
        if sha1_avx2_capable() {
            // SAFETY: sha1_avx2_capable checked AVX2, BMI1 and BMI2.
            return unsafe { asm::sha1_block_data_order_avx2(state, blocks) };
        }
        if sha1_avx_capable() {
            // SAFETY: sha1_avx_capable checked AVX.
            return unsafe { asm::sha1_block_data_order_avx(state, blocks) };
        }
        if sha1_ssse3_capable() {
            // SAFETY: sha1_ssse3_capable checked SSSE3.
            return unsafe { asm::sha1_block_data_order_ssse3(state, blocks) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    if super::internal::sha1_hw_capable() {
        // SAFETY: sha1_hw_capable checked the SHA-1 instructions, which Rust's `sha2` feature names.
        return unsafe { super::asm::sha1_armv8::sha1_block_data_order_hw(state, blocks) };
    }
    sha1_block_data_order_nohw(state, blocks);
}
