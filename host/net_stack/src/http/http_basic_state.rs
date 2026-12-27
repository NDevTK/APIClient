//! Chromium net/http/http_basic_state.cc at 159.0.8154.112: what an HTTP/1.x stream holds of its connection, the
//! socket's handle, the read buffer and the parser over them.

use super::http_request_info::HttpRequestInfo;
use super::http_stream_parser::HttpStreamParser;
use super::http_util::generate_request_line;
use crate::base::io_buffer::GrowableIoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::time::Clock;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use crate::ssl::ssl_info::SslInfo;

pub struct HttpBasicState<S: StreamSocket> {
    /// The read buffer until Initialize hands it to the parser.
    read_buf: Option<GrowableIoBuffer>,
    /// The connection, until ReleaseConnection moves it to the next stream.
    connection: Option<StreamSocketHandle<S>>,
    parser: Option<HttpStreamParser>,
    /// The clock the parser stamps the request and response times with, until Initialize hands it over.
    clock: Option<Box<dyn Clock>>,
    is_for_get_to_http_proxy: bool,
}

impl<S: StreamSocket> HttpBasicState<S> {
    pub fn new(
        connection: StreamSocketHandle<S>,
        is_for_get_to_http_proxy: bool,
        clock: Box<dyn Clock>,
    ) -> Self {
        assert!(
            connection.socket().is_some(),
            "a stream is handed a connected socket"
        );
        Self {
            read_buf: Some(GrowableIoBuffer::new()),
            connection: Some(connection),
            parser: None,
            clock: Some(clock),
            is_for_get_to_http_proxy,
        }
    }

    /// Initialize: the parser for `request_info` over the connection.
    pub fn initialize(&mut self, request_info: &HttpRequestInfo) {
        assert!(self.parser.is_none(), "a stream is initialized once");
        let connection_is_reused = self.connection().reuse_type() == SocketReuseType::ReusedIdle;
        self.parser = Some(HttpStreamParser::new(
            connection_is_reused,
            request_info.url.clone(),
            &request_info.method,
            request_info.upload_data_stream.clone(),
            self.read_buf.take().expect("the read buffer"),
            self.clock
                .take()
                .expect("the clock is handed to one parser"),
        ));
    }

    /// The parser with the socket it runs over, for a call that reaches the socket.
    pub fn parser_and_socket(&mut self) -> (&mut HttpStreamParser, &mut S) {
        let parser = self.parser.as_mut().expect("the stream is initialized");
        let socket = self
            .connection
            .as_mut()
            .and_then(StreamSocketHandle::socket_mut)
            .expect("the connection holds its socket");
        (parser, socket)
    }

    pub fn parser(&self) -> Option<&HttpStreamParser> {
        self.parser.as_ref()
    }

    pub fn is_for_get_to_http_proxy(&self) -> bool {
        self.is_for_get_to_http_proxy
    }

    pub fn connection(&self) -> &StreamSocketHandle<S> {
        self.connection
            .as_ref()
            .expect("the connection is held until ReleaseConnection")
    }

    pub fn connection_mut(&mut self) -> &mut StreamSocketHandle<S> {
        self.connection
            .as_mut()
            .expect("the connection is held until ReleaseConnection")
    }

    /// Close: the socket is disconnected when it cannot carry another request, and let go of either way.
    pub fn close(&mut self, not_reusable: bool) {
        let Some(parser) = self.parser.as_mut() else {
            return;
        };
        let connection = self
            .connection
            .as_mut()
            .expect("an initialized stream holds its connection until ReleaseConnection");
        if not_reusable && let Some(socket) = connection.socket_mut() {
            socket.disconnect();
        }
        parser.on_connection_close();
        connection.reset();
    }

    /// ReleaseConnection: the handle and the clock, for the next stream on the connection. The parser is dropped
    /// first, so nothing reaches the connection through this state after.
    pub fn release_connection(&mut self) -> (StreamSocketHandle<S>, Box<dyn Clock>) {
        let clock = match self.parser.take() {
            Some(parser) => parser.into_clock(),
            None => self
                .clock
                .take()
                .expect("the clock is the state's until Initialize"),
        };
        let connection = self
            .connection
            .take()
            .expect("the connection is released once");
        (connection, clock)
    }

    /// ReleaseConnection with read_buf: the handle, and the bytes that were read past the response's head, for the
    /// WebSocket that goes on over the connection.
    pub fn release_connection_and_read_buffer(&mut self) -> (StreamSocketHandle<S>, Vec<u8>) {
        let parser = self
            .parser
            .take()
            .expect("a stream that read a head is initialized");
        let read = parser.into_read_buf().span_before_offset().to_vec();
        let connection = self
            .connection
            .take()
            .expect("the connection is released once");
        (connection, read)
    }

    /// GenerateRequestLine.
    pub fn generate_request_line(&self) -> Vec<u8> {
        let parser = self.parser.as_ref().expect("the stream is initialized");
        generate_request_line(parser.method(), parser.url(), self.is_for_get_to_http_proxy)
    }

    /// IsConnectionReused: the socket was idle in the pool, used or not.
    pub fn is_connection_reused(&self) -> bool {
        matches!(
            self.connection().reuse_type(),
            SocketReuseType::ReusedIdle | SocketReuseType::UnusedIdle
        )
    }

    pub fn set_connection_reused(&mut self) {
        self.connection_mut()
            .set_reuse_type(SocketReuseType::ReusedIdle);
    }

    pub fn can_reuse_connection(&self) -> bool {
        match (&self.parser, self.connection().socket()) {
            (Some(parser), Some(socket)) => parser.can_reuse_connection(socket),
            _ => false,
        }
    }

    /// GetLoadTimingInfo: the handle's, with the socket counted as reused as IsConnectionReused says.
    pub fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        self.connection()
            .get_load_timing_info(self.is_connection_reused(), load_timing_info)
    }

    /// GetSSLInfo: the TLS socket's, or None.
    pub fn get_ssl_info(&self) -> Option<SslInfo> {
        self.connection().socket()?.get_ssl_info()
    }

    pub fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        self.connection()
            .socket()
            .ok_or(ERR_SOCKET_NOT_CONNECTED)?
            .get_peer_address()
    }
}
