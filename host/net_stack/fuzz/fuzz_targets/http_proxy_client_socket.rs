//! Chromium net/http/http_proxy_client_socket.cc over an HTTP proxy's answers to CONNECT, as HttpProxyConnectJob
//! drives it: Connect, and after each 407 an identity (the person's, or the one the cache already gave) and
//! RestartWithAuth, over a scripted socket that answers reads from the replies and then reports the peer's close.
//!
//! The first input byte sets whether the cache holds the proxy's credentials before the first CONNECT (bit 0)
//! and how many 407s are answered (bits 1 and 2); the second seeds how the replies are split. They are run with
//! every byte available to the first read, and split into pieces, some answered ERR_IO_PENDING first and
//! delivered on readiness. Nothing panics, and in each run: every CONNECT is the tunnel's head, with or without
//! the credentials field; OK only follows a 200 with nothing buffered
//! after it, after which reads reach the transport; ERR_PROXY_AUTH_REQUESTED only follows a 407 that keeps only the
//! fields authentication needs, whose challenge the zone's controller (this driver plays the zone's half of each
//! round) has the person prompted for exactly when no identity is left. Both runs read the
//! same first head. Later rounds are not compared: a round's parser is dropped with whatever it read past the
//! 407's body, so whether the next round's reply was already read depends on where reads ended, as in Chrome.

#![no_main]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use apiclient_net_stack::base::auth::AuthCredentials;
use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::network_anonymization_key::NetworkAnonymizationKey;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::http::http_auth::{Scheme, Target};
use apiclient_net_stack::http::http_auth_cache::HttpAuthCache;
use apiclient_net_stack::http::http_auth_controller::HttpAuthController;
use apiclient_net_stack::http::http_auth_handler_factory::HttpAuthHandlerRegistryFactory;
use apiclient_net_stack::http::http_proxy_client_socket::HttpProxyClientSocket;
use apiclient_net_stack::http::proxy_client_socket::{
    handle_proxy_auth_challenge, proxy_authorization_for_round,
};
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::ssl::ssl_info::SslInfo;
use url::Url;
use apiclient_net_stack::base::scheme_host_port::SchemeHostPort;

use libfuzzer_sys::fuzz_target;

const CONNECT_HEAD: &[u8] = b"CONNECT www.endpoint.test:443 HTTP/1.1\r\nHost: www.endpoint.test:443\r\nProxy-Connection: keep-alive\r\nUser-Agent: fuzz-ua\r\n";
const CREDENTIALS: &[u8] = b"Proxy-Authorization: Basic Zm9vOmJhcg==\r\n";

/// SanitizeProxyAuth's kHeadersToKeep.
const KEPT: [&[u8]; 8] = [
    b"connection",
    b"proxy-connection",
    b"keep-alive",
    b"trailer",
    b"transfer-encoding",
    b"upgrade",
    b"content-length",
    b"proxy-authenticate",
];

struct FixedClock;

impl Clock for FixedClock {
    fn now(&mut self) -> Time {
        Time::from_time_t(1234)
    }

    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(1234)
    }
}

enum Piece {
    Data(Vec<u8>),
    /// The next read answers ERR_IO_PENDING, and the socket is then ready.
    Pending,
}

/// What the socket was asked, shared with the run.
#[derive(Default)]
struct Wire {
    pieces: VecDeque<Piece>,
    writes: Vec<Vec<u8>>,
    disconnected: bool,
}

/// A connected socket whose reads are the pieces in order, then the peer's close; writes complete at once.
struct ScriptedSocket(Rc<RefCell<Wire>>);

impl StreamSocket for ScriptedSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        let mut wire = self.0.borrow_mut();
        match wire.pieces.pop_front() {
            None => 0,
            Some(Piece::Pending) => ERR_IO_PENDING,
            Some(Piece::Data(mut bytes)) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                if n < bytes.len() {
                    wire.pieces.push_front(Piece::Data(bytes.split_off(n)));
                }
                n as NetError
            }
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        self.0.borrow_mut().writes.push(buf.to_vec());
        buf.len() as NetError
    }

    fn disconnect(&mut self) {
        self.0.borrow_mut().disconnected = true;
    }

    fn is_connected(&self) -> bool {
        !self.0.borrow().disconnected
    }

    fn is_connected_and_idle(&self) -> bool {
        let wire = self.0.borrow();
        !wire.disconnected && wire.pieces.is_empty()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        Ok(IpEndPoint::new(
            IpAddress::from_bytes(&[192, 0, 2, 1]),
            3128,
        ))
    }

    fn was_ever_used(&self) -> bool {
        false
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

struct TicksOnly;

impl Clock for TicksOnly {
    fn now(&mut self) -> Time {
        unreachable!("the auth cache reads no wall clock")
    }

    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(1234)
    }
}

/// Waits out ERR_IO_PENDING as the owner would: the socket is ready at once.
fn complete(socket: &mut HttpProxyClientSocket, mut rv: NetError) -> NetError {
    while rv == ERR_IO_PENDING {
        rv = socket.on_transport_read_ready(OK).unwrap_or(ERR_IO_PENDING);
    }
    rv
}

