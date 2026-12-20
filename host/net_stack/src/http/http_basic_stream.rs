//! Chromium net/http/http_basic_stream.cc at 155.0.8059.84: an HttpStream for HTTP/1.x, one request and its
//! response over a connection the zone named, over a TLS socket for https and a plain stream for http.
//!
//! The owner forwards the socket's signals: a ReadIfReady's readiness to `on_read_ready`, and a Write's or an
//! upload read's completion to `on_io_complete`; each returns the stream callback's result, or ERR_IO_PENDING.
//!
//! Named residual. Not covered: the RequestHeadersCallback that reports the raw request, Drain,
//! PopulateLoadTimingInternalInfo and GetDnsAliases. Next diff: the raw request for the reply's record. Absence
//! shows as a reply record without the request's headers as they were written.

use super::http_basic_state::HttpBasicState;
use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use super::http_stream_parser::HttpStreamParser;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::time::Clock;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::StreamSocketHandle;
use crate::ssl::ssl_info::SslInfo;

pub struct HttpBasicStream<S: StreamSocket> {
    state: HttpBasicState<S>,
    /// The request RegisterRequest names, until InitializeStream reads it.
    request_info: Option<HttpRequestInfo>,
}

impl<S: StreamSocket> HttpBasicStream<S> {
    pub fn new(connection: StreamSocketHandle<S>, is_for_get_to_http_proxy: bool) -> Self {
        Self {
            state: HttpBasicState::new(connection, is_for_get_to_http_proxy),
            request_info: None,
        }
    }

    pub fn register_request(&mut self, request_info: HttpRequestInfo) {
        self.request_info = Some(request_info);
    }

    /// InitializeStream: the parser for the registered request. Unless the request may be sent as early data,
    /// the handshake is confirmed first.
    pub fn initialize_stream(&mut self, can_send_early: bool, clock: Box<dyn Clock>) -> NetError {
        let request_info = self.request_info.take().expect("a request is registered");
        self.state.initialize(request_info, clock);
        if can_send_early {
            return OK;
        }
        let (_, socket) = self.state.parser_and_socket();
        let rv = socket.confirm_handshake();
        assert_ne!(
            rv, ERR_IO_PENDING,
            "a connection that offered no early data is never in it"
        );
        rv
    }

    /// SendRequest: the request line and `headers`, then the registered body.
    pub fn send_request(&mut self, headers: &HttpRequestHeaders) -> NetError {
        let request_line = self.state.generate_request_line();
        let (parser, socket) = self.state.parser_and_socket();
        parser.send_request(socket, &request_line, headers)
    }

    pub fn read_response_headers(&mut self) -> NetError {
        let (parser, socket) = self.state.parser_and_socket();
        parser.read_response_headers(socket)
    }

    pub fn read_response_body(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        let (parser, socket) = self.state.parser_and_socket();
        parser.read_response_body(socket, buf, buf_len)
    }

    /// A Write's or an upload read's completion.
    pub fn on_io_complete(&mut self, result: NetError) -> NetError {
        let (parser, socket) = self.state.parser_and_socket();
        parser.on_io_complete(socket, result)
    }

    /// The socket's readiness for a read that answered ERR_IO_PENDING.
    pub fn on_read_ready(&mut self, result: NetError) -> NetError {
        let (parser, socket) = self.state.parser_and_socket();
        parser.on_read_ready(socket, result)
    }

    /// The response the parser reads into.
    pub fn response_info(&self) -> &HttpResponseInfo {
        self.parser().response()
    }

    fn parser(&self) -> &HttpStreamParser {
        self.state.parser().expect("the stream is initialized")
    }

    /// The socket, for the owner to forward its transport's signals.
    pub fn socket_mut(&mut self) -> &mut S {
        self.state
            .connection_mut()
            .socket_mut()
            .expect("the connection holds its socket")
    }

    pub fn close(&mut self, not_reusable: bool) {
        self.state.close(not_reusable);
    }

    /// RenewStreamForAuth: a stream for the next request on this connection, once this response is read.
    pub fn renew_stream_for_auth(self) -> HttpBasicStream<S> {
        debug_assert!(self.is_response_body_complete());
        debug_assert!(!self.parser().is_more_data_buffered());
        let is_for_get_to_http_proxy = self.state.is_for_get_to_http_proxy();
        HttpBasicStream::new(self.state.release_connection(), is_for_get_to_http_proxy)
    }

    pub fn is_response_body_complete(&self) -> bool {
        self.parser().is_response_body_complete()
    }

    pub fn is_connection_reused(&self) -> bool {
        self.state.is_connection_reused()
    }

    pub fn set_connection_reused(&mut self) {
        self.state.set_connection_reused();
    }

    pub fn can_reuse_connection(&self) -> bool {
        self.state.can_reuse_connection()
    }

    pub fn get_total_received_bytes(&self) -> u64 {
        self.state
            .parser()
            .map_or(0, HttpStreamParser::received_bytes)
    }

    pub fn get_total_sent_bytes(&self) -> u64 {
        self.state.parser().map_or(0, HttpStreamParser::sent_bytes)
    }

    /// GetLoadTimingInfo: the connection's part and the response's start times, once the stream is initialized.
    /// InitializeStream's handshake confirmation completes at once, so ssl_end never moves to a later
    /// confirmation (Chrome's confirm_handshake_end_ is set only by one that answered ERR_IO_PENDING).
    pub fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        if !self.state.get_load_timing_info(load_timing_info) {
            return false;
        }
        let Some(parser) = self.state.parser() else {
            return false;
        };
        load_timing_info.receive_headers_start = parser.first_response_start_time();
        load_timing_info.receive_non_informational_headers_start =
            parser.non_informational_response_start_time();
        load_timing_info.first_early_hints_time = parser.first_early_hints_time();
        true
    }

    pub fn get_ssl_info(&self) -> Option<SslInfo> {
        self.state.get_ssl_info()
    }

    pub fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        self.state.get_remote_endpoint()
    }
}
