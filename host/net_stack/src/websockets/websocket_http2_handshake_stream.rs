//! Chromium net/websockets/websocket_http2_handshake_stream.cc and websocket_basic_stream_adapters.cc: the opening
//! handshake as an extended CONNECT on an HTTP/2 session whose server allows it (RFC 8441 §5 Using Extended CONNECT to
//! Bootstrap the WebSocket Protocol), and the stream the frames then cross.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::websocket_basic_stream::Adapter;
use super::websocket_channel::WebSocketChannel;
use super::websocket_handshake_stream_base::{
    Chosen, Upgraded, WebSocketHandshakeStream, WebSocketHandshakeStreamCreateHelper,
};
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::request_priority::{DEFAULT_PRIORITY, RequestPriority};
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::TimeDelta;
use crate::base::weak_ptr::WeakPtr;
use crate::from_here;
use crate::http::http_connection_info::{HttpConnectionInfo, http_connection_info_to_string};
use crate::http::http_request_headers::HttpRequestHeaders;
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_status_code::{
    HTTP_OK, HTTP_PROXY_AUTHENTICATION_REQUIRED, HTTP_UNAUTHORIZED,
};
use crate::http::http_stream::HttpStream;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::spdy::spdy_buffer::SpdyBuffer;
use crate::spdy::spdy_http_utils::{
    create_spdy_headers_from_http_request_for_websocket, spdy_headers_to_http_response,
};
use crate::spdy::spdy_read_queue::SpdyReadQueue;
use crate::spdy::spdy_session::{SpdySession, SpdyStreamRequest};
use crate::spdy::spdy_stream::{SpdySendStatus, SpdyStream, SpdyStreamDelegate, SpdyStreamType};
use crate::ssl::ssl_info::SslInfo;

/// WebSocketSpdyStreamAdapter: the session's stream as the connection of a WebSocketBasicStream, told of by the
/// session. Until the upgrade its delegate is the handshake, and after it the channel.
struct WebSocketSpdyStreamAdapter {
    this: Weak<Self>,
    stream: RefCell<WeakPtr<SpdyStream>>,
    handshake: RefCell<Weak<WebSocketHttp2HandshakeStream>>,
    channel: RefCell<Weak<WebSocketChannel>>,
    read_data: RefCell<SpdyReadQueue>,
    /// A read answered ERR_IO_PENDING, and how long the write that did is.
    is_reading: Cell<bool>,
    write_length: Cell<Option<usize>>,
    end_stream_received: Cell<bool>,
    end_stream_sent: Cell<bool>,
    stream_error: Cell<NetError>,
    /// A call of the channel's is running, so the channel is told of nothing until it returns.
    in_callback_disallowed_scope: Cell<bool>,
    task_runner: Rc<SingleThreadTaskRunner>,
}

impl WebSocketSpdyStreamAdapter {
    fn new(
        stream: WeakPtr<SpdyStream>,
        handshake: Weak<WebSocketHttp2HandshakeStream>,
        task_runner: Rc<SingleThreadTaskRunner>,
    ) -> Rc<Self> {
        let made = Rc::new_cyclic(|this: &Weak<Self>| Self {
            this: this.clone(),
            stream: RefCell::new(stream),
            handshake: RefCell::new(handshake),
            channel: RefCell::default(),
            read_data: RefCell::new(SpdyReadQueue::new()),
            is_reading: Cell::new(false),
            write_length: Cell::new(None),
            end_stream_received: Cell::new(false),
            end_stream_sent: Cell::new(false),
            stream_error: Cell::new(ERR_CONNECTION_CLOSED),
            in_callback_disallowed_scope: Cell::new(false),
            task_runner,
        });
        let delegate: Weak<dyn SpdyStreamDelegate> = made.this.clone();
        made.open_stream()
            .expect("the adapter is made over an open stream")
            .set_delegate(delegate);
        made
    }

    fn open_stream(&self) -> Option<Rc<SpdyStream>> {
        self.stream.borrow().get()
    }

