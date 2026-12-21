//! The system resolver as Chromium 155.0.8059.84 calls it: net/dns/host_resolver_system_task.cc's
//! SystemHostResolverCall over net/dns/address_info.cc's AddressInfo. Chrome on Linux makes this call outside its
//! sandboxed network service (SystemDnsResolver, in the browser process), as the zone makes it here.
//!
//! DnsReloaderMaybeReload is not ported: glibc since 2.26 reloads a changed resolv.conf in getaddrinfo itself.
//! On Windows the call is ws2_32's getaddrinfo after EnsureWinsockInit (net/base/winsock_init.cc), as Chrome's.

use std::ffi::{CStr, CString};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use apiclient_net_stack::base::address_family::AddressFamily;
use apiclient_net_stack::base::net_errors::{
    ERR_NAME_NOT_RESOLVED, ERR_NAME_RESOLUTION_FAILED, NetError, OK,
};

/// HostResolverFlags, those SystemHostResolverCall reads on Linux.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostResolverFlags {
    /// HOST_RESOLVER_CANONNAME: ask for the canonical name.
    pub canonname: bool,
    /// HOST_RESOLVER_DEFAULT_FAMILY_SET_DUE_TO_NO_IPV6: IPv4 was chosen because IPv6 looked unreachable.
    pub default_family_set_due_to_no_ipv6: bool,
    /// HOST_RESOLVER_LOOPBACK_ONLY: the machine has only loopback addresses.
    pub loopback_only: bool,
}

/// AddressInfo: getaddrinfo's list, which it owns and frees.
pub struct AddressInfo {
    ai: *mut sys::AddrInfo,
}

impl Drop for AddressInfo {
    fn drop(&mut self) {
        // SAFETY: `ai` is the non-null list getaddrinfo returned, freed once here.
        unsafe { sys::freeaddrinfo(self.ai) };
    }
}

/// AddressInfo::Get's answer: the list, or the net error and getaddrinfo's own code.
pub struct AddressInfoAndResult {
    pub info: Option<AddressInfo>,
    pub error: NetError,
    pub os_error: i32,
}

impl AddressInfo {
    /// AddressInfo::Get: getaddrinfo of `host` under `hints`. A name that does not exist (EAI_NONAME, EAI_NODATA)
    /// is ERR_NAME_NOT_RESOLVED; any other failure, such as EAI_AGAIN with no network, is
    /// ERR_NAME_RESOLUTION_FAILED, reported apart.
    pub fn get(host: &str, hints: &sys::AddrInfo) -> AddressInfoAndResult {
        let failed = |error, os_error| AddressInfoAndResult {
            info: None,
            error,
            os_error,
        };
        // getaddrinfo reads a C string; a name holding NUL names no host (its EAI_NONAME).
        let Ok(name) = CString::new(host) else {
            return failed(ERR_NAME_NOT_RESOLVED, sys::EAI_NONAME);
        };
        let mut ai: *mut sys::AddrInfo = std::ptr::null_mut();
        // SAFETY: `name` is NUL-terminated, `hints` is a valid addrinfo the call only reads, and `ai` is written
        // only on success, with a list freed by AddressInfo's drop.
        let os_error =
            unsafe { sys::getaddrinfo(name.as_ptr().cast(), std::ptr::null(), hints, &mut ai) };
        if os_error != 0 {
            let error = if os_error != sys::EAI_NONAME && os_error != sys::EAI_NODATA {
                ERR_NAME_RESOLUTION_FAILED
            } else {
                ERR_NAME_NOT_RESOLVED
            };
            return failed(error, os_error);
        }
        assert!(!ai.is_null(), "a getaddrinfo that succeeded returns a list");
        AddressInfoAndResult {
            info: Some(AddressInfo { ai }),
            error: OK,
            os_error: 0,
        }
    }

    /// The list's entries, in getaddrinfo's order.
    fn entries(&self) -> impl Iterator<Item = &sys::AddrInfo> {
        // SAFETY: each node of the list getaddrinfo returned lives until the list is freed with `self`.
        std::iter::successors(Some(unsafe { &*self.ai }), |ai| unsafe {
            ai.ai_next.as_ref()
        })
    }

