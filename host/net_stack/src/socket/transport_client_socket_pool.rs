//! Chromium net/socket/transport_client_socket_pool.cc at 159.0.8154.112 for the network process: each group's idle connections, its
//! limit of six sockets (client_socket_pool_manager.cc's g_max_sockets_per_group), the requests that wait for one, by priority, and
//! the connect jobs, each of which serves the first request once it stands. A group is ClientSocketPool::GroupId's destination and
//! privacy mode, the Send's partition as its network anonymization key, and its proxy chain; those of one chain are Chrome's one pool,
//! which has a cap of its own. A job's connection is made by the zone (broker.rs), and over it run a SOCKS5 proxy's and an https
//! group's handshakes. A stream is HttpBasicStream, or SpdyHttpStream on the HTTP/2 session of a connection that negotiated h2
//! (net_stack's spdy/spdy_session_pool.rs), as HttpStreamFactory::Job chooses. Each connection's pump watcher (net_stack's
//! socket/tcp_client_socket.rs) reports its readiness here, which reaches its user through the TLS layer if any.

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::net::TcpStream;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::ConnectTiming;
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::network_handle::INVALID_NETWORK_HANDLE;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::rand_util::rand_double;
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
use crate::http::http_response_body_drainer::HttpResponseBodyDrainer;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_stream::HttpStream;
use crate::socket::socket_pool_additional_capacity::{
    SocketPoolAdditionalCapacity, SocketPoolExpandability,
};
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
use crate::websockets::websocket_basic_handshake_stream::WebSocketBasicHandshakeStream;
use crate::websockets::websocket_channel::WebSocketChannel;
use crate::websockets::websocket_http2_handshake_stream::WebSocketHttp2HandshakeStream;

pub type Socket = Box<dyn StreamSocket>;
pub type Stream = HttpBasicStream<Socket>;

/// g_max_sockets_per_group for the normal pool.
const K_MAX_SOCKETS_PER_GROUP: usize = 6;
/// g_max_sockets_per_group for the WebSocket pool.
const K_MAX_WEBSOCKETS_PER_GROUP: usize = 255;
/// g_socket_soft_cap_per_pool and g_max_sockets_per_proxy_chain for either pool.
const K_SOCKET_SOFT_CAP: usize = 256;
const K_MAX_SOCKETS_PER_PROXY_CHAIN: usize = 128;
/// ClientSocketPool::kMaxConnectRetryIntervalMs, behind which a job without a connection has another beside it.
const K_CONNECT_RETRY_INTERVAL: TimeDelta = TimeDelta::from_milliseconds(250);
/// HttpStreamFactory::Job::kHTTP2ThrottleMs, for which a request to a host that speaks HTTP/2 waits for another's session.
const K_HTTP2_THROTTLE: TimeDelta = TimeDelta::from_milliseconds(300);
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

/// Why a connect job asks a connection, which for a tunnel through an HTTP proxy decides the zone's controller
/// (HttpProxyConnectJob holds one per job).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectCause {
    /// The job's first connection, or SSLConnectJob's after ResetStateForRestart, whose new HttpProxyConnectJob makes a new controller.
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
    /// The CONNECT of `job`, which serves `send` from now on, met a 407: `head` is the response's head after SanitizeProxyAuth, in
    /// HttpResponseHeaders' raw form. The tunnel's connection is kept until the zone answers.
    ProxyAuthChallenge { job: u64, send: u64, head: Vec<u8> },
    /// The connect job of this number, which asked for a connection, is over: it wants none any more.
    JobEnded { job: u64 },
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
    /// Whether its connections are WebSockets', which Chrome keeps in a pool of their own
    /// (HttpNetworkSession::WEBSOCKET_SOCKET_POOL): each carries one handshake and speaks HTTP/1.1.
    pub is_websocket: bool,
}

/// What Chrome has one ClientSocketPool for: a proxy chain, and whether the connections are WebSockets'.
type PoolKey = (ProxyChain, bool);

impl GroupId {
    fn pool(&self) -> PoolKey {
        (self.proxy_chain.clone(), self.is_websocket)
    }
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
    priority: RequestPriority,
    /// GetSupportsSpdy of its server, by the zone's HttpServerProperties.
    supports_spdy: bool,
    delegate: Weak<HttpNetworkTransaction>,
    /// The transaction dropped its HttpStreamRequest.
    cancelled: Rc<Cell<bool>>,
    /// The Job's negotiated_protocol_, which its HttpStreamRequest states.
    negotiated_protocol: Rc<Cell<Option<NextProto>>>,
}

/// How far a connect job is, as the timer of the backup job asks (ConnectJob::GetLoadState and HasEstablishedConnection).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    ResolvingHost,
    Connecting,
    Established,
}

/// ConnectJob: a connection that is being made for a group, which serves the first of its requests once it stands.
struct ConnectJob {
    /// Its number, which names it to the zone, once that knows of it. Each is greater than those before it.
    number: Cell<Option<u64>>,
    group: GroupId,
    /// What a tunnel's CONNECT states of the profile, which is the User-Agent of the request that began the job.
    user_agent: Vec<u8>,
    progress: Cell<Progress>,
    /// SSLConnectJob's disable_legacy_crypto_with_fallback_: a TLS handshake that fails as a legacy server would
    /// is retried once, on a new connection.
    tls_fallback: Cell<bool>,
    /// HttpProxyConnectJob's has_restarted_: a tunnel whose connection closed under RestartWithAuth was retried
    /// once, on a new connection.
    tunnel_restarted: Cell<bool>,
    /// Why the job's next Connect is asked, which the zone's controller follows.
    connect_cause: Cell<ConnectCause>,
    /// Why the zone made no connection.
    refusal: RefCell<Option<String>>,
    /// connect_timing_.
    timing: Cell<ConnectTiming>,
}

impl ConnectJob {
    fn number(&self) -> u64 {
        let number = self.number.get();
        number.expect("the zone was asked for its connection")
    }

    fn times(&self, set: impl FnOnce(&mut ConnectTiming)) {
        let mut timing = self.timing.get();
        set(&mut timing);
        self.timing.set(timing);
    }
}

struct Group {
    /// The place of the group among all that were made, by which the choice between equals is the same each time.
    sequence: u64,
    /// How many sockets it may have.
    most: usize,
    /// WebSocketEndpointLockManager's lock, which a handshake of a WebSocket group holds until it is over.
    lock: Weak<EndpointLock>,
    idle: Vec<IdleSocket>,
    /// Sockets handed out to streams.
    active: usize,
    /// The jobs that serve whichever request is first, the oldest first.
    jobs: Vec<Rc<ConnectJob>>,
    /// The jobs whose tunnel met a challenge, each with the request that it serves alone from then on (BoundRequest).
    bound: Vec<(Rc<ConnectJob>, Rc<Request>)>,
    /// The requests that no job is bound to, the highest priority first, and of one priority the oldest.
    pending: VecDeque<Rc<Request>>,
    backup_job_timer: Option<OneShotTimer>,
    /// SpdySessionPool's blocking request of the group's key: the one whose session the others wait for.
    blocking: Option<Rc<Request>>,
    /// The requests that wait for its session before they ask for a socket, each no longer than its timer.
    throttled: Vec<(Rc<Request>, OneShotTimer)>,
}

/// WebSocketEndpointLockManager's lock on a host while a handshake to it is under way.
pub struct EndpointLock;

impl Group {
    fn new(sequence: u64, most: usize) -> Group {
        Group {
            sequence,
            most,
            lock: Weak::new(),
            idle: Vec::new(),
            active: 0,
            jobs: Vec::new(),
            bound: Vec::new(),
            pending: VecDeque::new(),
            backup_job_timer: None,
            blocking: None,
            throttled: Vec::new(),
        }
    }

    /// NumActiveSocketSlots, which counts idle sockets as well.
    fn socket_slots(&self) -> usize {
        self.active + self.jobs.len() + self.bound.len() + self.idle.len()
    }

    fn has_available_socket_slot(&self) -> bool {
        self.socket_slots() < self.most
    }

    /// CanUseAdditionalSocketSlot: a request has no job, and there is a slot for one.
    fn can_use_additional_socket_slot(&self) -> bool {
        self.pending.len() > self.jobs.len() && self.has_available_socket_slot()
    }

    fn is_empty(&self) -> bool {
        self.socket_slots() == 0 && self.pending.is_empty() && self.throttled.is_empty()
    }

    /// Whether the blocking request still waits for its connection. One that is bound to a challenged tunnel waits for the person.
    fn is_blocked(&self) -> bool {
        let blocking = self.blocking.as_ref();
        blocking.is_some_and(|of| self.pending.iter().any(|r| Rc::ptr_eq(r, of)))
    }

