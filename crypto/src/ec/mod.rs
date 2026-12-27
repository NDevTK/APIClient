//! BoringSSL's crypto/fipsmodule/ec at 7968531b: the elliptic curves y^2 = x^3 - 3x + b over a prime field that TLS and certificates take,
//! their points in Jacobian coordinates and in Montgomery form (ec_montgomery.cc.inc), and a point times a scalar: in constant time
//! (simple_mul.cc.inc, and p256.cc.inc's comb for a base point with a table) and of public values (wnaf.cc.inc). A key is ec_key.cc.inc's.

mod builtin_curves;
#[cfg(test)]
mod ec_test;
mod p256_table;

use std::fmt::{self, Debug};
use std::marker::PhantomData;

pub use self::builtin_curves::{P256, P384, P521};
use crate::bn::montgomery_small::{
    Mont, add_words, bit, from_be_bytes, is_zero_mask, select, to_be_bytes,
};
use crate::mem::openssl_cleanse;

/// What `P256` has of its base point: by the half of 32 bits, and by the four bits less one.
type BaseComb<const N: usize> = [[Affine<N>; 15]; 2];

/// EC_GROUP: a curve whose field and whose order are primes of N words and of as many bits, the field's 3 modulo 4.
pub trait Curve<const N: usize>: Copy + Debug + Eq + 'static {
    const FIELD: Mont<N>;
    const ORDER: Mont<N>;
    const BITS: usize;
    const B: [u64; N];
    const G: Affine<N>;

    /// ec_felem_mul.
    fn mul(a: &[u64; N], b: &[u64; N]) -> [u64; N] {
        const { &Self::FIELD }.mul(a, b)
    }

    /// ec_felem_sqr.
    fn sqr(a: &[u64; N]) -> [u64; N] {
        Self::mul(a, a)
    }

    fn base_comb() -> Option<&'static BaseComb<N>> {
        None
    }
}

/// EC_AFFINE, never the point at infinity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Affine<const N: usize> {
    x: [u64; N],
    y: [u64; N],
}

/// EC_JACOBIAN: (x/z^2, y/z^3), and the point at infinity where z is zero.
#[derive(Clone, Copy)]
struct Jacobian<const N: usize> {
    x: [u64; N],
    y: [u64; N],
    z: [u64; N],
}

const fn field_bytes(bits: usize) -> usize {
    bits.div_ceil(8)
}

/// BN_num_bytes of the field, and of the order.
pub const fn field_len<C: Curve<N>, const N: usize>() -> usize {
    field_bytes(C::BITS)
}

/// ec_felem_one.
fn one<C: Curve<N>, const N: usize>() -> [u64; N] {
    C::FIELD.to_montgomery(&std::array::from_fn(|i| u64::from(i == 0)))
}

fn add<C: Curve<N>, const N: usize>(a: &[u64; N], b: &[u64; N]) -> [u64; N] {
    const { &C::FIELD }.add(a, b)
}

fn sub<C: Curve<N>, const N: usize>(a: &[u64; N], b: &[u64; N]) -> [u64; N] {
    const { &C::FIELD }.sub(a, b)
}

impl<const N: usize> Affine<N> {
    fn jacobian<C: Curve<N>>(&self) -> Jacobian<N> {
        Jacobian {
            x: self.x,
            y: self.y,
            z: one::<C, N>(),
        }
    }

    /// x^3 - 3x + b.
    fn rhs<C: Curve<N>>(x: &[u64; N]) -> [u64; N] {
        let cube = C::mul(&C::sqr(x), x);
        let three = add::<C, N>(&add::<C, N>(x, x), x);
        add::<C, N>(&sub::<C, N>(&cube, &three), &C::B)
    }

    /// ec_felem_from_bytes.
    fn felem<C: Curve<N>>(bytes: &[u8]) -> Option<[u64; N]> {
        let words = from_be_bytes(bytes)?;
        C::FIELD
            .is_reduced(&words)
            .then(|| C::FIELD.to_montgomery(&words))
    }

