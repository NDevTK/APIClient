//! Ed25519 (RFC 8032 §5.1) as BoringSSL's crypto/curve25519/curve25519.cc computes it. A signature hashes the message twice, and its check once;
//! the parts around the hashes stand on their own, for a caller that hashes a long message in pieces.

use super::curve25519::*;
use super::curve25519_tables::{BI, D, D2, SQRTM1};
use crate::bn::montgomery_small::Mont;
use crate::digest::{EvpMd, EvpMdCtx};

pub const ED25519_SEED_LEN: usize = 32;
pub const ED25519_PUBLIC_KEY_LEN: usize = 32;
pub const ED25519_SIGNATURE_LEN: usize = 64;

/// The order of the base point, 2^252 + 27742317777372353535851937790883648493.
static ORDER: Mont<4> = Mont::new([
    0x5812_631a_5cf5_d3ed,
    0x14de_f9de_a2f7_9cd6,
    0,
    0x1000_0000_0000_0000,
]);

type Scalar = [u64; 4];

fn scalar_of(bytes: &[u8; 32]) -> Scalar {
    std::array::from_fn(|i| u64::from_le_bytes(bytes.as_chunks().0[i]))
}

fn bytes_of(scalar: &Scalar) -> [u8; 32] {
    std::array::from_fn(|i| scalar[i / 8].to_le_bytes()[i % 8])
}

/// x25519_sc_reduce: a digest, little-endian, modulo the order.
fn x25519_sc_reduce(digest: &[u8; 64]) -> Scalar {
    let [low, high] = [0, 1].map(|half| scalar_of(&digest.as_chunks().0[half]));
    let low = ORDER.from_montgomery(&ORDER.to_montgomery(&low));
    // To Montgomery's form is times 2^256.
    ORDER.add(&low, &ORDER.to_montgomery(&high))
}

/// sc_muladd: a b + c modulo the order, `b` and `c` below it.
fn sc_muladd(a: &Scalar, b: &Scalar, c: &Scalar) -> Scalar {
    ORDER.add(&ORDER.mul(&ORDER.to_montgomery(a), b), c)
}

/// ge_cached: (Y+X, Y-X, Z, 2dT).
struct GeCached {
    yplusx: FeLoose,
    yminusx: FeLoose,
    z: FeLoose,
    t2d: FeLoose,
}

/// fe_isnegative: whether the number is odd.
fn fe_isnegative(f: &Fe) -> u8 {
    fe_tobytes(f)[0] & 1
}

/// fe_isnonzero, of a public number.
fn fe_isnonzero_vartime(f: &FeLoose) -> bool {
    fe_tobytes(&fe_carry(f)) != [0; 32]
}

/// fe_pow22523: z^((p-5)/8), which is z^(2^252 - 3).
fn fe_pow22523(z: &Fe) -> Fe {
    let square = |f: &Fe, times: usize| (0..times).fold(*f, |f, _| fe_sq_impl(&f.0));
    let mul = |f: &Fe, g: &Fe| fe_mul_impl(&f.0, &g.0);
    let z2 = square(z, 1);
    let z9 = mul(z, &square(&z2, 2));
    let z11 = mul(&z2, &z9);
    // z to the 2^n - 1.
    let ones_5 = mul(&z9, &square(&z11, 1));
    let ones_10 = mul(&square(&ones_5, 5), &ones_5);
    let ones_20 = mul(&square(&ones_10, 10), &ones_10);
    let ones_40 = mul(&square(&ones_20, 20), &ones_20);
    let ones_50 = mul(&square(&ones_40, 10), &ones_10);
    let ones_100 = mul(&square(&ones_50, 50), &ones_50);
    let ones_200 = mul(&square(&ones_100, 100), &ones_100);
    let ones_250 = mul(&square(&ones_200, 50), &ones_50);
    mul(&square(&ones_250, 2), z)
}

/// x25519_ge_tobytes: RFC 8032 §5.1.2 Encoding.
fn x25519_ge_tobytes(x: &Fe, y: &Fe, z: &Fe) -> [u8; 32] {
    let recip = fe_loose_invert(&z.0);
    let mut s = fe_tobytes(&fe_mul_impl(&y.0, &recip.0));
    s[31] ^= fe_isnegative(&fe_mul_impl(&x.0, &recip.0)) << 7;
    s
}

