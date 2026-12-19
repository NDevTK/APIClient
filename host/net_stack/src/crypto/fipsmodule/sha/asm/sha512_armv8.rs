//! crypto/fipsmodule/sha/asm/sha512-armv8.pl's SHA-256 and SHA-512 block functions as core::arch intrinsics,
//! instruction for instruction with the perlasm output: the ARMv8 SHA-256 extension path and the ARMv8.2
//! SHA-512 extension path. Rust names the SHA-256 instructions' target feature `sha2` and the SHA-512 ones'
//! `sha3`. The SHA-512 perlasm's software pipelining (loading the next block during the last rounds) is
//! scheduling, left to the compiler.

use core::arch::aarch64::{
    uint8x16_t, uint32x4_t, uint64x2_t, vaddq_u32, vaddq_u64, vdupq_n_u64, vextq_u64,
    vgetq_lane_u64, vreinterpretq_u8_u64, vreinterpretq_u32_u8, vreinterpretq_u32_u64,
    vreinterpretq_u64_u8, vreinterpretq_u64_u32, vrev32q_u8, vrev64q_u8, vsetq_lane_u64,
    vsha256h2q_u32, vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vsha512h2q_u64, vsha512hq_u64,
    vsha512su0q_u64, vsha512su1q_u64,
};

use crate::crypto::fipsmodule::sha::sha256::{K256, SHA256_CBLOCK};
use crate::crypto::fipsmodule::sha::sha512::{K512, SHA512_CBLOCK};

/// A register of the two words `lo` and `hi`, the form ld1 of 16 bytes takes without a raw pointer: the
/// compiler emits the one load.
#[inline]
#[target_feature(enable = "neon")]
fn u64x2(lo: u64, hi: u64) -> uint64x2_t {
    vsetq_lane_u64::<1>(hi, vdupq_n_u64(lo))
}

/// ld1 of 16 bytes.
#[inline]
#[target_feature(enable = "neon")]
fn ld1(bytes: &[u8; 16]) -> uint8x16_t {
    let v = u128::from_le_bytes(*bytes);
    vreinterpretq_u8_u64(u64x2(v as u64, (v >> 64) as u64))
}

/// st1 of a register of two words.
#[inline]
#[target_feature(enable = "neon")]
fn st1(v: uint64x2_t) -> [u64; 2] {
    [vgetq_lane_u64::<0>(v), vgetq_lane_u64::<1>(v)]
}

/// The four round constants K256[4i..4i+4], the row `ld1 {W.4s},[Ktbl],#16` reads.
#[inline]
#[target_feature(enable = "neon")]
fn k256q(i: usize) -> uint32x4_t {
    let k = &K256[4 * i..4 * i + 4];
    vreinterpretq_u32_u64(u64x2(
        u64::from(k[0]) | (u64::from(k[1]) << 32),
        u64::from(k[2]) | (u64::from(k[3]) << 32),
    ))
}

/// The two round constants K512[2i..2i+2], the row `ld1 {W.2d},[Ktbl],#16` reads.
#[inline]
#[target_feature(enable = "neon")]
fn k512q(i: usize) -> uint64x2_t {
    u64x2(K512[2 * i], K512[2 * i + 1])
}

