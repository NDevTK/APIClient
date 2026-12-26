//! crypto/fipsmodule/aes/asm/aes-gcm-avx2-x86_64.pl as core::arch intrinsics: `ghash_x86_64`'s AES-GCM with two blocks to a register, by the
//! VAES and VPCLMULQDQ instructions. aes-gcm-avx512-x86_64.pl, with four to a register, is not ported.

use core::arch::x86_64::{
    __m256i, _mm_set_epi64x, _mm_xor_si128, _mm256_add_epi32, _mm256_aesenc_epi128,
    _mm256_aesenclast_epi128, _mm256_broadcastsi128_si256, _mm256_castsi256_si128,
    _mm256_clmulepi64_epi128, _mm256_extracti128_si256, _mm256_loadu_si256, _mm256_set_epi32,
    _mm256_set_epi64x, _mm256_set_m128i, _mm256_setzero_si256, _mm256_shuffle_epi8,
    _mm256_shuffle_epi32, _mm256_storeu_si256, _mm256_xor_si256,
};

use super::aesni_x86_64::{LANES, bswap, loadu, round_keys, storeu};
use super::ghash_x86_64::{Powers, update as update_by_one};
use crate::aes::{AES_BLOCK_SIZE, AesKey};

/// The registers that eight blocks take.
const PAIRS: usize = LANES / 2;

type Pair = [u8; 2 * AES_BLOCK_SIZE];

