//! The `_small` functions of BoringSSL's crypto/fipsmodule/bn at 7968531b (montgomery.cc.inc, exponentiation.cc.inc, div.cc.inc and
//! bytes.cc.inc) for numbers of so many words as the type says: what crypto/fipsmodule/ec computes its scalars and field elements with. No
//! value of a number steers a branch or an index but where a name says vartime. A modulus is public.

use core::hint::black_box;

use super::generic::{addc, subc};

/// BN_MONT_CTX of an odd modulus: R is 2^(64 N).
pub struct Mont<const N: usize> {
    n: [u64; N],
    /// -n^-1 modulo 2^64.
    n0: u64,
    /// R^2 modulo n.
    rr: [u64; N],
}

/// `a` where the mask is all ones, and `b` where it is zero: bn_select_words.
#[inline(always)]
pub fn select<const N: usize>(mask: u64, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
    let mask = black_box(mask);
    std::array::from_fn(|i| (mask & a[i]) | (!mask & b[i]))
}

/// All ones where every word is zero, and otherwise zero.
#[inline(always)]
pub fn is_zero_mask<const N: usize>(a: &[u64; N]) -> u64 {
    let any = a.iter().fold(0, |any, word| any | word);
    0u64.wrapping_sub((!any & any.wrapping_sub(1)) >> 63)
}

/// bn_is_bit_set_words, with zeros past the end.
#[inline(always)]
pub fn bit<const N: usize>(a: &[u64; N], i: usize) -> u64 {
    a.get(i / 64).map_or(0, |word| word >> (i % 64) & 1)
}

/// bn_add_words: with the carry.
#[inline(always)]
pub fn add_words<const N: usize>(a: &[u64; N], b: &[u64; N]) -> ([u64; N], u64) {
    let mut carry = 0;
    (std::array::from_fn(|i| addc(a[i], b[i], &mut carry)), carry)
}

/// bn_sub_words: with the borrow.
#[inline(always)]
fn sub_words<const N: usize>(a: &[u64; N], b: &[u64; N]) -> ([u64; N], u64) {
    let mut borrow = 0;
    (
        std::array::from_fn(|i| subc(a[i], b[i], &mut borrow)),
        borrow,
    )
}

/// bn_big_endian_to_words: none for bytes that do not fit.
pub fn from_be_bytes<const N: usize>(bytes: &[u8]) -> Option<[u64; N]> {
    let mut words = [0; N];
    for (i, byte) in bytes.iter().rev().enumerate() {
        *words.get_mut(i / 8)? |= u64::from(*byte) << (i % 8 * 8);
    }
    Some(words)
}

/// bn_words_to_big_endian of the low `len` bytes.
pub fn to_be_bytes<const N: usize>(words: &[u64; N], len: usize) -> Vec<u8> {
    let byte = |i: usize| (words[i / 8] >> (i % 8 * 8)) as u8;
    (0..len).rev().map(byte).collect()
}

