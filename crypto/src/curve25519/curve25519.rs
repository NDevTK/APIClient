//! X25519 (RFC 7748 §5) as BoringSSL's crypto/curve25519/curve25519.cc computes it: X25519 is
//! x25519_scalar_mult_generic's Montgomery ladder, and X25519_public_from_private multiplies the Ed25519 base
//! point with the precomputed table and maps the result to its Montgomery u-coordinate, all over
//! fiat-crypto's curve25519_64 field.

use super::curve25519_tables::K25519_PRECOMP;
use crate::internal::{
    constant_time_conditional_memxor, constant_time_eq_w, constant_time_is_zero_w,
    constant_time_msb_w,
};
use crate::mem::crypto_memcmp;
use crate::third_party::fiat::curve25519_64::{
    fiat_25519_add, fiat_25519_carry, fiat_25519_carry_mul, fiat_25519_carry_scmul_121666,
    fiat_25519_carry_square, fiat_25519_from_bytes, fiat_25519_opp, fiat_25519_sub,
    fiat_25519_to_bytes,
};

/// curve25519.h's sizes: a private key, a public value and a shared key are each 32 bytes.
pub const X25519_PRIVATE_KEY_LEN: usize = 32;
pub const X25519_PUBLIC_VALUE_LEN: usize = 32;
pub const X25519_SHARED_KEY_LEN: usize = 32;

/// fe: a field element with tight bounds, five 51-bit limbs (fiat's tight_field_element).
#[derive(Clone, Copy)]
pub(super) struct Fe(pub [u64; 5]);

/// fe_loose: a field element with loose bounds (fiat's loose_field_element).
#[derive(Clone, Copy)]
pub(super) struct FeLoose(pub [u64; 5]);

/// assert_fe: every limb within the tight bounds, each at most 0x8cccccccccccc.
fn assert_fe(f: &[u64; 5]) {
    debug_assert!(
        f.iter().all(|&l| l <= 0x8cccccccccccc),
        "a tight field element's limbs are at most 0x8cccccccccccc: {f:x?}"
    );
}

/// assert_fe_loose: every limb within the loose bounds, each at most 0x1a666666666664.
fn assert_fe_loose(f: &[u64; 5]) {
    debug_assert!(
        f.iter().all(|&l| l <= 0x1a666666666664),
        "a loose field element's limbs are at most 0x1a666666666664: {f:x?}"
    );
}

/// fe_frombytes: a little-endian 255-bit number, the top bit of `s` ignored.
pub(super) fn fe_frombytes(s: &[u8; 32]) -> Fe {
    let mut s_copy = *s;
    s_copy[31] &= 0x7f;
    let mut h = [0u64; 5];
    fiat_25519_from_bytes(&mut h, &s_copy);
    assert_fe(&h);
    Fe(h)
}

pub(super) fn fe_tobytes(f: &Fe) -> [u8; 32] {
    assert_fe(&f.0);
    let mut s = [0u8; 32];
    fiat_25519_to_bytes(&mut s, &f.0);
    s
}

pub(super) fn fe_0() -> Fe {
    Fe([0; 5])
}

pub(super) fn fe_1() -> Fe {
    Fe([1, 0, 0, 0, 0])
}

pub(super) fn fe_add(f: &Fe, g: &Fe) -> FeLoose {
    assert_fe(&f.0);
    assert_fe(&g.0);
    let mut h = [0u64; 5];
    fiat_25519_add(&mut h, &f.0, &g.0);
    assert_fe_loose(&h);
    FeLoose(h)
}

pub(super) fn fe_sub(f: &Fe, g: &Fe) -> FeLoose {
    assert_fe(&f.0);
    assert_fe(&g.0);
    let mut h = [0u64; 5];
    fiat_25519_sub(&mut h, &f.0, &g.0);
    assert_fe_loose(&h);
    FeLoose(h)
}

pub(super) fn fe_mul_impl(in1: &[u64; 5], in2: &[u64; 5]) -> Fe {
    assert_fe_loose(in1);
    assert_fe_loose(in2);
    let mut out = [0u64; 5];
    fiat_25519_carry_mul(&mut out, in1, in2);
    assert_fe(&out);
    Fe(out)
}

