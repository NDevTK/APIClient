//! BoringSSL's crypto/fipsmodule/aes/gcm_nohw.cc.inc: a constant-time GHASH after <https://bearssl.org/constanttime.html#ghash-for-gcm>, with
//! the reduction of <https://crypto.stanford.edu/RealWorldCrypto/slides/gueron.pdf>. A block is the 128-bit number of its bytes, big endian.

use super::AES_BLOCK_SIZE;

/// gcm_mul64_nohw: the product of two polynomials. Of each factor every fourth bit is multiplied apart, so that a sum of up to 15 terms stays
/// below the next bit that is read. The lowest four bits of `a` would make it 16, and are multiplied by themselves.
fn mul64(a: u64, b: u64) -> u128 {
    const EACH: u64 = 0x1111111111111111;
    let part = |v: u64, i: usize| u128::from(v & (EACH << (i % 4)));
    let high = a & !0xf;
    let mut product = 0;
    for i in 0..4 {
        let sum = (0..4).fold(0, |sum, j| sum ^ (part(high, j) * part(b, 4 + i - j)));
        product |= sum & (u128::from(EACH << i) | u128::from(EACH << i) << 64);
    }
    for i in 0..4 {
        let mask = 0u64.wrapping_sub((a >> i) & 1);
        product ^= u128::from(mask & b) << i;
    }
    product
}

/// gcm_init_nohw: GHASH is computed as POLYVAL, for which the key is multiplied by x (RFC 8452 Appendix A).
pub fn init(h: u128) -> u128 {
    let carry = 0u128.wrapping_sub(h >> 127);
    // 1 + x^121 + x^126 + x^127 + x^128.
    (h << 1) ^ (carry & 0xc200_0000_0000_0000_0000_0000_0000_0001)
}

/// gcm_polyval_nohw: the product with the key that `init` made, times x^-128 modulo the polynomial.
fn polyval(x: u128, h: u128) -> u128 {
    let split = |v: u128| (v as u64, (v >> 64) as u64);
    let ((x0, x1), (h0, h1)) = (split(x), split(h));
    // Karatsuba multiplication.
    let (low, high) = (mul64(x0, h0), mul64(x1, h1));
    let middle = mul64(x0 ^ x1, h0 ^ h1) ^ low ^ high;
    let low = low ^ (middle << 64);
    let high = high ^ (middle >> 64);
    // x^-128 is x^-7 + x^-2 + x^-1 + 1. The first three move bits past x^0, which are gathered and reduced first.
    let excess = (low << 63) ^ (low << 62) ^ (low << 57);
    let low = low ^ (excess << 64);
    high ^ low ^ (low >> 1) ^ (low >> 2) ^ (low >> 7)
}

/// gcm_ghash_nohw.
pub fn ghash(xi: &mut u128, h: u128, blocks: &[[u8; AES_BLOCK_SIZE]]) {
    for block in blocks {
        *xi = polyval(*xi ^ u128::from_be_bytes(*block), h);
    }
}
