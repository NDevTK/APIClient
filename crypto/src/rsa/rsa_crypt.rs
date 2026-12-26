//! BoringSSL's crypto/rsa/rsa_crypt.cc at 7968531b: RSA encryption with PKCS#1 v1.5's padding (RFC 8017 §7.2.1 RSAES-PKCS1-V1_5-ENCRYPT), which
//! TLS's RSA key exchange has, and OAEP's padding both ways (§7.1 RSAES-OAEP). The message is raised to e mod n by Montgomery steps, which keep
//! its value out of every branch and index.

use std::cmp::Ordering;

use super::padding::pkcs1_mgf1;
use super::{RSA_PKCS1_PADDING_SIZE, Rsa, RsaError};
use crate::bn::exponentiation::bn_mod_exp_mont;
use crate::bn::{Bignum, ucmp};
use crate::digest::EvpMd;
use crate::internal::{
    CryptoWord, constant_time_eq_w, constant_time_is_zero_w, constant_time_select_w,
};
use crate::mem::crypto_memcmp;

/// rand_nonzero: `out` filled by `random`, RAND_bytes's stand-in, each zero byte drawn again. Which bytes were
/// zero is public.
fn rand_nonzero(mut random: impl FnMut(&mut [u8]), out: &mut [u8]) {
    random(out);
    for b in out.iter_mut() {
        while *b == 0 {
            random(std::slice::from_mut(b));
        }
    }
}

/// rsa_padding_add_PKCS1_type_2: `to` = 00 02, non-zero random bytes, 00, `from`.
fn rsa_padding_add_pkcs1_type_2(
    random: impl FnMut(&mut [u8]),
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
    rand_nonzero(random, &mut to[2..2 + padding_len]);
    to[2 + padding_len] = 0;
    to[to_len - from.len()..].copy_from_slice(from);
    Ok(())
}

/// RSA_padding_add_PKCS1_OAEP_mgf1 (RFC 8017 §7.1.1, step 2): the encoded message of `to_len` bytes. The label comes as its hash under `md`, by
/// which a long one goes in pieces.
pub fn rsa_padding_add_pkcs1_oaep_mgf1(
    mut random: impl FnMut(&mut [u8]),
    to_len: usize,
    from: &[u8],
    label_hash: &[u8],
    md: EvpMd,
    mgf1_md: EvpMd,
) -> Result<Vec<u8>, RsaError> {
    let md_len = md.size();
    debug_assert_eq!(label_hash.len(), md_len, "the label's hash is under `md`");
    if to_len < 2 * md_len + 2 {
        return Err(RsaError::KeySizeTooSmall);
    }
    if from.len() > to_len - 2 * md_len - 2 {
        return Err(RsaError::DataTooLargeForKeySize);
    }
    let mut to = vec![0; to_len];
    let (seed, db) = to[1..].split_at_mut(md_len);
    db[..md_len].copy_from_slice(label_hash);
    let message = db.len() - from.len();
    db[message - 1] = 0x01;
    db[message..].copy_from_slice(from);
    random(seed);
    xor_mask(db, seed, mgf1_md);
    xor_mask(seed, db, mgf1_md);
    Ok(to)
}

fn xor_mask(out: &mut [u8], seed: &[u8], md: EvpMd) {
    let mut mask = vec![0; out.len()];
    pkcs1_mgf1(&mut mask, seed, md);
    for (out, mask) in out.iter_mut().zip(mask) {
        *out ^= mask;
    }
}

/// RSA_padding_check_PKCS1_OAEP_mgf1 (RFC 8017 §7.1.2, step 3): the message. What is wrong with an encoded message is not told, nor how long
/// it took to find out.
pub fn rsa_padding_check_pkcs1_oaep_mgf1(
    from: &[u8],
    label_hash: &[u8],
    md: EvpMd,
    mgf1_md: EvpMd,
) -> Result<Vec<u8>, RsaError> {
    let md_len = md.size();
    if from.len() < 2 * md_len + 2 {
        return Err(RsaError::OaepDecodingError);
    }
    let mut from = from.to_vec();
    let (first, rest) = from.split_at_mut(1);
    let (seed, db) = rest.split_at_mut(md_len);
    xor_mask(seed, db, mgf1_md);
    xor_mask(db, seed, mgf1_md);

    let hashes = crypto_memcmp(&db[..md_len], label_hash) as CryptoWord;
    let mut bad = !constant_time_is_zero_w(hashes) | !constant_time_is_zero_w(first[0].into());
    let (mut is_looking, mut one_index) = (CryptoWord::MAX, 0);
    for (i, byte) in db.iter().enumerate().skip(md_len) {
        let is_one = constant_time_eq_w((*byte).into(), 1);
        let is_zero = constant_time_is_zero_w((*byte).into());
        one_index = constant_time_select_w(is_looking & is_one, i, one_index);
        is_looking = constant_time_select_w(is_one, 0, is_looking);
        bad |= is_looking & !is_zero;
    }
    bad |= is_looking;
    // Whether the whole is valid is public, and then so is the length.
    if bad != 0 {
        return Err(RsaError::OaepDecodingError);
    }
    Ok(db[one_index + 1..].to_vec())
}

/// RSA_encrypt with RSA_NO_PADDING, of RSA_size bytes that a padding made.
pub fn rsa_encrypt_raw(rsa: &Rsa, padded: &[u8]) -> Result<Vec<u8>, RsaError> {
    let f = Bignum::bin2bn(padded);
    if ucmp(&f, rsa.n()) != Ordering::Less {
        // The padding's leading zero normally keeps f below n.
        return Err(RsaError::DataTooLargeForModulus);
    }
    let result = bn_mod_exp_mont(&f, rsa.e(), rsa.mont_n()).expect("f is below n");
    let mut out = vec![0u8; rsa.size()];
    assert!(
        result.bn2bin_padded(&mut out),
        "a result below n fits RSA_size bytes"
    );
    Ok(out)
}

/// RSA_encrypt with RSA_PKCS1_PADDING: `input` under `rsa`, RSA_size bytes, the padding's randomness from `random`.
pub fn rsa_encrypt_pkcs1(
    rsa: &Rsa,
    random: impl FnMut(&mut [u8]),
    input: &[u8],
) -> Result<Vec<u8>, RsaError> {
    let rsa_size = rsa.size();
    let mut buf = vec![0u8; rsa_size];
    rsa_padding_add_pkcs1_type_2(random, &mut buf, input)?;
    rsa_encrypt_raw(rsa, &buf)
}
