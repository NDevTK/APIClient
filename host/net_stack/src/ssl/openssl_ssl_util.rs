//! Chromium net/ssl/openssl_ssl_util.cc at 159.0.8154.112: how //net reads a failed BoringSSL call as a net
//! error. A failed call is an SslError, whose error queue reads [cause, reason] (tls_record.rs), or the peer's
//! close_notify during a handshake (Reason::ZeroReturn), which BoringSSL reports as SSL_ERROR_ZERO_RETURN with
//! nothing queued.

use crate::base::net_errors::*;

use super::tls_record::{Reason, SslError};

/// The library a queued error belongs to (ERR_GET_LIB): BoringSSL's ssl/, its cipher or EVP code, or //net's
/// own library, which OpenSSLPutNetError queues under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrLib {
    Ssl,
    Cipher,
    Evp,
    Net,
}

/// ERR_GET_LIB of a queued reason.
pub fn err_lib(reason: Reason) -> ErrLib {
    match reason {
        Reason::CIPHER_BAD_DECRYPT => ErrLib::Cipher,
        Reason::EVP_DECODE_ERROR | Reason::EVP_UNSUPPORTED_ALGORITHM => ErrLib::Evp,
        Reason::NetError(_) => ErrLib::Net,
        Reason::ZeroReturn => {
            unreachable!("a close_notify is SSL_ERROR_ZERO_RETURN and queues nothing")
        }
        _ => ErrLib::Ssl,
    }
}

/// RFC 8446 §6 AlertDescription values MapOpenSSLErrorSSL names through their SSL_R_ reasons
/// (SSL_AD_REASON_OFFSET + description, include/openssl/ssl.h at 7968531b).
const BAD_RECORD_MAC: u8 = 20;
const DECOMPRESSION_FAILURE: u8 = 30;
const HANDSHAKE_FAILURE: u8 = 40;
const BAD_CERTIFICATE: u8 = 42;
const UNSUPPORTED_CERTIFICATE: u8 = 43;
const CERTIFICATE_REVOKED: u8 = 44;
const CERTIFICATE_EXPIRED: u8 = 45;
const CERTIFICATE_UNKNOWN: u8 = 46;
const UNKNOWN_CA: u8 = 48;
pub const ACCESS_DENIED: u8 = 49;
const DECRYPT_ERROR: u8 = 51;
const PROTOCOL_VERSION: u8 = 70;
const INSUFFICIENT_SECURITY: u8 = 71;
const UNRECOGNIZED_NAME: u8 = 112;
const CERTIFICATE_REQUIRED: u8 = 116;

/// MapOpenSSLErrorSSL: the net error for an SSL-library reason, `next` being the entry queued after it
/// (ERR_peek_error once the reason was taken). Only the reasons this stack can queue are named; BoringSSL's
/// others (SSL_R_NO_CIPHER_MATCH, SSL_R_ECH_REJECTED and the like) come from code it does not run.
fn map_openssl_error_ssl(reason: Reason, next: Option<Reason>) -> NetError {
    debug_assert_eq!(err_lib(reason), ErrLib::Ssl, "{reason:?}");
    match reason {
        Reason::PeerAlert(PROTOCOL_VERSION | INSUFFICIENT_SECURITY)
        | Reason::UNSUPPORTED_PROTOCOL => ERR_SSL_VERSION_OR_CIPHER_MISMATCH,
        Reason::PeerAlert(
            BAD_CERTIFICATE
            | UNSUPPORTED_CERTIFICATE
            | CERTIFICATE_REVOKED
            | CERTIFICATE_EXPIRED
            | CERTIFICATE_UNKNOWN
            | ACCESS_DENIED
            | CERTIFICATE_REQUIRED
            | UNKNOWN_CA,
        ) => ERR_BAD_SSL_CLIENT_AUTH_CERT,
        Reason::PeerAlert(DECOMPRESSION_FAILURE) => ERR_SSL_DECOMPRESSION_FAILURE_ALERT,
        Reason::PeerAlert(BAD_RECORD_MAC) => ERR_SSL_BAD_RECORD_MAC_ALERT,
        Reason::PeerAlert(DECRYPT_ERROR) => ERR_SSL_DECRYPT_ERROR_ALERT,
        Reason::PeerAlert(UNRECOGNIZED_NAME) => ERR_SSL_UNRECOGNIZED_NAME_ALERT,
        Reason::SERVER_CERT_CHANGED => ERR_SSL_SERVER_CERT_CHANGED,
        Reason::TLS13_DOWNGRADE => ERR_TLS13_DOWNGRADE_DETECTED,
        // A server's handshake_failure in answer to the ClientHello is how many say they share no cipher
        // (crbug.com/446505).
        Reason::PeerAlert(HANDSHAKE_FAILURE)
            if next == Some(Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO) =>
        {
            ERR_SSL_VERSION_OR_CIPHER_MISMATCH
        }
        Reason::KEY_USAGE_BIT_INCORRECT => ERR_SSL_KEY_USAGE_INCOMPATIBLE,
        _ => ERR_SSL_PROTOCOL_ERROR,
    }
}