    /// EC_POINT_oct2point (SEC 1 §2.3.4 Octet-String-to-Elliptic-Curve-Point Conversion): an uncompressed or a compressed point on the curve,
    /// and not the one at infinity.
    fn from_bytes<C: Curve<N>>(bytes: &[u8]) -> Option<Affine<N>> {
        let len = field_len::<C, N>();
        match bytes.split_first()? {
            (4, rest) if rest.len() == 2 * len => {
                let (x, y) = rest.split_at(len);
                let (x, y) = (Self::felem::<C>(x)?, Self::felem::<C>(y)?);
                (C::sqr(&y) == Self::rhs::<C>(&x)).then_some(Affine { x, y })
            }
            // ec_point_set_compressed_coordinates. A root is the power (p + 1)/4 where p is 3 modulo 4.
            (form @ (2 | 3), rest) if rest.len() == len => {
                let x = Self::felem::<C>(rest)?;
                let square = Self::rhs::<C>(&x);
                let (above, carry) = add_words(
                    C::FIELD.modulus(),
                    &std::array::from_fn(|i| u64::from(i == 0)),
                );
                let power = std::array::from_fn(|i| {
                    above[i] >> 2 | above.get(i + 1).unwrap_or(&carry) << 62
                });
                let y = C::FIELD.exp(&square, &power, C::mul);
                if C::sqr(&y) != square {
                    return None;
                }
                let is_odd = C::FIELD.from_montgomery(&y)[0] & 1 == 1;
                if is_odd == (*form == 3) {
                    return Some(Affine { x, y });
                }
                // No curve here has a point whose y is zero: their orders are odd.
                let y = sub::<C, N>(&[0; N], &y);
                Some(Affine { x, y })
            }
            _ => None,
        }
    }

    /// ec_point_to_bytes.
    fn to_bytes<C: Curve<N>>(self, is_compressed: bool) -> Vec<u8> {
        let [x, y] = [self.x, self.y]
            .map(|felem| to_be_bytes(&C::FIELD.from_montgomery(&felem), field_len::<C, N>()));
        if is_compressed {
            [&[2 + (y[y.len() - 1] & 1)], &x[..]].concat()
        } else {
            [&[4], &x[..], &y].concat()
        }
    }
}

impl<const N: usize> Jacobian<N> {
    const INFINITY: Jacobian<N> = Jacobian {
        x: [0; N],
        y: [0; N],
        z: [0; N],
    };

    /// ec_point_select: `a` where the mask is all ones, and `b` where it is zero.
    fn select(mask: u64, a: &Self, b: &Self) -> Self {
        Jacobian {
            x: select(mask, &a.x, &b.x),
            y: select(mask, &a.y, &b.y),
            z: select(mask, &a.z, &b.z),
        }
    }

    /// ec_GFp_simple_is_at_infinity.
    fn is_at_infinity(&self) -> bool {
        is_zero_mask(&self.z) != 0
    }

    /// ec_GFp_mont_point_get_affine_coordinates of a point that is not the one at infinity, which the caller knows: a branch on it would be one
    /// on the scalar.
    fn affine<C: Curve<N>>(&self) -> Affine<N> {
        let inverse = C::FIELD.inverse0_prime(&self.z, C::mul);
        let square = C::sqr(&inverse);
        Affine {
            x: C::mul(&self.x, &square),
            y: C::mul(&self.y, &C::mul(&square, &inverse)),
        }
    }

    /// ec_GFp_mont_dbl for a curve whose a is -3: hyperelliptic.org/EFD's dbl-2001-b.
    fn dbl<C: Curve<N>>(&self) -> Self {
        let (add, sub) = (add::<C, N>, sub::<C, N>);
        let twice = |a: &[u64; N]| add(a, a);
        let delta = C::sqr(&self.z);
        let gamma = C::sqr(&self.y);
        let beta = C::mul(&self.x, &gamma);
        // 3 (x - delta) (x + delta)
        let above = add(&self.x, &delta);
        let alpha = C::mul(&sub(&self.x, &delta), &add(&twice(&above), &above));
        let four_beta = twice(&twice(&beta));
        let x = sub(&C::sqr(&alpha), &twice(&four_beta));
        // (y + z)^2 - gamma - delta
        let z = sub(&C::sqr(&add(&self.y, &self.z)), &add(&gamma, &delta));
        let eight = twice(&C::sqr(&twice(&gamma)));
        let y = sub(&C::mul(&alpha, &sub(&four_beta, &x)), &eight);
        Jacobian { x, y, z }
    }

    /// ec_GFp_mont_add in variable time where the points may be equal.
    fn add_public<C: Curve<N>>(&self, b: &Self) -> Self {
        let (sum, is_double) = self.add_or_double::<C>(b);
        if is_double != 0 { self.dbl::<C>() } else { sum }
    }

    /// ec_GFp_mont_add of points that are not equal, but for both at infinity.
    fn add<C: Curve<N>>(&self, b: &Self) -> Self {
        let (sum, is_double) = self.add_or_double::<C>(b);
        debug_assert_eq!(is_double, 0, "the caller's points are never equal");
        sum
    }

