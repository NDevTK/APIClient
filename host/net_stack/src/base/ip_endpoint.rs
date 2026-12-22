//! Chromium net/base/ip_endpoint.h at 159.0.8154.112: an IP address and a port, as a connected socket's peer.

use super::ip_address::IpAddress;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct IpEndPoint {
    address: IpAddress,
    port: u16,
    /// The IPv6 scope, set only for a link-local address.
    scope_id: Option<u32>,
}

impl IpEndPoint {
    pub fn new(address: IpAddress, port: u16) -> Self {
        Self {
            address,
            port,
            scope_id: None,
        }
    }

    /// IPEndPoint(address, port, scope_id).
    pub fn with_scope_id(address: IpAddress, port: u16, scope_id: Option<u32>) -> Self {
        Self {
            address,
            port,
            scope_id,
        }
    }

    /// FromSockAddr over a sockaddr_in6: the scope is kept only for a link-local address and a nonzero scope.
    pub fn from_sockaddr_in6(address: [u8; 16], port: u16, sin6_scope_id: u32) -> Self {
        let mut endpoint = Self::new(IpAddress::from_bytes(&address), port);
        if endpoint.is_ipv6_link_local() && sin6_scope_id != 0 {
            endpoint.scope_id = Some(sin6_scope_id);
        }
        endpoint
    }

    /// scope_id.
    pub fn scope_id(&self) -> Option<u32> {
        self.scope_id
    }

    /// IsIPv6LinkLocal: an IPv6 address in fe80::/10 that is not IPv4-mapped.
    pub fn is_ipv6_link_local(&self) -> bool {
        self.address.is_valid()
            && self.address.is_ipv6()
            && !self.address.is_ipv4_mapped_ipv6()
            && self.address.is_link_local()
    }

    pub fn address(&self) -> &IpAddress {
        &self.address
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}
