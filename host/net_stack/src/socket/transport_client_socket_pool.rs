//! Chromium net/socket/transport_client_socket_pool.cc at 159.0.8154.112 for the network process: each group's
//! idle connections, its six-socket limit (client_socket_pool_manager.cc's g_max_sockets_per_group), and the
//! requests waiting for one. A group is ClientSocketPool::GroupId's destination and privacy mode, the Send's
//! partition as its network anonymization key, and its proxy chain. A new connection is the zone's (broker.rs,
//! one Connect at a time), over which the connect job runs a SOCKS5 proxy's and an https group's handshakes. A
//! stream is HttpBasicStream, or SpdyHttpStream on the HTTP/2 session of a connection that negotiated h2
//! (net_stack's spdy/spdy_session_pool.rs), as HttpStreamFactory::Job chooses. Each connection's pump watcher
//! (net_stack's socket/tcp_client_socket.rs) reports its readiness here, which reaches its user through the TLS
//! layer if any.
//!
//! Named residual. Not covered: late binding (a connection the zone made for one request serves that request,
//! where Chrome's goes to the group's first), request priority (pending requests are served in arrival order),
//! and the pool-wide limits (256 sockets, 128 per proxy chain). Next diff: the pending requests ordered by the
//! RequestPriority the Send carries. Absence shows as a high-priority request waiting behind earlier low-priority
//! ones of its group, where Chrome's would not.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::TcpStream;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::network_handle::INVALID_NETWORK_HANDLE;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::request_priority::RequestPriority;
use crate::base::session_usage::SessionUsage;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Clock, Time, TimeDelta, TimeTicks};
use crate::base::timer::OneShotTimer;
use crate::base::weak_ptr::WeakPtr;
use crate::dns::public::secure_dns_policy::SecureDnsPolicy;
use crate::from_here;
use crate::http::http_basic_stream::HttpBasicStream;
use crate::http::http_network_transaction::{
    HttpNetworkTransaction, HttpStreamFactory, HttpStreamRequest,
};
use crate::http::http_proxy_client_socket::HttpProxyClientSocket;
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_stream::HttpStream;
use crate::socket::socket_tag::SocketTag;
use crate::socket::socks5_client_socket::Socks5ClientSocket;
use crate::socket::ssl_client_socket_impl::{
    Completions, ConnectionInputs, SslClientContext, SslClientSocketImpl,
};
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use crate::spdy::spdy_http_stream::SpdyHttpStream;
use crate::spdy::spdy_session::SpdySession;
use crate::spdy::spdy_session_key::SpdySessionKey;
use crate::ssl::ssl_config::{NextProto, SslConfig};
use crate::ssl::ssl_info::SslInfo;

use crate::ssl::ssl_session::SslSession;
use crate::ssl::ssl_session_asn1::{ssl_session_from_bytes, ssl_session_to_bytes};

use crate::base::message_loop::MessagePumpForIo;
use crate::socket::tcp_client_socket::TcpClientSocket;
use crate::socket::tcp_socket::TcpSocket;
use crate::spdy::spdy_session_pool::SpdySessionPool;

pub type Socket = Box<dyn StreamSocket>;
pub type Stream = HttpBasicStream<Socket>;

/// g_max_sockets_per_group for the normal pool.
const K_MAX_SOCKETS_PER_GROUP: usize = 6;
/// ClientSocketPool::used_idle_socket_timeout.
const K_USED_IDLE_SOCKET_TIMEOUT: Duration = Duration::from_secs(300);
/// ClientSocketPoolManager::unused_idle_socket_timeout (kPreconnectIntervalSec).
const K_UNUSED_IDLE_SOCKET_TIMEOUT: Duration = Duration::from_secs(60);
/// http_proxy_connect_job.cc's kHttpProxyConnectJobTunnelTimeout on desktop: the time DoHttpProxyConnect's
/// ResetTimer allows the CONNECT exchange.
const K_HTTP_PROXY_CONNECT_JOB_TUNNEL_TIMEOUT: TimeDelta = TimeDelta::from_seconds(30);
/// ssl_connect_job.cc's kSSLHandshakeTimeout: the time SSLConnectJob allows the TLS handshake, its timer's only
/// run (DoSSLConnect's ResetTimer).
const K_SSL_HANDSHAKE_TIMEOUT: TimeDelta = TimeDelta::from_seconds(30);

/// Why a send asks a new connection, which for a tunnel through an HTTP proxy decides the zone's controller
/// (HttpProxyConnectJob holds one per job).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectCause {
    /// A connect job's first connection: the send's first, or SSLConnectJob's after ResetStateForRestart, whose
    /// new HttpProxyConnectJob makes a new controller.
    Job,
    /// DoRestartWithAuthComplete's reconnect within the job, the kept connection unable to carry the next round
    /// (ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH): the controller is kept as it is.
    AuthReconnect,
    /// DoRestartWithAuthComplete's one retry after the connection closed under the credentials: the controller
    /// runs OnConnectionClosed first.
    AuthReconnectAfterClose,
}

/// Why the zone made no connection for a send: the net error its connect reported, as Chrome's
/// TransportConnectJob would (MapConnectError, or ERR_NAME_NOT_RESOLVED for a name that did not resolve), and the
/// zone's account of it for the send's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoConnection {
    pub error: i32,
    pub why: String,
}

/// A connection the zone made for a send: `socket` (on the protocol, the hand-off's bytes), what its TLS carries,
/// and for a tunnel through an HTTP proxy the `Proxy-Authorization` value its first CONNECT carries, which the
/// zone computed for that one CONNECT (HttpProxyClientSocket's DoGenerateAuthToken, the zone's half).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed<S> {
    pub socket: S,
    pub tls: Tls,
    pub proxy_authorization: Option<Vec<u8>>,
}

impl<S> Handed<S> {
    /// The same connection, its socket mapped by `f`.
    pub fn map<T>(self, f: impl FnOnce(S) -> T) -> Handed<T> {
        Handed {
            socket: f(self.socket),
            tls: self.tls,
            proxy_authorization: self.proxy_authorization,
        }
    }
}

/// What a handed connection carries for its TLS (docs/net-stack-design.md §3). While a TLS connection lives the
/// process states each session it makes (Sessions), and then its end once (Released), after which the zone drops
/// what it kept for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tls {
    /// A cleartext send's connection: the zone keeps nothing for it.
    Cleartext,
    /// A TLS send's connection, numbered `connection`, offered `session` (SSL_SESSION_to_bytes) when the zone's
    /// cache holds one for its key. The zone keeps the connection's key until it is Released.
    Offer {
        connection: u64,
        session: Option<Vec<u8>>,
    },
}

/// What the pool states to the zone, which the network process sends it as the protocol's messages of the same
/// names, in the order stated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PoolNotice {
    /// Sessions (SSL_SESSION_to_bytes) the TLS connection numbered `connection` made since it last stated any.
    Sessions {
        connection: u64,
        sessions: Vec<Vec<u8>>,
    },
    /// The TLS connection numbered `connection` is gone: it states no more sessions.
    Released { connection: u64 },
    /// Send `id`'s CONNECT met a 407: `head` is the response's head after SanitizeProxyAuth, in
    /// HttpResponseHeaders' raw form. The tunnel's connection is kept until the zone answers.
    ProxyAuthChallenge { id: u64, head: Vec<u8> },
}

/// The clock HttpStreamParser stamps request and response times with.
pub struct SystemClock {
    start: Instant,
}

impl Clock for SystemClock {
    fn now(&mut self) -> Time {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970");
        Time::from_milliseconds_since_unix_epoch(
            i64::try_from(since.as_millis()).expect("milliseconds since 1970 fit an i64"),
        )
    }

    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(
            i64::try_from(self.start.elapsed().as_micros()).expect("a process's uptime fits"),
        )
    }
}

/// ClientSocketPool::GroupId as the network process keys it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GroupId {
    /// The request's scheme, host and port.
    pub destination: (String, String, u16),
    pub privacy_mode: PrivacyMode,
    /// The Send's partition, the network anonymization key's top-frame site.
    pub partition: String,
    pub proxy_chain: ProxyChain,
}

/// The TLS socket a stream holds, shared with the loop's entry for its connection, which forwards the
/// transport's readiness to it and runs its posted tasks (ssl_client_socket_impl.rs's Completions).
struct SslSocket(Rc<RefCell<SslClientSocketImpl>>);

impl StreamSocket for SslSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        self.0.borrow_mut().read_if_ready(buf)
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        self.0.borrow_mut().write(buf)
    }

    fn disconnect(&mut self) {
        self.0.borrow_mut().disconnect();
    }

    fn is_connected(&self) -> bool {
        self.0.borrow().is_connected()
    }

    fn is_connected_and_idle(&self) -> bool {
        self.0.borrow().is_connected_and_idle()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        StreamSocket::get_peer_address(&*self.0.borrow())
    }

    fn was_ever_used(&self) -> bool {
        self.0.borrow().was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        self.0.borrow().get_ssl_info()
    }

    fn confirm_handshake(&mut self) -> NetError {
        self.0.borrow_mut().confirm_handshake()
    }

    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        self.0.borrow().negotiated_protocol()
    }

    fn get_peer_application_settings(&self) -> Option<Vec<u8>> {
        self.0.borrow().get_peer_application_settings()
    }
}

/// A connection the loop waits on: the zone's socket, and the TLS layer over it for an https group.
#[derive(Clone)]
struct Connection {
    transport: Rc<TcpSocket>,
    tls: Option<Rc<RefCell<SslClientSocketImpl>>>,
    /// What the zone keeps for a TLS connection, from the Connected that handed it.
    record: Option<Rc<ZoneRecord>>,
}

/// A TLS connection's numbered record in the zone (protocol.rs's Tls::Offer): the session the zone offered it
/// until its TLS layer takes it, then that layer, whose new sessions go to the zone (SSLClientSocketImpl's
/// NewSessionCallback). Dropped with the connection's last holder, it states the sessions still held, then the
/// connection's end.
struct ZoneRecord {
    connection: u64,
    offered: RefCell<Option<SslSession>>,
    tls: RefCell<Option<Rc<RefCell<SslClientSocketImpl>>>>,
    to_zone: Rc<RefCell<VecDeque<PoolNotice>>>,
}

impl ZoneRecord {
    /// The sessions the TLS layer made since the last flush, stated to the zone.
    fn flush(&self) {
        let Some(tls) = self.tls.borrow().clone() else {
            return;
        };
        let sessions = tls
            .try_borrow_mut()
            .expect("a connection's sessions are taken outside its TLS layer's calls")
            .take_new_sessions();
        if !sessions.is_empty() {
            self.to_zone.borrow_mut().push_back(PoolNotice::Sessions {
                connection: self.connection,
                sessions: sessions.iter().map(ssl_session_to_bytes).collect(),
            });
        }
    }
}

impl Drop for ZoneRecord {
    fn drop(&mut self) {
        self.flush();
        self.to_zone.borrow_mut().push_back(PoolNotice::Released {
            connection: self.connection,
        });
    }
}

impl Connection {
    fn is(&self, transport: &Rc<TcpSocket>) -> bool {
        Rc::ptr_eq(&self.transport, transport)
    }
}

struct IdleSocket {
    socket: Socket,
    connection: Connection,
    start_time: Instant,
}

impl IdleSocket {
    /// IdleSocket::IsUsable: a used socket must be connected with nothing unread; an unused one connected.
    fn is_usable(&self) -> bool {
        if self.socket.was_ever_used() {
            self.socket.is_connected_and_idle()
        } else {
            self.socket.is_connected()
        }
    }
}

/// A request waiting for a stream.
struct Request {
    send: u64,
    group: GroupId,
    request_info: Rc<HttpRequestInfo>,
    delegate: Weak<HttpNetworkTransaction>,
    /// The transaction dropped its HttpStreamRequest.
    cancelled: Rc<Cell<bool>>,
    /// The zone was asked, or is to be asked, a connection for this request.
    connecting: Cell<bool>,
    /// SSLConnectJob's disable_legacy_crypto_with_fallback_: a TLS handshake that fails as a legacy server would
    /// is retried once, on a new connection.
    tls_fallback: Cell<bool>,
    /// HttpProxyConnectJob's has_restarted_: a tunnel whose connection closed under RestartWithAuth was retried
    /// once, on a new connection.
    tunnel_restarted: Cell<bool>,
    /// Why the request's next Connect is asked, which the zone's controller follows.
    connect_cause: Cell<ConnectCause>,
    /// The request took an HTTP/2 session while the zone was making its connection, which is closed on arrival
    /// (Job::OnSpdySessionAvailable's ResetAndCloseSocket).
    connect_cancelled: Cell<bool>,
    /// The Job's negotiated_protocol_, which its HttpStreamRequest states.
    negotiated_protocol: Rc<Cell<Option<NextProto>>>,
}

#[derive(Default)]
struct Group {
    idle: Vec<IdleSocket>,
    /// Sockets handed out to streams.
    active: usize,
    /// Connections asked of the zone or in their SOCKS5 or TLS handshake.
    connecting: usize,
    pending: VecDeque<Rc<Request>>,
}

impl Group {
    fn has_available_socket_slot(&self) -> bool {
        self.active + self.connecting + self.idle.len() < K_MAX_SOCKETS_PER_GROUP
    }
}

/// What a connection the loop waits on is for.
#[derive(Clone)]
enum Owner {
    Stream(Weak<Stream>),
    /// The HTTP/2 session over the connection's TLS socket.
    Session(WeakPtr<SpdySession>),
    Socks(Rc<Request>, Rc<RefCell<Socks5ClientSocket>>),
    /// HttpProxyConnectJob's CONNECT exchange through an HTTP proxy, for this request, under its timer, in the
    /// round its result goes to.
    Tunnel(
        Rc<Request>,
        Rc<RefCell<HttpProxyClientSocket>>,
        Rc<OneShotTimer>,
        TunnelRound,
    ),
    /// A tunnel whose CONNECT met a 407, kept with no timer until the zone answers its challenge
    /// (OnAuthChallenge's ResetTimer(TimeDelta()) while the person may be asked).
    TunnelAuth(Rc<Request>, Rc<RefCell<HttpProxyClientSocket>>),
    /// The connection's TLS handshake, for this request, and ConnectJob's timer over it, which the entry's drop
    /// stops.
    Ssl(Rc<Request>, Rc<OneShotTimer>),
}

