//! Chromium net/base/proxy_server.h at 159.0.8154.112: one proxy a connection goes through, by its scheme and
//! its host and port.

use super::host_port_pair::HostPortPair;

/// ProxyServer::Scheme, the valid ones, with the C++ enum's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scheme {
    Http = 1 << 2,
    Socks4 = 1 << 3,
    Socks5 = 1 << 4,
    Https = 1 << 5,
    Quic = 1 << 6,
}

/// ProxyServer, always valid: a chain is built of valid servers only. Ordered by scheme, then host and port,
/// as the C++ class's defaulted comparison orders its members.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProxyServer {
    scheme: Scheme,
    host_port_pair: HostPortPair,
}

impl ProxyServer {
    pub fn new(scheme: Scheme, host_port_pair: HostPortPair) -> Self {
        Self {
            scheme,
            host_port_pair,
        }
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub fn host_port_pair(&self) -> &HostPortPair {
        &self.host_port_pair
    }
}
