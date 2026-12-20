//! net/dns/public/secure_dns_mode.h at 155.0.8059.84.

/// SecureDnsMode: whether lookups use DoH. The values are Chrome's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SecureDnsMode {
    /// No DoH lookup.
    #[default]
    Off = 0,
    /// DoH first where it is available, insecure DNS as the fallback.
    Automatic = 1,
    /// DoH only.
    Secure = 2,
}