/// Which of HttpProxyConnectJob's states a CONNECT exchange's result reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TunnelRound {
    /// STATE_HTTP_PROXY_CONNECT_COMPLETE: the connection's first CONNECT.
    Connect,
    /// STATE_RESTART_WITH_AUTH_COMPLETE: RestartWithAuth's CONNECT on the kept connection.
    Restart,
}

struct Live {
    connection: Connection,
    owner: Owner,
}

/// What the pool hands a transaction, once no borrow of the pool is held.
enum Outcome {
    Ready(Rc<Request>, Rc<dyn HttpStream>),
    Failed(Rc<Request>, NetError),
    /// The request's tunnel met a 407 no identity answers: its sanitized head is the transaction's response
    /// (OnNeedsProxyAuth after CancelAuth).
    NeedsProxyAuth(Rc<Request>, Box<HttpResponseInfo>),
}

pub struct Pool {
    this: Weak<Pool>,
    groups: RefCell<HashMap<GroupId, Group>>,
    /// Requests whose connection the zone is to be asked for, in order.
    connect_queue: RefCell<VecDeque<Rc<Request>>>,
    /// The request whose Connect is out.
    asked: RefCell<Option<Rc<Request>>>,
    live: RefCell<Vec<Live>>,
    outcomes: RefCell<VecDeque<Outcome>>,
    /// Why the zone made no connection for a send, for its answer.
    refusals: RefCell<HashMap<u64, String>>,
    /// Sends whose tunnel's challenge is with the zone while its request no longer waits on it, so the zone's
    /// answer finds nothing to restart.
    abandoned_challenges: RefCell<HashSet<u64>>,
    clock_start: Instant,
    /// The loop's pump, which each connection's watchers register on.
    pump: Rc<MessagePumpForIo>,
    /// The loop's task runner, which runs the connect jobs' timers.
    task_runner: Rc<SingleThreadTaskRunner>,
    /// The HTTP/2 sessions over this pool's connections.
    spdy_session_pool: SpdySessionPool,
    ssl_client_context: Rc<SslClientContext>,
    /// What each TLS connection reads from its environment.
    connection_inputs: Box<dyn Fn() -> ConnectionInputs>,
    /// The Sessions and Released messages the connections' records stated, for the loop to send.
    to_zone: Rc<RefCell<VecDeque<PoolNotice>>>,
}

/// HttpStreamRequest: cancelled when the transaction drops it.
struct PoolRequest {
    cancelled: Rc<Cell<bool>>,
    negotiated_protocol: Rc<Cell<Option<NextProto>>>,
}

impl HttpStreamRequest for PoolRequest {
    fn negotiated_protocol(&self) -> Option<NextProto> {
        self.negotiated_protocol.get()
    }
}

impl Drop for PoolRequest {
    fn drop(&mut self) {
        self.cancelled.set(true);
    }
}

/// The stream factory of one send: the pool, with the send the zone names a Connect by and its group.
pub struct SendStreamFactory {
    pub pool: Rc<Pool>,
    pub send: u64,
    pub group: GroupId,
}

impl HttpStreamFactory for SendStreamFactory {
    fn request_stream(
        &self,
        request_info: &Rc<HttpRequestInfo>,
        _priority: RequestPriority,
        delegate: Weak<HttpNetworkTransaction>,
        _enable_ip_based_pooling: bool,
        _enable_alternative_services: bool,
    ) -> Box<dyn HttpStreamRequest> {
        let cancelled = Rc::new(Cell::new(false));
        let negotiated_protocol = Rc::new(Cell::new(None));
        self.pool.request_socket(Rc::new(Request {
            send: self.send,
            group: self.group.clone(),
            request_info: request_info.clone(),
            delegate,
            cancelled: cancelled.clone(),
            connecting: Cell::new(false),
            tls_fallback: Cell::new(true),
            tunnel_restarted: Cell::new(false),
            connect_cause: Cell::new(ConnectCause::Job),
            connect_cancelled: Cell::new(false),
            negotiated_protocol: negotiated_protocol.clone(),
        }));
        Box::new(PoolRequest {
            cancelled,
            negotiated_protocol,
        })
    }
}

