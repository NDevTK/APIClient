//! HKDF (RFC 5869), as BoringSSL's crypto/fipsmodule/hkdf/hkdf.cc.inc computes it over HMAC: Extract is one
//! HMAC under the salt, and Expand chains HMAC blocks under the pseudorandom key, each over the previous block,
//! the info and a one-byte counter.

use super::digest::{EVP_MAX_MD_SIZE, EvpMd};
use super::hmac::{HmacCtx, hmac};

/// HKDF_R_OUTPUT_TOO_LARGE: Expand was asked for more than 255 blocks (RFC 5869 §2.3, L <= 255*HashLen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputTooLarge;

/// HKDF: Extract, then Expand into `out`.
pub fn hkdf(
    out: &mut [u8],
    md: EvpMd,
    secret: &[u8],
    salt: &[u8],
    info: &[u8],
) -> Result<(), OutputTooLarge> {
    hkdf_expand(out, md, &hkdf_extract(md, secret, salt), info)
}

/// HKDF_extract (RFC 5869 §2.2): PRK = HMAC-Hash(salt, IKM). An empty salt is HashLen zeros, which HMAC's zero
/// padding of the key already makes it.
pub fn hkdf_extract(md: EvpMd, secret: &[u8], salt: &[u8]) -> Vec<u8> {
    let prk = hmac(md, salt, secret);
    debug_assert_eq!(prk.len(), md.size(), "a PRK is one HMAC output");
    prk
}

/// HKDF_expand (RFC 5869 §2.3): `out` filled with T(1) | T(2) | ..., where T(i) = HMAC-Hash(PRK, T(i-1) | info |
/// i) and T(0) is empty.
pub fn hkdf_expand(
    out: &mut [u8],
    md: EvpMd,
    prk: &[u8],
    info: &[u8],
) -> Result<(), OutputTooLarge> {
    let digest_len = md.size();
    let n = out.len().div_ceil(digest_len);
    if out.len().checked_add(digest_len).is_none() || n > 255 {
        return Err(OutputTooLarge);
    }
    let mut hmac = HmacCtx::new(md, prk);
    let mut previous = [0u8; EVP_MAX_MD_SIZE];
    let previous = &mut previous[..digest_len];
    for (i, chunk) in out.chunks_mut(digest_len).enumerate() {
        let ctr = u8::try_from(i + 1).expect("at most 255 blocks");
        if i != 0 {
            hmac.init();
            hmac.update(previous);
        }
        hmac.update(info);
        hmac.update(&[ctr]);
        hmac.final_into(previous);
        chunk.copy_from_slice(&previous[..chunk.len()]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::file_test::FileTest;

    /// HKDFTest.TestVectors over RFC 5869 Appendix A, the cases of hkdf_test.cc's kTests: Extract's PRK, Expand's
    /// OKM from it, and the one-shot HKDF. The original's EVP_PKEY_derive half drives an API the stack does not
    /// have.
    #[test]
    fn test_vectors() {
        let cases = FileTest::run(
            "rfc5869_tests.txt",
            include_str!("testdata/rfc5869_tests.txt"),
            |t| {
                let md = match t.get("Hash") {
                    "SHA256" => EvpMd::Sha256,
                    "SHA1" => EvpMd::Sha1,
                    other => panic!("RFC 5869 names {other}"),
                };
                let (ikm, salt, info) =
                    (t.get_bytes("IKM"), t.get_bytes("salt"), t.get_bytes("info"));
                let (prk, okm) = (t.get_bytes("PRK"), t.get_bytes("OKM"));
                let len = usize::try_from(t.get_u64("L")).expect("a length");
                assert_eq!(hkdf_extract(md, &ikm, &salt), prk);
                let mut buf = vec![0u8; len];
                assert_eq!(hkdf_expand(&mut buf, md, &prk, &info), Ok(()));
                assert_eq!(buf, okm);
                buf.fill(0);
                assert_eq!(hkdf(&mut buf, md, &ikm, &salt, &info), Ok(()));
                assert_eq!(buf, okm);
            },
        );
        assert_eq!(cases, 7, "every case read");
    }

    /// RFC 5869 §2.3: L is at most 255 * HashLen.
    #[test]
    fn output_too_large() {
        for md in [EvpMd::Sha1, EvpMd::Sha256, EvpMd::Sha384, EvpMd::Sha512] {
            let prk = vec![7u8; md.size()];
            let mut most = vec![0u8; 255 * md.size()];
            assert_eq!(hkdf_expand(&mut most, md, &prk, b"info"), Ok(()));
            let mut too_many = vec![0u8; 255 * md.size() + 1];
            assert_eq!(
                hkdf_expand(&mut too_many, md, &prk, b"info"),
                Err(OutputTooLarge)
            );
            // Every block of the longest output is T(i), so its first blocks are a shorter output's.
            let mut short = vec![0u8; 3 * md.size() - 1];
            assert_eq!(hkdf_expand(&mut short, md, &prk, b"info"), Ok(()));
            assert_eq!(short[..], most[..short.len()]);
        }
    }
}