/// The response's head after a round, and checks what the round answered; a 407 also goes through the zone's
/// HandleAuthChallenge, whose result is the round's.
fn check_round(
    socket: &mut HttpProxyClientSocket,
    rv: &mut NetError,
    wire: &Rc<RefCell<Wire>>,
    auth: &RefCell<HttpAuthController>,
) -> Option<Vec<u8>> {
    let head = socket
        .get_connect_response_info()
        .map(|r| r.headers.as_ref().unwrap().clone());
    let socket_rv = *rv;
    if socket_rv == ERR_PROXY_AUTH_REQUESTED {
        let mut response = socket
            .get_connect_response_info()
            .expect("a 407 was read")
            .clone();
        let zone_rv = handle_proxy_auth_challenge(&mut auth.borrow_mut(), &mut response);
        assert!(
            zone_rv == ERR_PROXY_AUTH_REQUESTED || zone_rv < 0,
            "the zone answers a 407 ERR_PROXY_AUTH_REQUESTED or an error, not {zone_rv}"
        );
        if zone_rv == ERR_PROXY_AUTH_REQUESTED {
            let have_auth = auth.borrow().have_auth();
            assert_eq!(
                response.auth_challenge.is_some(),
                !have_auth,
                "a prompt exactly when no identity is left"
            );
        }
        *rv = zone_rv;
    }
    let rv = socket_rv;
    match rv {
        OK => {
            let headers = head.as_ref().expect("a tunnel stands after a head");
            assert_eq!(headers.response_code(), 200, "only a 200 makes the tunnel");
            assert!(socket.is_connected());
            // Reads reach the transport.
            wire.borrow_mut()
                .pieces
                .push_front(Piece::Data(b"x".to_vec()));
            assert_eq!(socket.read_if_ready(&mut [0; 4]), 1);
        }
        ERR_PROXY_AUTH_REQUESTED => {
            let headers = head.as_ref().expect("a 407 was read");
            assert_eq!(headers.response_code(), 407);
            let mut iter = 0;
            while let Some((name, _)) = headers.enumerate_header_lines(&mut iter) {
                assert!(
                    KEPT.iter().any(|k| k.eq_ignore_ascii_case(name)),
                    "SanitizeProxyAuth dropped {:?}",
                    String::from_utf8_lossy(name)
                );
            }
            assert_eq!(
                socket.read_if_ready(&mut [0; 4]),
                ERR_TUNNEL_CONNECTION_FAILED
            );
        }
        _ => assert!(
            rv < 0,
            "a round answers OK, ERR_PROXY_AUTH_REQUESTED or an error, not {rv}"
        ),
    }
    head.map(|h| h.raw_headers().to_vec())
}

/// Runs the tunnel over `pieces`; the first round's head.
fn run(flags: u8, pieces: Vec<Piece>) -> Option<Vec<u8>> {
    let proxy_url = Url::parse("http://proxy.test:3128/", None).expect("an address");
    let cache = Rc::new(RefCell::new(HttpAuthCache::new(false, Box::new(TicksOnly))));
    if flags & 1 != 0 {
        cache.borrow_mut().add(
            &SchemeHostPort::from_url(&proxy_url),
            Target::Proxy,
            "r",
            Scheme::Basic,
            &NetworkAnonymizationKey::default(),
            b"Basic realm=\"r\"",
            &AuthCredentials::new("foo", "bar"),
            "/",
        );
    }
    let auth = Rc::new(RefCell::new(HttpAuthController::new(
        Target::Proxy,
        &proxy_url,
        &NetworkAnonymizationKey::default(),
        cache,
        Rc::new(RefCell::new(
            HttpAuthHandlerRegistryFactory::create_default(None),
        )),
    )));
    let wire = Rc::new(RefCell::new(Wire {
        pieces: pieces.into(),
        ..Wire::default()
    }));
    let endpoint = HostPortPair::new("www.endpoint.test", 443);
    let mut socket = HttpProxyClientSocket::new(
        Box::new(ScriptedSocket(wire.clone())),
        b"fuzz-ua",
        &endpoint,
        Box::new(FixedClock),
    );
    let round_authorization = |auth: &RefCell<HttpAuthController>| {
        proxy_authorization_for_round(&mut auth.borrow_mut(), &endpoint)
            .expect("Basic generates its token")
    };
    let mut restarts_left = (flags >> 1) & 3;
    let mut writes_checked = 0;
    let mut first_head = None;
    let mut rv = socket.connect(round_authorization(&auth).as_deref());
    loop {
        rv = complete(&mut socket, rv);
        // The CONNECTs this round sent: the tunnel's head, with or without the credentials field.
        for write in &wire.borrow().writes[writes_checked..] {
            assert!(write.starts_with(CONNECT_HEAD), "a CONNECT head");
            let rest = &write[CONNECT_HEAD.len()..];
            assert!(
                rest == b"\r\n" || rest == [CREDENTIALS, b"\r\n"].concat(),
                "{rest:?}"
            );
        }
        writes_checked = wire.borrow().writes.len();
        let head = check_round(&mut socket, &mut rv, &wire, &auth);
        if first_head.is_none() {
            first_head = Some(head);
        }
        if rv != ERR_PROXY_AUTH_REQUESTED || restarts_left == 0 {
            return first_head.unwrap();
        }
        restarts_left -= 1;
        let credentials = if auth.borrow().have_auth() {
            AuthCredentials::default()
        } else {
            AuthCredentials::new("foo", "bar")
        };
        auth.borrow_mut().reset_auth(&credentials);
        rv = socket.restart_with_auth(round_authorization(&auth).as_deref());
    }
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 2 {
        return;
    }
    let (flags, mut seed) = (data[0], u32::from(data[1]) | 1);
    let replies = &data[2..];

    let whole = run(flags, vec![Piece::Data(replies.to_vec())]);

    let mut pieces = Vec::new();
    let mut rest = replies;
    while !rest.is_empty() {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        if seed >> 31 != 0 {
            pieces.push(Piece::Pending);
        }
        let n = (((seed >> 16) % 7) as usize + 1).min(rest.len());
        pieces.push(Piece::Data(rest[..n].to_vec()));
        rest = &rest[n..];
    }
    let split = run(flags, pieces);
    assert_eq!(
        whole, split,
        "one read and split reads read the same first head"
    );
});