    /// hyperelliptic.org/EFD's add-2007-bl, and by select where a point is the one at infinity; and all ones where the points are equal, for
    /// which it does not hold.
    fn add_or_double<C: Curve<N>>(&self, b: &Self) -> (Self, u64) {
        let (add, sub) = (add::<C, N>, sub::<C, N>);
        let a = self;
        let (a_is_infinity, b_is_infinity) = (is_zero_mask(&a.z), is_zero_mask(&b.z));
        let z1z1 = C::sqr(&a.z);
        let z2z2 = C::sqr(&b.z);
        let u1 = C::mul(&a.x, &z2z2);
        let u2 = C::mul(&b.x, &z1z1);
        let s1 = C::mul(&a.y, &C::mul(&b.z, &z2z2));
        let s2 = C::mul(&b.y, &C::mul(&a.z, &z1z1));
        // (z1 + z2)^2 - z1z1 - z2z2
        let two_z1z2 = sub(&sub(&C::sqr(&add(&a.z, &b.z)), &z1z1), &z2z2);
        let h = sub(&u2, &u1);
        let r = sub(&s2, &s1);
        let r = add(&r, &r);
        let is_double = is_zero_mask(&h) & is_zero_mask(&r) & !a_is_infinity & !b_is_infinity;
        let i = C::sqr(&add(&h, &h));
        let j = C::mul(&h, &i);
        let v = C::mul(&u1, &i);
        let x = sub(&sub(&sub(&C::sqr(&r), &j), &v), &v);
        let s1j = C::mul(&s1, &j);
        let y = sub(&sub(&C::mul(&r, &sub(&v, &x)), &s1j), &s1j);
        let z = C::mul(&h, &two_z1z2);
        let sum = Self::select(a_is_infinity, b, &Jacobian { x, y, z });
        (Self::select(b_is_infinity, a, &sum), is_double)
    }

    /// ec_GFp_mont_mul: by windows of five bits, unsigned, so that the points that are added are never equal: what is there is 32 times a
    /// multiple of the point that is less than its order, and what comes is less than 32 times it.
    fn mul<C: Curve<N>>(&self, scalar: &[u64; N]) -> Self {
        let mut multiples = [Self::INFINITY; 32];
        multiples[1] = *self;
        for i in 2..32 {
            multiples[i] = if i % 2 == 0 {
                multiples[i / 2].dbl::<C>()
            } else {
                multiples[i - 1].add::<C>(self)
            };
        }
        let mut out = None;
        for i in (0..C::BITS).rev() {
            if let Some(out) = &mut out {
                *out = Self::dbl::<C>(out);
            }
            if i % 5 == 0 {
                let window = (0..5).fold(0, |window, at| window | bit(scalar, i + at) << at);
                let mut found = Self::INFINITY;
                for (i, multiple) in multiples.iter().enumerate() {
                    found = Self::select(is_zero_mask(&[i as u64 ^ window]), multiple, &found);
                }
                out = Some(match out {
                    Some(out) => out.add::<C>(&found),
                    None => found,
                });
            }
        }
        out.expect("bit 0 ends a window")
    }

    /// ec_GFp_nistp256_point_mul_base, or ec_GFp_mont_mul_base where the curve has no table. No two points that are added are equal: each is the
    /// base point times a part of the scalar, whose bits are at other places than the other's, and the scalar is less than the order.
    fn mul_base<C: Curve<N>>(scalar: &[u64; N]) -> Self {
        let Some(comb) = C::base_comb() else {
            return C::G.jacobian::<C>().mul::<C>(scalar);
        };
        let mut out = Self::INFINITY;
        for i in (0..COMB_BITS).rev() {
            if i != COMB_BITS - 1 {
                out = out.dbl::<C>();
            }
            for (half, comb) in comb.iter().enumerate().rev() {
                let window = comb_window(scalar, half, i);
                let mut found = Self::INFINITY;
                for (i, point) in comb.iter().enumerate() {
                    let mask = is_zero_mask(&[(i as u64 + 1) ^ window]);
                    found.x = select(mask, &point.x, &found.x);
                    found.y = select(mask, &point.y, &found.y);
                }
                found.z = select(is_zero_mask(&[window]), &[0; N], &one::<C, N>());
                out = out.add::<C>(&found);
            }
        }
        out
    }

