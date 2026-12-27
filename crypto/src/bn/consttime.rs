//! The arithmetic of BoringSSL's crypto/fipsmodule/bn at 7968531b that RSA's private numbers go through (exponentiation.cc.inc's
//! BN_mod_exp_mont_consttime, montgomery.cc.inc's BN_MONT_CTX_new_consttime, div.cc.inc, div_extra.cc.inc and gcd_extra.cc.inc). A number is its
//! words from the low one, of a width that is public; no word's value steers a branch or an index.

use core::hint::black_box;

use super::generic::{addc, subc};
use super::montgomery::bn_neg_inv_mod_u64;
use super::mul::bn_mul_normal;

/// All ones for one, and zero for zero.
fn mask_of(bit: u64) -> u64 {
    black_box(0u64.wrapping_sub(bit))
}

/// 1 where the word is zero, and otherwise 0.
fn is_zero(word: u64) -> u64 {
    (!word & word.wrapping_sub(1)) >> 63
}

/// bn_select_words: `a` over `out` where the mask is all ones.
pub fn assign_if(mask: u64, out: &mut [u64], a: &[u64]) {
    debug_assert_eq!(out.len(), a.len(), "both are of one width");
    let mask = black_box(mask);
    for (out, a) in out.iter_mut().zip(a) {
        *out ^= mask & (*out ^ a);
    }
}

/// `a` + `b` into `a`, with the carry; `b` may be the shorter one.
pub fn add_assign(a: &mut [u64], b: &[u64]) -> u64 {
    let mut carry = 0;
    for (i, a) in a.iter_mut().enumerate() {
        *a = addc(*a, b.get(i).copied().unwrap_or(0), &mut carry);
    }
    carry
}

/// `a` - `b` into `a`, with the borrow; `b` may be the shorter one.
pub fn sub_assign(a: &mut [u64], b: &[u64]) -> u64 {
    let mut borrow = 0;
    for (i, a) in a.iter_mut().enumerate() {
        *a = subc(*a, b.get(i).copied().unwrap_or(0), &mut borrow);
    }
    borrow
}

/// bn_less_than_words, as 1 or 0.
pub fn is_less(a: &[u64], b: &[u64]) -> u64 {
    debug_assert_eq!(a.len(), b.len(), "both are of one width");
    let mut borrow = 0;
    for (a, b) in a.iter().zip(b) {
        subc(*a, *b, &mut borrow);
    }
    borrow
}

/// BN_equal_consttime, as 1 or 0.
pub fn is_equal(a: &[u64], b: &[u64]) -> u64 {
    debug_assert_eq!(a.len(), b.len(), "both are of one width");
    is_zero(a.iter().zip(b).fold(0, |any, (a, b)| any | (a ^ b)))
}

/// bn_mul_consttime.
pub fn mul(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = vec![0; a.len() + b.len()];
    bn_mul_normal(&mut out, a, b);
    out
}

/// maybe_rshift1_words: half of `a` where the mask is all ones.
fn half_if(mask: u64, a: &mut [u64]) {
    let mask = black_box(mask);
    for i in 0..a.len() {
        let above = a.get(i + 1).copied().unwrap_or(0);
        a[i] ^= mask & (a[i] ^ (a[i] >> 1 | above << 63));
    }
}

/// bn_rshift_secret_shift.
pub fn shr_secret(a: &mut [u64], by: u32) {
    for bit in 0..usize::BITS - (64 * a.len()).leading_zeros() {
        let (words, bits) = ((1usize << bit) / 64, (1usize << bit) % 64);
        let word = |i: usize| a.get(i).copied().unwrap_or(0);
        let shifted: Vec<u64> = (words..words + a.len())
            .map(|i| match bits {
                0 => word(i),
                _ => word(i) >> bits | word(i + 1) << (64 - bits),
            })
            .collect();
        assign_if(mask_of(u64::from(by >> bit & 1)), a, &shifted);
    }
}

/// bn_div_consttime, in binary: the quotient and the remainder.
pub fn div(numerator: &[u64], divisor: &[u64]) -> [Vec<u64>; 2] {
    let mut quotient = vec![0; numerator.len()];
    let mut remainder = vec![0; divisor.len()];
    for i in (0..64 * numerator.len()).rev() {
        // The remainder was below the divisor, so that twice that and a bit is below twice the divisor.
        let is_subtracted = double(&mut remainder, numerator[i / 64] >> (i % 64) & 1, divisor);
        quotient[i / 64] |= is_subtracted << (i % 64);
    }
    [quotient, remainder]
}

