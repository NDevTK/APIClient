//! Chromium net/base/ip_endpoint.h at 155.0.8059.84: an IP address and a port, as a connected socket's peer.

use super::ip_address::IpAddress;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct IpEndPoint {
    address: IpAddress,
    port: u16,
}

impl IpEndPoint {
    pub fn new(address: IpAddress, port: u16) -> Self {
        Self { address, port }
    }

    pub fn address(&self) -> &IpAddress {
        &self.address
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}