    /// Runs the channel's read again, if one waits.
    fn run_read_callback(&self) {
        assert!(
            !self.in_callback_disallowed_scope.get(),
            "the session reads outside the channel's calls"
        );
        if self.is_reading.replace(false)
            && let Some(channel) = self.channel.borrow().upgrade()
        {
            channel.on_read_ready(OK);
        }
    }

    fn run_write_callback(&self, result: impl FnOnce(usize) -> NetError) {
        if let Some(length) = self.write_length.take()
            && let Some(channel) = self.channel.borrow().upgrade()
        {
            channel.on_write_complete(result(length));
        }
    }

    fn disconnect(&self) {
        let stream = self.open_stream();
        self.stream.replace(WeakPtr::null());
        if let Some(stream) = stream {
            stream.detach_delegate();
        }
    }

    /// OnClose's callbacks.
    fn run_close_callbacks(&self, status: NetError) {
        if self.in_callback_disallowed_scope.get() {
            let this = self.this.clone();
            self.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(this) = this.upgrade() {
                        this.run_close_callbacks(status);
                    }
                }),
            );
            return;
        }
        // The next read finds the queue empty and answers the stream's error.
        self.run_read_callback();
        self.run_write_callback(|_| status);
        let handshake = self.handshake.borrow().upgrade();
        if let Some(handshake) = handshake {
            handshake.on_close(status);
        }
    }
}

impl Drop for WebSocketSpdyStreamAdapter {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl SpdyStreamDelegate for WebSocketSpdyStreamAdapter {
    fn on_headers_sent(&self) {
        let handshake = self.handshake.borrow().upgrade();
        if let Some(handshake) = handshake {
            handshake.run_callback(OK);
        }
    }

    fn on_early_hints_received(&self, _headers: &HttpHeaderBlock) {
        unreachable!("early hints reach a request-response stream alone")
    }

    fn on_headers_received(&self, response_headers: &HttpHeaderBlock) {
        let handshake = self.handshake.borrow().upgrade();
        if let Some(handshake) = handshake {
            handshake.on_headers_received(response_headers);
        }
    }

    fn on_data_received(&self, buffer: Option<SpdyBuffer>) {
        match buffer {
            Some(buffer) => self.read_data.borrow_mut().enqueue(buffer),
            None => self.end_stream_received.set(true),
        }
        self.run_read_callback();
    }

    fn on_data_sent(&self) {
        assert!(
            !self.in_callback_disallowed_scope.get(),
            "the session writes outside the channel's calls"
        );
        self.run_write_callback(|length| {
            NetError::try_from(length).expect("a frame's length fits a net result")
        });
    }

    fn on_trailers(&self, _trailers: &HttpHeaderBlock) {}

    fn on_close(&self, status: NetError) {
        let status = if status == OK {
            ERR_CONNECTION_CLOSED
        } else {
            status
        };
        self.stream_error.set(status);
        self.stream.replace(WeakPtr::null());
        self.run_close_callbacks(status);
    }

    fn can_grease_frame_type(&self) -> bool {
        false
    }
}

/// The adapter as the basic stream holds it.
struct Connection(Rc<WebSocketSpdyStreamAdapter>);

impl Connection {
    fn disallow_callbacks<T>(&self, f: impl FnOnce(&WebSocketSpdyStreamAdapter) -> T) -> T {
        let was = self.0.in_callback_disallowed_scope.replace(true);
        let answer = f(&self.0);
        self.0.in_callback_disallowed_scope.set(was);
        answer
    }
}

impl Adapter for Connection {
    fn read(&mut self, buf: &mut [u8]) -> NetError {
        self.disallow_callbacks(|this| {
            debug_assert!(!this.is_reading.get(), "one read waits at a time");
            let mut read_data = this.read_data.borrow_mut();
            if !read_data.is_empty() {
                return NetError::try_from(read_data.dequeue(buf))
                    .expect("a read's count fits a net result");
            }
            if this.open_stream().is_none() || this.end_stream_received.get() {
                return this.stream_error.get();
            }
            this.is_reading.set(true);
            ERR_IO_PENDING
        })
    }