/// Twice `a`, which is below `n`, and a bit, less `n` where it is not below; and whether it was not, as 1 or 0.
fn double(a: &mut [u64], bit: u64, n: &[u64]) -> u64 {
    let mut out = bit;
    for word in a.iter_mut() {
        (*word, out) = (*word << 1 | out, *word >> 63);
    }
    let is_subtracted = out | (is_less(a, n) ^ 1);
    let mask = mask_of(is_subtracted);
    let mut borrow = 0;
    for (a, n) in a.iter_mut().zip(n) {
        *a = subc(*a, n & mask, &mut borrow);
    }
    is_subtracted
}

/// bn_lcm_consttime of two numbers of one width that are not zero, with bn_gcd_consttime: Stein's algorithm, where each turn halves at least
/// one of the two.
pub fn lcm(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (mut u, mut v) = (a.to_vec(), b.to_vec());
    let mut shift = 0;
    let odd = |word: u64| mask_of(word & 1);
    for _ in 0..128 * a.len() {
        let both_odd = odd(u[0]) & odd(v[0]);
        let mut less = u.clone();
        let u_is_less = mask_of(sub_assign(&mut less, &v));
        assign_if(both_odd & !u_is_less, &mut u, &less);
        less.copy_from_slice(&v);
        sub_assign(&mut less, &u);
        assign_if(both_odd & u_is_less, &mut v, &less);
        let (u_is_odd, v_is_odd) = (odd(u[0]), odd(v[0]));
        shift += (!u_is_odd & !v_is_odd & 1) as u32;
        half_if(!u_is_odd, &mut u);
        half_if(!v_is_odd, &mut v);
    }
    // One of the two is zero, and the other the odd part of the greatest common divisor.
    for (v, u) in v.iter_mut().zip(&u) {
        *v |= u;
    }
    let [mut out, _] = div(&mul(a, b), &v);
    shr_secret(&mut out, shift);
    out
}

/// A public divisor below 2^17 with its reciprocal, so that a secret is never the operand of the CPU's division (bn_mod_u16_consttime).
#[derive(Clone, Copy)]
pub struct SmallDivisor {
    d: u64,
    reciprocal: u64,
}

impl SmallDivisor {
    pub fn new(d: u32) -> SmallDivisor {
        assert!((2..1 << 17).contains(&d), "{d} is no small divisor");
        SmallDivisor {
            d: d.into(),
            reciprocal: u64::MAX / u64::from(d),
        }
    }

    /// The quotient and the remainder of a number below 2^63.
    fn div_rem(self, n: u64) -> (u64, u64) {
        let quotient = ((u128::from(n) * u128::from(self.reciprocal)) >> 64) as u64;
        let remainder = n - quotient * self.d;
        // The reciprocal is rounded down, by which the quotient may be one too small.
        let is_past = (remainder.wrapping_sub(self.d) >> 63) ^ 1;
        (quotient + is_past, remainder - (self.d & mask_of(is_past)))
    }

    pub fn rem_of(self, a: &[u64]) -> u64 {
        a.iter().rev().fold(0, |remainder, word| {
            let high = self.div_rem(remainder << 32 | word >> 32).1;
            self.div_rem(high << 32 | word & 0xffff_ffff).1
        })
    }

    /// The quotient over `a`, and the remainder.
    fn div_assign(self, a: &mut [u64]) -> u64 {
        a.iter_mut().rev().fold(0, |remainder, word| {
            let (high, remainder) = self.div_rem(remainder << 32 | *word >> 32);
            let (low, remainder) = self.div_rem(remainder << 32 | *word & 0xffff_ffff);
            *word = high << 32 | low;
            remainder
        })
    }