pub(super) fn fe_sq_impl(f: &[u64; 5]) -> Fe {
    assert_fe_loose(f);
    let mut h = [0u64; 5];
    fiat_25519_carry_square(&mut h, f);
    assert_fe(&h);
    Fe(h)
}

fn fe_mul121666(f: &FeLoose) -> Fe {
    assert_fe_loose(&f.0);
    let mut h = [0u64; 5];
    fiat_25519_carry_scmul_121666(&mut h, &f.0);
    assert_fe(&h);
    Fe(h)
}

/// fe_cswap: swaps `f` and `g` when `b` is 1, without a branch on `b`.
fn fe_cswap(f: &mut Fe, g: &mut Fe, b: u64) {
    let b = 0u64.wrapping_sub(core::hint::black_box(b));
    for (f, g) in f.0.iter_mut().zip(&mut g.0) {
        let x = (*f ^ *g) & b;
        *f ^= x;
        *g ^= x;
    }
}

pub(super) fn fe_loose_invert(z: &[u64; 5]) -> Fe {
    let t0 = fe_sq_impl(z);
    let mut t1 = fe_sq_impl(&t0.0);
    for _ in 1..2 {
        t1 = fe_sq_impl(&t1.0);
    }
    t1 = fe_mul_impl(z, &t1.0);
    let t0 = fe_mul_impl(&t0.0, &t1.0);
    let mut t2 = fe_sq_impl(&t0.0);
    t1 = fe_mul_impl(&t1.0, &t2.0);
    t2 = fe_sq_impl(&t1.0);
    for _ in 1..5 {
        t2 = fe_sq_impl(&t2.0);
    }
    t1 = fe_mul_impl(&t2.0, &t1.0);
    t2 = fe_sq_impl(&t1.0);
    for _ in 1..10 {
        t2 = fe_sq_impl(&t2.0);
    }
    t2 = fe_mul_impl(&t2.0, &t1.0);
    let mut t3 = fe_sq_impl(&t2.0);
    for _ in 1..20 {
        t3 = fe_sq_impl(&t3.0);
    }
    t2 = fe_mul_impl(&t3.0, &t2.0);
    t2 = fe_sq_impl(&t2.0);
    for _ in 1..10 {
        t2 = fe_sq_impl(&t2.0);
    }
    t1 = fe_mul_impl(&t2.0, &t1.0);
    t2 = fe_sq_impl(&t1.0);
    for _ in 1..50 {
        t2 = fe_sq_impl(&t2.0);
    }
    t2 = fe_mul_impl(&t2.0, &t1.0);
    t3 = fe_sq_impl(&t2.0);
    for _ in 1..100 {
        t3 = fe_sq_impl(&t3.0);
    }
    t2 = fe_mul_impl(&t3.0, &t2.0);
    t2 = fe_sq_impl(&t2.0);
    for _ in 1..50 {
        t2 = fe_sq_impl(&t2.0);
    }
    t1 = fe_mul_impl(&t2.0, &t1.0);
    t1 = fe_sq_impl(&t1.0);
    for _ in 1..5 {
        t1 = fe_sq_impl(&t1.0);
    }
    fe_mul_impl(&t1.0, &t0.0)
}

