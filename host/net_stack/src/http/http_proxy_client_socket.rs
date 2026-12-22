//! Chromium net/http/http_proxy_client_socket.cc at 159.0.8154.112: a tunnel through an HTTP proxy (RFC 9110
//! §9.3.6 CONNECT). The tunnel stands once the proxy answers 200 with nothing after its head; a 407 is answered by
//! RestartWithAuth on the same connection once its body is drained; any other answer fails the tunnel, so no
//! proxy byte reaches the page as the origin's. The auth controller is the zone's (docs/net-stack-design.md §3):
//! Connect and RestartWithAuth take the round's `Proxy-Authorization` value the zone computed
//! (proxy_client_socket::proxy_authorization_for_round), and a 407 answers ERR_PROXY_AUTH_REQUESTED with the
//! sanitized response, the zone's HandleAuthChallenge input. ProxyDelegate's hooks are not called: Chrome's
//! NetworkServiceProxyDelegate adds tunnel headers only for a custom proxy configuration's proxies, and the
//! zone's proxies come from the environment (proxy.rs).
//!
//! The owner reports the transport's readiness while Connect or RestartWithAuth waits: `on_transport_read_ready`
//! once a ReadIfReady that answered ERR_IO_PENDING can be retried, `on_transport_write_complete` once a pending
//! Write finished; each returns the operation's result once it completes. Once the tunnel stands, reads and
//! writes pass to the transport.

use std::cell::{Ref, RefCell};
use std::rc::Rc;

use super::http_request_headers::{HttpRequestHeaders, K_PROXY_AUTHORIZATION};
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use super::http_stream_parser::HttpStreamParser;
use super::http_version::HttpVersion;
use super::proxy_client_socket::{build_tunnel_request, sanitize_proxy_auth, tunnel_request_info};
use crate::base::host_port_pair::HostPortPair;
use crate::base::io_buffer::{GrowableIoBuffer, IoBuffer};
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::time::Clock;
use crate::socket::stream_socket::StreamSocket;
use crate::ssl::ssl_config::NextProto;
use crate::ssl::ssl_info::SslInfo;

/// kDrainBodyBufferSize: a 407's body is usually a short error page.
const K_DRAIN_BODY_BUFFER_SIZE: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    CalculateHeaders,
    CalculateHeadersComplete,
    SendRequest,
    SendRequestComplete,
    ReadHeaders,
    ReadHeadersComplete,
    ProcessResponseHeaders,
    ProcessResponseHeadersComplete,
    ProcessResponseCode,
    DrainBody,
    DrainBodyComplete,
    Done,
}

pub struct HttpProxyClientSocket {
    next_state: State,
    /// user_callback_: Connect or RestartWithAuth answered ERR_IO_PENDING.
    user_callback_pending: bool,
    /// The CONNECT's URL (`https://` and the endpoint) and method, which the parser reads.
    request: HttpRequestInfo,
    user_agent: Vec<u8>,
    response: Rc<RefCell<HttpResponseInfo>>,
    drain_buf: Option<IoBuffer>,
    socket: Box<dyn StreamSocket>,
    http_stream_parser: Option<HttpStreamParser>,
    /// The clock each round's parser stamps with, while no parser holds it.
    clock: Option<Box<dyn Clock>>,
    /// The socket carried an earlier round: credentials were sent on it.
    is_reused: bool,
    /// The host and port the tunnel reaches.
    endpoint: HostPortPair,
    /// The round's `Proxy-Authorization` value, as the zone computed it; None for a round that carries none.
    round_authorization: Option<Vec<u8>>,
    request_line: Vec<u8>,
    request_headers: HttpRequestHeaders,
    authorization_headers: HttpRequestHeaders,
}

impl HttpProxyClientSocket {
    /// A tunnel to `endpoint` over `socket`, a fresh connection to the proxy. `clock` stamps each round's
    /// request and response times.
    pub fn new(
        socket: Box<dyn StreamSocket>,
        user_agent: &[u8],
        endpoint: &HostPortPair,
        clock: Box<dyn Clock>,
    ) -> Self {
        Self {
            next_state: State::None,
            user_callback_pending: false,
            request: tunnel_request_info(endpoint),
            user_agent: user_agent.to_vec(),
            response: Rc::default(),
            drain_buf: None,
            socket,
            http_stream_parser: None,
            clock: Some(clock),
            is_reused: false,
            endpoint: endpoint.clone(),
            round_authorization: None,
            request_line: Vec::new(),
            request_headers: HttpRequestHeaders::new(),
            authorization_headers: HttpRequestHeaders::new(),
        }
    }

