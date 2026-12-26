//! RSA public keys and their operations, as BoringSSL's crypto/fipsmodule/rsa computes them: rsa.cc.inc's key,
//! RSA_verify and RSA_verify_pss_mgf1 here, rsa_impl.cc.inc's key check and raw public operation in rsa_impl.rs,
//! and padding.cc.inc's PKCS#1 v1.5 and PSS padding in padding.rs, over bn's Montgomery exponentiation, with crypto/rsa's key parsing
//! and encryption in rsa_asn1.rs and rsa_crypt.rs. A
//! signature's verification reads public values only, while RSA_encrypt (rsa_crypt.rs) raises a
//! secret message, which the exponentiation's Montgomery steps keep out of every branch and index.

pub mod keygen;
pub mod padding;
pub mod private;
pub mod rsa_asn1;
pub mod rsa_crypt;
mod rsa_impl;
#[cfg(test)]
mod rsa_test;

use std::sync::OnceLock;

use crate::bn::Bignum;
use crate::bn::montgomery::BnMontCtx;
use crate::digest::EvpMd;
use rsa_impl::{RsaPadding, rsa_check_public_key, rsa_verify_raw};

/// OPENSSL_RSA_MIN_MODULUS_BITS and OPENSSL_RSA_MAX_MODULUS_BITS: the moduli BoringSSL accepts.
pub const OPENSSL_RSA_MIN_MODULUS_BITS: usize = 512;
pub const OPENSSL_RSA_MAX_MODULUS_BITS: usize = 16384;

/// RSA_PKCS1_PADDING_SIZE: PKCS#1 v1.5's least overhead, 00, the block type, eight padding bytes and 00.
pub const RSA_PKCS1_PADDING_SIZE: usize = 11;

/// The OPENSSL_PUT_ERROR reason an operation here fails with, RSA_R_ and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RsaError {
    BadEncoding,
    ModulusTooLarge,
    KeySizeTooSmall,
    BadRsaParameters,
    BadEValue,
    DataLenNotEqualToModLen,
    DataTooLargeForModulus,
    DataTooSmall,
    BlockTypeIsNot01,
    BadFixedHeaderDecrypt,
    NullBeforeBlockMissing,
    BadPadByteCount,
    InvalidMessageLength,
    BadSignature,
    FirstOctetInvalid,
    DataTooLarge,
    LastOctetInvalid,
    SlenRecoveryFailed,
    SlenCheckFailed,
    DataTooLargeForKeySize,
    DigestTooBigForRsaKey,
    DOutOfRange,
    NNotEqualPQ,
    DENotCongruentTo1,
    CrtValuesIncorrect,
    OaepDecodingError,
    TooManyIterations,
    InternalError,
}

/// RSA, as a public key: the modulus n and exponent e, and n's Montgomery context, made on first use as
/// BN_MONT_CTX_set_locked makes it. Every key passed rsa_check_public_key.
#[derive(Clone, Debug)]
pub struct Rsa {
    n: Bignum,
    e: Bignum,
    mont_n: OnceLock<BnMontCtx>,
}

impl Rsa {
    /// RSA_new_public_key: the key (`n`, `e`) when rsa_check_public_key accepts it.
    pub fn new_public_key(n: Bignum, e: Bignum) -> Result<Self, RsaError> {
        rsa_check_public_key(&n, &e)?;
        Ok(Self {
            n,
            e,
            mont_n: OnceLock::new(),
        })
    }

    /// RSA_get0_n.
    pub fn n(&self) -> &Bignum {
        &self.n
    }

    /// RSA_get0_e.
    pub fn e(&self) -> &Bignum {
        &self.e
    }

    /// RSA_size: n's length in bytes, a signature's and a ciphertext's.
    pub fn size(&self) -> usize {
        self.n.num_bytes()
    }

    /// RSA_bits: n's length in bits.
    pub fn bits(&self) -> usize {
        self.n.num_bits()
    }

    /// The Montgomery context of n (BN_MONT_CTX_set_locked).
    pub fn mont_n(&self) -> &BnMontCtx {
        self.mont_n.get_or_init(|| {
            BnMontCtx::new_for_modulus(&self.n)
                .expect("rsa_check_public_key admitted n: odd, and within the Montgomery bound")
        })
    }
}

/// kPKCS1SigPrefixes: the DER DigestInfo prefix (RFC 8017 §9.2 note 1) of each hash RSA signs here.
fn pkcs1_sig_prefix(md: EvpMd) -> &'static [u8] {
    match md {
        EvpMd::Sha1 => &[
            0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04,
            0x14,
        ],
        EvpMd::Sha256 => &[
            0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
            0x01, 0x05, 0x00, 0x04, 0x20,
        ],
        EvpMd::Sha384 => &[
            0x30, 0x41, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
            0x02, 0x05, 0x00, 0x04, 0x30,
        ],
        EvpMd::Sha512 => &[
            0x30, 0x51, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
            0x03, 0x05, 0x00, 0x04, 0x40,
        ],
    }
}

/// RSA_add_pkcs1_prefix: the DigestInfo of `digest` under `md` (RFC 8017 §9.2 EMSA-PKCS1-v1_5-ENCODE step 2);
/// InvalidMessageLength when `digest` is not `md`'s length (rsa_check_digest_size).
pub fn rsa_add_pkcs1_prefix(md: EvpMd, digest: &[u8]) -> Result<Vec<u8>, RsaError> {
    if digest.len() != md.size() {
        return Err(RsaError::InvalidMessageLength);
    }
    Ok([pkcs1_sig_prefix(md), digest].concat())
}

/// RSA_verify: whether `sig` is `rsa`'s PKCS#1 v1.5 signature (RFC 8017 §8.2.2 RSASSA-PKCS1-V1_5-VERIFY) of
/// `digest` under `md`: the recovered message must be exactly the DigestInfo, with nothing after the hash
/// (FIPS 186-5 §5.4).
pub fn rsa_verify(md: EvpMd, digest: &[u8], sig: &[u8], rsa: &Rsa) -> Result<(), RsaError> {
    let recovered = rsa_verify_raw(rsa, sig, RsaPadding::Pkcs1)?;
    let signed_msg = rsa_add_pkcs1_prefix(md, digest)?;
    if recovered != signed_msg {
        return Err(RsaError::BadSignature);
    }
    Ok(())
}

/// A PSS salt length: RSA_PSS_SALTLEN_DIGEST, the hash's length; RSA_PSS_SALTLEN_AUTO, any length, recovered
/// from the encoding; or a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PssSaltLen {
    Digest,
    Auto,
    Len(usize),
}

/// RSA_verify_pss_mgf1: whether `sig` is `rsa`'s RSASSA-PSS signature (RFC 8017 §8.1.2) of `digest` under
/// `md`, with MGF1 over `mgf1_md` (`md` when None) and the salt length `salt_len`.
pub fn rsa_verify_pss_mgf1(
    rsa: &Rsa,
    digest: &[u8],
    md: EvpMd,
    mgf1_md: Option<EvpMd>,
    salt_len: PssSaltLen,
    sig: &[u8],
) -> Result<(), RsaError> {
    if digest.len() != md.size() {
        return Err(RsaError::InvalidMessageLength);
    }
    let em = rsa_verify_raw(rsa, sig, RsaPadding::None)?;
    debug_assert_eq!(
        em.len(),
        rsa.size(),
        "RSA_NO_PADDING recovers RSA_size bytes"
    );
    padding::rsa_verify_pkcs1_pss_mgf1(rsa, digest, md, mgf1_md, &em, salt_len)
}
