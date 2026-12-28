//! The zone's side of the socket broker: for each connect job of a send the zone decided, it resolves the peer the send's
//! connections reach (its proxy, else the URL's host and port) and connects one TCP socket to it, which the
//! client hands the network process (apiclient_sandbox::socket). The network process makes no socket, connect or
//! name lookup of its own, so it reaches only peers the zone connected for its sends.
//!
//! A connection is made on a thread of its own, as Chromium resolves on a worker (HostResolverSystemTask's
//! getaddrinfo) and connects off its IO thread's critical path, so the zone's pump serves every other peer
//! meanwhile, and one that takes long holds no other up; the thread wakes the pump when it is done, and as it knows the addresses.
//!
//! Named residual. Not covered: Chromium's host cache. Next diff: HostCache's entries. Its absence shows as one more
//! lookup of a name for each connection to it.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
#[cfg(unix)]
use std::os::fd::AsFd as _;
#[cfg(windows)]
use std::os::windows::io::AsSocket as _;
use std::sync::mpsc;
use std::time::Duration;

use apiclient_net_stack::base::address_family::AddressFamily;
use apiclient_net_stack::base::net_errors::{ERR_NAME_NOT_RESOLVED, ERR_TIMED_OUT};
use apiclient_sandbox::pump::Waker;

use crate::host_resolver_system_task::{self, HostResolverFlags};
use crate::protocol::NoConnection;
use crate::tcp_connect_job;
use crate::tcp_socket_options::set_default_options_for_client;
#[cfg(unix)]
use apiclient_net_stack::base::net_errors_posix::map_connect_error;
#[cfg(windows)]
use apiclient_net_stack::base::net_errors_win::map_connect_error;

/// TransportConnectJob's timeout for the whole connection (kTransportConnectJobTimeoutInSeconds).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(240);

/// The host and port a send's new connections are made to, as the zone decided them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Peer {
    pub host: String,
    pub port: u16,
}

impl Peer {
    /// The peer of a send to `url` routed through `proxy` (`scheme://host:port`), or to the URL's own
    /// host and port where it goes direct.
    pub fn of(url: &str, proxy: Option<&str>) -> Peer {
        let (host, port) = crate::proxy::host_port(proxy.unwrap_or(url));
        Peer {
            host: host.to_owned(),
            port,
        }
    }
}

/// How names resolve in the zone: the system's resolver, unless a test mapped them.
#[derive(Default)]
pub(crate) struct Resolver {
    /// Chromium's `--host-resolver-rules` `MAP * <address>`: every host resolves to it.
    pub map_all: Option<Ipv4Addr>,
    /// Test endpoints, by partition and peer (`host:port:address` as the test drivers state them).
    pub endpoints: HashMap<(String, Peer), IpAddr>,
}

impl Resolver {
    /// The address `peer` has in `partition` without a lookup: a test's mapping, or an IP literal.
    fn fixed(&self, partition: &str, peer: &Peer) -> Option<SocketAddr> {
        let a = self
            .endpoints
            .get(&(partition.to_owned(), peer.clone()))
            .copied()
            .or(self.map_all.map(IpAddr::V4))
            .or_else(|| {
                let literal = peer.host.trim_start_matches('[').trim_end_matches(']');
                literal.parse::<IpAddr>().ok()
            })?;
        Some(SocketAddr::new(a, peer.port))
    }
}

/// IsLocalHostname (net/base/url_util.cc): a name that is this machine's whatever a resolver says of it, which none is
/// asked for (ResolveLocalHostname, net/dns/host_resolver_manager.cc).
fn is_local_hostname(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    host == "localhost" || host.ends_with(".localhost")
}

/// The addresses `peer`'s host resolves to, in the order they are tried, each with the peer's port: the system
/// resolver's answer (SystemHostResolverCall), or its net error.
///
/// Named residual. Not covered: Chrome's own DNS client (HostResolverManager's DnsTask over DnsTransaction,
/// kAsyncDns, on by default on Linux), which Chrome runs first and leaves for this call only where
/// DnsConfigServiceLinux reads a configuration it does not handle, nor HostResolverManager's IPv6 reachability and
/// loopback-only probes, which set this call's family and flags. Next diff: HostResolverManager's task sequence over
/// dns_client_sockets.rs's transactions (docs/net-stack-design.md §4 step 12, member 4). Its absence shows as a send's name
/// resolved by glibc's queries (A and AAAA) where Chrome's client sends its own, an HTTPS query among them.
fn lookup(peer: &Peer) -> Result<Vec<SocketAddr>, NoConnection> {
    if is_local_hostname(&peer.host) {
        let all = [
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V4(Ipv4Addr::LOCALHOST),
        ];
        return Ok(all.map(|a| SocketAddr::new(a, peer.port)).to_vec());
    }
    let all = host_resolver_system_task::system_host_resolver_call(
        &peer.host,
        AddressFamily::Unspecified,
        HostResolverFlags::default(),
    )
    .map_err(|(error, os_error)| NoConnection {
        error,
        why: format!(
            "{} did not resolve: getaddrinfo answered {os_error}",
            peer.host
        ),
    })?;
    // A connect job given no address fails as a name that did not resolve.
    if all.is_empty() {
        return Err(NoConnection {
            error: ERR_NAME_NOT_RESOLVED,
            why: format!("{} resolved to no address", peer.host),
        });
    }
    Ok(all
        .into_iter()
        .map(|a| SocketAddr::new(a.ip(), peer.port))
        .collect())
}

