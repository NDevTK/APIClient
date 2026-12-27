//! The word arithmetic of BoringSSL's crypto/fipsmodule/bn/generic.cc.inc, its portable C under BN_ULLONG: each
//! word product is one 64x64->128-bit multiplication and every carry is arithmetic, so no word's value steers a
//! branch. The comba routines, unrolled forms of the same products for 4- and 8-word operands, are not ported:
//! mul.rs runs every product through bn_mul_normal and bn_sqr_normal, which compute the same words.

use super::{BN_BITS2, BnUlong};

/// mul_add: `r` + `a` * `w` + `c`, returning the low word and leaving the high one in `c`.
fn mul_add(r: BnUlong, a: BnUlong, w: BnUlong, c: &mut BnUlong) -> BnUlong {
    let t = u128::from(w) * u128::from(a) + u128::from(r) + u128::from(*c);
    *c = (t >> BN_BITS2) as BnUlong;
    t as BnUlong
}

/// CRYPTO_addc_w: `x` + `y` + `carry`, with the carry out in `carry`.
pub fn addc(x: BnUlong, y: BnUlong, carry: &mut BnUlong) -> BnUlong {
    let t = u128::from(x) + u128::from(y) + u128::from(*carry);
    *carry = (t >> BN_BITS2) as BnUlong;
    t as BnUlong
}

/// CRYPTO_subc_w: `x` - `y` - `borrow`, with the borrow out in `borrow`.
pub fn subc(x: BnUlong, y: BnUlong, borrow: &mut BnUlong) -> BnUlong {
    let t = u128::from(x)
        .wrapping_sub(u128::from(y))
        .wrapping_sub(u128::from(*borrow));
    *borrow = ((t >> BN_BITS2) as BnUlong) & 1;
    t as BnUlong
}

/// bn_mul_add_words: `rp` += `ap` * `w`, returning the carry word.
pub fn bn_mul_add_words(rp: &mut [BnUlong], ap: &[BnUlong], w: BnUlong) -> BnUlong {
    debug_assert_eq!(rp.len(), ap.len());
    let mut c = 0;
    for (r, &a) in rp.iter_mut().zip(ap) {
        *r = mul_add(*r, a, w, &mut c);
    }
    c
}

/// bn_mul_words: `rp` = `ap` * `w`, returning the carry word.
pub fn bn_mul_words(rp: &mut [BnUlong], ap: &[BnUlong], w: BnUlong) -> BnUlong {
    debug_assert_eq!(rp.len(), ap.len());
    let mut c = 0;
    for (r, &a) in rp.iter_mut().zip(ap) {
        *r = mul_add(0, a, w, &mut c);
    }
    c
}

/// bn_sqr_add_words: `r`, twice `a`'s width, += each a[i]² at word 2i.
pub fn bn_sqr_add_words(r: &mut [BnUlong], a: &[BnUlong]) {
    debug_assert_eq!(r.len(), 2 * a.len());
    let mut carry = 0;
    for (r, &a) in r.as_chunks_mut::<2>().0.iter_mut().zip(a) {
        let t = u128::from(a) * u128::from(a);
        r[0] = addc(r[0], t as BnUlong, &mut carry);
        r[1] = addc(r[1], (t >> BN_BITS2) as BnUlong, &mut carry);
    }
}

/// bn_add_words: `r` = `a` + `b`, returning the carry.
pub fn bn_add_words(r: &mut [BnUlong], a: &[BnUlong], b: &[BnUlong]) -> BnUlong {
    debug_assert!(r.len() == a.len() && r.len() == b.len());
    let mut carry = 0;
    for ((r, &a), &b) in r.iter_mut().zip(a).zip(b) {
        *r = addc(a, b, &mut carry);
    }
    carry
}

/// bn_add_words with `r` as its first operand: `r` += `b`, returning the carry.
pub fn bn_add_words_in_place(r: &mut [BnUlong], b: &[BnUlong]) -> BnUlong {
    debug_assert_eq!(r.len(), b.len());
    let mut carry = 0;
    for (r, &b) in r.iter_mut().zip(b) {
        *r = addc(*r, b, &mut carry);
    }
    carry
}

/// bn_sub_words: `r` = `a` - `b`, returning the borrow.
pub fn bn_sub_words(r: &mut [BnUlong], a: &[BnUlong], b: &[BnUlong]) -> BnUlong {
    debug_assert!(r.len() == a.len() && r.len() == b.len());
    let mut borrow = 0;
    for ((r, &a), &b) in r.iter_mut().zip(a).zip(b) {
        *r = subc(a, b, &mut borrow);
    }
    borrow
}

/// bn_sub_words with `r` as its first operand: `r` -= `b`, returning the borrow.
pub fn bn_sub_words_in_place(r: &mut [BnUlong], b: &[BnUlong]) -> BnUlong {
    debug_assert_eq!(r.len(), b.len());
    let mut borrow = 0;
    for (r, &b) in r.iter_mut().zip(b) {
        *r = subc(*r, b, &mut borrow);
    }
    borrow
}
