//! The HTTP/1.1 tunnel cases of net/http/http_proxy_connect_job_unittest.cc at 159.0.8154.112, driven against
//! HttpProxyClientSocket itself: the zone's broker hands the connection to the proxy, so the connect job's
//! transport and TLS stages, its timeouts, priorities and the HTTP/2 and QUIC proxies have no counterpart here.
//! Each case runs with SYNCHRONOUS and ASYNC mock I/O, as Chrome's do. The cases marked as this port's own check
//! arms of HttpProxyClientSocket that Chrome reaches only through HttpNetworkTransaction's tests.
//! http_proxy_client_socket_unittest.cc's only case, Tag, reads socket tagging, which is Android's alone.
//!
//! The auth controller is the zone's, so Env plays the zone's half of each round as the network process's zone
//! does: the round's field from proxy_authorization_for_round, and a 407 through handle_proxy_auth_challenge on
//! the zone's copy of the response.

use std::cell::RefCell;
use std::rc::Rc;

use super::http_auth::{Scheme, Target};
use super::http_auth_cache::HttpAuthCache;
use super::http_auth_controller::HttpAuthController;
use super::http_auth_handler_factory::HttpAuthHandlerRegistryFactory;
use super::http_proxy_client_socket::HttpProxyClientSocket;
use super::http_response_info::HttpResponseInfo;
use super::proxy_client_socket::{handle_proxy_auth_challenge, proxy_authorization_for_round};
use crate::base::auth::AuthCredentials;
use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::base::time::{Clock, Time, TimeTicks};
use crate::socket::socket_test_util::{
    IoMode, MockRead, MockTcpClientSocket, MockWrite, SequencedSocketData, Task, TaskRunner,
};
use crate::socket::stream_socket::StreamSocket;
use crate::ssl::ssl_info::SslInfo;
use url::Url;

const K_ENDPOINT_HOST: &str = "www.endpoint.test";
const K_HTTP_PROXY_HOST: &str = "httpproxy.example.test";

const K_CONNECT: &[u8] = b"CONNECT www.endpoint.test:443 HTTP/1.1\r\nHost: www.endpoint.test:443\r\nProxy-Connection: keep-alive\r\nUser-Agent: test-ua\r\n\r\n";
const K_CONNECT_WITH_AUTH: &[u8] = b"CONNECT www.endpoint.test:443 HTTP/1.1\r\nHost: www.endpoint.test:443\r\nProxy-Connection: keep-alive\r\nUser-Agent: test-ua\r\nProxy-Authorization: Basic Zm9vOmJhcg==\r\n\r\n";
const K_ESTABLISHED: &[u8] = b"HTTP/1.1 200 Connection Established\r\n\r\n";

/// A clock at zero; no case reads the times the parser stamps.
struct ZeroClock;

impl Clock for ZeroClock {
    fn now(&mut self) -> Time {
        Time::default()
    }
    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::default()
    }
}

/// The transport, shared so the test can complete its posted operations as the transport's owner does.
#[derive(Clone)]
struct SharedSocket(Rc<RefCell<MockTcpClientSocket>>);

