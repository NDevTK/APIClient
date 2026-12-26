//! BoringSSL's crypto/mem.cc functions the ported primitives use.

/// CRYPTO_memcmp (include/openssl/mem.h): zero if `a` and `b` are equal and nonzero otherwise, reading every
/// byte of both whatever they hold. The lengths are public and equal.
pub fn crypto_memcmp(a: &[u8], b: &[u8]) -> i32 {
    assert_eq!(a.len(), b.len(), "CRYPTO_memcmp compares equal lengths");
    let mut x = 0u8;
    for (a, b) in a.iter().zip(b) {
        x |= a ^ b;
    }
    i32::from(x)
}

/// OPENSSL_cleanse (crypto/mem.cc): zeros that the compiler does not leave out though nobody reads them. BoringSSL's empty asm statement is
/// unsafe code, and black_box is Rust's safe equivalent, as in `internal`.
pub fn openssl_cleanse(bytes: &mut [u8]) {
    bytes.fill(0);
    core::hint::black_box(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal inputs compare zero, and a difference in any byte compares nonzero.
    #[test]
    fn crypto_memcmp_compares_every_byte() {
        assert_eq!(crypto_memcmp(b"abc", b"abc"), 0);
        assert_eq!(crypto_memcmp(b"", b""), 0);
        assert_ne!(crypto_memcmp(b"abc", b"abd"), 0);
        assert_ne!(crypto_memcmp(b"xbc", b"abc"), 0);
    }
}
