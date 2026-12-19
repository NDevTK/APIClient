//! The public-key half of BoringSSL's crypto/fipsmodule/rsa/rsa_impl.cc.inc: rsa_check_public_key's bounds on
//! a key, and rsa_verify_raw's s^e mod n with its padding checked.

use std::cmp::Ordering;

use super::super::bn::exponentiation::bn_mod_exp_mont;
use super::super::bn::{Bignum, ucmp};
use super::padding::rsa_padding_check_pkcs1_type_1;
use super::{OPENSSL_RSA_MAX_MODULUS_BITS, OPENSSL_RSA_MIN_MODULUS_BITS, Rsa, RsaError};

/// kMaxExponentBits: e is at most 33 bits, which bounds a public operation's cost.
const K_MAX_EXPONENT_BITS: usize = 33;

/// rsa_check_public_key: n of 512 to 16384 bits and odd; e odd, above 1 and of at most 33 bits, so below n.
pub(crate) fn rsa_check_public_key(n: &Bignum, e: &Bignum) -> Result<(), RsaError> {
    let n_bits = n.num_bits();
    if n_bits > OPENSSL_RSA_MAX_MODULUS_BITS {
        return Err(RsaError::ModulusTooLarge);
    }
    if n_bits < OPENSSL_RSA_MIN_MODULUS_BITS {
        return Err(RsaError::KeySizeTooSmall);
    }
    // n must be odd for RSA, and for its Montgomery reduction.
    if !n.is_odd() {
        return Err(RsaError::BadRsaParameters);
    }
    // e = 1 and even e are refused: e must be odd to be prime to phi(n).
    let e_bits = e.num_bits();
    if e_bits < 2 || !e.is_odd() {
        return Err(RsaError::BadEValue);
    }
    if e_bits > K_MAX_EXPONENT_BITS {
        return Err(RsaError::BadEValue);
    }
    debug_assert_eq!(
        ucmp(n, e),
        Ordering::Greater,
        "e of at most 33 bits is below n of at least 512"
    );
    Ok(())
}

/// The padding rsa_verify_raw removes: RSA_PKCS1_PADDING (type 1), or RSA_NO_PADDING.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RsaPadding {
    Pkcs1,
    None,
}

/// rsa_verify_raw (RSA_verify_raw): `input`^e mod n as RSA_size bytes, with `padding` checked and removed.
/// `input` must be exactly RSA_size bytes and below n.
pub fn rsa_verify_raw(rsa: &Rsa, input: &[u8], padding: RsaPadding) -> Result<Vec<u8>, RsaError> {
    debug_assert!(
        rsa_check_public_key(rsa.n(), rsa.e()).is_ok(),
        "an Rsa is made only by RSA_new_public_key, which checks it"
    );
    let rsa_size = rsa.size();
    if input.len() != rsa_size {
        return Err(RsaError::DataLenNotEqualToModLen);
    }
    let f = Bignum::bin2bn(input);
    if ucmp(&f, rsa.n()) != Ordering::Less {
        return Err(RsaError::DataTooLargeForModulus);
    }
    let result = bn_mod_exp_mont(&f, rsa.e(), rsa.mont_n()).expect("f is below n");
    let mut buf = vec![0u8; rsa_size];
    assert!(
        result.bn2bin_padded(&mut buf),
        "a result below n fits RSA_size bytes"
    );
    match padding {
        RsaPadding::Pkcs1 => rsa_padding_check_pkcs1_type_1(&buf).map(<[u8]>::to_vec),
        RsaPadding::None => Ok(buf),
    }
}
