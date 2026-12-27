//! crypto/chacha/asm/chacha-x86_64.pl's ChaCha20_ctr32_ssse3_4x and ChaCha20_ctr32_avx2 as core::arch intrinsics: each register holds one
//! word of the state of four or of eight blocks. ChaCha20_ctr32_ssse3, a block in four registers, is not ported: four blocks in sixteen take
//! about the same time.

use core::arch::x86_64::{
    __m128i, __m256i, _mm_add_epi32, _mm_loadu_si128, _mm_or_si128, _mm_set_epi8, _mm_set_epi32,
    _mm_set1_epi32, _mm_shuffle_epi8, _mm_slli_epi32, _mm_srli_epi32, _mm_storeu_si128,
    _mm_unpackhi_epi32, _mm_unpackhi_epi64, _mm_unpacklo_epi32, _mm_unpacklo_epi64, _mm_xor_si128,
    _mm256_add_epi32, _mm256_broadcastsi128_si256, _mm256_loadu_si256, _mm256_or_si256,
    _mm256_permute2x128_si256, _mm256_set_epi32, _mm256_set1_epi32, _mm256_shuffle_epi8,
    _mm256_slli_epi32, _mm256_srli_epi32, _mm256_storeu_si256, _mm256_unpackhi_epi32,
    _mm256_unpackhi_epi64, _mm256_unpacklo_epi32, _mm256_unpacklo_epi64, _mm256_xor_si256,
};

use crate::chacha::{CHACHA_BLOCK_SIZE, round_pair};

/// .Lrot16 and .Lrot24: the shuffles that turn each word left by 16 and by 8 bits.
#[inline]
#[target_feature(enable = "ssse3")]
fn rotations() -> [__m128i; 2] {
    [
        _mm_set_epi8(13, 12, 15, 14, 9, 8, 11, 10, 5, 4, 7, 6, 1, 0, 3, 2),
        _mm_set_epi8(14, 13, 12, 15, 10, 9, 8, 11, 6, 5, 4, 7, 2, 1, 0, 3),
    ]
}

/// ChaCha20_ctr32_ssse3_4x of four blocks.
#[target_feature(enable = "ssse3")]
pub fn xor_4_blocks(input: &[u32; 16], inout: &mut [[u8; CHACHA_BLOCK_SIZE]; 4]) {
    let [rot16, rot8] = rotations();
    let mut start = input.map(|word| _mm_set1_epi32(word as i32));
    start[12] = _mm_add_epi32(start[12], _mm_set_epi32(3, 2, 1, 0));
    let mut x = start;
    for _ in 0..10 {
        round_pair(|a, b, c, d| {
            x[a] = _mm_add_epi32(x[a], x[b]);
            x[d] = _mm_shuffle_epi8(_mm_xor_si128(x[d], x[a]), rot16);
            x[c] = _mm_add_epi32(x[c], x[d]);
            let t = _mm_xor_si128(x[b], x[c]);
            x[b] = _mm_or_si128(_mm_slli_epi32::<12>(t), _mm_srli_epi32::<20>(t));
            x[a] = _mm_add_epi32(x[a], x[b]);
            x[d] = _mm_shuffle_epi8(_mm_xor_si128(x[d], x[a]), rot8);
            x[c] = _mm_add_epi32(x[c], x[d]);
            let t = _mm_xor_si128(x[b], x[c]);
            x[b] = _mm_or_si128(_mm_slli_epi32::<7>(t), _mm_srli_epi32::<25>(t));
        });
    }
    for (x, start) in x.iter_mut().zip(start) {
        *x = _mm_add_epi32(*x, start);
    }
    for (quarter, words) in x.as_chunks::<4>().0.iter().enumerate() {
        let [a, b, c, d] = *words;
        let (ab, cd) = (_mm_unpacklo_epi32(a, b), _mm_unpacklo_epi32(c, d));
        let (ab_high, cd_high) = (_mm_unpackhi_epi32(a, b), _mm_unpackhi_epi32(c, d));
        let keystream = [
            _mm_unpacklo_epi64(ab, cd),
            _mm_unpackhi_epi64(ab, cd),
            _mm_unpacklo_epi64(ab_high, cd_high),
            _mm_unpackhi_epi64(ab_high, cd_high),
        ];
        for (block, keystream) in inout.iter_mut().zip(keystream) {
            let bytes = &mut block.as_chunks_mut::<16>().0[quarter];
            // SAFETY: `bytes` is 16 bytes, and neither access asks for an alignment.
            unsafe {
                let text = _mm_loadu_si128(bytes.as_ptr().cast());
                _mm_storeu_si128(bytes.as_mut_ptr().cast(), _mm_xor_si128(text, keystream));
            }
        }
    }
}

