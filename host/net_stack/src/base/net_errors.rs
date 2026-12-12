//! Net error codes (Chromium net/base/net_error_list.h at 155.0.8059.84): the values the certificate verifier
//! returns. The list is Chromium's, so a code keeps its number wherever it is reported.

pub type NetError = i32;

pub const OK: NetError = 0;
pub const ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN: NetError = -150;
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