/// x25519_scalar_mult_generic: the u-coordinate of `scalar` (clamped as RFC 7748 §5 decodes it) times the
/// point whose u-coordinate is `point`. The ladder was proven in Coq to compute scalar multiplication for any
/// x1 != 0 on the curve or its twist, and to give z2 = z3 = 0 from x1 = 0 (fiat-crypto's XZProofs.v). The
/// x25519_NEON and ADX paths BoringSSL dispatches to are assembly, which safe Rust cannot carry, so every CPU
/// runs this one.
fn x25519_scalar_mult_generic(scalar: &[u8; 32], point: &[u8; 32]) -> [u8; 32] {
    let mut e = *scalar;
    e[0] &= 248;
    e[31] &= 127;
    e[31] |= 64;

    let x1 = fe_frombytes(point);
    let mut x2 = fe_1();
    let mut z2 = fe_0();
    let mut x3 = x1;
    let mut z3 = fe_1();

    let mut swap = 0u64;
    for pos in (0..=254usize).rev() {
        let b = u64::from(1 & (e[pos / 8] >> (pos & 7)));
        swap ^= b;
        fe_cswap(&mut x2, &mut x3, swap);
        fe_cswap(&mut z2, &mut z3, swap);
        swap = b;
        let tmp0l = fe_sub(&x3, &z3);
        let tmp1l = fe_sub(&x2, &z2);
        let x2l = fe_add(&x2, &z2);
        let z2l = fe_add(&x3, &z3);
        z3 = fe_mul_impl(&tmp0l.0, &x2l.0);
        z2 = fe_mul_impl(&z2l.0, &tmp1l.0);
        let tmp0 = fe_sq_impl(&tmp1l.0);
        let tmp1 = fe_sq_impl(&x2l.0);
        let x3l = fe_add(&z3, &z2);
        let z2l = fe_sub(&z3, &z2);
        x2 = fe_mul_impl(&tmp1.0, &tmp0.0);
        let tmp1l = fe_sub(&tmp1, &tmp0);
        z2 = fe_sq_impl(&z2l.0);
        z3 = fe_mul121666(&tmp1l);
        x3 = fe_sq_impl(&x3l.0);
        let tmp0l = fe_add(&tmp0, &z3);
        z3 = fe_mul_impl(&x1.0, &z2.0);
        z2 = fe_mul_impl(&tmp1l.0, &tmp0l.0);
    }
    fe_cswap(&mut x2, &mut x3, swap);
    fe_cswap(&mut z2, &mut z3, swap);

    let z2 = fe_loose_invert(&z2.0);
    let x2 = fe_mul_impl(&x2.0, &z2.0);
    fe_tobytes(&x2)
}

/// fe_frombytes_strict: `s` with its top bit clear.
fn fe_frombytes_strict(s: &[u8; 32]) -> Fe {
    debug_assert_eq!(
        s[31] & 0x80,
        0,
        "fiat_25519_from_bytes requires the top-most bit be clear"
    );
    let mut h = [0u64; 5];
    fiat_25519_from_bytes(&mut h, s);
    assert_fe(&h);
    Fe(h)
}

pub(super) fn fe_carry(f: &FeLoose) -> Fe {
    assert_fe_loose(&f.0);
    let mut h = [0u64; 5];
    fiat_25519_carry(&mut h, &f.0);
    assert_fe(&h);
    Fe(h)
}

pub(super) fn fe_neg(f: &Fe) -> FeLoose {
    assert_fe(&f.0);
    let mut h = [0u64; 5];
    fiat_25519_opp(&mut h, &f.0);
    assert_fe_loose(&h);
    FeLoose(h)
}

/// fe_cmov: replaces `f` with `g` when `b` is 1.
fn fe_cmov(f: &mut FeLoose, g: &FeLoose, b: u64) {
    let b = 0u64.wrapping_sub(b);
    for (f, g) in f.0.iter_mut().zip(&g.0) {
        *f ^= (*f ^ g) & b;
    }
}

fn fe_copy_lt(f: &Fe) -> FeLoose {
    FeLoose(f.0)
}

fn fe_sq2_tt(f: &Fe) -> Fe {
    let h = fe_sq_impl(&f.0);
    fe_carry(&fe_add(&h, &h))
}

/// ge_p2: (X:Y:Z) satisfying x=X/Z, y=Y/Z.
pub(super) struct GeP2 {
    pub x: Fe,
    pub y: Fe,
    pub z: Fe,
}

/// ge_p3: (X:Y:Z:T) satisfying x=X/Z, y=Y/Z, XY=ZT.
pub(super) struct GeP3 {
    pub x: Fe,
    pub y: Fe,
    pub z: Fe,
    pub t: Fe,
}