/// x25519_ge_frombytes_vartime: RFC 8032 §5.1.3 Decoding, of a public point. As there a y of the prime or more is taken as what it is modulo
/// the prime, and x = 0 with its sign set as x = 0.
fn x25519_ge_frombytes_vartime(s: &[u8; 32]) -> Option<GeP3> {
    let (y, z) = (fe_frombytes(s), fe_1());
    let y2 = fe_sq_impl(&y.0);
    let u = fe_carry(&fe_sub(&y2, &z)); // y^2 - 1
    let v = fe_add(&fe_mul_impl(&y2.0, &D), &z); // d y^2 + 1

    let w = fe_pow22523(&fe_mul_impl(&u.0, &v.0));
    let mut x = fe_mul_impl(&w.0, &u.0);
    let vxx = fe_mul_impl(&fe_sq_impl(&x.0).0, &v.0);
    if fe_isnonzero_vartime(&fe_sub(&vxx, &u)) {
        if fe_isnonzero_vartime(&fe_add(&vxx, &u)) {
            return None;
        }
        x = fe_mul_impl(&x.0, &SQRTM1);
    }
    if fe_isnegative(&x) != s[31] >> 7 {
        x = fe_carry(&fe_neg(&x));
    }
    let t = fe_mul_impl(&x.0, &y.0);
    Some(GeP3 { x, y, z, t })
}

fn x25519_ge_p3_to_cached(p: &GeP3) -> GeCached {
    GeCached {
        yplusx: fe_add(&p.y, &p.x),
        yminusx: fe_sub(&p.y, &p.x),
        z: FeLoose(p.z.0),
        t2d: FeLoose(fe_mul_impl(&p.t.0, &D2).0),
    }
}

/// x25519_ge_add: p + q.
fn x25519_ge_add(p: &GeP3, q: &GeCached) -> GeP1P1 {
    let z = fe_mul_impl(&fe_add(&p.y, &p.x).0, &q.yplusx.0);
    let y = fe_mul_impl(&fe_sub(&p.y, &p.x).0, &q.yminusx.0);
    let t = fe_mul_impl(&q.t2d.0, &p.t.0);
    let zz = fe_mul_impl(&p.z.0, &q.z.0);
    let zz2 = fe_carry(&fe_add(&zz, &zz));
    GeP1P1 {
        x: fe_sub(&z, &y),
        y: fe_add(&z, &y),
        z: fe_add(&zz2, &t),
        t: fe_sub(&zz2, &t),
    }
}

/// -q.
fn cached_neg(q: &GeCached) -> GeCached {
    GeCached {
        yplusx: q.yminusx,
        yminusx: q.yplusx,
        z: q.z,
        t2d: fe_neg(&fe_carry(&q.t2d)),
    }
}

/// `i` of BI, negated where the digit is.
fn base_multiple(digit: i8) -> GePrecomp {
    let [yplusx, yminusx, xy2d] = BI[usize::from(digit.unsigned_abs() / 2)];
    if digit > 0 {
        GePrecomp {
            yplusx: FeLoose(yplusx),
            yminusx: FeLoose(yminusx),
            xy2d: FeLoose(xy2d),
        }
    } else {
        GePrecomp {
            yplusx: FeLoose(yminusx),
            yminusx: FeLoose(yplusx),
            xy2d: fe_neg(&Fe(xy2d)),
        }
    }
}

/// slide: a public number below 2^253 as digits that are zero or odd, from -15 to 15.
fn slide(a: &[u8; 32]) -> [i8; 256] {
    let mut r: [i8; 256] = std::array::from_fn(|i| (a[i / 8] >> (i % 8) & 1) as i8);
    for i in 0..256 {
        if r[i] == 0 {
            continue;
        }
        for b in 1..=6.min(255 - i) {
            if r[i + b] == 0 {
                continue;
            }
            let (digit, more) = (i32::from(r[i]), i32::from(r[i + b]) << b);
            if digit + more <= 15 {
                r[i] = (digit + more) as i8;
                r[i + b] = 0;
            } else if digit - more >= -15 {
                r[i] = (digit - more) as i8;
                for digit in &mut r[i + b..] {
                    if *digit == 0 {
                        *digit = 1;
                        break;
                    }
                    *digit = 0;
                }
            } else {
                break;
            }
        }
    }
    r
}

