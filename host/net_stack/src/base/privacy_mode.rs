//! Chromium net/base/privacy_mode.h at 159.0.8154.112: whether a request may carry credentials, which also keys
//! the connections and TLS sessions it may share.

/// PrivacyMode, which URLRequestHttpJob::DeterminePrivacyMode derives from whether the request allows credentials,
/// whether it sends client certificates and the cookie settings. The values are the C++ enum's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrivacyMode {
    /// Cookies and other credentials are sent, as the cookie settings allow.
    #[default]
    Disabled = 0,
    /// Cookies and HTTP authentication are not sent, client certificates still are: a request without credentials
    /// while kOmitCorsClientCert is disabled (its default), or one whose cookie settings disallow state.
    Enabled = 1,
    /// No credentials at all, client certificates included.
    EnabledWithoutClientCerts = 2,
    /// As Enabled, but partitioned cookies are still sent.
    EnabledPartitionedStateAllowed = 3,
}

impl PrivacyMode {
    /// Every mode, indexed by its value.
    pub const ALL: [PrivacyMode; 4] = [
        PrivacyMode::Disabled,
        PrivacyMode::Enabled,
        PrivacyMode::EnabledWithoutClientCerts,
        PrivacyMode::EnabledPartitionedStateAllowed,
    ];
}
