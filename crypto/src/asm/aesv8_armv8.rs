//! crypto/fipsmodule/aes/asm/aesv8-armx.pl as core::arch intrinsics: AES with the ARMv8 instructions, eight blocks at a time where they do not
//! wait for each other. An instruction takes the round key first, so that the last two keys go with the last round.

use core::arch::aarch64::{
    uint8x16_t, vaesdq_u8, vaeseq_u8, vaesimcq_u8, vaesmcq_u8, vdupq_n_u8, vdupq_n_u32, veorq_u8,
    vgetq_lane_u32, vld1q_u8, vreinterpretq_u8_u32, vreinterpretq_u32_u8, vsetq_lane_u32, vst1q_u8,
};

use crate::aes::{AES_BLOCK_SIZE, AesKey};

/// The blocks that go through the rounds together.
pub const LANES: usize = 8;

#[inline]
#[target_feature(enable = "neon")]
pub fn ld1(bytes: &[u8; AES_BLOCK_SIZE]) -> uint8x16_t {
    // SAFETY: the reference is to 16 bytes that can be read.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

#[inline]
#[target_feature(enable = "neon")]
pub fn st1(bytes: &mut [u8; AES_BLOCK_SIZE], v: uint8x16_t) {
    // SAFETY: the reference is to 16 bytes that can be written.
    unsafe { vst1q_u8(bytes.as_mut_ptr(), v) }
}

/// SubWord (FIPS 197 §5.2) by aese with a key of zeros: ShiftRows leaves a block of four equal columns as it is.
#[inline]
#[target_feature(enable = "neon,aes")]
fn sub_word(word: u32) -> u32 {
    let block = vreinterpretq_u8_u32(vdupq_n_u32(word));
    vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vaeseq_u8(block, vdupq_n_u8(0))))
}

