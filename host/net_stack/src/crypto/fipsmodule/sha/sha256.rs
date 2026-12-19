//! SHA-256 (FIPS 180-4 §6.2), as BoringSSL's crypto/fipsmodule/sha/sha256.cc.inc computes it, with SHA256()
//! from crypto/sha/sha256.cc. SHA-224, which nothing in the stack names, is not ported.

use crate::crypto::fipsmodule::digest::md32_common::{
    MD32_CBLOCK, Md32Ctx, Md32Traits, crypto_md32_final, crypto_md32_update,
};

/// SHA256_CBLOCK.
pub const SHA256_CBLOCK: usize = MD32_CBLOCK;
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
        Md32Ctx::new([
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ])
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

/// K256: FIPS 180-4 §4.2.2's constants.
pub static K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

// FIPS 180-4 §4.1.2.
const fn big_sigma0(x: u32) -> u32 {
    x.rotate_right(2) ^ x.rotate_right(13) ^ x.rotate_right(22)
}
const fn big_sigma1(x: u32) -> u32 {
    x.rotate_right(6) ^ x.rotate_right(11) ^ x.rotate_right(25)
}
const fn sigma0(x: u32) -> u32 {
    x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
}
const fn sigma1(x: u32) -> u32 {
    x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
}
const fn ch(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (!x & z)
}
const fn maj(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (x & z) ^ (y & z)
}

/// ROUND_00_15: one round with `t1` already holding the schedule word.
macro_rules! round_00_15 {
    ($k:expr, $t1:ident, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident) => {
        $t1 = $t1
            .wrapping_add($h)
            .wrapping_add(big_sigma1($e))
            .wrapping_add(ch($e, $f, $g))
            .wrapping_add($k);
        $h = big_sigma0($a).wrapping_add(maj($a, $b, $c));
        $d = $d.wrapping_add($t1);
        $h = $h.wrapping_add($t1);
    };
}

/// ROUND_16_63: the schedule's next word, in place in the 16-word window `x`, then the round.
macro_rules! round_16_63 {
    ($i:expr, $k:expr, $x:ident, $t1:ident,
     $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident) => {
        let s0 = sigma0($x[($i + 1) & 0x0f]);
        let s1 = sigma1($x[($i + 14) & 0x0f]);
        $x[$i & 0x0f] = $x[$i & 0x0f]
            .wrapping_add(s0)
            .wrapping_add(s1)
            .wrapping_add($x[($i + 9) & 0x0f]);
        $t1 = $x[$i & 0x0f];
        round_00_15!($k, $t1, $a, $b, $c, $d, $e, $f, $g, $h);
    };
}

/// The `i`th big-endian word of `block`.
fn load(block: &[u8; SHA256_CBLOCK], i: usize) -> u32 {
    u32::from_be_bytes(block.as_chunks::<4>().0[i])
}

/// sha256_block_data_order_nohw: the compression function over each block in turn, its first 16 rounds
/// unrolled and the other 48 in groups of eight, the working variables rotating through the round macros'
/// arguments.
pub fn sha256_block_data_order_nohw(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
    for block in blocks {
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        let mut t1: u32;
        let mut x = [0u32; 16];

        t1 = load(block, 0);
        x[0] = t1;
        round_00_15!(K256[0], t1, a, b, c, d, e, f, g, h);
        t1 = load(block, 1);
        x[1] = t1;
        round_00_15!(K256[1], t1, h, a, b, c, d, e, f, g);
        t1 = load(block, 2);
        x[2] = t1;
        round_00_15!(K256[2], t1, g, h, a, b, c, d, e, f);
        t1 = load(block, 3);
        x[3] = t1;
        round_00_15!(K256[3], t1, f, g, h, a, b, c, d, e);
        t1 = load(block, 4);
        x[4] = t1;
        round_00_15!(K256[4], t1, e, f, g, h, a, b, c, d);
        t1 = load(block, 5);
        x[5] = t1;
        round_00_15!(K256[5], t1, d, e, f, g, h, a, b, c);
        t1 = load(block, 6);
        x[6] = t1;
        round_00_15!(K256[6], t1, c, d, e, f, g, h, a, b);
        t1 = load(block, 7);
        x[7] = t1;
        round_00_15!(K256[7], t1, b, c, d, e, f, g, h, a);
        t1 = load(block, 8);
        x[8] = t1;
        round_00_15!(K256[8], t1, a, b, c, d, e, f, g, h);
        t1 = load(block, 9);
        x[9] = t1;
        round_00_15!(K256[9], t1, h, a, b, c, d, e, f, g);
        t1 = load(block, 10);
        x[10] = t1;
        round_00_15!(K256[10], t1, g, h, a, b, c, d, e, f);
        t1 = load(block, 11);
        x[11] = t1;
        round_00_15!(K256[11], t1, f, g, h, a, b, c, d, e);
        t1 = load(block, 12);
        x[12] = t1;
        round_00_15!(K256[12], t1, e, f, g, h, a, b, c, d);
        t1 = load(block, 13);
        x[13] = t1;
        round_00_15!(K256[13], t1, d, e, f, g, h, a, b, c);
        t1 = load(block, 14);
        x[14] = t1;
        round_00_15!(K256[14], t1, c, d, e, f, g, h, a, b);
        t1 = load(block, 15);
        x[15] = t1;
        round_00_15!(K256[15], t1, b, c, d, e, f, g, h, a);

        for (n, k) in K256.as_chunks::<8>().0.iter().enumerate().skip(2) {
            let i = 8 * n;
            round_16_63!(i, k[0], x, t1, a, b, c, d, e, f, g, h);
            round_16_63!(i + 1, k[1], x, t1, h, a, b, c, d, e, f, g);
            round_16_63!(i + 2, k[2], x, t1, g, h, a, b, c, d, e, f);
            round_16_63!(i + 3, k[3], x, t1, f, g, h, a, b, c, d, e);
            round_16_63!(i + 4, k[4], x, t1, e, f, g, h, a, b, c, d);
            round_16_63!(i + 5, k[5], x, t1, d, e, f, g, h, a, b, c);
            round_16_63!(i + 6, k[6], x, t1, c, d, e, f, g, h, a, b);
            round_16_63!(i + 7, k[7], x, t1, b, c, d, e, f, g, h, a);
        }

        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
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
