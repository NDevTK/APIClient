//! SHA-1 (FIPS 180-4 §6.1), as BoringSSL's crypto/fipsmodule/sha/sha1.cc.inc computes it, with SHA1() and
//! SHA1_Transform from crypto/sha/sha1.cc.

use crate::crypto::fipsmodule::digest::md32_common::{
    MD32_CBLOCK, Md32Ctx, Md32Traits, crypto_md32_final, crypto_md32_update,
};

/// SHA_CBLOCK.
pub const SHA_CBLOCK: usize = MD32_CBLOCK;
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
        Md32Ctx::new([0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0])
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

const K_00_19: u32 = 0x5a827999;
const K_20_39: u32 = 0x6ed9eba1;
const K_40_59: u32 = 0x8f1bbcdc;
const K_60_79: u32 = 0xca62c1d6;

// FIPS 180-4 §4.1.1's functions, in the forms Wei Dai simplified them to: Ch as ((c ^ d) & b) ^ d and Maj as
// (b & c) | ((b | c) & d).
const fn f_00_19(b: u32, c: u32, d: u32) -> u32 {
    ((c ^ d) & b) ^ d
}
const fn f_20_39(b: u32, c: u32, d: u32) -> u32 {
    b ^ c ^ d
}
const fn f_40_59(b: u32, c: u32, d: u32) -> u32 {
    (b & c) | ((b | c) & d)
}
const fn f_60_79(b: u32, c: u32, d: u32) -> u32 {
    f_20_39(b, c, d)
}

/// Xupdate: the message schedule's next word, written to both `a` and the schedule slot `ix`.
macro_rules! xupdate {
    ($a:ident, $ix:expr, $ia:expr, $ib:expr, $ic:expr, $id:expr) => {
        $a = ($ia ^ $ib ^ $ic ^ $id).rotate_left(1);
        $ix = $a;
    };
}

macro_rules! body_00_15 {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $xi:expr) => {
        $f = $xi
            .wrapping_add($e)
            .wrapping_add(K_00_19)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add(f_00_19($b, $c, $d));
        $b = $b.rotate_left(30);
    };
}

macro_rules! body_16_19 {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident,
     $xi:expr, $xa:expr, $xb:expr, $xc:expr, $xd:expr) => {
        xupdate!($f, $xi, $xa, $xb, $xc, $xd);
        $f = $f
            .wrapping_add($e)
            .wrapping_add(K_00_19)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add(f_00_19($b, $c, $d));
        $b = $b.rotate_left(30);
    };
}

macro_rules! body_20_31 {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident,
     $xi:expr, $xa:expr, $xb:expr, $xc:expr, $xd:expr) => {
        xupdate!($f, $xi, $xa, $xb, $xc, $xd);
        $f = $f
            .wrapping_add($e)
            .wrapping_add(K_20_39)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add(f_20_39($b, $c, $d));
        $b = $b.rotate_left(30);
    };
}

macro_rules! body_32_39 {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident,
     $xa:expr, $xb:expr, $xc:expr, $xd:expr) => {
        xupdate!($f, $xa, $xa, $xb, $xc, $xd);
        $f = $f
            .wrapping_add($e)
            .wrapping_add(K_20_39)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add(f_20_39($b, $c, $d));
        $b = $b.rotate_left(30);
    };
}

macro_rules! body_40_59 {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident,
     $xa:expr, $xb:expr, $xc:expr, $xd:expr) => {
        xupdate!($f, $xa, $xa, $xb, $xc, $xd);
        $f = $f
            .wrapping_add($e)
            .wrapping_add(K_40_59)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add(f_40_59($b, $c, $d));
        $b = $b.rotate_left(30);
    };
}

macro_rules! body_60_79 {
    ($a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident,
     $xa:expr, $xb:expr, $xc:expr, $xd:expr) => {
        xupdate!($f, $xa, $xa, $xb, $xc, $xd);
        $f = $xa
            .wrapping_add($e)
            .wrapping_add(K_60_79)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add(f_60_79($b, $c, $d));
        $b = $b.rotate_left(30);
    };
}

/// The `i`th big-endian word of `block`.
fn load(block: &[u8; SHA_CBLOCK], i: usize) -> u32 {
    u32::from_be_bytes(block.as_chunks::<4>().0[i])
}

