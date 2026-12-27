//! Chromium net/http/http_basic_stream.cc at 159.0.8154.112: an HttpStream for HTTP/1.x, one request and its
//! response over a connection the zone named, over a TLS socket for https and a plain stream for http.
//!
//! The owner forwards the socket's signals: a ReadIfReady's readiness to `on_read_ready`, and a Write's or an
//! upload read's completion to `on_io_complete`. Once the parser answers, the stream runs the callback of the
//! operation that answered ERR_IO_PENDING, after every borrow of its state ends, since the callback may call the
//! stream again; it holds the callback where Chrome's parser holds callback_, because the parser returns its
//! result rather than running one.
//!
//! Named residual. Not covered: the RequestHeadersCallback that reports the raw request, Drain,
//! PopulateLoadTimingInternalInfo and GetDnsAliases. Next diff: the raw request for the reply's record. Absence
//! shows as a reply record without the request's headers as they were written.

use std::cell::{Cell, RefCell, RefMut};
use std::rc::Rc;

use super::http_basic_state::HttpBasicState;
use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use super::http_stream::HttpStream;
use super::http_stream_parser::HttpStreamParser;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::time::Clock;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::StreamSocketHandle;
use crate::ssl::ssl_info::SslInfo;

pub struct HttpBasicStream<S: StreamSocket> {
    state: RefCell<HttpBasicState<S>>,
    /// The request RegisterRequest names, until InitializeStream reads it.
    request_info: RefCell<Option<Rc<HttpRequestInfo>>>,
    /// The callback of the operation that answered ERR_IO_PENDING, run with the parser's result.
    callback: RefCell<Option<CompletionOnceCallback>>,
    destroyed: Cell<bool>,
}

impl<S: StreamSocket + 'static> HttpBasicStream<S> {
    /// A stream over `connection`, whose parser stamps the request and response times from `clock`.
    pub fn new(
        connection: StreamSocketHandle<S>,
        is_for_get_to_http_proxy: bool,
        clock: Box<dyn Clock>,
    ) -> Rc<Self> {
        Rc::new(Self {
            state: RefCell::new(HttpBasicState::new(
                connection,
                is_for_get_to_http_proxy,
                clock,
            )),
            request_info: RefCell::new(None),
            callback: RefCell::new(None),
            destroyed: Cell::new(false),
        })
    }

    /// A Write's or an upload read's completion.
    pub fn on_io_complete(&self, result: NetError) {
        self.assert_not_destroyed();
        let rv = {
            let mut state = self.state.borrow_mut();
            let (parser, socket) = state.parser_and_socket();
            parser.on_io_complete(socket, result)
        };
        self.run_callback_unless_pending(rv);
    }

    /// The socket's readiness for a read that answered ERR_IO_PENDING.
    pub fn on_read_ready(&self, result: NetError) {
        self.assert_not_destroyed();
        let rv = {
            let mut state = self.state.borrow_mut();
            let (parser, socket) = state.parser_and_socket();
            parser.on_read_ready(socket, result)
        };
        self.run_callback_unless_pending(rv);
    }

    /// The socket, for the owner to forward its transport's signals. The borrow ends with the owner's statement,
    /// before it forwards what the socket answered.
    pub fn socket_mut(&self) -> RefMut<'_, S> {
        RefMut::map(self.state.borrow_mut(), |state| {
            state
                .connection_mut()
                .socket_mut()
                .expect("the connection holds its socket")
        })
    }

    fn assert_not_destroyed(&self) {
        assert!(
            !self.destroyed.get(),
            "a destroyed stream is forwarded no signal"
        );
    }

    /// Keeps `callback` for an operation that answered ERR_IO_PENDING; one that answered at once drops it unrun.
    fn wait_unless_done(&self, rv: NetError, callback: CompletionOnceCallback) -> NetError {
        if rv == ERR_IO_PENDING {
            let previous = self.callback.replace(Some(callback));
            assert!(previous.is_none(), "one operation waits at a time");
        }
        rv
    }

    /// OnIOComplete's tail: the waiting operation's callback runs with `rv` once the parser answers.
    fn run_callback_unless_pending(&self, rv: NetError) {
        if rv == ERR_IO_PENDING {
            return;
        }
        let callback = self
            .callback
            .take()
            .expect("an operation that answered ERR_IO_PENDING holds its callback");
        callback(rv);
    }

    /// RenewStreamForAuth as the stream's own type, for the owner that forwards the next stream's socket signals.
    pub fn renew_basic_stream_for_auth(&self) -> Rc<Self> {
        debug_assert!(self.is_response_body_complete());
        debug_assert!(!self.with_parser(HttpStreamParser::is_more_data_buffered));
        let mut state = self.state.borrow_mut();
        let is_for_get_to_http_proxy = state.is_for_get_to_http_proxy();
        let (connection, clock) = state.release_connection();
        HttpBasicStream::new(connection, is_for_get_to_http_proxy, clock)
    }

    /// The connection and what was read of it past the response's head, for the WebSocket that takes it over.
    pub fn release_connection_and_read_buffer(&self) -> (StreamSocketHandle<S>, Vec<u8>) {
        self.state.borrow_mut().release_connection_and_read_buffer()
    }

    fn with_parser<R>(&self, f: impl FnOnce(&HttpStreamParser) -> R) -> R {
        f(self
            .state
            .borrow()
            .parser()
            .expect("the stream is initialized"))
    }
}

