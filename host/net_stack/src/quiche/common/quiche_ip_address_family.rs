//! quiche/common/quiche_ip_address_family.h at 0b2bc13f: the families an IP address can have. Its .cc's
//! ToPlatformAddressFamily and FromPlatformAddressFamily, which translate to the OS's AF_* integers for socket and
//! inet_ntop calls, are not ported: this crate opens no socket, and QuicheIpAddress formats and parses addresses
//! with its own code.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[allow(non_camel_case_types)]
pub enum IpAddressFamily {
    IP_V4,
    IP_V6,
    IP_UNSPEC,
}