    /// The inverse of this divisor, a prime that does not divide `m`, modulo `m`: (k m + 1) / d for the k that makes the division even.
    pub fn inverse_modulo(self, m: &[u64]) -> Vec<u64> {
        let rest = self.rem_of(m);
        // m^-1 modulo d, by Fermat's little theorem.
        let mut inverse = 1;
        for i in (0..17).rev() {
            inverse = self.div_rem(inverse * inverse).1;
            if (self.d - 2) >> i & 1 == 1 {
                inverse = self.div_rem(inverse * rest).1;
            }
        }
        let mut out = mul(m, &[self.d - inverse]);
        add_assign(&mut out, &[1]);
        let remainder = self.div_assign(&mut out);
        debug_assert_eq!(remainder, 0, "the divisor does not divide the modulus");
        out.truncate(m.len());
        out
    }
}

/// BN_MONT_CTX of an odd modulus that is a secret.
#[derive(Clone)]
pub struct Mont {
    n: Vec<u64>,
    n0: u64,
    /// R^2 modulo n, where R is 2^64 to the power of the width.
    rr: Vec<u64>,
}

impl Mont {
    /// BN_MONT_CTX_new_consttime.
    pub fn new(n: &[u64]) -> Mont {
        let mut rr = vec![0; n.len()];
        rr[0] = 1;
        for _ in 0..128 * n.len() {
            double(&mut rr, 0, n);
        }
        Mont::with_rr(n, &rr)
    }

    /// The same where `rr` is known. Who calls has seen that the modulus is odd.
    pub fn with_rr(n: &[u64], rr: &[u64]) -> Mont {
        debug_assert!(n[0] & 1 == 1, "Montgomery reduction is by an odd modulus");
        Mont {
            n: n.to_vec(),
            n0: bn_neg_inv_mod_u64(n[0]),
            rr: rr.to_vec(),
        }
    }

    pub fn n(&self) -> &[u64] {
        &self.n
    }

    pub fn rr(&self) -> &[u64] {
        &self.rr
    }

    /// `a` b R^-1 modulo n over `out`, for `a` and `b` below R of which one is below n.
    pub fn mul(&self, out: &mut [u64], a: &[u64], b: &[u64]) {
        let width = self.n.len();
        assert!(a.len() == width && b.len() == width && out.len() == width);
        out.fill(0);
        let mut top = 0;
        for word in b {
            let mut carry = 0;
            for (out, a) in out.iter_mut().zip(a) {
                let sum = u128::from(*a) * u128::from(*word) + u128::from(*out) + u128::from(carry);
                (*out, carry) = (sum as u64, (sum >> 64) as u64);
            }
            let high = u128::from(top) + u128::from(carry);
            let m = out[0].wrapping_mul(self.n0);
            let sum = u128::from(m) * u128::from(self.n[0]) + u128::from(out[0]);
            let mut carry = (sum >> 64) as u64;
            for i in 1..width {
                let sum =
                    u128::from(m) * u128::from(self.n[i]) + u128::from(out[i]) + u128::from(carry);
                (out[i - 1], carry) = (sum as u64, (sum >> 64) as u64);
            }
            let high = high + u128::from(carry);
            (out[width - 1], top) = (high as u64, (high >> 64) as u64);
        }
        self.reduce_once(out, top);
    }

    /// bn_reduce_once_in_place.
    fn reduce_once(&self, a: &mut [u64], carry: u64) {
        // Below the modulus where the subtraction borrows and there is no carry to borrow from.
        let mask = !mask_of(is_less(a, &self.n) & (carry ^ 1));
        let mut borrow = 0;
        for (a, n) in a.iter_mut().zip(&self.n) {
            *a = subc(*a, n & mask, &mut borrow);
        }
    }

    /// bn_mod_sub_consttime over `a`.
    pub fn sub_assign(&self, a: &mut [u64], b: &[u64]) {
        let mask = mask_of(sub_assign(a, b));
        let mut carry = 0;
        for (a, n) in a.iter_mut().zip(&self.n) {
            *a = addc(*a, n & mask, &mut carry);
        }
    }

    /// mod_montgomery: a number below n R, of whatever width, modulo n.
    pub fn reduce(&self, a: &[u64]) -> Vec<u64> {
        let width = self.n.len();
        let mut wide = a.to_vec();
        wide.resize(2 * width, 0);
        // BN_from_montgomery: a R^-1.
        let mut top = 0;
        for i in 0..width {
            let m = wide[i].wrapping_mul(self.n0);
            let mut carry = 0;
            for (wide, n) in wide[i..].iter_mut().zip(&self.n) {
                let sum = u128::from(m) * u128::from(*n) + u128::from(*wide) + u128::from(carry);
                (*wide, carry) = (sum as u64, (sum >> 64) as u64);
            }
            let sum = u128::from(wide[i + width]) + u128::from(carry) + u128::from(top);
            (wide[i + width], top) = (sum as u64, (sum >> 64) as u64);
        }
        let mut out = wide.split_off(width);
        self.reduce_once(&mut out, top);
        self.to_montgomery(&out)
    }