impl<const N: usize> Mont<N> {
    /// BN_MONT_CTX_new_for_modulus.
    pub const fn new(n: [u64; N]) -> Mont<N> {
        assert!(n[0] & 1 == 1, "Montgomery reduction is by an odd modulus");
        // bn_neg_inv_mod_u64, by Newton's iteration: each step doubles the bits that are right, and an odd number is its own inverse
        // modulo 8.
        let mut inverse = n[0];
        let mut step = 0;
        while step < 5 {
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(n[0].wrapping_mul(inverse)));
            step += 1;
        }
        // 1 doubled 128 N times.
        let mut rr = [0; N];
        rr[0] = 1;
        let mut doubled = 0;
        while doubled < 128 * N {
            let mut out = 0;
            let mut i = 0;
            while i < N {
                let word = rr[i];
                rr[i] = word << 1 | out;
                out = word >> 63;
                i += 1;
            }
            let mut less = [0; N];
            let mut borrow = 0;
            let mut i = 0;
            while i < N {
                let difference = (rr[i] as u128).wrapping_sub(n[i] as u128 + borrow as u128);
                less[i] = difference as u64;
                borrow = (difference >> 64) as u64 & 1;
                i += 1;
            }
            if out >= borrow {
                rr = less;
            }
            doubled += 1;
        }
        Mont {
            n,
            n0: inverse.wrapping_neg(),
            rr,
        }
    }

    pub const fn modulus(&self) -> &[u64; N] {
        &self.n
    }

    /// bn_reduce_once of a number below twice the modulus, `carry` its word past the end.
    #[inline(always)]
    pub fn reduce_once(&self, a: &[u64; N], carry: u64) -> [u64; N] {
        let (less, borrow) = sub_words(a, &self.n);
        // Below the modulus where the subtraction borrows more than there is.
        select(carry.wrapping_sub(borrow), a, &less)
    }

    /// bn_less_than_words, of the modulus.
    pub fn is_reduced(&self, a: &[u64; N]) -> bool {
        sub_words(a, &self.n).1 == 1
    }

    /// bn_mod_add_words.
    #[inline(always)]
    pub fn add(&self, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let (sum, carry) = add_words(a, b);
        self.reduce_once(&sum, carry)
    }

    /// bn_mod_sub_words.
    #[inline(always)]
    pub fn sub(&self, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let (difference, borrow) = sub_words(a, b);
        let mask = black_box(0u64.wrapping_sub(borrow));
        add_words(&difference, &self.n.map(|word| word & mask)).0
    }

    /// bn_mod_mul_montgomery_small: a b R^-1, by a word of `b` and a word of the reduction in turn, as bn/asm/x86_64-mont.pl's
    /// bn_mul_mont_nohw does it.
    #[inline(always)]
    pub fn mul(&self, a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        let mut t = [0; N];
        let mut top = 0;
        for word in b {
            let mut carry = 0;
            for (t, a) in t.iter_mut().zip(a) {
                let sum = u128::from(*a) * u128::from(*word) + u128::from(*t) + u128::from(carry);
                (*t, carry) = (sum as u64, (sum >> 64) as u64);
            }
            let high = u128::from(top) + u128::from(carry);

            let m = t[0].wrapping_mul(self.n0);
            let sum = u128::from(m) * u128::from(self.n[0]) + u128::from(t[0]);
            let mut carry = (sum >> 64) as u64;
            for i in 1..N {
                let sum =
                    u128::from(m) * u128::from(self.n[i]) + u128::from(t[i]) + u128::from(carry);
                (t[i - 1], carry) = (sum as u64, (sum >> 64) as u64);
            }
            let high = high + u128::from(carry);
            (t[N - 1], top) = (high as u64, (high >> 64) as u64);
        }
        self.reduce_once(&t, top)
    }

    /// bn_to_montgomery_small.
    pub fn to_montgomery(&self, a: &[u64; N]) -> [u64; N] {
        self.mul(a, &self.rr)
    }

    /// bn_from_montgomery_small.
    pub fn from_montgomery(&self, a: &[u64; N]) -> [u64; N] {
        self.mul(a, &std::array::from_fn(|i| u64::from(i == 0)))
    }

    /// bn_mod_exp_mont_small: `a` to a public power that is not zero, by windows of four bits, with `mul` for the modulus.
    pub fn exp(
        &self,
        a: &[u64; N],
        power: &[u64; N],
        mul: impl Fn(&[u64; N], &[u64; N]) -> [u64; N],
    ) -> [u64; N] {
        let mut powers = [*a; 16];
        for i in 2..16 {
            powers[i] = mul(&powers[i - 1], a);
        }
        let mut out = None;
        for i in (0..16 * N).rev() {
            let digit = (power[i / 16] >> (i % 16 * 4) & 15) as usize;
            if let Some(out) = &mut out {
                for _ in 0..4 {
                    *out = mul(out, out);
                }
            }
            if digit != 0 {
                out = Some(match out {
                    Some(out) => mul(&out, &powers[digit]),
                    None => powers[digit],
                });
            }
        }
        out.expect("a power that is not zero")
    }

    /// bn_mod_inverse0_prime_mont_small: `a`^-1 where the modulus is a prime, by Fermat's little theorem; zero of zero.
    pub fn inverse0_prime(
        &self,
        a: &[u64; N],
        mul: impl Fn(&[u64; N], &[u64; N]) -> [u64; N],
    ) -> [u64; N] {
        let two = std::array::from_fn(|i| if i == 0 { 2 } else { 0 });
        self.exp(a, &sub_words(&self.n, &two).0, mul)
    }
}
