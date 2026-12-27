//! crypto/fipsmodule/aes/asm/ghashv8-armx.pl's GHASH and aesv8-gcm-armv8.pl's AES-GCM as core::arch intrinsics, in the form of `ghash_x86_64`:
//! eight blocks times eight powers of the key are added up before one reduction, and the rounds of the next eight blocks go on between the
//! multiplications. aesv8-gcm-armv8-eor3.pl, which adds three registers at once, is not ported.

use core::arch::aarch64::{
    uint8x16_t, uint64x2_t, vaeseq_u8, vaesmcq_u8, vdupq_n_u8, vdupq_n_u64, veorq_u8, veorq_u64,
    vextq_u8, vextq_u64, vgetq_lane_u64, vmull_high_p64, vmull_p64, vreinterpretq_p64_u64,
    vreinterpretq_u8_u64, vreinterpretq_u64_p128, vreinterpretq_u64_u8, vrev64q_u8,
};

use super::aesv8_armv8::{LANES, counter, counters, encrypt_blocks, ld1, round_keys, st1};
use crate::aes::{AES_BLOCK_SIZE, AesKey};

/// The powers of the key from the first to the eighth, each times x as gcm_nohw's `init` has it.
pub type Powers = [u128; LANES];

#[inline]
#[target_feature(enable = "neon")]
fn of_u128(v: u128) -> uint64x2_t {
    vreinterpretq_u64_u8(ld1(&v.to_le_bytes()))
}

#[inline]
#[target_feature(enable = "neon")]
fn to_u128(v: uint64x2_t) -> u128 {
    let mut bytes = [0; AES_BLOCK_SIZE];
    st1(&mut bytes, vreinterpretq_u8_u64(v));
    u128::from_le_bytes(bytes)
}

/// The number of a block: its bytes in the other order.
#[inline]
#[target_feature(enable = "neon")]
fn number(block: uint8x16_t) -> uint64x2_t {
    let words = vrev64q_u8(block);
    vreinterpretq_u64_u8(vextq_u8::<8>(words, words))
}

#[inline]
#[target_feature(enable = "neon")]
fn swapped(v: uint64x2_t) -> uint64x2_t {
    vextq_u64::<1>(v, v)
}

/// A product of 256 bits as its low, middle and high parts, which overlap by 64 bits.
#[derive(Clone, Copy)]
struct Product {
    low: uint64x2_t,
    middle: uint64x2_t,
    high: uint64x2_t,
}

impl Product {
    #[inline]
    #[target_feature(enable = "neon")]
    fn zero() -> Product {
        let zero = vdupq_n_u64(0);
        Product {
            low: zero,
            middle: zero,
            high: zero,
        }
    }

    /// Adds `a` times `b`.
    #[inline]
    #[target_feature(enable = "neon,aes")]
    fn add(&mut self, a: uint64x2_t, b: uint64x2_t) {
        let across = swapped(b);
        let low = |a, b| {
            let product = vmull_p64(vgetq_lane_u64::<0>(a), vgetq_lane_u64::<0>(b));
            vreinterpretq_u64_p128(product)
        };
        let high = |a, b| {
            let product = vmull_high_p64(vreinterpretq_p64_u64(a), vreinterpretq_p64_u64(b));
            vreinterpretq_u64_p128(product)
        };
        self.low = veorq_u64(self.low, low(a, b));
        self.middle = veorq_u64(self.middle, veorq_u64(low(a, across), high(a, across)));
        self.high = veorq_u64(self.high, high(a, b));
    }

    /// Times x^-128, by the low 64 bits twice.
    #[inline]
    #[target_feature(enable = "neon,aes")]
    fn reduce(self) -> uint64x2_t {
        let mut low = self.low;
        for next in [self.middle, self.high] {
            let folded = vmull_p64(0xc200_0000_0000_0000, vgetq_lane_u64::<0>(low));
            let folded = vreinterpretq_u64_p128(folded);
            low = veorq_u64(veorq_u64(next, swapped(low)), folded);
        }
        low
    }
}

/// gcm_init_v8, from the first power.
#[target_feature(enable = "neon,aes")]
pub fn init(h: u128) -> Powers {
    let first = of_u128(h);
    let mut power = first;
    let mut out = [h; LANES];
    for out in &mut out[1..] {
        let mut product = Product::zero();
        product.add(power, first);
        power = product.reduce();
        *out = to_u128(power);
    }
    out
}

#[inline]
#[target_feature(enable = "neon")]
fn registers(powers: &Powers) -> [uint64x2_t; LANES] {
    let mut out = [vdupq_n_u64(0); LANES];
    for (out, power) in out.iter_mut().zip(powers) {
        *out = of_u128(*power);
    }
    out
}

