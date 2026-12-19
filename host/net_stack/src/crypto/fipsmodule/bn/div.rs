//! Division, as BoringSSL's crypto/fipsmodule/bn/div.cc.inc computes it: BN_div's long division over public
//! inputs, and bn_reduce_once, the constant-time final subtraction of Montgomery reduction.

use super::generic::{bn_add_words_in_place, bn_mul_words, bn_sub_words, bn_sub_words_in_place};
use super::shift::{bn_lshift, bn_rshift};
use super::{BN_BITS2, Bignum, BnUlong};

/// bn_div_rem_words: the quotient and remainder of the double word `nh`:`nl` by `d`, where the quotient fits a
/// word (`nh` < `d`). This is the BN_CAN_DIVIDE_ULLONG arm, a 128-by-64-bit division.
fn bn_div_rem_words(nh: BnUlong, nl: BnUlong, d: BnUlong) -> (BnUlong, BnUlong) {
    debug_assert!(nh < d, "the quotient of a word-sized divisor fits a word");
    let n = (u128::from(nh) << BN_BITS2) | u128::from(nl);
    let q = (n / u128::from(d)) as BnUlong;
    (q, nl.wrapping_sub(q.wrapping_mul(d)))
}

/// BN_div (Knuth, TAOCP vol. 2, §4.3.1 Algorithm D): the quotient and remainder of `numerator` by `divisor`,
/// minimal; None for a zero divisor (BN_R_DIV_BY_ZERO). The inputs are public: timing depends on them.
pub fn bn_div(numerator: &Bignum, divisor: &Bignum) -> Option<(Bignum, Bignum)> {
    if divisor.is_zero() {
        return None;
    }
    // D1: normalise so that the divisor's top bit is set.
    let norm_shift = BN_BITS2 - divisor.num_bits() % BN_BITS2;
    let sdiv = bn_lshift(divisor, norm_shift);
    let mut snum = bn_lshift(numerator, norm_shift);
    let div_n = sdiv.d.len();
    let d0 = sdiv.d[div_n - 1];
    let d1 = if div_n == 1 { 0 } else { sdiv.d[div_n - 2] };
    debug_assert!(
        d0 >> (BN_BITS2 - 1) == 1,
        "the normalised divisor's top bit is set"
    );
    // At least div_n + 1 words, the most significant zero (Knuth's extra u0 digit).
    let num_n = snum.d.len().max(div_n) + 1;
    snum.d.resize(num_n, 0);
    // D2: the quotient has num_n - div_n words.
    let mut res = vec![0; num_n - div_n];
    let mut tmp = vec![0; div_n + 1];
    for i in (0..num_n - div_n).rev() {
        let wnum = &mut snum.d[i..=i + div_n];
        let (n0, n1) = (wnum[div_n], wnum[div_n - 1]);
        // D3: q' = q or q + 1.
        let mut q;
        if n0 == d0 {
            // The true quotient is b - 1 or b - 2, since the divisor is normalised.
            q = BnUlong::MAX;
        } else {
            debug_assert!(n0 < d0);
            let mut rm;
            (q, rm) = bn_div_rem_words(n0, n1, d0);
            if div_n > 1 {
                let n2 = wnum[div_n - 2];
                let mut t2 = u128::from(d1) * u128::from(q);
                loop {
                    if t2 <= (u128::from(rm) << BN_BITS2) | u128::from(n2) {
                        break;
                    }
                    q -= 1;
                    rm = rm.wrapping_add(d0);
                    if rm < d0 {
                        // rm overflowed: the true value exceeds a word and the comparison above would exit.
                        break;
                    }
                    t2 -= u128::from(d1);
                }
            }
        }
        // D4 to D6: subtract q * sdiv; an underflow means q' was q + 1.
        tmp[div_n] = bn_mul_words(&mut tmp[..div_n], &sdiv.d, q);
        if bn_sub_words_in_place(wnum, &tmp) != 0 {
            q -= 1;
            // The addition's carry cancels the underflow.
            let carry = bn_add_words_in_place(&mut wnum[..div_n], &sdiv.d);
            wnum[div_n] = wnum[div_n].wrapping_add(carry);
        }
        res[i] = q;
    }
    let mut quotient = Bignum { d: res };
    quotient.set_minimal_width();
    snum.set_minimal_width();
    // D8: unnormalise the remainder.
    Some((quotient, bn_rshift(&snum, norm_shift)))
}

/// BN_mod (BN_nnmod, for the non-negative numbers here): `m` mod `d`; None for a zero `d`.
pub fn bn_mod(m: &Bignum, d: &Bignum) -> Option<Bignum> {
    bn_div(m, d).map(|(_, rem)| rem)
}

/// bn_reduce_once: `r` = `a` mod `m` for `a` < 2`m`, where `carry` is `a`'s word above `m`'s width, by one
/// subtraction whose result is selected in constant time. Returns the selection mask's borrow word.
pub fn bn_reduce_once(r: &mut [BnUlong], a: &[BnUlong], carry: BnUlong, m: &[BnUlong]) -> BnUlong {
    let carry = carry.wrapping_sub(bn_sub_words(r, a, m));
    // 0 <= a < 2m, so -m <= r < m: the carry word is zero when r >= 0 and all ones when r < 0, and then `a` is
    // the answer (bn_select_words(r, carry, a, r)).
    debug_assert!(
        carry.wrapping_add(1) <= 1,
        "bn_reduce_once's input is below twice the modulus"
    );
    for (r, &a) in r.iter_mut().zip(a) {
        *r = (carry & a) | (!carry & *r);
    }
    carry
}