impl StreamSocket for SharedSocket {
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
        self.0.borrow().get_peer_address()
    }
    fn was_ever_used(&self) -> bool {
        self.0.borrow().was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

/// The profile's auth cache, which outlives each connect, as HttpNetworkSession's does.
fn auth_cache() -> Rc<RefCell<HttpAuthCache>> {
    struct Ticks;
    impl Clock for Ticks {
        fn now(&mut self) -> Time {
            unreachable!("the cache reads no wall clock")
        }
        fn now_ticks(&mut self) -> TimeTicks {
            TimeTicks::default()
        }
    }
    Rc::new(RefCell::new(HttpAuthCache::new(false, Box::new(Ticks))))
}

fn endpoint() -> HostPortPair {
    HostPortPair::new(K_ENDPOINT_HOST, 443)
}

fn proxy_url() -> Url {
    Url::parse(&format!("http://{K_HTTP_PROXY_HOST}/"), None).expect("an address")
}

struct Env {
    tasks: TaskRunner,
    data: Rc<RefCell<SequencedSocketData>>,
    transport: SharedSocket,
    socket: HttpProxyClientSocket,
    /// The zone's controller for the proxy.
    auth: Rc<RefCell<HttpAuthController>>,
    /// The zone's copy of the last 407, after its HandleAuthChallenge.
    zone_response: Option<HttpResponseInfo>,
    /// The result the pending Connect or RestartWithAuth completed with.
    result: Option<NetError>,
}

impl Env {
    /// HttpProxyConnectJobTest::Initialize and CreateConnectJobForTunnel: the tunnel to the endpoint through
    /// the HTTP proxy, with the profile's `cache`.
    fn new(reads: &[MockRead], writes: &[MockWrite], cache: Rc<RefCell<HttpAuthCache>>) -> Self {
        let tasks = TaskRunner::default();
        let data = Rc::new(RefCell::new(SequencedSocketData::new(
            reads, writes, &tasks,
        )));
        let transport = SharedSocket(Rc::new(RefCell::new(MockTcpClientSocket::new(
            data.clone(),
            &tasks,
        ))));
        let auth = Rc::new(RefCell::new(HttpAuthController::new(
            Target::Proxy,
            &proxy_url(),
            &NetworkAnonymizationKey::default(),
            cache,
            Rc::new(RefCell::new(
                HttpAuthHandlerRegistryFactory::create_default(None),
            )),
        )));
        let socket = HttpProxyClientSocket::new(
            Box::new(transport.clone()),
            b"test-ua",
            &endpoint(),
            Box::new(ZeroClock),
        );
        Self {
            tasks,
            data,
            transport,
            socket,
            auth,
            zone_response: None,
            result: None,
        }
    }

    /// Runs one posted task, forwarding what the transport answers to the tunnel as its owner does.
    fn run_task(&mut self, task: Task) {
        let done = match task {
            Task::SequencedReadComplete => {
                let read = self.data.borrow_mut().on_read_complete();
                let ready = self.transport.0.borrow_mut().on_read_complete(read);
                self.socket.on_transport_read_ready(ready)
            }
            Task::SequencedWriteComplete => {
                let rv = self.data.borrow_mut().on_write_complete();
                let written = self.transport.0.borrow_mut().on_write_complete(rv);
                self.socket.on_transport_write_complete(written)
            }
            Task::ReadIfReadyCallback(r) => {
                let ready = self.transport.0.borrow_mut().run_read_if_ready_callback(r);
                ready.and_then(|ready| self.socket.on_transport_read_ready(ready))
            }
            Task::WriteCallback(r) => {
                let written = self.transport.0.borrow_mut().run_write_callback(r);
                self.socket.on_transport_write_complete(written)
            }
            Task::Run(_) => unreachable!("nothing here posts a closure"),
        };
        if let Some(rv) = done {
            assert!(
                self.result.replace(rv).is_none(),
                "one completion per operation"
            );
        }
    }

    /// The round's result: at once when the socket answered synchronously (and `expect_sync`), else once the
    /// posted tasks complete it; a 407 is then the zone's HandleAuthChallenge's to answer.
    fn result_of(&mut self, rv: NetError, expect_sync: bool) -> NetError {
        assert_eq!(
            rv != ERR_IO_PENDING,
            expect_sync,
            "answered synchronously: {rv}"
        );
        let mut rv = rv;
        while rv == ERR_IO_PENDING {
            if let Some(result) = self.result.take() {
                rv = result;
                break;
            }
            let task = self
                .tasks
                .borrow_mut()
                .pop_front()
                .expect("a task runs while the tunnel waits");
            self.run_task(task);
        }
        if rv != ERR_PROXY_AUTH_REQUESTED {
            return rv;
        }
        let mut response = self
            .socket
            .get_connect_response_info()
            .expect("a 407 was read")
            .clone();
        let rv = handle_proxy_auth_challenge(&mut self.auth.borrow_mut(), &mut response);
        self.zone_response = Some(response);
        rv
    }

    /// The zone's field for the round.
    fn round_authorization(&self) -> Option<Vec<u8>> {
        proxy_authorization_for_round(&mut self.auth.borrow_mut(), &endpoint())
            .expect("the controller generates the round's token")
    }

    fn connect(&mut self, expect_sync: bool) -> NetError {
        let field = self.round_authorization();
        let rv = self.socket.connect(field.as_deref());
        self.result_of(rv, expect_sync)
    }

    fn restart_with_auth(&mut self, expect_sync: bool) -> NetError {
        let field = self.round_authorization();
        let rv = self.socket.restart_with_auth(field.as_deref());
        self.result_of(rv, expect_sync)
    }

    /// The 407's Proxy-Authenticate field, as the connect job's delegate is shown it.
    fn proxy_authenticate(&self) -> Vec<u8> {
        let response = self.zone_response.as_ref().expect("a 407 was read");
        let headers = response.headers.as_ref().unwrap();
        assert_eq!(headers.response_code(), 407);
        headers
            .get_first_header(b"Proxy-Authenticate")
            .expect("the challenge survives SanitizeProxyAuth")
            .to_vec()
    }

    fn all_data_consumed(&self) -> bool {
        let data = self.data.borrow();
        use crate::socket::socket_test_util::SocketDataProvider;
        data.all_read_data_consumed() && data.all_write_data_consumed()
    }
}

const IO_MODES: [IoMode; 2] = [IoMode::Synchronous, IoMode::Async];

/// HasEstablishedConnectionTunnel's exchange: CONNECT answered 200 makes the tunnel.
#[test]
fn tunnel() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [MockRead::new(io_mode, 1, K_ESTABLISHED)];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(env.connect(io_mode == IoMode::Synchronous), OK);
        assert!(env.socket.is_connected());
        assert!(env.socket.get_ssl_info().is_none());
        assert!(env.socket.get_negotiated_protocol().is_none());
        assert!(env.all_data_consumed());
    }
}