/// `xi` with up to eight blocks behind it, each as it lies in memory.
#[inline]
#[target_feature(enable = "neon,aes")]
fn hash(xi: uint64x2_t, powers: &[uint64x2_t; LANES], blocks: &[uint8x16_t]) -> uint64x2_t {
    let mut product = Product::zero();
    let mut xi = xi;
    for (block, power) in blocks.iter().zip(powers[..blocks.len()].iter().rev()) {
        product.add(veorq_u64(number(*block), xi), *power);
        xi = vdupq_n_u64(0);
    }
    product.reduce()
}

/// gcm_ghash_v8.
#[target_feature(enable = "neon,aes")]
pub fn ghash(xi: &mut u128, powers: &Powers, blocks: &[[u8; AES_BLOCK_SIZE]]) {
    let powers = registers(powers);
    let mut sum = of_u128(*xi);
    for blocks in blocks.chunks(LANES) {
        let mut lanes = [vdupq_n_u8(0); LANES];
        for (lane, block) in lanes.iter_mut().zip(blocks) {
            *lane = ld1(block);
        }
        sum = hash(sum, &powers, &lanes[..blocks.len()]);
    }
    *xi = to_u128(sum);
}

/// The encryptions of eight counter blocks, with the hash of eight blocks of ciphertext between the rounds.
#[inline]
#[target_feature(enable = "neon,aes")]
fn masks_and_hash(
    keys: &[uint8x16_t; 15],
    rounds: usize,
    mut lanes: [uint8x16_t; LANES],
    powers: &[uint64x2_t; LANES],
    xi: uint64x2_t,
    sealed: &[uint8x16_t; LANES],
) -> ([uint8x16_t; LANES], uint64x2_t) {
    let mut product = Product::zero();
    // There are at least nine rounds before the last.
    for i in 0..LANES {
        for lane in &mut lanes {
            *lane = vaesmcq_u8(vaeseq_u8(*lane, keys[i]));
        }
        let block = number(sealed[i]);
        let block = if i == 0 { veorq_u64(block, xi) } else { block };
        product.add(block, powers[LANES - 1 - i]);
    }
    for key in &keys[LANES..rounds - 1] {
        for lane in &mut lanes {
            *lane = vaesmcq_u8(vaeseq_u8(*lane, *key));
        }
    }
    for lane in &mut lanes {
        *lane = veorq_u8(vaeseq_u8(*lane, keys[rounds - 1]), keys[rounds]);
    }
    (lanes, product.reduce())
}

/// aes_gcm_enc_kernel, or aes_gcm_dec_kernel where not `SEALS`: whole blocks in place, XORed with the encryptions of the counter blocks from
/// `ivec` on, and the ciphertext hashed into `xi`.
#[target_feature(enable = "neon,aes")]
pub fn update<const SEALS: bool>(
    key: &AesKey,
    powers: &Powers,
    ivec: &[u8; AES_BLOCK_SIZE],
    xi: &mut u128,
    blocks: &mut [[u8; AES_BLOCK_SIZE]],
) {
    let keys = round_keys(key);
    let powers = registers(powers);
    let (first, mut ctr) = (ld1(ivec), counter(ivec));
    let mut sum = of_u128(*xi);
    let (whole, rest) = blocks.as_chunks_mut::<LANES>();
    // When it seals, the ciphertext of one turn is hashed in the next.
    let mut sealed: Option<[uint8x16_t; LANES]> = None;
    for blocks in whole {
        let mut given = [vdupq_n_u8(0); LANES];
        for (given, block) in given.iter_mut().zip(&*blocks) {
            *given = ld1(block);
        }
        let hashed = if SEALS { sealed } else { Some(given) };
        let lanes = counters(first, &mut ctr);
        let masks;
        (masks, sum) = match hashed {
            Some(hashed) => masks_and_hash(&keys, key.rounds, lanes, &powers, sum, &hashed),
            None => (encrypt_blocks(&keys, key.rounds, lanes), sum),
        };
        for ((block, given), mask) in blocks.iter_mut().zip(&mut given).zip(masks) {
            *given = veorq_u8(*given, mask);
            st1(block, *given);
        }
        sealed = Some(given);
    }
    if let Some(sealed) = sealed.filter(|_| SEALS) {
        sum = hash(sum, &powers, &sealed);
    }
    if !rest.is_empty() {
        let masks: [uint8x16_t; LANES] =
            encrypt_blocks(&keys, key.rounds, counters(first, &mut ctr));
        let mut lanes = [vdupq_n_u8(0); LANES];
        for ((block, lane), mask) in rest.iter_mut().zip(&mut lanes).zip(masks) {
            let given = ld1(block);
            let made = veorq_u8(given, mask);
            st1(block, made);
            *lane = if SEALS { made } else { given };
        }
        sum = hash(sum, &powers, &lanes[..rest.len()]);
    }
    *xi = to_u128(sum);
}
