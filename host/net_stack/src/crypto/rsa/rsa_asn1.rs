//! RSA_parse_public_key, as BoringSSL's crypto/rsa/rsa_asn1.cc reads an RSAPublicKey (RFC 8017 §A.1.1), with
//! crypto/bn/bn_asn1.cc's BN_parse_asn1_unsigned for its integers.

use crate::crypto::fipsmodule::bn::Bignum;
use crate::crypto::fipsmodule::rsa::{Rsa, RsaError};
use crate::ssl::bytestring::{CBS_ASN1_INTEGER, CBS_ASN1_SEQUENCE, Cbs};

/// BN_parse_asn1_unsigned: a minimally encoded INTEGER (CBS_is_valid_asn1_integer) that is not negative.
fn bn_parse_asn1_unsigned(cbs: &mut Cbs) -> Option<Bignum> {
    let child = cbs.get_asn1(CBS_ASN1_INTEGER)?;
    let is_negative = child.is_valid_asn1_integer()?;
    (!is_negative).then(|| Bignum::bin2bn(child.data()))
}

/// RSA_parse_public_key: SEQUENCE { modulus INTEGER, publicExponent INTEGER } from `cbs`, as a key
/// RSA_check_key accepts.
pub fn rsa_parse_public_key(cbs: &mut Cbs) -> Result<Rsa, RsaError> {
    let mut child = cbs
        .get_asn1(CBS_ASN1_SEQUENCE)
        .ok_or(RsaError::BadEncoding)?;
    let n = bn_parse_asn1_unsigned(&mut child).ok_or(RsaError::BadEncoding)?;
    let e = bn_parse_asn1_unsigned(&mut child).ok_or(RsaError::BadEncoding)?;
    if !child.is_empty() {
        return Err(RsaError::BadEncoding);
    }
    Rsa::new_public_key(n, e)
}

/// RSA_public_key_from_bytes: the whole of `input` as an RSAPublicKey.
pub fn rsa_public_key_from_bytes(input: &[u8]) -> Result<Rsa, RsaError> {
    let mut cbs = Cbs::new(input);
    let rsa = rsa_parse_public_key(&mut cbs)?;
    if !cbs.is_empty() {
        return Err(RsaError::BadEncoding);
    }
    Ok(rsa)
}