/// NeedAuth: a 407 with a body; once credentials are given, the restart drains the body and CONNECT is sent
/// again on the same connection with them.
#[test]
fn need_auth() {
    for io_mode in IO_MODES {
        let writes = [
            MockWrite::new(io_mode, 0, K_CONNECT),
            MockWrite::new(io_mode, 5, K_CONNECT_WITH_AUTH),
        ];
        let reads = [
            MockRead::new(
                io_mode,
                1,
                b"HTTP/1.1 407 Proxy Authentication Required\r\n",
            ),
            MockRead::new(
                io_mode,
                2,
                b"Proxy-Authenticate: Basic realm=\"MyRealm1\"\r\n",
            ),
            MockRead::new(io_mode, 3, b"Content-Length: 10\r\n\r\n"),
            MockRead::new(io_mode, 4, b"0123456789"),
            MockRead::new(io_mode, 6, K_ESTABLISHED),
        ];
        let cache = auth_cache();
        let mut env = Env::new(&reads, &writes, cache.clone());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_PROXY_AUTH_REQUESTED
        );
        assert_eq!(env.proxy_authenticate(), b"Basic realm=\"MyRealm1\"");
        // A read before the tunnel stands is refused.
        assert_eq!(
            env.socket.read_if_ready(&mut [0; 4]),
            ERR_TUNNEL_CONNECTION_FAILED
        );

        env.auth
            .borrow_mut()
            .reset_auth(&AuthCredentials::new("foo", "bar"));
        assert_eq!(env.restart_with_auth(io_mode == IoMode::Synchronous), OK);
        assert!(env.socket.is_connected());
        assert!(env.all_data_consumed());
        // The credentials are cached for the proxy.
        let proxy = SchemeHostPort::from_url(&proxy_url());
        let mut cache = cache.borrow_mut();
        let entry = cache
            .lookup(
                &proxy,
                Target::Proxy,
                "MyRealm1",
                Scheme::Basic,
                &NetworkAnonymizationKey::default(),
            )
            .expect("ResetAuth cached the identity");
        assert_eq!(entry.credentials(), &AuthCredentials::new("foo", "bar"));
    }
}

/// NeedAuthTwice: the proxy rejects the credentials; the cache drops them and the person is asked again.
#[test]
fn need_auth_twice() {
    for io_mode in IO_MODES {
        let challenge: &[u8] = b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"MyRealm1\"\r\nContent-Length: 0\r\n\r\n";
        let writes = [
            MockWrite::new(io_mode, 0, K_CONNECT),
            MockWrite::new(io_mode, 2, K_CONNECT_WITH_AUTH),
            MockWrite::new(io_mode, 4, K_CONNECT_WITH_AUTH),
        ];
        let reads = [
            MockRead::new(io_mode, 1, challenge),
            MockRead::new(io_mode, 3, challenge),
            MockRead::new(io_mode, 5, K_ESTABLISHED),
        ];
        let mut env = Env::new(&reads, &writes, auth_cache());
        let sync = io_mode == IoMode::Synchronous;
        assert_eq!(env.connect(sync), ERR_PROXY_AUTH_REQUESTED);
        assert_eq!(env.proxy_authenticate(), b"Basic realm=\"MyRealm1\"");
        let auth = env.auth.clone();
        auth.borrow_mut()
            .reset_auth(&AuthCredentials::new("foo", "bar"));

        assert_eq!(env.restart_with_auth(sync), ERR_PROXY_AUTH_REQUESTED);
        assert_eq!(env.proxy_authenticate(), b"Basic realm=\"MyRealm1\"");
        // The rejected identity is not tried again: the person is asked.
        assert!(!auth.borrow().have_auth());
        let mut challenge_info = None;
        auth.borrow_mut().take_auth_info(&mut challenge_info);
        assert!(
            challenge_info.is_none(),
            "the tunnel's response took the challenge"
        );
        let response = env.zone_response.as_ref().unwrap();
        let info = response
            .auth_challenge
            .as_ref()
            .expect("the person is asked");
        assert!(info.is_proxy);
        assert_eq!(info.realm, "MyRealm1");
        assert_eq!(info.scheme, "basic");

        auth.borrow_mut()
            .reset_auth(&AuthCredentials::new("foo", "bar"));
        assert_eq!(env.restart_with_auth(sync), OK);
        assert!(env.all_data_consumed());
    }
}

