//! Chromium net/socket/transport_client_socket_pool.cc at 155.0.8059.84 for the network process: each group's
//! idle connections, its six-socket limit (client_socket_pool_manager.cc's g_max_sockets_per_group), and the
//! requests waiting for one, which make HTTP/1.x streams (HttpBasicStream) for HttpNetworkTransaction. A group is
//! ClientSocketPool::GroupId's destination and privacy mode, the Send's partition as its network anonymization
//! key, and its proxy chain. A new connection is the zone's: the pool asks it a Connect for the send, one at a
//! time (broker.rs), and runs the connect job's handshakes over it, a SOCKS5 proxy's and an https group's TLS.
//!
//! The pool keeps the connections a stream or a handshake waits on: each one's pump watcher (tcp_client_socket.rs)
//! reports its readiness here, and it reaches its user, through the TLS layer where there is one.
//!
//! Named residual. Not covered: late binding (a connection the zone made for one request serves that request,
//! where Chrome's goes to the group's first), request priority (pending requests are served in arrival order),
//! and the pool-wide limits (256 sockets, 128 per proxy chain). Next diff: the pending requests ordered by the
//! RequestPriority the Send carries. Absence shows as a high-priority request waiting behind earlier low-priority
//! ones of its group, where Chrome's would not.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::net::TcpStream;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::privacy_mode::PrivacyMode;
use apiclient_net_stack::base::proxy_chain::ProxyChain;
use apiclient_net_stack::base::request_priority::RequestPriority;
use apiclient_net_stack::base::single_thread_task_runner::SingleThreadTaskRunner;
use apiclient_net_stack::base::time::{Clock, Time, TimeDelta, TimeTicks};
use apiclient_net_stack::base::timer::OneShotTimer;
use apiclient_net_stack::from_here;
use apiclient_net_stack::http::http_basic_stream::HttpBasicStream;
use apiclient_net_stack::http::http_network_transaction::{
    HttpNetworkTransaction, HttpStreamFactory, HttpStreamRequest,
};
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::socket::socks5_client_socket::Socks5ClientSocket;
use apiclient_net_stack::socket::ssl_client_socket_impl::{
    Completions, ConnectionInputs, SslClientContext, SslClientSocketImpl,
};
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use apiclient_net_stack::ssl::ssl_config::{NextProto, SslConfig};
use apiclient_net_stack::ssl::ssl_info::SslInfo;

use apiclient_net::protocol::{FromProcess, Tls};
use apiclient_net_stack::ssl::ssl_session::SslSession;
use apiclient_net_stack::ssl::ssl_session_asn1::{ssl_session_from_bytes, ssl_session_to_bytes};

use crate::message_pump_epoll::MessagePumpEpoll;
use crate::tcp_client_socket::{TcpClientSocket, Transport};

pub type Socket = Box<dyn StreamSocket>;
pub type Stream = HttpBasicStream<Socket>;

/// g_max_sockets_per_group for the normal pool.
const K_MAX_SOCKETS_PER_GROUP: usize = 6;
/// ClientSocketPool::used_idle_socket_timeout.
const K_USED_IDLE_SOCKET_TIMEOUT: Duration = Duration::from_secs(300);
/// ClientSocketPoolManager::unused_idle_socket_timeout (kPreconnectIntervalSec).
const K_UNUSED_IDLE_SOCKET_TIMEOUT: Duration = Duration::from_secs(60);
/// ssl_connect_job.cc's kSSLHandshakeTimeout: the time SSLConnectJob allows the TLS handshake, its timer's only
/// run (DoSSLConnect's ResetTimer).
const K_SSL_HANDSHAKE_TIMEOUT: TimeDelta = TimeDelta::from_seconds(30);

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
}

/// A connection the loop waits on: the zone's socket, and the TLS layer over it for an https group.
#[derive(Clone)]
struct Connection {
    transport: Rc<Transport>,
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
    to_zone: Rc<RefCell<VecDeque<FromProcess>>>,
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
            self.to_zone.borrow_mut().push_back(FromProcess::Sessions {
                connection: self.connection,
                sessions: sessions.iter().map(ssl_session_to_bytes).collect(),
            });
        }
    }
}

impl Drop for ZoneRecord {
    fn drop(&mut self) {
        self.flush();
        self.to_zone.borrow_mut().push_back(FromProcess::Released {
            connection: self.connection,
        });
    }
}