/// sha256_block_data_order_hw: the state as ABCD and EFGH, four rounds per sha256h and sha256h2 pair, the
/// schedule in four registers with sha256su0 and sha256su1.
#[target_feature(enable = "neon,sha2")]
pub fn sha256_block_data_order_hw(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
    let pair = |i: usize| u64::from(state[i]) | (u64::from(state[i + 1]) << 32);
    let mut abcd = vreinterpretq_u32_u64(u64x2(pair(0), pair(2)));
    let mut efgh = vreinterpretq_u32_u64(u64x2(pair(4), pair(6)));

    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut msg: [uint32x4_t; 4] = [
            vreinterpretq_u32_u8(vrev32q_u8(ld1(&m[0]))),
            vreinterpretq_u32_u8(vrev32q_u8(ld1(&m[1]))),
            vreinterpretq_u32_u8(vrev32q_u8(ld1(&m[2]))),
            vreinterpretq_u32_u8(vrev32q_u8(ld1(&m[3]))),
        ];
        let mut w0 = k256q(0);
        let mut w1: uint32x4_t;
        let mut abcd_: uint32x4_t;
        let abcd_save = abcd;
        let efgh_save = efgh;

        w1 = k256q(1);
        w0 = vaddq_u32(w0, msg[0]);
        msg[0] = vsha256su0q_u32(msg[0], msg[1]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);
        msg[0] = vsha256su1q_u32(msg[0], msg[2], msg[3]);
        w0 = k256q(2);
        w1 = vaddq_u32(w1, msg[1]);
        msg[1] = vsha256su0q_u32(msg[1], msg[2]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);
        msg[1] = vsha256su1q_u32(msg[1], msg[3], msg[0]);
        w1 = k256q(3);
        w0 = vaddq_u32(w0, msg[2]);
        msg[2] = vsha256su0q_u32(msg[2], msg[3]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);
        msg[2] = vsha256su1q_u32(msg[2], msg[0], msg[1]);
        w0 = k256q(4);
        w1 = vaddq_u32(w1, msg[3]);
        msg[3] = vsha256su0q_u32(msg[3], msg[0]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);
        msg[3] = vsha256su1q_u32(msg[3], msg[1], msg[2]);
        w1 = k256q(5);
        w0 = vaddq_u32(w0, msg[0]);
        msg[0] = vsha256su0q_u32(msg[0], msg[1]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);
        msg[0] = vsha256su1q_u32(msg[0], msg[2], msg[3]);
        w0 = k256q(6);
        w1 = vaddq_u32(w1, msg[1]);
        msg[1] = vsha256su0q_u32(msg[1], msg[2]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);
        msg[1] = vsha256su1q_u32(msg[1], msg[3], msg[0]);
        w1 = k256q(7);
        w0 = vaddq_u32(w0, msg[2]);
        msg[2] = vsha256su0q_u32(msg[2], msg[3]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);
        msg[2] = vsha256su1q_u32(msg[2], msg[0], msg[1]);
        w0 = k256q(8);
        w1 = vaddq_u32(w1, msg[3]);
        msg[3] = vsha256su0q_u32(msg[3], msg[0]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);
        msg[3] = vsha256su1q_u32(msg[3], msg[1], msg[2]);
        w1 = k256q(9);
        w0 = vaddq_u32(w0, msg[0]);
        msg[0] = vsha256su0q_u32(msg[0], msg[1]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);
        msg[0] = vsha256su1q_u32(msg[0], msg[2], msg[3]);
        w0 = k256q(10);
        w1 = vaddq_u32(w1, msg[1]);
        msg[1] = vsha256su0q_u32(msg[1], msg[2]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);
        msg[1] = vsha256su1q_u32(msg[1], msg[3], msg[0]);
        w1 = k256q(11);
        w0 = vaddq_u32(w0, msg[2]);
        msg[2] = vsha256su0q_u32(msg[2], msg[3]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);
        msg[2] = vsha256su1q_u32(msg[2], msg[0], msg[1]);
        w0 = k256q(12);
        w1 = vaddq_u32(w1, msg[3]);
        msg[3] = vsha256su0q_u32(msg[3], msg[0]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);
        msg[3] = vsha256su1q_u32(msg[3], msg[1], msg[2]);

        w1 = k256q(13);
        w0 = vaddq_u32(w0, msg[0]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);

        w0 = k256q(14);
        w1 = vaddq_u32(w1, msg[1]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);

        w1 = k256q(15);
        w0 = vaddq_u32(w0, msg[2]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w0);
        efgh = vsha256h2q_u32(efgh, abcd_, w0);

        w1 = vaddq_u32(w1, msg[3]);
        abcd_ = abcd;
        abcd = vsha256hq_u32(abcd, efgh, w1);
        efgh = vsha256h2q_u32(efgh, abcd_, w1);

        abcd = vaddq_u32(abcd, abcd_save);
        efgh = vaddq_u32(efgh, efgh_save);
    }

    let [a, b] = st1(vreinterpretq_u64_u32(abcd));
    let [c, d] = st1(vreinterpretq_u64_u32(efgh));
    for (i, v) in [a, b, c, d].into_iter().enumerate() {
        state[2 * i] = v as u32;
        state[2 * i + 1] = (v >> 32) as u32;
    }
}

