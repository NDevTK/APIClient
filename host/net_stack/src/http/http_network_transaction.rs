//! Chromium net/http/http_network_transaction.cc at 159.0.8154.112: one request's exchange below URLRequestHttpJob.
//! It asks a stream of its HttpStreamFactory, builds the head (BuildRequestHeaders), sends it, reads past
//! informational responses to the final head, and reads the body; a request on a reused connection that failed
//! before any head arrived, or drew a 408, is sent again on another, and a 421 once more without pooling.
//!
//! The transaction lives in an Rc and its methods take &self: its stream's callbacks and the factory's answer
//! re-enter it. No borrow is held across a call that can run a callback.
//!
//! Named residual. Not covered: authentication rounds (401 and 407 answer as responses, §3 of
//! docs/net-stack-design.md puts the controller in the zone), the connected callback, Alt-Svc and Report-To/NEL
//! processing, the Early Hints callback, HTTP_1_1_REQUIRED, client certificates and early data. Next diff: each
//! with the TLS switch, which brings HTTP/2 and TLS streams through this transaction. Absence shows as a 401 whose
//! restart is not made on the same connection, or a 103's preload hints never reaching the page.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::http_request_headers::{
    HttpRequestHeaders, K_CONNECTION, K_CONTENT_LENGTH, K_HOST, K_PROXY_CONNECTION,
    K_TRANSFER_ENCODING,
};
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use super::http_status_code::{HTTP_EARLY_HINTS, HTTP_MISDIRECTED_REQUEST, HTTP_REQUEST_TIMEOUT};
use super::http_stream::HttpStream;
use super::http_util::{parse_accept_encoding, parse_content_encoding};
use super::http_version::HttpVersion;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::proxy_chain::ProxyChain;
use crate::base::request_priority::RequestPriority;
use crate::base::time::TimeTicks;
use crate::base::url_util::get_host_and_optional_port;
use crate::filter::filter_source_stream::parse_encoding_type;
use crate::filter::source_stream_type::SourceStreamType;
use crate::ssl::ssl_config::{NextProto, next_proto_to_string};

/// kMaxRetryAttemptsOnConnectionErrors: resends on a reused connection that failed, before
/// ERR_TOO_MANY_RETRIES.
const K_MAX_RETRY_ATTEMPTS_ON_CONNECTION_ERRORS: usize = 50;

/// HttpStreamRequest: a stream being made for a transaction. Dropping it cancels the request.
pub trait HttpStreamRequest {
    /// negotiated_protocol: what ALPN chose for the stream's connection; None (kProtoUnknown) without ALPN.
    fn negotiated_protocol(&self) -> Option<NextProto>;
}

/// HttpStreamFactory::RequestStream, as a transaction calls it.
pub trait HttpStreamFactory {
    /// base::TimeTicks::Now, by the clock that the streams state their times by.
    fn now_ticks(&self) -> TimeTicks;

    /// A stream for `request_info` at `priority`. The factory answers `delegate`'s on_stream_ready or
    /// on_stream_failed later, never inside this call, unless the request was dropped first.
    /// `enable_ip_based_pooling` and `enable_alternative_services` are false on the retry after a 421.
    fn request_stream(
        &self,
        request_info: &Rc<HttpRequestInfo>,
        priority: RequestPriority,
        delegate: Weak<HttpNetworkTransaction>,
        enable_ip_based_pooling: bool,
        enable_alternative_services: bool,
    ) -> Box<dyn HttpStreamRequest>;

    /// HttpStream::Drain: takes over a stream whose body was read in part, and gives its connection back once the rest was read, if
    /// that is short.
    fn drain(&self, stream: Rc<dyn HttpStream>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    CreateStream,
    CreateStreamComplete,
    ConnectedCallback,
    ConnectedCallbackComplete,
    InitStream,
    InitStreamComplete,
    InitRequestBody,
    InitRequestBodyComplete,
    BuildRequest,
    BuildRequestComplete,
    SendRequest,
    SendRequestComplete,
    ReadHeaders,
    ReadHeadersComplete,
    ReadBody,
    ReadBodyComplete,
}

/// RetryReason, the reasons an HTTP/1.x stream over a TCP connection can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RetryReason {
    ConnectionReset,
    ConnectionClosed,
    ConnectionAborted,
    SocketNotConnected,
    EmptyResponse,
    HttpRequestTimeout,
    HttpMisdirectedRequest,
}

