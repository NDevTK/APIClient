//! RSA_encrypt with PKCS#1 v1.5 padding, as BoringSSL's crypto/rsa/rsa_crypt.cc computes it for TLS's RSA key
//! exchange: the message, a premaster secret, is padded with random non-zero bytes (RFC 8017 §7.2.1
//! RSAES-PKCS1-V1_5-ENCRYPT) and raised to e mod n by Montgomery steps, which keep its value out of every
//! branch and index.

use std::cmp::Ordering;

use rand_core::CryptoRng;

use crate::crypto::fipsmodule::bn::exponentiation::bn_mod_exp_mont;
use crate::crypto::fipsmodule::bn::{Bignum, ucmp};
use crate::crypto::fipsmodule::rsa::{RSA_PKCS1_PADDING_SIZE, Rsa, RsaError};

/// rand_nonzero: `out` filled from `rng`, RAND_bytes's stand-in, each zero byte drawn again. Which bytes were
/// zero is public.
fn rand_nonzero<R: CryptoRng + ?Sized>(rng: &mut R, out: &mut [u8]) {
    rng.fill_bytes(out);
    for b in out.iter_mut() {
        while *b == 0 {
            rng.fill_bytes(std::slice::from_mut(b));
        }
    }
}

/// rsa_padding_add_PKCS1_type_2: `to` = 00 02, non-zero random bytes, 00, `from`.
fn rsa_padding_add_pkcs1_type_2<R: CryptoRng + ?Sized>(
    rng: &mut R,
    to: &mut [u8],
    from: &[u8],
) -> Result<(), RsaError> {
    let to_len = to.len();
    if to_len < RSA_PKCS1_PADDING_SIZE {
        return Err(RsaError::KeySizeTooSmall);
    }
    if from.len() > to_len - RSA_PKCS1_PADDING_SIZE {
        return Err(RsaError::DataTooLargeForKeySize);
    }
    to[0] = 0;
    to[1] = 2;
    let padding_len = to_len - 3 - from.len();
    rand_nonzero(rng, &mut to[2..2 + padding_len]);
    to[2 + padding_len] = 0;
    to[to_len - from.len()..].copy_from_slice(from);
    Ok(())
}

/// RSA_encrypt with RSA_PKCS1_PADDING: `input` under `rsa`, RSA_size bytes, the padding's randomness from `rng`.
pub fn rsa_encrypt_pkcs1<R: CryptoRng + ?Sized>(
    rsa: &Rsa,
    rng: &mut R,
    input: &[u8],
) -> Result<Vec<u8>, RsaError> {
    let rsa_size = rsa.size();
    let mut buf = vec![0u8; rsa_size];
    rsa_padding_add_pkcs1_type_2(rng, &mut buf, input)?;
    let f = Bignum::bin2bn(&buf);
    if ucmp(&f, rsa.n()) != Ordering::Less {
        // The padding's leading zero normally keeps f below n.
        return Err(RsaError::DataTooLargeForModulus);
    }
    let result = bn_mod_exp_mont(&f, rsa.e(), rsa.mont_n()).expect("f is below n");
    let mut out = vec![0u8; rsa_size];
    assert!(
        result.bn2bin_padded(&mut out),
        "a result below n fits RSA_size bytes"
    );
    Ok(out)
}