impl Connection {
    fn is(&self, transport: &Rc<Transport>) -> bool {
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
    Socks(Rc<Request>, Rc<RefCell<Socks5ClientSocket>>),
    /// The connection's TLS handshake, for this request, and ConnectJob's timer over it, which the entry's drop
    /// stops.
    Ssl(Rc<Request>, Rc<OneShotTimer>),
}

struct Live {
    connection: Connection,
    owner: Owner,
}

/// What the pool hands a transaction, once no borrow of the pool is held.
enum Outcome {
    Ready(Rc<Request>, Rc<Stream>),
    Failed(Rc<Request>, NetError),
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
    clock_start: Instant,
    /// The loop's pump, which each connection's watchers register on.
    pump: Rc<MessagePumpEpoll>,
    /// The loop's task runner, which runs the connect jobs' timers.
    task_runner: Rc<SingleThreadTaskRunner>,
    ssl_client_context: Rc<SslClientContext>,
    /// What each TLS connection reads from its environment.
    connection_inputs: Box<dyn Fn() -> ConnectionInputs>,
    /// The Sessions and Released messages the connections' records stated, for the loop to send.
    to_zone: Rc<RefCell<VecDeque<FromProcess>>>,
}

/// HttpStreamRequest: cancelled when the transaction drops it.
struct PoolRequest(Rc<Cell<bool>>);

impl HttpStreamRequest for PoolRequest {
    fn negotiated_protocol(&self) -> Option<NextProto> {
        None
    }
}

impl Drop for PoolRequest {
    fn drop(&mut self) {
        self.0.set(true);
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
        self.pool.request_socket(Rc::new(Request {
            send: self.send,
            group: self.group.clone(),
            request_info: request_info.clone(),
            delegate,
            cancelled: cancelled.clone(),
            connecting: Cell::new(false),
            tls_fallback: Cell::new(true),
        }));
        Box::new(PoolRequest(cancelled))
    }
}

impl Pool {
    /// A pool whose connections are watched on `pump`, whose timers run on `task_runner`, and whose TLS
    /// connections share `ssl_client_context`, each reading `connection_inputs`.
    pub fn new(
        pump: Rc<MessagePumpEpoll>,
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
            clock_start: Instant::now(),
            pump,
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

    /// The send whose Connect is to be asked of the zone now: one at a time, the zone answering each before
    /// the next.
    pub fn next_connect(&self) -> Option<u64> {
        let mut asked = self.asked.borrow_mut();
        if asked.is_some() {
            return None;
        }
        let request = self.connect_queue.borrow_mut().pop_front()?;
        let send = request.send;
        *asked = Some(request);
        Some(send)
    }

    /// The Sessions and Released messages to send the zone, in the order the connections stated them.
    pub fn take_zone_messages(&self) -> Vec<FromProcess> {
        self.to_zone.borrow_mut().drain(..).collect()
    }

    /// The zone's answer to the Connect for `send`: the connected socket with what its TLS carries, or why there
    /// is none.
    pub fn on_connected(&self, send: u64, socket: Result<(TcpStream, Tls), String>) {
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
        let pool = self.this.clone();
        let on_ready = Box::new(move |t: &Rc<Transport>, write, read| {
            if let Some(pool) = pool.upgrade() {
                pool.on_ready(t, write, read);
            }
        });
        let (socket, record) = match socket {
            Ok((
                stream,
                Tls::Offer {
                    connection,
                    session,
                },
            )) => {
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
            Ok((stream, Tls::Cleartext)) => (Ok(stream), None),
            Err(why) => (Err(why), None),
        };
        assert_eq!(
            record.is_some() || socket.is_err(),
            request.group.destination.0 == "https",
            "the zone offers a TLS session exactly to an https send's connection"
        );
        let transport = match socket {
            Ok(stream) => Transport::new(stream, &self.pump, on_ready),
            Err(why) => {
                self.refusals.borrow_mut().insert(send, why);
                Err(ERR_CONNECTION_FAILED)
            }
        };
        let transport = match transport {
            Ok(t) => t,
            Err(error) => {
                self.connect_job_failed(request, error);
                return;
            }
        };
        let socket: Socket = Box::new(TcpClientSocket(transport.clone()));
        let proxy = &request.group.proxy_chain;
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
        self.on_nested_connected(request, socket, transport, record);
    }

    fn on_socks_connected(
        &self,
        request: Rc<Request>,
        socks: Rc<RefCell<Socks5ClientSocket>>,
        transport: Rc<Transport>,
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
    /// Named residual. Not covered: SSLConnectJob's CONNECT tunnel through an HTTP proxy (HttpProxyConnectJob),
    /// and an h2 connection's SpdySession. Next diff: the SpdySession over the TLS socket. Absence shows as a
    /// panic, unreachable while the zone sends TLS to curl.
    fn on_nested_connected(
        &self,
        request: Rc<Request>,
        nested: Socket,
        transport: Rc<Transport>,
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
        assert!(
            request.group.proxy_chain.is_direct()
                || !request.group.proxy_chain.is_get_to_proxy_allowed(),
            "an https request through an HTTP proxy needs HttpProxyConnectJob's CONNECT tunnel, which is unbuilt"
        );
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
            let timer = Rc::new(OneShotTimer::new(&self.task_runner));
            let (pool, transport) = (self.this.clone(), Rc::downgrade(&connection.transport));
            timer.start(
                from_here!(),
                K_SSL_HANDSHAKE_TIMEOUT,
                Box::new(move || {
                    if let (Some(pool), Some(transport)) = (pool.upgrade(), transport.upgrade()) {
                        pool.on_ssl_timeout(&transport);
                    }
                }),
            );
            self.live.borrow_mut().push(Live {
                connection,
                owner: Owner::Ssl(request, timer),
            });
            return;
        }
        self.on_ssl_connected(request, connection, rv);
    }

    /// ConnectJob::OnTimeout during the handshake: the job's socket goes and its request fails with ERR_TIMED_OUT,
    /// which no legacy fallback retries (the timer completes the job past DoSSLConnectComplete).
    fn on_ssl_timeout(&self, transport: &Rc<Transport>) {
        let entry = {
            let mut live = self.live.borrow_mut();
            let index = live
                .iter()
                .position(|l| l.connection.is(transport))
                .expect("a running handshake timer's connection is live");
            live.remove(index)
        };
        let Owner::Ssl(request, _) = entry.owner else {
            panic!("a handshake timer's connection is in its handshake");
        };
        entry
            .connection
            .tls
            .expect("a TLS handshake's connection has its TLS layer")
            .borrow_mut()
            .disconnect();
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
                // ResetStateForRestart, then the transport connect again: the zone is asked a new connection.
                request.tls_fallback.set(false);
                self.connect_queue.borrow_mut().push_back(request);
                return;
            }
            self.connect_job_failed(request, rv);
            return;
        }
        let protocol = tls.borrow().negotiated_protocol();
        assert_ne!(
            protocol,
            Some(NextProto::Http2),
            "the server negotiated h2, whose SpdySession over this socket is unbuilt"
        );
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
        let stream = self.hand_out(&request, socket, connection, SocketReuseType::Unused);
        self.outcomes
            .borrow_mut()
            .push_back(Outcome::Ready(request, stream));
    }