/// ChaCha20_ctr32_avx2 of eight blocks.
#[target_feature(enable = "avx2")]
pub fn xor_8_blocks(input: &[u32; 16], inout: &mut [[u8; CHACHA_BLOCK_SIZE]; 8]) {
    let [rot16, rot8] = rotations().map(|by| _mm256_broadcastsi128_si256(by));
    let mut start = input.map(|word| _mm256_set1_epi32(word as i32));
    start[12] = _mm256_add_epi32(start[12], _mm256_set_epi32(7, 6, 5, 4, 3, 2, 1, 0));
    let mut x = start;
    for _ in 0..10 {
        round_pair(|a, b, c, d| {
            x[a] = _mm256_add_epi32(x[a], x[b]);
            x[d] = _mm256_shuffle_epi8(_mm256_xor_si256(x[d], x[a]), rot16);
            x[c] = _mm256_add_epi32(x[c], x[d]);
            let t = _mm256_xor_si256(x[b], x[c]);
            x[b] = _mm256_or_si256(_mm256_slli_epi32::<12>(t), _mm256_srli_epi32::<20>(t));
            x[a] = _mm256_add_epi32(x[a], x[b]);
            x[d] = _mm256_shuffle_epi8(_mm256_xor_si256(x[d], x[a]), rot8);
            x[c] = _mm256_add_epi32(x[c], x[d]);
            let t = _mm256_xor_si256(x[b], x[c]);
            x[b] = _mm256_or_si256(_mm256_slli_epi32::<7>(t), _mm256_srli_epi32::<25>(t));
        });
    }
    for (x, start) in x.iter_mut().zip(start) {
        *x = _mm256_add_epi32(*x, start);
    }
    for (half, words) in x.as_chunks::<8>().0.iter().enumerate() {
        let [first, second] = [0, 4].map(|at| {
            let (a, b, c, d) = (words[at], words[at + 1], words[at + 2], words[at + 3]);
            let (ab, cd) = (_mm256_unpacklo_epi32(a, b), _mm256_unpacklo_epi32(c, d));
            let (ab_high, cd_high) = (_mm256_unpackhi_epi32(a, b), _mm256_unpackhi_epi32(c, d));
            [
                _mm256_unpacklo_epi64(ab, cd),
                _mm256_unpackhi_epi64(ab, cd),
                _mm256_unpacklo_epi64(ab_high, cd_high),
                _mm256_unpackhi_epi64(ab_high, cd_high),
            ]
        });
        for (i, (first, second)) in first.into_iter().zip(second).enumerate() {
            let low = _mm256_permute2x128_si256::<0x20>(first, second);
            let high = _mm256_permute2x128_si256::<0x31>(first, second);
            xor32(&mut inout[i].as_chunks_mut::<32>().0[half], low);
            xor32(&mut inout[i + 4].as_chunks_mut::<32>().0[half], high);
        }
    }
}

#[inline]
#[target_feature(enable = "avx2")]
fn xor32(bytes: &mut [u8; 32], keystream: __m256i) {
    // SAFETY: `bytes` is 32 bytes, and neither access asks for an alignment.
    unsafe {
        let text = _mm256_loadu_si256(bytes.as_ptr().cast());
        _mm256_storeu_si256(bytes.as_mut_ptr().cast(), _mm256_xor_si256(text, keystream));
    }
}