/// HttpTransaction::ConnectedCallback: told of the address at the other end of each connection that a request is about to go over, and whether that is
/// of a proxy. It answers whether the request goes on, or ERR_IO_PENDING, and has the rest of it by what it was given.
pub type ConnectedCallback = Box<dyn Fn(&IpEndPoint, bool, CompletionOnceCallback) -> NetError>;

struct Inner {
    next_state: State,
    /// The request, until the final head is read.
    request: Option<Rc<HttpRequestInfo>>,
    stream_request: Option<Box<dyn HttpStreamRequest>>,
    stream: Option<Rc<dyn HttpStream>>,
    proxy_chain: ProxyChain,
    /// The response the stream fills, replaced on a restart.
    response: Rc<RefCell<HttpResponseInfo>>,
    request_headers: HttpRequestHeaders,
    read_buf: Option<IoBuffer>,
    read_buf_len: usize,
    /// The final head was read, and its body is the response's.
    headers_valid: bool,
    /// An informational (1xx) response was read for this request. Its headers are gone from `response`, so that a
    /// connection closed before the final head is an error, and the request still counts as answered.
    received_informational_response: bool,
    send_start_time: TimeTicks,
    /// send_end_time_ is set: the stream sent the whole request, head and body.
    send_end: bool,
    can_send_early_data: bool,
    enable_ip_based_pooling: bool,
    enable_alternative_services: bool,
    retry_attempts_on_connection_errors: usize,
}

pub struct HttpNetworkTransaction {
    priority: Cell<RequestPriority>,
    factory: Rc<dyn HttpStreamFactory>,
    this: Weak<HttpNetworkTransaction>,
    inner: RefCell<Inner>,
    /// callback_: the caller's operation that answered ERR_IO_PENDING.
    callback: RefCell<Option<CompletionOnceCallback>>,
    connected_callback: RefCell<Option<ConnectedCallback>>,
    destroyed: Cell<bool>,
}

/// GetRetryReasonForIOError, for the errors an HTTP/1.x stream answers.
fn get_retry_reason_for_io_error(error: NetError) -> Option<RetryReason> {
    match error {
        ERR_CONNECTION_RESET => Some(RetryReason::ConnectionReset),
        ERR_CONNECTION_CLOSED => Some(RetryReason::ConnectionClosed),
        ERR_CONNECTION_ABORTED => Some(RetryReason::ConnectionAborted),
        ERR_SOCKET_NOT_CONNECTED => Some(RetryReason::SocketNotConnected),
        ERR_EMPTY_RESPONSE => Some(RetryReason::EmptyResponse),
        ERR_EARLY_DATA_REJECTED
        | ERR_WRONG_VERSION_ON_EARLY_DATA
        | ERR_HTTP2_PING_FAILED
        | ERR_HTTP2_SERVER_REFUSED_STREAM
        | ERR_QUIC_HANDSHAKE_FAILED
        | ERR_QUIC_GOAWAY_REQUEST_CAN_BE_RETRIED
        | ERR_QUIC_PROTOCOL_ERROR => {
            apiclient_check::dfail!(
                "an early-data, HTTP/2 or QUIC stream's retry reason; HandleIOError's retries for those land with \
                 the streams that answer them"
            );
            None
        }
        _ => None,
    }
}

