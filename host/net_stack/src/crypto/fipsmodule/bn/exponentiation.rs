//! Modular exponentiation, as BoringSSL's crypto/fipsmodule/bn/exponentiation.cc.inc's BN_mod_exp_mont computes
//! it: sliding windows over a public exponent, every step a Montgomery multiplication, so the base's value
//! steers no branch while the exponent's bits do.

use std::cmp::Ordering;

use super::montgomery::BnMontCtx;
use super::{Bignum, ucmp};

/// BN_window_bits_for_exponent_size: the window that minimises the multiplications for a `b`-bit exponent.
fn bn_window_bits_for_exponent_size(b: usize) -> usize {
    match b {
        672.. => 6,
        240.. => 5,
        80.. => 4,
        24.. => 3,
        _ => 1,
    }
}

/// BN_mod_exp_mont: `a`^`p` mod N. None when `a` is not below N (BN_R_INPUT_NOT_REDUCED); whether it is, unlike
/// its value, is public.
pub fn bn_mod_exp_mont(a: &Bignum, p: &Bignum, mont: &BnMontCtx) -> Option<Bignum> {
    if ucmp(a, mont.n()) != Ordering::Less {
        return None;
    }
    let bits = p.num_bits();
    if bits == 0 {
        // x^0 mod 1 is still zero.
        return Some(if mont.n().num_bits() == 1 {
            Bignum::new()
        } else {
            Bignum::from_word(1)
        });
    }
    // val[i] = a^(2i + 1), in Montgomery form: windows end on a set bit, so only odd powers are needed.
    let window = bn_window_bits_for_exponent_size(bits);
    let mut val = vec![mont.to_montgomery(a)];
    if window > 1 {
        let d = mont.mod_mul_montgomery(&val[0], &val[0]);
        for i in 1..1 << (window - 1) {
            let next = mont.mod_mul_montgomery(&val[i - 1], &d);
            val.push(next);
        }
    }
    // `p` is non-zero, so some window is; `r` is set at the first.
    let mut r: Option<Bignum> = None;
    let mut wstart = bits - 1;
    loop {
        if !p.is_bit_set(wstart) {
            if let Some(r) = &mut r {
                *r = mont.mod_mul_montgomery(r, r);
            }
            if wstart == 0 {
                break;
            }
            wstart -= 1;
            continue;
        }
        // wstart is on a set bit: take the longest window ending on a set bit.
        let (mut wvalue, mut wsize) = (1usize, 0usize);
        for i in 1..window.min(wstart + 1) {
            if p.is_bit_set(wstart - i) {
                wvalue <<= i - wsize;
                wvalue |= 1;
                wsize = i;
            }
        }
        debug_assert!(wvalue & 1 == 1 && wvalue < 1 << window);
        r = Some(match r {
            None => val[wvalue >> 1].clone(),
            Some(mut r) => {
                // Shift `r` to the end of the window.
                for _ in 0..=wsize {
                    r = mont.mod_mul_montgomery(&r, &r);
                }
                mont.mod_mul_montgomery(&r, &val[wvalue >> 1])
            }
        });
        if wstart == wsize {
            break;
        }
        wstart -= wsize + 1;
    }
    Some(mont.from_montgomery(&r.expect("a non-zero exponent has a set bit")))
}
