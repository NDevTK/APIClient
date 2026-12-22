//! Chromium net/dns/public/secure_dns_policy.h at 159.0.8154.112.

/// SecureDnsPolicy: whether a request may resolve its host over Secure DNS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SecureDnsPolicy {
    /// Allowed, if Secure DNS is generally enabled.
    #[default]
    Allow,
    /// Not used, even where otherwise enabled.
    Disable,
    /// The request is part of the Secure DNS bootstrap.
    Bootstrap,
}