    fn write(&mut self, buf: &[u8], is_final: bool) -> NetError {
        self.disallow_callbacks(|this| {
            debug_assert!(this.write_length.get().is_none(), "one write is out");
            let Some(stream) = this.open_stream().filter(|_| !this.end_stream_sent.get()) else {
                return this.stream_error.get();
            };
            this.write_length.set(Some(buf.len()));
            this.end_stream_sent.set(is_final);
            let data = IoBuffer::new(buf.len());
            data.span_mut().copy_from_slice(buf);
            stream.send_data(
                &data,
                buf.len(),
                if is_final {
                    SpdySendStatus::NoMoreDataToSend
                } else {
                    SpdySendStatus::MoreDataToSend
                },
            );
            ERR_IO_PENDING
        })
    }

    fn disconnect(&mut self) {
        self.disallow_callbacks(WebSocketSpdyStreamAdapter::disconnect);
    }
}

pub struct WebSocketHttp2HandshakeStream {
    this: Weak<Self>,
    session: WeakPtr<SpdySession>,
    helper: Rc<WebSocketHandshakeStreamCreateHelper>,
    request_info: RefCell<Option<Rc<HttpRequestInfo>>>,
    priority: Cell<RequestPriority>,
    http_response_info: RefCell<Option<Rc<RefCell<HttpResponseInfo>>>>,
    http2_request_headers: RefCell<HttpHeaderBlock>,
    /// SendRequest's callback, then ReadResponseHeaders'.
    callback: RefCell<Option<CompletionOnceCallback>>,
    spdy_stream_request: RefCell<Option<Rc<SpdyStreamRequest>>>,
    stream_adapter: RefCell<Option<Rc<WebSocketSpdyStreamAdapter>>>,
    response_headers_complete: Cell<bool>,
    /// What the stream closed with.
    stream_error: Cell<Option<NetError>>,
    chosen: RefCell<Option<Chosen>>,
}

impl WebSocketHttp2HandshakeStream {
    /// CreateHttp2Stream: the handshake on `session`, whose server allows it.
    pub fn new(
        session: WeakPtr<SpdySession>,
        helper: Rc<WebSocketHandshakeStreamCreateHelper>,
    ) -> Rc<Self> {
        let made = Rc::new_cyclic(|this: &Weak<Self>| Self {
            this: this.clone(),
            session,
            helper,
            request_info: RefCell::new(None),
            priority: Cell::new(DEFAULT_PRIORITY),
            http_response_info: RefCell::new(None),
            http2_request_headers: RefCell::new(HttpHeaderBlock::new()),
            callback: RefCell::new(None),
            spdy_stream_request: RefCell::new(None),
            stream_adapter: RefCell::new(None),
            response_headers_complete: Cell::new(false),
            stream_error: Cell::new(None),
            chosen: RefCell::new(None),
        });
        let stream: Weak<dyn WebSocketHandshakeStream> = made.this.clone();
        made.helper.stream.replace(Some(stream));
        made
    }

    fn run_callback(&self, rv: NetError) {
        let callback = self.callback.take();
        if let Some(callback) = callback {
            callback(rv);
        }
    }

    /// StartRequestCallback: the session's stream is made, and its headers go out.
    fn on_stream_created(&self, rv: NetError) {
        let request = self
            .spdy_stream_request
            .take()
            .expect("a stream answers its request");
        if rv != OK {
            self.run_callback(rv);
            return;
        }
        let stream = request.release_stream();
        let session = self
            .session
            .get()
            .expect("a session outlives the stream it just made");
        let adapter = WebSocketSpdyStreamAdapter::new(
            stream.clone(),
            self.this.clone(),
            session.task_runner().clone(),
        );
        self.stream_adapter.replace(Some(adapter));
        let headers = self.http2_request_headers.replace(HttpHeaderBlock::new());
        let rv = stream
            .get()
            .expect("the stream was just made")
            .send_request_headers(headers, SpdySendStatus::MoreDataToSend);
        assert_eq!(
            rv, ERR_IO_PENDING,
            "headers are sent from the session's loop"
        );
    }

