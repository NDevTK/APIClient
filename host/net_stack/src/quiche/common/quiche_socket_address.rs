//! quiche/common/quiche_socket_address.cc at ac027f30: an IP address and a port. The OS's socket address, a
//! sockaddr_storage in quiche, is std::net::SocketAddr here, as this crate's socket layer receives it. FromSocket
//! and the (sockaddr*, socklen_t) constructor are not ported: the first asks the OS for a socket's name and this
//! crate opens no socket, and the second checks a C buffer's length, which a typed address cannot get wrong.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};

use super::quiche_ip_address::QuicheIpAddress;
use super::quiche_ip_address_family::IpAddressFamily;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuicheSocketAddress {
    host: QuicheIpAddress,
    port: u16,
}

/// HashIP: an IPv4 address's s_addr, or the XOR of an IPv6 address's four 32-bit words, each read as quiche reads
/// it, in host byte order; 0 without an address.
fn hash_ip(ip: &QuicheIpAddress) -> u32 {
    if ip.is_ipv4() {
        return u32::from_ne_bytes(ip.get_ipv4());
    }
    if ip.is_ipv6() {
        return ip
            .get_ipv6()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_ne_bytes([word[0], word[1], word[2], word[3]]))
            .fold(0, |hash, word| hash ^ word);
    }
    0
}

impl QuicheSocketAddress {
    pub fn new(address: QuicheIpAddress, port: u16) -> Self {
        Self {
            host: address,
            port,
        }
    }

    /// The address and port of the OS's socket address `saddr`. The flow label and scope of an IPv6 one are not
    /// kept.
    pub fn from_socket_addr(saddr: &SocketAddr) -> Self {
        match saddr {
            SocketAddr::V4(v4) => {
                Self::new(QuicheIpAddress::from_ipv4(v4.ip().octets()), v4.port())
            }
            SocketAddr::V6(v6) => {
                Self::new(QuicheIpAddress::from_ipv6(v6.ip().octets()), v6.port())
            }
        }
    }

    pub fn is_initialized(&self) -> bool {
        self.host.is_initialized()
    }

    /// The address with its host normalized: an IPv4-mapped IPv6 host becomes IPv4.
    pub fn normalized(&self) -> Self {
        Self::new(self.host.normalized(), self.port)
    }

    pub fn host(&self) -> QuicheIpAddress {
        self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The OS's socket address for this one, with a zero flow label and scope for IPv6; None without an address,
    /// where quiche's sockaddr_storage holds AF_UNSPEC.
    pub fn generic_address(&self) -> Option<SocketAddr> {
        match self.host.address_family() {
            IpAddressFamily::IP_V4 => Some(SocketAddr::V4(SocketAddrV4::new(
                Ipv4Addr::from(self.host.get_ipv4()),
                self.port,
            ))),
            IpAddressFamily::IP_V6 => Some(SocketAddr::V6(SocketAddrV6::new(
                Ipv6Addr::from(self.host.get_ipv6()),
                self.port,
                0,
                0,
            ))),
            IpAddressFamily::IP_UNSPEC => None,
        }
    }

    /// Hash: the host's hash XOR the port in both 16-bit halves.
    pub fn hash(&self) -> u32 {
        let port = u32::from(self.port);
        hash_ip(&self.host) ^ (port | (port << 16))
    }
}

/// QuicheSocketAddressHash, so the address keys a hash map as in quiche.
impl Hash for QuicheSocketAddress {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(QuicheSocketAddress::hash(self));
    }
}

/// ToString: "a.b.c.d:port", "[v6]:port", or nothing without an address.
impl fmt::Display for QuicheSocketAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.host.address_family() {
            IpAddressFamily::IP_V4 => write!(f, "{}:{}", self.host, self.port),
            IpAddressFamily::IP_V6 => write!(f, "[{}]:{}", self.host, self.port),
            IpAddressFamily::IP_UNSPEC => Ok(()),
        }
    }
}
