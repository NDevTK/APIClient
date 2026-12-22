//! Chromium net/spdy/spdy_session_key_unittest.cc at 159.0.8154.112, case for case. SocketTag has no fields off
//! Android, so the Android-only rows are not here; each case runs with partitioning disabled and enabled, as
//! the C++ rows read IsPartitioningEnabled.

use std::collections::BTreeSet;

use super::spdy_session_key::SpdySessionKey;
use crate::base::host_port_pair::HostPortPair;
use crate::base::network_anonymization_key::{
    NetworkAnonymizationKey, ScopedPartitionConnectionsByNetworkIsolationKey,
};
use crate::base::network_handle::{INVALID_NETWORK_HANDLE, NetworkHandle};
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::proxy_server::{ProxyServer, Scheme};
use crate::base::session_usage::SessionUsage;
use crate::dns::public::secure_dns_policy::SecureDnsPolicy;
use crate::socket::socket_tag::SocketTag;

fn https_proxy(host: &str) -> ProxyServer {
    ProxyServer::new(Scheme::Https, HostPortPair::new(host, 443))
}

/// A key differing from the base one, www.example.org:80 direct, in what `vary` changes.
fn key(vary: impl FnOnce(&mut KeyParts)) -> SpdySessionKey {
    let mut parts = KeyParts {
        host_port_pair: HostPortPair::new("www.example.org", 80),
        privacy_mode: PrivacyMode::Disabled,
        proxy_chain: ProxyChain::direct(),
        session_usage: SessionUsage::Destination,
        network_anonymization_key: NetworkAnonymizationKey::default(),
        secure_dns_policy: SecureDnsPolicy::Allow,
        disable_cert_verification_network_fetches: true,
        target_network: INVALID_NETWORK_HANDLE,
    };
    vary(&mut parts);
    SpdySessionKey::new(
        parts.host_port_pair,
        parts.privacy_mode,
        parts.proxy_chain,
        parts.session_usage,
        SocketTag,
        &parts.network_anonymization_key,
        parts.secure_dns_policy,
        parts.disable_cert_verification_network_fetches,
        parts.target_network,
    )
}

struct KeyParts {
    host_port_pair: HostPortPair,
    privacy_mode: PrivacyMode,
    proxy_chain: ProxyChain,
    session_usage: SessionUsage,
    network_anonymization_key: NetworkAnonymizationKey,
    secure_dns_policy: SecureDnsPolicy,
    disable_cert_verification_network_fetches: bool,
    target_network: NetworkHandle,
}

/// The keys differing from the base in one part each, the partitioned one only where keys are partitioned.
fn differing_keys() -> Vec<SpdySessionKey> {
    let mut keys = vec![
        key(|p| p.host_port_pair = HostPortPair::new("otherproxy", 80)),
        key(|p| p.privacy_mode = PrivacyMode::Enabled),
        key(|p| p.proxy_chain = ProxyChain::single(https_proxy("otherproxy"))),
        key(|p| p.session_usage = SessionUsage::Proxy),
        key(|p| p.secure_dns_policy = SecureDnsPolicy::Disable),
        key(|p| p.disable_cert_verification_network_fetches = false),
        key(|p| p.target_network = 1),
    ];
    if NetworkAnonymizationKey::is_partitioning_enabled() {
        keys.push(key(|p| {
            p.network_anonymization_key = NetworkAnonymizationKey::create_same_site("http://a.test")
        }));
    }
    keys
}

/// Equality, and inequality when a part differs.
fn equality_case() {
    let base = key(|_| {});
    assert_eq!(base, key(|_| {}));
    for other in differing_keys() {
        assert_ne!(base, other);
    }
    // target_network keys by value, not only against kInvalidNetworkHandle.
    assert_ne!(key(|p| p.target_network = 1), key(|p| p.target_network = 2));
}

/// operator< keeps distinct keys distinct in a set.
fn set_case() {
    let mut session_keys = vec![key(|_| {})];
    session_keys.extend(differing_keys());
    session_keys.push(key(|p| {
        p.proxy_chain = ProxyChain::from_list(vec![https_proxy("proxy1"), https_proxy("proxy2")])
    }));
    session_keys.push(key(|p| p.target_network = 2));
    let key_set: BTreeSet<&SpdySessionKey> = session_keys.iter().collect();
    assert_eq!(session_keys.len(), key_set.len());
}

#[test]
fn equality() {
    for partitioned in [false, true] {
        let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(partitioned);
        equality_case();
    }
}

#[test]
fn set() {
    for partitioned in [false, true] {
        let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(partitioned);
        set_case();
    }
}