/// MapOpenSSLErrorWithDetails for a failed call: the net error, and the queued reason the walk stopped at
/// (OpenSSLErrorInfo's error_code), or None when nothing was queued. SSL_ERROR_SSL walks the queue from its
/// oldest entry to the first SSL or net one; a queue of neither, such as a lone cipher error, maps to
/// ERR_SSL_PROTOCOL_ERROR, its last entry reported. SSL_ERROR_ZERO_RETURN takes the default arm.
pub fn map_openssl_error_with_details(e: &SslError) -> (NetError, Option<Reason>) {
    if e.reason == Reason::ZeroReturn {
        debug_assert!(e.cause.is_none(), "{e:?}");
        return (ERR_SSL_PROTOCOL_ERROR, None);
    }
    let queue: Vec<Reason> = e.cause.into_iter().chain([e.reason]).collect();
    for (i, &reason) in queue.iter().enumerate() {
        match (err_lib(reason), reason) {
            (ErrLib::Ssl, _) => {
                return (
                    map_openssl_error_ssl(reason, queue.get(i + 1).copied()),
                    Some(reason),
                );
            }
            (ErrLib::Net, Reason::NetError(net_error)) => return (net_error, Some(reason)),
            _ => {}
        }
    }
    (ERR_SSL_PROTOCOL_ERROR, Some(e.reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_walk() {
        let alert = |d| SslError::no_alert(Reason::PeerAlert(d));
        assert_eq!(
            map_openssl_error_with_details(&alert(PROTOCOL_VERSION)),
            (
                ERR_SSL_VERSION_OR_CIPHER_MISMATCH,
                Some(Reason::PeerAlert(PROTOCOL_VERSION))
            )
        );
        assert_eq!(
            map_openssl_error_with_details(&alert(HANDSHAKE_FAILURE)).0,
            ERR_SSL_PROTOCOL_ERROR
        );
        // ssl_lib.rs queues the peer's handshake_failure before HANDSHAKE_FAILURE_ON_CLIENT_HELLO.
        let on_hello = SslError::no_alert(Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO)
            .after(Reason::PeerAlert(HANDSHAKE_FAILURE));
        assert_eq!(
            map_openssl_error_with_details(&on_hello),
            (
                ERR_SSL_VERSION_OR_CIPHER_MISMATCH,
                Some(Reason::PeerAlert(HANDSHAKE_FAILURE))
            )
        );
        // The verifier's net error is queued before CERTIFICATE_VERIFY_FAILED and is the one reported.
        let verify = SslError::no_alert(Reason::CERTIFICATE_VERIFY_FAILED)
            .after(Reason::NetError(ERR_CERT_DATE_INVALID));
        assert_eq!(
            map_openssl_error_with_details(&verify).0,
            ERR_CERT_DATE_INVALID
        );
        // A cipher reason is passed over for the SSL one behind it.
        let mac = SslError::no_alert(Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC)
            .after(Reason::CIPHER_BAD_DECRYPT);
        assert_eq!(
            map_openssl_error_with_details(&mac),
            (
                ERR_SSL_PROTOCOL_ERROR,
                Some(Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC)
            )
        );
        assert_eq!(
            map_openssl_error_with_details(&SslError::no_alert(Reason::ZeroReturn)),
            (ERR_SSL_PROTOCOL_ERROR, None)
        );
        assert_eq!(
            map_openssl_error_with_details(&SslError::no_alert(Reason::TLS13_DOWNGRADE)).0,
            ERR_TLS13_DOWNGRADE_DETECTED
        );
    }
}
