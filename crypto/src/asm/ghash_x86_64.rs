//! crypto/fipsmodule/aes/asm/ghash-x86_64.pl's PCLMULQDQ GHASH, and with it aesni-gcm-x86_64.pl's AES-GCM, as core::arch intrinsics, with
//! aes-gcm-avx2-x86_64.pl's way of multiplying: eight blocks times eight powers of the key are added up before one reduction, and the rounds
//! of the next eight blocks go on between the multiplications. A register is a block with its bytes in the other order.

use core::arch::x86_64::{
    __m128i, _mm_aesenc_si128, _mm_aesenclast_si128, _mm_clmulepi64_si128, _mm_set_epi64x,
    _mm_setzero_si128, _mm_shuffle_epi32, _mm_xor_si128,
};

use super::aesni_x86_64::{LANES, bswap, counters, loadu, round_keys, storeu};
use crate::aes::{AES_BLOCK_SIZE, AesKey};

/// The powers of the key from the first to the eighth, each times x as gcm_nohw's `init` has it.
pub type Powers = [u128; LANES];

#[inline]
#[target_feature(enable = "sse2")]
fn of_u128(v: u128) -> __m128i {
    _mm_set_epi64x((v >> 64) as i64, v as i64)
}

/// A product of 256 bits as its low, middle and high parts, which overlap by 64 bits.
#[derive(Clone, Copy)]
struct Product {
    low: __m128i,
    middle: __m128i,
    high: __m128i,
}

impl Product {
    #[inline]
    #[target_feature(enable = "sse2")]
    fn zero() -> Product {
        let zero = _mm_setzero_si128();
        Product {
            low: zero,
            middle: zero,
            high: zero,
        }
    }

    /// _ghash_mul_step: adds `a` times `b`.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn add(&mut self, a: __m128i, b: __m128i) {
        self.low = _mm_xor_si128(self.low, _mm_clmulepi64_si128::<0x00>(a, b));
        self.middle = _mm_xor_si128(self.middle, _mm_clmulepi64_si128::<0x01>(a, b));
        self.middle = _mm_xor_si128(self.middle, _mm_clmulepi64_si128::<0x10>(a, b));
        self.high = _mm_xor_si128(self.high, _mm_clmulepi64_si128::<0x11>(a, b));
    }

    /// _ghash_reduce: times x^-128, by the low 64 bits twice.
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn reduce(self) -> __m128i {
        let poly = _mm_set_epi64x(0xc200_0000_0000_0000_u64 as i64, 1);
        let mut low = self.low;
        for next in [self.middle, self.high] {
            let folded = _mm_clmulepi64_si128::<0x01>(poly, low);
            let swapped = _mm_shuffle_epi32::<0x4e>(low);
            low = _mm_xor_si128(_mm_xor_si128(next, swapped), folded);
        }
        low
    }
}

/// gcm_init_clmul, from the first power.
#[target_feature(enable = "pclmulqdq,sse2")]
pub fn init(h: u128) -> Powers {
    let first = of_u128(h);
    let mut power = first;
    let mut out = [h; LANES];
    for out in &mut out[1..] {
        let mut product = Product::zero();
        product.add(power, first);
        power = product.reduce();
        let mut bytes = [0; AES_BLOCK_SIZE];
        storeu(&mut bytes, power);
        *out = u128::from_le_bytes(bytes);
    }
    out
}

#[inline]
#[target_feature(enable = "sse2")]
fn registers(powers: &Powers) -> [__m128i; LANES] {
    let mut out = [_mm_setzero_si128(); LANES];
    for (out, power) in out.iter_mut().zip(powers) {
        *out = of_u128(*power);
    }
    out
}

/// `xi` with up to eight blocks behind it, each as it lies in memory.
#[inline]
#[target_feature(enable = "pclmulqdq,ssse3")]
fn hash(xi: __m128i, powers: &[__m128i; LANES], blocks: &[__m128i]) -> __m128i {
    let mut product = Product::zero();
    let mut xi = xi;
    for (block, power) in blocks.iter().zip(powers[..blocks.len()].iter().rev()) {
        product.add(_mm_xor_si128(bswap(*block), xi), *power);
        xi = _mm_setzero_si128();
    }
    product.reduce()
}