/// HaveAuth: credentials cached for the proxy are sent with the first CONNECT.
#[test]
fn have_auth() {
    let cache = auth_cache();
    cache.borrow_mut().add(
        &SchemeHostPort::from_url(&proxy_url()),
        Target::Proxy,
        "MyRealm1",
        Scheme::Basic,
        &NetworkAnonymizationKey::default(),
        b"Basic realm=MyRealm1",
        &AuthCredentials::new("foo", "bar"),
        "/",
    );
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT_WITH_AUTH)];
        let reads = [MockRead::new(io_mode, 1, K_ESTABLISHED)];
        let mut env = Env::new(&reads, &writes, cache.clone());
        assert_eq!(env.connect(io_mode == IoMode::Synchronous), OK);
        assert!(env.all_data_consumed());
    }
}

/// TunnelUnexpectedClose: the connection closes inside the head.
#[test]
fn tunnel_unexpected_close() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [
            MockRead::new(io_mode, 1, b"HTTP/1.1 200 Conn"),
            MockRead::result(io_mode, ERR_CONNECTION_CLOSED, 2),
        ];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_RESPONSE_HEADERS_TRUNCATED
        );
    }
}

/// Tunnel1xxResponse: an informational response before the 200 fails the tunnel.
#[test]
fn tunnel_1xx_response() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [
            MockRead::new(io_mode, 1, b"HTTP/1.1 100 Continue\r\n\r\n"),
            MockRead::new(io_mode, 2, K_ESTABLISHED),
        ];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_TUNNEL_CONNECTION_FAILED
        );
    }
}

/// TunnelSetupError: any answer but 200 and 407 fails the tunnel.
#[test]
fn tunnel_setup_error() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [MockRead::new(
            io_mode,
            1,
            b"HTTP/1.1 304 Not Modified\r\n\r\n",
        )];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_TUNNEL_CONNECTION_FAILED
        );
    }
}

/// TunnelSetupRedirect: a redirect from the proxy is not followed; it fails the tunnel.
#[test]
fn tunnel_setup_redirect() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [MockRead::new(
            io_mode,
            1,
            b"HTTP/1.1 302 Found\r\nLocation: https://foo.google.com/\r\nSet-Cookie: foo=bar\r\n\r\n",
        )];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_TUNNEL_CONNECTION_FAILED
        );
    }
}

/// This port's own case: bytes after the 200's head would be read as the origin's, so the tunnel fails.
#[test]
fn tunnel_extra_data_after_established() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [MockRead::new(
            io_mode,
            1,
            b"HTTP/1.1 200 Connection Established\r\n\r\nHTTP/1.1 200 OK\r\n",
        )];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_TUNNEL_CONNECTION_FAILED
        );
    }
}

/// This port's own case: a 407 whose challenges name no scheme the client supports fails the tunnel in the zone,
/// and the 407 the process hands it keeps only the fields authentication needs.
#[test]
fn proxy_auth_unsupported() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [MockRead::new(
            io_mode,
            1,
            b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Fake realm=\"r\"\r\nSet-Cookie: a=b\r\nContent-Length: 0\r\n\r\n",
        )];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_PROXY_AUTH_UNSUPPORTED
        );
        let response = env.zone_response.as_ref().unwrap();
        let headers = response.headers.as_ref().unwrap();
        assert!(!headers.has_header(b"Set-Cookie"));
        assert!(headers.has_header(b"Content-Length"));
        assert!(headers.has_header(b"Proxy-Authenticate"));
    }
}

/// This port's own case: a 407 the proxy closes the connection after cannot carry the next attempt.
#[test]
fn restart_on_closed_connection() {
    for io_mode in IO_MODES {
        let writes = [MockWrite::new(io_mode, 0, K_CONNECT)];
        let reads = [MockRead::new(
            io_mode,
            1,
            b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"MyRealm1\"\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )];
        let mut env = Env::new(&reads, &writes, auth_cache());
        assert_eq!(
            env.connect(io_mode == IoMode::Synchronous),
            ERR_PROXY_AUTH_REQUESTED
        );
        env.auth
            .borrow_mut()
            .reset_auth(&AuthCredentials::new("foo", "bar"));
        let field = env.round_authorization();
        assert_eq!(
            env.socket.restart_with_auth(field.as_deref()),
            ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH
        );
        assert!(!env.transport.is_connected());
    }
}
