//! crypto/chacha/asm/chacha-armv8.pl's ChaCha20_ctr32_neon as core::arch intrinsics: each register holds one word of the state of four
//! blocks. The Perl runs another block in the integer registers between them, which is not ported.

use core::arch::aarch64::{
    uint32x4_t, vaddq_u32, vdupq_n_u32, veorq_u8, veorq_u32, vld1q_u8, vld1q_u32, vqtbl1q_u8,
    vreinterpretq_u8_u32, vreinterpretq_u16_u32, vreinterpretq_u32_u8, vreinterpretq_u32_u16,
    vrev32q_u16, vshlq_n_u32, vsriq_n_u32, vst1q_u8, vtrn1q_u32, vtrn1q_u64, vtrn2q_u32,
    vtrn2q_u64,
};
use core::arch::aarch64::{vreinterpretq_u8_u64, vreinterpretq_u64_u32};

use crate::chacha::{CHACHA_BLOCK_SIZE, round_pair};

/// ChaCha20_ctr32_neon of four blocks.
#[target_feature(enable = "neon")]
pub fn xor_4_blocks(input: &[u32; 16], inout: &mut [[u8; CHACHA_BLOCK_SIZE]; 4]) {
    /// .Lrot24: the shuffle that turns each word left by 8 bits.
    const ROT8: [u8; 16] = [3, 0, 1, 2, 7, 4, 5, 6, 11, 8, 9, 10, 15, 12, 13, 14];
    const COUNTERS: [u32; 4] = [0, 1, 2, 3];
    // SAFETY: each array is 16 bytes, and neither load asks for an alignment past its element's.
    let (rot8, counters) = unsafe { (vld1q_u8(ROT8.as_ptr()), vld1q_u32(COUNTERS.as_ptr())) };
    let mut start: [uint32x4_t; 16] = input.map(|word| vdupq_n_u32(word));
    start[12] = vaddq_u32(start[12], counters);
    let mut x = start;
    for _ in 0..10 {
        round_pair(|a, b, c, d| {
            x[a] = vaddq_u32(x[a], x[b]);
            let t = vreinterpretq_u16_u32(veorq_u32(x[d], x[a]));
            x[d] = vreinterpretq_u32_u16(vrev32q_u16(t));
            x[c] = vaddq_u32(x[c], x[d]);
            let t = veorq_u32(x[b], x[c]);
            x[b] = vsriq_n_u32::<20>(vshlq_n_u32::<12>(t), t);
            x[a] = vaddq_u32(x[a], x[b]);
            let t = vreinterpretq_u8_u32(veorq_u32(x[d], x[a]));
            x[d] = vreinterpretq_u32_u8(vqtbl1q_u8(t, rot8));
            x[c] = vaddq_u32(x[c], x[d]);
            let t = veorq_u32(x[b], x[c]);
            x[b] = vsriq_n_u32::<25>(vshlq_n_u32::<7>(t), t);
        });
    }
    for (x, start) in x.iter_mut().zip(start) {
        *x = vaddq_u32(*x, start);
    }
    for (quarter, words) in x.as_chunks::<4>().0.iter().enumerate() {
        let [a, b, c, d] = *words;
        let even = [vtrn1q_u32(a, b), vtrn1q_u32(c, d)].map(|x| vreinterpretq_u64_u32(x));
        let odd = [vtrn2q_u32(a, b), vtrn2q_u32(c, d)].map(|x| vreinterpretq_u64_u32(x));
        let keystream = [
            vtrn1q_u64(even[0], even[1]),
            vtrn1q_u64(odd[0], odd[1]),
            vtrn2q_u64(even[0], even[1]),
            vtrn2q_u64(odd[0], odd[1]),
        ];
        for (block, keystream) in inout.iter_mut().zip(keystream) {
            let bytes = &mut block.as_chunks_mut::<16>().0[quarter];
            // SAFETY: `bytes` is 16 bytes, which need no alignment.
            unsafe {
                let text = vld1q_u8(bytes.as_ptr());
                vst1q_u8(
                    bytes.as_mut_ptr(),
                    veorq_u8(text, vreinterpretq_u8_u64(keystream)),
                );
            }
        }
    }
}