/// gcm_ghash_clmul.
#[target_feature(enable = "pclmulqdq,ssse3")]
pub fn ghash(xi: &mut u128, powers: &Powers, blocks: &[[u8; AES_BLOCK_SIZE]]) {
    let powers = registers(powers);
    let mut sum = of_u128(*xi);
    for blocks in blocks.chunks(LANES) {
        let mut lanes = [_mm_setzero_si128(); LANES];
        for (lane, block) in lanes.iter_mut().zip(blocks) {
            *lane = loadu(block);
        }
        sum = hash(sum, &powers, &lanes[..blocks.len()]);
    }
    let mut bytes = [0; AES_BLOCK_SIZE];
    storeu(&mut bytes, sum);
    *xi = u128::from_le_bytes(bytes);
}

/// The encryptions of eight counter blocks, with the hash of eight blocks of ciphertext between the rounds.
#[inline]
#[target_feature(enable = "aes,pclmulqdq,ssse3")]
fn masks_and_hash(
    keys: &[__m128i; 15],
    rounds: usize,
    ctr: &mut __m128i,
    powers: &[__m128i; LANES],
    xi: __m128i,
    sealed: &[__m128i; LANES],
) -> ([__m128i; LANES], __m128i) {
    let mut lanes: [__m128i; LANES] = counters(ctr);
    for lane in &mut lanes {
        *lane = _mm_xor_si128(*lane, keys[0]);
    }
    let mut product = Product::zero();
    // There are at least nine rounds before the last.
    for i in 0..LANES {
        for lane in &mut lanes {
            *lane = _mm_aesenc_si128(*lane, keys[i + 1]);
        }
        let block = bswap(sealed[i]);
        let block = if i == 0 {
            _mm_xor_si128(block, xi)
        } else {
            block
        };
        product.add(block, powers[LANES - 1 - i]);
    }
    for key in &keys[LANES + 1..rounds] {
        for lane in &mut lanes {
            *lane = _mm_aesenc_si128(*lane, *key);
        }
    }
    for lane in &mut lanes {
        *lane = _mm_aesenclast_si128(*lane, keys[rounds]);
    }
    (lanes, product.reduce())
}

/// aesni_gcm_encrypt, or aesni_gcm_decrypt where not `SEALS`: whole blocks in place, XORed with the encryptions of the counter blocks from
/// `ivec` on, and the ciphertext hashed into `xi`.
#[target_feature(enable = "aes,pclmulqdq,ssse3")]
pub fn update<const SEALS: bool>(
    key: &AesKey,
    powers: &Powers,
    ivec: &[u8; AES_BLOCK_SIZE],
    xi: &mut u128,
    blocks: &mut [[u8; AES_BLOCK_SIZE]],
) {
    let keys = round_keys(key);
    let powers = registers(powers);
    let mut ctr = bswap(loadu(ivec));
    let mut sum = of_u128(*xi);
    let (whole, rest) = blocks.as_chunks_mut::<LANES>();
    // When it seals, the ciphertext of one turn is hashed in the next.
    let mut sealed: Option<[__m128i; LANES]> = None;
    for blocks in whole {
        let mut given = [_mm_setzero_si128(); LANES];
        for (given, block) in given.iter_mut().zip(&*blocks) {
            *given = loadu(block);
        }
        let hashed = if SEALS { sealed } else { Some(given) };
        let masks;
        (masks, sum) = match hashed {
            Some(hashed) => masks_and_hash(&keys, key.rounds, &mut ctr, &powers, sum, &hashed),
            None => (masks_of(&keys, key.rounds, &mut ctr), sum),
        };
        for ((block, given), mask) in blocks.iter_mut().zip(&mut given).zip(masks) {
            *given = _mm_xor_si128(*given, mask);
            storeu(block, *given);
        }
        sealed = Some(given);
    }
    if let Some(sealed) = sealed.filter(|_| SEALS) {
        sum = hash(sum, &powers, &sealed);
    }
    if !rest.is_empty() {
        let masks = masks_of(&keys, key.rounds, &mut ctr);
        let mut lanes = [_mm_setzero_si128(); LANES];
        for ((block, lane), mask) in rest.iter_mut().zip(&mut lanes).zip(masks) {
            let given = loadu(block);
            let made = _mm_xor_si128(given, mask);
            storeu(block, made);
            *lane = if SEALS { made } else { given };
        }
        sum = hash(sum, &powers, &lanes[..rest.len()]);
    }
    let mut bytes = [0; AES_BLOCK_SIZE];
    storeu(&mut bytes, sum);
    *xi = u128::from_le_bytes(bytes);
}

/// The encryptions of eight counter blocks.
#[inline]
#[target_feature(enable = "aes,ssse3")]
fn masks_of(keys: &[__m128i; 15], rounds: usize, ctr: &mut __m128i) -> [__m128i; LANES] {
    super::aesni_x86_64::encrypt_blocks(keys, rounds, counters(ctr))
}
