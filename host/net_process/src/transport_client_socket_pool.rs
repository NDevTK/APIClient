//! Chromium net/socket/transport_client_socket_pool.cc at 155.0.8059.84 for the network process: each group's
//! idle connections, its six-socket limit (client_socket_pool_manager.cc's g_max_sockets_per_group), and the
//! requests waiting for one, which make HTTP/1.x streams (HttpBasicStream) for HttpNetworkTransaction. A group is
//! ClientSocketPool::GroupId's destination and privacy mode, the Send's partition as its network anonymization
//! key, and its proxy chain. A new connection is the zone's: the pool asks it a Connect
//! for the send, one at a time (broker.rs), and runs a SOCKS5 proxy's handshake over it (the connect job's).
//!
//! The pool also keeps the connections a stream or a handshake waits on, so the loop can forward their
//! readiness (tcp_client_socket.rs).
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
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::privacy_mode::PrivacyMode;
use apiclient_net_stack::base::proxy_chain::ProxyChain;
use apiclient_net_stack::base::proxy_server::{ProxyServer, Scheme};
use apiclient_net_stack::base::request_priority::RequestPriority;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::http::http_basic_stream::HttpBasicStream;
use apiclient_net_stack::http::http_network_transaction::{
    HttpNetworkTransaction, HttpStreamFactory, HttpStreamRequest,
};
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::socket::socks5_client_socket::Socks5ClientSocket;
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use apiclient_net_stack::ssl::ssl_config::NextProto;

use crate::tcp_client_socket::{TcpClientSocket, Transport};

pub type Socket = Box<dyn StreamSocket>;
pub type Stream = HttpBasicStream<Socket>;

/// g_max_sockets_per_group for the normal pool.
const K_MAX_SOCKETS_PER_GROUP: usize = 6;
/// ClientSocketPool::used_idle_socket_timeout.
const K_USED_IDLE_SOCKET_TIMEOUT: Duration = Duration::from_secs(300);
/// ClientSocketPoolManager::unused_idle_socket_timeout (kPreconnectIntervalSec).
const K_UNUSED_IDLE_SOCKET_TIMEOUT: Duration = Duration::from_secs(60);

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

/// The proxy a Send names, as the zone spells it (proxy.rs's `Route::Proxy`): `http://host:port` or
/// `socks5h://host:port`.
pub fn proxy_chain_of(proxy: Option<&str>) -> ProxyChain {
    let Some(proxy) = proxy else {
        return ProxyChain::direct();
    };
    let (scheme, authority) = proxy
        .split_once("://")
        .unwrap_or_else(|| panic!("the zone named the proxy {proxy:?}, which has no scheme"));
    let scheme = match scheme {
        "http" => Scheme::Http,
        "socks5h" => Scheme::Socks5,
        s => panic!("the zone named a {s} proxy, where it names http and socks5h only"),
    };
    let (host, port) = authority
        .rsplit_once(':')
        .unwrap_or_else(|| panic!("the zone named the proxy {proxy:?} without its port"));
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let port = port
        .parse()
        .unwrap_or_else(|e| panic!("the zone named the proxy {proxy:?} with no port number: {e}"));
    ProxyChain::single(ProxyServer::new(scheme, HostPortPair::new(host, port)))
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

struct IdleSocket {
    socket: Socket,
    transport: Rc<Transport>,
    start_time: Instant,
}

impl IdleSocket {
    /// IdleSocket::IsUsable: a used socket must be connected with nothing unread; an unused one connected.
    fn is_usable(&self) -> bool {
        if self.transport.was_ever_used() {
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
}

#[derive(Default)]
struct Group {
    idle: Vec<IdleSocket>,
    /// Sockets handed out to streams.
    active: usize,
    /// Connections asked of the zone or in their SOCKS5 handshake.
    connecting: usize,
    pending: VecDeque<Rc<Request>>,
}

impl Group {
    fn has_available_socket_slot(&self) -> bool {
        self.active + self.connecting + self.idle.len() < K_MAX_SOCKETS_PER_GROUP
    }
}

/// What a connection the loop waits on is for.
enum Owner {
    Stream(Weak<Stream>),
    Socks(Rc<Request>, Rc<RefCell<Socks5ClientSocket>>),
}

struct Live {
    transport: Rc<Transport>,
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
        }));
        Box::new(PoolRequest(cancelled))
    }
}