    fn on_headers_received(&self, response_headers: &HttpHeaderBlock) {
        debug_assert!(
            !self.response_headers_complete.get(),
            "a stream has one head"
        );
        self.response_headers_complete.set(true);
        {
            let response = self.http_response_info.borrow();
            let mut response = response
                .as_ref()
                .expect("a response arrives for a sent request")
                .borrow_mut();
            let rv = spdy_headers_to_http_response(response_headers, &mut response);
            debug_assert_ne!(rv, ERR_INCOMPLETE_HTTP2_HEADERS, "a head has its status");
            response.was_alpn_negotiated = true;
            response.connection_info = HttpConnectionInfo::Http2;
            response.alpn_negotiated_protocol =
                http_connection_info_to_string(response.connection_info).to_string();
            if let Some(stream) = self.stream() {
                response.response_time = stream.response_time();
                response.original_response_time = response.response_time;
                response.request_time = stream.get_request_time();
            }
        }
        if self.callback.borrow().is_some() {
            let rv = self.validate_response();
            self.run_callback(rv);
        }
    }

    fn on_close(&self, status: NetError) {
        self.stream_error.set(Some(status));
        self.stream_adapter.take();
        self.helper.on_failure(
            format!("Stream closed with error: {}", error_to_string(status)),
            status,
            None,
        );
        self.run_callback(status);
    }

    fn stream(&self) -> Option<Rc<SpdyStream>> {
        self.stream_adapter
            .borrow()
            .as_ref()
            .and_then(|adapter| adapter.open_stream())
    }

    /// ValidateResponse and ValidateUpgradeResponse.
    fn validate_response(&self) -> NetError {
        let response = self.http_response_info.borrow();
        let response = response
            .as_ref()
            .expect("a response arrives for a sent request")
            .borrow();
        let headers = response
            .headers
            .as_ref()
            .expect("a read head set the response's headers");
        match headers.response_code() {
            HTTP_OK => match Chosen::of(headers, &self.helper.requested_sub_protocols) {
                Ok(chosen) => {
                    self.chosen.replace(Some(chosen));
                    return OK;
                }
                Err(why) => self.helper.on_failure(
                    format!("Error during WebSocket handshake: {why}"),
                    ERR_INVALID_RESPONSE,
                    None,
                ),
            },
            HTTP_UNAUTHORIZED | HTTP_PROXY_AUTHENTICATION_REQUIRED => return OK,
            code => self.helper.on_failure(
                format!("Error during WebSocket handshake: Unexpected response code: {code}"),
                ERR_FAILED,
                Some(code),
            ),
        }
        ERR_INVALID_RESPONSE
    }
}

impl WebSocketHandshakeStream for WebSocketHttp2HandshakeStream {
    fn upgrade(&self) -> Option<Upgraded> {
        let chosen = self.chosen.take()?;
        let adapter = self.stream_adapter.take()?;
        adapter.handshake.replace(Weak::new());
        let told = adapter.clone();
        Some(chosen.upgrade(
            Box::new(Connection(adapter)),
            Vec::new(),
            Box::new(move |channel| {
                told.channel.replace(channel);
            }),
        ))
    }
}

impl HttpStream for WebSocketHttp2HandshakeStream {
    fn register_request(&self, request_info: Rc<HttpRequestInfo>) {
        self.request_info.replace(Some(request_info));
    }

    fn initialize_stream(
        &self,
        can_send_early: bool,
        priority: RequestPriority,
        callback: CompletionOnceCallback,
    ) -> NetError {
        self.priority.set(priority);
        if can_send_early {
            return OK;
        }
        match self.session.get() {
            Some(session) => session.confirm_handshake(callback),
            None => ERR_CONNECTION_CLOSED,
        }
    }

