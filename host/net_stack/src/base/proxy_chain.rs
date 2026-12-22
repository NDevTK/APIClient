//! Chromium net/base/proxy_chain.h at 159.0.8154.112: the proxies a connection tunnels through in order, none for
//! a direct connection.
//!
//! The chain holds no IP Protection chain ID: only IP Protection sets one, and it is disabled by default, so
//! every chain the followed Chrome keys by has kNotIpProtectionChainId.

use super::proxy_server::{ProxyServer, Scheme};

/// ProxyChain, always valid (the C++ class's invalid chain, a missing list, is never a key).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProxyChain {
    proxy_server_list: Vec<ProxyServer>,
}

impl ProxyChain {
    /// Direct: no proxy.
    pub fn direct() -> Self {
        Self {
            proxy_server_list: Vec::new(),
        }
    }

    /// A chain of one proxy.
    pub fn single(proxy_server: ProxyServer) -> Self {
        Self {
            proxy_server_list: vec![proxy_server],
        }
    }

    /// ProxyChain(std::vector<ProxyServer>): the proxies in order.
    pub fn from_list(proxy_server_list: Vec<ProxyServer>) -> Self {
        Self { proxy_server_list }
    }

    pub fn length(&self) -> usize {
        self.proxy_server_list.len()
    }

    pub fn is_direct(&self) -> bool {
        self.proxy_server_list.is_empty()
    }

    /// is_get_to_proxy_allowed: one HTTP or HTTPS proxy, which an `http:` request is sent to in absolute form
    /// rather than through a tunnel.
    pub fn is_get_to_proxy_allowed(&self) -> bool {
        matches!(
            self.proxy_server_list.as_slice(),
            [p] if matches!(p.scheme(), Scheme::Http | Scheme::Https)
        )
    }
}