    /// InsertUnboundRequest.
    fn insert(&mut self, request: Rc<Request>) {
        let behind = |r: &Rc<Request>| r.priority < request.priority;
        let at = self.pending.iter().position(behind);
        self.pending
            .insert(at.unwrap_or(self.pending.len()), request);
    }

    /// Stops the backup job's timer where the last of the jobs or of the requests is gone.
    fn settle_backup_job_timer(&mut self) {
        if self.jobs.is_empty() || self.pending.is_empty() {
            self.backup_job_timer = None;
        }
    }

    /// PopNextUnboundRequest.
    fn pop(&mut self) -> Option<Rc<Request>> {
        let request = self.pending.pop_front();
        self.settle_backup_job_timer();
        request
    }

    /// RemoveUnboundJob; false where it is none of them.
    fn remove_job(&mut self, job: &Rc<ConnectJob>) -> bool {
        let count = self.jobs.len();
        self.jobs.retain(|of| !Rc::ptr_eq(of, job));
        self.settle_backup_job_timer();
        self.jobs.len() < count
    }

    /// FindAndRemoveBoundRequestForConnectJob.
    fn remove_bound(&mut self, job: &Rc<ConnectJob>) -> Option<Rc<Request>> {
        let at = self.bound.iter().position(|of| Rc::ptr_eq(&of.0, job))?;
        Some(self.bound.remove(at).1)
    }
}

/// How many sockets the groups of a pool may have together.
struct PoolLimit {
    capacity: SocketPoolAdditionalCapacity,
    expandability: SocketPoolExpandability,
}

/// What a connection the loop waits on is for.
#[derive(Clone)]
enum Owner {
    Stream(Weak<Stream>),
    /// The WebSocket the connection became.
    WebSocket(Weak<WebSocketChannel>),
    /// The HTTP/2 session over the connection's TLS socket.
    Session(WeakPtr<SpdySession>),
    Socks(Rc<ConnectJob>, Rc<RefCell<Socks5ClientSocket>>),
    /// HttpProxyConnectJob's CONNECT exchange through an HTTP proxy, under its timer, in the round its result goes to.
    Tunnel(
        Rc<ConnectJob>,
        Rc<RefCell<HttpProxyClientSocket>>,
        Rc<OneShotTimer>,
        TunnelRound,
    ),
    /// A tunnel whose CONNECT met a 407, kept with no timer until the zone answers its challenge
    /// (OnAuthChallenge's ResetTimer(TimeDelta()) while the person may be asked).
    TunnelAuth(Rc<ConnectJob>, Rc<RefCell<HttpProxyClientSocket>>),
    /// The connection's TLS handshake, and ConnectJob's timer over it, which the entry's drop stops.
    Ssl(Rc<ConnectJob>, Rc<OneShotTimer>),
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
    limits: RefCell<HashMap<PoolKey, PoolLimit>>,
    /// The number of the last job, and of the last group.
    last_job: Cell<u64>,
    last_group: Cell<u64>,
    /// The jobs that the zone is to be asked a connection for, in order, and those whose Connect is out, by number.
    connect_queue: RefCell<VecDeque<Rc<ConnectJob>>>,
    asked: RefCell<BTreeMap<u64, Rc<ConnectJob>>>,
    live: RefCell<Vec<Live>>,
    outcomes: RefCell<VecDeque<Outcome>>,
    /// Why the zone made no connection for a send, for its answer.
    refusals: RefCell<HashMap<u64, String>>,
    /// Jobs whose tunnel's challenge is with the zone while no request waits on it, so the zone's answer finds nothing to restart.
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
    pub supports_spdy: bool,
}

impl HttpStreamFactory for SendStreamFactory {
    fn now_ticks(&self) -> TimeTicks {
        self.pool.now_ticks()
    }