/// A connection the zone made for a send: the socket and every address its peer resolved to, so the
/// client asserts the socket reaches one of them.
pub(crate) struct Made {
    pub stream: TcpStream,
    pub resolved: Vec<SocketAddr>,
}

/// What the thread of a connection says of it.
pub(crate) enum Step {
    /// It knows the addresses that it connects to (LOAD_STATE_RESOLVING_HOST is over).
    Resolved,
    /// Its last.
    Made(Result<Made, NoConnection>),
}

/// One connection being made for a connect job.
pub(crate) struct Connecting {
    rx: mpsc::Receiver<Step>,
}

impl Connecting {
    /// Starts connecting `peer` in `partition` on a thread of its own, which wakes `waker` at each step.
    pub fn start(resolver: &Resolver, partition: &str, peer: Peer, waker: Waker) -> Connecting {
        let (tx, rx) = mpsc::channel();
        let fixed = resolver.fixed(partition, &peer);
        std::thread::spawn(move || {
            // The client may have dropped this connection, its job or its process having ended.
            let say = |step| {
                let is_wanted = tx.send(step).is_ok();
                waker.wake();
                is_wanted
            };
            let made = match fixed.map_or_else(|| lookup(&peer), |a| Ok(vec![a])) {
                Ok(resolved) if say(Step::Resolved) => connect(&peer, resolved),
                Ok(_) => return,
                Err(no) => Err(no),
            };
            say(Step::Made(made));
        });
        Connecting { rx }
    }

    /// Its next step; None while there is none. None is asked behind the last.
    pub fn poll(&self) -> Option<Step> {
        match self.rx.try_recv() {
            Ok(step) => Some(step),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                panic!("a connection's thread ended without answering")
            }
        }
    }
}

/// Connects to the first of `resolved` that accepts within the connection's timeout, by `tcp_connect_job`. Without
/// one, the error is the last attempt's, through MapConnectError; the timeout running out is ConnectJob::OnTimeout's
/// ERR_TIMED_OUT. The socket carries a client socket's options before anything is written to it.
pub(crate) fn connect(peer: &Peer, resolved: Vec<SocketAddr>) -> Result<Made, NoConnection> {
    // Named residual. Not covered: on macOS, the source port Chromium picks for a publicly routable peer
    // (kTcpPortRandomizationMac, net/socket/ephemeral_port_randomizer_mac.cc), so that no port is reused to one peer
    // within 120 seconds. Next diff: that file ported, with the socket bound before it connects. Its absence shows as
    // macOS's own port choice in a capture of repeated connections to one peer.
    let attempt = TcpStream::connect_timeout;
    let failed = match tcp_connect_job::connect(&resolved, CONNECT_TIMEOUT, attempt) {
        Ok(stream) => {
            #[cfg(unix)]
            set_default_options_for_client(stream.as_fd());
            #[cfg(windows)]
            set_default_options_for_client(stream.as_socket());
            return Ok(Made { stream, resolved });
        }
        Err(failed) => failed,
    };
    // connect_timeout's own expiry carries no errno: it is the job's timeout.
    let last = failed.attempts.last().filter(|_| !failed.is_late);
    let last = last.and_then(|(_, why)| why.raw_os_error());
    let why = failed.attempts.iter().map(|(a, e)| format!("{a}: {e}"));
    Err(NoConnection {
        error: last.map_or(ERR_TIMED_OUT, map_connect_error),
        why: format!(
            "no connection to {}:{} ({})",
            peer.host,
            peer.port,
            why.collect::<Vec<_>>().join("; ")
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    #[test]
    fn the_names_of_this_machine_are_asked_of_nobody() {
        for host in ["localhost", "LOCALHOST.", "a.b.localhost"] {
            let peer = Peer {
                host: host.to_owned(),
                port: 80,
            };
            let all = lookup(&peer).map_err(|no| no.why);
            let own = ["[::1]:80", "127.0.0.1:80"].map(|a| a.parse().expect("an address"));
            assert_eq!(all, Ok(own.to_vec()), "{host}");
        }
        assert!(!is_local_hostname("notlocalhost") && !is_local_hostname("localhost.test"));
    }

    /// Windows asks a port of this machine that nothing listens at three times, half a second apart, before a connection to it is refused.
    #[test]
    fn a_server_at_one_of_its_addresses_is_reached_at_once() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = server.local_addr().expect("it listens");
        let peer = Peer {
            host: "localhost".to_owned(),
            port: at.port(),
        };
        let begun = Instant::now();
        let made = lookup(&peer).and_then(|all| connect(&peer, all));
        let made = made.unwrap_or_else(|no| panic!("{}", no.why));
        assert_eq!(made.stream.peer_addr().expect("it is connected"), at);
        assert!(begun.elapsed() < Duration::from_millis(1000));
    }
}
