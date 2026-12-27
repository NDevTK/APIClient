//! The four lanes of poly1305 in crypto/cipher/asm/chacha20_poly1305_x86_64.pl (its poly_mul of AVX2) as core::arch intrinsics: the lanes go
//! forward four blocks at a time by the key's fourth power, and the fourth to the first power add them up. A register holds one limb of 26
//! bits of each lane's number. The Perl runs ChaCha20 between the multiplications, which is not ported.

use core::arch::x86_64::{
    __m256i, _mm256_add_epi64, _mm256_and_si256, _mm256_loadu_si256, _mm256_mul_epu32,
    _mm256_or_si256, _mm256_set_epi64x, _mm256_set1_epi64x, _mm256_slli_epi64, _mm256_srli_epi64,
    _mm256_storeu_si256, _mm256_unpackhi_epi64, _mm256_unpacklo_epi64,
};

use crate::poly1305::{BLOCK_SIZE, Limbs, MASK42, MASK44, mul};

const MASK26: u64 = (1 << 26) - 1;

type Lanes = [__m256i; 5];

/// The block of each lane of `load`, whose unpacking is within each half of a register.
const ORDER: [usize; 4] = [0, 2, 1, 3];

/// A number as limbs of 26 bits.
#[inline]
fn limbs26(h: Limbs) -> [u64; 5] {
    let h1 = h[1] + (h[0] >> 44);
    let (h0, h2) = (h[0] & MASK44, h[2] + (h1 >> 44));
    let h1 = h1 & MASK44;
    [
        h0 & MASK26,
        (h0 >> 26 | h1 << 18) & MASK26,
        (h1 >> 8) & MASK26,
        (h1 >> 34 | h2 << 10) & MASK26,
        h2 >> 16,
    ]
}

/// The number of a sum of limbs of 26 bits.
#[inline]
fn limbs44(h: [u64; 5]) -> Limbs {
    let low = u128::from(h[0]) + (u128::from(h[1]) << 26) + (u128::from(h[2]) << 52);
    let middle = (low >> 44) + (u128::from(h[3]) << 34);
    let high = (middle >> 44) + (u128::from(h[4]) << 16);
    let h0 = (low as u64 & MASK44) + (high >> 42) as u64 * 5;
    [h0, middle as u64 & MASK44, high as u64 & MASK42]
}

/// Four blocks, with their bit 128.
#[inline]
#[target_feature(enable = "avx2")]
fn load(blocks: &[[u8; BLOCK_SIZE]; 4]) -> Lanes {
    let halves = blocks.as_flattened().as_chunks::<32>().0;
    // SAFETY: each half is 32 bytes, and the load asks for no alignment.
    let [a, b] = [0, 1].map(|at| unsafe { _mm256_loadu_si256(halves[at].as_ptr().cast()) });
    let (low, high) = (_mm256_unpacklo_epi64(a, b), _mm256_unpackhi_epi64(a, b));
    let mask = _mm256_set1_epi64x(MASK26 as i64);
    let across = _mm256_or_si256(_mm256_srli_epi64::<52>(low), _mm256_slli_epi64::<12>(high));
    [
        _mm256_and_si256(low, mask),
        _mm256_and_si256(_mm256_srli_epi64::<26>(low), mask),
        _mm256_and_si256(across, mask),
        _mm256_and_si256(_mm256_srli_epi64::<14>(high), mask),
        _mm256_or_si256(_mm256_srli_epi64::<40>(high), _mm256_set1_epi64x(1 << 24)),
    ]
}

/// The limbs of a factor, and those from the second times 5.
#[derive(Clone, Copy)]
struct Factor {
    r: Lanes,
    s: Lanes,
}

impl Factor {
    /// Of the number of each lane.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn new(lanes: [[u64; 5]; 4]) -> Factor {
        let limb = |i: usize, by: u64| {
            let [a, b, c, d] = lanes.map(|lane| (lane[i] * by) as i64);
            _mm256_set_epi64x(d, c, b, a)
        };
        Factor {
            r: [0, 1, 2, 3, 4].map(|i| limb(i, 1)),
            s: [0, 1, 2, 3, 4].map(|i| limb(i, 5)),
        }
    }

    /// Each lane of `h` times its factor, and carried.
    #[inline]
    #[target_feature(enable = "avx2")]
    fn mul(&self, h: Lanes) -> Lanes {
        let (r, s) = (&self.r, &self.s);
        let sum = |by: [__m256i; 5]| {
            let mut sum = _mm256_mul_epu32(h[0], by[0]);
            for (h, by) in h[1..].iter().zip(&by[1..]) {
                sum = _mm256_add_epi64(sum, _mm256_mul_epu32(*h, *by));
            }
            sum
        };
        let mut d = [
            sum([r[0], s[4], s[3], s[2], s[1]]),
            sum([r[1], r[0], s[4], s[3], s[2]]),
            sum([r[2], r[1], r[0], s[4], s[3]]),
            sum([r[3], r[2], r[1], r[0], s[4]]),
            sum([r[4], r[3], r[2], r[1], r[0]]),
        ];
        let mask = _mm256_set1_epi64x(MASK26 as i64);
        for (from, to) in [(3, 4), (0, 1), (4, 0), (1, 2), (2, 3), (0, 1), (3, 4)] {
            let mut carry = _mm256_srli_epi64::<26>(d[from]);
            d[from] = _mm256_and_si256(d[from], mask);
            if to == 0 {
                carry = _mm256_add_epi64(carry, _mm256_slli_epi64::<2>(carry));
            }
            d[to] = _mm256_add_epi64(d[to], carry);
        }
        d
    }
}

#[inline]
#[target_feature(enable = "avx2")]
fn add(a: Lanes, b: Lanes) -> Lanes {
    let mut a = a;
    for (a, b) in a.iter_mut().zip(b) {
        *a = _mm256_add_epi64(*a, b);
    }
    a
}

/// `h` with the blocks behind it.
#[target_feature(enable = "avx2")]
pub fn blocks(h: Limbs, r: Limbs, blocks: &[[[u8; BLOCK_SIZE]; 4]]) -> Limbs {
    let Some((first, rest)) = blocks.split_first() else {
        return h;
    };
    let mut powers = [r; 4];
    for i in 1..4 {
        powers[i] = mul(powers[i - 1], r);
    }
    let powers = powers.map(limbs26);
    let fourth = Factor::new([powers[3]; 4]);
    let last = Factor::new(ORDER.map(|block| powers[3 - block]));

    let start = limbs26(h).map(|limb| _mm256_set_epi64x(0, 0, 0, limb as i64));
    let mut h = add(load(first), start);
    for blocks in rest {
        h = add(fourth.mul(h), load(blocks));
    }
    limbs44(last.mul(h).map(|limb| {
        let mut lanes = [0u64; 4];
        // SAFETY: `lanes` is 32 bytes, and the store asks for no alignment.
        unsafe { _mm256_storeu_si256(lanes.as_mut_ptr().cast(), limb) };
        lanes.into_iter().sum()
    }))
}
