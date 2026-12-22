//! BoringSSL ssl/ssl_stat.cc at 7968531b: the long names of TLS alerts.

use super::tls_record::*;

/// SSL_alert_desc_string_long: the long name of the alert whose description is the low byte of `value`, or
/// "unknown".
pub fn ssl_alert_desc_string_long(value: i32) -> &'static str {
    match (value & 0xff) as u8 {
        SSL_AD_CLOSE_NOTIFY => "close notify",
        SSL_AD_UNEXPECTED_MESSAGE => "unexpected_message",
        SSL_AD_BAD_RECORD_MAC => "bad record mac",
        SSL_AD_DECOMPRESSION_FAILURE => "decompression failure",
        SSL_AD_HANDSHAKE_FAILURE => "handshake failure",
        SSL_AD_NO_CERTIFICATE => "no certificate",
        SSL_AD_BAD_CERTIFICATE => "bad certificate",
        SSL_AD_UNSUPPORTED_CERTIFICATE => "unsupported certificate",
        SSL_AD_CERTIFICATE_REVOKED => "certificate revoked",
        SSL_AD_CERTIFICATE_EXPIRED => "certificate expired",
        SSL_AD_CERTIFICATE_UNKNOWN => "certificate unknown",
        SSL_AD_ILLEGAL_PARAMETER => "illegal parameter",
        SSL_AD_DECRYPTION_FAILED => "decryption failed",
        SSL_AD_RECORD_OVERFLOW => "record overflow",
        SSL_AD_UNKNOWN_CA => "unknown CA",
        SSL_AD_ACCESS_DENIED => "access denied",
        SSL_AD_DECODE_ERROR => "decode error",
        SSL_AD_DECRYPT_ERROR => "decrypt error",
        SSL_AD_EXPORT_RESTRICTION => "export restriction",
        SSL_AD_PROTOCOL_VERSION => "protocol version",
        SSL_AD_INSUFFICIENT_SECURITY => "insufficient security",
        SSL_AD_INTERNAL_ERROR => "internal error",
        SSL_AD_INAPPROPRIATE_FALLBACK => "inappropriate fallback",
        SSL_AD_USER_CANCELLED => "user canceled",
        SSL_AD_NO_RENEGOTIATION => "no renegotiation",
        SSL_AD_MISSING_EXTENSION => "missing extension",
        SSL_AD_UNSUPPORTED_EXTENSION => "unsupported extension",
        SSL_AD_CERTIFICATE_UNOBTAINABLE => "certificate unobtainable",
        SSL_AD_UNRECOGNIZED_NAME => "unrecognized name",
        SSL_AD_BAD_CERTIFICATE_STATUS_RESPONSE => "bad certificate status response",
        SSL_AD_BAD_CERTIFICATE_HASH_VALUE => "bad certificate hash value",
        SSL_AD_UNKNOWN_PSK_IDENTITY => "unknown PSK identity",
        SSL_AD_CERTIFICATE_REQUIRED => "certificate required",
        SSL_AD_NO_APPLICATION_PROTOCOL => "no application protocol",
        SSL_AD_ECH_REQUIRED => "ECH required",
        _ => "unknown",
    }
}