    fn group_mut(&self, group: &GroupId, f: impl FnOnce(&mut Group)) {
        f(self
            .groups
            .borrow_mut()
            .get_mut(group)
            .expect("the group stands while it has a socket or a request"));
    }

    /// HandOutSocket: a stream over `socket`, whose handle returns it here (ReleaseSocket).
    fn hand_out(
        &self,
        request: &Request,
        socket: Socket,
        connection: Connection,
        reuse_type: SocketReuseType,
    ) -> Rc<Stream> {
        let pool = self.this.clone();
        let group = request.group.clone();
        let released = connection.clone();
        let handle = StreamSocketHandle::from_pool(
            socket,
            reuse_type,
            Box::new(move |socket| {
                if let Some(pool) = pool.upgrade() {
                    pool.release_socket(&group, socket, released);
                }
            }),
        );
        let is_for_get_to_http_proxy = request.group.proxy_chain.is_get_to_proxy_allowed()
            && request.request_info.url.scheme_is("http");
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
        stream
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
            let stream = self.hand_out(&request, idle.socket, idle.connection, reuse_type);
            self.outcomes
                .borrow_mut()
                .push_back(Outcome::Ready(request, stream));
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
    fn on_ready(&self, transport: &Rc<Transport>, write: Option<NetError>, read: bool) {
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
            Owner::Socks(..) => unreachable!("a SOCKS5 handshake runs below the TLS layer"),
        }
    }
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
    use crate::url_request_http_job::UrlRequestHttpJob;
    use apiclient_net::tls_sessions::TlsSessions;
    use apiclient_net_stack::cert::cert_verify_proc::InstanceParams;
    use apiclient_net_stack::cert::x509_util::parse_all_valid_certs;
    use apiclient_net_stack::ssl::ssl_config::TLS1_2_VERSION;
    use apiclient_net_stack::test::cert_builder::CertBuilder;
    use apiclient_net_stack::test::tls12_server::{
        ServerKey, Tls12Server, p256_key, record, sealed,
    };
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    /// A task runner on mock time, as TaskEnvironment's MOCK_TIME runs the pool's timers.
    fn mock_time_runner() -> Rc<SingleThreadTaskRunner> {
        SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default())
    }

