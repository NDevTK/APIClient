//! net/dns/public/resolv_reader.cc at 159.0.8154.112: the resolver state's reader, and the nameservers in a
//! state.

use super::res_state::{MAXNS, Nameserver, RES_INIT, ResNinit, ResState};
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;

/// ResolvReader: reads resolv.conf into a resolver state. The zone's implementation reads the machine's files;
/// a test's answers a fixed state.
pub trait ResolvReader {
    /// GetResState, as res_ninit answers it: a state, a failure (Chrome's null), or no answer ever.
    fn get_res_state(&mut self) -> ResNinit;

    /// IsLikelySystemdResolved: the state's only nameserver is 127.0.0.53:53, the address systemd-resolved
    /// listens on. A read that never returns makes this never return.
    fn is_likely_systemd_resolved(&mut self) -> Option<bool> {
        match self.get_res_state() {
            ResNinit::NeverReturns => None,
            ResNinit::Failed => Some(false),
            ResNinit::Initialized(res) => Some(get_nameservers(&res).is_some_and(|nameservers| {
                nameservers.len() == 1
                    && nameservers[0]
                        == IpEndPoint::new(IpAddress::from_bytes(&[127, 0, 0, 53]), 53)
            })),
        }
    }
}

/// GetNameservers: the state's nameservers as endpoints, None where the state is not initialized. An IPv4
/// nameserver is in nsaddr_list and an IPv6 one in _u._ext.nsaddrs, merged by index; the type holds each slot as
/// exactly one, so Chrome's arm for a slot holding neither cannot arise.
pub fn get_nameservers(res: &ResState) -> Option<Vec<IpEndPoint>> {
    if res.options & RES_INIT == 0 {
        return None;
    }
    debug_assert!(
        res.nameservers.len() <= MAXNS,
        "nscount {} exceeds MAXNS",
        res.nameservers.len()
    );
    Some(
        res.nameservers
            .iter()
            .map(|nameserver| match *nameserver {
                Nameserver::V4 { address, port } => {
                    IpEndPoint::new(IpAddress::from_bytes(&address), port)
                }
                Nameserver::V6 {
                    address,
                    port,
                    scope_id,
                } => IpEndPoint::from_sockaddr_in6(address, port, scope_id),
            })
            .collect(),
    )
}

/// This port's own: the reader over res_ninit's state, end to end.
#[cfg(test)]
mod tests {
    use super::super::res_state::{ResInitInput, ResolvConf, res_ninit};
    use super::*;

    struct FileReader(&'static [u8]);

    impl ResolvReader for FileReader {
        fn get_res_state(&mut self) -> ResNinit {
            res_ninit(&ResInitInput {
                resolv_conf: ResolvConf::Contents(self.0),
                localdomain: None,
                res_options: None,
                hostname: b"vm",
                if_nametoindex: &|name: &[u8]| u32::from(name == b"eth0") * 2,
            })
        }
    }

    #[test]
    fn systemd_resolved_is_its_stub_alone() {
        let mut reader = FileReader(b"nameserver 127.0.0.53\noptions edns0 trust-ad\nsearch .\n");
        assert_eq!(reader.is_likely_systemd_resolved(), Some(true));
        let mut reader = FileReader(b"nameserver 127.0.0.53\nnameserver 1.1.1.1\n");
        assert_eq!(reader.is_likely_systemd_resolved(), Some(false));
        let mut reader = FileReader(b"sortlist a\r\n");
        assert_eq!(reader.is_likely_systemd_resolved(), None);
    }

    #[test]
    fn scope_is_kept_for_link_local_only() {
        let ResNinit::Initialized(res) = FileReader(
            b"nameserver fe80::1%eth0\nnameserver ff02::1%eth0\nnameserver 2001:db8::1%7\n",
        )
        .get_res_state() else {
            panic!("an initialized state");
        };
        let nameservers = get_nameservers(&res).expect("an initialized state");
        let scopes: Vec<Option<u32>> = nameservers.iter().map(IpEndPoint::scope_id).collect();
        assert_eq!(scopes, [Some(2), None, None]);
        assert!(nameservers.iter().all(|nameserver| nameserver.port() == 53));
    }
}
