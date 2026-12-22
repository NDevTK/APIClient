//! Chromium net/spdy/spdy_session_key.cc at 159.0.8154.112: what an HTTP/2 session is pooled by.

use crate::base::host_port_pair::HostPortPair;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::network_handle::{INVALID_NETWORK_HANDLE, NetworkHandle};
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::session_usage::SessionUsage;
use crate::dns::public::secure_dns_policy::SecureDnsPolicy;
use crate::socket::socket_tag::SocketTag;

/// SpdySessionKey. The fields are in operator<'s tie order, so the derived order is its.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpdySessionKey {
    host_port_pair: HostPortPair,
    privacy_mode: PrivacyMode,
    proxy_chain: ProxyChain,
    session_usage: SessionUsage,
    /// The empty key while network state partitioning is disabled.
    network_anonymization_key: NetworkAnonymizationKey,
    secure_dns_policy: SecureDnsPolicy,
    disable_cert_verification_network_fetches: bool,
    socket_tag: SocketTag,
    target_network: NetworkHandle,
}

/// CompareForAliasingResult.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompareForAliasingResult {
    /// The keys match except perhaps in their host and port and their socket tag.
    pub is_potentially_aliasable: bool,
    /// The socket tags match; where they do not, the caller retags the session or does not alias it.
    pub is_socket_tag_match: bool,
}

impl Default for SpdySessionKey {
    fn default() -> Self {
        Self {
            host_port_pair: HostPortPair::default(),
            privacy_mode: PrivacyMode::Disabled,
            proxy_chain: ProxyChain::direct(),
            session_usage: SessionUsage::Destination,
            network_anonymization_key: NetworkAnonymizationKey::default(),
            secure_dns_policy: SecureDnsPolicy::Allow,
            disable_cert_verification_network_fetches: false,
            socket_tag: SocketTag,
            target_network: INVALID_NETWORK_HANDLE,
        }
    }
}

impl SpdySessionKey {
    /// A proxy session pools credentialed and uncredentialed requests together, so its privacy mode is
    /// disabled, and it fetches nothing for certificate verification, which would go through the proxy.
    #[allow(
        clippy::too_many_arguments,
        reason = "the C++ constructor's parameters"
    )]
    pub fn new(
        host_port_pair: HostPortPair,
        privacy_mode: PrivacyMode,
        proxy_chain: ProxyChain,
        session_usage: SessionUsage,
        socket_tag: SocketTag,
        network_anonymization_key: &NetworkAnonymizationKey,
        secure_dns_policy: SecureDnsPolicy,
        disable_cert_verification_network_fetches: bool,
        target_network: NetworkHandle,
    ) -> Self {
        debug_assert!(
            disable_cert_verification_network_fetches || session_usage != SessionUsage::Proxy,
            "a proxy session fetches nothing for certificate verification"
        );
        debug_assert!(
            privacy_mode == PrivacyMode::Disabled || session_usage != SessionUsage::Proxy,
            "a proxy session's privacy mode is disabled"
        );
        Self {
            host_port_pair,
            privacy_mode,
            proxy_chain,
            session_usage,
            network_anonymization_key: if NetworkAnonymizationKey::is_partitioning_enabled() {
                network_anonymization_key.clone()
            } else {
                NetworkAnonymizationKey::default()
            },
            secure_dns_policy,
            disable_cert_verification_network_fetches,
            socket_tag,
            target_network,
        }
    }

    /// CompareForAliasing: symmetric. The caller also verifies the one key's session for the other's use.
    pub fn compare_for_aliasing(&self, other: &SpdySessionKey) -> CompareForAliasingResult {
        CompareForAliasingResult {
            is_potentially_aliasable: self.privacy_mode == other.privacy_mode
                && self.proxy_chain == other.proxy_chain
                && self.session_usage == other.session_usage
                && self.network_anonymization_key == other.network_anonymization_key
                && self.secure_dns_policy == other.secure_dns_policy
                && self.disable_cert_verification_network_fetches
                    == other.disable_cert_verification_network_fetches
                && self.target_network == other.target_network,
            is_socket_tag_match: self.socket_tag == other.socket_tag,
        }
    }

    pub fn host_port_pair(&self) -> &HostPortPair {
        &self.host_port_pair
    }

    pub fn privacy_mode(&self) -> PrivacyMode {
        self.privacy_mode
    }

    pub fn proxy_chain(&self) -> &ProxyChain {
        &self.proxy_chain
    }

    pub fn session_usage(&self) -> SessionUsage {
        self.session_usage
    }

    pub fn socket_tag(&self) -> SocketTag {
        self.socket_tag
    }

    pub fn network_anonymization_key(&self) -> &NetworkAnonymizationKey {
        &self.network_anonymization_key
    }

    pub fn secure_dns_policy(&self) -> SecureDnsPolicy {
        self.secure_dns_policy
    }

    pub fn disable_cert_verification_network_fetches(&self) -> bool {
        self.disable_cert_verification_network_fetches
    }

    pub fn target_network(&self) -> NetworkHandle {
        self.target_network
    }
}