/// sha1_block_data_order_nohw: the compression function over each block in turn, its 80 rounds unrolled with
/// the five working variables and the temporary rotating through the round macros' arguments.
pub fn sha1_block_data_order_nohw(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    for block in blocks {
        let [mut a, mut b, mut c, mut d, mut e] = *state;
        let mut t: u32;
        let mut x = [0u32; 16];

        x[0] = load(block, 0);
        x[1] = load(block, 1);
        body_00_15!(a, b, c, d, e, t, x[0]);
        x[2] = load(block, 2);
        body_00_15!(t, a, b, c, d, e, x[1]);
        x[3] = load(block, 3);
        body_00_15!(e, t, a, b, c, d, x[2]);
        x[4] = load(block, 4);
        body_00_15!(d, e, t, a, b, c, x[3]);
        x[5] = load(block, 5);
        body_00_15!(c, d, e, t, a, b, x[4]);
        x[6] = load(block, 6);
        body_00_15!(b, c, d, e, t, a, x[5]);
        x[7] = load(block, 7);
        body_00_15!(a, b, c, d, e, t, x[6]);
        x[8] = load(block, 8);
        body_00_15!(t, a, b, c, d, e, x[7]);
        x[9] = load(block, 9);
        body_00_15!(e, t, a, b, c, d, x[8]);
        x[10] = load(block, 10);
        body_00_15!(d, e, t, a, b, c, x[9]);
        x[11] = load(block, 11);
        body_00_15!(c, d, e, t, a, b, x[10]);
        x[12] = load(block, 12);
        body_00_15!(b, c, d, e, t, a, x[11]);
        x[13] = load(block, 13);
        body_00_15!(a, b, c, d, e, t, x[12]);
        x[14] = load(block, 14);
        body_00_15!(t, a, b, c, d, e, x[13]);
        x[15] = load(block, 15);
        body_00_15!(e, t, a, b, c, d, x[14]);
        body_00_15!(d, e, t, a, b, c, x[15]);
        body_16_19!(c, d, e, t, a, b, x[0], x[0], x[2], x[8], x[13]);
        body_16_19!(b, c, d, e, t, a, x[1], x[1], x[3], x[9], x[14]);
        body_16_19!(a, b, c, d, e, t, x[2], x[2], x[4], x[10], x[15]);
        body_16_19!(t, a, b, c, d, e, x[3], x[3], x[5], x[11], x[0]);
        body_20_31!(e, t, a, b, c, d, x[4], x[4], x[6], x[12], x[1]);
        body_20_31!(d, e, t, a, b, c, x[5], x[5], x[7], x[13], x[2]);
        body_20_31!(c, d, e, t, a, b, x[6], x[6], x[8], x[14], x[3]);
        body_20_31!(b, c, d, e, t, a, x[7], x[7], x[9], x[15], x[4]);
        body_20_31!(a, b, c, d, e, t, x[8], x[8], x[10], x[0], x[5]);
        body_20_31!(t, a, b, c, d, e, x[9], x[9], x[11], x[1], x[6]);
        body_20_31!(e, t, a, b, c, d, x[10], x[10], x[12], x[2], x[7]);
        body_20_31!(d, e, t, a, b, c, x[11], x[11], x[13], x[3], x[8]);
        body_20_31!(c, d, e, t, a, b, x[12], x[12], x[14], x[4], x[9]);
        body_20_31!(b, c, d, e, t, a, x[13], x[13], x[15], x[5], x[10]);
        body_20_31!(a, b, c, d, e, t, x[14], x[14], x[0], x[6], x[11]);
        body_20_31!(t, a, b, c, d, e, x[15], x[15], x[1], x[7], x[12]);
        body_32_39!(e, t, a, b, c, d, x[0], x[2], x[8], x[13]);
        body_32_39!(d, e, t, a, b, c, x[1], x[3], x[9], x[14]);
        body_32_39!(c, d, e, t, a, b, x[2], x[4], x[10], x[15]);
        body_32_39!(b, c, d, e, t, a, x[3], x[5], x[11], x[0]);
        body_32_39!(a, b, c, d, e, t, x[4], x[6], x[12], x[1]);
        body_32_39!(t, a, b, c, d, e, x[5], x[7], x[13], x[2]);
        body_32_39!(e, t, a, b, c, d, x[6], x[8], x[14], x[3]);
        body_32_39!(d, e, t, a, b, c, x[7], x[9], x[15], x[4]);
        body_40_59!(c, d, e, t, a, b, x[8], x[10], x[0], x[5]);
        body_40_59!(b, c, d, e, t, a, x[9], x[11], x[1], x[6]);
        body_40_59!(a, b, c, d, e, t, x[10], x[12], x[2], x[7]);
        body_40_59!(t, a, b, c, d, e, x[11], x[13], x[3], x[8]);
        body_40_59!(e, t, a, b, c, d, x[12], x[14], x[4], x[9]);
        body_40_59!(d, e, t, a, b, c, x[13], x[15], x[5], x[10]);
        body_40_59!(c, d, e, t, a, b, x[14], x[0], x[6], x[11]);
        body_40_59!(b, c, d, e, t, a, x[15], x[1], x[7], x[12]);
        body_40_59!(a, b, c, d, e, t, x[0], x[2], x[8], x[13]);
        body_40_59!(t, a, b, c, d, e, x[1], x[3], x[9], x[14]);
        body_40_59!(e, t, a, b, c, d, x[2], x[4], x[10], x[15]);
        body_40_59!(d, e, t, a, b, c, x[3], x[5], x[11], x[0]);
        body_40_59!(c, d, e, t, a, b, x[4], x[6], x[12], x[1]);
        body_40_59!(b, c, d, e, t, a, x[5], x[7], x[13], x[2]);
        body_40_59!(a, b, c, d, e, t, x[6], x[8], x[14], x[3]);
        body_40_59!(t, a, b, c, d, e, x[7], x[9], x[15], x[4]);
        body_40_59!(e, t, a, b, c, d, x[8], x[10], x[0], x[5]);
        body_40_59!(d, e, t, a, b, c, x[9], x[11], x[1], x[6]);
        body_40_59!(c, d, e, t, a, b, x[10], x[12], x[2], x[7]);
        body_40_59!(b, c, d, e, t, a, x[11], x[13], x[3], x[8]);
        body_60_79!(a, b, c, d, e, t, x[12], x[14], x[4], x[9]);
        body_60_79!(t, a, b, c, d, e, x[13], x[15], x[5], x[10]);
        body_60_79!(e, t, a, b, c, d, x[14], x[0], x[6], x[11]);
        body_60_79!(d, e, t, a, b, c, x[15], x[1], x[7], x[12]);
        body_60_79!(c, d, e, t, a, b, x[0], x[2], x[8], x[13]);
        body_60_79!(b, c, d, e, t, a, x[1], x[3], x[9], x[14]);
        body_60_79!(a, b, c, d, e, t, x[2], x[4], x[10], x[15]);
        body_60_79!(t, a, b, c, d, e, x[3], x[5], x[11], x[0]);
        body_60_79!(e, t, a, b, c, d, x[4], x[6], x[12], x[1]);
        body_60_79!(d, e, t, a, b, c, x[5], x[7], x[13], x[2]);
        body_60_79!(c, d, e, t, a, b, x[6], x[8], x[14], x[3]);
        body_60_79!(b, c, d, e, t, a, x[7], x[9], x[15], x[4]);
        body_60_79!(a, b, c, d, e, t, x[8], x[10], x[0], x[5]);
        body_60_79!(t, a, b, c, d, e, x[9], x[11], x[1], x[6]);
        body_60_79!(e, t, a, b, c, d, x[10], x[12], x[2], x[7]);
        body_60_79!(d, e, t, a, b, c, x[11], x[13], x[3], x[8]);
        body_60_79!(c, d, e, t, a, b, x[12], x[14], x[4], x[9]);
        body_60_79!(b, c, d, e, t, a, x[13], x[15], x[5], x[10]);
        body_60_79!(a, b, c, d, e, t, x[14], x[0], x[6], x[11]);
        body_60_79!(t, a, b, c, d, e, x[15], x[1], x[7], x[12]);

        state[0] = state[0].wrapping_add(e);
        state[1] = state[1].wrapping_add(t);
        state[2] = state[2].wrapping_add(a);
        state[3] = state[3].wrapping_add(b);
        state[4] = state[4].wrapping_add(c);
    }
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
