//! Net error codes (Chromium net/base/net_error_list.h at 155.0.8059.84): the values the TLS socket, the
//! certificate verifier and the HTTP stream return. The list is Chromium's, so a code keeps its number wherever
//! it is reported.

pub type NetError = i32;

pub const OK: NetError = 0;
pub const ERR_IO_PENDING: NetError = -1;
pub const ERR_FAILED: NetError = -2;
pub const ERR_ABORTED: NetError = -3;
pub const ERR_INVALID_ARGUMENT: NetError = -4;
pub const ERR_INVALID_HANDLE: NetError = -5;
pub const ERR_TIMED_OUT: NetError = -7;
pub const ERR_FILE_TOO_BIG: NetError = -8;
pub const ERR_UNEXPECTED: NetError = -9;
pub const ERR_SOCKET_NOT_CONNECTED: NetError = -15;
pub const ERR_NETWORK_CHANGED: NetError = -21;
pub const ERR_CONNECTION_CLOSED: NetError = -100;
pub const ERR_CONNECTION_RESET: NetError = -101;
pub const ERR_CONNECTION_ABORTED: NetError = -103;
pub const ERR_SSL_PROTOCOL_ERROR: NetError = -107;
pub const ERR_SSL_CLIENT_AUTH_CERT_NEEDED: NetError = -110;
pub const ERR_TUNNEL_CONNECTION_FAILED: NetError = -111;
pub const ERR_SSL_VERSION_OR_CIPHER_MISMATCH: NetError = -113;
pub const ERR_PROXY_AUTH_UNSUPPORTED: NetError = -115;
pub const ERR_BAD_SSL_CLIENT_AUTH_CERT: NetError = -117;
pub const ERR_SOCKS_CONNECTION_FAILED: NetError = -120;
pub const ERR_SSL_DECOMPRESSION_FAILURE_ALERT: NetError = -125;
pub const ERR_SSL_BAD_RECORD_MAC_ALERT: NetError = -126;
pub const ERR_PROXY_AUTH_REQUESTED: NetError = -127;
pub const ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN: NetError = -150;
pub const ERR_SSL_DECRYPT_ERROR_ALERT: NetError = -153;
pub const ERR_SSL_SERVER_CERT_CHANGED: NetError = -156;
pub const ERR_SSL_UNRECOGNIZED_NAME_ALERT: NetError = -159;
pub const ERR_SSL_SERVER_CERT_BAD_FORMAT: NetError = -167;
pub const ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH: NetError = -170;
pub const ERR_EARLY_DATA_REJECTED: NetError = -178;
pub const ERR_WRONG_VERSION_ON_EARLY_DATA: NetError = -179;
pub const ERR_TLS13_DOWNGRADE_DETECTED: NetError = -180;
pub const ERR_SSL_KEY_USAGE_INCOMPATIBLE: NetError = -181;
pub const ERR_CERT_COMMON_NAME_INVALID: NetError = -200;
pub const ERR_CERT_DATE_INVALID: NetError = -201;
pub const ERR_CERT_AUTHORITY_INVALID: NetError = -202;
pub const ERR_CERT_NO_REVOCATION_MECHANISM: NetError = -204;
pub const ERR_CERT_UNABLE_TO_CHECK_REVOCATION: NetError = -205;
pub const ERR_CERT_REVOKED: NetError = -206;
pub const ERR_CERT_INVALID: NetError = -207;
pub const ERR_CERT_WEAK_SIGNATURE_ALGORITHM: NetError = -208;
pub const ERR_CERT_NON_UNIQUE_NAME: NetError = -210;
pub const ERR_CERT_WEAK_KEY: NetError = -211;
pub const ERR_CERT_NAME_CONSTRAINT_VIOLATION: NetError = -212;
pub const ERR_CERT_VALIDITY_TOO_LONG: NetError = -213;
pub const ERR_CERTIFICATE_TRANSPARENCY_REQUIRED: NetError = -214;
pub const ERR_CERT_KNOWN_INTERCEPTION_BLOCKED: NetError = -217;
pub const ERR_CERT_SELF_SIGNED_LOCAL_NETWORK: NetError = -219;
/// ERR_CERT_END: one past the last certificate error.
pub const ERR_CERT_END: NetError = -220;
/// ERR_CERT_BEGIN.
pub const ERR_CERT_BEGIN: NetError = ERR_CERT_COMMON_NAME_INVALID;
pub const ERR_INVALID_RESPONSE: NetError = -320;
pub const ERR_INVALID_CHUNKED_ENCODING: NetError = -321;
pub const ERR_METHOD_NOT_SUPPORTED: NetError = -322;
pub const ERR_EMPTY_RESPONSE: NetError = -324;
pub const ERR_RESPONSE_HEADERS_TOO_BIG: NetError = -325;
pub const ERR_CONTENT_DECODING_FAILED: NetError = -330;
pub const ERR_HTTP2_PROTOCOL_ERROR: NetError = -337;
pub const ERR_INVALID_AUTH_CREDENTIALS: NetError = -338;
pub const ERR_UNSUPPORTED_AUTH_SCHEME: NetError = -339;
pub const ERR_MISSING_AUTH_CREDENTIALS: NetError = -341;
pub const ERR_UNEXPECTED_SECURITY_LIBRARY_STATUS: NetError = -342;
pub const ERR_MISCONFIGURED_AUTH_ENVIRONMENT: NetError = -343;
pub const ERR_UNDOCUMENTED_SECURITY_LIBRARY_STATUS: NetError = -344;
pub const ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_LENGTH: NetError = -346;
pub const ERR_INCOMPLETE_HTTP2_HEADERS: NetError = -347;
pub const ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION: NetError = -349;
pub const ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION: NetError = -350;
pub const ERR_HTTP2_SERVER_REFUSED_STREAM: NetError = -351;
pub const ERR_HTTP2_PING_FAILED: NetError = -352;
pub const ERR_CONTENT_LENGTH_MISMATCH: NetError = -354;
pub const ERR_INCOMPLETE_CHUNKED_ENCODING: NetError = -355;
pub const ERR_QUIC_PROTOCOL_ERROR: NetError = -356;
pub const ERR_RESPONSE_HEADERS_TRUNCATED: NetError = -357;
pub const ERR_QUIC_HANDSHAKE_FAILED: NetError = -358;
pub const ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY: NetError = -360;
pub const ERR_HTTP2_FLOW_CONTROL_ERROR: NetError = -361;
pub const ERR_HTTP2_FRAME_SIZE_ERROR: NetError = -362;
pub const ERR_HTTP2_COMPRESSION_ERROR: NetError = -363;
pub const ERR_HTTP_1_1_REQUIRED: NetError = -365;
pub const ERR_INVALID_HTTP_RESPONSE: NetError = -370;
pub const ERR_HTTP2_RST_STREAM_NO_ERROR_RECEIVED: NetError = -372;
pub const ERR_TOO_MANY_RETRIES: NetError = -375;
pub const ERR_HTTP2_STREAM_CLOSED: NetError = -376;
pub const ERR_QUIC_GOAWAY_REQUEST_CAN_BE_RETRIED: NetError = -381;
/// ERR_ZSTD_WINDOW_SIZE_TOO_BIG: a zstd frame's window is over the limit ZstdSourceStream sets.
pub const ERR_ZSTD_WINDOW_SIZE_TOO_BIG: NetError = -386;

/// IsCertificateError (net_errors.cc): a code from ERR_CERT_BEGIN down to ERR_CERT_END exclusive, or
/// ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN.
pub fn is_certificate_error(error: NetError) -> bool {
    (error <= ERR_CERT_BEGIN && error > ERR_CERT_END)
        || error == ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN
}