const RCON: [u32; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

/// aes_hw_set_encrypt_key: KeyExpansion (FIPS 197 §5.2) of a key of `N` words, a word being its four bytes with the first lowest.
#[inline]
#[target_feature(enable = "neon,aes")]
fn expand<const N: usize>(key: &[u8], rounds: usize) -> AesKey {
    let mut words = [0u32; 60];
    for (word, bytes) in words.iter_mut().zip(key.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    for i in N..4 * (rounds + 1) {
        let last = words[i - 1];
        let made = match i % N {
            0 => sub_word(last).rotate_right(8) ^ RCON[i / N - 1],
            4 => sub_word(last),
            _ => last,
        };
        words[i] = words[i - N] ^ made;
    }
    let mut out = AesKey::empty(rounds);
    for (bytes, word) in out
        .rd_key
        .as_flattened_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(words)
    {
        *bytes = word.to_le_bytes();
    }
    out
}

#[target_feature(enable = "neon,aes")]
pub fn set_encrypt_key_128(key: &[u8; 16]) -> AesKey {
    expand::<4>(key, 10)
}

#[target_feature(enable = "neon,aes")]
pub fn set_encrypt_key_256(key: &[u8; 32]) -> AesKey {
    expand::<8>(key, 14)
}

/// The round keys in registers, of which the first `rounds` + 1 are the key's.
#[inline]
#[target_feature(enable = "neon")]
pub fn round_keys(key: &AesKey) -> [uint8x16_t; 15] {
    let mut out = [vdupq_n_u8(0); 15];
    for (out, round_key) in out.iter_mut().zip(&key.rd_key) {
        *out = ld1(round_key);
    }
    out
}

#[inline]
#[target_feature(enable = "neon,aes")]
pub fn encrypt_blocks<const N: usize>(
    keys: &[uint8x16_t; 15],
    rounds: usize,
    mut blocks: [uint8x16_t; N],
) -> [uint8x16_t; N] {
    for key in &keys[..rounds - 1] {
        for block in &mut blocks {
            *block = vaesmcq_u8(vaeseq_u8(*block, *key));
        }
    }
    for block in &mut blocks {
        *block = veorq_u8(vaeseq_u8(*block, keys[rounds - 1]), keys[rounds]);
    }
    blocks
}

/// aes_hw_encrypt.
#[target_feature(enable = "neon,aes")]
pub fn encrypt(key: &AesKey, block: &mut [u8; AES_BLOCK_SIZE]) {
    let [out] = encrypt_blocks(&round_keys(key), key.rounds, [ld1(block)]);
    st1(block, out);
}

/// The next `N` counter blocks behind `ctr`, each with the first twelve bytes of `ivec`.
#[inline]
#[target_feature(enable = "neon")]
pub fn counters<const N: usize>(ivec: uint8x16_t, ctr: &mut u32) -> [uint8x16_t; N] {
    let ivec = vreinterpretq_u32_u8(ivec);
    let mut out = [vdupq_n_u8(0); N];
    for out in &mut out {
        *out = vreinterpretq_u8_u32(vsetq_lane_u32::<3>(ctr.to_be(), ivec));
        *ctr = ctr.wrapping_add(1);
    }
    out
}

/// The counter of a counter block.
pub fn counter(ivec: &[u8; AES_BLOCK_SIZE]) -> u32 {
    u32::from_be_bytes(ivec[12..].try_into().expect("four bytes"))
}

/// aes_hw_ctr32_encrypt_blocks.
#[target_feature(enable = "neon,aes")]
pub fn ctr32_encrypt_blocks(
    key: &AesKey,
    ivec: &[u8; AES_BLOCK_SIZE],
    blocks: &mut [[u8; AES_BLOCK_SIZE]],
) {
    let keys = round_keys(key);
    let (first, mut ctr) = (ld1(ivec), counter(ivec));
    for blocks in blocks.chunks_mut(LANES) {
        let counters: [uint8x16_t; LANES] = counters(first, &mut ctr);
        let masks = encrypt_blocks(&keys, key.rounds, counters);
        for (block, mask) in blocks.iter_mut().zip(masks) {
            let out = veorq_u8(ld1(block), mask);
            st1(block, out);
        }
    }
}

/// aes_hw_cbc_encrypt, encrypting.
#[target_feature(enable = "neon,aes")]
pub fn cbc_encrypt(key: &AesKey, ivec: &[u8; AES_BLOCK_SIZE], blocks: &mut [[u8; AES_BLOCK_SIZE]]) {
    let keys = round_keys(key);
    let mut iv = ld1(ivec);
    for block in blocks {
        [iv] = encrypt_blocks(&keys, key.rounds, [veorq_u8(iv, ld1(block))]);
        st1(block, iv);
    }
}

/// aes_hw_cbc_encrypt, decrypting: the equivalent inverse cipher (FIPS 197 §5.3.5) with the round keys that aes_hw_set_decrypt_key makes.
#[target_feature(enable = "neon,aes")]
pub fn cbc_decrypt(key: &AesKey, ivec: &[u8; AES_BLOCK_SIZE], blocks: &mut [[u8; AES_BLOCK_SIZE]]) {
    let mut keys = round_keys(key);
    for key in &mut keys[1..key.rounds] {
        *key = vaesimcq_u8(*key);
    }
    let mut iv = ld1(ivec);
    for blocks in blocks.chunks_mut(LANES) {
        let mut sealed = [vdupq_n_u8(0); LANES];
        for (sealed, block) in sealed.iter_mut().zip(&*blocks) {
            *sealed = ld1(block);
        }
        let mut lanes = sealed;
        for key in keys[2..=key.rounds].iter().rev() {
            for lane in &mut lanes {
                *lane = vaesimcq_u8(vaesdq_u8(*lane, *key));
            }
        }
        for ((block, lane), sealed) in blocks.iter_mut().zip(lanes).zip(sealed) {
            let plain = veorq_u8(vaesdq_u8(lane, keys[1]), keys[0]);
            st1(block, veorq_u8(plain, iv));
            iv = sealed;
        }
    }
}
