//! RSA padding, as BoringSSL's crypto/fipsmodule/rsa/padding.cc.inc checks it for verification: PKCS#1 v1.5's
//! type 1 block (RFC 8017 §9.2), MGF1 (§B.2.1) and EMSA-PSS-VERIFY (§9.1.2). Verification reads public values
//! only, so these checks need not run in constant time.

use super::super::digest::{EVP_MAX_MD_SIZE, EvpMd, EvpMdCtx};
use super::{PssSaltLen, Rsa, RsaError};

/// RSA_padding_check_PKCS1_type_1: the message after 00 01, at least eight ff bytes and 00.
pub fn rsa_padding_check_pkcs1_type_1(from: &[u8]) -> Result<&[u8], RsaError> {
    if from.len() < 2 {
        return Err(RsaError::DataTooSmall);
    }
    if from[0] != 0 || from[1] != 1 {
        return Err(RsaError::BlockTypeIsNot01);
    }
    // Scan the padding for the 00.
    let mut pad = 2;
    while pad < from.len() {
        if from[pad] == 0x00 {
            break;
        }
        if from[pad] != 0xff {
            return Err(RsaError::BadFixedHeaderDecrypt);
        }
        pad += 1;
    }
    if pad == from.len() {
        return Err(RsaError::NullBeforeBlockMissing);
    }
    if pad < 2 + 8 {
        return Err(RsaError::BadPadByteCount);
    }
    Ok(&from[pad + 1..])
}

/// PKCS1_MGF1 (RFC 8017 §B.2.1): `out` filled with Hash(seed || counter) for counters 0, 1, ...
pub fn pkcs1_mgf1(out: &mut [u8], seed: &[u8], md: EvpMd) {
    for (i, chunk) in out.chunks_mut(md.size()).enumerate() {
        let counter = u32::try_from(i).expect("an RSA mask is far below 2^32 blocks");
        let mut ctx = EvpMdCtx::new(md);
        ctx.update(seed);
        ctx.update(&counter.to_be_bytes());
        let mut digest = [0u8; EVP_MAX_MD_SIZE];
        ctx.final_into(&mut digest[..md.size()]);
        chunk.copy_from_slice(&digest[..chunk.len()]);
    }
}

/// kPSSZeroes: M' starts with eight zero bytes.
const K_PSS_ZEROES: [u8; 8] = [0; 8];

/// RSA_verify_PKCS1_PSS_mgf1: whether `em`, RSA_size bytes, is EMSA-PSS-ENCODE of `m_hash` under `hash`, MGF1
/// over `mgf1_hash` (`hash` when None) and the salt length `s_len`. Unlike RFC 8017 §9.1.2 step 10, the
/// zeros before the 01 are not counted from the salt length, which RSA_PSS_SALTLEN_AUTO recovers.
pub fn rsa_verify_pkcs1_pss_mgf1(
    rsa: &Rsa,
    m_hash: &[u8],
    hash: EvpMd,
    mgf1_hash: Option<EvpMd>,
    em: &[u8],
    s_len: PssSaltLen,
) -> Result<(), RsaError> {
    let mgf1_hash = mgf1_hash.unwrap_or(hash);
    let h_len = hash.size();
    let s_len = match s_len {
        PssSaltLen::Digest => Some(h_len),
        PssSaltLen::Auto => None,
        PssSaltLen::Len(len) => Some(len),
    };
    let ms_bits = (rsa.bits() - 1) & 0x7;
    if em[0] & (0xff << ms_bits) != 0 {
        return Err(RsaError::FirstOctetInvalid);
    }
    let em = if ms_bits == 0 { &em[1..] } else { em };
    let em_len = em.len();
    if em_len < h_len + 2 || s_len.is_some_and(|s| em_len < h_len + s + 2) {
        return Err(RsaError::DataTooLarge);
    }
    if em[em_len - 1] != 0xbc {
        return Err(RsaError::LastOctetInvalid);
    }
    let masked_db_len = em_len - h_len - 1;
    let h = &em[masked_db_len..masked_db_len + h_len];
    let mut db = vec![0u8; masked_db_len];
    pkcs1_mgf1(&mut db, h, mgf1_hash);
    for (d, &e) in db.iter_mut().zip(em) {
        *d ^= e;
    }
    if ms_bits != 0 {
        db[0] &= 0xff >> (8 - ms_bits);
    }
    // DB is zeros, a 01, then the salt.
    let mut salt_start = 0;
    while db[salt_start] == 0 && salt_start < masked_db_len - 1 {
        salt_start += 1;
    }
    if db[salt_start] != 0x1 {
        return Err(RsaError::SlenRecoveryFailed);
    }
    salt_start += 1;
    if s_len.is_some_and(|s| masked_db_len - salt_start != s) {
        return Err(RsaError::SlenCheckFailed);
    }
    let mut ctx = EvpMdCtx::new(hash);
    ctx.update(&K_PSS_ZEROES);
    ctx.update(m_hash);
    ctx.update(&db[salt_start..]);
    let mut h_ = [0u8; EVP_MAX_MD_SIZE];
    ctx.final_into(&mut h_[..h_len]);
    if h_[..h_len] != *h {
        return Err(RsaError::BadSignature);
    }
    Ok(())
}