    pub fn to_montgomery(&self, a: &[u64]) -> Vec<u64> {
        let mut out = vec![0; a.len()];
        self.mul(&mut out, a, &self.rr);
        out
    }

    pub fn from_montgomery(&self, a: &[u64]) -> Vec<u64> {
        let mut out = vec![0; a.len()];
        self.mul(&mut out, a, &one(a.len()));
        out
    }

    /// bn_one_to_montgomery.
    pub fn one(&self) -> Vec<u64> {
        self.to_montgomery(&one(self.n.len()))
    }
}

/// 1 of a width.
pub fn one(width: usize) -> Vec<u64> {
    let mut one = vec![0; width];
    one[0] = 1;
    one
}

/// The bits of an exponent that one entry of the table has, and the table's entries.
const WINDOW: usize = 5;
const TABLE: usize = 1 << WINDOW;

/// BN_mod_exp_mont_consttime as steps of one Montgomery multiplication each: the powers of the base from 0 to 31, and then for each window of
/// the exponent five squarings and the power that it names, which is read by reading all. The exponent's width is public.
#[derive(Clone, Default)]
pub struct ModExp {
    /// How many steps are done.
    at: usize,
    /// The result so far, in Montgomery form.
    result: Vec<u64>,
    table: Vec<u64>,
}

impl ModExp {
    /// Of a base below the modulus.
    pub fn new(mont: &Mont, base: &[u64]) -> ModExp {
        let one = mont.one();
        let mut table = one.clone();
        table.extend(mont.to_montgomery(base));
        ModExp {
            at: 0,
            result: one,
            table,
        }
    }

    /// How many steps it takes for an exponent of so many words.
    pub fn steps(width: usize) -> usize {
        TABLE - 2 + (64 * width).div_ceil(WINDOW) * (WINDOW + 1)
    }

    /// The next step, or false where all are done.
    pub fn step(&mut self, mont: &Mont, exponent: &[u64]) -> bool {
        let width = mont.n.len();
        if self.at == ModExp::steps(exponent.len()) {
            return false;
        }
        let mut out = vec![0; width];
        if self.at < TABLE - 2 {
            let last = &self.table[self.table.len() - width..];
            mont.mul(&mut out, last, &self.table[width..2 * width]);
            self.table.extend(&out);
        } else {
            let at = self.at - (TABLE - 2);
            let windows = (64 * exponent.len()).div_ceil(WINDOW);
            if at % (WINDOW + 1) < WINDOW {
                mont.mul(&mut out, &self.result, &self.result);
            } else {
                let window = windows - 1 - at / (WINDOW + 1);
                let bit = |i: usize| exponent.get(i / 64).map_or(0, |word| word >> (i % 64) & 1);
                let digit = (0..WINDOW).fold(0, |digit, i| digit | bit(WINDOW * window + i) << i);
                let mut power = vec![0; width];
                for (i, entry) in self.table.chunks_exact(width).enumerate() {
                    assign_if(mask_of(is_zero(i as u64 ^ digit)), &mut power, entry);
                }
                mont.mul(&mut out, &self.result, &power);
            }
            self.result = out;
        }
        self.at += 1;
        true
    }

    /// The power in Montgomery form, where all steps are done.
    pub fn result(&self) -> &[u64] {
        &self.result
    }

    /// What `from_words` makes it again from.
    pub fn to_words(&self) -> Vec<u64> {
        [&[self.at as u64], &self.result[..], &self.table].concat()
    }

    pub fn from_words(words: &[u64], width: usize) -> ModExp {
        let (result, table) = words[1..].split_at(width);
        ModExp {
            at: words[0] as usize,
            result: result.to_vec(),
            table: table.to_vec(),
        }
    }

    /// All steps.
    pub fn run(mont: &Mont, base: &[u64], exponent: &[u64]) -> Vec<u64> {
        let mut power = ModExp::new(mont, base);
        while power.step(mont, exponent) {}
        power.result
    }
}