    /// ec_GFp_nistp256_point_mul_public and ec_GFp_mont_mul_public_batch, in variable time: the base point times one scalar and `point` times
    /// the other.
    fn mul_public<C: Curve<N>>(g_scalar: &[u64; N], point: &Affine<N>, scalar: &[u64; N]) -> Self {
        let comb = C::base_comb();
        let mut others = vec![(wnaf(scalar, C::BITS), odd_multiples::<C, N>(point))];
        if comb.is_none() {
            others.push((wnaf(g_scalar, C::BITS), odd_multiples::<C, N>(&C::G)));
        }
        let mut out = Self::INFINITY;
        let mut is_at_infinity = true;
        let mut plus = |out: &mut Self, point: &Self| {
            *out = if is_at_infinity {
                *point
            } else {
                out.add_public::<C>(point)
            };
            is_at_infinity = false;
        };
        for i in (0..=C::BITS).rev() {
            out = out.dbl::<C>();
            if let Some(comb) = comb.filter(|_| i < COMB_BITS) {
                for (half, comb) in comb.iter().enumerate() {
                    let window = comb_window(g_scalar, half, i) as usize;
                    if window != 0 {
                        plus(&mut out, &comb[window - 1].jacobian::<C>());
                    }
                }
            }
            for (digits, multiples) in &others {
                let digit = digits[i];
                if digit != 0 {
                    let mut point = multiples[usize::from(digit.unsigned_abs()) / 2];
                    if digit < 0 {
                        point.y = sub::<C, N>(&[0; N], &point.y);
                    }
                    plus(&mut out, &point);
                }
            }
        }
        out
    }

    /// ec_GFp_mont_cmp_x_coordinate, in variable time: whether the point's x is `r` modulo the order. The order is less than the field's prime,
    /// and x may be past it.
    fn has_x_of<C: Curve<N>>(&self, r: &[u64; N]) -> bool {
        if self.is_at_infinity() {
            return false;
        }
        let square = C::sqr(&self.z);
        let x = C::FIELD.from_montgomery(&self.x);
        // `r` is not in Montgomery form, so that the product is not either.
        let is_x = |r: &[u64; N]| C::mul(r, &square) == x;
        let (above, carry) = add_words(r, C::ORDER.modulus());
        is_x(r) || (carry == 0 && C::FIELD.is_reduced(&above) && is_x(&above))
    }
}

/// How far apart the two halves of `BaseComb` are.
const COMB_BITS: usize = 32;

/// The four bits of a scalar that `BaseComb`'s half has a point for, `i` bits up.
fn comb_window<const N: usize>(scalar: &[u64; N], half: usize, i: usize) -> u64 {
    (0..4).fold(0, |window, at| {
        window | bit(scalar, 64 * at + COMB_BITS * half + i) << at
    })
}

/// EC_WNAF_WINDOW_BITS and EC_WNAF_TABLE_SIZE.
const WNAF_BITS: usize = 4;
const WNAF_TABLE_SIZE: usize = 1 << (WNAF_BITS - 1);

/// compute_precomp: the odd multiples of a point, from 1 to 15.
fn odd_multiples<C: Curve<N>, const N: usize>(point: &Affine<N>) -> [Jacobian<N>; WNAF_TABLE_SIZE] {
    let mut out = [point.jacobian::<C>(); WNAF_TABLE_SIZE];
    let two = out[0].dbl::<C>();
    for i in 1..WNAF_TABLE_SIZE {
        out[i] = out[i - 1].add::<C>(&two);
    }
    out
}

/// ec_compute_wNAF, in variable time: a digit for each bit and one more, each odd and between -16 and 16 or zero, of which no two within five
/// are not zero.
fn wnaf<const N: usize>(scalar: &[u64; N], bits: usize) -> Vec<i8> {
    const BIT: i32 = 1 << WNAF_BITS;
    const NEXT_BIT: i32 = BIT << 1;
    const MASK: i32 = NEXT_BIT - 1;
    let mut window = scalar[0] as i32 & MASK;
    let digits = (0..=bits).map(|j| {
        let mut digit = 0;
        if window & 1 == 1 {
            digit = window;
            if window & BIT != 0 {
                digit = window - NEXT_BIT;
                // No bit will come any more, and a digit above zero makes the whole shorter.
                if j + WNAF_BITS + 1 >= bits {
                    digit = window & (MASK >> 1);
                }
            }
            window -= digit;
        }
        window = (window >> 1) + BIT * bit(scalar, j + WNAF_BITS + 1) as i32;
        digit as i8
    });
    let digits = digits.collect();
    debug_assert_eq!(window, 0, "the digits take every bit");
    digits
}