/// RSA_padding_add_PKCS1_type_1: `to` = 00 01 ff... 00 `from` (RFC 8017 §9.2 step 5). Only the tests' signing
/// servers pad, since the stack never signs.
#[cfg(any(test, feature = "test-util"))]
pub fn rsa_padding_add_pkcs1_type_1(to: &mut [u8], from: &[u8]) -> Result<(), RsaError> {
    use super::RSA_PKCS1_PADDING_SIZE;
    let to_len = to.len();
    if to_len < RSA_PKCS1_PADDING_SIZE {
        return Err(RsaError::KeySizeTooSmall);
    }
    if from.len() > to_len - RSA_PKCS1_PADDING_SIZE {
        return Err(RsaError::DigestTooBigForRsaKey);
    }
    to[0] = 0;
    to[1] = 1;
    to[2..to_len - from.len() - 1].fill(0xff);
    to[to_len - from.len() - 1] = 0;
    to[to_len - from.len()..].copy_from_slice(from);
    Ok(())
}

/// RSA_padding_add_PKCS1_PSS_mgf1: `em`, RSA_size bytes, = EMSA-PSS-ENCODE of `m_hash` (RFC 8017 §9.1.1) with
/// a salt of `s_len_requested` drawn by `rand_bytes`, BCM_rand_bytes's stand-in. Only the tests' signing
/// servers encode, since the stack never signs.
#[cfg(any(test, feature = "test-util"))]
pub fn rsa_padding_add_pkcs1_pss_mgf1(
    rsa: &Rsa,
    em: &mut [u8],
    m_hash: &[u8],
    hash: EvpMd,
    mgf1_hash: Option<EvpMd>,
    s_len_requested: PssSaltLen,
    rand_bytes: &mut dyn FnMut(&mut [u8]),
) -> Result<(), RsaError> {
    let mgf1_hash = mgf1_hash.unwrap_or(hash);
    let h_len = hash.size();
    let ms_bits = (rsa.bits() - 1) & 0x7;
    let em = if ms_bits == 0 {
        em[0] = 0;
        &mut em[1..]
    } else {
        em
    };
    let em_len = em.len();
    if em_len < h_len + 2 {
        return Err(RsaError::DataTooLargeForKeySize);
    }
    let s_len = match s_len_requested {
        PssSaltLen::Digest => h_len,
        PssSaltLen::Auto => em_len - h_len - 2,
        PssSaltLen::Len(len) => len,
    };
    if em_len - h_len - 2 < s_len {
        return Err(RsaError::DataTooLargeForKeySize);
    }
    let mut salt = vec![0u8; s_len];
    rand_bytes(&mut salt);
    let masked_db_len = em_len - h_len - 1;
    let mut ctx = EvpMdCtx::new(hash);
    ctx.update(&K_PSS_ZEROES);
    ctx.update(m_hash);
    ctx.update(&salt);
    let (db, h) = em.split_at_mut(masked_db_len);
    ctx.final_into(&mut h[..h_len]);
    // The mask is generated in place; DB's leading zeros XOR to themselves.
    pkcs1_mgf1(db, &h[..h_len], mgf1_hash);
    let p = em_len - s_len - h_len - 2;
    db[p] ^= 0x1;
    for (d, s) in db[p + 1..].iter_mut().zip(&salt) {
        *d ^= s;
    }
    if ms_bits != 0 {
        db[0] &= 0xff >> (8 - ms_bits);
    }
    em[em_len - 1] = 0xbc;
    Ok(())
}