impl HttpNetworkTransaction {
    /// A transaction at `priority` whose streams come from `factory`.
    pub fn new(priority: RequestPriority, factory: Rc<dyn HttpStreamFactory>) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            priority: Cell::new(priority),
            factory,
            this: this.clone(),
            inner: RefCell::new(Inner {
                next_state: State::None,
                request: None,
                stream_request: None,
                stream: None,
                proxy_chain: ProxyChain::direct(),
                response: Rc::default(),
                request_headers: HttpRequestHeaders::new(),
                read_buf: None,
                read_buf_len: 0,
                headers_valid: false,
                send_start_time: TimeTicks::default(),
                send_end: false,
                received_informational_response: false,
                can_send_early_data: false,
                enable_ip_based_pooling: true,
                enable_alternative_services: true,
                retry_attempts_on_connection_errors: 0,
            }),
            callback: RefCell::new(None),
            connected_callback: RefCell::default(),
            destroyed: Cell::new(false),
        })
    }

    /// SetConnectedCallback, before Start.
    pub fn set_connected_callback(&self, callback: ConnectedCallback) {
        *self.connected_callback.borrow_mut() = Some(callback);
    }

    /// Start: sends `request_info`; always ERR_IO_PENDING, since the stream is asked of the factory. `callback`
    /// runs once the final head is read, or with the error that ended the exchange.
    pub fn start(
        &self,
        request_info: Rc<HttpRequestInfo>,
        callback: CompletionOnceCallback,
    ) -> NetError {
        {
            let mut inner = self.inner.borrow_mut();
            assert_eq!(inner.next_state, State::None, "a transaction starts once");
            // IDEMPOTENT is never set, so DEFAULT_IDEMPOTENCY's safe methods (RFC 9110 §9.2.1) may go early.
            inner.can_send_early_data = matches!(
                request_info.method.as_slice(),
                b"GET" | b"HEAD" | b"OPTIONS" | b"TRACE"
            );
            inner.request = Some(request_info);
            inner.next_state = State::CreateStream;
        }
        let rv = self.do_loop(OK);
        assert_eq!(rv, ERR_IO_PENDING, "DoCreateStream always waits");
        self.wait(callback);
        rv
    }

    /// Read: up to `buf_len` body bytes into `buf`; 0 at the body's end, an error, or ERR_IO_PENDING, after
    /// which `callback` runs.
    pub fn read(
        &self,
        buf: &IoBuffer,
        buf_len: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        assert!(buf_len > 0, "a read asks for at least one byte");
        {
            let mut inner = self.inner.borrow_mut();
            let has_headers = inner.response.borrow().headers.is_some();
            if inner.headers_valid && has_headers && inner.stream_request.is_some() {
                // A tunnel's 407 the person declined: the proxy's bytes are never read as the origin's
                // (crbug.com/8473).
                return ERR_TUNNEL_CONNECTION_FAILED;
            }
            inner.next_state = State::ReadBody;
            inner.read_buf = Some(buf.clone());
            inner.read_buf_len = buf_len;
        }
        let rv = self.do_loop(OK);
        if rv == ERR_IO_PENDING {
            self.wait(callback);
        }
        rv
    }

    /// GetResponseInfo: the response, shared with the stream that fills it.
    pub fn get_response_info(&self) -> Rc<RefCell<HttpResponseInfo>> {
        self.inner.borrow().response.clone()
    }

    /// The request's head as BuildRequestHeaders made it, once built.
    pub fn request_headers(&self) -> HttpRequestHeaders {
        self.inner.borrow().request_headers.clone()
    }

    /// Whether the stream sent the whole request on the current attempt (send_end_time_ is set).
    pub fn request_sent(&self) -> bool {
        self.inner.borrow().send_end
    }

    /// GetLoadTimingInfo: none before there is a stream, and of one that let go of its connection.
    pub fn get_load_timing_info(&self) -> Option<LoadTimingInfo> {
        let mut info = LoadTimingInfo::default();
        if !self.stream()?.get_load_timing_info(&mut info) {
            return None;
        }
        info.send_start = self.inner.borrow().send_start_time;
        Some(info)
    }

    /// The stream, once the factory gave one and until it is reset.
    pub fn stream(&self) -> Option<Rc<dyn HttpStream>> {
        self.inner.borrow().stream.clone()
    }

    pub fn set_priority(&self, priority: RequestPriority) {
        self.priority.set(priority);
        if let Some(stream) = self.stream() {
            stream.set_priority(priority);
        }
    }

    /// OnStreamReady: the factory's stream, over `proxy_chain`.
    pub fn on_stream_ready(&self, proxy_chain: ProxyChain, stream: Rc<dyn HttpStream>) {
        {
            let mut inner = self.inner.borrow_mut();
            assert_eq!(inner.next_state, State::CreateStreamComplete);
            let negotiated_protocol = inner
                .stream_request
                .as_ref()
                .expect("a stream answers a stream request")
                .negotiated_protocol();
            inner.stream = Some(stream);
            inner.proxy_chain = proxy_chain;
            let mut response = inner.response.borrow_mut();
            response.was_alpn_negotiated = negotiated_protocol.is_some();
            response.alpn_negotiated_protocol =
                next_proto_to_string(negotiated_protocol).to_owned();
            response.was_fetched_via_spdy = negotiated_protocol == Some(NextProto::Http2);
        }
        self.on_io_complete(OK);
    }

    /// OnStreamFailed: the factory made no stream.
    pub fn on_stream_failed(&self, result: NetError, proxy_chain: ProxyChain) {
        assert_ne!(result, OK);
        {
            let mut inner = self.inner.borrow_mut();
            assert_eq!(inner.next_state, State::CreateStreamComplete);
            assert!(inner.stream.is_none());
            inner.proxy_chain = proxy_chain;
        }
        self.on_io_complete(result);
    }

    /// OnNeedsProxyAuth, for a tunnel whose 407 no identity answers (the zone's CancelAuth): `proxy_response`,
    /// the CONNECT's 407 after SanitizeProxyAuth, is the response, its stream request kept, so Read never reads
    /// the proxy's bytes as the origin's.
    pub fn on_needs_proxy_auth(&self, proxy_response: HttpResponseInfo, proxy_chain: ProxyChain) {
        {
            let mut inner = self.inner.borrow_mut();
            assert_eq!(inner.next_state, State::CreateStreamComplete);
            assert!(
                inner.stream_request.is_some(),
                "a tunnel's challenge answers the transaction's stream request"
            );
            assert_eq!(
                proxy_response.headers.as_ref().map(|h| h.response_code()),
                Some(407),
                "a tunnel's challenge is its 407"
            );
            let mut response = inner.response.borrow_mut();
            response.headers = proxy_response.headers;
            response.auth_challenge = proxy_response.auth_challenge;
            drop(response);
            inner.proxy_chain = proxy_chain;
        }
        let rv = if self.content_encodings_valid() {
            self.inner.borrow_mut().headers_valid = true;
            OK
        } else {
            ERR_CONTENT_DECODING_FAILED
        };
        let callback = self
            .callback
            .take()
            .expect("Start's callback waits for the stream");
        callback(rv);
    }

    /// ~HttpNetworkTransaction: a stream whose response is read to its end goes back to its pool, one that nobody reads now has the
    /// rest of its body drained, and one that cannot carry another request, or whose exchange stopped midway, is closed. No callback
    /// runs after.
    pub fn destroy(&self) {
        assert!(
            !self.destroyed.replace(true),
            "a transaction is destroyed once"
        );
        self.callback.take();
        let mut inner = self.inner.borrow_mut();
        inner.stream_request = None;
        if let Some(stream) = inner.stream.take() {
            let mut drained = false;
            if !stream.can_reuse_connection() || inner.next_state != State::None {
                stream.close(true);
            } else if stream.is_response_body_complete() {
                stream.close(false);
            } else {
                self.factory.drain(stream.clone());
                drained = true;
            }
            if !drained {
                stream.destroy();
            }
        }
        if let Some(body) = inner
            .request
            .as_ref()
            .and_then(|r| r.upload_data_stream.clone())
        {
            body.borrow_mut().reset();
        }
    }

    fn wait(&self, callback: CompletionOnceCallback) {
        let previous = self.callback.replace(Some(callback));
        assert!(previous.is_none(), "one operation waits at a time");
    }

    /// io_callback_: the stream's completion of an operation that answered ERR_IO_PENDING.
    fn io_callback(&self) -> CompletionOnceCallback {
        let this = self.this.clone();
        Box::new(move |rv| {
            if let Some(this) = this.upgrade() {
                this.on_io_complete(rv);
            }
        })
    }

    /// OnIOComplete, then DoCallback once the loop no longer waits.
    fn on_io_complete(&self, result: NetError) {
        assert!(
            !self.destroyed.get(),
            "a destroyed transaction is completed nothing"
        );
        let rv = self.do_loop(result);
        if rv != ERR_IO_PENDING {
            let callback = self
                .callback
                .take()
                .expect("an operation that answered ERR_IO_PENDING holds its callback");
            callback(rv);
        }
    }

    fn do_loop(&self, result: NetError) -> NetError {
        let mut rv = result;
        loop {
            let state = {
                let mut inner = self.inner.borrow_mut();
                assert_ne!(
                    inner.next_state,
                    State::None,
                    "the loop runs between states"
                );
                std::mem::replace(&mut inner.next_state, State::None)
            };
            rv = match state {
                State::CreateStream => {
                    debug_assert_eq!(rv, OK);
                    self.do_create_stream()
                }
                State::CreateStreamComplete => self.do_create_stream_complete(rv),
                State::ConnectedCallback => self.do_connected_callback(),
                State::ConnectedCallbackComplete => self.do_connected_callback_complete(rv),
                State::InitStream => {
                    debug_assert_eq!(rv, OK);
                    self.do_init_stream()
                }
                State::InitStreamComplete => self.do_init_stream_complete(rv),
                State::InitRequestBody => {
                    debug_assert_eq!(rv, OK);
                    self.do_init_request_body()
                }
                State::InitRequestBodyComplete => self.do_init_request_body_complete(rv),
                State::BuildRequest => {
                    debug_assert_eq!(rv, OK);
                    self.do_build_request()
                }
                State::BuildRequestComplete => self.do_build_request_complete(rv),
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
                State::ReadBody => {
                    debug_assert_eq!(rv, OK);
                    self.do_read_body()
                }
                State::ReadBodyComplete => self.do_read_body_complete(rv),
                State::None => unreachable!("the loop runs between states"),
            };
            if rv == ERR_IO_PENDING || self.inner.borrow().next_state == State::None {
                return rv;
            }
        }
    }

    fn set_next(&self, state: State) {
        self.inner.borrow_mut().next_state = state;
    }

    fn stream_of(&self) -> Rc<dyn HttpStream> {
        self.stream().expect("the state has its stream")
    }

    fn request_of(&self) -> Rc<HttpRequestInfo> {
        self.inner
            .borrow()
            .request
            .clone()
            .expect("the request is held until the final head")
    }

    /// DoCreateStream: the factory's answer completes the state.
    fn do_create_stream(&self) -> NetError {
        let request = self.request_of();
        let (pooling, alternative_services) = {
            let mut inner = self.inner.borrow_mut();
            inner.next_state = State::CreateStreamComplete;
            if !inner.enable_ip_based_pooling {
                debug_assert!(!inner.enable_alternative_services);
            }
            (
                inner.enable_ip_based_pooling,
                inner.enable_alternative_services,
            )
        };
        let stream_request = self.factory.request_stream(
            &request,
            self.priority.get(),
            self.this.clone(),
            pooling,
            alternative_services,
        );
        self.inner.borrow_mut().stream_request = Some(stream_request);
        ERR_IO_PENDING
    }

    fn do_create_stream_complete(&self, result: NetError) -> NetError {
        let mut inner = self.inner.borrow_mut();
        assert!(inner.stream_request.is_some());
        if result == OK {
            inner.next_state = State::ConnectedCallback;
            assert!(inner.stream.is_some());
        }
        inner.stream_request = None;
        result
    }

    /// DoConnectedCallback: the stream learns its request, a connection the peer closed meanwhile is
    /// retried, and whoever asked is told of the one that it goes over.
    fn do_connected_callback(&self) -> NetError {
        let stream = self.stream_of();
        stream.register_request(self.request_of());
        self.set_next(State::ConnectedCallbackComplete);
        match stream.get_remote_endpoint() {
            Ok(endpoint) => {
                let is_direct = {
                    let inner = self.inner.borrow();
                    inner.response.borrow_mut().remote_endpoint = endpoint.clone();
                    inner.proxy_chain.is_direct()
                };
                match &*self.connected_callback.borrow() {
                    Some(callback) => callback(&endpoint, is_direct, self.io_callback()),
                    None => OK,
                }
            }
            Err(result) => self.handle_io_error(result),
        }
    }

    fn do_connected_callback_complete(&self, result: NetError) -> NetError {
        if result != OK {
            if let Some(stream) = self.stream() {
                stream.close(false);
            }
            return result;
        }
        self.set_next(State::InitStream);
        OK
    }

    fn do_init_stream(&self) -> NetError {
        let stream = self.stream_of();
        let can_send_early_data = {
            let mut inner = self.inner.borrow_mut();
            inner.next_state = State::InitStreamComplete;
            inner.can_send_early_data
        };
        stream.initialize_stream(can_send_early_data, self.priority.get(), self.io_callback())
    }

    /// DoInitStreamComplete. The auth token states that follow are the zone's: its fields are in
    /// extra_headers.
    fn do_init_stream_complete(&self, result: NetError) -> NetError {
        if result != OK {
            let result = if result < 0 {
                self.handle_io_error(result)
            } else {
                result
            };
            self.reset_stream();
            return result;
        }
        self.set_next(State::InitRequestBody);
        OK
    }

    fn do_init_request_body(&self) -> NetError {
        self.set_next(State::InitRequestBodyComplete);
        let Some(body) = self.request_of().upload_data_stream.clone() else {
            return OK;
        };
        let mut body = body.borrow_mut();
        let rv = body.init();
        assert!(
            rv != ERR_IO_PENDING || !body.is_in_memory(),
            "an in-memory body initializes at once"
        );
        rv
    }

    fn do_init_request_body_complete(&self, result: NetError) -> NetError {
        if result == OK {
            self.set_next(State::BuildRequest);
        }
        result
    }

    /// BuildRequestHeaders: `Host`, the persistent connection Chrome asks of an HTTP/1.0 peer, the body's
    /// length, then the request's own fields merged in, each keeping its first position. The load-flag cache
    /// fields and the credentials fields are the zone's, among the request's own.
    fn build_request_headers(&self, using_http_proxy_without_tunnel: bool) -> NetError {
        let request = self.request_of();
        let mut inner = self.inner.borrow_mut();
        let headers = &mut inner.request_headers;
        headers.set_header(K_HOST, get_host_and_optional_port(&request.url).as_bytes());
        if using_http_proxy_without_tunnel {
            headers.set_header(K_PROXY_CONNECTION, b"keep-alive");
        } else {
            headers.set_header(K_CONNECTION, b"keep-alive");
        }
        if let Some(body) = &request.upload_data_stream {
            let body = body.borrow();
            if body.is_chunked() {
                headers.set_header(K_TRANSFER_ENCODING, b"chunked");
            } else {
                headers.set_header(K_CONTENT_LENGTH, body.size().to_string().as_bytes());
            }
        } else if request.method == b"POST" || request.method == b"PUT" {
            // An empty POST or PUT still states its length, as IE and Safari do.
            headers.set_header(K_CONTENT_LENGTH, b"0");
        }
        headers.merge_from(&request.extra_headers);
        OK
    }

    fn do_build_request(&self) -> NetError {
        let using_http_proxy_without_tunnel = {
            let mut inner = self.inner.borrow_mut();
            inner.next_state = State::BuildRequestComplete;
            inner.headers_valid = false;
            if !inner.request_headers.is_empty() {
                return OK;
            }
            inner.proxy_chain.is_get_to_proxy_allowed()
                && inner
                    .request
                    .as_ref()
                    .expect("the request is held until the final head")
                    .url
                    .scheme()
                    == "http"
        };
        self.build_request_headers(using_http_proxy_without_tunnel)
    }

    fn do_build_request_complete(&self, result: NetError) -> NetError {
        if result == OK {
            self.set_next(State::SendRequest);
        }
        result
    }

    fn do_send_request(&self) -> NetError {
        let stream = self.stream_of();
        let now = self.factory.now_ticks();
        let (headers, response) = {
            let mut inner = self.inner.borrow_mut();
            inner.send_start_time = now;
            inner.next_state = State::SendRequestComplete;
            (inner.request_headers.clone(), inner.response.clone())
        };
        stream.send_request(&headers, response, self.io_callback())
    }

    fn do_send_request_complete(&self, result: NetError) -> NetError {
        if result < 0 {
            return self.handle_io_error(result);
        }
        let mut inner = self.inner.borrow_mut();
        inner.send_end = true;
        inner.next_state = State::ReadHeaders;
        drop(inner);
        OK
    }

    fn do_read_headers(&self) -> NetError {
        self.set_next(State::ReadHeadersComplete);
        self.stream_of().read_response_headers(self.io_callback())
    }

    fn response_code(&self) -> i32 {
        self.inner
            .borrow()
            .response
            .borrow()
            .headers
            .as_ref()
            .expect("a read head set the response's headers")
            .response_code()
    }

    /// An informational response is over, and the head that follows it is read.
    fn read_past_informational_response(&self) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.response.borrow_mut().headers = None;
            inner.received_informational_response = true;
        }
        self.set_next(State::ReadHeaders);
    }

    fn do_read_headers_complete(&self, mut result: NetError) -> NetError {
        // A connection closed after a partial head still answers with what arrived.
        let has_headers = self.inner.borrow().response.borrow().headers.is_some();
        if result == ERR_CONNECTION_CLOSED && has_headers {
            result = OK;
        }
        if result < 0 {
            return self.handle_io_error(result);
        }
        let response_code = self.response_code();
        if response_code == HTTP_EARLY_HINTS {
            self.read_past_informational_response();
            return OK;
        }
        if !self.content_encodings_valid() {
            return ERR_CONTENT_DECODING_FAILED;
        }
        let stream = self.stream_of();
        let connection_info = self.inner.borrow().response.borrow().connection_info;
        // A 408 on a stale HTTP/1.x connection is sent again on another; HTTP/2 and QUIC never need it.
        if response_code == HTTP_REQUEST_TIMEOUT
            && is_http1(connection_info)
            && stream.is_connection_reused()
        {
            self.reset_connection_and_request_for_resend(RetryReason::HttpRequestTimeout);
            return OK;
        }
        let version = self
            .inner
            .borrow()
            .response
            .borrow()
            .headers
            .as_ref()
            .expect("a read head set the response's headers")
            .get_http_version();
        // HTTP/0.9 has no PUT, so a headerless answer to one is a broken server (bugzilla 193921).
        if version < HttpVersion::new(1, 0) && self.request_of().method == b"PUT" {
            return ERR_METHOD_NOT_SUPPORTED;
        }
        // Any other informational response, 100 Continue among them, is skipped, but for a WebSocket's upgrade.
        if response_code / 100 == 1 && self.request_of().websocket.is_none() {
            self.read_past_informational_response();
            return OK;
        }
        let misdirected_retry = {
            let inner = self.inner.borrow();
            let null_source = inner
                .request
                .as_ref()
                .and_then(|r| r.upload_data_stream.as_ref())
                .is_some_and(|b| b.borrow().has_null_source());
            response_code == HTTP_MISDIRECTED_REQUEST
                && (inner.enable_ip_based_pooling || inner.enable_alternative_services)
                && !null_source
        };
        if misdirected_retry {
            {
                let mut inner = self.inner.borrow_mut();
                inner.enable_ip_based_pooling = false;
                inner.enable_alternative_services = false;
            }
            self.reset_connection_and_request_for_resend(RetryReason::HttpMisdirectedRequest);
            return OK;
        }
        let mut inner = self.inner.borrow_mut();
        inner.headers_valid = true;
        inner.request = None;
        OK
    }

    /// ContentEncodingsValid: every coding the response names that this build decodes was one the request
    /// accepted; a redirect passes (crbug.com/714514).
    fn content_encodings_valid(&self) -> bool {
        let inner = self.inner.borrow();
        let response = inner.response.borrow();
        let headers = response
            .headers
            .as_ref()
            .expect("a read head set the response's headers");
        let accept_encoding = inner
            .request_headers
            .get_header(b"Accept-Encoding")
            .unwrap_or_default();
        let Some(allowed_encodings) = parse_accept_encoding(accept_encoding) else {
            return false;
        };
        let content_encoding = headers
            .get_normalized_header(b"Content-Encoding")
            .unwrap_or_default();
        let Some(used_encodings) = parse_content_encoding(&content_encoding) else {
            return false;
        };
        if allowed_encodings.contains(b"*".as_slice()) {
            return true;
        }
        let result = used_encodings.iter().all(|encoding| {
            parse_encoding_type(encoding) == SourceStreamType::Unknown
                || allowed_encodings.contains(encoding)
        });
        result || headers.is_redirect().is_some()
    }

    fn do_read_body(&self) -> NetError {
        let stream = self.stream_of();
        let (buf, len) = {
            let mut inner = self.inner.borrow_mut();
            inner.next_state = State::ReadBodyComplete;
            (
                inner.read_buf.clone().expect("Read named a buffer"),
                inner.read_buf_len,
            )
        };
        stream.read_response_body(&buf, len, self.io_callback())
    }

    /// DoReadBodyComplete: the last read, the one answering 0 or an error, closes the stream, reusable when
    /// its response ended where its framing said.
    fn do_read_body_complete(&self, result: NetError) -> NetError {
        debug_assert_ne!(result, ERR_IO_PENDING);
        if result <= 0 {
            let stream = self.stream_of();
            let keep_alive = stream.is_response_body_complete() && stream.can_reuse_connection();
            stream.close(!keep_alive);
        }
        let mut inner = self.inner.borrow_mut();
        inner.read_buf = None;
        inner.read_buf_len = 0;
        result
    }

    /// HandleIOError: a connection error on a reused connection before any head arrived resends the request.
    fn handle_io_error(&self, error: NetError) -> NetError {
        let Some(retry_reason) = get_retry_reason_for_io_error(error) else {
            return error;
        };
        if !self.should_resend_request() {
            return error;
        }
        {
            let mut inner = self.inner.borrow_mut();
            if inner.retry_attempts_on_connection_errors
                >= K_MAX_RETRY_ATTEMPTS_ON_CONNECTION_ERRORS
            {
                return ERR_TOO_MANY_RETRIES;
            }
            inner.retry_attempts_on_connection_errors += 1;
        }
        self.reset_connection_and_request_for_resend(retry_reason);
        OK
    }

    /// ShouldResendRequest: only a reused connection is retried, so a run of retries ends when the idle
    /// connections do.
    fn should_resend_request(&self) -> bool {
        let connection_is_proven = self.stream_of().is_connection_reused();
        connection_is_proven && !self.has_received_response()
    }

    /// HasReceivedResponse: a head arrived for this request, an informational one included. The server saw the
    /// request, so an error after it is no race with the server closing an idle connection.
    fn has_received_response(&self) -> bool {
        let inner = self.inner.borrow();
        let has_headers = inner.response.borrow().headers.is_some();
        has_headers || inner.received_informational_response
    }

    /// ResetConnectionAndRequestForResend: the stream is closed and the request built again on a new one.
    fn reset_connection_and_request_for_resend(&self, _retry_reason: RetryReason) {
        assert!(
            self.inner.borrow().request.is_some(),
            "a resend has its request"
        );
        if let Some(stream) = self.stream() {
            stream.close(true);
            self.reset_stream();
        }
        let mut inner = self.inner.borrow_mut();
        inner.request_headers.clear();
        inner.next_state = State::CreateStream;
        // ResetStateForAuthRestart.
        inner.send_end = false;
        inner.read_buf = None;
        inner.read_buf_len = 0;
        inner.headers_valid = false;
        inner.received_informational_response = false;
        inner.response = Rc::default();
    }

    /// CacheNetErrorDetailsAndResetStream: the stream goes.
    fn reset_stream(&self) {
        let stream = self.inner.borrow_mut().stream.take();
        if let Some(stream) = stream {
            stream.destroy();
        }
    }
}

/// HttpConnectionInfoToCoarse(...) == kHTTP1.
fn is_http1(connection_info: super::http_connection_info::HttpConnectionInfo) -> bool {
    use super::http_connection_info::HttpConnectionInfo::*;
    matches!(connection_info, Http0_9 | Http1_0 | Http1_1)
}