/// sha512_block_data_order_hw: the state as AB, CD, EF and GH, two rounds per sha512h and sha512h2 pair with
/// the five state registers permuted after each, the schedule in eight registers with sha512su0 and
/// sha512su1.
#[target_feature(enable = "neon,sha3")]
pub fn sha512_block_data_order_hw(state: &mut [u64; 8], blocks: &[[u8; SHA512_CBLOCK]]) {
    let mut h = [
        u64x2(state[0], state[1]),
        u64x2(state[2], state[3]),
        u64x2(state[4], state[5]),
        u64x2(state[6], state[7]),
        vdupq_n_u64(0),
    ];

    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut msg: [uint64x2_t; 8] = [
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[0]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[1]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[2]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[3]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[4]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[5]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[6]))),
            vreinterpretq_u64_u8(vrev64q_u8(ld1(&m[7]))),
        ];
        let mut w0 = k512q(0);
        let mut w1: uint64x2_t;
        let (mut fg, mut de, mut m9_10): (uint64x2_t, uint64x2_t, uint64x2_t);
        let saved = [h[0], h[1], h[2], h[3]]; // AB, CD, EF, GH

        // Rounds 0-63, two a step, each step's schedule eight steps ahead; after each step the state
        // registers take the perlasm's @H = (@H[3], @H[0], @H[4], @H[2], @H[1]), written out per step.
        w0 = vaddq_u64(w0, msg[0]);
        w1 = k512q(1);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w0); // "T1 + H + K512[i]"
        msg[0] = vsha512su0q_u64(msg[0], msg[1]);
        m9_10 = vextq_u64::<1>(msg[4], msg[5]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[0] = vsha512su1q_u64(msg[0], msg[7], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w1 = vaddq_u64(w1, msg[1]);
        w0 = k512q(2);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w1); // "T1 + H + K512[i]"
        msg[1] = vsha512su0q_u64(msg[1], msg[2]);
        m9_10 = vextq_u64::<1>(msg[5], msg[6]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[1] = vsha512su1q_u64(msg[1], msg[0], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w0 = vaddq_u64(w0, msg[2]);
        w1 = k512q(3);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w0); // "T1 + H + K512[i]"
        msg[2] = vsha512su0q_u64(msg[2], msg[3]);
        m9_10 = vextq_u64::<1>(msg[6], msg[7]);
        h[4] = vsha512hq_u64(h[4], fg, de);
        msg[2] = vsha512su1q_u64(msg[2], msg[1], m9_10);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w1 = vaddq_u64(w1, msg[3]);
        w0 = k512q(4);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w1); // "T1 + H + K512[i]"
        msg[3] = vsha512su0q_u64(msg[3], msg[4]);
        m9_10 = vextq_u64::<1>(msg[7], msg[0]);
        h[1] = vsha512hq_u64(h[1], fg, de);
        msg[3] = vsha512su1q_u64(msg[3], msg[2], m9_10);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w0 = vaddq_u64(w0, msg[4]);
        w1 = k512q(5);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w0); // "T1 + H + K512[i]"
        msg[4] = vsha512su0q_u64(msg[4], msg[5]);
        m9_10 = vextq_u64::<1>(msg[0], msg[1]);
        h[0] = vsha512hq_u64(h[0], fg, de);
        msg[4] = vsha512su1q_u64(msg[4], msg[3], m9_10);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w1 = vaddq_u64(w1, msg[5]);
        w0 = k512q(6);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w1); // "T1 + H + K512[i]"
        msg[5] = vsha512su0q_u64(msg[5], msg[6]);
        m9_10 = vextq_u64::<1>(msg[1], msg[2]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[5] = vsha512su1q_u64(msg[5], msg[4], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w0 = vaddq_u64(w0, msg[6]);
        w1 = k512q(7);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w0); // "T1 + H + K512[i]"
        msg[6] = vsha512su0q_u64(msg[6], msg[7]);
        m9_10 = vextq_u64::<1>(msg[2], msg[3]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[6] = vsha512su1q_u64(msg[6], msg[5], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w1 = vaddq_u64(w1, msg[7]);
        w0 = k512q(8);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w1); // "T1 + H + K512[i]"
        msg[7] = vsha512su0q_u64(msg[7], msg[0]);
        m9_10 = vextq_u64::<1>(msg[3], msg[4]);
        h[4] = vsha512hq_u64(h[4], fg, de);
        msg[7] = vsha512su1q_u64(msg[7], msg[6], m9_10);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w0 = vaddq_u64(w0, msg[0]);
        w1 = k512q(9);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w0); // "T1 + H + K512[i]"
        msg[0] = vsha512su0q_u64(msg[0], msg[1]);
        m9_10 = vextq_u64::<1>(msg[4], msg[5]);
        h[1] = vsha512hq_u64(h[1], fg, de);
        msg[0] = vsha512su1q_u64(msg[0], msg[7], m9_10);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w1 = vaddq_u64(w1, msg[1]);
        w0 = k512q(10);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w1); // "T1 + H + K512[i]"
        msg[1] = vsha512su0q_u64(msg[1], msg[2]);
        m9_10 = vextq_u64::<1>(msg[5], msg[6]);
        h[0] = vsha512hq_u64(h[0], fg, de);
        msg[1] = vsha512su1q_u64(msg[1], msg[0], m9_10);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w0 = vaddq_u64(w0, msg[2]);
        w1 = k512q(11);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w0); // "T1 + H + K512[i]"
        msg[2] = vsha512su0q_u64(msg[2], msg[3]);
        m9_10 = vextq_u64::<1>(msg[6], msg[7]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[2] = vsha512su1q_u64(msg[2], msg[1], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w1 = vaddq_u64(w1, msg[3]);
        w0 = k512q(12);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w1); // "T1 + H + K512[i]"
        msg[3] = vsha512su0q_u64(msg[3], msg[4]);
        m9_10 = vextq_u64::<1>(msg[7], msg[0]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[3] = vsha512su1q_u64(msg[3], msg[2], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w0 = vaddq_u64(w0, msg[4]);
        w1 = k512q(13);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w0); // "T1 + H + K512[i]"
        msg[4] = vsha512su0q_u64(msg[4], msg[5]);
        m9_10 = vextq_u64::<1>(msg[0], msg[1]);
        h[4] = vsha512hq_u64(h[4], fg, de);
        msg[4] = vsha512su1q_u64(msg[4], msg[3], m9_10);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w1 = vaddq_u64(w1, msg[5]);
        w0 = k512q(14);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w1); // "T1 + H + K512[i]"
        msg[5] = vsha512su0q_u64(msg[5], msg[6]);
        m9_10 = vextq_u64::<1>(msg[1], msg[2]);
        h[1] = vsha512hq_u64(h[1], fg, de);
        msg[5] = vsha512su1q_u64(msg[5], msg[4], m9_10);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w0 = vaddq_u64(w0, msg[6]);
        w1 = k512q(15);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w0); // "T1 + H + K512[i]"
        msg[6] = vsha512su0q_u64(msg[6], msg[7]);
        m9_10 = vextq_u64::<1>(msg[2], msg[3]);
        h[0] = vsha512hq_u64(h[0], fg, de);
        msg[6] = vsha512su1q_u64(msg[6], msg[5], m9_10);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w1 = vaddq_u64(w1, msg[7]);
        w0 = k512q(16);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w1); // "T1 + H + K512[i]"
        msg[7] = vsha512su0q_u64(msg[7], msg[0]);
        m9_10 = vextq_u64::<1>(msg[3], msg[4]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[7] = vsha512su1q_u64(msg[7], msg[6], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w0 = vaddq_u64(w0, msg[0]);
        w1 = k512q(17);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w0); // "T1 + H + K512[i]"
        msg[0] = vsha512su0q_u64(msg[0], msg[1]);
        m9_10 = vextq_u64::<1>(msg[4], msg[5]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[0] = vsha512su1q_u64(msg[0], msg[7], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w1 = vaddq_u64(w1, msg[1]);
        w0 = k512q(18);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w1); // "T1 + H + K512[i]"
        msg[1] = vsha512su0q_u64(msg[1], msg[2]);
        m9_10 = vextq_u64::<1>(msg[5], msg[6]);
        h[4] = vsha512hq_u64(h[4], fg, de);
        msg[1] = vsha512su1q_u64(msg[1], msg[0], m9_10);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w0 = vaddq_u64(w0, msg[2]);
        w1 = k512q(19);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w0); // "T1 + H + K512[i]"
        msg[2] = vsha512su0q_u64(msg[2], msg[3]);
        m9_10 = vextq_u64::<1>(msg[6], msg[7]);
        h[1] = vsha512hq_u64(h[1], fg, de);
        msg[2] = vsha512su1q_u64(msg[2], msg[1], m9_10);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w1 = vaddq_u64(w1, msg[3]);
        w0 = k512q(20);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w1); // "T1 + H + K512[i]"
        msg[3] = vsha512su0q_u64(msg[3], msg[4]);
        m9_10 = vextq_u64::<1>(msg[7], msg[0]);
        h[0] = vsha512hq_u64(h[0], fg, de);
        msg[3] = vsha512su1q_u64(msg[3], msg[2], m9_10);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w0 = vaddq_u64(w0, msg[4]);
        w1 = k512q(21);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w0); // "T1 + H + K512[i]"
        msg[4] = vsha512su0q_u64(msg[4], msg[5]);
        m9_10 = vextq_u64::<1>(msg[0], msg[1]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[4] = vsha512su1q_u64(msg[4], msg[3], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w1 = vaddq_u64(w1, msg[5]);
        w0 = k512q(22);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w1); // "T1 + H + K512[i]"
        msg[5] = vsha512su0q_u64(msg[5], msg[6]);
        m9_10 = vextq_u64::<1>(msg[1], msg[2]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[5] = vsha512su1q_u64(msg[5], msg[4], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w0 = vaddq_u64(w0, msg[6]);
        w1 = k512q(23);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w0); // "T1 + H + K512[i]"
        msg[6] = vsha512su0q_u64(msg[6], msg[7]);
        m9_10 = vextq_u64::<1>(msg[2], msg[3]);
        h[4] = vsha512hq_u64(h[4], fg, de);
        msg[6] = vsha512su1q_u64(msg[6], msg[5], m9_10);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w1 = vaddq_u64(w1, msg[7]);
        w0 = k512q(24);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w1); // "T1 + H + K512[i]"
        msg[7] = vsha512su0q_u64(msg[7], msg[0]);
        m9_10 = vextq_u64::<1>(msg[3], msg[4]);
        h[1] = vsha512hq_u64(h[1], fg, de);
        msg[7] = vsha512su1q_u64(msg[7], msg[6], m9_10);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w0 = vaddq_u64(w0, msg[0]);
        w1 = k512q(25);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w0); // "T1 + H + K512[i]"
        msg[0] = vsha512su0q_u64(msg[0], msg[1]);
        m9_10 = vextq_u64::<1>(msg[4], msg[5]);
        h[0] = vsha512hq_u64(h[0], fg, de);
        msg[0] = vsha512su1q_u64(msg[0], msg[7], m9_10);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w1 = vaddq_u64(w1, msg[1]);
        w0 = k512q(26);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w1); // "T1 + H + K512[i]"
        msg[1] = vsha512su0q_u64(msg[1], msg[2]);
        m9_10 = vextq_u64::<1>(msg[5], msg[6]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[1] = vsha512su1q_u64(msg[1], msg[0], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w0 = vaddq_u64(w0, msg[2]);
        w1 = k512q(27);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w0); // "T1 + H + K512[i]"
        msg[2] = vsha512su0q_u64(msg[2], msg[3]);
        m9_10 = vextq_u64::<1>(msg[6], msg[7]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[2] = vsha512su1q_u64(msg[2], msg[1], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w1 = vaddq_u64(w1, msg[3]);
        w0 = k512q(28);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w1); // "T1 + H + K512[i]"
        msg[3] = vsha512su0q_u64(msg[3], msg[4]);
        m9_10 = vextq_u64::<1>(msg[7], msg[0]);
        h[4] = vsha512hq_u64(h[4], fg, de);
        msg[3] = vsha512su1q_u64(msg[3], msg[2], m9_10);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w0 = vaddq_u64(w0, msg[4]);
        w1 = k512q(29);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w0); // "T1 + H + K512[i]"
        msg[4] = vsha512su0q_u64(msg[4], msg[5]);
        m9_10 = vextq_u64::<1>(msg[0], msg[1]);
        h[1] = vsha512hq_u64(h[1], fg, de);
        msg[4] = vsha512su1q_u64(msg[4], msg[3], m9_10);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w1 = vaddq_u64(w1, msg[5]);
        w0 = k512q(30);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w1); // "T1 + H + K512[i]"
        msg[5] = vsha512su0q_u64(msg[5], msg[6]);
        m9_10 = vextq_u64::<1>(msg[1], msg[2]);
        h[0] = vsha512hq_u64(h[0], fg, de);
        msg[5] = vsha512su1q_u64(msg[5], msg[4], m9_10);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w0 = vaddq_u64(w0, msg[6]);
        w1 = k512q(31);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w0); // "T1 + H + K512[i]"
        msg[6] = vsha512su0q_u64(msg[6], msg[7]);
        m9_10 = vextq_u64::<1>(msg[2], msg[3]);
        h[3] = vsha512hq_u64(h[3], fg, de);
        msg[6] = vsha512su1q_u64(msg[6], msg[5], m9_10);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w1 = vaddq_u64(w1, msg[7]);
        w0 = k512q(32);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w1); // "T1 + H + K512[i]"
        msg[7] = vsha512su0q_u64(msg[7], msg[0]);
        m9_10 = vextq_u64::<1>(msg[3], msg[4]);
        h[2] = vsha512hq_u64(h[2], fg, de);
        msg[7] = vsha512su1q_u64(msg[7], msg[6], m9_10);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);

        // Rounds 64-79.
        w1 = k512q(33);
        w0 = vaddq_u64(w0, msg[0]);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w0); // "T1 + H + K512[i]"
        h[4] = vsha512hq_u64(h[4], fg, de);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w0 = k512q(34);
        w1 = vaddq_u64(w1, msg[1]);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w1); // "T1 + H + K512[i]"
        h[1] = vsha512hq_u64(h[1], fg, de);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w1 = k512q(35);
        w0 = vaddq_u64(w0, msg[2]);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w0); // "T1 + H + K512[i]"
        h[0] = vsha512hq_u64(h[0], fg, de);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);
        w0 = k512q(36);
        w1 = vaddq_u64(w1, msg[3]);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[2], h[3]);
        de = vextq_u64::<1>(h[1], h[2]);
        h[3] = vaddq_u64(h[3], w1); // "T1 + H + K512[i]"
        h[3] = vsha512hq_u64(h[3], fg, de);
        h[4] = vaddq_u64(h[1], h[3]); // "D + T1"
        h[3] = vsha512h2q_u64(h[3], h[1], h[0]);
        w1 = k512q(37);
        w0 = vaddq_u64(w0, msg[4]);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[4], h[2]);
        de = vextq_u64::<1>(h[0], h[4]);
        h[2] = vaddq_u64(h[2], w0); // "T1 + H + K512[i]"
        h[2] = vsha512hq_u64(h[2], fg, de);
        h[1] = vaddq_u64(h[0], h[2]); // "D + T1"
        h[2] = vsha512h2q_u64(h[2], h[0], h[3]);
        w0 = k512q(38);
        w1 = vaddq_u64(w1, msg[5]);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[1], h[4]);
        de = vextq_u64::<1>(h[3], h[1]);
        h[4] = vaddq_u64(h[4], w1); // "T1 + H + K512[i]"
        h[4] = vsha512hq_u64(h[4], fg, de);
        h[0] = vaddq_u64(h[3], h[4]); // "D + T1"
        h[4] = vsha512h2q_u64(h[4], h[3], h[2]);
        w1 = k512q(39);
        w0 = vaddq_u64(w0, msg[6]);
        w0 = vextq_u64::<1>(w0, w0);
        fg = vextq_u64::<1>(h[0], h[1]);
        de = vextq_u64::<1>(h[2], h[0]);
        h[1] = vaddq_u64(h[1], w0); // "T1 + H + K512[i]"
        h[1] = vsha512hq_u64(h[1], fg, de);
        h[3] = vaddq_u64(h[2], h[1]); // "D + T1"
        h[1] = vsha512h2q_u64(h[1], h[2], h[4]);
        w1 = vaddq_u64(w1, msg[7]);
        w1 = vextq_u64::<1>(w1, w1);
        fg = vextq_u64::<1>(h[3], h[0]);
        de = vextq_u64::<1>(h[4], h[3]);
        h[0] = vaddq_u64(h[0], w1); // "T1 + H + K512[i]"
        h[0] = vsha512hq_u64(h[0], fg, de);
        h[2] = vaddq_u64(h[4], h[0]); // "D + T1"
        h[0] = vsha512h2q_u64(h[0], h[4], h[1]);

        // Forty steps permute @H back to the identity.
        for (r, s) in h.iter_mut().zip(saved) {
            *r = vaddq_u64(*r, s); // accumulate
        }
    }

    for (i, r) in h[..4].iter().enumerate() {
        let [lo, hi] = st1(*r);
        state[2 * i] = lo;
        state[2 * i + 1] = hi;
    }
}
