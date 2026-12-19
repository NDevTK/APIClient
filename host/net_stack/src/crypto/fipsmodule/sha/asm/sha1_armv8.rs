//! crypto/fipsmodule/sha/asm/sha1-armv8.pl's SHA-1 block function as core::arch intrinsics, instruction for
//! instruction with the perlasm output: the ARMv8 SHA-1 extension path. Rust names the SHA-1 and SHA-256
//! instructions one target feature, `sha2`.

use core::arch::aarch64::{
    uint8x16_t, vaddq_u32, vdupq_n_u32, vdupq_n_u64, vgetq_lane_u32, vgetq_lane_u64,
    vreinterpretq_u8_u64, vreinterpretq_u32_u8, vreinterpretq_u64_u32, vrev32q_u8, vsetq_lane_u64,
    vsha1cq_u32, vsha1h_u32, vsha1mq_u32, vsha1pq_u32, vsha1su0q_u32, vsha1su1q_u32,
};

use crate::crypto::fipsmodule::sha::sha1::SHA_CBLOCK;

/// ld1 of 16 bytes, without a raw pointer: the compiler emits the one load.
#[inline]
#[target_feature(enable = "neon")]
fn ld1(bytes: &[u8; 16]) -> uint8x16_t {
    let v = u128::from_le_bytes(*bytes);
    vreinterpretq_u8_u64(vsetq_lane_u64::<1>((v >> 64) as u64, vdupq_n_u64(v as u64)))
}

/// sha1_block_data_order_hw: A to D in one register and E apart, four rounds per sha1c, sha1p or sha1m, the
/// schedule in four registers with sha1su0 and sha1su1.
#[target_feature(enable = "neon,sha2")]
pub fn sha1_block_data_order_hw(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    // .Lconst: K_00_19, K_20_39, K_40_59 and K_60_79.
    let kxx = [0x5a827999, 0x6ed9eba1, 0x8f1bbcdc, 0xca62c1d6].map(|k| vdupq_n_u32(k));
    let mut abcd = {
        let lo = u64::from(state[0]) | (u64::from(state[1]) << 32);
        let hi = u64::from(state[2]) | (u64::from(state[3]) << 32);
        vreinterpretq_u32_u8(vreinterpretq_u8_u64(vsetq_lane_u64::<1>(
            hi,
            vdupq_n_u64(lo),
        )))
    };
    let mut e = state[4];

    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut msg = [0, 1, 2, 3].map(|i| vreinterpretq_u32_u8(vrev32q_u8(ld1(&m[i]))));

        let mut w0 = vaddq_u32(kxx[0], msg[0]);
        let abcd_save = abcd;

        let mut w1 = vaddq_u32(kxx[0], msg[1]);
        let mut e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd));
        abcd = vsha1cq_u32(abcd, e, w0); // 0
        w0 = vaddq_u32(kxx[0], msg[2]);
        msg[0] = vsha1su0q_u32(msg[0], msg[1], msg[2]);
        let mut e0: u32;

        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 1
        abcd = vsha1cq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[0], msg[3]);
        msg[0] = vsha1su1q_u32(msg[0], msg[3]);
        msg[1] = vsha1su0q_u32(msg[1], msg[2], msg[3]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 2
        abcd = vsha1cq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[0], msg[0]);
        msg[1] = vsha1su1q_u32(msg[1], msg[0]);
        msg[2] = vsha1su0q_u32(msg[2], msg[3], msg[0]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 3
        abcd = vsha1cq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[1], msg[1]);
        msg[2] = vsha1su1q_u32(msg[2], msg[1]);
        msg[3] = vsha1su0q_u32(msg[3], msg[0], msg[1]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 4
        abcd = vsha1cq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[1], msg[2]);
        msg[3] = vsha1su1q_u32(msg[3], msg[2]);
        msg[0] = vsha1su0q_u32(msg[0], msg[1], msg[2]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 5
        abcd = vsha1pq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[1], msg[3]);
        msg[0] = vsha1su1q_u32(msg[0], msg[3]);
        msg[1] = vsha1su0q_u32(msg[1], msg[2], msg[3]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 6
        abcd = vsha1pq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[1], msg[0]);
        msg[1] = vsha1su1q_u32(msg[1], msg[0]);
        msg[2] = vsha1su0q_u32(msg[2], msg[3], msg[0]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 7
        abcd = vsha1pq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[1], msg[1]);
        msg[2] = vsha1su1q_u32(msg[2], msg[1]);
        msg[3] = vsha1su0q_u32(msg[3], msg[0], msg[1]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 8
        abcd = vsha1pq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[2], msg[2]);
        msg[3] = vsha1su1q_u32(msg[3], msg[2]);
        msg[0] = vsha1su0q_u32(msg[0], msg[1], msg[2]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 9
        abcd = vsha1pq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[2], msg[3]);
        msg[0] = vsha1su1q_u32(msg[0], msg[3]);
        msg[1] = vsha1su0q_u32(msg[1], msg[2], msg[3]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 10
        abcd = vsha1mq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[2], msg[0]);
        msg[1] = vsha1su1q_u32(msg[1], msg[0]);
        msg[2] = vsha1su0q_u32(msg[2], msg[3], msg[0]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 11
        abcd = vsha1mq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[2], msg[1]);
        msg[2] = vsha1su1q_u32(msg[2], msg[1]);
        msg[3] = vsha1su0q_u32(msg[3], msg[0], msg[1]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 12
        abcd = vsha1mq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[2], msg[2]);
        msg[3] = vsha1su1q_u32(msg[3], msg[2]);
        msg[0] = vsha1su0q_u32(msg[0], msg[1], msg[2]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 13
        abcd = vsha1mq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[3], msg[3]);
        msg[0] = vsha1su1q_u32(msg[0], msg[3]);
        msg[1] = vsha1su0q_u32(msg[1], msg[2], msg[3]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 14
        abcd = vsha1mq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[3], msg[0]);
        msg[1] = vsha1su1q_u32(msg[1], msg[0]);
        msg[2] = vsha1su0q_u32(msg[2], msg[3], msg[0]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 15
        abcd = vsha1pq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[3], msg[1]);
        msg[2] = vsha1su1q_u32(msg[2], msg[1]);
        msg[3] = vsha1su0q_u32(msg[3], msg[0], msg[1]);
        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 16
        abcd = vsha1pq_u32(abcd, e0, w0);
        w0 = vaddq_u32(kxx[3], msg[2]);
        msg[3] = vsha1su1q_u32(msg[3], msg[2]);
        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 17
        abcd = vsha1pq_u32(abcd, e1, w1);
        w1 = vaddq_u32(kxx[3], msg[3]);

        e1 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 18
        abcd = vsha1pq_u32(abcd, e0, w0);

        e0 = vsha1h_u32(vgetq_lane_u32::<0>(abcd)); // 19
        abcd = vsha1pq_u32(abcd, e1, w1);

        e = e.wrapping_add(e0);

        abcd = vaddq_u32(abcd, abcd_save);
    }

    let v = vreinterpretq_u64_u32(abcd);
    let (lo, hi) = (vgetq_lane_u64::<0>(v), vgetq_lane_u64::<1>(v));
    *state = [
        lo as u32,
        (lo >> 32) as u32,
        hi as u32,
        (hi >> 32) as u32,
        e,
    ];
}
