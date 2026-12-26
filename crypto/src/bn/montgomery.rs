//! Montgomery multiplication, as BoringSSL's crypto/fipsmodule/bn/montgomery.cc.inc and montgomery_inv.cc.inc
//! compute it without assembly: a product by bn_mul_consttime or bn_sqr_consttime, then the word-by-word
//! reduction and one constant-time subtraction, so the operands' values steer no branch.

use super::div::{bn_mod, bn_reduce_once};
use super::generic::{addc, bn_mul_add_words};
use super::mul::{bn_mul_consttime, bn_sqr_consttime};
use super::{BN_BITS2, Bignum, BnUlong};

/// BN_MONTGOMERY_MAX_WORDS: the widest modulus, OPENSSL_RSA_MAX_MODULUS_BITS of 16384 bits.
pub const BN_MONTGOMERY_MAX_WORDS: usize = 16384 / BN_BITS2;

/// BN_MONT_CTX: the modulus N, minimal; R = 2^(64 * N's width); RR = R² mod N, at N's width; and n0 = -1/N
/// mod 2^64.
#[derive(Clone, Debug)]
pub struct BnMontCtx {
    n: Bignum,
    rr: Bignum,
    n0: BnUlong,
}

impl BnMontCtx {
    /// BN_MONT_CTX_new_for_modulus (BN_MONT_CTX_set): None for a zero, even or wider than
    /// BN_MONTGOMERY_MAX_WORDS modulus. RR is 2^(2 lg R) mod N by BN_mod.
    pub fn new_for_modulus(modulus: &Bignum) -> Option<Self> {
        if modulus.is_zero() || !modulus.is_odd() || !modulus.fits_in_words(BN_MONTGOMERY_MAX_WORDS)
        {
            return None;
        }
        let mut n = modulus.clone();
        // N is kept minimal. Its size is public even where its value is not.
        n.set_minimal_width();
        let n0 = bn_mont_n0(&n);
        let lg_big_r = n.d.len() * BN_BITS2;
        let mut rr = Bignum::new();
        rr.set_bit(2 * lg_big_r);
        let mut rr = bn_mod(&rr, &n).expect("N is not zero");
        assert!(rr.resize_words(n.d.len()), "RR is reduced mod N");
        Some(Self { n, rr, n0 })
    }

    /// The modulus N.
    pub fn n(&self) -> &Bignum {
        &self.n
    }

    /// bn_less_than_montgomery_R: `bn` fits N's width, so it is below R.
    pub fn less_than_r(&self, bn: &Bignum) -> bool {
        bn.fits_in_words(self.n.d.len())
    }

    /// BN_mod_mul_montgomery (bn_mod_mul_montgomery_fallback): `a` * `b` / R mod N, at N's width. Both
    /// operands are below R, and their product below N*R, so the reduction's one subtraction reduces it.
    pub fn mod_mul_montgomery(&self, a: &Bignum, b: &Bignum) -> Bignum {
        debug_assert!(
            self.less_than_r(a) && self.less_than_r(b),
            "Montgomery operands are below R"
        );
        let tmp = if std::ptr::eq(a, b) {
            bn_sqr_consttime(a)
        } else {
            bn_mul_consttime(a, b)
        };
        bn_from_montgomery_word(self, tmp)
    }

    /// BN_to_montgomery: `a` * R mod N, the product with RR.
    pub fn to_montgomery(&self, a: &Bignum) -> Bignum {
        self.mod_mul_montgomery(a, &self.rr)
    }

    /// BN_from_montgomery: `a` / R mod N, for `a` below N*R.
    pub fn from_montgomery(&self, a: &Bignum) -> Bignum {
        bn_from_montgomery_word(self, a.clone())
    }
}

/// BN_from_montgomery_word: `r`, resized to twice N's width, reduced by `mont`.
fn bn_from_montgomery_word(mont: &BnMontCtx, mut r: Bignum) -> Bignum {
    let num_n = mont.n.d.len();
    assert!(
        r.resize_words(2 * num_n),
        "a Montgomery reduction's input is below N*R, within twice N's width"
    );
    let mut ret = Bignum { d: vec![0; num_n] };
    bn_from_montgomery_in_place(&mut ret.d, &mut r.d, mont);
    ret
}

/// bn_from_montgomery_in_place: `r` = `a` / R mod N for `a`, of twice N's width, below N*R. Multiples of N are
/// added until R divides `a`, which leaves `a` / R below 2N, then one subtraction of N reduces it.
fn bn_from_montgomery_in_place(r: &mut [BnUlong], a: &mut [BnUlong], mont: &BnMontCtx) {
    let n = &mont.n.d;
    let num_n = n.len();
    debug_assert!(r.len() == num_n && a.len() == 2 * num_n);
    let mut carry = 0;
    for i in 0..num_n {
        let w = a[i].wrapping_mul(mont.n0);
        let v = bn_mul_add_words(&mut a[i..i + num_n], n, w);
        a[i + num_n] = addc(a[i + num_n], v, &mut carry);
    }
    bn_reduce_once(r, &a[num_n..], carry, n);
}

/// bn_mont_n0: -1/N mod 2^64 for odd N, the factor each reduction step multiplies by (Gueron and Krasnov,
/// "Fast Prime Field Elliptic Curve Cryptography with 256 Bit Primes", Algorithm 1).
fn bn_mont_n0(n: &Bignum) -> BnUlong {
    debug_assert!(n.is_odd(), "a Montgomery modulus is odd");
    bn_neg_inv_mod_u64(n.d[0])
}

/// bn_neg_inv_mod_u64: -1/`n` mod 2^64 for odd `n`. If r = -1/n mod m then r(rn + 2) = -1/n mod m², and r = -n
/// holds mod 8, so five steps reach 2^64.
pub(super) fn bn_neg_inv_mod_u64(n: u64) -> u64 {
    debug_assert!(n % 2 == 1);
    let mut r = 0u64.wrapping_sub(n);
    for _ in 0..5 {
        r = r.wrapping_mul(r.wrapping_mul(n).wrapping_add(2));
    }
    r
}