impl Pool {
    /// A pool whose connections are watched on `pump`, whose timers run on `task_runner`, and whose TLS
    /// connections share `ssl_client_context`, each reading `connection_inputs`.
    pub fn new(
        pump: Rc<MessagePumpForIo>,
        task_runner: Rc<SingleThreadTaskRunner>,
        ssl_client_context: Rc<SslClientContext>,
        connection_inputs: Box<dyn Fn() -> ConnectionInputs>,
    ) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            groups: RefCell::default(),
            connect_queue: RefCell::default(),
            asked: RefCell::default(),
            live: RefCell::default(),
            outcomes: RefCell::default(),
            refusals: RefCell::default(),
            abandoned_challenges: RefCell::default(),
            clock_start: Instant::now(),
            pump,
            spdy_session_pool: SpdySessionPool::new(task_runner.clone()),
            task_runner,
            ssl_client_context,
            connection_inputs,
            to_zone: Rc::default(),
        })
    }

    /// RequestSocket: timed-out idle sockets go first; the request then waits for `run`, which never answers
    /// within this call.
    fn request_socket(&self, request: Rc<Request>) {
        self.cleanup_idle_sockets();
        self.groups
            .borrow_mut()
            .entry(request.group.clone())
            .or_default()
            .pending
            .push_back(request);
    }

    /// CleanupIdleSockets(false): each idle socket past its timeout, or no longer usable, is closed.
    fn cleanup_idle_sockets(&self) {
        let now = Instant::now();
        for group in self.groups.borrow_mut().values_mut() {
            group.idle.retain_mut(|idle| {
                let timeout = if idle.socket.was_ever_used() {
                    K_USED_IDLE_SOCKET_TIMEOUT
                } else {
                    K_UNUSED_IDLE_SOCKET_TIMEOUT
                };
                let keep = now - idle.start_time < timeout && idle.is_usable();
                if !keep {
                    idle.socket.disconnect();
                }
                keep
            });
        }
    }

    /// Why the zone made no connection for `send`, once it refused one.
    pub fn take_refusal(&self, send: u64) -> Option<String> {
        self.refusals.borrow_mut().remove(&send)
    }

    /// Whether the pool may still state something of `send` to the zone: its request waits, its connect job runs on though
    /// it was cancelled, or its tunnel's challenge is with the zone.
    pub fn holds(&self, send: u64) -> bool {
        self.asked.borrow().as_ref().is_some_and(|r| r.send == send)
            || self.abandoned_challenges.borrow().contains(&send)
            || self
                .groups
                .borrow()
                .values()
                .any(|g| g.pending.iter().any(|r| r.send == send))
    }

    /// The send whose Connect is to be asked of the zone now, and why: one at a time, the zone answering each
    /// before the next.
    pub fn next_connect(&self) -> Option<(u64, ConnectCause)> {
        let mut asked = self.asked.borrow_mut();
        if asked.is_some() {
            return None;
        }
        let request = self.connect_queue.borrow_mut().pop_front()?;
        let next = (
            request.send,
            request.connect_cause.replace(ConnectCause::Job),
        );
        *asked = Some(request);
        Some(next)
    }

    /// What the pool states to the zone, in the order the connections and tunnels stated it.
    pub fn take_notices(&self) -> Vec<PoolNotice> {
        self.to_zone.borrow_mut().drain(..).collect()
    }

    /// The zone's answer to the Connect for `send`: the connected socket with what its TLS carries and a tunnel's
    /// first `Proxy-Authorization`, or why there is none: its connect's net error, which a proxy's connect job
    /// reports as ERR_PROXY_CONNECTION_FAILED (HttpProxyConnectJob's and SOCKSConnectJob's
    /// DoTransportConnectComplete for the chain's first proxy).
    pub fn on_connected(&self, send: u64, socket: Result<Handed<TcpStream>, NoConnection>) {
        let request = self
            .asked
            .borrow_mut()
            .take()
            .expect("a Connected answers the Connect that is out");
        assert_eq!(
            request.send, send,
            "the zone answered a connection for send {send} where send {} asked one",
            request.send
        );
        if request.connect_cancelled.get() {
            // The request took an HTTP/2 session meanwhile: the connection closes as it arrives, and a TLS one's
            // record states its end to the zone.
            if let Ok(Handed {
                tls: Tls::Offer { connection, .. },
                ..
            }) = socket
            {
                self.to_zone
                    .borrow_mut()
                    .push_back(PoolNotice::Released { connection });
            }
            return;
        }
        let pool = self.this.clone();
        let on_ready = Box::new(move |t: &Rc<TcpSocket>, write, read| {
            if let Some(pool) = pool.upgrade() {
                pool.on_ready(t, write, read);
            }
        });
        let proxy = &request.group.proxy_chain;
        let tunnels = !proxy.is_direct()
            && proxy.is_get_to_proxy_allowed()
            && request.group.destination.0 == "https";
        let proxy_authorization = match &socket {
            Ok(handed) => handed.proxy_authorization.clone(),
            Err(_) => None,
        };
        assert!(
            tunnels || proxy_authorization.is_none(),
            "the zone computed a Proxy-Authorization for send {send}'s connection, which carries no CONNECT"
        );
        let (socket, record) = match socket {
            Ok(Handed {
                socket: stream,
                tls:
                    Tls::Offer {
                        connection,
                        session,
                    },
                ..
            }) => {
                // The zone's bytes, which this codebase computed: a session that does not decode is a broken
                // contract.
                let offered = session.map(|b| {
                    ssl_session_from_bytes(&b).expect("the zone offers a session that decodes")
                });
                let record = Rc::new(ZoneRecord {
                    connection,
                    offered: RefCell::new(offered),
                    tls: RefCell::new(None),
                    to_zone: self.to_zone.clone(),
                });
                (Ok(stream), Some(record))
            }
            Ok(Handed {
                socket: stream,
                tls: Tls::Cleartext,
                ..
            }) => (Ok(stream), None),
            Err(no) => (Err(no), None),
        };
        if socket.is_ok() {
            assert_eq!(
                record.is_some(),
                request.group.destination.0 == "https",
                "the zone offers a TLS session exactly to an https send's connection"
            );
        }
        let transport = match socket {
            Ok(stream) => TcpSocket::new(stream, &self.pump, on_ready),
            Err(no) => {
                assert!(
                    no.error < 0 && no.error != ERR_IO_PENDING,
                    "the zone answered send {send}'s connection with {}, which is no error",
                    no.error
                );
                self.refusals.borrow_mut().insert(send, no.why);
                Err(no.error)
            }
        };
        let transport = match transport {
            Ok(t) => t,
            Err(error) => {
                let error = if proxy.is_direct() {
                    error
                } else {
                    ERR_PROXY_CONNECTION_FAILED
                };
                self.connect_job_failed(request, error);
                return;
            }
        };
        let socket: Socket = Box::new(TcpClientSocket(transport.clone()));
        if !proxy.is_direct() && !proxy.is_get_to_proxy_allowed() {
            // SOCKSConnectJob: the SOCKS5 handshake to the destination over the proxy's connection.
            let socks = Rc::new(RefCell::new(Socks5ClientSocket::new(
                socket,
                &HostPortPair::new(
                    destination_host(&request.group),
                    request.group.destination.2,
                ),
            )));
            let rv = socks.borrow_mut().connect();
            if rv == ERR_IO_PENDING {
                self.live.borrow_mut().push(Live {
                    connection: Connection {
                        transport,
                        tls: None,
                        record,
                    },
                    owner: Owner::Socks(request, socks),
                });
                return;
            }
            self.on_socks_connected(request, socks, transport, record, rv);
            return;
        }
        if tunnels {
            // HttpProxyConnectJob's DoHttpProxyConnect: the CONNECT tunnel to the destination, the User-Agent
            // the profile sends, which is the request's own, and the first round's field the zone computed.
            let user_agent = request
                .request_info
                .extra_headers
                .get_header(b"User-Agent")
                .unwrap_or_default();
            let tunnel = Rc::new(RefCell::new(HttpProxyClientSocket::new(
                socket,
                user_agent,
                &HostPortPair::new(
                    destination_host(&request.group),
                    request.group.destination.2,
                ),
                Box::new(SystemClock {
                    start: self.clock_start,
                }),
            )));
            let rv = tunnel.borrow_mut().connect(proxy_authorization.as_deref());
            if rv == ERR_IO_PENDING {
                let timer = self
                    .start_connect_job_timer(&transport, K_HTTP_PROXY_CONNECT_JOB_TUNNEL_TIMEOUT);
                self.live.borrow_mut().push(Live {
                    connection: Connection {
                        transport,
                        tls: None,
                        record,
                    },
                    owner: Owner::Tunnel(request, tunnel, timer, TunnelRound::Connect),
                });
                return;
            }
            self.on_tunnel_connected(request, tunnel, transport, record, rv);
            return;
        }
        self.on_nested_connected(request, socket, transport, record);
    }

    /// DoHttpProxyConnectComplete, then SSLConnectJob's DoTunnelConnectComplete: a standing tunnel goes on to
    /// TLS; a 407 parks the tunnel and states its sanitized head to the zone (OnAuthChallenge), whose controller
    /// answers it (`restart_with_auth`, `proxy_auth_failed`); another error fails the request.
    fn on_tunnel_connected(
        &self,
        request: Rc<Request>,
        tunnel: Rc<RefCell<HttpProxyClientSocket>>,
        transport: Rc<TcpSocket>,
        record: Option<Rc<ZoneRecord>>,
        rv: NetError,
    ) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&transport));
        if rv == ERR_PROXY_AUTH_REQUESTED {
            let head = tunnel
                .borrow()
                .get_connect_response_info()
                .and_then(|r| r.headers.as_ref().map(|h| h.raw_headers().to_vec()))
                .expect("a 407 the tunnel answered ERR_PROXY_AUTH_REQUESTED for has its head");
            self.to_zone
                .borrow_mut()
                .push_back(PoolNotice::ProxyAuthChallenge {
                    id: request.send,
                    head,
                });
            self.live.borrow_mut().push(Live {
                connection: Connection {
                    transport,
                    tls: None,
                    record,
                },
                owner: Owner::TunnelAuth(request, tunnel),
            });
            return;
        }
        if rv != OK {
            self.connect_job_failed(request, rv);
            return;
        }
        let tunnel = Rc::try_unwrap(tunnel)
            .unwrap_or_else(|_| panic!("a finished tunnel's socket is held once"))
            .into_inner();
        self.on_nested_connected(request, Box::new(tunnel), transport, record);
    }

    /// The parked tunnel of `send`'s challenge, taken out of the live connections; None where its request no
    /// longer waits on it.
    fn take_challenged(
        &self,
        send: u64,
    ) -> Option<(Rc<Request>, Rc<RefCell<HttpProxyClientSocket>>, Connection)> {
        if self.abandoned_challenges.borrow_mut().remove(&send) {
            return None;
        }
        let mut live = self.live.borrow_mut();
        let index = live
            .iter()
            .position(|l| matches!(&l.owner, Owner::TunnelAuth(r, _) if r.send == send))
            .unwrap_or_else(|| panic!("the zone answered a challenge send {send} did not state"));
        let entry = live.remove(index);
        let Owner::TunnelAuth(request, tunnel) = entry.owner else {
            unreachable!("the position found a parked tunnel")
        };
        Some((request, tunnel, entry.connection))
    }

    /// RestartWithAuthCredentials, then DoRestartWithAuth: the zone's answer to `send`'s challenge, the next
    /// CONNECT on the kept connection carrying `proxy_authorization`, under a new tunnel timer.
    pub fn restart_with_auth(&self, send: u64, proxy_authorization: Option<&[u8]>) {
        let Some((request, tunnel, connection)) = self.take_challenged(send) else {
            return;
        };
        let timer = self.start_connect_job_timer(
            &connection.transport,
            K_HTTP_PROXY_CONNECT_JOB_TUNNEL_TIMEOUT,
        );
        let rv = tunnel.borrow_mut().restart_with_auth(proxy_authorization);
        if rv == ERR_IO_PENDING {
            self.live.borrow_mut().push(Live {
                connection,
                owner: Owner::Tunnel(request, tunnel, timer, TunnelRound::Restart),
            });
            return;
        }
        self.on_restart_with_auth_complete(request, tunnel, connection, rv);
    }

    /// The zone's answer to `send`'s challenge when no round follows: the tunnel fails with `error`, as
    /// DoHttpProxyConnectComplete's result.
    pub fn proxy_auth_failed(&self, send: u64, error: NetError) {
        assert!(
            error < 0 && error != ERR_IO_PENDING,
            "the zone failed send {send}'s tunnel with {error}, which is no error"
        );
        let Some((request, tunnel, _connection)) = self.take_challenged(send) else {
            return;
        };
        tunnel.borrow_mut().disconnect();
        self.connect_job_failed(request, error);
    }

    /// CancelAuth, the zone's answer to `send`'s challenge when no identity answers it: the tunnel's sanitized
    /// 407 is handed to the transaction as its response (OnNeedsProxyAuth), whose body is never read, and the
    /// tunnel closes.
    pub fn cancel_auth(&self, send: u64) {
        let Some((request, tunnel, _connection)) = self.take_challenged(send) else {
            return;
        };
        let response = tunnel
            .borrow()
            .get_connect_response_info()
            .map(|r| Box::new(r.clone()))
            .expect("a challenged tunnel holds its 407");
        tunnel.borrow_mut().disconnect();
        self.group_mut(&request.group, |g| g.connecting -= 1);
        self.outcomes
            .borrow_mut()
            .push_back(Outcome::NeedsProxyAuth(request, response));
    }

    /// DoRestartWithAuthComplete: a connection that cannot carry the next round, or that closed once after the
    /// credentials were sent (the proxy may have timed out while the person chose them), is replaced by a new one
    /// the zone is asked for; any other result is the round's, as DoHttpProxyConnectComplete reads it.
    fn on_restart_with_auth_complete(
        &self,
        request: Rc<Request>,
        tunnel: Rc<RefCell<HttpProxyClientSocket>>,
        connection: Connection,
        rv: NetError,
    ) {
        assert_ne!(rv, ERR_IO_PENDING, "a completed restart has its result");
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&connection.transport));
        let mut result = rv;
        if result == OK && !tunnel.borrow().is_connected() {
            result = ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH;
        }
        let mut reconnect = result == ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH;
        let mut cause = ConnectCause::AuthReconnect;
        if !request.tunnel_restarted.get()
            && [
                ERR_CONNECTION_CLOSED,
                ERR_CONNECTION_RESET,
                ERR_CONNECTION_ABORTED,
                ERR_SOCKET_NOT_CONNECTED,
            ]
            .contains(&result)
        {
            reconnect = true;
            request.tunnel_restarted.set(true);
            cause = ConnectCause::AuthReconnectAfterClose;
        }
        if reconnect {
            tunnel.borrow_mut().disconnect();
            request.connect_cause.set(cause);
            self.connect_queue.borrow_mut().push_back(request);
            return;
        }
        self.on_tunnel_connected(
            request,
            tunnel,
            connection.transport,
            connection.record,
            result,
        );
    }

    /// ConnectJob's timer over `transport`'s handshake, which fires ConnectJob::OnTimeout.
    fn start_connect_job_timer(
        &self,
        transport: &Rc<TcpSocket>,
        delay: TimeDelta,
    ) -> Rc<OneShotTimer> {
        let timer = Rc::new(OneShotTimer::new(&self.task_runner));
        let (pool, transport) = (self.this.clone(), Rc::downgrade(transport));
        timer.start(
            from_here!(),
            delay,
            Box::new(move || {
                if let (Some(pool), Some(transport)) = (pool.upgrade(), transport.upgrade()) {
                    pool.on_connect_job_timeout(&transport);
                }
            }),
        );
        timer
    }

    fn on_socks_connected(
        &self,
        request: Rc<Request>,
        socks: Rc<RefCell<Socks5ClientSocket>>,
        transport: Rc<TcpSocket>,
        record: Option<Rc<ZoneRecord>>,
        rv: NetError,
    ) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&transport));
        if rv != OK {
            self.connect_job_failed(request, rv);
            return;
        }
        let socks = Rc::try_unwrap(socks)
            .unwrap_or_else(|_| panic!("a finished handshake's socket is held once"))
            .into_inner();
        self.on_nested_connected(request, Box::new(socks), transport, record);
    }

    /// The transport, or the SOCKS5 tunnel over it, is connected: an https group's connect job goes on to TLS
    /// (ssl_connect_job.cc's DoSSLConnect), under kSSLHandshakeTimeout; any other's is done.
    ///
    fn on_nested_connected(
        &self,
        request: Rc<Request>,
        nested: Socket,
        transport: Rc<TcpSocket>,
        record: Option<Rc<ZoneRecord>>,
    ) {
        let scheme = request.group.destination.0.as_str();
        if scheme != "https" {
            assert_eq!(scheme, "http", "a group's destination is http or https");
            self.connect_job_done(
                request,
                nested,
                Connection {
                    transport,
                    tls: None,
                    record: None,
                },
            );
            return;
        }
        let record = record.expect("an https connection has its record in the zone");
        // Init's lookup is the zone's: the session it found offers here.
        let mut config = SslConfig::https();
        config.session = record.offered.borrow_mut().take();
        // GetCertVerifyFlags of an SSLConfig whose request sets no LOAD_DISABLE_CERT_NETWORK_FETCHES.
        let tls = Rc::new(RefCell::new(SslClientSocketImpl::new(
            &self.ssl_client_context,
            nested,
            destination_host(&request.group),
            config,
            0,
            (self.connection_inputs)(),
        )));
        *record.tls.borrow_mut() = Some(tls.clone());
        let connection = Connection {
            transport,
            tls: Some(tls.clone()),
            record: Some(record),
        };
        let rv = tls.borrow_mut().connect();
        if rv == ERR_IO_PENDING {
            let timer =
                self.start_connect_job_timer(&connection.transport, K_SSL_HANDSHAKE_TIMEOUT);
            self.live.borrow_mut().push(Live {
                connection,
                owner: Owner::Ssl(request, timer),
            });
            return;
        }
        self.on_ssl_connected(request, connection, rv);
    }

    /// ConnectJob::OnTimeout during a TLS handshake or a CONNECT exchange: the job's socket goes and its request
    /// fails with ERR_TIMED_OUT, which no legacy fallback retries (the timer completes the job past
    /// DoSSLConnectComplete).
    fn on_connect_job_timeout(&self, transport: &Rc<TcpSocket>) {
        let entry = {
            let mut live = self.live.borrow_mut();
            let index = live
                .iter()
                .position(|l| l.connection.is(transport))
                .expect("a running connect job timer's connection is live");
            live.remove(index)
        };
        let request = match entry.owner {
            Owner::Ssl(request, _) => {
                entry
                    .connection
                    .tls
                    .expect("a TLS handshake's connection has its TLS layer")
                    .borrow_mut()
                    .disconnect();
                request
            }
            Owner::Tunnel(request, tunnel, ..) => {
                tunnel.borrow_mut().disconnect();
                request
            }
            Owner::Stream(_) | Owner::Session(_) | Owner::Socks(..) | Owner::TunnelAuth(..) => {
                panic!(
                    "a connect job timer's connection is in a TLS handshake or a CONNECT exchange"
                )
            }
        };
        self.connect_job_failed(request, ERR_TIMED_OUT);
    }

    /// DoSSLConnectComplete: the TLS socket serves its request; a failure a legacy server's handshake gives is
    /// retried once on a new connection; any other failure, a certificate error among them, fails the request.
    fn on_ssl_connected(&self, request: Rc<Request>, connection: Connection, rv: NetError) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&connection.transport));
        let tls = connection
            .tls
            .clone()
            .expect("a TLS handshake's connection has its TLS layer");
        if rv != OK {
            tls.borrow_mut().disconnect();
            if request.tls_fallback.get()
                && [
                    ERR_CONNECTION_CLOSED,
                    ERR_CONNECTION_RESET,
                    ERR_SSL_PROTOCOL_ERROR,
                    ERR_SSL_VERSION_OR_CIPHER_MISMATCH,
                ]
                .contains(&rv)
            {
                // ResetStateForRestart, then the transport connect again: the zone is asked a new connection for
                // a new job, whose HttpProxyConnectJob starts with no restart and a new controller.
                request.tls_fallback.set(false);
                request.tunnel_restarted.set(false);
                request.connect_cause.set(ConnectCause::Job);
                self.connect_queue.borrow_mut().push_back(request);
                return;
            }
            self.connect_job_failed(request, rv);
            return;
        }
        self.connect_job_done(request, Box::new(SslSocket(tls)), connection);
    }

    /// OnConnectJobComplete with an error: the request fails with it.
    fn connect_job_failed(&self, request: Rc<Request>, error: NetError) {
        self.group_mut(&request.group, |g| g.connecting -= 1);
        self.outcomes
            .borrow_mut()
            .push_back(Outcome::Failed(request, error));
    }

    /// OnConnectJobComplete: the new socket serves its request, or goes idle when that request was cancelled.
    fn connect_job_done(&self, request: Rc<Request>, socket: Socket, connection: Connection) {
        let mut groups = self.groups.borrow_mut();
        let group = groups
            .get_mut(&request.group)
            .expect("a connecting request's group stands");
        group.connecting -= 1;
        group.pending.retain(|r| !Rc::ptr_eq(r, &request));
        if request.cancelled.get() {
            group.idle.push(IdleSocket {
                socket,
                connection,
                start_time: Instant::now(),
            });
            return;
        }
        group.active += 1;
        drop(groups);
        let outcome =
            match self.create_stream(&request, socket, connection, SocketReuseType::Unused) {
                Ok(stream) => Outcome::Ready(request, stream),
                Err(error) => Outcome::Failed(request, error),
            };
        self.outcomes.borrow_mut().push_back(outcome);
    }

    fn group_mut(&self, group: &GroupId, f: impl FnOnce(&mut Group)) {
        f(self
            .groups
            .borrow_mut()
            .get_mut(group)
            .expect("the group stands while it has a socket or a request"));
    }

    /// HandOutSocket, then Job::DoCreateStream: a stream for `request` over `socket`, whose handle returns it here
    /// (ReleaseSocket). A socket that negotiated h2 carries a new HTTP/2 session, the group's idle sockets closing
    /// for it, unless its key has an available session already, which the stream takes as the socket closes; the
    /// new session's post-insertion checks can fail the request.
    fn create_stream(
        &self,
        request: &Request,
        socket: Socket,
        connection: Connection,
        reuse_type: SocketReuseType,
    ) -> Result<Rc<dyn HttpStream>, NetError> {
        let protocol = socket.get_negotiated_protocol();
        request.negotiated_protocol.set(protocol);
        let pool = self.this.clone();
        let group = request.group.clone();
        let released = connection.clone();
        let mut handle = StreamSocketHandle::from_pool(
            socket,
            reuse_type,
            Box::new(move |socket| {
                if let Some(pool) = pool.upgrade() {
                    pool.release_socket(&group, socket, released);
                }
            }),
        );
        if protocol == Some(NextProto::Http2) {
            let key = spdy_session_key(&request.group);
            if let Some(session) = self.spdy_session_pool.find_available_session(&key) {
                handle
                    .socket_mut()
                    .expect("a handed-out handle holds its socket")
                    .disconnect();
                drop(handle);
                return Ok(SpdyHttpStream::new(&session));
            }
            self.close_idle_sockets_in_group(&request.group);
            let session = self.spdy_session_pool.create_session(&key);
            self.live.borrow_mut().push(Live {
                connection,
                owner: Owner::Session(session.get_weak_ptr()),
            });
            let session = self
                .spdy_session_pool
                .create_available_session_from_socket_handle(session, handle)?;
            return Ok(SpdyHttpStream::new(&session));
        }
        let is_for_get_to_http_proxy = request.group.proxy_chain.is_get_to_proxy_allowed()
            && request.request_info.url.scheme() == "http";
        let stream = HttpBasicStream::new(
            handle,
            is_for_get_to_http_proxy,
            Box::new(SystemClock {
                start: self.clock_start,
            }),
        );
        self.live.borrow_mut().push(Live {
            connection,
            owner: Owner::Stream(Rc::downgrade(&stream)),
        });
        Ok(stream)
    }

    /// CloseIdleSocketsInGroup: every idle socket of `group` closes.
    fn close_idle_sockets_in_group(&self, group: &GroupId) {
        let idle = self
            .groups
            .borrow_mut()
            .get_mut(group)
            .map(|g| std::mem::take(&mut g.idle))
            .unwrap_or_default();
        for mut idle in idle {
            idle.socket.disconnect();
        }
    }

    /// SpdySessionPool::UpdatePendingRequests: each request waiting in a group whose key has an available
    /// session takes a stream on it, and the connect job it started is cancelled (Job::OnSpdySessionAvailable's
    /// ResetAndCloseSocket): a Connect still queued is dropped, one the zone is making is closed on arrival, and
    /// a handshake in progress closes.
    fn serve_from_available_sessions(&self) {
        let mut served = Vec::new();
        for (id, group) in self.groups.borrow_mut().iter_mut() {
            if id.destination.0 != "https" || group.pending.is_empty() {
                continue;
            }
            let Some(session) = self
                .spdy_session_pool
                .find_available_session(&spdy_session_key(id))
            else {
                continue;
            };
            // A cancelled request has no SpdySessionRequest: its connect job runs on, its socket to go idle.
            let (cancelled, waiting) = group.pending.drain(..).partition(|r| r.cancelled.get());
            group.pending = cancelled;
            for request in waiting {
                if request.connecting.get() {
                    group.connecting -= 1;
                }
                served.push((request, session.clone()));
            }
        }
        for (request, session) in served {
            if request.connecting.replace(false) {
                self.cancel_connect_job(&request);
            }
            request.negotiated_protocol.set(Some(NextProto::Http2));
            let stream: Rc<dyn HttpStream> = SpdyHttpStream::new(&session);
            self.outcomes
                .borrow_mut()
                .push_back(Outcome::Ready(request, stream));
        }
    }

    /// The connect job `request` started, wherever it is: queued for the zone, out to the zone, or in its SOCKS5
    /// or TLS handshake.
    fn cancel_connect_job(&self, request: &Rc<Request>) {
        let mut queue = self.connect_queue.borrow_mut();
        if let Some(index) = queue.iter().position(|r| Rc::ptr_eq(r, request)) {
            queue.remove(index);
            return;
        }
        drop(queue);
        if self
            .asked
            .borrow()
            .as_ref()
            .is_some_and(|r| Rc::ptr_eq(r, request))
        {
            request.connect_cancelled.set(true);
            return;
        }
        let entry = {
            let mut live = self.live.borrow_mut();
            let index = live
                .iter()
                .position(|l| match &l.owner {
                    Owner::Socks(r, _)
                    | Owner::Ssl(r, _)
                    | Owner::Tunnel(r, ..)
                    | Owner::TunnelAuth(r, _) => Rc::ptr_eq(r, request),
                    Owner::Stream(_) | Owner::Session(_) => false,
                })
                .expect("a connecting request's job is queued, out to the zone or in a handshake");
            live.remove(index)
        };
        if let Some(tls) = &entry.connection.tls {
            tls.borrow_mut().disconnect();
        }
        match &entry.owner {
            Owner::Tunnel(_, tunnel, ..) => tunnel.borrow_mut().disconnect(),
            Owner::TunnelAuth(_, tunnel) => {
                tunnel.borrow_mut().disconnect();
                self.abandoned_challenges.borrow_mut().insert(request.send);
            }
            Owner::Socks(..) | Owner::Ssl(..) | Owner::Stream(_) | Owner::Session(_) => {}
        }
    }

    /// ReleaseSocket: a socket connected with nothing unread goes idle; any other closes.
    fn release_socket(&self, group: &GroupId, mut socket: Socket, connection: Connection) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&connection.transport));
        let mut groups = self.groups.borrow_mut();
        let g = groups
            .get_mut(group)
            .expect("a handed-out socket's group stands");
        assert!(g.active > 0, "a released socket was handed out");
        g.active -= 1;
        if socket.is_connected_and_idle() {
            g.idle.push(IdleSocket {
                socket,
                connection,
                start_time: Instant::now(),
            });
        } else {
            socket.disconnect();
        }
    }

    /// AssignIdleSocketToRequest: the newest used idle socket, else the oldest unused one; unusable ones close.
    fn assign_idle_socket(group: &mut Group) -> Option<(IdleSocket, SocketReuseType)> {
        group.idle.retain_mut(|idle| {
            let usable = idle.is_usable();
            if !usable {
                idle.socket.disconnect();
            }
            usable
        });
        let index = group
            .idle
            .iter()
            .rposition(|idle| idle.socket.was_ever_used())
            .or((!group.idle.is_empty()).then_some(0))?;
        let idle = group.idle.remove(index);
        let reuse_type = if idle.socket.was_ever_used() {
            SocketReuseType::ReusedIdle
        } else {
            SocketReuseType::UnusedIdle
        };
        Some((idle, reuse_type))
    }

    /// Serves what can be served: each group's waiting requests take idle sockets or are queued for a
    /// connection within the group's limit, and every stream or failure is handed to its transaction. Whether
    /// anything was handed over, after which the caller runs this again.
    pub fn run(&self) -> bool {
        self.serve_from_available_sessions();
        let mut assigned = Vec::new();
        for group in self.groups.borrow_mut().values_mut() {
            group
                .pending
                .retain(|r| !(r.cancelled.get() && !r.connecting.get()));
            let waiting: Vec<Rc<Request>> = group
                .pending
                .iter()
                .filter(|r| !r.connecting.get())
                .cloned()
                .collect();
            for request in waiting {
                if let Some((idle, reuse_type)) = Self::assign_idle_socket(group) {
                    group.pending.retain(|r| !Rc::ptr_eq(r, &request));
                    group.active += 1;
                    assigned.push((request, idle, reuse_type));
                } else if group.has_available_socket_slot() {
                    request.connecting.set(true);
                    group.connecting += 1;
                    self.connect_queue.borrow_mut().push_back(request);
                } else {
                    break;
                }
            }
        }
        for (request, idle, reuse_type) in assigned {
            let outcome =
                match self.create_stream(&request, idle.socket, idle.connection, reuse_type) {
                    Ok(stream) => Outcome::Ready(request, stream),
                    Err(error) => Outcome::Failed(request, error),
                };
            self.outcomes.borrow_mut().push_back(outcome);
        }
        let mut progressed = self.run_posted_tasks();
        self.flush_records();
        loop {
            let outcome = self.outcomes.borrow_mut().pop_front();
            let Some(outcome) = outcome else {
                return progressed;
            };
            progressed = true;
            match outcome {
                Outcome::Ready(request, stream) => match request.delegate.upgrade() {
                    Some(t) if !request.cancelled.get() => {
                        t.on_stream_ready(request.group.proxy_chain.clone(), stream)
                    }
                    // The stream's handle returns its socket to the group as it drops.
                    _ => drop(stream),
                },
                Outcome::Failed(request, error) => {
                    self.group_mut(&request.group, |g| {
                        g.pending.retain(|r| !Rc::ptr_eq(r, &request))
                    });
                    if let (Some(t), false) = (request.delegate.upgrade(), request.cancelled.get())
                    {
                        t.on_stream_failed(error, request.group.proxy_chain.clone());
                    }
                }
                Outcome::NeedsProxyAuth(request, response) => {
                    self.group_mut(&request.group, |g| {
                        g.pending.retain(|r| !Rc::ptr_eq(r, &request))
                    });
                    if let (Some(t), false) = (request.delegate.upgrade(), request.cancelled.get())
                    {
                        t.on_needs_proxy_auth(*response, request.group.proxy_chain.clone());
                    }
                }
            }
        }
    }

    /// Each live or idle TLS connection's new sessions, stated to the zone.
    fn flush_records(&self) {
        let mut records: Vec<Rc<ZoneRecord>> = self
            .live
            .borrow()
            .iter()
            .filter_map(|l| l.connection.record.clone())
            .collect();
        for group in self.groups.borrow().values() {
            records.extend(
                group
                    .idle
                    .iter()
                    .filter_map(|i| i.connection.record.clone()),
            );
        }
        for record in records {
            record.flush();
        }
    }

    /// The tasks each TLS socket posted (its peek, its adapter's read readiness), run in its owner's turn, as
    /// Chrome's task runner would after the posting call returned. Whether any ran.
    fn run_posted_tasks(&self) -> bool {
        let posted: Vec<(Connection, Owner)> = self
            .live
            .borrow()
            .iter()
            .filter(|l| {
                l.connection
                    .tls
                    .as_ref()
                    .is_some_and(|t| t.borrow().has_posted_tasks())
            })
            .map(|l| (l.connection.clone(), l.owner.clone()))
            .collect();
        let ran = !posted.is_empty();
        for (connection, owner) in posted {
            let tls = connection.tls.clone().expect("filtered on its TLS layer");
            let completions = tls.borrow_mut().run_posted_tasks();
            self.complete_tls(connection, owner, completions);
        }
        ran
    }

    /// `transport`'s watcher saw a kept write end with `write` or a waiting read become possible (`read`): the
    /// operation that waited continues, through the connection's TLS layer where it has one. An idle TLS
    /// connection's layer still takes its transport's readiness, for the peek it posted after its handshake.
    fn on_ready(&self, transport: &Rc<TcpSocket>, write: Option<NetError>, read: bool) {
        let found = {
            let live = self.live.borrow();
            live.iter()
                .find(|l| l.connection.is(transport))
                .map(|l| (l.connection.clone(), l.owner.clone()))
        };
        let Some((connection, owner)) = found else {
            let idle = self
                .groups
                .borrow()
                .values()
                .flat_map(|g| &g.idle)
                .find(|i| i.connection.is(transport))
                .map(|i| i.connection.tls.clone())
                .expect("a watched connection is live or idle");
            if let Some(tls) = idle {
                let mut completions = Completions::default();
                if let Some(rv) = write {
                    completions = tls.borrow_mut().on_transport_write_complete(rv);
                }
                if read {
                    completions = tls.borrow_mut().on_transport_read_ready(OK);
                }
                assert_eq!(
                    completions,
                    Completions::default(),
                    "an idle socket has no operation of its owner's"
                );
            }
            return;
        };
        if let Some(tls) = connection.tls.clone() {
            // The borrow ends before any completion runs, since the stream reads and writes through it.
            let mut completions = Completions::default();
            if let Some(rv) = write {
                completions = tls.borrow_mut().on_transport_write_complete(rv);
            }
            if read {
                let c = tls.borrow_mut().on_transport_read_ready(OK);
                completions.connect = completions.connect.or(c.connect);
                completions.read = completions.read.or(c.read);
                completions.write = completions.write.or(c.write);
            }
            self.complete_tls(connection, owner, completions);
            return;
        }
        match owner {
            Owner::Stream(stream) => {
                let Some(stream) = stream.upgrade() else {
                    return;
                };
                if let Some(rv) = write {
                    stream.on_io_complete(rv);
                }
                if read {
                    stream.on_read_ready(OK);
                }
            }
            Owner::Session(_) => unreachable!("an HTTP/2 session runs over a TLS layer"),
            Owner::Socks(request, socks) => {
                let mut done = None;
                if let Some(rv) = write {
                    done = socks.borrow_mut().on_transport_write_complete(rv);
                }
                if done.is_none() && read {
                    done = socks.borrow_mut().on_transport_read_ready(OK);
                }
                if let Some(rv) = done {
                    self.on_socks_connected(
                        request,
                        socks,
                        transport.clone(),
                        connection.record,
                        rv,
                    );
                }
            }
            Owner::Tunnel(request, tunnel, _timer, round) => {
                let mut done = None;
                if let Some(rv) = write {
                    done = tunnel.borrow_mut().on_transport_write_complete(rv);
                }
                if done.is_none() && read {
                    done = tunnel.borrow_mut().on_transport_read_ready(OK);
                }
                match (done, round) {
                    (None, _) => {}
                    (Some(rv), TunnelRound::Connect) => self.on_tunnel_connected(
                        request,
                        tunnel,
                        transport.clone(),
                        connection.record,
                        rv,
                    ),
                    (Some(rv), TunnelRound::Restart) => {
                        self.on_restart_with_auth_complete(request, tunnel, connection, rv)
                    }
                }
            }
            Owner::TunnelAuth(..) => {
                unreachable!("a tunnel waiting on the zone's answer has no read or write out")
            }
            Owner::Ssl(..) => unreachable!("a TLS handshake's connection has its TLS layer"),
        }
    }

    /// A TLS socket's completed operations, run in Chrome's order: its Connect's callback for the handshake's
    /// connect job, or its ReadIfReady's then its Write's for the stream that holds it.
    fn complete_tls(&self, connection: Connection, owner: Owner, completions: Completions) {
        match owner {
            Owner::Ssl(request, _timer) => {
                assert!(
                    completions.read.is_none() && completions.write.is_none(),
                    "a socket in its handshake has no read or write of its owner's"
                );
                if let Some(rv) = completions.connect {
                    self.on_ssl_connected(request, connection, rv);
                }
            }
            Owner::Stream(stream) => {
                assert!(
                    completions.connect.is_none(),
                    "a stream's socket finished its handshake before it was handed out"
                );
                let Some(stream) = stream.upgrade() else {
                    return;
                };
                if let Some(rv) = completions.read {
                    stream.on_read_ready(rv);
                }
                if let Some(rv) = completions.write {
                    stream.on_io_complete(rv);
                }
            }
            Owner::Session(session) => {
                assert!(
                    completions.connect.is_none(),
                    "a session's socket finished its handshake before the session took it"
                );
                // A destroyed session's socket is disconnected; its readiness reaches nothing.
                let Some(session) = session.get() else {
                    return;
                };
                if let Some(rv) = completions.read {
                    session.on_read_ready(rv);
                }
                if let Some(rv) = completions.write {
                    session.on_write_complete(rv);
                }
            }
            Owner::Socks(..) | Owner::Tunnel(..) | Owner::TunnelAuth(..) => {
                unreachable!("a SOCKS5 handshake or a CONNECT exchange runs below the TLS layer")
            }
        }
    }
}

