//! Chromium net/websockets/websocket_basic_handshake_stream.cc and websocket_handshake_challenge.cc: the opening
//! handshake over HTTP/1.1 (RFC 6455 §4.1 Client Requirements), an HttpBasicStream whose request carries the key and
//! whose answer has to be the server's upgrade.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::websocket_basic_stream::Adapter;
use super::websocket_handshake_stream_base::{
    Chosen, Upgraded, WebSocketHandshakeStream, WebSocketHandshakeStreamCreateHelper,
    multiple_header_values_message,
};
use crate::base::base64::base64_encode;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::rand_util::rand_bytes;
use crate::base::request_priority::RequestPriority;
use crate::http::http_request_headers::{HttpRequestHeaders, K_CONNECTION};
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_headers::HttpResponseHeaders;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_status_code::{
    HTTP_PROXY_AUTHENTICATION_REQUIRED, HTTP_SWITCHING_PROTOCOLS, HTTP_UNAUTHORIZED,
};
use crate::http::http_stream::HttpStream;
use crate::http::http_version::HttpVersion;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::StreamSocketHandle;
use crate::socket::transport_client_socket_pool::{EndpointLock, Pool, Socket, Stream};
use crate::ssl::ssl_info::SslInfo;

const WEBSOCKET_GUID: &[u8] = b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// ComputeSecWebSocketAccept.
pub fn compute_sec_websocket_accept(key: &str) -> String {
    base64_encode(&crypto::sha::sha1::sha1(
        &[key.as_bytes(), WEBSOCKET_GUID].concat(),
    ))
}

/// WebSocketClientSocketHandleAdapter.
struct WebSocketClientSocketHandleAdapter(StreamSocketHandle<Socket>);

impl WebSocketClientSocketHandleAdapter {
    fn socket(&mut self) -> &mut Socket {
        self.0
            .socket_mut()
            .expect("the handle holds its socket until it is dropped")
    }
}

impl Adapter for WebSocketClientSocketHandleAdapter {
    fn read(&mut self, buf: &mut [u8]) -> NetError {
        self.socket().read_if_ready(buf)
    }

    fn write(&mut self, buf: &[u8], _is_final: bool) -> NetError {
        self.socket().write(buf)
    }

    fn disconnect(&mut self) {
        self.socket().disconnect();
    }
}

pub struct WebSocketBasicHandshakeStream {
    stream: Rc<Stream>,
    pool: Weak<Pool>,
    helper: Rc<WebSocketHandshakeStreamCreateHelper>,
    /// handshake_challenge_response_ and http_response_info_, once the request is sent.
    sent: RefCell<Option<(String, Rc<RefCell<HttpResponseInfo>>)>>,
    chosen: RefCell<Option<Chosen>>,
    /// Keeps other handshakes to the host waiting, until this one is over.
    lock: RefCell<Option<Rc<EndpointLock>>>,
    this: Weak<Self>,
}

impl WebSocketBasicHandshakeStream {
    /// CreateBasicStream: the handshake over `stream`, which `pool` made and forwards its connection's readiness to.
    pub fn new(
        stream: Rc<Stream>,
        lock: Rc<EndpointLock>,
        pool: Weak<Pool>,
        helper: Rc<WebSocketHandshakeStreamCreateHelper>,
    ) -> Rc<Self> {
        let made = Rc::new_cyclic(|this: &Weak<Self>| Self {
            stream,
            pool,
            helper,
            sent: RefCell::new(None),
            chosen: RefCell::new(None),
            lock: RefCell::new(Some(lock)),
            this: this.clone(),
        });
        let stream: Weak<dyn WebSocketHandshakeStream> = made.this.clone();
        made.helper.stream.replace(Some(stream));
        made
    }

    /// ValidateResponse.
    fn validate_response(&self, rv: NetError) -> NetError {
        let sent = self.sent.borrow();
        let (accept, response) = sent.as_ref().expect("an answer follows the request");
        if rv < 0 {
            let message = if rv == ERR_EMPTY_RESPONSE {
                "Connection closed before receiving a handshake response".to_owned()
            } else {
                format!("Error during WebSocket handshake: {}", error_to_string(rv))
            };
            self.on_failure(message, rv, None);
            return rv;
        }
        let response = response.borrow();
        let headers = response
            .headers
            .as_ref()
            .expect("a read head set the response's headers");
        let failure = match headers.response_code() {
            HTTP_SWITCHING_PROTOCOLS => {
                match validate_upgrade_response(
                    headers,
                    accept,
                    &self.helper.requested_sub_protocols,
                ) {
                    Ok(chosen) => {
                        self.chosen.replace(Some(chosen));
                        return OK;
                    }
                    Err(why) => (why, None),
                }
            }
            // The transaction reads on what asks for credentials.
            HTTP_UNAUTHORIZED | HTTP_PROXY_AUTHENTICATION_REQUIRED => return OK,
            _ if headers.get_http_version() == HttpVersion::new(0, 9) => {
                ("Invalid status line".to_owned(), None)
            }
            code => (format!("Unexpected response code: {code}"), Some(code)),
        };
        self.on_failure(
            format!("Error during WebSocket handshake: {}", failure.0),
            ERR_FAILED,
            failure.1,
        );
        ERR_INVALID_RESPONSE
    }

