//! net/base/address_family.h at 159.0.8154.112: AddressFamily, the family a resolve is restricted to or an address
//! belongs to.

/// AddressFamily.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AddressFamily {
    /// ADDRESS_FAMILY_UNSPECIFIED: AF_UNSPEC.
    Unspecified,
    /// ADDRESS_FAMILY_IPV4: AF_INET.
    Ipv4,
    /// ADDRESS_FAMILY_IPV6: AF_INET6.
    Ipv6,
}