impl Pool {
    pub fn new() -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            groups: RefCell::default(),
            connect_queue: RefCell::default(),
            asked: RefCell::default(),
            live: RefCell::default(),
            outcomes: RefCell::default(),
            refusals: RefCell::default(),
            clock_start: Instant::now(),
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
                let timeout = if idle.transport.was_ever_used() {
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

    /// The zone's answer to the Connect for `send`: the connected socket, or why there is none.
    pub fn on_connected(&self, send: u64, socket: Result<TcpStream, String>) {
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
        let transport = match socket {
            Ok(stream) => Transport::new(stream),
            Err(why) => {
                self.refusals.borrow_mut().insert(send, why);
                Err(ERR_CONNECTION_FAILED)
            }
        };
        let transport = match transport {
            Ok(t) => t,
            Err(error) => {
                self.group_mut(&request.group, |g| g.connecting -= 1);
                self.outcomes
                    .borrow_mut()
                    .push_back(Outcome::Failed(request, error));
                return;
            }
        };
        let socket: Socket = Box::new(TcpClientSocket(transport.clone()));
        let proxy = &request.group.proxy_chain;
        if !proxy.is_direct() && !proxy.is_get_to_proxy_allowed() {
            // SOCKSConnectJob: the SOCKS5 handshake to the destination over the proxy's connection.
            let (_, host, port) = &request.group.destination;
            let host = host
                .strip_prefix('[')
                .and_then(|h| h.strip_suffix(']'))
                .unwrap_or(host);
            let socks = Rc::new(RefCell::new(Socks5ClientSocket::new(
                socket,
                &HostPortPair::new(host, *port),
            )));
            let rv = socks.borrow_mut().connect();
            if rv == ERR_IO_PENDING {
                self.live.borrow_mut().push(Live {
                    transport,
                    owner: Owner::Socks(request, socks),
                });
                return;
            }
            self.on_socks_connected(request, socks, transport, rv);
            return;
        }
        self.connect_job_done(request, socket, transport);
    }

    fn on_socks_connected(
        &self,
        request: Rc<Request>,
        socks: Rc<RefCell<Socks5ClientSocket>>,
        transport: Rc<Transport>,
        rv: NetError,
    ) {
        self.live
            .borrow_mut()
            .retain(|l| !Rc::ptr_eq(&l.transport, &transport));
        if rv != OK {
            self.group_mut(&request.group, |g| g.connecting -= 1);
            self.outcomes
                .borrow_mut()
                .push_back(Outcome::Failed(request, rv));
            return;
        }
        let socks = Rc::try_unwrap(socks)
            .unwrap_or_else(|_| panic!("a finished handshake's socket is held once"))
            .into_inner();
        self.connect_job_done(request, Box::new(socks), transport);
    }

    /// OnConnectJobComplete: the new socket serves its request, or goes idle when that request was cancelled.
    fn connect_job_done(&self, request: Rc<Request>, socket: Socket, transport: Rc<Transport>) {
        let mut groups = self.groups.borrow_mut();
        let group = groups
            .get_mut(&request.group)
            .expect("a connecting request's group stands");
        group.connecting -= 1;
        group.pending.retain(|r| !Rc::ptr_eq(r, &request));
        if request.cancelled.get() {
            group.idle.push(IdleSocket {
                socket,
                transport,
                start_time: Instant::now(),
            });
            return;
        }
        group.active += 1;
        drop(groups);
        let stream = self.hand_out(&request, socket, transport, SocketReuseType::Unused);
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
        transport: Rc<Transport>,
        reuse_type: SocketReuseType,
    ) -> Rc<Stream> {
        let pool = self.this.clone();
        let group = request.group.clone();
        let released = transport.clone();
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
            transport,
            owner: Owner::Stream(Rc::downgrade(&stream)),
        });
        stream
    }

    /// ReleaseSocket: a socket connected with nothing unread goes idle; any other closes.
    fn release_socket(&self, group: &GroupId, mut socket: Socket, transport: Rc<Transport>) {
        self.live
            .borrow_mut()
            .retain(|l| !Rc::ptr_eq(&l.transport, &transport));
        let mut groups = self.groups.borrow_mut();
        let g = groups
            .get_mut(group)
            .expect("a handed-out socket's group stands");
        assert!(g.active > 0, "a released socket was handed out");
        g.active -= 1;
        if socket.is_connected_and_idle() {
            g.idle.push(IdleSocket {
                socket,
                transport,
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
            .rposition(|idle| idle.transport.was_ever_used())
            .or((!group.idle.is_empty()).then_some(0))?;
        let idle = group.idle.remove(index);
        let reuse_type = if idle.transport.was_ever_used() {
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
            let stream = self.hand_out(&request, idle.socket, idle.transport, reuse_type);
            self.outcomes
                .borrow_mut()
                .push_back(Outcome::Ready(request, stream));
        }
        let mut progressed = false;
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

    /// The connections the loop waits on, with what each waits for: (transport, readable, writable).
    pub fn interests(&self) -> Vec<(Rc<Transport>, bool, bool)> {
        self.live
            .borrow()
            .iter()
            .filter_map(|l| {
                let (r, w) = l.transport.interest();
                (r || w).then(|| (l.transport.clone(), r, w))
            })
            .collect()
    }

    /// The loop saw `transport` readable or writable: the operation that waited on it continues.
    pub fn on_ready(&self, transport: &Rc<Transport>, readable: bool, writable: bool) {
        let owner = {
            let live = self.live.borrow();
            let Some(l) = live.iter().find(|l| Rc::ptr_eq(&l.transport, transport)) else {
                return;
            };
            match &l.owner {
                Owner::Stream(s) => Owner::Stream(s.clone()),
                Owner::Socks(r, s) => Owner::Socks(r.clone(), s.clone()),
            }
        };
        match owner {
            Owner::Stream(stream) => {
                let Some(stream) = stream.upgrade() else {
                    return;
                };
                if writable
                    && let Some(rv) = transport.complete_pending_write()
                    && rv != ERR_IO_PENDING
                {
                    stream.on_io_complete(rv);
                }
                if readable && transport.take_read_ready() {
                    stream.on_read_ready(OK);
                }
            }
            Owner::Socks(request, socks) => {
                let mut done = None;
                if writable
                    && let Some(rv) = transport.complete_pending_write()
                    && rv != ERR_IO_PENDING
                {
                    done = socks.borrow_mut().on_transport_write_complete(rv);
                }
                if done.is_none() && readable && transport.take_read_ready() {
                    done = socks.borrow_mut().on_transport_read_ready(OK);
                }
                if let Some(rv) = done {
                    self.on_socks_connected(request, socks, transport.clone(), rv);
                }
            }
        }
    }
}