    /// GetCanonicalName: the first entry's ai_canonname, present when AI_CANONNAME was asked.
    pub fn get_canonical_name(&self) -> Option<String> {
        // SAFETY: the list lives with `self`, and a non-null ai_canonname is a NUL-terminated string in it.
        let first = unsafe { &*self.ai };
        (!first.ai_canonname.is_null()).then(|| {
            // SAFETY: as above.
            unsafe { CStr::from_ptr(first.ai_canonname.cast_const().cast()) }
                .to_string_lossy()
                .into_owned()
        })
    }

    /// IsAllLocalhostOfOneFamily: every entry is a loopback address, and all are IPv4 or all are IPv6.
    pub fn is_all_localhost_of_one_family(&self) -> bool {
        let (mut saw_v4_localhost, mut saw_v6_localhost) = (false, false);
        for ai in self.entries() {
            match ip_end_point(ai).map(|a| a.ip()) {
                Some(IpAddr::V4(a)) if a.octets()[0] == 127 => saw_v4_localhost = true,
                Some(IpAddr::V6(a)) if a.is_loopback() => saw_v6_localhost = true,
                _ => return false,
            }
        }
        saw_v4_localhost != saw_v6_localhost
    }

    /// CreateAddressList: each IPv4 and IPv6 entry's address, port 0, in order; other families are skipped.
    pub fn create_address_list(&self) -> Vec<SocketAddr> {
        self.entries().filter_map(ip_end_point).collect()
    }
}

/// IPEndPoint::FromSockAddr over an entry's address; None for a family other than AF_INET and AF_INET6.
fn ip_end_point(ai: &sys::AddrInfo) -> Option<SocketAddr> {
    let len = sys::addrlen(ai);
    match ai.ai_family {
        sys::AF_INET if len >= std::mem::size_of::<sys::SockaddrIn>() => {
            // SAFETY: an AF_INET entry's ai_addr points at a sockaddr_in of the length checked above.
            let (addr, port) = sys::v4(unsafe { &*(ai.ai_addr as *const sys::SockaddrIn) });
            Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(addr)), port))
        }
        sys::AF_INET6 if len >= std::mem::size_of::<sys::SockaddrIn6>() => {
            // SAFETY: an AF_INET6 entry's ai_addr points at a sockaddr_in6 of the length checked above.
            let (addr, port) = sys::v6(unsafe { &*(ai.ai_addr as *const sys::SockaddrIn6) });
            Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(addr)), port))
        }
        _ => None,
    }
}

/// SystemHostResolverCall: the addresses of `host`, or the net error with getaddrinfo's code. AI_ADDRCONFIG
/// spares an AAAA query on a machine with no IPv6 address, except on a loopback-only machine, where Linux would
/// find nothing; a restricted answer of loopback addresses of one family is asked again unrestricted.
pub fn system_host_resolver_call(
    host: &str,
    address_family: AddressFamily,
    flags: HostResolverFlags,
) -> Result<Vec<SocketAddr>, (NetError, i32)> {
    #[cfg(windows)]
    sys::ensure_winsock_init();
    // SAFETY: addrinfo is plain data, for which all zeroes is the empty hints getaddrinfo documents.
    let mut hints: sys::AddrInfo = unsafe { std::mem::zeroed() };
    hints.ai_family = match address_family {
        AddressFamily::Unspecified => sys::AF_UNSPEC,
        AddressFamily::Ipv4 => sys::AF_INET,
        AddressFamily::Ipv6 => sys::AF_INET6,
    };
    hints.ai_flags = sys::AI_ADDRCONFIG;
    if flags.loopback_only {
        hints.ai_flags &= !sys::AI_ADDRCONFIG;
    }
    if flags.canonname {
        hints.ai_flags |= sys::AI_CANONNAME;
    }
    // Only stream sockets' entries, so no address repeats.
    hints.ai_socktype = sys::SOCK_STREAM;

    let mut r = AddressInfo::get(host, &hints);
    let restricted = hints.ai_family != sys::AF_UNSPEC || hints.ai_flags & sys::AI_ADDRCONFIG != 0;
    if restricted
        && r.info
            .as_ref()
            .is_some_and(AddressInfo::is_all_localhost_of_one_family)
    {
        let mut should_retry = false;
        if flags.default_family_set_due_to_no_ipv6 {
            hints.ai_family = sys::AF_UNSPEC;
            should_retry = true;
        }
        if hints.ai_flags & sys::AI_ADDRCONFIG != 0 {
            hints.ai_flags &= !sys::AI_ADDRCONFIG;
            should_retry = true;
        }
        if should_retry {
            r = AddressInfo::get(host, &hints);
        }
    }
    match r.info {
        Some(info) => Ok(info.create_address_list()),
        None => Err((r.error, r.os_error)),
    }
}