/// ge_p1p1: ((X:Z),(Y:T)) satisfying x=X/Z, y=Y/T.
pub(super) struct GeP1P1 {
    pub x: FeLoose,
    pub y: FeLoose,
    pub z: FeLoose,
    pub t: FeLoose,
}

/// ge_precomp: (y+x, y-x, 2dxy).
pub(super) struct GePrecomp {
    pub yplusx: FeLoose,
    pub yminusx: FeLoose,
    pub xy2d: FeLoose,
}

fn ge_p3_0() -> GeP3 {
    GeP3 {
        x: fe_0(),
        y: fe_1(),
        z: fe_1(),
        t: fe_0(),
    }
}

fn ge_p3_to_p2(p: &GeP3) -> GeP2 {
    GeP2 {
        x: p.x,
        y: p.y,
        z: p.z,
    }
}

pub(super) fn ge_p1p1_to_p2(p: &GeP1P1) -> GeP2 {
    GeP2 {
        x: fe_mul_impl(&p.x.0, &p.t.0),
        y: fe_mul_impl(&p.y.0, &p.z.0),
        z: fe_mul_impl(&p.z.0, &p.t.0),
    }
}

pub(super) fn ge_p1p1_to_p3(p: &GeP1P1) -> GeP3 {
    GeP3 {
        x: fe_mul_impl(&p.x.0, &p.t.0),
        y: fe_mul_impl(&p.y.0, &p.z.0),
        z: fe_mul_impl(&p.z.0, &p.t.0),
        t: fe_mul_impl(&p.x.0, &p.y.0),
    }
}

/// ge_p2_dbl: r = 2 * p.
pub(super) fn ge_p2_dbl(p: &GeP2) -> GeP1P1 {
    let tr_x = fe_sq_impl(&p.x.0);
    let tr_z = fe_sq_impl(&p.y.0);
    let tr_t = fe_sq2_tt(&p.z);
    let ry = fe_add(&p.x, &p.y);
    let t0 = fe_sq_impl(&ry.0);
    let ry = fe_add(&tr_z, &tr_x);
    let rz = fe_sub(&tr_z, &tr_x);
    let tr_z = fe_carry(&ry);
    let rx = fe_sub(&t0, &tr_z);
    let tr_z = fe_carry(&rz);
    let rt = fe_sub(&tr_t, &tr_z);
    GeP1P1 {
        x: rx,
        y: ry,
        z: rz,
        t: rt,
    }
}

/// ge_p3_dbl: r = 2 * p.
pub(super) fn ge_p3_dbl(p: &GeP3) -> GeP1P1 {
    ge_p2_dbl(&ge_p3_to_p2(p))
}

/// ge_madd: r = p + q.
pub(super) fn ge_madd(p: &GeP3, q: &GePrecomp) -> GeP1P1 {
    let rx = fe_add(&p.y, &p.x);
    let ry = fe_sub(&p.y, &p.x);
    let tr_z = fe_mul_impl(&rx.0, &q.yplusx.0);
    let tr_y = fe_mul_impl(&ry.0, &q.yminusx.0);
    let tr_t = fe_mul_impl(&q.xy2d.0, &p.t.0);
    let rt = fe_add(&p.z, &p.z);
    let rx = fe_sub(&tr_z, &tr_y);
    let ry = fe_add(&tr_z, &tr_y);
    let tr_z = fe_carry(&rt);
    let rz = fe_add(&tr_z, &tr_t);
    let rt = fe_sub(&tr_z, &tr_t);
    GeP1P1 {
        x: rx,
        y: ry,
        z: rz,
        t: rt,
    }
}

fn cmov(t: &mut GePrecomp, u: &GePrecomp, b: u64) {
    fe_cmov(&mut t.yplusx, &u.yplusx, b);
    fe_cmov(&mut t.yminusx, &u.yminusx, b);
    fe_cmov(&mut t.xy2d, &u.xy2d, b);
}