    /// GetConnectResponseInfo: the proxy's answer to CONNECT, once its head was read.
    pub fn get_connect_response_info(&self) -> Option<Ref<'_, HttpResponseInfo>> {
        let response = self.response.borrow();
        response.headers.is_some().then_some(response)
    }

    /// Connect: CONNECT carrying `proxy_authorization`, the value the zone computed for the first round. OK once
    /// the tunnel stands; ERR_PROXY_AUTH_REQUESTED after a 407, with the sanitized 407 in the response; another
    /// error; or ERR_IO_PENDING.
    pub fn connect(&mut self, proxy_authorization: Option<&[u8]>) -> NetError {
        debug_assert!(!self.user_callback_pending);
        if self.next_state == State::Done {
            return OK;
        }
        debug_assert_eq!(self.next_state, State::None);
        self.round_authorization = proxy_authorization.map(<[u8]>::to_vec);
        self.next_state = State::CalculateHeaders;
        let rv = self.do_loop(OK);
        if rv == ERR_IO_PENDING {
            self.user_callback_pending = true;
        }
        rv
    }

    /// RestartWithAuth: after a 407, CONNECT again on the same connection carrying `proxy_authorization`, the
    /// value the zone computed for the round from the identity its controller now has, once the 407's body is
    /// drained. ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH when the connection cannot carry it, after which a
    /// new connection is the caller's.
    pub fn restart_with_auth(&mut self, proxy_authorization: Option<&[u8]>) -> NetError {
        debug_assert_eq!(self.next_state, State::None);
        debug_assert!(!self.user_callback_pending);
        self.round_authorization = proxy_authorization.map(<[u8]>::to_vec);
        let rv = self.prepare_for_auth_restart();
        if rv != OK {
            return rv;
        }
        let rv = self.do_loop(OK);
        if rv == ERR_IO_PENDING {
            self.user_callback_pending = true;
        }
        rv
    }

    /// The transport's owner: a ReadIfReady the parser issued may be retried (OK) or failed. The pending
    /// Connect's result once it completes.
    pub fn on_transport_read_ready(&mut self, result: NetError) -> Option<NetError> {
        let parser = self
            .http_stream_parser
            .as_mut()
            .expect("a transport read waits for the parser");
        let rv = parser.on_read_ready(&mut *self.socket, result);
        self.on_io_complete(rv)
    }

    /// The transport's owner: a Write the parser issued that answered ERR_IO_PENDING wrote `result` bytes or
    /// failed. The pending Connect's result once it completes.
    pub fn on_transport_write_complete(&mut self, result: NetError) -> Option<NetError> {
        let parser = self
            .http_stream_parser
            .as_mut()
            .expect("a transport write waits for the parser");
        let rv = parser.on_io_complete(&mut *self.socket, result);
        self.on_io_complete(rv)
    }

    /// OnIOComplete, then DoCallback once the loop no longer waits.
    fn on_io_complete(&mut self, result: NetError) -> Option<NetError> {
        if result == ERR_IO_PENDING {
            return None;
        }
        debug_assert!(!matches!(self.next_state, State::None | State::Done));
        let rv = self.do_loop(result);
        if rv == ERR_IO_PENDING {
            return None;
        }
        assert!(
            std::mem::take(&mut self.user_callback_pending),
            "a completed operation was pending"
        );
        Some(rv)
    }

    /// PrepareForAuthRestart: the connection must stay open and the 407 framed, so its body can be drained.
    fn prepare_for_auth_restart(&mut self) -> NetError {
        let keep_alive = match self.response.borrow().headers.as_ref() {
            None => return ERR_CONNECTION_RESET,
            Some(headers) => headers.is_keep_alive(),
        };
        let parser = self
            .http_stream_parser
            .as_ref()
            .expect("a 407 was read by the parser");
        if !keep_alive || !parser.can_find_end_of_response() || !self.socket.is_connected() {
            self.socket.disconnect();
            return ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH;
        }
        if !parser.is_response_body_complete() {
            self.next_state = State::DrainBody;
            self.drain_buf = Some(IoBuffer::new(K_DRAIN_BODY_BUFFER_SIZE));
            return OK;
        }
        self.did_drain_body_for_auth_restart()
    }

    /// DidDrainBodyForAuthRestart: with nothing more to read, the next round starts on this connection.
    fn did_drain_body_for_auth_restart(&mut self) -> NetError {
        if !self.socket.is_connected_and_idle() {
            return ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH;
        }
        self.next_state = State::CalculateHeaders;
        self.is_reused = true;
        self.drain_buf = None;
        let parser = self
            .http_stream_parser
            .take()
            .expect("the drained 407 was read by the parser");
        self.clock = Some(parser.into_clock());
        self.request_line.clear();
        self.request_headers.clear();
        self.authorization_headers.clear();
        self.response = Rc::default();
        OK
    }

    fn do_loop(&mut self, last_io_result: NetError) -> NetError {
        debug_assert!(!matches!(self.next_state, State::None | State::Done));
        let mut rv = last_io_result;
        loop {
            let state = std::mem::replace(&mut self.next_state, State::None);
            rv = match state {
                State::CalculateHeaders => {
                    debug_assert_eq!(rv, OK);
                    self.do_calculate_headers()
                }
                State::CalculateHeadersComplete => self.do_calculate_headers_complete(rv),
                State::SendRequest => {
                    debug_assert_eq!(rv, OK);
                    self.do_send_request()
                }
                State::SendRequestComplete => self.do_send_request_complete(rv),
                State::ReadHeaders => {
                    debug_assert_eq!(rv, OK);
                    self.do_read_headers()
                }
                State::ReadHeadersComplete => self.do_read_headers_complete(rv),
                State::ProcessResponseHeaders => {
                    debug_assert_eq!(rv, OK);
                    self.do_process_response_headers()
                }
                State::ProcessResponseHeadersComplete => {
                    self.do_process_response_headers_complete(rv)
                }
                State::ProcessResponseCode => {
                    debug_assert_eq!(rv, OK);
                    self.do_process_response_code()
                }
                State::DrainBody => {
                    debug_assert_eq!(rv, OK);
                    self.do_drain_body()
                }
                State::DrainBodyComplete => self.do_drain_body_complete(rv),
                State::None | State::Done => unreachable!("the loop runs only between states"),
            };
            if rv == ERR_IO_PENDING || matches!(self.next_state, State::None | State::Done) {
                return rv;
            }
        }
    }

    /// DoCalculateHeaders: the round's credentials field, once per round; a round whose request line is built
    /// resends it. DoGenerateAuthToken ran in the zone, which computed the value.
    fn do_calculate_headers(&mut self) -> NetError {
        if !self.request_line.is_empty() {
            self.next_state = State::SendRequest;
            return OK;
        }
        self.next_state = State::CalculateHeadersComplete;
        self.authorization_headers.clear();
        if let Some(value) = &self.round_authorization {
            self.authorization_headers
                .set_header(K_PROXY_AUTHORIZATION, value);
        }
        OK
    }

    fn do_calculate_headers_complete(&mut self, result: NetError) -> NetError {
        debug_assert_ne!(result, ERR_IO_PENDING);
        if result != OK {
            return result;
        }
        self.next_state = State::SendRequest;
        result
    }

    /// DoSendRequest: the CONNECT head, built once per round, through a parser of the round's own.
    fn do_send_request(&mut self) -> NetError {
        self.next_state = State::SendRequestComplete;
        if self.request_line.is_empty() {
            debug_assert!(self.request_headers.is_empty());
            let mut extra_headers = HttpRequestHeaders::new();
            extra_headers.merge_from(&self.authorization_headers);
            (self.request_line, self.request_headers) =
                build_tunnel_request(&self.endpoint, &extra_headers, &self.user_agent);
        }
        let clock = match self.clock.take() {
            Some(clock) => clock,
            None => self
                .http_stream_parser
                .take()
                .expect("a round's parser holds the clock")
                .into_clock(),
        };
        let parser = self.http_stream_parser.insert(HttpStreamParser::new(
            self.is_reused,
            self.request.url.clone(),
            &self.request.method,
            None,
            GrowableIoBuffer::new(),
            clock,
        ));
        parser.send_request(
            &mut *self.socket,
            &self.request_line,
            &self.request_headers,
            self.response.clone(),
        )
    }

    fn do_send_request_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            return result;
        }
        self.next_state = State::ReadHeaders;
        OK
    }

    fn do_read_headers(&mut self) -> NetError {
        self.next_state = State::ReadHeadersComplete;
        self.http_stream_parser
            .as_mut()
            .expect("the round's parser sent the request")
            .read_response_headers(&mut *self.socket)
    }

    /// DoReadHeadersComplete: a tunnel needs an HTTP/1.x status line.
    fn do_read_headers_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            return result;
        }
        let version = self
            .response
            .borrow()
            .headers
            .as_ref()
            .expect("a read head set the response's headers")
            .get_http_version();
        if version < HttpVersion::new(1, 0) {
            return ERR_TUNNEL_CONNECTION_FAILED;
        }
        self.next_state = State::ProcessResponseHeaders;
        OK
    }

    /// DoProcessResponseHeaders: the ProxyDelegate's OnTunnelHeadersReceived, which answers OK at once (see the
    /// file's comment).
    fn do_process_response_headers(&mut self) -> NetError {
        self.next_state = State::ProcessResponseHeadersComplete;
        OK
    }

    fn do_process_response_headers_complete(&mut self, result: NetError) -> NetError {
        debug_assert_ne!(result, ERR_IO_PENDING);
        if result != OK {
            return result;
        }
        self.next_state = State::ProcessResponseCode;
        OK
    }

    /// DoProcessResponseCode. A 200 with bytes after its head fails: they would be read as the origin's. A 407
    /// keeps only the fields authentication needs and goes to the zone, whose controller handles the challenge.
    /// Anything else fails, since an attacker posing as the proxy could otherwise answer as the origin
    /// (crbug.com/7338, crbug.com/137891).
    fn do_process_response_code(&mut self) -> NetError {
        let response_code = self
            .response
            .borrow()
            .headers
            .as_ref()
            .expect("a read head set the response's headers")
            .response_code();
        match response_code {
            200 => {
                let parser = self
                    .http_stream_parser
                    .as_ref()
                    .expect("the round's parser read the head");
                if parser.is_more_data_buffered() {
                    return ERR_TUNNEL_CONNECTION_FAILED;
                }
                self.next_state = State::Done;
                OK
            }
            407 => {
                // The next state stays None: RestartWithAuth continues.
                sanitize_proxy_auth(&mut self.response.borrow_mut());
                ERR_PROXY_AUTH_REQUESTED
            }
            _ => ERR_TUNNEL_CONNECTION_FAILED,
        }
    }

    fn do_drain_body(&mut self) -> NetError {
        self.next_state = State::DrainBodyComplete;
        let drain_buf = self
            .drain_buf
            .as_ref()
            .expect("PrepareForAuthRestart made the drain buffer");
        self.http_stream_parser
            .as_mut()
            .expect("the 407 was read by the parser")
            .read_response_body(&mut *self.socket, drain_buf, K_DRAIN_BODY_BUFFER_SIZE)
    }

    fn do_drain_body_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            return ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH;
        }
        let complete = self
            .http_stream_parser
            .as_ref()
            .expect("the 407 was read by the parser")
            .is_response_body_complete();
        if !complete {
            self.next_state = State::DrainBody;
            return OK;
        }
        self.did_drain_body_for_auth_restart()
    }

    /// CheckDone: the tunnel stands. Before it does, the bytes on the connection are the proxy's, which an
    /// attacker on the path may control, so they are never read as the origin's (crbug.com/8473). The only way
    /// to be asked is after a 407 the person declined to answer.
    fn check_done(&self) -> bool {
        if self.next_state != State::Done {
            debug_assert_eq!(
                self.response
                    .borrow()
                    .headers
                    .as_ref()
                    .map(|h| h.response_code()),
                Some(407)
            );
            return false;
        }
        true
    }
}

