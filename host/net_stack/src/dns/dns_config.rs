//! net/dns/dns_config.{h,cc} at 159.0.8154.112: the DNS client's configuration, as a DnsConfigService reads it
//! from the system and DnsConfigOverrides change it.

use super::dns_hosts::DnsHosts;
use super::public::secure_dns_mode::SecureDnsMode;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::time::TimeDelta;

/// kDnsDefaultFallbackPeriod.
pub const DNS_DEFAULT_FALLBACK_PERIOD: TimeDelta = TimeDelta::from_seconds(1);

/// DnsConfig. Its defaults are glibc's resolv.h values, but for fallback_period.
///
/// A named residual: doh_config, the DnsOverHttpsConfig of DoH servers, is not covered. The next diff that builds DoH ports
/// DnsOverHttpsConfig and adds it here, to Equals and to CopyIgnoreHosts. Its absence shows as a configuration
/// that can name no DoH server, so no lookup is upgraded to DoH.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsConfig {
    pub nameservers: Vec<IpEndPoint>,
    pub dns_over_tls_active: bool,
    pub dns_over_tls_hostname: Vec<u8>,
    /// The suffix search list, used on a name with fewer than `ndots` dots.
    pub search: Vec<Vec<u8>>,
    pub hosts: DnsHosts,
    /// Whether the system configuration sets an option DnsClient does not support.
    pub unhandled_options: bool,
    pub append_to_multi_label_name: bool,
    pub ndots: i32,
    /// The first attempt's fallback period, before backoff.
    pub fallback_period: TimeDelta,
    pub attempts: i32,
    pub doh_attempts: i32,
    pub rotate: bool,
    pub use_local_ipv6: bool,
    pub secure_dns_mode: SecureDnsMode,
    pub allow_dns_over_https_upgrade: bool,
    pub fallback_doh_nameservers: Vec<IpEndPoint>,
    pub should_perform_doh_fallback_upgrade: bool,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl DnsConfig {
    /// DnsConfig(nameservers).
    pub fn new(nameservers: Vec<IpEndPoint>) -> Self {
        Self {
            nameservers,
            dns_over_tls_active: false,
            dns_over_tls_hostname: Vec::new(),
            search: Vec::new(),
            hosts: DnsHosts::new(),
            unhandled_options: false,
            append_to_multi_label_name: true,
            ndots: 1,
            fallback_period: DNS_DEFAULT_FALLBACK_PERIOD,
            attempts: 2,
            doh_attempts: 1,
            rotate: false,
            use_local_ipv6: false,
            secure_dns_mode: SecureDnsMode::Off,
            allow_dns_over_https_upgrade: false,
            fallback_doh_nameservers: Vec::new(),
            should_perform_doh_fallback_upgrade: false,
        }
    }

    /// EqualsIgnoreHosts.
    pub fn equals_ignore_hosts(&self, d: &DnsConfig) -> bool {
        let mut other = d.clone();
        other.hosts.clone_from(&self.hosts);
        *self == other
    }

    /// CopyIgnoreHosts: every field of `src` but its hosts.
    pub fn copy_ignore_hosts(&mut self, src: &DnsConfig) {
        let hosts = std::mem::take(&mut self.hosts);
        *self = src.clone();
        self.hosts = hosts;
    }
}