    fn send_request(
        &self,
        request_headers: &HttpRequestHeaders,
        response: Rc<RefCell<HttpResponseInfo>>,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let Some(session) = self.session.get() else {
            self.helper.on_failure(
                "Connection closed before sending request.".to_owned(),
                ERR_CONNECTION_CLOSED,
                None,
            );
            return ERR_CONNECTION_CLOSED;
        };
        match session.get_peer_address() {
            Ok(address) => response.borrow_mut().remote_endpoint = address,
            Err(error) => {
                self.helper
                    .on_failure("Error getting IP address.".to_owned(), error, None);
                return error;
            }
        }
        self.http_response_info.replace(Some(response));
        let url = self
            .request_info
            .borrow()
            .as_ref()
            .expect("a request is registered")
            .url
            .clone();
        let mut headers = request_headers.clone();
        self.helper.add_vector_headers(&mut headers);
        create_spdy_headers_from_http_request_for_websocket(
            &url,
            &headers,
            &mut self.http2_request_headers.borrow_mut(),
        );
        self.callback.replace(Some(callback));
        let request = SpdyStreamRequest::new();
        self.spdy_stream_request.replace(Some(request.clone()));
        let this = self.this.clone();
        // InitializeStream confirmed the handshake.
        let rv = request.start_request(
            SpdyStreamType::Bidirectional,
            &self.session,
            &url,
            true,
            self.priority.get(),
            Box::new(move |rv| {
                if let Some(this) = this.upgrade() {
                    this.on_stream_created(rv);
                }
            }),
            false,
            TimeDelta::default(),
        );
        if rv == OK {
            self.on_stream_created(rv);
            return ERR_IO_PENDING;
        }
        if rv != ERR_IO_PENDING {
            self.callback.take();
        }
        rv
    }

    fn read_response_headers(&self, callback: CompletionOnceCallback) -> NetError {
        if let Some(error) = self.stream_error.get() {
            return error;
        }
        if self.response_headers_complete.get() {
            return self.validate_response();
        }
        self.callback.replace(Some(callback));
        ERR_IO_PENDING
    }

    fn read_response_body(
        &self,
        _buf: &IoBuffer,
        _buf_len: usize,
        _callback: CompletionOnceCallback,
    ) -> NetError {
        unreachable!("the frames are read from the stream that Upgrade gives")
    }

    fn close(&self, _not_reusable: bool) {
        self.callback.take();
        if let Some(request) = self.spdy_stream_request.take() {
            request.cancel_request();
        }
        if let Some(adapter) = self.stream_adapter.take() {
            adapter.handshake.replace(Weak::new());
            self.stream_error.set(Some(ERR_CONNECTION_CLOSED));
        }
    }

    fn is_response_body_complete(&self) -> bool {
        false
    }

    fn is_connection_reused(&self) -> bool {
        true
    }

    fn set_connection_reused(&self) {}

    fn can_reuse_connection(&self) -> bool {
        false
    }

    fn get_total_received_bytes(&self) -> u64 {
        self.stream()
            .map_or(0, |stream| stream.raw_received_bytes())
    }

    fn get_total_sent_bytes(&self) -> u64 {
        self.stream().map_or(0, |stream| stream.raw_sent_bytes())
    }

    fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        self.stream()
            .is_some_and(|stream| stream.get_load_timing_info(load_timing_info))
    }

    /// None, as SpdyStream::GetSSLInfo is not ported (spdy_stream.rs).
    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }

    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        self.session
            .get()
            .ok_or(ERR_SOCKET_NOT_CONNECTED)?
            .get_peer_address()
    }

    fn set_priority(&self, priority: RequestPriority) {
        self.priority.set(priority);
        if let Some(stream) = self.stream() {
            stream.set_priority(priority);
        }
    }

    fn renew_stream_for_auth(&self) -> Option<Rc<dyn HttpStream>> {
        None
    }

    fn destroy(&self) {
        self.close(true);
    }
}