#[inline]
#[target_feature(enable = "avx2")]
fn loadu2(bytes: &Pair) -> __m256i {
    // SAFETY: the reference is to 32 bytes that can be read, and vmovdqu asks for no alignment.
    unsafe { _mm256_loadu_si256(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
fn storeu2(bytes: &mut Pair, v: __m256i) {
    // SAFETY: the reference is to 32 bytes that can be written, and vmovdqu asks for no alignment.
    unsafe { _mm256_storeu_si256(bytes.as_mut_ptr().cast(), v) }
}

/// The bytes of each block in the other order.
#[inline]
#[target_feature(enable = "avx2")]
fn bswap2(v: __m256i) -> __m256i {
    let order = _mm_set_epi64x(0x0001020304050607, 0x08090a0b0c0d0e0f);
    _mm256_shuffle_epi8(v, _mm256_broadcastsi128_si256(order))
}

/// The powers as eight blocks meet them: the eighth and the seventh first.
#[inline]
#[target_feature(enable = "avx2")]
fn registers(powers: &Powers) -> [__m256i; PAIRS] {
    let mut out = [_mm256_setzero_si256(); PAIRS];
    for (i, out) in out.iter_mut().enumerate() {
        let (low, high) = (powers[LANES - 1 - 2 * i], powers[LANES - 2 - 2 * i]);
        *out = _mm256_set_epi64x(
            (high >> 64) as i64,
            high as i64,
            (low >> 64) as i64,
            low as i64,
        );
    }
    out
}

/// Eight counter blocks on their way through the rounds, and the ciphertext that is hashed meanwhile.
struct Turn {
    lanes: [__m256i; PAIRS],
    low: __m256i,
    middle: __m256i,
    high: __m256i,
}

impl Turn {
    #[inline]
    #[target_feature(enable = "avx2")]
    fn begin(ctr: &mut __m256i, key: __m256i) -> Turn {
        let zero = _mm256_setzero_si256();
        let mut lanes = [zero; PAIRS];
        for lane in &mut lanes {
            *lane = _mm256_xor_si256(bswap2(*ctr), key);
            *ctr = _mm256_add_epi32(*ctr, _mm256_set_epi32(0, 0, 0, 2, 0, 0, 0, 2));
        }
        Turn {
            lanes,
            low: zero,
            middle: zero,
            high: zero,
        }
    }

    #[inline]
    #[target_feature(enable = "avx2,vaes")]
    fn round(&mut self, key: __m256i) {
        for lane in &mut self.lanes {
            *lane = _mm256_aesenc_epi128(*lane, key);
        }
    }

    /// _ghash_mul_step of two blocks by two powers.
    #[inline]
    #[target_feature(enable = "avx2,vpclmulqdq")]
    fn hash(&mut self, a: __m256i, b: __m256i) {
        self.low = _mm256_xor_si256(self.low, _mm256_clmulepi64_epi128::<0x00>(a, b));
        self.middle = _mm256_xor_si256(self.middle, _mm256_clmulepi64_epi128::<0x01>(a, b));
        self.middle = _mm256_xor_si256(self.middle, _mm256_clmulepi64_epi128::<0x10>(a, b));
        self.high = _mm256_xor_si256(self.high, _mm256_clmulepi64_epi128::<0x11>(a, b));
    }

    /// _ghash_reduce in both halves, which are then added up in the lower one.
    #[inline]
    #[target_feature(enable = "avx2,vpclmulqdq")]
    fn hashed(&self) -> __m256i {
        let poly = 0xc200_0000_0000_0000_u64 as i64;
        let poly = _mm256_set_epi64x(poly, 1, poly, 1);
        let mut low = self.low;
        for next in [self.middle, self.high] {
            let folded = _mm256_clmulepi64_epi128::<0x01>(poly, low);
            let swapped = _mm256_shuffle_epi32::<0x4e>(low);
            low = _mm256_xor_si256(_mm256_xor_si256(next, swapped), folded);
        }
        let sum = _mm_xor_si128(
            _mm256_castsi256_si128(low),
            _mm256_extracti128_si256::<1>(low),
        );
        _mm256_set_m128i(_mm_set_epi64x(0, 0), sum)
    }
}

/// aes_gcm_enc_update_vaes_avx2, or aes_gcm_dec_update_vaes_avx2 where not `SEALS`: as `ghash_x86_64`'s `update`, which has what is less
/// than eight blocks.
#[target_feature(enable = "aes,avx2,pclmulqdq,ssse3,vaes,vpclmulqdq")]
pub fn update<const SEALS: bool>(
    key: &AesKey,
    powers: &Powers,
    ivec: &[u8; AES_BLOCK_SIZE],
    xi: &mut u128,
    blocks: &mut [[u8; AES_BLOCK_SIZE]],
) {
    let whole = blocks.len() - blocks.len() % LANES;
    let (whole, rest) = blocks.split_at_mut(whole);
    let turns = whole
        .as_flattened_mut()
        .as_chunks_mut::<{ 2 * AES_BLOCK_SIZE }>()
        .0;
    let turns = turns.as_chunks_mut::<PAIRS>().0;
    let count = 8 * turns.len() as u32;
    if !turns.is_empty() {
        let mut keys = [_mm256_setzero_si256(); 15];
        for (key, half) in keys.iter_mut().zip(round_keys(key)) {
            *key = _mm256_broadcastsi128_si256(half);
        }
        let by = registers(powers);
        let first = bswap(loadu(ivec));
        let mut ctr = _mm256_add_epi32(
            _mm256_broadcastsi128_si256(first),
            _mm256_set_epi32(0, 0, 0, 1, 0, 0, 0, 0),
        );
        let mut sum = _mm256_set_epi64x(0, 0, (*xi >> 64) as i64, *xi as i64);
        // When it seals, the ciphertext of one turn is hashed in the next.
        let mut sealed: Option<[__m256i; PAIRS]> = None;
        for blocks in turns {
            let mut given = [_mm256_setzero_si256(); PAIRS];
            for (given, block) in given.iter_mut().zip(&*blocks) {
                *given = loadu2(block);
            }
            let hashed = if SEALS { sealed } else { Some(given) };
            let mut turn = Turn::begin(&mut ctr, keys[0]);
            let mut at = 1;
            if let Some(hashed) = hashed {
                // There are at least nine rounds before the last.
                for i in 0..PAIRS {
                    turn.round(keys[at]);
                    turn.round(keys[at + 1]);
                    at += 2;
                    let block = bswap2(hashed[i]);
                    let block = if i == 0 {
                        _mm256_xor_si256(block, sum)
                    } else {
                        block
                    };
                    turn.hash(block, by[i]);
                }
                sum = turn.hashed();
            }
            for key in &keys[at..key.rounds] {
                turn.round(*key);
            }
            // The last round takes the text with its key.
            let last = keys[key.rounds];
            for ((block, given), lane) in blocks.iter_mut().zip(&mut given).zip(turn.lanes) {
                *given = _mm256_aesenclast_epi128(lane, _mm256_xor_si256(last, *given));
                storeu2(block, *given);
            }
            sealed = Some(given);
        }
        if let Some(sealed) = sealed.filter(|_| SEALS) {
            let mut turn = Turn::begin(&mut ctr, keys[0]);
            for i in 0..PAIRS {
                let block = bswap2(sealed[i]);
                let block = if i == 0 {
                    _mm256_xor_si256(block, sum)
                } else {
                    block
                };
                turn.hash(block, by[i]);
            }
            sum = turn.hashed();
        }
        let mut bytes = [0; AES_BLOCK_SIZE];
        storeu(&mut bytes, _mm256_castsi256_si128(sum));
        *xi = u128::from_le_bytes(bytes);
    }
    if !rest.is_empty() {
        let mut ivec = *ivec;
        let ctr = u32::from_be_bytes(ivec[12..].try_into().expect("four bytes"));
        ivec[12..].copy_from_slice(&ctr.wrapping_add(count).to_be_bytes());
        update_by_one::<SEALS>(key, powers, &ivec, xi, rest);
    }
}