/// table_select: |b| times 256^pos times the base point from k25519Precomp, negated if b is negative, read
/// without a secret-dependent index.
fn table_select(pos: usize, b: i8) -> GePrecomp {
    let bnegative = constant_time_msb_w(b as isize as usize) as u8;
    let babs = (b as u8).wrapping_sub((bnegative & b as u8) << 1);

    let mut t_bytes = [[0u8; 32]; 3];
    t_bytes[0][0] = (constant_time_is_zero_w(b as isize as usize) & 1) as u8;
    t_bytes[1][0] = t_bytes[0][0];
    for (i, entry) in K25519_PRECOMP[pos].iter().enumerate() {
        let mask = constant_time_eq_w(usize::from(babs), 1 + i);
        for (t, e) in t_bytes.iter_mut().zip(entry) {
            constant_time_conditional_memxor(t, e, mask);
        }
    }

    let yplusx = fe_frombytes_strict(&t_bytes[0]);
    let yminusx = fe_frombytes_strict(&t_bytes[1]);
    let xy2d = fe_frombytes_strict(&t_bytes[2]);
    let mut t = GePrecomp {
        yplusx: fe_copy_lt(&yplusx),
        yminusx: fe_copy_lt(&yminusx),
        xy2d: fe_copy_lt(&xy2d),
    };
    let minust = GePrecomp {
        yplusx: fe_copy_lt(&yminusx),
        yminusx: fe_copy_lt(&yplusx),
        xy2d: fe_neg(&xy2d),
    };
    cmov(&mut t, &minust, u64::from(bnegative >> 7));
    t
}

/// x25519_ge_scalarmult_base: a times the Ed25519 base point B, for a[31] <= 127, in radix-16 signed digits
/// with the precomputed table.
pub(super) fn x25519_ge_scalarmult_base(a: &[u8; 32]) -> GeP3 {
    debug_assert!(a[31] <= 127, "the scalar is below 2^255");
    let mut e = [0i8; 64];
    for (i, &byte) in a.iter().enumerate() {
        e[2 * i] = (byte & 15) as i8;
        e[2 * i + 1] = ((byte >> 4) & 15) as i8;
    }
    // Each e[i] is between 0 and 15, and e[63] between 0 and 7.
    let mut carry = 0i8;
    for ei in e.iter_mut().take(63) {
        *ei += carry;
        carry = (*ei + 8) >> 4;
        *ei -= carry << 4;
    }
    e[63] += carry;
    // Each e[i] is between -8 and 8.

    let mut h = ge_p3_0();
    for i in (1..64).step_by(2) {
        let t = table_select(i / 2, e[i]);
        h = ge_p1p1_to_p3(&ge_madd(&h, &t));
    }

    let r = ge_p3_dbl(&h);
    let s = ge_p1p1_to_p2(&r);
    let r = ge_p2_dbl(&s);
    let s = ge_p1p1_to_p2(&r);
    let r = ge_p2_dbl(&s);
    let s = ge_p1p1_to_p2(&r);
    let r = ge_p2_dbl(&s);
    h = ge_p1p1_to_p3(&r);

    for i in (0..64).step_by(2) {
        let t = table_select(i / 2, e[i]);
        h = ge_p1p1_to_p3(&ge_madd(&h, &t));
    }
    h
}

/// X25519_public_from_private: the u-coordinate of the clamped `private_key` times the base point, computed on
/// the Edwards curve with the precomputed table and mapped by u = (Z+Y)/(Z-Y).
pub fn x25519_public_from_private(
    private_key: &[u8; X25519_PRIVATE_KEY_LEN],
) -> [u8; X25519_PUBLIC_VALUE_LEN] {
    let mut e = *private_key;
    e[0] &= 248;
    e[31] &= 127;
    e[31] |= 64;
    let a = x25519_ge_scalarmult_base(&e);
    let zplusy = fe_add(&a.z, &a.y);
    let zminusy = fe_sub(&a.z, &a.y);
    let zminusy_inv = fe_loose_invert(&zminusy.0);
    fe_tobytes(&fe_mul_impl(&zplusy.0, &zminusy_inv.0))
}

