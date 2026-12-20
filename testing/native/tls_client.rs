//! Runs apiclient-net-stack's SSLClientSocketImpl over a TCP connection to a local TLS server for
//! testing/tls_server_oracle.mjs. Connect sends Chrome's ClientHello for `host`, runs the handshake, and has
//! CertVerifyProcBuiltin verify the server's chain against the Chrome Root Store plus the oracle's root, given
//! as an additional trust anchor as an enterprise policy adds one. One HTTP/1.1 request is sent through
//! HttpBasicStream as soon as Connect completes (before the server's Finished under False Start), and the
//! response's head and body are read through it. It prints one JSON line: GetSSLInfo's version, suite, group, signature algorithm, handshake type and
//! cert status; the negotiated protocol; whether the connection False Started; the sessions the zone's cache
//! would keep; the NSS key log line of the master secret (TLS 1.2), for the server's own to be compared with;
//! the tail of the ticket or session ID it offered; and the response's status line and body. On failure it prints
//! the net error and the operation that answered it. Each of `connections` connections (one by default) offers
//! what SSLClientSessionCache answers for the server, as the zone looks it up, and its sessions go into the cache
//! as the zone inserts them, under one key, as one page's requests to the server would have.
//!
//!   tls_client <port> <host> <root.der> [connections]

use std::cell::{Cell, RefCell};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use apiclient_net_stack::base::completion_once_callback::CompletionOnceCallback;
use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::io_buffer::IoBuffer;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::request_priority::DEFAULT_PRIORITY;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::cert::cert_verify_proc::InstanceParams;
use apiclient_net_stack::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use apiclient_net_stack::cert::crl_set::CrlSet;
use apiclient_net_stack::cert::ev_root_ca_metadata::EvRootCaMetadata;
use apiclient_net_stack::cert::internal::platform_trust_store::PlatformTrustStore;
use apiclient_net_stack::cert::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
use apiclient_net_stack::cert::internal::trust_store_chrome::TrustStoreChrome;
use apiclient_net_stack::cert::multi_log_ct_verifier::MultiLogCtVerifier;
use apiclient_net_stack::cert::x509_util::default_parse_certificate_options;
use apiclient_net_stack::components::certificate_transparency::ct_known_logs::get_log_list_timestamp;
use apiclient_net_stack::http::http_basic_stream::HttpBasicStream;
use apiclient_net_stack::http::http_request_headers::HttpRequestHeaders;
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::http::http_response_info::HttpResponseInfo;
use apiclient_net_stack::http::http_stream::HttpStream;
use apiclient_net_stack::pki::cert_errors::CertErrors;
use apiclient_net_stack::pki::parsed_certificate::ParsedCertificate;
use apiclient_net_stack::services::cert_verifier::cert_verifier_service_factory::{
    get_static_ct_log_list, update_ct_log_list,
};
use apiclient_net_stack::socket::ssl_client_socket_impl::{
    Completions, ConnectionInputs, SslClientContext, SslClientSocketImpl, lookup_session,
    new_session_cache_key,
};
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::Platform;
use apiclient_net_stack::ssl::ssl_client_session_cache::{
    Config, Key as SessionCacheKey, SslClientSessionCache,
};
use apiclient_net_stack::ssl::ssl_config::{SslConfig, SslContextConfig};
use apiclient_net_stack::ssl::ssl_connection_status_flags::{
    SslVersion, ssl_connection_status_to_cipher_suite, ssl_connection_status_to_version,
};
use apiclient_net_stack::ssl::ssl_info::{HandshakeType, SslInfo};
use apiclient_net_stack::ssl::ssl_session::SslSession;
use apiclient_net_stack::url::gurl::Gurl;

/// How long the server may stay silent while the client waits on it.
const SERVER_SILENCE: Duration = Duration::from_secs(10);

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// What the transport saw on the wire: the start of the first write (the ClientHello record, whose random the
/// key log line names), and whether bytes were read since the client last wrote. A write closes the read gate
/// and only the owner's readiness wait opens it, so the server's answer to a flight is read only once the
/// socket is waiting on it, never by a read the socket makes on its own after the flight (DoPeek).
struct Wire {
    hello_prefix: Vec<u8>,
    read_since_write: bool,
    gate_open: bool,
}

/// The client's random: bytes 11 to 43 of the first record, after the record header (5), the handshake
/// header (4) and legacy_version (2).
const CLIENT_RANDOM: std::ops::Range<usize> = 11..43;

/// A StreamSocket over a TCP connection, as the network process runs one over the zone's: reads never block
/// (ERR_IO_PENDING until the owner sees the socket readable), and writes complete at once.
struct TcpTransport {
    sock: TcpStream,
    wire: Rc<RefCell<Wire>>,
    disconnected: bool,
}