impl<S: StreamSocket + 'static> HttpStream for HttpBasicStream<S> {
    fn register_request(&self, request_info: Rc<HttpRequestInfo>) {
        self.request_info.replace(Some(request_info));
    }

    /// InitializeStream: the parser for the registered request, which the stream then lets go of. Unless the
    /// request may be sent as early data, the handshake is confirmed first; a connection that offered none
    /// confirms it at once, so `callback` never runs.
    fn initialize_stream(
        &self,
        can_send_early: bool,
        _priority: RequestPriority,
        _callback: CompletionOnceCallback,
    ) -> NetError {
        let request_info = self.request_info.take().expect("a request is registered");
        let mut state = self.state.borrow_mut();
        state.initialize(&request_info);
        if can_send_early {
            return OK;
        }
        let (_, socket) = state.parser_and_socket();
        let rv = socket.confirm_handshake();
        assert_ne!(
            rv, ERR_IO_PENDING,
            "a connection that offered no early data is never in it"
        );
        rv
    }

    /// SendRequest: the request line and `request_headers`, then the registered body.
    fn send_request(
        &self,
        request_headers: &HttpRequestHeaders,
        response: Rc<RefCell<HttpResponseInfo>>,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let rv = {
            let mut state = self.state.borrow_mut();
            let request_line = state.generate_request_line();
            let (parser, socket) = state.parser_and_socket();
            parser.send_request(socket, &request_line, request_headers, response)
        };
        self.wait_unless_done(rv, callback)
    }

    fn read_response_headers(&self, callback: CompletionOnceCallback) -> NetError {
        let rv = {
            let mut state = self.state.borrow_mut();
            let (parser, socket) = state.parser_and_socket();
            parser.read_response_headers(socket)
        };
        self.wait_unless_done(rv, callback)
    }

    fn read_response_body(
        &self,
        buf: &IoBuffer,
        buf_len: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let rv = {
            let mut state = self.state.borrow_mut();
            let (parser, socket) = state.parser_and_socket();
            parser.read_response_body(socket, buf, buf_len)
        };
        self.wait_unless_done(rv, callback)
    }

    /// Close: the connection goes, and with it any operation waiting on it, whose callback never runs.
    fn close(&self, not_reusable: bool) {
        self.state.borrow_mut().close(not_reusable);
        self.callback.take();
    }

    fn is_response_body_complete(&self) -> bool {
        self.with_parser(HttpStreamParser::is_response_body_complete)
    }

    fn is_connection_reused(&self) -> bool {
        self.state.borrow().is_connection_reused()
    }

    fn set_connection_reused(&self) {
        self.state.borrow_mut().set_connection_reused();
    }

    fn can_reuse_connection(&self) -> bool {
        self.state.borrow().can_reuse_connection()
    }

    fn get_total_received_bytes(&self) -> u64 {
        self.state
            .borrow()
            .parser()
            .map_or(0, HttpStreamParser::received_bytes)
    }

    fn get_total_sent_bytes(&self) -> u64 {
        self.state
            .borrow()
            .parser()
            .map_or(0, HttpStreamParser::sent_bytes)
    }

    /// GetLoadTimingInfo: the connection's part and the response's start times, once the stream is initialized.
    /// InitializeStream's handshake confirmation completes at once, so ssl_end never moves to a later
    /// confirmation (Chrome's confirm_handshake_end_ is set only by one that answered ERR_IO_PENDING).
    fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        let state = self.state.borrow();
        if !state.get_load_timing_info(load_timing_info) {
            return false;
        }
        let Some(parser) = state.parser() else {
            return false;
        };
        load_timing_info.receive_headers_start = parser.first_response_start_time();
        load_timing_info.receive_non_informational_headers_start =
            parser.non_informational_response_start_time();
        load_timing_info.first_early_hints_time = parser.first_early_hints_time();
        true
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        self.state.borrow().get_ssl_info()
    }

    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        self.state.borrow().get_remote_endpoint()
    }

    /// SetPriority: an HTTP/1.x connection carries one request, so there is nothing to reorder.
    fn set_priority(&self, _priority: RequestPriority) {}

    /// RenewStreamForAuth: a stream for the next request on this connection, once this response is read.
    fn renew_stream_for_auth(&self) -> Option<Rc<dyn HttpStream>> {
        Some(self.renew_basic_stream_for_auth())
    }

    /// ~HttpBasicStream: a waiting operation's callback never runs.
    fn destroy(&self) {
        assert!(!self.destroyed.get(), "a stream is destroyed once");
        self.destroyed.set(true);
        self.callback.take();
    }
}
