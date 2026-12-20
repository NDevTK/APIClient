//! Chromium net/base/features.cc at 155.0.8059.84: the features the stack reads, at their defaults. A feature a
//! field trial turns on in shipping Chrome is a measured difference, recorded where it is read.

/// kSelfSignedLocalNetworkInterstitial: FEATURE_DISABLED_BY_DEFAULT.
pub const SELF_SIGNED_LOCAL_NETWORK_INTERSTITIAL: bool = false;

/// kVerifyQWACs: FEATURE_DISABLED_BY_DEFAULT.
pub const VERIFY_QWACS: bool = false;

/// kVerifyMTCs: FEATURE_DISABLED_BY_DEFAULT.
pub const VERIFY_MTCS: bool = false;

/// kTruncateBodyToContentLength: FEATURE_ENABLED_BY_DEFAULT.
pub const TRUNCATE_BODY_TO_CONTENT_LENGTH: bool = true;

/// kCertificateTransparencyIgnoreOcspScts: FEATURE_ENABLED_BY_DEFAULT, so MultiLogCTVerifier reads no SCT from a
/// stapled OCSP response.
pub const CERTIFICATE_TRANSPARENCY_IGNORE_OCSP_SCTS: bool = true;

/// kEnforceOneRfc6962CtPolicy: FEATURE_DISABLED_BY_DEFAULT, so no SCT need come from an RFC 6962 log.
pub const ENFORCE_ONE_RFC6962_CT_POLICY: bool = false;

/// kAlpsParsing: FEATURE_ENABLED_BY_DEFAULT, so AlpsDecoder parses ACCEPT_CH frames.
pub const ALPS_PARSING: bool = true;

/// kAlpsClientHintParsing: FEATURE_ENABLED_BY_DEFAULT.
pub const ALPS_CLIENT_HINT_PARSING: bool = true;