    fn pool() -> Rc<Pool> {
        Pool::new(
            MessagePumpEpoll::new(),
            mock_time_runner(),
            Rc::new(crate::ssl_client_context(&Default::default())),
            Box::new(crate::connection_inputs),
        )
    }

    fn https_request(send: u64) -> Rc<Request> {
        Rc::new(Request {
            send,
            group: GroupId {
                destination: ("https".into(), "example.test".into(), 443),
                privacy_mode: PrivacyMode::Disabled,
                partition: "https://example.test".into(),
                proxy_chain: ProxyChain::direct(),
            },
            request_info: Rc::new(HttpRequestInfo {
                url: apiclient_net_stack::url::gurl::Gurl::new("https://example.test/"),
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
        })
    }

    /// The zone's connection for `send`: a loopback socket, made non-blocking as the sandbox's hand-off makes
    /// it, handed with `tls`, and the server's end.
    fn connect_with(pool: &Pool, send: u64, tls: Tls) -> std::net::TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let client =
            std::net::TcpStream::connect(listener.local_addr().unwrap()).expect("connects");
        client.set_nonblocking(true).expect("non-blocking");
        assert_eq!(pool.next_connect(), Some(send));
        pool.on_connected(send, Ok((client, tls)));
        listener.accept().expect("the client connected").0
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
        assert!(
            pool.pump.wait_for_epoll_events(None),
            "a connection waits on the server"
        );
    }

    fn take_failure(pool: &Pool) -> Option<NetError> {
        match pool.outcomes.borrow_mut().pop_front() {
            Some(Outcome::Failed(_, e)) => Some(e),
            Some(Outcome::Ready(..)) => panic!("a refused handshake handed out a stream"),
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
        assert_eq!(pool.next_connect(), None);
        assert!(
            pool.live.borrow().is_empty(),
            "no connection is left waiting"
        );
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

    fn get(url: &str) -> apiclient_net::Request {
        apiclient_net::Request {
            method: "GET".into(),
            url: url.into(),
            headers: vec![apiclient_net::Header {
                name: b"User-Agent".to_vec(),
                value: b"t".to_vec(),
            }],
            body: None,
            priority: RequestPriority::Medium,
            priority_incremental: false,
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
            MessagePumpEpoll::new(),
            mock_time_runner(),
            Rc::new(crate::ssl_client_context(&params)),
            Box::new(crate::connection_inputs),
        )
    }

    fn start_get(pool: &Rc<Pool>, id: u64) -> UrlRequestHttpJob {
        UrlRequestHttpJob::start(
            pool,
            id,
            "https://example.test",
            PrivacyMode::Disabled,
            &get("https://example.test/a"),
            None,
        )
    }

    /// A leaf for example.test under an intermediate and a root, valid now, the leaf's key the test server's.
    fn example_test_chain() -> [Arc<[u8]>; 3] {
        let (leaf, intermediate, root) =
            CertBuilder::create_simple_chain3(crate::connection_inputs().verify_time);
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

    /// The test server reads the ClientHello and answers with ECDHE_ECDSA_WITH_AES_128_GCM_SHA256, ALPN
    /// http/1.1 and extended_master_secret, and session_ticket when it is to issue a `ticket`, over `leaf` and
    /// `intermediate`; the loop forwards the readiness.
    fn serve_first_flight(
        pool: &Pool,
        server: &mut std::net::TcpStream,
        leaf: &[u8],
        intermediate: &[u8],
        ticket: bool,
    ) -> Tls12Server {
        let mut tls = Tls12Server::new();
        tls.adopt_hello(&read_record(server));
        let mut extensions: Vec<(u16, &[u8])> = vec![(16, ALPN_HTTP11), (23, &[])];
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
    /// ends at the context's additional trust anchor, and a send's HTTP/1.1 exchange runs over the TLS socket.
    /// With ALPN negotiated the client False Starts (BoringSSL's ssl_can_false_start), so the request is sealed
    /// behind the client's Finished before the server's arrives. The socket then goes idle, and a second send
    /// to its group reuses it without a new connection.
    #[test]
    fn tls_handshake_then_http11_exchanges() {
        let [leaf, intermediate, root] = example_test_chain();
        let pool = tls_pool(Some(root));
        let start = |id| start_get(&pool, id);
        let job = start(3);
        assert!(!pool.run(), "nothing is handed over before a connection");
        let mut server = connect(&pool, 3);
        let mut tls = serve_first_flight(&pool, &mut server, &leaf, &intermediate, false);

        // ClientKeyExchange, ChangeCipherSpec and Finished, then the request under False Start.
        let second_flight = [
            read_record(&mut server),
            read_record(&mut server),
            read_record(&mut server),
        ]
        .concat();
        let (finished, mut sealer) = tls.finish_flight(&second_flight, true, 0xc02b, false, None);
        let head = b"GET /a HTTP/1.1\r\nHost: example.test\r\nConnection: keep-alive\r\nUser-Agent: t\r\n\r\n";
        let mut open = |record: Vec<u8>| {
            tls.client_opener
                .as_mut()
                .expect("the client's keys")
                .open_tls12(23, TLS1_2_VERSION, &record[5..])
                .expect("the client's record opens")
        };
        assert_eq!(open(read_record(&mut server)), head);
        assert!(job.take_answer(|| None).is_none(), "the reply is not in");
        let reply = record(23, b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        server
            .write_all(&[finished, sealed(&mut sealer, &reply)].concat())
            .expect("the server's Finished and reply");
        let answered = |job: &UrlRequestHttpJob| loop {
            if let Some(answer) = job.take_answer(|| None) {
                break answer.expect("the send is answered");
            }
            forward_readable(&pool);
        };
        let first = answered(&job);
        assert_eq!(
            (first.status, first.protocol, first.body.as_slice()),
            (200, apiclient_net::Protocol::Http11, &b"ok"[..])
        );

        let job = start(4);
        while pool.run() {}
        assert_eq!(
            pool.next_connect(),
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

    /// A TLS session crosses to the zone and back. The first connection's server issues a ticket (a
    /// NewSessionTicket before its Finished); the session it makes is stated against the connection the zone
    /// numbered, which the zone keeps under the connection's key. The server then closes that connection, whose
    /// end is stated once the pool drops it, and the zone offers the session to the next send's connection, whose
    /// ClientHello carries the ticket and whose server resumes it (an abbreviated handshake: no Certificate).
    #[test]
    fn tls_session_returns_to_the_zone_and_resumes() {
        let [leaf, intermediate, root] = example_test_chain();
        let pool = tls_pool(Some(root));
        let mut zone = TlsSessions::default();
        let offer = |zone: &mut TlsSessions| {
            let (connection, session) = zone.offer(
                HostPortPair::new("example.test", 443),
                "https://example.test",
                PrivacyMode::Disabled,
                &ProxyChain::direct(),
                apiclient_net_stack::base::ip_address::IpAddress::from_bytes(&[127, 0, 0, 1]),
            );
            Tls::Offer {
                connection,
                session,
            }
        };
        let tell_zone = |zone: &mut TlsSessions| {
            for m in pool.take_zone_messages() {
                match m {
                    FromProcess::Sessions {
                        connection,
                        sessions,
                    } => zone
                        .learn(connection, &sessions)
                        .expect("the zone keeps them"),
                    FromProcess::Released { connection } => {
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
        read_record(&mut server);
        let reply = record(23, b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        server
            .write_all(&[finished, sealed(&mut sealer, &reply)].concat())
            .expect("the server's last flight and reply");
        while job.take_answer(|| None).is_none() {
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
        let client_hello = apiclient_net_stack::ssl::ParsedClientHello::new(&hello[5..]);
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
        while job.take_answer(|| None).is_none() {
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
        let Some(Err(apiclient_net::SendError::Network(error))) = job.take_answer(|| None) else {
            panic!("the send failed");
        };
        assert_eq!(error, error_to_string(ERR_CERT_AUTHORITY_INVALID));
        assert_eq!(pool.next_connect(), None);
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
        assert_eq!(pool.next_connect(), None, "a timeout is not retried");
        assert!(
            matches!(
                pool.take_zone_messages().as_slice(),
                [FromProcess::Released { connection: 6 }]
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
        assert_eq!(pool.next_connect(), None);
    }
}
