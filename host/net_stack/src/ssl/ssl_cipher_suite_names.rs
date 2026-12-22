//! Chromium net/ssl/ssl_cipher_suite_names.cc at 159.0.8154.112: whether a negotiated cipher suite is one HTTP/2
//! allows (IsTLSCipherSuiteAllowedByHTTP2, which SpdySession::HasAcceptableTransportSecurity reads), from the
//! suite's key exchange and record protection in BoringSSL's kCiphers (ssl/ssl_cipher.cc at 7968531b).
//!
//! Not ported: SSLCipherSuiteToStrings, SSLVersionToString, ParseSSLCipherString and ObsoleteSSLStatus, which
//! feed only DevTools' security panel, NetLog and command-line parsing.

/// ObsoleteSSLMask's members a cipher suite sets.
const OBSOLETE_SSL_NONE: i32 = 0;
const OBSOLETE_SSL_MASK_KEY_EXCHANGE: i32 = 1 << 1;
const OBSOLETE_SSL_MASK_CIPHER: i32 = 1 << 2;

/// SSL_CIPHER's algorithm_mkey, as SSL_CIPHER_get_kx_nid maps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KxNid {
    Rsa,
    Ecdhe,
    Psk,
    /// NID_kx_any: a TLS 1.3 suite, whose key exchange the suite does not name (SSL_kGENERIC).
    Any,
}

/// kCiphers' rows by value: each suite's key exchange and whether its MAC is SSL_AEAD.
const K_CIPHERS: [(u16, KxNid, bool); 25] = [
    (0x000a, KxNid::Rsa, false),
    (0x002f, KxNid::Rsa, false),
    (0x0035, KxNid::Rsa, false),
    (0x008c, KxNid::Psk, false),
    (0x008d, KxNid::Psk, false),
    (0x009c, KxNid::Rsa, true),
    (0x009d, KxNid::Rsa, true),
    (0x1301, KxNid::Any, true),
    (0x1302, KxNid::Any, true),
    (0x1303, KxNid::Any, true),
    (0xc009, KxNid::Ecdhe, false),
    (0xc00a, KxNid::Ecdhe, false),
    (0xc013, KxNid::Ecdhe, false),
    (0xc014, KxNid::Ecdhe, false),
    (0xc023, KxNid::Ecdhe, false),
    (0xc027, KxNid::Ecdhe, false),
    (0xc02b, KxNid::Ecdhe, true),
    (0xc02c, KxNid::Ecdhe, true),
    (0xc02f, KxNid::Ecdhe, true),
    (0xc030, KxNid::Ecdhe, true),
    (0xc035, KxNid::Ecdhe, false),
    (0xc036, KxNid::Ecdhe, false),
    (0xcca8, KxNid::Ecdhe, true),
    (0xcca9, KxNid::Ecdhe, true),
    (0xccab, KxNid::Ecdhe, true),
];

/// ObsoleteSSLStatusForCipherSuite: a suite BoringSSL does not know is obsolete in both respects.
fn obsolete_ssl_status_for_cipher_suite(cipher_suite: u16) -> i32 {
    let Some(&(_, kx, aead)) = K_CIPHERS.iter().find(|(id, ..)| *id == cipher_suite) else {
        return OBSOLETE_SSL_MASK_KEY_EXCHANGE | OBSOLETE_SSL_MASK_CIPHER;
    };
    let mut obsolete_ssl = OBSOLETE_SSL_NONE;
    if kx == KxNid::Rsa {
        obsolete_ssl |= OBSOLETE_SSL_MASK_KEY_EXCHANGE;
    }
    if !aead {
        obsolete_ssl |= OBSOLETE_SSL_MASK_CIPHER;
    }
    obsolete_ssl
}

/// IsTLSCipherSuiteAllowedByHTTP2: forward secrecy and an AEAD (RFC 9113 §9.2.2 TLS 1.2 Cipher Suites, as Chrome
/// reads it).
pub fn is_tls_cipher_suite_allowed_by_http2(cipher_suite: u16) -> bool {
    obsolete_ssl_status_for_cipher_suite(cipher_suite) == OBSOLETE_SSL_NONE
}

#[cfg(test)]
mod tests {
    //! ssl_cipher_suite_names_unittest.cc's HTTP2CipherSuites. Not ported: the cases of the functions listed in
    //! the module comment as not ported.

    use super::*;

    #[test]
    fn http2_cipher_suites() {
        // Picked some random cipher suites.
        assert!(!is_tls_cipher_suite_allowed_by_http2(0x0)); // TLS_NULL_WITH_NULL_NULL
        assert!(!is_tls_cipher_suite_allowed_by_http2(0xc014)); // TLS_ECDHE_RSA_WITH_AES_256_CBC_SHA
        assert!(!is_tls_cipher_suite_allowed_by_http2(0x9c)); // TLS_RSA_WITH_AES_128_GCM_SHA256

        // Non-existent cipher suite.
        assert!(
            !is_tls_cipher_suite_allowed_by_http2(0xffff),
            "Doesn't exist!"
        );

        // HTTP/2-compatible ones.
        assert!(is_tls_cipher_suite_allowed_by_http2(0xc02f)); // TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
        assert!(is_tls_cipher_suite_allowed_by_http2(0xcca8)); // ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256
        assert!(is_tls_cipher_suite_allowed_by_http2(0xcca9)); // ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
        assert!(is_tls_cipher_suite_allowed_by_http2(0x1301)); // AES_128_GCM_SHA256
        assert!(is_tls_cipher_suite_allowed_by_http2(0x1302)); // AES_256_GCM_SHA384
        assert!(is_tls_cipher_suite_allowed_by_http2(0x1303)); // CHACHA20_POLY1305
    }
}
