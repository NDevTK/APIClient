//! Chromium net/base/privacy_mode.h at 155.0.8059.84: whether a request may carry credentials, which also keys
//! the connections and TLS sessions it may share.

/// PrivacyMode, Fetch's credentials mode as //net sees it. The values are the C++ enum's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrivacyMode {
    /// Cookies and other credentials are sent: credentials mode "include".
    #[default]
    Disabled = 0,
    /// Cookies and HTTP authentication are not sent, client certificates still are.
    Enabled = 1,
    /// No credentials at all: credentials mode "omit".
    EnabledWithoutClientCerts = 2,
    /// As Enabled, but partitioned cookies are still sent.
    EnabledPartitionedStateAllowed = 3,
}