/// MapSystemError (net_errors_posix.cc) for the failures a peer's close produces; any other is the driver's
/// own failure.
fn map_system_error(e: std::io::Error) -> NetError {
    match e.kind() {
        ErrorKind::ConnectionReset | ErrorKind::BrokenPipe => ERR_CONNECTION_RESET,
        _ => panic!("the socket failed: {e}"),
    }
}

impl StreamSocket for TcpTransport {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        if !self.wire.borrow().gate_open {
            return ERR_IO_PENDING;
        }
        self.sock
            .set_nonblocking(true)
            .expect("the socket's mode is set");
        let result = self.sock.read(buf);
        self.sock
            .set_nonblocking(false)
            .expect("the socket's mode is set");
        match result {
            Ok(n) => {
                if n > 0 {
                    self.wire.borrow_mut().read_since_write = true;
                }
                n as NetError
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => ERR_IO_PENDING,
            Err(e) => map_system_error(e),
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        if let Err(e) = self.sock.write_all(buf) {
            return map_system_error(e);
        }
        let mut wire = self.wire.borrow_mut();
        let room = CLIENT_RANDOM.end.saturating_sub(wire.hello_prefix.len());
        wire.hello_prefix.extend(&buf[..room.min(buf.len())]);
        wire.read_since_write = false;
        wire.gate_open = false;
        buf.len() as NetError
    }

    fn disconnect(&mut self) {
        self.disconnected = true;
        self.sock.shutdown(Shutdown::Both).ok();
    }

    fn is_connected(&self) -> bool {
        !self.disconnected
    }

    fn is_connected_and_idle(&self) -> bool {
        if self.disconnected {
            return false;
        }
        self.sock
            .set_nonblocking(true)
            .expect("the socket's mode is set");
        let idle = matches!(self.sock.peek(&mut [0]), Err(e) if e.kind() == ErrorKind::WouldBlock);
        self.sock
            .set_nonblocking(false)
            .expect("the socket's mode is set");
        idle
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if self.disconnected {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        let peer = self
            .sock
            .peer_addr()
            .expect("a connected socket has a peer");
        let address = match peer.ip() {
            IpAddr::V4(a) => IpAddress::from_bytes(&a.octets()),
            IpAddr::V6(a) => IpAddress::from_bytes(&a.octets()),
        };
        Ok(IpEndPoint::new(address, peer.port()))
    }

    /// Every write sends the hello's bytes first, and nothing is read before the first write.
    fn was_ever_used(&self) -> bool {
        !self.wire.borrow().hello_prefix.is_empty()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

/// The owner's turn: the socket's posted tasks first, else a wait until the transport is readable, the read
/// gate opened and the readiness signalled.
fn next_completions(
    socket: &mut SslClientSocketImpl,
    waiter: &TcpStream,
    wire: &RefCell<Wire>,
) -> Completions {
    if socket.has_posted_tasks() {
        socket.run_posted_tasks()
    } else {
        match waiter.peek(&mut [0]) {
            Ok(_) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                panic!("the server sent nothing for {SERVER_SILENCE:?}")
            }
            Err(e) => panic!("the socket failed: {e}"),
        }
        wire.borrow_mut().gate_open = true;
        socket.on_transport_read_ready(OK)
    }
}

/// The owner's loop for one pending socket operation, until `pick` finds its completion.
fn run_until(
    socket: &mut SslClientSocketImpl,
    waiter: &TcpStream,
    wire: &RefCell<Wire>,
    pick: fn(&Completions) -> Option<NetError>,
) -> NetError {
    loop {
        if let Some(rv) = pick(&next_completions(socket, waiter, wire)) {
            return rv;
        }
    }
}

/// The result a stream operation's callback was run with, not yet taken.
#[derive(Default)]
struct OperationResult(Rc<Cell<Option<NetError>>>);

impl OperationResult {
    fn callback(&self) -> CompletionOnceCallback {
        let result = self.0.clone();
        Box::new(move |rv| {
            assert_eq!(result.replace(Some(rv)), None, "the callback runs once");
        })
    }
}

/// The owner's loop for a stream operation that answered `rv`: while it waits, the socket's Write completion and
/// read readiness go to the stream until its callback has run.
fn drive(
    stream: &HttpBasicStream<SslClientSocketImpl>,
    waiter: &TcpStream,
    wire: &RefCell<Wire>,
    result: &OperationResult,
    rv: NetError,
) -> NetError {
    if rv != ERR_IO_PENDING {
        return rv;
    }
    loop {
        if let Some(rv) = result.0.take() {
            return rv;
        }
        let completions = next_completions(&mut stream.socket_mut(), waiter, wire);
        if let Some(written) = completions.write {
            stream.on_io_complete(written);
        }
        if result.0.get().is_none()
            && let Some(ready) = completions.read
        {
            stream.on_read_ready(ready);
        }
    }
}

/// The stream's and the session cache's clock: the system's, as the zone answers it in the host.
struct SystemClock;

impl Clock for SystemClock {
    fn now(&mut self) -> Time {
        Time::from_milliseconds_since_unix_epoch(now().as_millis() as i64)
    }

    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(now().as_micros() as i64)
    }
}

/// The verifier a profile with the oracle's root added would have: the Chrome Root Store over a platform holding
/// no local anchors, `root` as an additional trust anchor, and CT over Chrome's built-in log list. The CRLSet is not
/// configured
/// (docs/net-stack-design.md §4 step 8).
fn context(root: &[u8]) -> SslClientContext {
    let (ct_logs, ct_policy_enforcer) =
        update_ct_log_list(&get_static_ct_log_list(), get_log_list_timestamp());
    let mut errors = CertErrors::new();
    let anchor = ParsedCertificate::create(
        Arc::from(root),
        &default_parse_certificate_options(),
        &mut errors,
    )
    .expect("the oracle's root parses");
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
            &InstanceParams {
                additional_trust_anchors: vec![anchor],
                ..InstanceParams::default()
            },
            EvRootCaMetadata::compiled(),
        )),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(
        (3..=4).contains(&args.len()),
        "usage: tls_client <port> <host> <root.der> [connections]"
    );
    let port: u16 = args[0].parse().expect("a port");
    let root = std::fs::read(&args[2]).expect("the root's DER is readable");
    let connections: usize = args.get(3).map_or(1, |n| n.parse().expect("a count"));
    let context = context(&root);
    let mut cache = SslClientSessionCache::new(Config::default(), Box::new(SystemClock));
    let key = SessionCacheKey {
        server: HostPortPair::new(&args[1], port),
        ..SessionCacheKey::default()
    };
    let peer = IpAddress::from_bytes(&[127, 0, 0, 1]);
    for _ in 0..connections {
        let generation = cache.generation_number();
        let session = lookup_session(&mut cache, &key, &peer);
        for s in connect(&context, port, &args[1], session) {
            cache.insert(generation, &new_session_cache_key(&key, &s, &peer), s);
        }
    }
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
}