/// ge_double_scalarmult_vartime: a A + b B, all public.
fn ge_double_scalarmult_vartime(a: &[u8; 32], point: &GeP3, b: &[u8; 32]) -> GeP2 {
    let (aslide, bslide) = (slide(a), slide(b));
    // A, 3A, 5A, ... 15A.
    let twice = ge_p1p1_to_p3(&ge_p3_dbl(point));
    let mut multiple = x25519_ge_p3_to_cached(point);
    let multiples: [GeCached; 8] = std::array::from_fn(|_| {
        let next = x25519_ge_p3_to_cached(&ge_p1p1_to_p3(&x25519_ge_add(&twice, &multiple)));
        std::mem::replace(&mut multiple, next)
    });

    let mut r = GeP2 {
        x: fe_0(),
        y: fe_1(),
        z: fe_1(),
    };
    let digits = aslide.iter().zip(&bslide).rev();
    for (&a, &b) in digits.skip_while(|digits| *digits == (&0, &0)) {
        let mut t = ge_p2_dbl(&r);
        if a != 0 {
            let multiple = &multiples[usize::from(a.unsigned_abs() / 2)];
            let u = ge_p1p1_to_p3(&t);
            t = if a > 0 {
                x25519_ge_add(&u, multiple)
            } else {
                x25519_ge_add(&u, &cached_neg(multiple))
            };
        }
        if b != 0 {
            t = ge_madd(&ge_p1p1_to_p3(&t), &base_multiple(b));
        }
        r = ge_p1p1_to_p2(&t);
    }
    r
}

fn sha512(parts: &[&[u8]]) -> [u8; 64] {
    let mut hash = EvpMdCtx::new(EvpMd::Sha512);
    for part in parts {
        hash.update(part);
    }
    hash.finish().try_into().expect("SHA-512 gives 64 bytes")
}

/// A private key with what RFC 8032 §5.1.5 Key Generation computes of its seed.
pub struct Ed25519PrivateKey {
    scalar: [u8; 32],
    prefix: [u8; 32],
    public: [u8; ED25519_PUBLIC_KEY_LEN],
}

impl Ed25519PrivateKey {
    /// ED25519_keypair_from_seed.
    pub fn from_seed(seed: &[u8; ED25519_SEED_LEN]) -> Ed25519PrivateKey {
        let digest = sha512(&[seed]);
        let [mut scalar, prefix] = [0, 1].map(|half| digest.as_chunks::<32>().0[half]);
        scalar[0] &= 248;
        scalar[31] &= 127;
        scalar[31] |= 64;
        let point = x25519_ge_scalarmult_base(&scalar);
        Ed25519PrivateKey {
            scalar,
            prefix,
            public: x25519_ge_tobytes(&point.x, &point.y, &point.z),
        }
    }

    pub fn public(&self) -> &[u8; ED25519_PUBLIC_KEY_LEN] {
        &self.public
    }

    /// What is hashed ahead of the message for `start`, by SHA-512. It is secret.
    pub fn prefix(&self) -> &[u8; 32] {
        &self.prefix
    }

    /// RFC 8032 §5.1.6 Sign, step 2 and 3 behind the first hash, of the prefix and the message: R, the first half of the signature. The second
    /// hash is of R, the public key and the message.
    pub fn start(&self, nonce: &[u8; 64]) -> [u8; 32] {
        let point = x25519_ge_scalarmult_base(&bytes_of(&x25519_sc_reduce(nonce)));
        x25519_ge_tobytes(&point.x, &point.y, &point.z)
    }

    /// RFC 8032 §5.1.6 Sign, from step 4: the signature, of `start`'s hash and its answer and of the second hash.
    pub fn end(
        &self,
        nonce: &[u8; 64],
        r: &[u8; 32],
        hram: &[u8; 64],
    ) -> [u8; ED25519_SIGNATURE_LEN] {
        let (nonce, hram) = (x25519_sc_reduce(nonce), x25519_sc_reduce(hram));
        let s = bytes_of(&sc_muladd(&scalar_of(&self.scalar), &hram, &nonce));
        std::array::from_fn(|i| if i < 32 { r[i] } else { s[i - 32] })
    }

    /// ED25519_sign.
    pub fn sign(&self, message: &[u8]) -> [u8; ED25519_SIGNATURE_LEN] {
        let nonce = sha512(&[&self.prefix, message]);
        let r = self.start(&nonce);
        self.end(&nonce, &r, &sha512(&[&r, &self.public, message]))
    }
}

