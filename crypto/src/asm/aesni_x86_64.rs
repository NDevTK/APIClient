//! crypto/fipsmodule/aes/asm/aesni-x86_64.pl as core::arch intrinsics: AES with the AES-NI instructions, eight blocks at a time where they do
//! not wait for each other. A register is a block with its first byte lowest.

use core::arch::x86_64::{
    __m128i, _mm_add_epi32, _mm_aesdec_si128, _mm_aesdeclast_si128, _mm_aesenc_si128,
    _mm_aesenclast_si128, _mm_aesimc_si128, _mm_aeskeygenassist_si128, _mm_loadu_si128,
    _mm_set_epi32, _mm_set_epi64x, _mm_setzero_si128, _mm_shuffle_epi8, _mm_shuffle_epi32,
    _mm_slli_si128, _mm_storeu_si128, _mm_xor_si128,
};

use crate::aes::{AES_BLOCK_SIZE, AesKey};

/// The blocks that go through the rounds together.
pub const LANES: usize = 8;

#[inline]
#[target_feature(enable = "sse2")]
pub fn loadu(bytes: &[u8; AES_BLOCK_SIZE]) -> __m128i {
    // SAFETY: the reference is to 16 bytes that can be read, and movdqu asks for no alignment.
    unsafe { _mm_loadu_si128(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "sse2")]
pub fn storeu(bytes: &mut [u8; AES_BLOCK_SIZE], v: __m128i) {
    // SAFETY: the reference is to 16 bytes that can be written, and movdqu asks for no alignment.
    unsafe { _mm_storeu_si128(bytes.as_mut_ptr().cast(), v) }
}

/// The bytes of a register in the other order.
#[inline]
#[target_feature(enable = "ssse3")]
pub fn bswap(v: __m128i) -> __m128i {
    _mm_shuffle_epi8(v, _mm_set_epi64x(0x0001020304050607, 0x08090a0b0c0d0e0f))
}

/// Each word of a round key with those before it added, and the word that `assist` has in all four places.
#[inline]
#[target_feature(enable = "sse2")]
fn propagate(key: __m128i, assist: __m128i) -> __m128i {
    let key = _mm_xor_si128(key, _mm_slli_si128::<4>(key));
    let key = _mm_xor_si128(key, _mm_slli_si128::<8>(key));
    _mm_xor_si128(key, assist)
}

/// aes_hw_set_encrypt_key_base for 128 bits.
#[target_feature(enable = "aes,sse2")]
pub fn set_encrypt_key_128(key: &[u8; 16]) -> AesKey {
    let mut out = AesKey::empty(10);
    let mut round = loadu(key);
    storeu(&mut out.rd_key[0], round);
    macro_rules! rounds {
        ($($i:literal $rcon:literal),*) => {$(
            let assist = _mm_aeskeygenassist_si128::<$rcon>(round);
            round = propagate(round, _mm_shuffle_epi32::<0xff>(assist));
            storeu(&mut out.rd_key[$i], round);
        )*};
    }
    rounds!(1 0x01, 2 0x02, 3 0x04, 4 0x08, 5 0x10, 6 0x20, 7 0x40, 8 0x80, 9 0x1b, 10 0x36);
    out
}

/// aes_hw_set_encrypt_key_base for 256 bits: a round constant goes into every second round key.
#[target_feature(enable = "aes,sse2")]
pub fn set_encrypt_key_256(key: &[u8; 32]) -> AesKey {
    let mut out = AesKey::empty(14);
    let halves = key.as_chunks::<16>().0;
    let (mut even, mut odd) = (loadu(&halves[0]), loadu(&halves[1]));
    storeu(&mut out.rd_key[0], even);
    storeu(&mut out.rd_key[1], odd);
    macro_rules! rounds {
        ($($i:literal $rcon:literal),*) => {$(
            let assist = _mm_aeskeygenassist_si128::<$rcon>(odd);
            even = propagate(even, _mm_shuffle_epi32::<0xff>(assist));
            storeu(&mut out.rd_key[$i], even);
            let assist = _mm_aeskeygenassist_si128::<0>(even);
            odd = propagate(odd, _mm_shuffle_epi32::<0xaa>(assist));
            storeu(&mut out.rd_key[$i + 1], odd);
        )*};
    }
    rounds!(2 0x01, 4 0x02, 6 0x04, 8 0x08, 10 0x10, 12 0x20);
    let assist = _mm_aeskeygenassist_si128::<0x40>(odd);
    even = propagate(even, _mm_shuffle_epi32::<0xff>(assist));
    storeu(&mut out.rd_key[14], even);
    out
}

/// The round keys in registers, of which the first `rounds` + 1 are the key's.
#[inline]
#[target_feature(enable = "sse2")]
pub fn round_keys(key: &AesKey) -> [__m128i; 15] {
    let mut out = [_mm_setzero_si128(); 15];
    for (out, round_key) in out.iter_mut().zip(&key.rd_key) {
        *out = loadu(round_key);
    }
    out
}

#[inline]
#[target_feature(enable = "aes,sse2")]
pub fn encrypt_blocks<const N: usize>(
    keys: &[__m128i; 15],
    rounds: usize,
    mut blocks: [__m128i; N],
) -> [__m128i; N] {
    for block in &mut blocks {
        *block = _mm_xor_si128(*block, keys[0]);
    }
    for key in &keys[1..rounds] {
        for block in &mut blocks {
            *block = _mm_aesenc_si128(*block, *key);
        }
    }
    for block in &mut blocks {
        *block = _mm_aesenclast_si128(*block, keys[rounds]);
    }
    blocks
}

/// aes_hw_encrypt.
#[target_feature(enable = "aes,sse2")]
pub fn encrypt(key: &AesKey, block: &mut [u8; AES_BLOCK_SIZE]) {
    let [out] = encrypt_blocks(&round_keys(key), key.rounds, [loadu(block)]);
    storeu(block, out);
}

/// The next `N` counter blocks. The counter is kept with its bytes in the other order, so that its last word is the lowest.
#[inline]
#[target_feature(enable = "ssse3")]
pub fn counters<const N: usize>(ctr: &mut __m128i) -> [__m128i; N] {
    let mut out = [_mm_setzero_si128(); N];
    for out in &mut out {
        *out = bswap(*ctr);
        *ctr = _mm_add_epi32(*ctr, _mm_set_epi32(0, 0, 0, 1));
    }
    out
}

/// aes_hw_ctr32_encrypt_blocks.
#[target_feature(enable = "aes,sse2,ssse3")]
pub fn ctr32_encrypt_blocks(
    key: &AesKey,
    ivec: &[u8; AES_BLOCK_SIZE],
    blocks: &mut [[u8; AES_BLOCK_SIZE]],
) {
    let keys = round_keys(key);
    let mut ctr = bswap(loadu(ivec));
    for blocks in blocks.chunks_mut(LANES) {
        let masks: [__m128i; LANES] = encrypt_blocks(&keys, key.rounds, counters(&mut ctr));
        for (block, mask) in blocks.iter_mut().zip(masks) {
            let out = _mm_xor_si128(loadu(block), mask);
            storeu(block, out);
        }
    }
}

/// aes_hw_cbc_encrypt, encrypting.
#[target_feature(enable = "aes,sse2")]
pub fn cbc_encrypt(key: &AesKey, ivec: &[u8; AES_BLOCK_SIZE], blocks: &mut [[u8; AES_BLOCK_SIZE]]) {
    let keys = round_keys(key);
    let mut iv = loadu(ivec);
    for block in blocks {
        [iv] = encrypt_blocks(&keys, key.rounds, [_mm_xor_si128(iv, loadu(block))]);
        storeu(block, iv);
    }
}

/// aes_hw_cbc_encrypt, decrypting: the equivalent inverse cipher (FIPS 197 §5.3.5) with the round keys that aes_hw_set_decrypt_key makes.
#[target_feature(enable = "aes,sse2")]
pub fn cbc_decrypt(key: &AesKey, ivec: &[u8; AES_BLOCK_SIZE], blocks: &mut [[u8; AES_BLOCK_SIZE]]) {
    let mut keys = round_keys(key);
    for key in &mut keys[1..key.rounds] {
        *key = _mm_aesimc_si128(*key);
    }
    let mut iv = loadu(ivec);
    for blocks in blocks.chunks_mut(LANES) {
        let mut sealed = [_mm_setzero_si128(); LANES];
        for (sealed, block) in sealed.iter_mut().zip(&*blocks) {
            *sealed = loadu(block);
        }
        let mut lanes = sealed;
        for lane in &mut lanes {
            *lane = _mm_xor_si128(*lane, keys[key.rounds]);
        }
        for key in keys[1..key.rounds].iter().rev() {
            for lane in &mut lanes {
                *lane = _mm_aesdec_si128(*lane, *key);
            }
        }
        for ((block, lane), sealed) in blocks.iter_mut().zip(lanes).zip(sealed) {
            let plain = _mm_aesdeclast_si128(lane, keys[0]);
            storeu(block, _mm_xor_si128(plain, iv));
            iv = sealed;
        }
    }
}