/// One connection offering `session`; prints its line and returns the sessions it made for the cache.
fn connect(
    context: &SslClientContext,
    port: u16,
    host: &str,
    session: Option<SslSession>,
) -> Vec<SslSession> {
    let sock = TcpStream::connect(("127.0.0.1", port)).expect("the server accepts");
    sock.set_read_timeout(Some(SERVER_SILENCE))
        .expect("a timeout is set");
    let waiter = sock.try_clone().expect("the socket clones");
    let wire = Rc::new(RefCell::new(Wire {
        hello_prefix: Vec::new(),
        read_since_write: false,
        gate_open: true,
    }));
    let mut config = SslConfig::https();
    config.session = session.clone();
    // This driver answers the stack's clock reads from the system clock, as the zone answers them in the host.
    let inputs = ConnectionInputs {
        rng: Box::new(rand_core::UnwrapErr(getrandom::SysRng)),
        current_time: Box::new(|| now().as_secs()),
        verify_time: Time::from_milliseconds_since_unix_epoch(now().as_millis() as i64),
        network_time: None,
    };
    let transport = TcpTransport {
        sock,
        wire: wire.clone(),
        disconnected: false,
    };
    let mut socket =
        SslClientSocketImpl::new(context, Box::new(transport), host, config, 0, inputs);

    let mut new_sessions = Vec::new();
    let run = || -> Result<String, (&'static str, NetError)> {
        let mut rv = socket.connect();
        if rv == ERR_IO_PENDING {
            rv = run_until(&mut socket, &waiter, &wire, |c| c.connect);
        }
        if rv != OK {
            return Err(("connect", rv));
        }
        let info = socket
            .get_ssl_info()
            .expect("a connected socket verified its chain");
        let version = ssl_connection_status_to_version(info.connection_status);
        // In a full TLS 1.2 handshake the server's Finished follows the client's, so Connect completing with
        // nothing read since the client's flight is False Start (ssl_client_socket_unittest's TestFalseStart
        // blocks that read the same way).
        let false_start = version == SslVersion::Tls1_2
            && info.handshake_type == HandshakeType::Full
            && !wire.borrow().read_since_write;
        let stream = HttpBasicStream::new(
            StreamSocketHandle::new(socket, SocketReuseType::Unused),
            false,
            Box::new(SystemClock),
        );
        let result = OperationResult::default();
        let url = Gurl::new(&format!("https://{host}/"));
        assert!(url.is_valid(), "a URL for the host");
        stream.register_request(Rc::new(HttpRequestInfo {
            url,
            method: b"GET".to_vec(),
            ..HttpRequestInfo::default()
        }));
        assert_eq!(
            stream.initialize_stream(false, DEFAULT_PRIORITY, result.callback()),
            OK
        );
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Host", host.as_bytes());
        headers.set_header(b"Connection", b"close");
        let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
        let rv = stream.send_request(&headers, response.clone(), result.callback());
        let rv = drive(&stream, &waiter, &wire, &result, rv);
        if rv < 0 {
            return Err(("write", rv));
        }
        let rv = stream.read_response_headers(result.callback());
        let rv = drive(&stream, &waiter, &wire, &result, rv);
        if rv < 0 {
            return Err(("read", rv));
        }
        let mut body = Vec::new();
        let buf = IoBuffer::new(4096);
        loop {
            let rv = stream.read_response_body(&buf, 4096, result.callback());
            let rv = drive(&stream, &waiter, &wire, &result, rv);
            if rv < 0 {
                return Err(("read", rv));
            }
            if rv == 0 {
                break;
            }
            body.extend_from_slice(&buf.span()[..rv as usize]);
        }
        let status_line = String::from_utf8_lossy(
            response
                .borrow()
                .headers
                .as_ref()
                .expect("a read head")
                .get_status_line(),
        )
        .into_owned();
        let mut socket = stream.socket_mut();
        new_sessions = socket.take_new_sessions();
        let reused = info.handshake_type == HandshakeType::Resume;
        // The session this connection established, as the zone would store it: a new one, else the resumed one.
        let established = new_sessions.last().or(session.as_ref().filter(|_| reused));
        // The last 8 bytes of the ticket or session ID offered, which tell two offers apart: a ticket's first
        // bytes are the server's key name, the same on every ticket it issues.
        let offered = session.as_ref().map_or(String::new(), |s| {
            let id = if s.ticket.is_empty() {
                &s.session_id
            } else {
                &s.ticket
            };
            hex(&id[id.len().saturating_sub(8)..])
        });
        let keylog = match established {
            Some(s) if version == SslVersion::Tls1_2 => format!(
                "CLIENT_RANDOM {} {}",
                hex(&wire.borrow().hello_prefix[CLIENT_RANDOM]),
                hex(&s.secret)
            ),
            _ => String::new(),
        };
        let line = format!(
            concat!(
                "{{\"result\":\"ok\",\"version\":\"{}\",\"cipher\":\"{:#06x}\",\"group\":{},",
                "\"sigalg\":\"{:#06x}\",\"alpn\":\"{}\",\"false_start\":{},\"reused\":{},",
                "\"cert_status\":{},\"known_root\":{},\"verified_chain\":{},",
                "\"new_sessions\":{},\"ems\":{},\"session_id_len\":{},\"ticket_len\":{},\"ocsp_len\":{},",
                "\"sct\":{},\"keylog\":\"{}\",\"offered\":\"{}\",\"reply\":{:?},\"body\":{:?}}}"
            ),
            match version {
                SslVersion::Tls1_2 => "0x0303",
                SslVersion::Tls1_3 => "0x0304",
                v => unreachable!("{v:?} is not a version this client negotiates"),
            },
            ssl_connection_status_to_cipher_suite(info.connection_status),
            info.key_exchange_group,
            info.peer_signature_algorithm,
            socket
                .negotiated_protocol()
                .map_or(String::new(), |p| String::from_utf8_lossy(p.wire())
                    .into_owned()),
            false_start,
            reused,
            info.cert_status,
            info.is_issued_by_known_root,
            info.cert.as_ref().map_or(0, |c| c.cert_buffers().len()),
            new_sessions.len(),
            established.is_some_and(|s| s.extended_master_secret),
            established.map_or(0, |s| s.session_id.len()),
            established.map_or(0, |s| s.ticket.len()),
            established.map_or(0, |s| s.ocsp_response.as_ref().map_or(0, Vec::len)),
            established.is_some_and(|s| s.signed_cert_timestamp_list.is_some()),
            keylog,
            offered,
            status_line,
            String::from_utf8_lossy(&body),
        );
        drop(socket);
        stream.destroy();
        Ok(line)
    };
    match run() {
        Ok(line) => println!("{line}"),
        Err((at, net_error)) => {
            println!("{{\"result\":\"error\",\"at\":\"{at}\",\"net_error\":{net_error}}}")
        }
    }
    new_sessions
}