/// The tunnel is the byte stream to the origin that the TLS socket runs over.
impl StreamSocket for HttpProxyClientSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        debug_assert!(!self.user_callback_pending);
        if !self.check_done() {
            return ERR_TUNNEL_CONNECTION_FAILED;
        }
        self.socket.read_if_ready(buf)
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        debug_assert_eq!(self.next_state, State::Done);
        debug_assert!(!self.user_callback_pending);
        self.socket.write(buf)
    }

    /// Disconnect: the connection closes, and the states Connect set are reset.
    fn disconnect(&mut self) {
        self.socket.disconnect();
        self.next_state = State::None;
        self.user_callback_pending = false;
    }

    fn is_connected(&self) -> bool {
        self.next_state == State::Done && self.socket.is_connected()
    }

    fn is_connected_and_idle(&self) -> bool {
        self.next_state == State::Done && self.socket.is_connected_and_idle()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        self.socket.get_peer_address()
    }

    /// GetSSLInfo: none, even over TLS to the proxy; this socket is the tunnel to the origin.
    /// WasEverUsed: the tunnel's transport's.
    fn was_ever_used(&self) -> bool {
        self.socket.was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }

    /// GetNegotiatedProtocol: kProtoUnknown, whatever ALPN chose with the proxy.
    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        None
    }
}
