//! Products, as BoringSSL's crypto/fipsmodule/bn/mul.cc.inc computes them: schoolbook multiplication and
//! squaring over the words, whose running time depends on the widths alone.

use super::generic::{bn_mul_add_words, bn_mul_words, bn_sqr_add_words};
use super::{BN_BITS2, Bignum, BnUlong};

/// bn_mul_normal: `r`, of `a`'s and `b`'s widths together, = `a` * `b`.
pub fn bn_mul_normal(r: &mut [BnUlong], a: &[BnUlong], b: &[BnUlong]) {
    let (a, b) = if a.len() < b.len() { (b, a) } else { (a, b) };
    debug_assert_eq!(r.len(), a.len() + b.len());
    let na = a.len();
    if b.is_empty() {
        r.fill(0);
        return;
    }
    r[na] = bn_mul_words(&mut r[..na], a, b[0]);
    for (i, &w) in b.iter().enumerate().skip(1) {
        r[na + i] = bn_mul_add_words(&mut r[i..i + na], a, w);
    }
}

/// bn_sqr_normal: `r`, twice `a`'s width, = `a`²: the products a[i]*a[j] for i < j, doubled, plus each a[i]².
pub fn bn_sqr_normal(r: &mut [BnUlong], a: &[BnUlong]) {
    let n = a.len();
    debug_assert_eq!(r.len(), 2 * n);
    if n == 0 {
        return;
    }
    r.fill(0);
    for i in 0..n - 1 {
        // Row i: a[i] times every higher word, at offset 2i + 1.
        let len = n - 1 - i;
        let carry = bn_mul_add_words(&mut r[2 * i + 1..2 * i + 1 + len], &a[i + 1..], a[i]);
        r[i + n] = carry;
    }
    // Double `r` (bn_add_words(r, r, r), as a shift by one bit), giving the contribution of a[i] * a[j] for all
    // i != j. The sum fits in `r`, so the top bit shifted out is zero.
    let mut carry = 0;
    for w in r.iter_mut() {
        let top = *w >> (BN_BITS2 - 1);
        *w = (*w << 1) | carry;
        carry = top;
    }
    debug_assert_eq!(carry, 0, "a square fits twice its operand's width");
    bn_sqr_add_words(r, a);
}

/// bn_mul_consttime: `a` * `b`, of width `a`'s plus `b`'s (zero when either is), not minimised.
pub fn bn_mul_consttime(a: &Bignum, b: &Bignum) -> Bignum {
    if a.d.is_empty() || b.d.is_empty() {
        return Bignum::new();
    }
    let mut d = vec![0; a.d.len() + b.d.len()];
    bn_mul_normal(&mut d, &a.d, &b.d);
    Bignum { d }
}

/// bn_sqr_consttime: `a`², of twice `a`'s width, not minimised.
pub fn bn_sqr_consttime(a: &Bignum) -> Bignum {
    let mut d = vec![0; 2 * a.d.len()];
    bn_sqr_normal(&mut d, &a.d);
    Bignum { d }
}
