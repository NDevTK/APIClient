//! The cipher suites Chrome 155 offers, in its order. SSLClientSocketImpl::Init sets the TLS 1.2 list with
//! SSL_set_strict_cipher_list("ALL:!aPSK:!ECDSA+SHA1:!3DES") (no `disabled_cipher_suites` and no
//! `require_ecdhe` without policy) and leaves TLS 1.3 at BoringSSL's default; both orders depend on whether the
//! machine has AES hardware, as BoringSSL's ssl/ssl_cipher.cc decides them; and the kCiphers properties of
//! each TLS 1.2 suite that the handshake reads.

use crate::crypto::fipsmodule::digest::EvpMd;

/// BoringSSL's EVP_has_aes_hardware (crypto/fipsmodule/cipher/e_aes.cc.inc): hardware AES and the carry-less
/// multiply GCM uses: on x86 AES-NI with crypto_gcm_clmul_enabled's PCLMULQDQ and SSSE3, on ARM the ARMv8 AES and
/// PMULL instructions; no other architecture has it.
pub fn has_aes_hardware() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("aes")
            && std::arch::is_x86_feature_detected!("pclmulqdq")
            && std::arch::is_x86_feature_detected!("ssse3")
    }
    #[cfg(target_arch = "aarch64")]
    {
        std::arch::is_aarch64_feature_detected!("aes")
            && std::arch::is_aarch64_feature_detected!("pmull")
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        false
    }
}

const TLS_AES_128_GCM_SHA256: u16 = 0x1301;
const TLS_AES_256_GCM_SHA384: u16 = 0x1302;
const TLS_CHACHA20_POLY1305_SHA256: u16 = 0x1303;

/// ssl_create_default_tls13_cipher_list's client order.
pub fn tls13_cipher_suites(aes_hardware: bool) -> [u16; 3] {
    if aes_hardware {
        [
            TLS_AES_128_GCM_SHA256,
            TLS_AES_256_GCM_SHA384,
            TLS_CHACHA20_POLY1305_SHA256,
        ]
    } else {
        [
            TLS_CHACHA20_POLY1305_SHA256,
            TLS_AES_128_GCM_SHA256,
            TLS_AES_256_GCM_SHA384,
        ]
    }
}

/// ssl_create_cipher_list's starting order (kAESCiphers, kChaChaCiphers, kLegacyCiphers, the AES group after
/// ChaCha without AES hardware) with Chrome's rule applied: "ALL" leaves out the deprecated CBC-SHA256 suites
/// and 3DES, "!aPSK" the ECDHE-PSK suites, "!ECDSA+SHA1" ECDHE-ECDSA's CBC-SHA1 suites.
pub fn tls12_cipher_suites(aes_hardware: bool) -> [u16; 12] {
    const AES_GCM: [u16; 4] = [0xc02b, 0xc02f, 0xc02c, 0xc030];
    const CHACHA: [u16; 2] = [0xcca9, 0xcca8];
    const LEGACY: [u16; 6] = [0xc013, 0xc014, 0x009c, 0x009d, 0x002f, 0x0035];
    let (first, second): (&[u16], &[u16]) = if aes_hardware {
        (&AES_GCM, &CHACHA)
    } else {
        (&CHACHA, &AES_GCM)
    };
    let mut out = [0u16; 12];
    for (o, s) in out
        .iter_mut()
        .zip(first.iter().chain(second).chain(&LEGACY))
    {
        *o = *s;
    }
    out
}

/// SSL_CIPHER's algorithm_mkey for the TLS 1.2 suites Chrome offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyExchange {
    /// SSL_kECDHE: the server's ephemeral share in a signed ServerKeyExchange.
    Ecdhe,
    /// SSL_kRSA: the premaster secret encrypted under the leaf's RSA key.
    Rsa,
}

/// SSL_CIPHER's algorithm_auth for the TLS 1.2 suites Chrome offers. Every one authenticates by certificate
/// (SSL_aCERT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    /// SSL_aRSA_SIGN: an RSA key signs the ServerKeyExchange.
    RsaSign,
    /// SSL_aRSA_DECRYPT: an RSA key decrypts the premaster secret.
    RsaDecrypt,
    /// SSL_aECDSA: an EC key signs the ServerKeyExchange.
    Ecdsa,
}

/// The kCiphers row of a TLS 1.2 suite: key exchange, authentication, whether the record protection is an AEAD
/// (algorithm_mac SSL_AEAD; the others are HMAC-SHA1 CBC), and the PRF and transcript hash
/// (ssl_get_handshake_digest: SHA-384 where the suite names it, else TLS 1.2's default SHA-256).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SslCipher {
    pub id: u16,
    pub mkey: KeyExchange,
    pub auth: Auth,
    pub aead: bool,
    pub prf: EvpMd,
}

/// SSL_get_cipher_by_value for the TLS 1.2 suites, and None for any value Chrome's TLS 1.2 list lacks, which a
/// server cannot choose (do_read_server_hello's SSL_get_ciphers check).
pub fn tls12_cipher(id: u16) -> Option<SslCipher> {
    use Auth::*;
    use KeyExchange::*;
    let (mkey, auth, aead, prf) = match id {
        0xc02b => (Ecdhe, Ecdsa, true, EvpMd::Sha256),
        0xc02f => (Ecdhe, RsaSign, true, EvpMd::Sha256),
        0xc02c => (Ecdhe, Ecdsa, true, EvpMd::Sha384),
        0xc030 => (Ecdhe, RsaSign, true, EvpMd::Sha384),
        0xcca9 => (Ecdhe, Ecdsa, true, EvpMd::Sha256),
        0xcca8 => (Ecdhe, RsaSign, true, EvpMd::Sha256),
        0xc013 | 0xc014 => (Ecdhe, RsaSign, false, EvpMd::Sha256),
        0x009c => (Rsa, RsaDecrypt, true, EvpMd::Sha256),
        0x009d => (Rsa, RsaDecrypt, true, EvpMd::Sha384),
        0x002f | 0x0035 => (Rsa, RsaDecrypt, false, EvpMd::Sha256),
        _ => return None,
    };
    debug_assert!(
        tls12_cipher_suites(true).contains(&id),
        "a described suite is one Chrome offers"
    );
    Some(SslCipher {
        id,
        mkey,
        auth,
        aead,
        prf,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chrome 155's suites on an x86-64 machine with AES-NI (host-matrix measure job, Linux), after its GREASE.
    #[test]
    fn chrome_order_with_aes_hardware() {
        let all: Vec<u16> = tls13_cipher_suites(true)
            .into_iter()
            .chain(tls12_cipher_suites(true))
            .collect();
        assert_eq!(
            all,
            [
                0x1301, 0x1302, 0x1303, 0xc02b, 0xc02f, 0xc02c, 0xc030, 0xcca9, 0xcca8, 0xc013,
                0xc014, 0x009c, 0x009d, 0x002f, 0x0035
            ]
        );
    }

    #[test]
    fn every_offered_suite_is_described() {
        for id in tls12_cipher_suites(true) {
            assert_eq!(tls12_cipher(id).map(|c| c.id), Some(id));
        }
        assert_eq!(tls12_cipher(0x1301), None);
        assert_eq!(tls12_cipher(0x000a), None, "3DES is not offered");
    }

    #[test]
    fn chacha_first_without_aes_hardware() {
        assert_eq!(tls13_cipher_suites(false)[0], 0x1303);
        assert_eq!(tls12_cipher_suites(false)[..3], [0xcca9, 0xcca8, 0xc02b]);
    }
}