/// EC_KEY of a public key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct EcPublicKey<C, const N: usize> {
    point: Affine<N>,
    curve: PhantomData<C>,
}

impl<C: Curve<N>, const N: usize> Debug for EcPublicKey<C, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "P-{} {:02x?}", C::BITS, self.to_bytes(true))
    }
}

impl<C: Curve<N>, const N: usize> EcPublicKey<C, N> {
    fn new(point: Affine<N>) -> Self {
        EcPublicKey {
            point,
            curve: PhantomData,
        }
    }

    /// EC_KEY_oct2key: none where the bytes are no point of the curve, uncompressed or compressed.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Affine::from_bytes::<C>(bytes).map(Self::new)
    }

    /// EC_KEY_key2buf.
    pub fn to_bytes(self, is_compressed: bool) -> Vec<u8> {
        self.point.to_bytes::<C>(is_compressed)
    }

    /// What ecdsa_verify_fixed asks of the curve: whether `r` is the x of the base point times one scalar and this key times the other.
    pub(crate) fn is_sum_at(&self, r: &[u64; N], u1: &[u64; N], u2: &[u64; N]) -> bool {
        Jacobian::mul_public::<C>(u1, &self.point, u2).has_x_of::<C>(r)
    }
}

/// EC_KEY of a private key: a scalar from 1 to the order less one, which is wiped.
#[derive(Clone)]
pub struct EcPrivateKey<C, const N: usize> {
    scalar: [u64; N],
    curve: PhantomData<C>,
}

impl<C, const N: usize> Drop for EcPrivateKey<C, N> {
    fn drop(&mut self) {
        self.scalar = [0; N];
        core::hint::black_box(&mut self.scalar);
    }
}

impl<C: Curve<N>, const N: usize> EcPrivateKey<C, N> {
    /// EC_KEY_oct2priv: none for bytes of another length than the order's and for a scalar out of range.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let scalar = scalar_from_bytes::<C, N>(bytes)?;
        (is_zero_mask(&scalar) == 0).then_some(EcPrivateKey {
            scalar,
            curve: PhantomData,
        })
    }

    /// EC_KEY_generate_key (FIPS 186-5 §A.2.2 ECDSA Key Pair Generation by Rejection Sampling), from what `random` fills bytes with.
    pub fn generate(mut random: impl FnMut(&mut [u8])) -> Self {
        loop {
            let mut bytes = vec![0; field_len::<C, N>()];
            random(&mut bytes);
            // bn_rand_range_words masks the bits above the range.
            bytes[0] &= 0xff >> (8 * bytes.len() - C::BITS);
            let key = Self::from_bytes(&bytes);
            openssl_cleanse(&mut bytes);
            if let Some(key) = key {
                return key;
            }
        }
    }

    pub fn public_key(&self) -> EcPublicKey<C, N> {
        // No multiple of the base point below its order is the point at infinity.
        EcPublicKey::new(Jacobian::mul_base::<C>(&self.scalar).affine::<C>())
    }

    /// ECDH_compute_key without a KDF (NIST SP 800-56A §5.7.1.2 ECC CDH Primitive, of cofactor 1): the x of the peer's point times the scalar.
    pub fn ecdh(&self, peer: &EcPublicKey<C, N>) -> Vec<u8> {
        // The peer's point has a prime order, below which the scalar is.
        let point = peer.point.jacobian::<C>().mul::<C>(&self.scalar);
        let shared = point.affine::<C>();
        to_be_bytes(&C::FIELD.from_montgomery(&shared.x), field_len::<C, N>())
    }

    pub(crate) fn scalar(&self) -> &[u64; N] {
        &self.scalar
    }
}

/// ec_scalar_from_bytes: none for bytes of another length than the order's and for a number that is not below it.
pub(crate) fn scalar_from_bytes<C: Curve<N>, const N: usize>(bytes: &[u8]) -> Option<[u64; N]> {
    let scalar = (bytes.len() == field_len::<C, N>()).then(|| from_be_bytes(bytes))??;
    C::ORDER.is_reduced(&scalar).then_some(scalar)
}

pub type EcPublicKeyP256 = EcPublicKey<P256, 4>;
pub type EcPublicKeyP384 = EcPublicKey<P384, 6>;
pub type EcPublicKeyP521 = EcPublicKey<P521, 9>;
pub type EcPrivateKeyP256 = EcPrivateKey<P256, 4>;
pub type EcPrivateKeyP384 = EcPrivateKey<P384, 6>;
pub type EcPrivateKeyP521 = EcPrivateKey<P521, 9>;