/// The SpdySessionKey of an https group's requests (Job's spdy_session_key_): its destination, privacy mode and
/// proxy chain, with the Send's partition as the network anonymization key.
fn spdy_session_key(group: &GroupId) -> SpdySessionKey {
    SpdySessionKey::new(
        HostPortPair::new(destination_host(group), group.destination.2),
        group.privacy_mode,
        group.proxy_chain.clone(),
        SessionUsage::Destination,
        SocketTag,
        &NetworkAnonymizationKey::create_same_site(&group.partition),
        SecureDnsPolicy::Allow,
        false,
        INVALID_NETWORK_HANDLE,
    )
}

/// The destination's host as a connect job names it: an IPv6 literal without its brackets.
fn destination_host(group: &GroupId) -> &str {
    let host = group.destination.1.as_str();
    host.strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::auth::AuthCredentials;
    use crate::base::rand_util::OsRng;
    use crate::base::scheme_host_port::SchemeHostPort;
    use crate::cert::cert_verify_proc::InstanceParams;
    use crate::cert::x509_util::parse_all_valid_certs;
    use crate::http::http_auth::{Scheme, Target};
    use crate::http::http_auth_cache::HttpAuthCache;
    use crate::http::http_auth_controller::HttpAuthController;
    use crate::http::http_auth_handler_factory::HttpAuthHandlerRegistryFactory;
    use crate::http::http_connection_info::HttpConnectionInfo;
    use crate::http::http_response_headers::HttpResponseHeaders;
    use crate::http::http_response_info::HttpResponseInfo;
    use crate::http::proxy_client_socket::{
        handle_proxy_auth_challenge, proxy_authorization_for_round,
    };
    use crate::quiche::http2::core::recording_headers_handler::RecordingHeadersHandler;
    use crate::quiche::http2::hpack::hpack_decoder_adapter::HpackDecoderAdapter;
    use crate::ssl::ssl_config::TLS1_2_VERSION;
    use crate::test::cert_builder::CertBuilder;
    use crate::test::tls12_server::{ServerKey, Tls12Server, p256_key, record, sealed};
    use crate::url_request::url_request_http_job::UrlRequestHttpJob;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use url::Url;

    /// A task runner on mock time, as TaskEnvironment's MOCK_TIME runs the pool's timers.
    fn mock_time_runner() -> Rc<SingleThreadTaskRunner> {
        SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default())
    }

    fn pool() -> Rc<Pool> {
        Pool::new(
            MessagePumpForIo::new(),
            mock_time_runner(),
            Rc::new(ssl_client_context(&Default::default())),
            Box::new(connection_inputs),
        )
    }

    fn https_request(send: u64) -> Rc<Request> {
        request_for("https", send)
    }

    /// A GET of `scheme`://example.test/ on the scheme's default port, direct.
    fn request_for(scheme: &str, send: u64) -> Rc<Request> {
        let port = if scheme == "https" { 443 } else { 80 };
        Rc::new(Request {
            send,
            group: GroupId {
                destination: (scheme.into(), "example.test".into(), port),
                privacy_mode: PrivacyMode::Disabled,
                partition: "https://example.test".into(),
                proxy_chain: ProxyChain::direct(),
            },
            request_info: Rc::new(HttpRequestInfo {
                url: Url::parse(&format!("{scheme}://example.test/"), None).expect("an address"),
                method: b"GET".to_vec(),
                extra_headers: Default::default(),
                upload_data_stream: None,
                priority_incremental: false,
                privacy_mode: PrivacyMode::Disabled,
            }),
            delegate: Weak::new(),
            cancelled: Rc::new(Cell::new(false)),
            connecting: Cell::new(false),
            tls_fallback: Cell::new(true),
            tunnel_restarted: Cell::new(false),
            connect_cause: Cell::new(ConnectCause::Job),
            connect_cancelled: Cell::new(false),
            negotiated_protocol: Rc::default(),
        })
    }

    /// The zone's connection for `send`: a loopback socket, made non-blocking as the sandbox's hand-off makes
    /// it, handed with `tls`, and the server's end.
    fn connect_with(pool: &Pool, send: u64, tls: Tls) -> std::net::TcpStream {
        connect_with_authorization(pool, send, ConnectCause::Job, tls, None)
    }

    /// connect_with for a Connect asked for `cause`, the connection's first CONNECT carrying
    /// `proxy_authorization` as the zone computed it.
    fn connect_with_authorization(
        pool: &Pool,
        send: u64,
        cause: ConnectCause,
        tls: Tls,
        proxy_authorization: Option<&[u8]>,
    ) -> std::net::TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let client =
            std::net::TcpStream::connect(listener.local_addr().unwrap()).expect("connects");
        client.set_nonblocking(true).expect("non-blocking");
        assert_eq!(pool.next_connect(), Some((send, cause)));
        pool.on_connected(
            send,
            Ok(Handed {
                socket: client,
                tls,
                proxy_authorization: proxy_authorization.map(<[u8]>::to_vec),
            }),
        );
        let server = listener.accept().expect("the client connected").0;
        // A client that never writes what a row waits for fails the row rather than hanging it.
        server
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("a read timeout");
        server
    }

    /// connect_with for an https send's connection the zone offers no session, numbered as its send.
    fn connect(pool: &Pool, send: u64) -> std::net::TcpStream {
        connect_with(
            pool,
            send,
            Tls::Offer {
                connection: send,
                session: None,
            },
        )
    }

    /// The server reads the hello the handshake wrote, answers it with `alert`, and the loop forwards the
    /// readiness; the handshake's outcome is then in the pool.
    fn answer_hello_with_alert(pool: &Pool, mut server: std::net::TcpStream, alert: u8) {
        let mut hello = [0u8; 5];
        server
            .read_exact(&mut hello)
            .expect("the hello's record header");
        assert_eq!(
            hello[0], 22,
            "the client's first record is a handshake record"
        );
        server
            .write_all(&[21, 3, 3, 0, 2, 2, alert])
            .expect("the alert is written");
        dispatch(pool);
    }

    /// One wait of the loop's pump: the server's bytes arrive, and each watcher they reach is told.
    fn dispatch(pool: &Pool) {
        #[cfg(target_os = "linux")]
        let waited = pool.pump.wait_for_epoll_events(None);
        #[cfg(target_os = "macos")]
        let waited = pool.pump.do_internal_work(Some(
            &crate::base::message_loop::message_pump::NextWorkInfo {
                delayed_run_time: crate::base::message_loop::message_pump::DelayedRunTime::Max,
                recent_now: Instant::now(),
            },
        ));
        #[cfg(windows)]
        let waited = pool
            .pump
            .wait_for_io_completion(windows_sys::Win32::System::Threading::INFINITE);
        assert!(waited, "a connection waits on the server");
    }

    fn take_failure(pool: &Pool) -> Option<NetError> {
        match pool.outcomes.borrow_mut().pop_front() {
            Some(Outcome::Failed(_, e)) => Some(e),
            Some(Outcome::Ready(..)) => panic!("a refused handshake handed out a stream"),
            Some(Outcome::NeedsProxyAuth(..)) => panic!("a refused handshake met a 407"),
            None => None,
        }
    }

    /// SSLConnectJob's legacy-crypto fallback: a handshake_failure alert, which maps to
    /// ERR_SSL_VERSION_OR_CIPHER_MISMATCH, asks the zone a second connection for the same request, and the
    /// second failure fails the request.
    #[test]
    fn tls_fallback_retries_once_on_a_new_connection() {
        let pool = pool();
        pool.request_socket(https_request(1));
        assert!(!pool.run(), "nothing is handed over before a connection");
        let server = connect(&pool, 1);
        answer_hello_with_alert(&pool, server, 40);
        assert_eq!(take_failure(&pool), None, "the first failure is retried");
        let server = connect(&pool, 1);
        answer_hello_with_alert(&pool, server, 40);
        assert_eq!(
            take_failure(&pool),
            Some(ERR_SSL_VERSION_OR_CIPHER_MISMATCH)
        );
        assert_eq!(pool.next_connect().map(|(send, _)| send), None);
        assert!(
            pool.live.borrow().is_empty(),
            "no connection is left waiting"
        );
    }

    /// The zone's refusal of a connection fails the request with its connect's error, http or https; neither has
    /// a TLS record.
    #[test]
    fn refused_connection_fails_the_send() {
        for scheme in ["http", "https"] {
            let pool = pool();
            pool.request_socket(request_for(scheme, 1));
            assert!(!pool.run(), "nothing is handed over before a connection");
            assert_eq!(pool.next_connect().map(|(send, _)| send), Some(1));
            let refused = NoConnection {
                error: ERR_CONNECTION_REFUSED,
                why: "refused".into(),
            };
            pool.on_connected(1, Err(refused));
            assert_eq!(
                take_failure(&pool),
                Some(ERR_CONNECTION_REFUSED),
                "{scheme}"
            );
            assert_eq!(pool.next_connect().map(|(send, _)| send), None);
        }
    }

    /// One TLS record the client wrote: its header and fragment, read from the server's end.
    fn read_record(server: &mut std::net::TcpStream) -> Vec<u8> {
        let mut record = vec![0u8; 5];
        server.read_exact(&mut record).expect("a record header");
        let len = usize::from(u16::from_be_bytes([record[3], record[4]]));
        record.resize(5 + len, 0);
        server
            .read_exact(&mut record[5..])
            .expect("the record's fragment");
        record
    }

    /// The loop's turn once the server wrote: the pump's watchers are told, and the pool serves what it then can.
    fn forward_readable(pool: &Pool) {
        dispatch(pool);
        while pool.run() {}
    }

    /// A GET of `url` with one header, as the loader builds a request without a body.
    fn get(url: &str) -> HttpRequestInfo {
        let mut extra_headers = crate::http::http_request_headers::HttpRequestHeaders::new();
        extra_headers.set_header(b"User-Agent", b"t");
        HttpRequestInfo {
            url: Url::parse(url, None).expect("an address"),
            method: b"GET".to_vec(),
            extra_headers,
            upload_data_stream: None,
            priority_incremental: false,
            privacy_mode: PrivacyMode::Disabled,
        }
    }

    /// The SSLClientContext the network process makes, over `instance_params`.
    fn ssl_client_context(instance_params: &InstanceParams) -> SslClientContext {
        use crate::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
        use crate::cert::crl_set::CrlSet;
        use crate::cert::ev_root_ca_metadata::EvRootCaMetadata;
        use crate::cert::internal::platform_trust_store::PlatformTrustStore;
        use crate::cert::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
        use crate::cert::internal::trust_store_chrome::TrustStoreChrome;
        use crate::cert::multi_log_ct_verifier::MultiLogCtVerifier;
        use crate::components::certificate_transparency::ct_known_logs::get_log_list_timestamp;
        use crate::services::cert_verifier::cert_verifier_service_factory::{
            get_static_ct_log_list, update_ct_log_list,
        };
        use crate::ssl::cipher_suites::has_aes_hardware;
        use crate::ssl::client_hello::Platform;
        use crate::ssl::ssl_config::SslContextConfig;
        let (ct_logs, ct_policy_enforcer) =
            update_ct_log_list(&get_static_ct_log_list(), get_log_list_timestamp());
        SslClientContext {
            config: SslContextConfig::chrome(),
            platform: Platform {
                aes_hardware: has_aes_hardware(),
            },
            cert_verifier: Rc::new(CertVerifyProcBuiltin::new(
                CrlSet::builtin_crl_set(),
                Box::new(MultiLogCtVerifier::new(&ct_logs)),
                Rc::new(ct_policy_enforcer),
                create_ssl_system_trust_store_chrome_root(
                    TrustStoreChrome::new(),
                    PlatformTrustStore::empty(),
                ),
                instance_params,
                EvRootCaMetadata::compiled(),
            )),
        }
    }

    /// The OS's random source and the system clock, as the network process reads them.
    fn connection_inputs() -> ConnectionInputs {
        let since_epoch = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("the clock is after 1970")
        };
        ConnectionInputs {
            rng: Box::new(OsRng),
            current_time: Box::new(move || since_epoch().as_secs()),
            verify_time: Time::from_milliseconds_since_unix_epoch(
                i64::try_from(since_epoch().as_millis())
                    .expect("milliseconds since 1970 fit an i64"),
            ),
            network_time: None,
        }
    }

    /// A pool whose context trusts `root`, if any, as an additional anchor, and a send of GET
    /// https://example.test/a through it.
    fn tls_pool(root: Option<Arc<[u8]>>) -> Rc<Pool> {
        let params = InstanceParams {
            additional_trust_anchors: parse_all_valid_certs(&Vec::from_iter(root)),
            ..Default::default()
        };
        Pool::new(
            MessagePumpForIo::new(),
            mock_time_runner(),
            Rc::new(ssl_client_context(&params)),
            Box::new(connection_inputs),
        )
    }

    fn start_get(pool: &Rc<Pool>, id: u64) -> UrlRequestHttpJob {
        start_get_url(pool, id, "https://example.test/a")
    }

    fn start_get_url(pool: &Rc<Pool>, id: u64, url: &str) -> UrlRequestHttpJob {
        UrlRequestHttpJob::start(
            pool,
            id,
            "https://example.test",
            get(url),
            RequestPriority::Medium,
            ProxyChain::direct(),
        )
    }

    /// URLRequestHttpJobTest.NonCompliantHosts: a host no DNS name can be fails its job at once and asks the pool
    /// for nothing; compliant names and IP literals wait for a stream.
    #[test]
    fn non_compliant_hosts() {
        let label63 = "a".repeat(63);
        let pool = tls_pool(None);
        for (id, (host, expect_rejected)) in [
            ("a!b.example.test", true),
            ("a$b.test", true),
            ("a..b.test", true),
            ("foo.-bar", true),
            (&format!("{label63}a.example.test"), true),
            (&[label63.as_str(); 4].join("."), true),
            ("valid.example.test", false),
            (&format!("{label63}.test"), false),
            ("under_score.test", false),
            ("trailing-dot.test.", false),
            ("127.0.0.1", false),
            ("[::1]", false),
        ]
        .into_iter()
        .enumerate()
        {
            for scheme in ["http", "https"] {
                let job = start_get_url(&pool, id as u64 + 1, &format!("{scheme}://{host}/"));
                let expected = expect_rejected.then_some(Err(ERR_INVALID_URL));
                assert_eq!(job.take_answer(), expected, "{scheme}://{host}/");
            }
        }
    }

    /// A leaf for example.test under an intermediate and a root, valid now, the leaf's key the test server's.
    fn example_test_chain() -> [Arc<[u8]>; 3] {
        let (leaf, intermediate, root) =
            CertBuilder::create_simple_chain3(connection_inputs().verify_time);
        leaf.set_key(p256_key());
        leaf.set_subject_alt_name("example.test");
        [
            leaf.get_cert_buffer(),
            intermediate.get_cert_buffer(),
            root.get_cert_buffer(),
        ]
    }

    /// The ServerHello extensions of the test server: ALPN http/1.1 and extended_master_secret.
    const ALPN_HTTP11: &[u8] = b"\x00\x09\x08http/1.1";

    /// The ServerHello's ALPN extension for h2.
    const ALPN_H2: &[u8] = b"\x00\x03\x02h2";

    /// serve_first_flight with ALPN http/1.1.
    fn serve_first_flight(
        pool: &Pool,
        server: &mut std::net::TcpStream,
        leaf: &[u8],
        intermediate: &[u8],
        ticket: bool,
    ) -> Tls12Server {
        serve_first_flight_with(pool, server, leaf, intermediate, ticket, ALPN_HTTP11)
    }

    /// The test server reads the ClientHello and answers with ECDHE_ECDSA_WITH_AES_128_GCM_SHA256, the ALPN
    /// extension `alpn` and extended_master_secret, and session_ticket when it is to issue a `ticket`, over `leaf`
    /// and `intermediate`; the loop forwards the readiness.
    fn serve_first_flight_with(
        pool: &Pool,
        server: &mut std::net::TcpStream,
        leaf: &[u8],
        intermediate: &[u8],
        ticket: bool,
        alpn: &[u8],
    ) -> Tls12Server {
        let mut tls = Tls12Server::new();
        tls.adopt_hello(&read_record(server));
        let mut extensions: Vec<(u16, &[u8])> = vec![(16, alpn), (23, &[])];
        if ticket {
            extensions.push((35, &[]));
        }
        let flight = [
            tls.server_hello(0xc02b, &extensions),
            tls.certificate(&[leaf, intermediate]),
            tls.server_key_exchange(29, &ServerKey::P256(p256_key()), 0x0403, false),
            tls.server_hello_done(),
        ]
        .concat();
        server.write_all(&flight).expect("the server's flight");
        forward_readable(pool);
        tls
    }

    /// SSLConnectJob's handshake completes over a loopback socket against the TLS 1.2 test server, whose chain
    /// ends at the context's additional trust anchor, and a send's HTTP/1.1 exchange runs over the TLS socket. The
    /// request follows the server's Finished, since there is no False Start. The socket then goes idle, and a
    /// second send to its group reuses it without a new connection.
    #[test]
    fn tls_handshake_then_http11_exchanges() {
        let [leaf, intermediate, root] = example_test_chain();
        let pool = tls_pool(Some(root));
        let start = |id| start_get(&pool, id);
        let job = start(3);
        assert!(!pool.run(), "nothing is handed over before a connection");
        let mut server = connect(&pool, 3);
        let mut tls = serve_first_flight(&pool, &mut server, &leaf, &intermediate, false);

        // ClientKeyExchange, ChangeCipherSpec and Finished, then the request once the server's Finished is in.
        let second_flight = [
            read_record(&mut server),
            read_record(&mut server),
            read_record(&mut server),
        ]
        .concat();
        let (finished, mut sealer) = tls.finish_flight(&second_flight, true, 0xc02b, false, None);
        server.write_all(&finished).expect("the server's Finished");
        forward_readable(&pool);
        let head = b"GET /a HTTP/1.1\r\nHost: example.test\r\nConnection: keep-alive\r\nUser-Agent: t\r\n\r\n";
        let mut open = |record: Vec<u8>| {
            tls.client_opener
                .as_mut()
                .expect("the client's keys")
                .open_tls12(23, TLS1_2_VERSION, &record[5..])
                .expect("the client's record opens")
        };
        assert_eq!(open(read_record(&mut server)), head);
        assert!(job.take_answer().is_none(), "the reply is not in");
        let reply = record(23, b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        server
            .write_all(&sealed(&mut sealer, &reply))
            .expect("the reply");
        let answered = |job: &UrlRequestHttpJob| loop {
            if let Some(answer) = job.take_answer() {
                break answer.expect("the send is answered");
            }
            forward_readable(&pool);
        };
        let first = answered(&job);
        assert_eq!(
            (first.status, first.connection_info, first.body.as_slice()),
            (200, HttpConnectionInfo::Http1_1, &b"ok"[..])
        );

        let job = start(4);
        while pool.run() {}
        assert_eq!(
            pool.next_connect().map(|(send, _)| send),
            None,
            "the idle TLS socket serves the send"
        );
        assert_eq!(open(read_record(&mut server)), head);
        let reply = record(23, b"HTTP/1.1 204 No Content\r\n\r\n");
        server
            .write_all(&sealed(&mut sealer, &reply))
            .expect("the second reply");
        assert_eq!(answered(&job).status, 204);
    }

    /// The zone's TLS session records for one key, as apiclient-net's TlsSessions keeps them (its own tests hold
    /// the keying): each connection it numbered until Released, and the newest session any of them made.
    #[derive(Default)]
    struct ZoneSessions {
        next: u64,
        live: HashSet<u64>,
        newest: Option<Vec<u8>>,
    }

    impl ZoneSessions {
        fn offer(&mut self) -> (u64, Option<Vec<u8>>) {
            self.next += 1;
            self.live.insert(self.next);
            (self.next, self.newest.clone())
        }

        fn learn(&mut self, connection: u64, sessions: &[Vec<u8>]) -> Result<(), String> {
            if !self.live.contains(&connection) {
                return Err(format!("connection {connection} was not handed"));
            }
            self.newest = sessions.last().cloned().or(self.newest.take());
            Ok(())
        }

        fn release(&mut self, connection: u64) -> Result<(), String> {
            self.live
                .remove(&connection)
                .then_some(())
                .ok_or(format!("connection {connection} was not handed"))
        }

        fn connections(&self) -> usize {
            self.live.len()
        }
    }

    /// A TLS session crosses to the zone and back. The first connection's server issues a ticket (a
    /// NewSessionTicket before its Finished); the session it makes is stated against the connection the zone
    /// numbered, which the zone keeps under the connection's key. The server then closes that connection, whose
    /// end is stated once the pool drops it, and the zone offers the session to the next send's connection, whose
    /// ClientHello carries the ticket and whose server resumes it (an abbreviated handshake: no Certificate).
    #[test]
    fn tls_session_returns_to_the_zone_and_resumes() {
        let [leaf, intermediate, root] = example_test_chain();
        let pool = tls_pool(Some(root));
        let mut zone = ZoneSessions::default();
        let offer = |zone: &mut ZoneSessions| {
            let (connection, session) = zone.offer();
            Tls::Offer {
                connection,
                session,
            }
        };
        let tell_zone = |zone: &mut ZoneSessions| {
            for m in pool.take_notices() {
                match m {
                    PoolNotice::Sessions {
                        connection,
                        sessions,
                    } => zone
                        .learn(connection, &sessions)
                        .expect("the zone keeps them"),
                    PoolNotice::Released { connection } => {
                        zone.release(connection).expect("the zone handed it")
                    }
                    m => panic!("the pool stated {m:?} to the zone"),
                }
            }
        };

        let job = start_get(&pool, 3);
        pool.run();
        let first = offer(&mut zone);
        assert!(
            matches!(first, Tls::Offer { session: None, .. }),
            "the cache starts empty"
        );
        let mut server = connect_with(&pool, 3, first);
        let mut tls = serve_first_flight(&pool, &mut server, &leaf, &intermediate, true);
        let second_flight = [
            read_record(&mut server),
            read_record(&mut server),
            read_record(&mut server),
        ]
        .concat();
        let (finished, mut sealer) =
            tls.finish_flight(&second_flight, true, 0xc02b, false, Some(b"ticket-1"));
        server.write_all(&finished).expect("the server's Finished");
        forward_readable(&pool);
        read_record(&mut server);
        let reply = record(23, b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        server
            .write_all(&sealed(&mut sealer, &reply))
            .expect("the reply");
        while job.take_answer().is_none() {
            forward_readable(&pool);
        }
        tell_zone(&mut zone);
        assert_eq!(zone.connections(), 1, "the first connection lives, idle");
        drop(server);

        let job = start_get(&pool, 4);
        while pool.run() {}
        tell_zone(&mut zone);
        assert_eq!(
            zone.connections(),
            0,
            "the closed idle connection was released"
        );
        let second = offer(&mut zone);
        let Tls::Offer {
            session: Some(bytes),
            ..
        } = &second
        else {
            panic!("the zone offers the first connection's session");
        };
        let session = ssl_session_from_bytes(bytes).expect("the offer decodes");
        assert_eq!(session.ticket, b"ticket-1");
        let mut server = connect_with(&pool, 4, second);
        let hello = read_record(&mut server);
        let mut tls = Tls12Server::new();
        tls.adopt_hello(&hello);
        let client_hello = crate::ssl::ParsedClientHello::new(&hello[5..]);
        assert_eq!(
            client_hello.extension(35),
            Some(&b"ticket-1"[..]),
            "the ticket is offered"
        );
        let id = tls.client_session_id.clone();
        let server_hello = tls.server_hello_with_id(&id, 0xc02b, &[(16, ALPN_HTTP11), (23, &[])]);
        let (flight, client_verify, mut sealer) = tls.resumed_flight(&session.secret, 0xc02b, None);
        server
            .write_all(&[server_hello, flight].concat())
            .expect("the resumption's flight");
        forward_readable(&pool);
        let (mut opener, _) = tls.keys(&session.secret, 0xc02b);
        assert_eq!(read_record(&mut server), [20, 3, 3, 0, 1, 1]);
        let finished = opener
            .open_tls12(22, TLS1_2_VERSION, &read_record(&mut server)[5..])
            .expect("the client's Finished opens");
        assert_eq!(finished[4..], client_verify[..], "the client's Finished");
        while job.take_answer().is_none() {
            let head = opener
                .open_tls12(23, TLS1_2_VERSION, &read_record(&mut server)[5..])
                .expect("the request opens");
            assert!(head.starts_with(b"GET /a HTTP/1.1\r\n"));
            let reply = record(23, b"HTTP/1.1 204 No Content\r\n\r\n");
            server
                .write_all(&sealed(&mut sealer, &reply))
                .expect("the reply");
            forward_readable(&pool);
        }
    }

    /// The loop's turns with no wait: the runner's due tasks (the sessions' read and write loops), then what the
    /// pool can serve, until neither does anything.
    fn settle(pool: &Pool) {
        loop {
            pool.task_runner.run_until_idle();
            if !pool.run() && !pool.task_runner.has_pending_task() {
                return;
            }
        }
    }

    /// An HTTP/2 frame: its 9-byte header and `payload` (RFC 9113 §4.1 Frame Format).
    fn h2_frame(frame_type: u8, flags: u8, stream_id: u32, payload: &[u8]) -> Vec<u8> {
        let length = u32::try_from(payload.len()).expect("a test frame is short");
        [
            &length.to_be_bytes()[1..],
            &[frame_type, flags],
            &stream_id.to_be_bytes(),
            payload,
        ]
        .concat()
    }

    /// The client's HTTP/2 bytes, read from its TLS records as frames.
    struct H2Reader {
        opener: crate::ssl::ssl_aead_ctx::SslAeadContext,
        bytes: Vec<u8>,
    }

    impl H2Reader {
        fn fill(&mut self, server: &mut std::net::TcpStream, n: usize) {
            while self.bytes.len() < n {
                let plain = self
                    .opener
                    .open_tls12(23, TLS1_2_VERSION, &read_record(server)[5..])
                    .expect("the client's record opens");
                self.bytes.extend_from_slice(&plain);
            }
        }

        fn take(&mut self, server: &mut std::net::TcpStream, n: usize) -> Vec<u8> {
            self.fill(server, n);
            self.bytes.drain(..n).collect()
        }

        /// The next frame: its type, flags, stream and payload.
        fn frame(&mut self, server: &mut std::net::TcpStream) -> (u8, u8, u32, Vec<u8>) {
            let head = self.take(server, 9);
            let length =
                usize::from(head[0]) << 16 | usize::from(head[1]) << 8 | usize::from(head[2]);
            let stream = u32::from_be_bytes([head[5], head[6], head[7], head[8]]) & 0x7fff_ffff;
            (head[3], head[4], stream, self.take(server, length))
        }

        /// The next HEADERS frame, frames before it skipped, and its field block decoded.
        fn headers(
            &mut self,
            server: &mut std::net::TcpStream,
            decoder: &mut HpackDecoderAdapter,
        ) -> (u8, u32, Vec<(String, String)>) {
            loop {
                let (frame_type, flags, stream, payload) = self.frame(server);
                if frame_type != 1 {
                    continue;
                }
                assert_eq!(flags & 0x20, 0x20, "Chrome's HEADERS carry PRIORITY");
                let mut handler = RecordingHeadersHandler::default();
                assert!(decoder.handle_control_frame_headers_data(&payload[5..], &mut handler));
                assert!(decoder.handle_control_frame_headers_complete(&mut handler));
                let fields = handler
                    .decoded_block()
                    .iter()
                    .map(|(n, v)| {
                        (
                            String::from_utf8_lossy(n).into_owned(),
                            String::from_utf8_lossy(v).into_owned(),
                        )
                    })
                    .collect();
                return (flags, stream, fields);
            }
        }
    }

    /// An h2 connection through SSLConnectJob: the server negotiates h2 by ALPN, and the client's
    /// SpdySession sends Chrome's preface, SETTINGS and connection WINDOW_UPDATE (docs/net-stack-design.md §4 step
    /// 6's capture), then the request's HEADERS with Chrome's pseudo-header order. A second send, whose Connect
    /// was queued behind the first's, takes a stream on the new session and its Connect is dropped
    /// (UpdatePendingRequests). The replies arrive over HTTP/2, and a later send takes a stream on the same session
    /// without a new connection.
    #[test]
    fn tls_handshake_then_http2_exchanges() {
        let [leaf, intermediate, root] = example_test_chain();
        let pool = tls_pool(Some(root));
        let job = start_get(&pool, 3);
        let queued = start_get(&pool, 4);
        assert!(!pool.run(), "nothing is handed over before a connection");
        let mut server = connect(&pool, 3);
        let mut tls =
            serve_first_flight_with(&pool, &mut server, &leaf, &intermediate, false, ALPN_H2);
        let second_flight = [
            read_record(&mut server),
            read_record(&mut server),
            read_record(&mut server),
        ]
        .concat();
        let (finished, mut sealer) = tls.finish_flight(&second_flight, true, 0xc02b, false, None);
        server.write_all(&finished).expect("the server's Finished");
        forward_readable(&pool);
        settle(&pool);
        let mut client = H2Reader {
            opener: tls.client_opener.take().expect("the client's keys"),
            bytes: Vec::new(),
        };
        assert_eq!(
            client.take(&mut server, 24),
            b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n",
            "the connection preface"
        );
        let (frame_type, _, stream, settings) = client.frame(&mut server);
        assert_eq!((frame_type, stream), (4, 0), "SETTINGS first");
        assert_eq!(
            settings,
            [
                [0, 1, 0, 1, 0, 0],
                [0, 2, 0, 0, 0, 0],
                [0, 4, 0, 0x60, 0, 0],
                [0, 6, 0, 4, 0, 0]
            ]
            .concat(),
            "SETTINGS 1:65536 2:0 4:6291456 6:262144"
        );
        let (frame_type, _, stream, increment) = client.frame(&mut server);
        assert_eq!(
            (frame_type, stream),
            (8, 0),
            "the connection's WINDOW_UPDATE"
        );
        assert_eq!(u32::from_be_bytes(increment.try_into().unwrap()), 15663105);
        let mut decoder = HpackDecoderAdapter::new();
        let (flags, stream, fields) = client.headers(&mut server, &mut decoder);
        assert_eq!(
            (flags, stream),
            (0x25, 1),
            "END_STREAM, END_HEADERS and PRIORITY on stream 1"
        );
        assert_eq!(
            fields,
            [
                (":method", "GET"),
                (":authority", "example.test"),
                (":scheme", "https"),
                (":path", "/a"),
                ("user-agent", "t"),
                ("priority", "u=1"),
            ]
            .map(|(n, v)| (n.to_owned(), v.to_owned()))
        );
        let (flags, stream, _) = client.headers(&mut server, &mut decoder);
        assert_eq!((flags, stream), (0x25, 3), "the queued send's stream");
        assert_eq!(
            pool.next_connect().map(|(send, _)| send),
            None,
            "the queued send's Connect was dropped"
        );

        let server_frames = [
            h2_frame(4, 0, 0, &[]),
            h2_frame(4, 1, 0, &[]),
            h2_frame(1, 4, 1, &[0x88]),
            h2_frame(0, 1, 1, b"ok"),
            h2_frame(1, 5, 3, &[0x89]),
        ]
        .concat();
        server
            .write_all(&sealed(&mut sealer, &record(23, &server_frames)))
            .expect("the reply");
        let answered = |job: &UrlRequestHttpJob| loop {
            settle(&pool);
            if let Some(answer) = job.take_answer() {
                break answer.expect("the send is answered");
            }
            dispatch(&pool);
        };
        let first = answered(&job);
        assert_eq!(
            (first.status, first.connection_info, first.body.as_slice()),
            (200, HttpConnectionInfo::Http2, &b"ok"[..])
        );
        assert_eq!(answered(&queued).status, 204);

        let job = start_get(&pool, 5);
        settle(&pool);
        assert_eq!(
            pool.next_connect().map(|(send, _)| send),
            None,
            "the session serves the send"
        );
        let (flags, stream, _) = client.headers(&mut server, &mut decoder);
        assert_eq!((flags, stream), (0x25, 5));
        let reply = h2_frame(1, 5, 5, &[0x89]);
        server
            .write_all(&sealed(&mut sealer, &record(23, &reply)))
            .expect("the second reply");
        assert_eq!(answered(&job).status, 204);
        assert_eq!(pool.spdy_session_pool.session_count(), 1);
    }

    /// A send of GET https://example.test/a through the HTTP proxy proxy.test:3128.
    fn start_proxied_get(pool: &Rc<Pool>, id: u64) -> UrlRequestHttpJob {
        UrlRequestHttpJob::start(
            pool,
            id,
            "https://example.test",
            get("https://example.test/a"),
            RequestPriority::Medium,
            ProxyChain::single(crate::base::proxy_server::ProxyServer::new(
                crate::base::proxy_server::Scheme::Http,
                HostPortPair::new("proxy.test", 3128),
            )),
        )
    }

    /// HttpProxyConnectJob's CONNECT, as http_proxy_connect_job_unittest.cc's rows expect it, with the
    /// request's User-Agent.
    const CONNECT: &[u8] = b"CONNECT example.test:443 HTTP/1.1\r\nHost: example.test:443\r\n\
        Proxy-Connection: keep-alive\r\nUser-Agent: t\r\n\r\n";

    /// The proxy reads the CONNECT and answers `answer`; the pool forwards the readiness.
    fn answer_connect(pool: &Pool, proxy: &mut std::net::TcpStream, answer: &[u8]) {
        let mut connect = vec![0u8; CONNECT.len()];
        proxy.read_exact(&mut connect).expect("the CONNECT");
        assert_eq!(
            String::from_utf8_lossy(&connect),
            String::from_utf8_lossy(CONNECT)
        );
        proxy.write_all(answer).expect("the proxy's answer");
        forward_readable(pool);
    }

    /// The send's error once it failed.
    fn failure(job: &UrlRequestHttpJob) -> String {
        match job.take_answer() {
            Some(Err(error)) => error_to_string(error),
            other => panic!("the send failed, and it answered {other:?}"),
        }
    }

    /// HttpProxyConnectJob's DoTransportConnectComplete: a proxy the zone could not connect fails the send with
    /// ERR_PROXY_CONNECTION_FAILED, whatever its connect's error, and the zone's account of it is the answer's.
    #[test]
    fn a_proxy_not_connected_fails_the_send() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 7);
        pool.run();
        assert_eq!(pool.next_connect().map(|(send, _)| send), Some(7));
        let refused = NoConnection {
            error: ERR_CONNECTION_REFUSED,
            why: "refused".into(),
        };
        pool.on_connected(7, Err(refused));
        while pool.run() {}
        assert_eq!(job.take_answer(), Some(Err(ERR_PROXY_CONNECTION_FAILED)));
        assert_eq!(pool.take_refusal(7).as_deref(), Some("refused"));
    }

    /// A tunnel through an HTTP proxy: the CONNECT's 200 stands the tunnel, and the TLS handshake and the
    /// HTTP/1.1 exchange run inside it.
    #[test]
    fn tunnel_then_tls_and_http11() {
        let [leaf, intermediate, root] = example_test_chain();
        let pool = tls_pool(Some(root));
        let job = start_proxied_get(&pool, 8);
        pool.run();
        let mut proxy = connect(&pool, 8);
        answer_connect(
            &pool,
            &mut proxy,
            b"HTTP/1.1 200 Connection Established\r\n\r\n",
        );
        let mut tls = serve_first_flight(&pool, &mut proxy, &leaf, &intermediate, false);
        let second_flight = [
            read_record(&mut proxy),
            read_record(&mut proxy),
            read_record(&mut proxy),
        ]
        .concat();
        let (finished, mut sealer) = tls.finish_flight(&second_flight, true, 0xc02b, false, None);
        proxy.write_all(&finished).expect("the server's Finished");
        forward_readable(&pool);
        let head = tls
            .client_opener
            .as_mut()
            .expect("the client's keys")
            .open_tls12(23, TLS1_2_VERSION, &read_record(&mut proxy)[5..])
            .expect("the request opens");
        assert!(head.starts_with(b"GET /a HTTP/1.1\r\nHost: example.test\r\n"));
        let reply = record(23, b"HTTP/1.1 204 No Content\r\n\r\n");
        proxy
            .write_all(&sealed(&mut sealer, &reply))
            .expect("the reply");
        loop {
            forward_readable(&pool);
            if let Some(answer) = job.take_answer() {
                assert_eq!(answer.expect("the send is answered").status, 204);
                break;
            }
        }
    }

    /// http_proxy_connect_job_unittest.cc's TunnelUnexpectedClose (HTTP, ASYNC): the proxy closes inside the
    /// CONNECT's status line.
    #[test]
    fn tunnel_unexpected_close() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 9);
        pool.run();
        let mut proxy = connect(&pool, 9);
        let mut connect = vec![0u8; CONNECT.len()];
        proxy.read_exact(&mut connect).expect("the CONNECT");
        proxy
            .write_all(b"HTTP/1.1 200 Conn")
            .expect("a partial head");
        drop(proxy);
        forward_readable(&pool);
        assert_eq!(
            failure(&job),
            error_to_string(ERR_RESPONSE_HEADERS_TRUNCATED)
        );
    }

    /// Tunnel1xxResponse (HTTP, ASYNC): a 1xx answer to CONNECT fails the tunnel.
    #[test]
    fn tunnel_1xx_response() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 10);
        pool.run();
        let mut proxy = connect(&pool, 10);
        answer_connect(
            &pool,
            &mut proxy,
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 Connection Established\r\n\r\n",
        );
        assert_eq!(failure(&job), error_to_string(ERR_TUNNEL_CONNECTION_FAILED));
    }

    /// TunnelSetupError (HTTP, ASYNC): any answer but 200 or 407 fails the tunnel.
    #[test]
    fn tunnel_setup_error() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 11);
        pool.run();
        let mut proxy = connect(&pool, 11);
        answer_connect(&pool, &mut proxy, b"HTTP/1.1 304 Not Modified\r\n\r\n");
        assert_eq!(failure(&job), error_to_string(ERR_TUNNEL_CONNECTION_FAILED));
    }

    /// The CONNECT carrying foo:bar's Basic field, as NeedAuth's later writes expect it.
    const CONNECT_AUTH: &[u8] = b"CONNECT example.test:443 HTTP/1.1\r\nHost: example.test:443\r\n\
        Proxy-Connection: keep-alive\r\nUser-Agent: t\r\nProxy-Authorization: Basic Zm9vOmJhcg==\r\n\r\n";

    /// A 407 with Basic realm MyRealm1 and `fields` before its blank line.
    fn proxy_407(fields: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 407 Proxy Authentication Required\r\n\
             Proxy-Authenticate: Basic realm=\"MyRealm1\"\r\n{fields}\r\n"
        )
        .into_bytes()
    }

    /// The proxy reads `expected`, the next CONNECT on its connection.
    fn read_connect(proxy: &mut std::net::TcpStream, expected: &[u8]) {
        let mut connect = vec![0u8; expected.len()];
        proxy.read_exact(&mut connect).expect("the CONNECT");
        assert_eq!(
            String::from_utf8_lossy(&connect),
            String::from_utf8_lossy(expected)
        );
    }

    /// The zone's half of the rows' rounds, as docs/net-stack-design.md §3 places it: the proxy's controller
    /// over the profile's cache, at http://proxy.test:3128 for the tunnel to example.test:443.
    struct ZoneAuth {
        auth: HttpAuthController,
        cache: Rc<RefCell<HttpAuthCache>>,
    }

    impl ZoneAuth {
        fn new() -> Self {
            let cache = Rc::new(RefCell::new(HttpAuthCache::new(
                false,
                Box::new(SystemClock {
                    start: Instant::now(),
                }),
            )));
            let auth = HttpAuthController::new(
                Target::Proxy,
                &Url::parse("http://proxy.test:3128", None).expect("an address"),
                &NetworkAnonymizationKey::default(),
                cache.clone(),
                Rc::new(RefCell::new(
                    HttpAuthHandlerRegistryFactory::create_default(None),
                )),
            );
            Self { auth, cache }
        }

        /// The field a CONNECT on a new connection carries (DoGenerateAuthToken).
        fn round(&mut self) -> Option<Vec<u8>> {
            proxy_authorization_for_round(&mut self.auth, &HostPortPair::new("example.test", 443))
                .expect("a Basic token generates")
        }

        /// The challenge the pool stated for `send`, read by the controller (HandleProxyAuthChallenge), answered
        /// with the person's foo:bar (ResetAuth) and restarted on the kept connection with the next round's field.
        fn answer(&mut self, pool: &Pool, send: u64) {
            let heads: Vec<Vec<u8>> = pool
                .take_notices()
                .into_iter()
                .filter_map(|m| match m {
                    PoolNotice::ProxyAuthChallenge { id, head } if id == send => Some(head),
                    _ => None,
                })
                .collect();
            let [head] = heads.as_slice() else {
                panic!(
                    "send {send} stated one challenge, and stated {}",
                    heads.len()
                )
            };
            let mut response = HttpResponseInfo {
                headers: Some(HttpResponseHeaders::new(head)),
                ..HttpResponseInfo::default()
            };
            let headers = response.headers.as_ref().expect("the head");
            assert_eq!(headers.response_code(), 407);
            assert_eq!(
                headers.get_first_header(b"Proxy-Authenticate"),
                Some(&b"Basic realm=\"MyRealm1\""[..])
            );
            assert_eq!(
                handle_proxy_auth_challenge(&mut self.auth, &mut response),
                ERR_PROXY_AUTH_REQUESTED
            );
            assert!(response.auth_challenge.is_some(), "the person is asked");
            self.auth.reset_auth(&AuthCredentials::new("foo", "bar"));
            pool.restart_with_auth(send, self.round().as_deref());
        }
    }

    /// Whether the send's tunnel stands: its connection has gone on to its TLS handshake.
    fn tunnel_stands(pool: &Pool) -> bool {
        pool.live
            .borrow()
            .iter()
            .any(|l| matches!(l.owner, Owner::Ssl(..)))
    }

    /// http_proxy_connect_job_unittest.cc's NeedAuth (HTTP, ASYNC): the 407 is stated to the zone, never answered
    /// within the read that found it, and the restart on the same connection, its 407 body drained, carries the
    /// person's credentials; the 200 stands the tunnel.
    #[test]
    fn need_auth() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 12);
        pool.run();
        let mut proxy = connect(&pool, 12);
        let mut first = proxy_407("Content-Length: 10\r\n");
        first.extend_from_slice(b"0123456789");
        answer_connect(&pool, &mut proxy, &first);
        assert!(job.take_answer().is_none());
        let mut zone = ZoneAuth::new();
        zone.answer(&pool, 12);
        read_connect(&mut proxy, CONNECT_AUTH);
        proxy
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .expect("the 200");
        forward_readable(&pool);
        assert!(tunnel_stands(&pool));
        assert!(job.take_answer().is_none());
    }

    /// DoRestartWithAuthComplete's has_restarted_: a connection that closes under the credentials is replaced
    /// once, its Connect asking the controller to run OnConnectionClosed; the new connection's CONNECT closing
    /// before its head fails the send, with no further connection.
    #[test]
    fn need_auth_connection_closed_is_retried_once() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 17);
        pool.run();
        let mut proxy = connect(&pool, 17);
        answer_connect(&pool, &mut proxy, &proxy_407("Content-Length: 0\r\n"));
        let mut zone = ZoneAuth::new();
        zone.answer(&pool, 17);
        read_connect(&mut proxy, CONNECT_AUTH);
        drop(proxy);
        forward_readable(&pool);
        while pool.run() {}
        zone.auth.on_connection_closed();
        let field = zone.round();
        let tls = Tls::Offer {
            connection: 117,
            session: None,
        };
        let cause = ConnectCause::AuthReconnectAfterClose;
        let mut proxy = connect_with_authorization(&pool, 17, cause, tls, field.as_deref());
        read_connect(&mut proxy, CONNECT_AUTH);
        drop(proxy);
        forward_readable(&pool);
        while pool.run() {}
        assert_eq!(pool.next_connect(), None, "the job restarted once");
        assert_eq!(failure(&job), error_to_string(ERR_EMPTY_RESPONSE));
    }

    /// NeedAuthTwice (HTTP, ASYNC): the first credentials are rejected by a second 407, which is stated again,
    /// and the next restart's 200 stands the tunnel.
    #[test]
    fn need_auth_twice() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 13);
        pool.run();
        let mut proxy = connect(&pool, 13);
        answer_connect(&pool, &mut proxy, &proxy_407("Content-Length: 0\r\n"));
        let mut zone = ZoneAuth::new();
        zone.answer(&pool, 13);
        read_connect(&mut proxy, CONNECT_AUTH);
        proxy
            .write_all(&proxy_407("Content-Length: 0\r\n"))
            .expect("the second 407");
        forward_readable(&pool);
        assert!(job.take_answer().is_none());
        zone.answer(&pool, 13);
        read_connect(&mut proxy, CONNECT_AUTH);
        proxy
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .expect("the 200");
        forward_readable(&pool);
        assert!(tunnel_stands(&pool));
    }

    /// HaveAuth (HTTP, ASYNC): with the proxy's credentials in the cache, the first CONNECT carries the field the
    /// zone computed preemptively, and its 200 stands the tunnel with no challenge.
    #[test]
    fn have_auth() {
        let mut zone = ZoneAuth::new();
        zone.cache.borrow_mut().add(
            &SchemeHostPort::from_url(
                &Url::parse("http://proxy.test:3128", None).expect("an address"),
            ),
            Target::Proxy,
            "MyRealm1",
            Scheme::Basic,
            &NetworkAnonymizationKey::default(),
            b"Basic realm=MyRealm1",
            &AuthCredentials::new("foo", "bar"),
            "/",
        );
        let pool = tls_pool(None);
        let _job = start_proxied_get(&pool, 14);
        pool.run();
        let tls = Tls::Offer {
            connection: 14,
            session: None,
        };
        let field = zone.round();
        assert!(field.is_some(), "the cache's entry is sent preemptively");
        let mut proxy =
            connect_with_authorization(&pool, 14, ConnectCause::Job, tls, field.as_deref());
        read_connect(&mut proxy, CONNECT_AUTH);
        proxy
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .expect("the 200");
        forward_readable(&pool);
        assert!(tunnel_stands(&pool));
        assert!(
            !pool
                .take_notices()
                .iter()
                .any(|m| matches!(m, PoolNotice::ProxyAuthChallenge { .. })),
            "no challenge was stated"
        );
    }

    /// A challenge the zone answers with no further round: the tunnel fails with the zone's error, here the one
    /// a challenge no handler answers.
    #[test]
    fn need_auth_failed_by_the_zone() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 15);
        pool.run();
        let mut proxy = connect(&pool, 15);
        answer_connect(&pool, &mut proxy, &proxy_407("Content-Length: 0\r\n"));
        assert!(job.take_answer().is_none());
        pool.proxy_auth_failed(15, ERR_PROXY_AUTH_UNSUPPORTED);
        while pool.run() {}
        assert_eq!(failure(&job), error_to_string(ERR_PROXY_AUTH_UNSUPPORTED));
    }

    /// A challenge no identity answers (CancelAuth): the 407 is the transaction's response, whose body Read
    /// refuses with ERR_TUNNEL_CONNECTION_FAILED, and the tunnel's connection closes.
    #[test]
    fn need_auth_cancelled() {
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 16);
        pool.run();
        let mut proxy = connect(&pool, 16);
        answer_connect(&pool, &mut proxy, &proxy_407("Content-Length: 0\r\n"));
        assert!(job.take_answer().is_none());
        pool.cancel_auth(16);
        while pool.run() {}
        assert_eq!(failure(&job), error_to_string(ERR_TUNNEL_CONNECTION_FAILED));
        let mut b = [0u8; 1];
        assert_eq!(proxy.read(&mut b).expect("the proxy reads its end"), 0);
    }

    /// The timeout phases of TestTimeoutsAuthChallenge and TestTimeoutsAuthChallengeNewConnection this process
    /// runs; the connect phases are the zone's broker's.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum TimeoutPhase {
        ProxyHandshake,
        SecondProxyHandshake,
        None,
    }

    /// TestTimeoutsAuthChallenge (HTTP), and with `new_connection` TestTimeoutsAuthChallengeNewConnection, whose
    /// 407 says Proxy-Connection: Close so the restart needs a new connection from the zone: each CONNECT round
    /// times out at kHttpProxyConnectJobTunnelTimeout and not before, and no timer runs while the zone answers.
    fn timeouts_auth_challenge(new_connection: bool) {
        let tiny_time = TimeDelta::from_microseconds(1);
        for (n, phase) in [
            TimeoutPhase::ProxyHandshake,
            TimeoutPhase::SecondProxyHandshake,
            TimeoutPhase::None,
        ]
        .into_iter()
        .enumerate()
        {
            let send = 20 + n as u64;
            let pool = tls_pool(None);
            let job = start_proxied_get(&pool, send);
            pool.run();
            let mut proxy = connect(&pool, send);
            read_connect(&mut proxy, CONNECT);
            let tunnel_timeout = |pool: &Pool, expired: bool| {
                pool.task_runner
                    .fast_forward_by(K_HTTP_PROXY_CONNECT_JOB_TUNNEL_TIMEOUT - tiny_time);
                while pool.run() {}
                assert!(job.take_answer().is_none(), "{phase:?}");
                if expired {
                    pool.task_runner.fast_forward_by(tiny_time);
                    while pool.run() {}
                    assert_eq!(failure(&job), error_to_string(ERR_TIMED_OUT), "{phase:?}");
                }
            };
            tunnel_timeout(&pool, phase == TimeoutPhase::ProxyHandshake);
            if phase == TimeoutPhase::ProxyHandshake {
                continue;
            }
            let close = if new_connection {
                "Proxy-Connection: Close\r\n"
            } else {
                ""
            };
            proxy
                .write_all(&proxy_407(&format!("{close}Content-Length: 0\r\n")))
                .expect("the 407");
            forward_readable(&pool);
            // ConnectJobs cannot time out while showing an auth dialog.
            pool.task_runner
                .fast_forward_by(TimeDelta::from_seconds(24 * 60 * 60));
            while pool.run() {}
            assert!(job.take_answer().is_none(), "{phase:?}");
            let mut zone = ZoneAuth::new();
            zone.answer(&pool, send);
            if new_connection {
                // The connection could not carry the restart, so the zone is asked a new one, whose first
                // CONNECT carries the controller's field.
                while pool.run() {}
                let field = zone.round();
                let tls = Tls::Offer {
                    connection: 100 + send,
                    session: None,
                };
                proxy = connect_with_authorization(
                    &pool,
                    send,
                    ConnectCause::AuthReconnect,
                    tls,
                    field.as_deref(),
                );
            }
            read_connect(&mut proxy, CONNECT_AUTH);
            tunnel_timeout(&pool, phase == TimeoutPhase::SecondProxyHandshake);
            if phase == TimeoutPhase::SecondProxyHandshake {
                continue;
            }
            proxy
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .expect("the 200");
            forward_readable(&pool);
            assert!(tunnel_stands(&pool), "{phase:?}");
        }
    }

    #[test]
    fn test_timeouts_auth_challenge() {
        timeouts_auth_challenge(false);
    }

    #[test]
    fn test_timeouts_auth_challenge_new_connection() {
        timeouts_auth_challenge(true);
    }

    /// DoHttpProxyConnect's ResetTimer: a proxy that never answers the CONNECT fails the send with ERR_TIMED_OUT at
    /// kHttpProxyConnectJobTunnelTimeout, not before.
    #[test]
    fn tunnel_timeout() {
        let tiny_time = TimeDelta::from_microseconds(1);
        let pool = tls_pool(None);
        let job = start_proxied_get(&pool, 13);
        pool.run();
        let mut proxy = connect(&pool, 13);
        // The job waits in its CONNECT exchange, not in a TLS handshake: the proxy reads the CONNECT, and the
        // client writes nothing after it.
        let mut connect_head = vec![0u8; CONNECT.len()];
        proxy.read_exact(&mut connect_head).expect("the CONNECT");
        assert_eq!(connect_head, CONNECT);
        assert!(
            pool.live
                .borrow()
                .iter()
                .all(|l| matches!(l.owner, Owner::Tunnel(..))),
            "the connection is in its CONNECT exchange"
        );
        pool.task_runner
            .fast_forward_by(K_HTTP_PROXY_CONNECT_JOB_TUNNEL_TIMEOUT - tiny_time);
        while pool.run() {}
        assert!(job.take_answer().is_none());
        pool.task_runner.fast_forward_by(tiny_time);
        while pool.run() {}
        assert_eq!(failure(&job), error_to_string(ERR_TIMED_OUT));
        proxy.set_nonblocking(true).expect("a non-blocking read");
        let mut rest = [0u8; 1];
        assert!(
            matches!(proxy.read(&mut rest), Ok(0)),
            "the connection closed with nothing written after the CONNECT"
        );
    }

    /// The same server, its root not trusted: verification fails the handshake with a certificate_unknown
    /// alert, which no fallback retries, and the send fails with ERR_CERT_AUTHORITY_INVALID.
    #[test]
    fn tls_chain_to_an_untrusted_root_fails_the_send() {
        let [leaf, intermediate, _] = example_test_chain();
        let pool = tls_pool(None);
        let job = start_get(&pool, 5);
        pool.run();
        let mut server = connect(&pool, 5);
        serve_first_flight(&pool, &mut server, &leaf, &intermediate, false);
        assert_eq!(read_record(&mut server), [21, 3, 3, 0, 2, 2, 46]);
        let Some(Err(error)) = job.take_answer() else {
            panic!("the send failed");
        };
        assert_eq!(error, ERR_CERT_AUTHORITY_INVALID);
        assert_eq!(pool.next_connect().map(|(send, _)| send), None);
    }

    /// ssl_connect_job_unittest.cc's SSLTimeoutSyncConnect: the transport is handed at once and the server never
    /// answers the hello. Until just before kSSLHandshakeTimeout the job has no result; at it, the request fails
    /// with ERR_TIMED_OUT, the connection is let go and its end is stated to the zone.
    #[test]
    fn ssl_timeout_sync_connect() {
        let tiny_time = TimeDelta::from_microseconds(1);
        let pool = pool();
        pool.request_socket(https_request(6));
        pool.run();
        let _server = connect(&pool, 6);
        assert_eq!(pool.live.borrow().len(), 1, "the handshake waits");
        pool.task_runner
            .fast_forward_by(K_SSL_HANDSHAKE_TIMEOUT - tiny_time);
        assert_eq!(take_failure(&pool), None);
        pool.task_runner.fast_forward_by(tiny_time);
        assert_eq!(take_failure(&pool), Some(ERR_TIMED_OUT));
        assert!(pool.live.borrow().is_empty(), "the connection is let go");
        assert_eq!(
            pool.next_connect().map(|(send, _)| send),
            None,
            "a timeout is not retried"
        );
        assert!(
            matches!(
                pool.take_notices().as_slice(),
                [PoolNotice::Released { connection: 6 }]
            ),
            "the zone is told the connection ended"
        );
    }

    /// A handshake that ends before kSSLHandshakeTimeout stops its timer: past the timeout nothing more happens.
    #[test]
    fn ssl_handshake_end_stops_the_timer() {
        let pool = pool();
        pool.request_socket(https_request(7));
        pool.run();
        let server = connect(&pool, 7);
        answer_hello_with_alert(&pool, server, 51);
        assert_eq!(take_failure(&pool), Some(ERR_SSL_DECRYPT_ERROR_ALERT));
        assert!(!pool.task_runner.has_pending_task(), "the timer stopped");
        pool.task_runner.fast_forward_by(K_SSL_HANDSHAKE_TIMEOUT);
        assert_eq!(take_failure(&pool), None);
    }

    /// A failure the fallback does not cover (a decrypt_error alert) fails the request on its first connection.
    #[test]
    fn tls_failure_outside_the_fallback_is_final() {
        let pool = pool();
        pool.request_socket(https_request(2));
        pool.run();
        let server = connect(&pool, 2);
        answer_hello_with_alert(&pool, server, 51);
        assert_eq!(take_failure(&pool), Some(ERR_SSL_DECRYPT_ERROR_ALERT));
        assert_eq!(pool.next_connect().map(|(send, _)| send), None);
    }
}
