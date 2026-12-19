//! Shifts, as BoringSSL's crypto/fipsmodule/bn/shift.cc.inc computes them over public shift counts.

use super::{BN_BITS2, Bignum, BnUlong};

/// BN_lshift: `a` * 2^`n`, minimal.
pub fn bn_lshift(a: &Bignum, n: usize) -> Bignum {
    let (nw, lb) = (n / BN_BITS2, n % BN_BITS2);
    let mut t = vec![0; a.d.len() + nw + 1];
    for (i, &l) in a.d.iter().enumerate().rev() {
        if lb == 0 {
            t[nw + i] = l;
        } else {
            t[nw + i + 1] |= l >> (BN_BITS2 - lb);
            t[nw + i] = l << lb;
        }
    }
    let mut r = Bignum { d: t };
    r.set_minimal_width();
    r
}

/// bn_rshift_words: `r` = `a` / 2^`shift`, both of `a`'s width.
pub fn bn_rshift_words(r: &mut [BnUlong], a: &[BnUlong], shift: usize) {
    let num = a.len();
    debug_assert_eq!(r.len(), num);
    let (shift_words, shift_bits) = (shift / BN_BITS2, shift % BN_BITS2);
    if shift_words >= num {
        r.fill(0);
        return;
    }
    if shift_bits == 0 {
        r[..num - shift_words].copy_from_slice(&a[shift_words..]);
    } else {
        for i in shift_words..num - 1 {
            r[i - shift_words] = (a[i] >> shift_bits) | (a[i + 1] << (BN_BITS2 - shift_bits));
        }
        r[num - 1 - shift_words] = a[num - 1] >> shift_bits;
    }
    r[num - shift_words..].fill(0);
}

/// BN_rshift: `a` / 2^`n`, minimal.
pub fn bn_rshift(a: &Bignum, n: usize) -> Bignum {
    let mut r = Bignum {
        d: vec![0; a.d.len()],
    };
    bn_rshift_words(&mut r.d, &a.d, n);
    r.set_minimal_width();
    r
}
