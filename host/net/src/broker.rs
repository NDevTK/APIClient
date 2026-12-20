//! The zone's side of the socket broker: for a send the zone decided, it resolves the peer the send's
//! connections reach (its proxy, else the URL's host and port) and connects one TCP socket to it, which the
//! client hands the network process (apiclient_sandbox::socket). The network process makes no socket, connect or
//! name lookup of its own, so it reaches only peers the zone connected for its sends.
//!
//! A connection is made on a thread of its own, as Chromium resolves on a worker (HostResolverSystemTask's
//! getaddrinfo) and connects off its IO thread's critical path, so the zone's pump serves every other peer
//! meanwhile; the thread wakes the pump when it is done.
//!
//! Named residual. Not covered: the IPv4 fallback Chromium's TransportConnectJob starts 300 ms into an IPv6
//! attempt (kIPv6FallbackTime), and its host cache; addresses are tried in the resolver's order, one at a time.
//! Next diff: the two families raced as TransportConnectJob races them, and HostCache's entries. Its absence shows
//! as a host whose IPv6 address is unreachable taking that attempt's timeout before its IPv4 connection opens.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use apiclient_net_stack::base::net_errors::{ERR_NAME_NOT_RESOLVED, ERR_TIMED_OUT, NetError};
use apiclient_sandbox::pump::Waker;

use crate::net_errors_posix::map_connect_error;
use crate::protocol::{ConnectCause, NoConnection};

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

/// The addresses the system's resolver answers for `peer` (getaddrinfo), in the order they are tried; a name that
/// did not resolve is ERR_NAME_NOT_RESOLVED (AddressInfo::Get).
///
/// Named residual. Not covered: AddressInfo::Get's ERR_NAME_RESOLUTION_FAILED for a getaddrinfo error other than
/// EAI_NONAME or EAI_NODATA, which std's lookup does not report. Next diff: the zone's lookup as
/// HostResolverSystemTask's getaddrinfo, its error code read. Its absence shows as a resolver failure (EAI_AGAIN
/// with no network) recorded ERR_NAME_NOT_RESOLVED where Chrome's reads ERR_NAME_RESOLUTION_FAILED.
fn lookup(peer: &Peer) -> Result<Vec<SocketAddr>, NoConnection> {
    let not_resolved = |why: String| NoConnection {
        error: ERR_NAME_NOT_RESOLVED,
        why,
    };
    let all: Vec<SocketAddr> = (peer.host.as_str(), peer.port)
        .to_socket_addrs()
        .map_err(|e| not_resolved(format!("{} did not resolve: {e}", peer.host)))?
        .collect();
    if all.is_empty() {
        return Err(not_resolved(format!(
            "{} resolved to no address",
            peer.host
        )));
    }
    Ok(all)
}

/// A connection the zone made for a send: the socket and every address its peer resolved to, so the
/// client asserts the socket reaches one of them.
pub(crate) struct Made {
    pub stream: TcpStream,
    pub resolved: Vec<SocketAddr>,
}

/// One connection being made for a send, for the cause its Connect stated.
pub(crate) struct Connecting {
    pub send: u64,
    pub cause: ConnectCause,
    pub peer: Peer,
    rx: mpsc::Receiver<Result<Made, NoConnection>>,
}

impl Connecting {
    /// Starts connecting `peer` for `send` in `partition` on a thread of its own, which wakes `waker` once done.
    pub fn start(
        resolver: &Resolver,
        partition: &str,
        send: u64,
        cause: ConnectCause,
        peer: Peer,
        waker: Waker,
    ) -> Connecting {
        let (tx, rx) = mpsc::channel();
        let fixed = resolver.fixed(partition, &peer);
        let p = peer.clone();
        std::thread::spawn(move || {
            let addrs = fixed.map_or_else(|| lookup(&p), |a| Ok(vec![a]));
            let made = addrs.and_then(|resolved| connect(&p, resolved));
            // The client may have dropped this connection, its process having ended.
            let _ = tx.send(made);
            waker.wake();
        });
        Connecting {
            send,
            cause,
            peer,
            rx,
        }
    }

    /// The outcome, once made; None while the thread is still connecting.
    pub fn poll(&self) -> Option<Result<Made, NoConnection>> {
        match self.rx.try_recv() {
            Ok(m) => Some(m),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                panic!("a connection's thread ended without answering")
            }
        }
    }

    /// The outcome, waiting for it.
    pub fn wait(&self) -> Result<Made, NoConnection> {
        self.rx
            .recv()
            .expect("a connection's thread answers before it ends")
    }
}

/// Connects to the first of `resolved` that accepts within the connection's timeout. Without one, the error is
/// the last attempt's (TransportConnectSubJob's), through MapConnectError; the timeout running out is
/// ConnectJob::OnTimeout's ERR_TIMED_OUT.
fn connect(peer: &Peer, resolved: Vec<SocketAddr>) -> Result<Made, NoConnection> {
    let end = Instant::now() + CONNECT_TIMEOUT;
    let mut why = Vec::new();
    let mut error: NetError = ERR_TIMED_OUT;
    for a in &resolved {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            error = ERR_TIMED_OUT;
            break;
        }
        match TcpStream::connect_timeout(a, left) {
            Ok(stream) => return Ok(Made { stream, resolved }),
            Err(e) => {
                // connect_timeout's own expiry carries no errno: it is the job's timeout.
                error = e.raw_os_error().map_or(ERR_TIMED_OUT, map_connect_error);
                why.push(format!("{a}: {e}"));
            }
        }
    }
    Err(NoConnection {
        error,
        why: format!(
            "no connection to {}:{} ({})",
            peer.host,
            peer.port,
            why.join("; ")
        ),
    })
}