    fn request_stream(
        &self,
        request_info: &Rc<HttpRequestInfo>,
        priority: RequestPriority,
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
            priority,
            supports_spdy: self.supports_spdy,
            delegate,
            cancelled: cancelled.clone(),
            negotiated_protocol: negotiated_protocol.clone(),
        }));
        Box::new(PoolRequest {
            cancelled,
            negotiated_protocol,
        })
    }

    fn drain(&self, stream: Rc<dyn HttpStream>) {
        HttpResponseBodyDrainer::start(stream, &self.pool.task_runner);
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
            limits: RefCell::default(),
            last_job: Cell::new(0),
            last_group: Cell::new(0),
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

    /// base::TimeTicks::Now, by the clock that everything over this pool states its times by.
    pub fn now_ticks(&self) -> TimeTicks {
        let start = self.clock_start;
        SystemClock { start }.now_ticks()
    }

    /// RequestSocket, behind HttpStreamFactory::Job's look for an HTTP/2 session: it takes an idle socket, or waits, with a new job where
    /// there is room for one. `run` answers it, and never this call.
    fn request_socket(&self, request: Rc<Request>) {
        self.cleanup_idle_sockets();
        let group = request.group.clone();
        if let Some(session) = self.available_session(&group) {
            return self.serve_over(request, &session);
        }
        if group.destination.0 == "https" {
            let is_blocked = self.with_group(&group, |g| g.is_blocked());
            if is_blocked && request.supports_spdy {
                return self.throttle(request);
            }
            if !is_blocked {
                self.with_group(&group, |g| g.blocking = Some(request.clone()));
            }
        }
        self.request_socket_internal(request);
    }

    /// HttpStreamFactory::Job::DoInitConnectionImpl's wait for the session of the blocking request.
    fn throttle(&self, request: Rc<Request>) {
        let timer = OneShotTimer::new(&self.task_runner);
        let (pool, waits) = (self.this.clone(), Rc::downgrade(&request));
        timer.start(
            from_here!(),
            K_HTTP2_THROTTLE,
            Box::new(move || {
                if let (Some(pool), Some(request)) = (pool.upgrade(), waits.upgrade()) {
                    let resumed = |of: &mut (Rc<Request>, _)| Rc::ptr_eq(&of.0, &request);
                    pool.resume(&request.group, resumed);
                }
            }),
        );
        let group = request.group.clone();
        self.with_group(&group, |g| g.throttled.push((request, timer)));
    }

    /// ResumeInitConnection of these throttled requests.
    fn resume(
        &self,
        group: &GroupId,
        is_one: impl FnMut(&mut (Rc<Request>, OneShotTimer)) -> bool,
    ) {
        let resumed: Vec<_> =
            self.with_group(group, |g| g.throttled.extract_if(.., is_one).collect());
        for (request, _) in resumed {
            self.request_socket_internal(request);
        }
    }

    /// RequestSocketInternal, and the wait for what comes of it.
    fn request_socket_internal(&self, request: Rc<Request>) {
        let group = request.group.clone();
        if let Some((idle, reuse_type)) = self.assign_idle_socket(&group) {
            return self.hand_out_socket(
                request,
                idle.socket,
                idle.connection,
                (reuse_type, ConnectTiming::default()),
            );
        }
        let has_slot = self.with_group(&group, |g| g.has_available_socket_slot());
        if has_slot {
            self.create_connect_job(&group, &request.request_info);
        }
        self.with_group(&group, |g| g.insert(request));
    }

    /// GetOrCreateGroup.
    fn with_group<T>(&self, group: &GroupId, f: impl FnOnce(&mut Group) -> T) -> T {
        let mut groups = self.groups.borrow_mut();
        let of = groups.entry(group.clone()).or_insert_with(|| {
            self.last_group.set(self.last_group.get() + 1);
            let most = match group.is_websocket {
                true => K_MAX_WEBSOCKETS_PER_GROUP,
                false => K_MAX_SOCKETS_PER_GROUP,
            };
            Group::new(self.last_group.get(), most)
        });
        f(of)
    }

    /// RemoveGroup where it is empty.
    fn remove_if_empty(&self, group: &GroupId) {
        let mut groups = self.groups.borrow_mut();
        if groups.get(group).is_some_and(Group::is_empty) {
            groups.remove(group);
        }
    }

    /// SocketsInUse.
    fn sockets_in_use(&self, pool: &PoolKey) -> usize {
        let groups = self.groups.borrow();
        let its = groups.iter().filter(|(id, _)| id.pool() == *pool);
        its.map(|(_, group)| group.socket_slots()).sum()
    }

    /// UpdateExpandabilityBeforeAllocation or UpdateExpandabilityAfterRelease, and whether the pool is capped then.
    fn is_capped(&self, pool: &PoolKey, is_release: bool) -> bool {
        let in_use = self.sockets_in_use(pool);
        let mut limits = self.limits.borrow_mut();
        let limit = limits.entry(pool.clone()).or_insert_with(|| {
            let cap = if pool.0.is_direct() {
                K_SOCKET_SOFT_CAP
            } else {
                K_MAX_SOCKETS_PER_PROXY_CHAIN
            };
            PoolLimit {
                capacity: SocketPoolAdditionalCapacity::new(cap),
                expandability: SocketPoolExpandability::Uncapped,
            }
        });
        let (capacity, now) = (limit.capacity, limit.expandability);
        limit.expandability = if is_release {
            capacity.after_release(now, in_use, &mut rand_double)
        } else {
            capacity.before_allocation(now, in_use, &mut rand_double)
        };
        limit.expandability == SocketPoolExpandability::Capped
    }

    /// CloseOneIdleSocketExceptInGroup, over the groups of a pool in the order in which they were made. Whether there was one.
    fn close_one_idle_socket(&self, pool: &PoolKey, except: Option<&GroupId>) -> bool {
        let oldest = {
            let mut groups = self.groups.borrow_mut();
            let its = groups.iter_mut().filter(|(id, group)| {
                id.pool() == *pool && Some(*id) != except && !group.idle.is_empty()
            });
            let oldest = its.min_by_key(|(_, group)| group.sequence);
            oldest.map(|(id, group)| (id.clone(), group.idle.remove(0)))
        };
        let Some((id, mut idle)) = oldest else {
            return false;
        };
        idle.socket.disconnect();
        self.remove_if_empty(&id);
        self.is_capped(pool, true);
        true
    }

    /// RequestSocketInternal's part from the pool's limit on: a new job for `group`, which has a slot for it, where the pool is not
    /// capped or an idle socket of another group makes room. The first job of an empty group starts the backup job's timer.
    fn create_connect_job(&self, group: &GroupId, request_info: &HttpRequestInfo) {
        let pool = group.pool();
        let mut is_capped = self.is_capped(&pool, false);
        while is_capped && self.close_one_idle_socket(&pool, Some(group)) {
            is_capped = self.is_capped(&pool, false);
        }
        if is_capped {
            return;
        }
        let is_first = self.with_group(group, |g| g.is_empty());
        self.add_job(group, request_info);
        if is_first {
            self.start_backup_job_timer(group);
        }
    }

    /// CreateConnectJob and AddJob: the zone is asked its connection next.
    fn add_job(&self, group: &GroupId, request_info: &HttpRequestInfo) {
        let user_agent = request_info.extra_headers.get_header(b"User-Agent");
        let job = Rc::new(ConnectJob {
            number: Cell::new(None),
            group: group.clone(),
            user_agent: user_agent.unwrap_or_default().to_vec(),
            progress: Cell::new(Progress::ResolvingHost),
            tls_fallback: Cell::new(true),
            tunnel_restarted: Cell::new(false),
            connect_cause: Cell::new(ConnectCause::Job),
            refusal: RefCell::default(),
            timing: Cell::default(),
        });
        self.with_group(group, |g| g.jobs.push(job.clone()));
        self.connect_queue.borrow_mut().push_back(job);
    }

    fn start_backup_job_timer(&self, group: &GroupId) {
        let timer = OneShotTimer::new(&self.task_runner);
        let (pool, id) = (self.this.clone(), group.clone());
        timer.start(
            from_here!(),
            K_CONNECT_RETRY_INTERVAL,
            Box::new(move || {
                if let Some(pool) = pool.upgrade() {
                    pool.on_backup_job_timer_fired(&id);
                }
            }),
        );
        self.with_group(group, |g| g.backup_job_timer = Some(timer));
    }

    /// OnBackupJobTimerFired: a connection that takes this long may be one whose first packet was lost, so another is made beside it,
    /// and the first that stands serves the first request.
    fn on_backup_job_timer_fired(&self, group: &GroupId) {
        let (progress, has_slot, first) = self.with_group(group, |g| {
            let job = g.jobs.first().expect("the timer stops with the last job");
            let first = g.pending.front();
            let first = first.expect("the timer stops with the last request");
            let has_slot = g.has_available_socket_slot();
            (job.progress.get(), has_slot, first.request_info.clone())
        });
        let is_capped = {
            let limits = self.limits.borrow();
            let limit = limits.get(&group.pool());
            limit.is_some_and(|of| of.expandability == SocketPoolExpandability::Capped)
        };
        match progress {
            Progress::Established => {}
            Progress::Connecting if has_slot && !is_capped => self.add_job(group, &first),
            Progress::ResolvingHost | Progress::Connecting => self.start_backup_job_timer(group),
        }
    }

    /// OnAvailableSocketSlot and ProcessPendingRequest: the first request of the group has an idle socket, or a new job where one more
    /// request than there are jobs waits.
    fn on_available_socket_slot(&self, group: &GroupId) {
        let first = {
            let groups = self.groups.borrow();
            let first = groups.get(group).and_then(|g| g.pending.front().cloned());
            let Some(first) = first else {
                drop(groups);
                return self.remove_if_empty(group);
            };
            first
        };
        if let Some((idle, reuse_type)) = self.assign_idle_socket(group) {
            self.with_group(group, |g| g.pop());
            return self.hand_out_socket(
                first,
                idle.socket,
                idle.connection,
                (reuse_type, ConnectTiming::default()),
            );
        }
        if self.with_group(group, |g| g.can_use_additional_socket_slot()) {
            self.create_connect_job(group, &first.request_info);
        }
    }

    /// CheckForStalledSocketGroups: a slot that came free is the group's whose first request has the highest priority of those that
    /// wait for no more than the pool's own limit.
    fn check_for_stalled_socket_groups(&self, pool: &PoolKey) {
        loop {
            let top = {
                let groups = self.groups.borrow();
                let stalled = groups.iter().filter(|(id, group)| {
                    id.pool() == *pool && group.can_use_additional_socket_slot()
                });
                let top = stalled.max_by_key(|(_, group)| {
                    let first = group.pending.front().map(|r| r.priority);
                    (first, Reverse(group.sequence))
                });
                top.map(|(id, group)| (id.clone(), group.jobs.len(), group.pending.len()))
            };
            let Some((group, jobs, requests)) = top else {
                return;
            };
            self.on_available_socket_slot(&group);
            // Without an idle socket and with as many jobs as before it has no room in the pool.
            let groups = self.groups.borrow();
            let of = groups.get(&group);
            if of.is_some_and(|g| g.jobs.len() == jobs && g.pending.len() == requests) {
                return;
            }
        }
    }

    /// What follows on a socket or a job of the group that is gone.
    fn on_socket_released(&self, group: &GroupId) {
        let pool = group.pool();
        self.is_capped(&pool, true);
        self.on_available_socket_slot(group);
        self.check_for_stalled_socket_groups(&pool);
    }

    /// HttpNetworkSession::CloseIdleConnections: the HTTP/2 sessions without a stream, and the sockets that wait for a request.
    pub fn close_idle_connections(&self) {
        self.spdy_session_pool.close_current_idle_sessions();
        for group in self.groups.borrow_mut().values_mut() {
            for mut idle in group.idle.drain(..) {
                idle.socket.disconnect();
            }
        }
        self.groups
            .borrow_mut()
            .retain(|_, group| !group.is_empty());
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

    /// Whether the pool may still state something of `send` to the zone: its request waits.
    pub fn holds(&self, send: u64) -> bool {
        let groups = self.groups.borrow();
        groups.values().any(|g| {
            let others = g.throttled.iter().map(|(r, _)| r);
            let others = others.chain(g.bound.iter().map(|(_, r)| r));
            g.pending.iter().chain(others).any(|r| r.send == send)
        })
    }

    /// The next job whose Connect is to be asked of the zone, a send that it is for, by which the zone knows the peer, and why. One that
    /// nobody waits for any more ends here, where Chrome's goes on to an idle socket: the zone connects for a send alone.
    ///
    /// A WebSocket's waits while another to its host is connecting or in its handshake (WebSocketEndpointLockManager; RFC 6455 §4.1
    /// Client Requirements, step 2).
    ///
    /// Residual. Not covered: that lock is of a host and port in one partition, where Chrome's is of the address they resolve to in the
    /// whole process, and is given up 10 ms after the handshake. The next diff builds: the zone's answer to a Connect waiting while
    /// the address it chose is in a handshake. Absence shows as: two handshakes at once to a server of two names.
    pub fn next_connect(&self) -> Option<(u64, u64, ConnectCause)> {
        loop {
            let job = {
                let mut queue = self.connect_queue.borrow_mut();
                let at = queue.iter().position(|job| !self.is_locked(job))?;
                queue.remove(at).expect("just seen")
            };
            let send = self.with_group(&job.group, |g| {
                let bound = g.bound.iter().find(|(of, _)| Rc::ptr_eq(of, &job));
                if let Some((_, request)) = bound {
                    return Some(request.send);
                }
                let at = g.jobs.iter().position(|of| Rc::ptr_eq(of, &job));
                let at = at.expect("a job that waits for its connection is its group's");
                let request = g.pending.get(at).or(g.pending.front());
                request.map(|r| r.send)
            });
            let Some(send) = send else {
                self.with_group(&job.group, |g| g.remove_job(&job));
                self.job_ended(&job);
                self.on_socket_released(&job.group);
                continue;
            };
            let cause = job.connect_cause.replace(ConnectCause::Job);
            let number = job.number.get().unwrap_or_else(|| {
                self.last_job.set(self.last_job.get() + 1);
                self.last_job.get()
            });
            job.number.set(Some(number));
            let was = self.asked.borrow_mut().insert(number, job.clone());
            assert!(was.is_none(), "a job asks one connection at a time");
            let now = self.now_ticks();
            // The zone finds the address of a proxy, which is no lookup of the request's.
            let is_direct = job.group.proxy_chain.is_direct();
            job.timing.set(ConnectTiming {
                domain_lookup_start: if is_direct { now } else { TimeTicks::default() },
                connect_start: now,
                ..ConnectTiming::default()
            });
            return Some((number, send, cause));
        }
    }

    /// Whether the job of a WebSocket waits for the lock on its host, which the zone's Connects hold from the first on.
    fn is_locked(&self, job: &Rc<ConnectJob>) -> bool {
        let holds = |of: &Rc<ConnectJob>| of.number.get().is_some() && !Rc::ptr_eq(of, job);
        job.group.is_websocket
            && self.with_group(&job.group, |g| {
                let mut jobs = g.jobs.iter().chain(g.bound.iter().map(|(of, _)| of));
                g.lock.strong_count() != 0 || jobs.any(holds)
            })
    }

    /// The zone found the addresses of the host that `job` connects to.
    pub fn on_resolved(&self, job: u64) {
        if let Some(job) = self.asked.borrow().get(&job)
            && job.progress.get() == Progress::ResolvingHost
        {
            job.progress.set(Progress::Connecting);
            self.is_resolved(job);
        }
    }

    /// The lookup of the job's host is over, which one of an address had none of.
    fn is_resolved(&self, job: &ConnectJob) {
        let now = self.now_ticks();
        job.times(|of| {
            if !of.domain_lookup_start.is_null() && of.domain_lookup_end.is_null() {
                (of.domain_lookup_end, of.connect_start) = (now, now);
            }
        });
    }

    /// The zone is told that the job is over, where it knows of it.
    fn job_ended(&self, job: &ConnectJob) {
        if let Some(job) = job.number.get() {
            let ended = PoolNotice::JobEnded { job };
            self.to_zone.borrow_mut().push_back(ended);
        }
    }

    /// What the pool states to the zone, in the order the connections and tunnels stated it.
    pub fn take_notices(&self) -> Vec<PoolNotice> {
        self.to_zone.borrow_mut().drain(..).collect()
    }

    /// The zone's answer to the Connect of `job`: the connected socket with what its TLS carries and a tunnel's
    /// first `Proxy-Authorization`, or why there is none: its connect's net error, which a proxy's connect job
    /// reports as ERR_PROXY_CONNECTION_FAILED (HttpProxyConnectJob's and SOCKSConnectJob's
    /// DoTransportConnectComplete for the chain's first proxy).
    pub fn on_connected(&self, job: u64, socket: Result<Handed<TcpStream>, NoConnection>) {
        let Some(job) = self.asked.borrow_mut().remove(&job) else {
            // The job was given up as the answer came: the connection closes here, and a TLS one's record states its end to the zone.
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
        };
        if socket.is_ok() {
            job.progress.set(Progress::Established);
            self.is_resolved(&job);
        }
        let pool = self.this.clone();
        let on_ready = Box::new(move |t: &Rc<TcpSocket>, write, read| {
            if let Some(pool) = pool.upgrade() {
                pool.on_ready(t, write, read);
            }
        });
        let proxy = &job.group.proxy_chain;
        let tunnels = !proxy.is_direct()
            && proxy.is_get_to_proxy_allowed()
            && (job.group.destination.0 == "https" || job.group.is_websocket);
        let proxy_authorization = match &socket {
            Ok(handed) => handed.proxy_authorization.clone(),
            Err(_) => None,
        };
        assert!(
            tunnels || proxy_authorization.is_none(),
            "the zone computed a Proxy-Authorization for the connection of job {}, which carries no CONNECT",
            job.number()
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
                job.group.destination.0 == "https",
                "the zone offers a TLS session exactly to an https group's connection"
            );
        }
        let transport = match socket {
            Ok(stream) => TcpSocket::new(stream, &self.pump, on_ready),
            Err(no) => {
                assert!(
                    no.error < 0 && no.error != ERR_IO_PENDING,
                    "the zone answered job {}'s connection with {}, which is no error",
                    job.number(),
                    no.error
                );
                *job.refusal.borrow_mut() = Some(no.why);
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
                self.connect_job_failed(&job, error);
                return;
            }
        };
        let socket: Socket = Box::new(TcpClientSocket(transport.clone()));
        if !proxy.is_direct() && !proxy.is_get_to_proxy_allowed() {
            // SOCKSConnectJob: the SOCKS5 handshake to the destination over the proxy's connection.
            let socks = Rc::new(RefCell::new(Socks5ClientSocket::new(
                socket,
                &HostPortPair::new(destination_host(&job.group), job.group.destination.2),
            )));
            let rv = socks.borrow_mut().connect();
            if rv == ERR_IO_PENDING {
                self.live.borrow_mut().push(Live {
                    connection: Connection {
                        transport,
                        tls: None,
                        record,
                    },
                    owner: Owner::Socks(job, socks),
                });
                return;
            }
            self.on_socks_connected(job, socks, transport, record, rv);
            return;
        }
        if tunnels {
            // HttpProxyConnectJob's DoHttpProxyConnect: the CONNECT tunnel to the destination, and the first round's field
            // the zone computed.
            let tunnel = Rc::new(RefCell::new(HttpProxyClientSocket::new(
                socket,
                &job.user_agent,
                &HostPortPair::new(destination_host(&job.group), job.group.destination.2),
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
                    owner: Owner::Tunnel(job, tunnel, timer, TunnelRound::Connect),
                });
                return;
            }
            self.on_tunnel_connected(job, tunnel, transport, record, rv);
            return;
        }
        self.on_nested_connected(job, socket, transport, record);
    }

    /// DoHttpProxyConnectComplete, then SSLConnectJob's DoTunnelConnectComplete: a standing tunnel goes on to
    /// TLS; a 407 parks the tunnel and states its sanitized head to the zone (OnAuthChallenge), whose controller
    /// answers it (`restart_with_auth`, `proxy_auth_failed`); another error fails the job.
    fn on_tunnel_connected(
        &self,
        job: Rc<ConnectJob>,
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
            // OnNeedsProxyAuth and BindRequestToConnectJob: the first request alone hears of the challenge, and without any the
            // job fails.
            let bound = self.with_group(&job.group, |g| {
                let bound = g.bound.iter().find(|(of, _)| Rc::ptr_eq(of, &job));
                if let Some((_, request)) = bound {
                    return Some(request.send);
                }
                let request = g.pop()?;
                g.remove_job(&job);
                let send = request.send;
                g.bound.push((job.clone(), request));
                Some(send)
            });
            let Some(send) = bound else {
                tunnel.borrow_mut().disconnect();
                return self.connect_job_failed(&job, rv);
            };
            self.to_zone
                .borrow_mut()
                .push_back(PoolNotice::ProxyAuthChallenge {
                    job: job.number(),
                    send,
                    head,
                });
            self.live.borrow_mut().push(Live {
                connection: Connection {
                    transport,
                    tls: None,
                    record,
                },
                owner: Owner::TunnelAuth(job, tunnel),
            });
            return;
        }
        if rv != OK {
            self.connect_job_failed(&job, rv);
            return;
        }
        let tunnel = Rc::try_unwrap(tunnel)
            .unwrap_or_else(|_| panic!("a finished tunnel's socket is held once"))
            .into_inner();
        self.on_nested_connected(job, Box::new(tunnel), transport, record);
    }

    /// The parked tunnel of `job`'s challenge, taken out of the live connections; None where no request waits on it any more.
    fn take_challenged(
        &self,
        job: u64,
    ) -> Option<(
        Rc<ConnectJob>,
        Rc<RefCell<HttpProxyClientSocket>>,
        Connection,
    )> {
        if self.abandoned_challenges.borrow_mut().remove(&job) {
            return None;
        }
        let mut live = self.live.borrow_mut();
        let index = live
            .iter()
            .position(|l| matches!(&l.owner, Owner::TunnelAuth(of, _) if of.number() == job))
            .unwrap_or_else(|| panic!("the zone answered a challenge job {job} did not state"));
        let entry = live.remove(index);
        let Owner::TunnelAuth(job, tunnel) = entry.owner else {
            unreachable!("the position found a parked tunnel")
        };
        Some((job, tunnel, entry.connection))
    }

    /// RestartWithAuthCredentials, then DoRestartWithAuth: the zone's answer to `job`'s challenge, the next
    /// CONNECT on the kept connection carrying `proxy_authorization`, under a new tunnel timer.
    pub fn restart_with_auth(&self, job: u64, proxy_authorization: Option<&[u8]>) {
        let Some((job, tunnel, connection)) = self.take_challenged(job) else {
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
                owner: Owner::Tunnel(job, tunnel, timer, TunnelRound::Restart),
            });
            return;
        }
        self.on_restart_with_auth_complete(job, tunnel, connection, rv);
    }

    /// The zone's answer to `job`'s challenge when no round follows: the tunnel fails with `error`, as
    /// DoHttpProxyConnectComplete's result.
    pub fn proxy_auth_failed(&self, job: u64, error: NetError) {
        assert!(
            error < 0 && error != ERR_IO_PENDING,
            "the zone failed job {job}'s tunnel with {error}, which is no error"
        );
        let Some((job, tunnel, _connection)) = self.take_challenged(job) else {
            return;
        };
        tunnel.borrow_mut().disconnect();
        self.connect_job_failed(&job, error);
    }

    /// CancelAuth, the zone's answer to `job`'s challenge when no identity answers it: the tunnel's sanitized
    /// 407 is handed to the transaction as its response (OnNeedsProxyAuth), whose body is never read, and the
    /// tunnel closes.
    pub fn cancel_auth(&self, job: u64) {
        let Some((job, tunnel, _connection)) = self.take_challenged(job) else {
            return;
        };
        let response = tunnel
            .borrow()
            .get_connect_response_info()
            .map(|r| Box::new(r.clone()))
            .expect("a challenged tunnel holds its 407");
        tunnel.borrow_mut().disconnect();
        let request = self.with_group(&job.group, |g| g.remove_bound(&job));
        let request = request.expect("a challenged job is bound to its request");
        self.outcomes
            .borrow_mut()
            .push_back(Outcome::NeedsProxyAuth(request, response));
        self.job_ended(&job);
        self.on_socket_released(&job.group);
    }

    /// DoRestartWithAuthComplete: a connection that cannot carry the next round, or that closed once after the
    /// credentials were sent (the proxy may have timed out while the person chose them), is replaced by a new one
    /// the zone is asked for; any other result is the round's, as DoHttpProxyConnectComplete reads it.
    fn on_restart_with_auth_complete(
        &self,
        job: Rc<ConnectJob>,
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
        if !job.tunnel_restarted.get()
            && [
                ERR_CONNECTION_CLOSED,
                ERR_CONNECTION_RESET,
                ERR_CONNECTION_ABORTED,
                ERR_SOCKET_NOT_CONNECTED,
            ]
            .contains(&result)
        {
            reconnect = true;
            job.tunnel_restarted.set(true);
            cause = ConnectCause::AuthReconnectAfterClose;
        }
        if reconnect {
            tunnel.borrow_mut().disconnect();
            job.connect_cause.set(cause);
            self.connect_queue.borrow_mut().push_back(job);
            return;
        }
        self.on_tunnel_connected(job, tunnel, connection.transport, connection.record, result);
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
        job: Rc<ConnectJob>,
        socks: Rc<RefCell<Socks5ClientSocket>>,
        transport: Rc<TcpSocket>,
        record: Option<Rc<ZoneRecord>>,
        rv: NetError,
    ) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&transport));
        if rv != OK {
            self.connect_job_failed(&job, rv);
            return;
        }
        let socks = Rc::try_unwrap(socks)
            .unwrap_or_else(|_| panic!("a finished handshake's socket is held once"))
            .into_inner();
        self.on_nested_connected(job, Box::new(socks), transport, record);
    }

    /// The transport, or the SOCKS5 tunnel over it, is connected: an https group's connect job goes on to TLS
    /// (ssl_connect_job.cc's DoSSLConnect), under kSSLHandshakeTimeout; any other's is done.
    ///
    fn on_nested_connected(
        &self,
        job: Rc<ConnectJob>,
        nested: Socket,
        transport: Rc<TcpSocket>,
        record: Option<Rc<ZoneRecord>>,
    ) {
        let scheme = job.group.destination.0.as_str();
        if scheme != "https" {
            assert_eq!(scheme, "http", "a group's destination is http or https");
            let connection = Connection {
                transport,
                tls: None,
                record: None,
            };
            self.on_connect_job_complete(&job, Ok((nested, connection)));
            return;
        }
        let record = record.expect("an https connection has its record in the zone");
        let now = self.now_ticks();
        job.times(|of| of.ssl_start = now);
        // Init's lookup is the zone's: the session it found offers here.
        let mut config = if job.group.is_websocket {
            SslConfig::http11_only()
        } else {
            SslConfig::https()
        };
        config.session = record.offered.borrow_mut().take();
        // GetCertVerifyFlags of an SSLConfig whose request sets no LOAD_DISABLE_CERT_NETWORK_FETCHES.
        let tls = Rc::new(RefCell::new(SslClientSocketImpl::new(
            &self.ssl_client_context,
            nested,
            destination_host(&job.group),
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
                owner: Owner::Ssl(job, timer),
            });
            return;
        }
        self.on_ssl_connected(job, connection, rv);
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
        let job = match entry.owner {
            Owner::Ssl(job, _) => {
                entry
                    .connection
                    .tls
                    .expect("a TLS handshake's connection has its TLS layer")
                    .borrow_mut()
                    .disconnect();
                job
            }
            Owner::Tunnel(job, tunnel, ..) => {
                tunnel.borrow_mut().disconnect();
                job
            }
            Owner::Stream(_)
            | Owner::WebSocket(_)
            | Owner::Session(_)
            | Owner::Socks(..)
            | Owner::TunnelAuth(..) => {
                panic!(
                    "a connect job timer's connection is in a TLS handshake or a CONNECT exchange"
                )
            }
        };
        self.connect_job_failed(&job, ERR_TIMED_OUT);
    }

    /// DoSSLConnectComplete: the TLS socket is the job's; a failure a legacy server's handshake gives is
    /// retried once on a new connection; any other failure, a certificate error among them, fails the job.
    fn on_ssl_connected(&self, job: Rc<ConnectJob>, connection: Connection, rv: NetError) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&connection.transport));
        let tls = connection
            .tls
            .clone()
            .expect("a TLS handshake's connection has its TLS layer");
        if rv != OK {
            tls.borrow_mut().disconnect();
            if job.tls_fallback.get()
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
                job.tls_fallback.set(false);
                job.tunnel_restarted.set(false);
                job.connect_cause.set(ConnectCause::Job);
                self.connect_queue.borrow_mut().push_back(job);
                return;
            }
            self.connect_job_failed(&job, rv);
            return;
        }
        self.on_connect_job_complete(&job, Ok((Box::new(SslSocket(tls)), connection)));
    }

    /// OnConnectJobComplete with an error.
    fn connect_job_failed(&self, job: &Rc<ConnectJob>, error: NetError) {
        self.on_connect_job_complete(job, Err(error));
    }

    /// OnConnectJobComplete: the job's socket serves the request that is bound to it, or else the first that waits, and goes idle where
    /// none does. An error fails that one request, and the others keep their jobs.
    fn on_connect_job_complete(
        &self,
        job: &Rc<ConnectJob>,
        result: Result<(Socket, Connection), NetError>,
    ) {
        let request = self.with_group(&job.group, |g| {
            g.remove_bound(job).or_else(|| {
                let request = g.pop();
                let is_its = g.remove_job(job);
                assert!(is_its, "a job that ends is its group's");
                request
            })
        });
        self.job_ended(job);
        let now = self.now_ticks();
        job.times(|of| {
            of.connect_end = now;
            if !of.ssl_start.is_null() {
                of.ssl_end = now;
            }
        });
        match (request, result) {
            (Some(request), Ok((socket, connection))) => {
                let how = (SocketReuseType::Unused, job.timing.get());
                self.hand_out_socket(request, socket, connection, how);
            }
            (None, Ok((mut socket, _))) if job.group.is_websocket => {
                socket.disconnect();
                self.on_socket_released(&job.group);
            }
            (None, Ok((socket, connection))) => {
                let idle = IdleSocket {
                    socket,
                    connection,
                    start_time: Instant::now(),
                };
                self.with_group(&job.group, |g| g.idle.push(idle));
                self.on_available_socket_slot(&job.group);
            }
            (request, Err(error)) => {
                if let Some(request) = request {
                    if let Some(why) = job.refusal.take() {
                        self.refusals.borrow_mut().insert(request.send, why);
                    }
                    let failed = Outcome::Failed(request, error);
                    self.outcomes.borrow_mut().push_back(failed);
                }
                self.on_socket_released(&job.group);
            }
        }
    }

    /// HandOutSocket, to which `run` answers with the stream over it. `how`: with the times of the connect that was for it, or null ones.
    fn hand_out_socket(
        &self,
        request: Rc<Request>,
        socket: Socket,
        connection: Connection,
        how: (SocketReuseType, ConnectTiming),
    ) {
        self.with_group(&request.group, |g| g.active += 1);
        let outcome = match self.create_stream(&request, socket, connection, how) {
            Ok(stream) => Outcome::Ready(request, stream),
            Err(error) => Outcome::Failed(request, error),
        };
        self.outcomes.borrow_mut().push_back(outcome);
    }

    /// Job::DoCreateStream: a stream for `request` over `socket`, whose handle returns it here
    /// (ReleaseSocket). A socket that negotiated h2 carries a new HTTP/2 session, the group's idle sockets closing
    /// for it, unless its key has an available session already, which the stream takes as the socket closes; the
    /// new session's post-insertion checks can fail the request.
    fn create_stream(
        &self,
        request: &Request,
        socket: Socket,
        connection: Connection,
        how: (SocketReuseType, ConnectTiming),
    ) -> Result<Rc<dyn HttpStream>, NetError> {
        let protocol = socket.get_negotiated_protocol();
        request.negotiated_protocol.set(protocol);
        let pool = self.this.clone();
        let group = request.group.clone();
        let released = connection.clone();
        let mut handle = StreamSocketHandle::from_pool(
            socket,
            how.0,
            Box::new(move |socket| {
                if let Some(pool) = pool.upgrade() {
                    pool.release_socket(&group, socket, released);
                }
            }),
        );
        handle.set_connect_timing(how.1);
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
        let Some(helper) = &request.request_info.websocket else {
            return Ok(stream);
        };
        let lock = Rc::new(EndpointLock);
        self.with_group(&request.group, |g| g.lock = Rc::downgrade(&lock));
        Ok(WebSocketBasicHandshakeStream::new(
            stream,
            lock,
            self.this.clone(),
            helper.clone(),
        ))
    }

    /// WebSocketBasicHandshakeStream::Upgrade's end for the connection: `stream`'s is `channel`'s from now on, and the
    /// host's next handshake may begin (UnlockEndpoint).
    pub fn set_websocket_channel(&self, stream: &Rc<Stream>, channel: Weak<WebSocketChannel>) {
        let mut live = self.live.borrow_mut();
        let is_its = |of: &&mut Live| match &of.owner {
            Owner::Stream(of) => std::ptr::eq(of.as_ptr(), Rc::as_ptr(stream)),
            _ => false,
        };
        let entry = live.iter_mut().find(is_its);
        let entry = entry.expect("a handshake's connection is live until its stream lets go of it");
        entry.owner = Owner::WebSocket(channel);
    }

    /// CloseIdleSocketsInGroup: every idle socket of `group` closes.
    fn close_idle_sockets_in_group(&self, group: &GroupId) {
        let idle = self.with_group(group, |g| std::mem::take(&mut g.idle));
        for mut idle in idle {
            idle.socket.disconnect();
        }
    }

    /// The HTTP/2 session that a request of `group` takes a stream on, where one stands: a WebSocket one whose server allows it.
    fn available_session(&self, group: &GroupId) -> Option<WeakPtr<SpdySession>> {
        let is_secure = group.destination.0 == "https";
        let key = is_secure.then(|| spdy_session_key(group))?;
        let session = self.spdy_session_pool.find_available_session(&key)?;
        let allows = |of: Rc<SpdySession>| of.support_websocket();
        (!group.is_websocket || session.get().is_some_and(allows)).then_some(session)
    }

    fn serve_over(&self, request: Rc<Request>, session: &WeakPtr<SpdySession>) {
        request.negotiated_protocol.set(Some(NextProto::Http2));
        let stream: Rc<dyn HttpStream> = match &request.request_info.websocket {
            Some(helper) => WebSocketHttp2HandshakeStream::new(session.clone(), helper.clone()),
            None => SpdyHttpStream::new(session),
        };
        self.outcomes
            .borrow_mut()
            .push_back(Outcome::Ready(request, stream));
    }

    /// SpdySessionPool::UpdatePendingRequests: each request waiting in a group whose key has an available session takes a stream on it
    /// (Job::OnSpdySessionAvailable), and its ResetAndCloseSocket gives up the oldest of the group's jobs with it, unless there are
    /// no more jobs than requests left. One whose tunnel was challenged waits for that alone (OnNeedsProxyAuthCallback).
    fn serve_from_available_sessions(&self) {
        let waits = |(id, group): (&GroupId, &Group)| {
            let is_waited_for = !group.pending.is_empty() || !group.throttled.is_empty();
            is_waited_for.then(|| (group.sequence, id.clone()))
        };
        let mut groups: Vec<_> = self.groups.borrow().iter().filter_map(waits).collect();
        groups.sort_by_key(|(sequence, _)| *sequence);
        for (_, group) in groups {
            let Some(session) = self.available_session(&group) else {
                continue;
            };
            while let Some((request, given_up)) = self.with_group(&group, |g| {
                if let Some(request) = g.pop() {
                    let is_over = g.jobs.len() > g.pending.len();
                    return Some((request, is_over.then(|| g.jobs[0].clone())));
                }
                Some((g.throttled.pop()?.0, None))
            }) {
                if let Some(job) = given_up {
                    self.cancel_connect_job(&job);
                }
                self.serve_over(request, &session);
            }
            self.on_socket_released(&group);
        }
    }

    /// CancelRequest, of those whose transaction is gone: a bound one's job ends with it. Another's goes on, for whichever waits then or
    /// to be idle, unless the pool is capped and there are more jobs than requests.
    fn drop_cancelled_requests(&self) {
        let mut touched = Vec::new();
        for (id, group) in self.groups.borrow_mut().iter_mut() {
            let count = group.pending.len();
            group.pending.retain(|r| !r.cancelled.get());
            group.throttled.retain(|(r, _)| !r.cancelled.get());
            group.settle_backup_job_timer();
            let is_over = |of: &mut (Rc<ConnectJob>, Rc<Request>)| of.1.cancelled.get();
            let bound: Vec<_> = group.bound.extract_if(.., is_over).collect();
            if !bound.is_empty() || group.pending.len() < count {
                let jobs: Vec<_> = bound.into_iter().map(|(job, _)| job).collect();
                touched.push((group.sequence, id.clone(), jobs));
            }
        }
        touched.sort_by_key(|(sequence, ..)| *sequence);
        for (_, group, jobs) in touched {
            jobs.iter().for_each(|job| self.cancel_connect_job(job));
            let limit = |of: &PoolLimit| of.expandability == SocketPoolExpandability::Capped;
            let limits = self.limits.borrow();
            let is_capped = limits.get(&group.pool()).is_some_and(limit);
            drop(limits);
            let surplus = self.with_group(&group, |g| {
                (is_capped && g.jobs.len() > g.pending.len()).then(|| g.jobs[0].clone())
            });
            if let Some(job) = &surplus {
                self.cancel_connect_job(job);
            }
            if surplus.is_some() || !jobs.is_empty() {
                self.on_socket_released(&group);
            }
        }
    }

    /// Lets the throttled requests go on whose blocking request came to its end without a session, or to a challenge.
    fn resume_unblocked(&self) {
        let waits = |(id, group): (&GroupId, &Group)| {
            let is_free = !group.throttled.is_empty() && !group.is_blocked();
            is_free.then(|| (group.sequence, id.clone()))
        };
        let mut groups: Vec<_> = self.groups.borrow().iter().filter_map(waits).collect();
        groups.sort_by_key(|(sequence, _)| *sequence);
        for (_, group) in groups {
            self.resume(&group, |_| true);
        }
    }

    /// The end of a job that nobody wants, wherever it is: queued for the zone, out to it, or in a handshake. What the zone connects
    /// for it closes as it comes.
    fn cancel_connect_job(&self, job: &Rc<ConnectJob>) {
        self.with_group(&job.group, |g| g.remove_job(job));
        self.job_ended(job);
        let mut queue = self.connect_queue.borrow_mut();
        if let Some(index) = queue.iter().position(|of| Rc::ptr_eq(of, job)) {
            queue.remove(index);
            return;
        }
        drop(queue);
        if job
            .number
            .get()
            .is_some_and(|of| self.asked.borrow_mut().remove(&of).is_some())
        {
            return;
        }
        let entry = {
            let mut live = self.live.borrow_mut();
            let index = live
                .iter()
                .position(|l| match &l.owner {
                    Owner::Socks(of, _)
                    | Owner::Ssl(of, _)
                    | Owner::Tunnel(of, ..)
                    | Owner::TunnelAuth(of, _) => Rc::ptr_eq(of, job),
                    Owner::Stream(_) | Owner::WebSocket(_) | Owner::Session(_) => false,
                })
                .expect("a job is queued, out to the zone or in a handshake");
            live.remove(index)
        };
        if let Some(tls) = &entry.connection.tls {
            tls.borrow_mut().disconnect();
        }
        match &entry.owner {
            Owner::Tunnel(_, tunnel, ..) => tunnel.borrow_mut().disconnect(),
            Owner::TunnelAuth(_, tunnel) => {
                tunnel.borrow_mut().disconnect();
                self.abandoned_challenges.borrow_mut().insert(job.number());
            }
            Owner::Socks(..)
            | Owner::Ssl(..)
            | Owner::Stream(_)
            | Owner::WebSocket(_)
            | Owner::Session(_) => {}
        }
    }

    /// ReleaseSocket: a socket connected with nothing unread goes idle; any other closes.
    fn release_socket(&self, group: &GroupId, mut socket: Socket, connection: Connection) {
        self.live
            .borrow_mut()
            .retain(|l| !l.connection.is(&connection.transport));
        let is_idle = !group.is_websocket && socket.is_connected_and_idle();
        self.with_group(group, |g| {
            assert!(g.active > 0, "a released socket was handed out");
            g.active -= 1;
        });
        if is_idle {
            let idle = IdleSocket {
                socket,
                connection,
                start_time: Instant::now(),
            };
            self.with_group(group, |g| g.idle.push(idle));
        } else {
            socket.disconnect();
        }
        self.on_socket_released(group);
    }

    /// AssignIdleSocketToRequest: the newest used idle socket, else the oldest unused one; unusable ones close.
    fn assign_idle_socket(&self, group: &GroupId) -> Option<(IdleSocket, SocketReuseType)> {
        self.with_group(group, |group| {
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
        })
    }

    /// Goes on with what came since: requests that are gone, sessions that stand, the TLS layers' tasks; and hands every stream or
    /// failure to its transaction. Whether anything was handed over, after which the caller runs this again.
    pub fn run(&self) -> bool {
        self.drop_cancelled_requests();
        self.serve_from_available_sessions();
        self.resume_unblocked();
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
                    if let (Some(t), false) = (request.delegate.upgrade(), request.cancelled.get())
                    {
                        t.on_stream_failed(error, request.group.proxy_chain.clone());
                    }
                }
                Outcome::NeedsProxyAuth(request, response) => {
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
            Owner::WebSocket(channel) => {
                if let Some(rv) = write
                    && let Some(channel) = channel.upgrade()
                {
                    channel.on_write_complete(rv);
                }
                if read && let Some(channel) = channel.upgrade() {
                    channel.on_read_ready(OK);
                }
            }
            Owner::Session(_) => unreachable!("an HTTP/2 session runs over a TLS layer"),
            Owner::Socks(job, socks) => {
                let mut done = None;
                if let Some(rv) = write {
                    done = socks.borrow_mut().on_transport_write_complete(rv);
                }
                if done.is_none() && read {
                    done = socks.borrow_mut().on_transport_read_ready(OK);
                }
                if let Some(rv) = done {
                    self.on_socks_connected(job, socks, transport.clone(), connection.record, rv);
                }
            }
            Owner::Tunnel(job, tunnel, _timer, round) => {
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
                        job,
                        tunnel,
                        transport.clone(),
                        connection.record,
                        rv,
                    ),
                    (Some(rv), TunnelRound::Restart) => {
                        self.on_restart_with_auth_complete(job, tunnel, connection, rv)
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
            Owner::Ssl(job, _timer) => {
                assert!(
                    completions.read.is_none() && completions.write.is_none(),
                    "a socket in its handshake has no read or write of its owner's"
                );
                if let Some(rv) = completions.connect {
                    self.on_ssl_connected(job, connection, rv);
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
            Owner::WebSocket(channel) => {
                if let Some(rv) = completions.read
                    && let Some(channel) = channel.upgrade()
                {
                    channel.on_read_ready(rv);
                }
                if let Some(rv) = completions.write
                    && let Some(channel) = channel.upgrade()
                {
                    channel.on_write_complete(rv);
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

    /// A whole reply.
    #[derive(Debug, PartialEq)]
    struct Answer {
        status: u16,
        connection_info: HttpConnectionInfo,
        headers: Vec<(Vec<u8>, Vec<u8>)>,
        body: Vec<u8>,
    }

    trait Answers {
        /// The reply or the error of a job that is done, which ends with that.
        fn take_answer(&self) -> Option<Result<Answer, NetError>>;
    }

    impl Answers for UrlRequestHttpJob {
        fn take_answer(&self) -> Option<Result<Answer, NetError>> {
            let done = self.done()?;
            let head = self.head();
            self.end();
            Some(match done {
                OK => {
                    let head = head.expect("a job that ended OK read its head");
                    Ok(Answer {
                        status: head.status,
                        connection_info: head.connection_info,
                        headers: head.headers,
                        body: self.take_body(),
                    })
                }
                error => Err(error),
            })
        }
    }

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
                is_websocket: false,
            },
            request_info: Rc::new(HttpRequestInfo {
                url: Url::parse(&format!("{scheme}://example.test/"), None).expect("an address"),
                method: b"GET".to_vec(),
                extra_headers: Default::default(),
                upload_data_stream: None,
                priority_incremental: false,
                privacy_mode: PrivacyMode::Disabled,
                websocket: None,
            }),
            priority: RequestPriority::Medium,
            supports_spdy: false,
            delegate: Weak::new(),
            cancelled: Rc::new(Cell::new(false)),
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
        let (job, of, why) = pool.next_connect().expect("a job asks a connection");
        assert_eq!((of, why), (send, cause));
        pool.on_connected(
            job,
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
        assert_eq!(pool.next_connect().map(|(_, send, _)| send), None);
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
            assert_eq!(pool.next_connect().map(|(_, send, _)| send), Some(1));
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
            assert_eq!(pool.next_connect().map(|(_, send, _)| send), None);
        }
    }

    /// The jobs that ask the zone a connection now, each with its number and its send.
    fn asks(pool: &Pool) -> Vec<(u64, u64)> {
        let asks = std::iter::from_fn(|| pool.next_connect());
        asks.map(|(job, send, _)| (job, send)).collect()
    }

    /// The zone's connection for a job, over which nothing is spoken: the server's end.
    fn stands(pool: &Pool, job: u64) -> std::net::TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let socket = std::net::TcpStream::connect(listener.local_addr().unwrap());
        let socket = socket.expect("connects");
        socket.set_nonblocking(true).expect("non-blocking");
        let handed = Handed {
            socket,
            tls: Tls::Cleartext,
            proxy_authorization: None,
        };
        pool.on_connected(job, Ok(handed));
        listener.accept().expect("the client connected").0
    }

    /// The sends that a stream was made for, whose sockets stay handed out.
    fn served(pool: &Pool) -> Vec<(u64, Rc<dyn HttpStream>)> {
        let outcomes = pool.outcomes.borrow_mut().drain(..).collect::<Vec<_>>();
        let served = outcomes.into_iter().map(|of| match of {
            Outcome::Ready(request, stream) => (request.send, stream),
            _ => panic!("a connection that stands fails nobody"),
        });
        served.collect()
    }

    fn request_of(host: &str, send: u64, priority: RequestPriority) -> Rc<Request> {
        let of = request_for("http", send);
        let mut group = of.group.clone();
        group.destination.1 = host.to_owned();
        Rc::new(Request {
            send,
            group,
            request_info: of.request_info.clone(),
            priority,
            supports_spdy: false,
            delegate: Weak::new(),
            cancelled: Rc::default(),
            negotiated_protocol: Rc::default(),
        })
    }

    /// TransportClientSocketPool's limits: each host's connections are asked for beside those of every other, six to a host and no
    /// more than the pool's cap with what it draws beyond that, and one that is over makes room for the next.
    #[test]
    fn connections_are_made_beside_each_other() {
        let pool = pool();
        for send in 1..=8 {
            pool.request_socket(request_of("a.test", send, RequestPriority::Medium));
        }
        pool.request_socket(request_of("b.test", 9, RequestPriority::Medium));
        let sends = |pool: &Pool| asks(pool).into_iter().map(|of| of.1).collect::<Vec<_>>();
        assert_eq!(sends(&pool), [1, 2, 3, 4, 5, 6, 9]);
        let refused = || NoConnection {
            error: ERR_CONNECTION_REFUSED,
            why: "refused".to_owned(),
        };
        pool.on_connected(3, Err(refused()));
        assert_eq!(take_failure(&pool), Some(ERR_CONNECTION_REFUSED));
        assert_eq!(sends(&pool), [7], "a job that failed makes room for one");
        for send in 10..700 {
            let host = format!("h{send}.test");
            pool.request_socket(request_of(&host, send, RequestPriority::Medium));
        }
        let count = asks(&pool).len() + 7;
        assert!((256..=512).contains(&count), "{count} connections");
    }

    /// Late binding: the connection that stands first is the first request's by priority, whichever began it.
    #[test]
    fn a_connection_serves_the_first_request() {
        let pool = pool();
        pool.request_socket(request_of("a.test", 1, RequestPriority::Low));
        pool.request_socket(request_of("a.test", 2, RequestPriority::Highest));
        assert_eq!(asks(&pool).len(), 2);
        let _server_1 = stands(&pool, 1);
        let first = served(&pool);
        assert_eq!(first.iter().map(|of| of.0).collect::<Vec<_>>(), [2]);
        let _server_2 = stands(&pool, 2);
        let second = served(&pool);
        assert_eq!(second.iter().map(|of| of.0).collect::<Vec<_>>(), [1]);
        let over = pool.take_notices();
        assert_eq!(
            over,
            [1, 2].map(|job| PoolNotice::JobEnded { job }),
            "the zone keeps nothing of a job that is over"
        );
    }

    /// The zone hears of jobs by ever greater numbers, also where one that began before waited for the lock on its host.
    #[test]
    fn a_job_that_waited_has_the_next_number() {
        let pool = pool();
        for (send, is_websocket) in [(1, true), (2, true), (3, false)] {
            let request = request_of("a.test", send, RequestPriority::Medium);
            let mut request = Rc::into_inner(request).expect("nobody else has it");
            request.group.is_websocket = is_websocket;
            pool.request_socket(Rc::new(request));
        }
        assert_eq!(asks(&pool), [(1, 1), (2, 3)]);
        pool.on_connected(
            1,
            Err(NoConnection {
                error: ERR_CONNECTION_REFUSED,
                why: "refused".to_owned(),
            }),
        );
        assert_eq!(asks(&pool), [(3, 2)]);
    }

    /// ClientSocketPoolBaseTest's BackupSocketConnect and BackupSocketWaitForHostResolution: 250 ms after a host's first job began, and
    /// not while its name resolves, another is made beside it. The first that stands serves the request, and the other is idle.
    #[test]
    fn a_slow_connection_has_another_beside_it() {
        let pool = pool();
        pool.request_socket(request_of("a.test", 1, RequestPriority::Medium));
        assert_eq!(asks(&pool), [(1, 1)]);
        let passes = |ms| {
            pool.task_runner
                .fast_forward_by(TimeDelta::from_milliseconds(ms));
        };
        passes(260);
        assert_eq!(asks(&pool), [], "its name is not resolved");
        pool.on_resolved(1);
        passes(230);
        assert_eq!(asks(&pool), []);
        passes(20);
        assert_eq!(asks(&pool), [(2, 1)]);
        passes(1000);
        assert_eq!(asks(&pool), [], "there is one of them");
        let _server_2 = stands(&pool, 2);
        assert_eq!(served(&pool).len(), 1);
        let _server_1 = stands(&pool, 1);
        assert!(served(&pool).is_empty());
        pool.request_socket(request_of("a.test", 2, RequestPriority::Medium));
        assert_eq!(asks(&pool), [], "the other one serves the next request");
        assert_eq!(served(&pool).len(), 1);
    }

    /// HttpStreamFactoryTest's RequestHttp2Stream rows of the throttle: to a host that is known to speak HTTP/2 one connection is made,
    /// and the others wait for its session, for 300 ms, or until it fails.
    #[test]
    fn a_host_of_http2_has_one_connection_first() {
        let known = |send| {
            let of = https_request(send);
            Rc::new(Request {
                send,
                group: of.group.clone(),
                request_info: of.request_info.clone(),
                priority: RequestPriority::Medium,
                supports_spdy: true,
                delegate: Weak::new(),
                cancelled: Rc::default(),
                negotiated_protocol: Rc::default(),
            })
        };
        let pool = pool();
        for send in 1..=3 {
            pool.request_socket(known(send));
        }
        pool.run();
        assert_eq!(asks(&pool), [(1, 1)]);
        let passes = |ms| {
            pool.task_runner
                .fast_forward_by(TimeDelta::from_milliseconds(ms));
        };
        passes(299);
        assert_eq!(asks(&pool), []);
        passes(1);
        assert_eq!(asks(&pool), [(2, 2), (3, 3)]);

        let pool = self::pool();
        for send in 1..=3 {
            pool.request_socket(known(send));
        }
        assert_eq!(asks(&pool), [(1, 1)]);
        let refused = NoConnection {
            error: ERR_CONNECTION_REFUSED,
            why: "refused".to_owned(),
        };
        pool.on_connected(1, Err(refused));
        pool.run();
        assert_eq!(asks(&pool), [(2, 2), (3, 3)]);
        pool.request_socket(known(4));
        assert_eq!(asks(&pool), [(4, 4)], "nobody blocks it");
        pool.request_socket(known(5));
        assert_eq!(asks(&pool), [], "the last one does");
    }

    /// A job whose request is gone runs on where its Connect is out, and is none where it is not.
    #[test]
    fn a_job_that_nobody_waits_for() {
        let pool = pool();
        let request = request_of("a.test", 1, RequestPriority::Medium);
        pool.request_socket(request.clone());
        request.cancelled.set(true);
        pool.run();
        assert!(!pool.holds(1));
        assert_eq!(asks(&pool), []);
        let request = request_of("a.test", 2, RequestPriority::Medium);
        pool.request_socket(request.clone());
        assert_eq!(asks(&pool), [(1, 2)]);
        request.cancelled.set(true);
        pool.run();
        let _server = stands(&pool, 1);
        pool.request_socket(request_of("a.test", 3, RequestPriority::Medium));
        assert_eq!(served(&pool).len(), 1, "it was idle");
        assert_eq!(asks(&pool), []);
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
            websocket: None,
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
            false,
            ProxyChain::direct(),
            None,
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
            pool.next_connect().map(|(_, send, _)| send),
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
                    PoolNotice::JobEnded { .. } => {}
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
            pool.next_connect().map(|(_, send, _)| send),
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
            pool.next_connect().map(|(_, send, _)| send),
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
            false,
            ProxyChain::single(crate::base::proxy_server::ProxyServer::new(
                crate::base::proxy_server::Scheme::Http,
                HostPortPair::new("proxy.test", 3128),
            )),
            None,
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
        assert_eq!(pool.next_connect().map(|(_, send, _)| send), Some(7));
        let refused = NoConnection {
            error: ERR_CONNECTION_REFUSED,
            why: "refused".into(),
        };
        pool.on_connected(1, Err(refused));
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
            let heads: Vec<(u64, Vec<u8>)> = pool
                .take_notices()
                .into_iter()
                .filter_map(|m| match m {
                    PoolNotice::ProxyAuthChallenge {
                        job,
                        send: of,
                        head,
                    } if of == send => Some((job, head)),
                    _ => None,
                })
                .collect();
            let [(job, head)] = heads.as_slice() else {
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
            pool.restart_with_auth(*job, self.round().as_deref());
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
        pool.proxy_auth_failed(1, ERR_PROXY_AUTH_UNSUPPORTED);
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
        pool.cancel_auth(1);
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
        assert_eq!(pool.next_connect().map(|(_, send, _)| send), None);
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
            pool.next_connect().map(|(_, send, _)| send),
            None,
            "a timeout is not retried"
        );
        assert!(
            matches!(
                pool.take_notices().as_slice(),
                [
                    PoolNotice::JobEnded { job: 1 },
                    PoolNotice::Released { connection: 6 }
                ]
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
        assert_eq!(pool.next_connect().map(|(_, send, _)| send), None);
    }
}