    /// OnFailure: the socket goes with the handshake.
    fn on_failure(&self, message: String, net_error: NetError, response_code: Option<i32>) {
        self.stream.socket_mut().disconnect();
        self.helper.on_failure(message, net_error, response_code);
    }
}

/// ValidateUpgradeResponse: ValidateUpgrade, ValidateSecWebSocketAccept, ValidateConnection, then what the server
/// chose.
pub(super) fn validate_upgrade_response(
    headers: &HttpResponseHeaders,
    accept: &str,
    requested_sub_protocols: &[Vec<u8>],
) -> Result<Chosen, String> {
    let single = |name: &str| {
        let mut iter = 0;
        let value = headers
            .enumerate_header(&mut iter, name.as_bytes())
            .ok_or_else(|| format!("'{name}' header is missing"))?;
        if headers
            .enumerate_header(&mut iter, name.as_bytes())
            .is_some()
        {
            return Err(multiple_header_values_message(name));
        }
        Ok(value)
    };
    let upgrade = single("Upgrade")?;
    if !upgrade.eq_ignore_ascii_case(b"websocket") {
        return Err(format!(
            "'Upgrade' header value is not 'WebSocket': {}",
            String::from_utf8_lossy(upgrade)
        ));
    }
    if single("Sec-WebSocket-Accept")? != accept.as_bytes() {
        return Err("Incorrect 'Sec-WebSocket-Accept' header value".to_owned());
    }
    if !headers.has_header(K_CONNECTION) {
        return Err("'Connection' header is missing".to_owned());
    }
    if !headers.has_header_value(K_CONNECTION, b"Upgrade") {
        return Err("'Connection' header value must contain 'Upgrade'".to_owned());
    }
    Chosen::of(headers, requested_sub_protocols)
}

impl WebSocketHandshakeStream for WebSocketBasicHandshakeStream {
    fn upgrade(&self) -> Option<Upgraded> {
        self.lock.take();
        let chosen = self.chosen.take()?;
        let pool = self.pool.clone();
        let stream = self.stream.clone();
        let (connection, read) = stream.release_connection_and_read_buffer();
        connection.socket()?;
        Some(chosen.upgrade(
            Box::new(WebSocketClientSocketHandleAdapter(connection)),
            read,
            Box::new(move |channel| {
                if let Some(pool) = pool.upgrade() {
                    pool.set_websocket_channel(&stream, channel);
                }
            }),
        ))
    }
}

impl HttpStream for WebSocketBasicHandshakeStream {
    fn register_request(&self, request_info: Rc<HttpRequestInfo>) {
        self.stream.register_request(request_info);
    }

    fn initialize_stream(
        &self,
        can_send_early: bool,
        priority: RequestPriority,
        callback: CompletionOnceCallback,
    ) -> NetError {
        self.stream
            .initialize_stream(can_send_early, priority, callback)
    }

    fn send_request(
        &self,
        request_headers: &HttpRequestHeaders,
        response: Rc<RefCell<HttpResponseInfo>>,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let mut raw_challenge = [0; 16];
        rand_bytes(&mut raw_challenge);
        let handshake_challenge = base64_encode(&raw_challenge);
        let mut enriched_headers = request_headers.clone();
        enriched_headers.set_header(b"Sec-WebSocket-Key", handshake_challenge.as_bytes());
        self.helper.add_vector_headers(&mut enriched_headers);
        self.sent.replace(Some((
            compute_sec_websocket_accept(&handshake_challenge),
            response.clone(),
        )));
        self.stream
            .send_request(&enriched_headers, response, callback)
    }

    fn read_response_headers(&self, callback: CompletionOnceCallback) -> NetError {
        let this = self.this.clone();
        let rv = self.stream.read_response_headers(Box::new(move |rv| {
            if let Some(this) = this.upgrade() {
                callback(this.validate_response(rv));
            }
        }));
        if rv == ERR_IO_PENDING {
            return rv;
        }
        self.validate_response(rv)
    }

    fn read_response_body(
        &self,
        buf: &IoBuffer,
        buf_len: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        self.stream.read_response_body(buf, buf_len, callback)
    }

    /// Close: the connection carries nothing after a handshake.
    fn close(&self, _not_reusable: bool) {
        self.stream.close(true);
    }

    fn is_response_body_complete(&self) -> bool {
        self.stream.is_response_body_complete()
    }

    fn is_connection_reused(&self) -> bool {
        self.stream.is_connection_reused()
    }

    fn set_connection_reused(&self) {
        self.stream.set_connection_reused();
    }

    /// Never, whether the connection became a WebSocket's or not.
    fn can_reuse_connection(&self) -> bool {
        false
    }

    /// Always 0, as Chrome counts a handshake's bytes nowhere.
    fn get_total_received_bytes(&self) -> u64 {
        0
    }

    fn get_total_sent_bytes(&self) -> u64 {
        0
    }

    fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        self.stream.get_load_timing_info(load_timing_info)
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        self.stream.get_ssl_info()
    }

    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        self.stream.get_remote_endpoint()
    }

    fn set_priority(&self, _priority: RequestPriority) {}

    /// No round of authentication is answered on a handshake's connection.
    fn renew_stream_for_auth(&self) -> Option<Rc<dyn HttpStream>> {
        None
    }

    fn destroy(&self) {
        self.lock.take();
        self.stream.destroy();
    }
}
