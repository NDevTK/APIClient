//! BoringSSL's crypto/fipsmodule/ecdsa/ecdsa.cc.inc at 7968531b: ECDSA (FIPS 186-5 §6) over a digest, with the signature as its two scalars,
//! each as long as the order, and crypto/ecdsa/ecdsa_asn1.cc's DER of them.

#[cfg(test)]
mod ecdsa_test;

use crate::bn::montgomery_small::{from_be_bytes, is_zero_mask, to_be_bytes};
use crate::ec::{Curve, EcPrivateKey, EcPublicKey, field_len, scalar_from_bytes};

/// digest_to_scalar: the digest's leftmost bits as many as the order has (FIPS 186-5 §6.4.2, step 2), modulo the order.
fn digest_to_scalar<C: Curve<N>, const N: usize>(digest: &[u8]) -> [u64; N] {
    let len = field_len::<C, N>();
    let digest = &digest[..digest.len().min(len)];
    let words: [u64; N] = from_be_bytes(digest).expect("a digest is no longer than the order");
    let past = (8 * digest.len()).saturating_sub(C::BITS);
    // bn_rshift_words by the bits of the last byte that are past the order's, at most seven.
    let words = std::array::from_fn(|i| {
        words[i] >> past | (words.get(i + 1).unwrap_or(&0) << 1) << (63 - past)
    });
    C::ORDER.reduce_once(&words, 0)
}

/// ecdsa_verify_fixed, of a digest and of the signature's r and s, each as long as the order.
pub fn ecdsa_verify<C: Curve<N>, const N: usize>(
    key: &EcPublicKey<C, N>,
    digest: &[u8],
    r: &[u8],
    s: &[u8],
) -> bool {
    let scalar =
        |bytes: &[u8]| scalar_from_bytes::<C, N>(bytes).filter(|scalar| is_zero_mask(scalar) == 0);
    let (Some(r), Some(s)) = (scalar(r), scalar(s)) else {
        return false;
    };
    let order = const { &C::ORDER };
    let mul = |a: &[u64; N], b: &[u64; N]| order.mul(a, b);
    // s^-1 in Montgomery form, which the products with it leave.
    let s_inverse = order.inverse0_prime(&order.to_montgomery(&s), mul);
    let u1 = order.mul(&digest_to_scalar::<C, N>(digest), &s_inverse);
    let u2 = order.mul(&r, &s_inverse);
    key.is_sum_at(&r, &u1, &u2)
}

/// ecdsa_sign_impl: r and s with a nonce that no other message is signed with. A zero among them, which is one in 2^256, is no signature, and the
/// caller draws another nonce.
pub fn ecdsa_sign_with_nonce<C: Curve<N>, const N: usize>(
    key: &EcPrivateKey<C, N>,
    digest: &[u8],
    nonce: &EcPrivateKey<C, N>,
) -> [Vec<u8>; 2] {
    let order = const { &C::ORDER };
    let len = field_len::<C, N>();
    // ec_get_x_coordinate_as_scalar.
    let x = &nonce.public_key().to_bytes(false)[1..=len];
    let r = order.reduce_once(&from_be_bytes(x).expect("a felem's bytes"), 0);
    let product = order.mul(key.scalar(), &order.to_montgomery(&r));
    let sum = order.add(&product, &digest_to_scalar::<C, N>(digest));
    let k = order.to_montgomery(nonce.scalar());
    let k_inverse = order.inverse0_prime(&k, |a, b| order.mul(a, b));
    let s = order.mul(&sum, &k_inverse);
    [r, s].map(|scalar| to_be_bytes(&scalar, len))
}

/// ecdsa_sign_fixed: r and s, with a nonce from what `random` fills bytes with (FIPS 186-5 §A.3.2 Per-Message Secret Number Generation of
/// Deterministic or Random ECDSA by Rejection Sampling).
pub fn ecdsa_sign<C: Curve<N>, const N: usize>(
    key: &EcPrivateKey<C, N>,
    digest: &[u8],
    mut random: impl FnMut(&mut [u8]),
) -> [Vec<u8>; 2] {
    loop {
        let nonce = EcPrivateKey::generate(&mut random);
        let signature = ecdsa_sign_with_nonce(key, digest, &nonce);
        if signature
            .iter()
            .all(|scalar| scalar.iter().any(|byte| *byte != 0))
        {
            return signature;
        }
    }
}

/// ECDSA_SIG_to_bytes: an Ecdsa-Sig-Value (RFC 3279 §2.2.3) in DER.
pub fn ecdsa_sig_to_bytes([r, s]: &[Vec<u8>; 2]) -> Vec<u8> {
    let element = |tag: u8, content: &[u8]| {
        let length: &[u8] = match u8::try_from(content.len()) {
            Ok(length @ ..128) => &[length],
            Ok(length) => &[0x81, length],
            Err(_) => panic!("a signature of these curves is shorter than 256 bytes"),
        };
        [&[tag], length, content].concat()
    };
    let integer = |bytes: &[u8]| {
        let first = bytes.iter().position(|byte| *byte != 0);
        let bytes = &bytes[first.expect("the scalar is not zero")..];
        let sign: &[u8] = if bytes[0] & 0x80 != 0 { &[0] } else { &[] };
        element(0x02, &[sign, bytes].concat())
    };
    element(0x30, &[integer(r), integer(s)].concat())
}