/// ED25519_verify behind the hash of the signature's first half, the public key and the message.
pub fn ed25519_verify_hashed(
    hram: &[u8; 64],
    signature: &[u8; ED25519_SIGNATURE_LEN],
    public: &[u8; ED25519_PUBLIC_KEY_LEN],
) -> bool {
    let [r, s] = [0, 1].map(|half| &signature.as_chunks::<32>().0[half]);
    // RFC 8032 §5.1.7 Verify, step 1: S is below the order, so that a signature has one form.
    if !ORDER.is_reduced(&scalar_of(s)) {
        return false;
    }
    let Some(mut point) = x25519_ge_frombytes_vartime(public) else {
        return false;
    };
    point.x = fe_carry(&fe_neg(&point.x));
    point.t = fe_carry(&fe_neg(&point.t));
    let check = ge_double_scalarmult_vartime(&bytes_of(&x25519_sc_reduce(hram)), &point, s);
    x25519_ge_tobytes(&check.x, &check.y, &check.z) == *r
}

/// ED25519_verify.
pub fn ed25519_verify(
    message: &[u8],
    signature: &[u8; ED25519_SIGNATURE_LEN],
    public: &[u8; ED25519_PUBLIC_KEY_LEN],
) -> bool {
    ed25519_verify_hashed(
        &sha512(&[&signature[..32], public, message]),
        signature,
        public,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h<const N: usize>(s: &str) -> [u8; N] {
        let byte = |i: usize| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex");
        std::array::from_fn(byte)
    }

    /// RFC 8032 §7.1 Test Vectors for Ed25519: the first three.
    #[test]
    fn rfc_8032() {
        for (seed, public, message, signature) in [
            (
                "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
                "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
                &[][..],
                "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
            ),
            (
                "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
                "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
                &[0x72],
                "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
            ),
            (
                "c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7",
                "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
                &[0xaf, 0x82],
                "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
            ),
        ] {
            let key = Ed25519PrivateKey::from_seed(&h(seed));
            assert_eq!(key.public(), &h(public));
            assert_eq!(key.sign(message), h(signature));
            assert!(ed25519_verify(message, &h(signature), &h(public)));
        }
    }

    #[test]
    fn a_changed_signature_key_or_message_is_refused() {
        let message = b"a message";
        for i in 0..64u8 {
            let key = Ed25519PrivateKey::from_seed(&[i; 32]);
            let (signature, public) = (key.sign(message), *key.public());
            assert!(ed25519_verify(message, &signature, &public), "seed {i}");
            assert!(!ed25519_verify(b"a messagf", &signature, &public));
            let mut changed = signature;
            changed[usize::from(i)] ^= 1 << (i % 8);
            assert!(!ed25519_verify(message, &changed, &public), "byte {i}");
            let mut changed = public;
            changed[usize::from(i / 2)] ^= 1 << (i % 8);
            assert!(!ed25519_verify(message, &signature, &changed), "byte {i}");
        }
    }

    /// ed25519_test.cc's Malleability: S plus the order is the same S modulo it, and is refused.
    #[test]
    fn a_scalar_past_the_order_is_refused() {
        let key = Ed25519PrivateKey::from_seed(&[3; 32]);
        let mut signature = key.sign(b"");
        let s = scalar_of(signature[32..].try_into().expect("32 bytes"));
        let past = crate::bn::montgomery_small::add_words(&s, ORDER.modulus()).0;
        signature[32..].copy_from_slice(&bytes_of(&past));
        assert!(!ed25519_verify(b"", &signature, key.public()));
    }

    /// A y with no x on the curve, which half of all numbers are, and one with.
    #[test]
    fn a_key_off_the_curve_is_refused() {
        let decodes = |y: u8| {
            let mut s = [0; 32];
            s[0] = y;
            x25519_ge_frombytes_vartime(&s).is_some()
        };
        assert_eq!(
            [0, 1, 2, 3, 4, 7].map(decodes),
            [true, true, false, true, true, false]
        );
    }

    /// The products of digests' scalars by school arithmetic: 2 to the 256 modulo the order, and -1 squared.
    #[test]
    fn scalars() {
        let mut digest = [0; 64];
        digest[32] = 1;
        let r = x25519_sc_reduce(&digest);
        // 2^256 = 16 L - 16 (L - 2^252).
        let small = u128::from(ORDER.modulus()[0]) | u128::from(ORDER.modulus()[1]) << 64;
        let [low, high] =
            [0, 1].map(|half| u128::from(r[2 * half]) | u128::from(r[2 * half + 1]) << 64);
        let (sum, carry) = low.overflowing_add(small << 4);
        assert_eq!(sum, small, "2^256 + 16 (L - 2^252) = L modulo L");
        assert_eq!(high + (small >> 124) + u128::from(carry), 1 << 124);
        let less = ORDER.sub(&[0; 4], &[1, 0, 0, 0]);
        assert_eq!(sc_muladd(&less, &less, &[1, 0, 0, 0]), [2, 0, 0, 0]);
    }
}