/// getaddrinfo and its types, as this OS declares them.
///
/// Named residual. Not covered: resolution of the zone's own on Linux. This arm calls glibc's getaddrinfo, a
/// library standing in for behaviour the zone must reproduce in its own code. Next diff: the hosts file
/// (ParseHosts) and the stack's DNS client asked in the order nsswitch.conf's hosts line names them
/// (NsswitchReader), with mdns4_minimal, myhostname and resolve built where Chrome's fallback reaches them on a
/// real configuration, landing with DnsTransaction so there is a client to ask. Its absence shows as a fallback
/// lookup whose queries, hosts-file reading and address order are glibc's rather than the zone's.
#[cfg(unix)]
mod sys {
    pub use libc::{
        AF_INET, AF_INET6, AF_UNSPEC, AI_ADDRCONFIG, AI_CANONNAME, EAI_NODATA, EAI_NONAME,
        SOCK_STREAM, addrinfo as AddrInfo, freeaddrinfo, getaddrinfo, sockaddr_in as SockaddrIn,
        sockaddr_in6 as SockaddrIn6,
    };
    #[cfg(test)]
    pub use libc::{AF_UNIX, EAI_FAMILY};

    /// An entry's ai_addrlen, a socklen_t.
    pub fn addrlen(ai: &AddrInfo) -> usize {
        usize::try_from(ai.ai_addrlen).expect("a sockaddr's length fits usize")
    }

    /// An IPv4 entry's address and port, in host order.
    pub fn v4(a: &SockaddrIn) -> (u32, u16) {
        (u32::from_be(a.sin_addr.s_addr), u16::from_be(a.sin_port))
    }

    /// An IPv6 entry's address and port, the port in host order.
    pub fn v6(a: &SockaddrIn6) -> ([u8; 16], u16) {
        (a.sin6_addr.s6_addr, u16::from_be(a.sin6_port))
    }
}

/// ws2_32's getaddrinfo and its types. windows-sys exports no EAI_ name, so they are WS2tcpip.h's as
/// microsoft/win32metadata's generation/WinSDK/RecompiledIdlHeaders/um/WS2tcpip.h states them (fetched from its
/// main branch on 2026-12-20; the SDK 10.0.16299.0 header reads the same): EAI_NONAME is WSAHOST_NOT_FOUND,
/// EAI_NODATA is EAI_NONAME, and EAI_FAMILY is WSAEAFNOSUPPORT.
#[cfg(windows)]
mod sys {
    use windows_sys::Win32::Networking::WinSock;
    pub use windows_sys::Win32::Networking::WinSock::{
        ADDRINFOA as AddrInfo, SOCKADDR_IN as SockaddrIn, SOCKADDR_IN6 as SockaddrIn6,
        freeaddrinfo, getaddrinfo,
    };

    pub const AF_INET: i32 = WinSock::AF_INET as i32;
    pub const AF_INET6: i32 = WinSock::AF_INET6 as i32;
    pub const AF_UNSPEC: i32 = WinSock::AF_UNSPEC as i32;
    pub const AI_ADDRCONFIG: i32 = WinSock::AI_ADDRCONFIG as i32;
    pub const AI_CANONNAME: i32 = WinSock::AI_CANONNAME as i32;
    pub const SOCK_STREAM: i32 = WinSock::SOCK_STREAM;
    pub const EAI_NONAME: i32 = WinSock::WSAHOST_NOT_FOUND;
    pub const EAI_NODATA: i32 = EAI_NONAME;
    #[cfg(test)]
    pub const AF_UNIX: i32 = WinSock::AF_UNIX as i32;
    #[cfg(test)]
    pub const EAI_FAMILY: i32 = WinSock::WSAEAFNOSUPPORT;