/// X25519_keypair: a fresh private key from what `random` fills bytes with and its public value. The key's bits that RFC 7748 §5's
/// clamping fixes are set to the opposite of their clamped values, so an implementation that does not clamp
/// fails with every key this client sends rather than with some; the clamped scalar is unchanged.
pub fn x25519_keypair(
    mut random: impl FnMut(&mut [u8]),
) -> ([u8; X25519_PUBLIC_VALUE_LEN], [u8; X25519_PRIVATE_KEY_LEN]) {
    let mut private_key = [0u8; X25519_PRIVATE_KEY_LEN];
    random(&mut private_key);
    private_key[0] |= !248;
    private_key[31] &= !64;
    private_key[31] |= !127;
    (x25519_public_from_private(&private_key), private_key)
}

/// X25519 (RFC 7748 §6.1): the shared key of `private_key` and the peer's public value, or None when it is all
/// zeros, which a peer point of small order gives.
pub fn x25519(
    private_key: &[u8; X25519_PRIVATE_KEY_LEN],
    peer_public_value: &[u8; X25519_PUBLIC_VALUE_LEN],
) -> Option<[u8; X25519_SHARED_KEY_LEN]> {
    let out = x25519_scalar_mult_generic(private_key, peer_public_value);
    (crypto_memcmp(&[0; 32], &out) != 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(s: &str) -> [u8; 32] {
        let v: Vec<u8> = (0..64)
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
            .collect();
        v.try_into().expect("32 bytes")
    }

    /// x25519_test.cc's TestVector: RFC 7748 §5.2's two scalar multiplications and §6.1's key agreement.
    #[test]
    fn test_vector() {
        let (scalar1, point1) = (
            h("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4"),
            h("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c"),
        );
        let expected1 = h("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552");
        assert_eq!(x25519(&scalar1, &point1), Some(expected1));
        let (scalar2, point2) = (
            h("4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d"),
            h("e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493"),
        );
        let expected2 = h("95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957");
        assert_eq!(x25519(&scalar2, &point2), Some(expected2));

        let private_a = h("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
        let public_a = h("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a");
        let private_b = h("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        let public_b = h("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
        let secret = h("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742");
        assert_eq!(x25519_public_from_private(&private_a), public_a);
        assert_eq!(x25519_public_from_private(&private_b), public_b);
        assert_eq!(x25519(&private_a, &public_b), Some(secret));
        assert_eq!(x25519(&private_b, &public_a), Some(secret));
    }

    /// x25519_test.cc's SmallOrder: a point of small order gives the all-zero key, which X25519 refuses.
    #[test]
    fn small_order() {
        let point = h("e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800");
        assert_eq!(x25519_scalar_mult_generic(&[0x11; 32], &point), [0; 32]);
        assert_eq!(x25519(&[0x11; 32], &point), None);
    }

    /// x25519_test.cc's Iterated: RFC 7748 §5.2's 1000 iterations from the base point.
    #[test]
    fn iterated() {
        let (mut scalar, mut point) = ([0u8; 32], [0u8; 32]);
        scalar[0] = 9;
        point[0] = 9;
        for _ in 0..1000 {
            let out = x25519(&scalar, &point).expect("a contributory key");
            point = scalar;
            scalar = out;
        }
        assert_eq!(
            scalar,
            h("684cf59ba83309552800ef566f2f4d3c1c3887c49360e3875f2eb94d99532c51")
        );
    }

    /// The table-driven public value is the ladder's multiple of the base point u = 9 for keys whatever their
    /// clamped bits, and a keypair's private key carries the deliberately unclamped bits.
    #[test]
    fn public_from_private_is_the_ladder_on_the_base_point() {
        let mut base = [0u8; 32];
        base[0] = 9;
        let mut key = [7u8; 32];
        for i in 0..200 {
            key[i % 32] = key[i % 32].wrapping_mul(13).wrapping_add(i as u8);
            assert_eq!(
                x25519_public_from_private(&key),
                x25519_scalar_mult_generic(&key, &base),
                "key {i}"
            );
        }
        let (public, private) = x25519_keypair(|out| out.fill(0x5a));
        assert_eq!((private[0] & 7, private[31] & 0xc0), (7, 0x80));
        assert_eq!(public, x25519_scalar_mult_generic(&private, &base));
    }
}