    /// An entry's ai_addrlen, a size_t on Windows.
    pub fn addrlen(ai: &AddrInfo) -> usize {
        ai.ai_addrlen
    }

    /// An IPv4 entry's address and port, in host order.
    pub fn v4(a: &SockaddrIn) -> (u32, u16) {
        // SAFETY: every variant of IN_ADDR's union is the same four bytes.
        (
            u32::from_be(unsafe { a.sin_addr.S_un.S_addr }),
            u16::from_be(a.sin_port),
        )
    }

    /// An IPv6 entry's address and port, the port in host order.
    pub fn v6(a: &SockaddrIn6) -> ([u8; 16], u16) {
        // SAFETY: every variant of IN6_ADDR's union is the same sixteen bytes.
        (unsafe { a.sin6_addr.u.Byte }, u16::from_be(a.sin6_port))
    }

    /// EnsureWinsockInit: Winsock 2.2 started once for the process, which getaddrinfo needs.
    pub fn ensure_winsock_init() {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            // SAFETY: a zeroed WSADATA is valid output storage.
            let mut data: WinSock::WSADATA = unsafe { std::mem::zeroed() };
            // SAFETY: a writable WSADATA.
            let rc = unsafe { WinSock::WSAStartup(0x0202, &mut data) };
            assert!(rc == 0, "WSAStartup failed: Winsock error {rc}");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A numeric host resolves without the network, to itself; `localhost` to loopback addresses.
    #[test]
    fn literals_and_localhost() {
        let got = system_host_resolver_call(
            "127.0.0.1",
            AddressFamily::Unspecified,
            HostResolverFlags::default(),
        );
        assert_eq!(got, Ok(vec!["127.0.0.1:0".parse().unwrap()]));
        let got = system_host_resolver_call(
            "127.0.0.1",
            AddressFamily::Ipv4,
            HostResolverFlags::default(),
        );
        assert_eq!(got, Ok(vec!["127.0.0.1:0".parse().unwrap()]));
        let got = system_host_resolver_call(
            "localhost",
            AddressFamily::Unspecified,
            HostResolverFlags::default(),
        )
        .expect("localhost resolves");
        assert!(
            !got.is_empty() && got.iter().all(|a| a.ip().is_loopback()),
            "{got:?}"
        );
    }

    /// AddressInfo::Get's mapping: a family getaddrinfo refuses (EAI_FAMILY) is ERR_NAME_RESOLUTION_FAILED with
    /// its code; a name holding NUL is ERR_NAME_NOT_RESOLVED.
    #[test]
    fn errors() {
        // AddressInfo::Get's caller starts Winsock (SystemHostResolverCall's EnsureWinsockInit).
        #[cfg(windows)]
        sys::ensure_winsock_init();
        // SAFETY: all zeroes is the empty hints.
        let mut hints: sys::AddrInfo = unsafe { std::mem::zeroed() };
        hints.ai_family = sys::AF_UNIX;
        let r = AddressInfo::get("127.0.0.1", &hints);
        assert!(r.info.is_none());
        assert_eq!(
            (r.error, r.os_error),
            (ERR_NAME_RESOLUTION_FAILED, sys::EAI_FAMILY)
        );
        let r = AddressInfo::get("a\0b", &hints);
        assert_eq!(
            (r.error, r.os_error),
            (ERR_NAME_NOT_RESOLVED, sys::EAI_NONAME)
        );
    }

    /// AI_CANONNAME fills the first entry's canonical name.
    #[test]
    fn canonical_name() {
        // AddressInfo::Get's caller starts Winsock (SystemHostResolverCall's EnsureWinsockInit).
        #[cfg(windows)]
        sys::ensure_winsock_init();
        // SAFETY: all zeroes is the empty hints.
        let mut hints: sys::AddrInfo = unsafe { std::mem::zeroed() };
        hints.ai_flags = sys::AI_CANONNAME;
        hints.ai_socktype = sys::SOCK_STREAM;
        let info = AddressInfo::get("127.0.0.1", &hints)
            .info
            .expect("a literal resolves");
        assert_eq!(info.get_canonical_name().as_deref(), Some("127.0.0.1"));
        assert!(info.is_all_localhost_of_one_family());
    }
}
