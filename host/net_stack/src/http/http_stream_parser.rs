//! Chromium net/http/http_stream_parser.cc at 159.0.8154.112: one HTTP/1.x exchange over a stream socket.
//! SendRequest writes the request line, the headers and the body, merging a small in-memory body into the
//! headers' write and chunk-encoding a chunked one; ReadResponseHeaders finds the head, informational ones
//! included, and parses it with HttpResponseHeaders::TryToCreate; ReadResponseBody frames the body by
//! Content-Length, chunked coding or the peer's close, and keeps any bytes after it in the read buffer.
//!
//! The socket belongs to the caller, so every call that can reach it takes it. A Write or an upload read that
//! answered ERR_IO_PENDING completes when the owner passes its result to `on_io_complete`. Reads are Chrome's
//! Read made of ReadIfReady, as TCPSocket's is: one that answered ERR_IO_PENDING is issued again into the same
//! buffer when the owner reports readiness to `on_read_ready`. Either returns what Chrome's callback would be
//! run with, or ERR_IO_PENDING while the operation still waits.
//!
//! Named residual. Not covered: ConfirmHandshake, and the cert_request_info a renegotiation's client-certificate
//! request records. Next diff: ConfirmHandshake with TLS 1.3 early data, and SSLCertRequestInfo from the TLS
//! socket. Absence shows as a reply that fails with ERR_SSL_CLIENT_AUTH_CERT_NEEDED and names no authority.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use crate::url::gurl::Gurl;
use crate::url::url_canon_stdurl::default_port_for_scheme;

use super::http_chunked_decoder::HttpChunkedDecoder;
use super::http_connection_info::HttpConnectionInfo;
use super::http_request_headers::HttpRequestHeaders;
use super::http_response_headers::HttpResponseHeaders;
use super::http_response_info::HttpResponseInfo;
use super::http_status_code::{
    HTTP_EARLY_HINTS, HTTP_NO_CONTENT, HTTP_NOT_MODIFIED, HTTP_RESET_CONTENT,
};
use super::http_util::{
    headers_contain_multiple_copies_of_field, locate_end_of_headers, locate_start_of_status_line,
};
use super::http_version::HttpVersion;
use crate::base::features::TRUNCATE_BODY_TO_CONTENT_LENGTH;
use crate::base::io_buffer::{GrowableIoBuffer, IoBuffer};
use crate::base::net_errors::*;
use crate::base::time::{Clock, TimeTicks};
use crate::base::upload_data_stream::UploadDataStream;
use crate::socket::stream_socket::StreamSocket;

/// The largest request whose in-memory body is merged into the headers' write.
const K_MAX_MERGED_HEADER_AND_BODY_SIZE: u64 = 1400;
const K_REQUEST_BODY_BUFFER_SIZE: usize = 1 << 14;

/// kChunkHeaderFooterSize: two CRLFs and at most eight hex digits.
pub const K_CHUNK_HEADER_FOOTER_SIZE: usize = 12;

/// The step by which the header buffer grows when full.
const K_HEADER_BUF_INITIAL_SIZE: usize = 4 * 1024;

/// kMaxHeaderBufSize: a head not ended within this many bytes is ERR_RESPONSE_HEADERS_TOO_BIG.
const K_MAX_HEADER_BUF_SIZE: usize = K_HEADER_BUF_INITIAL_SIZE * 64;

/// kMaxBufSize: the largest body read a caller may ask for.
const K_MAX_BUF_SIZE: usize = 2 * 1024 * 1024;

/// ShouldTryReadingOnUploadError: a send error after which the server may still have answered.
fn should_try_reading_on_upload_error(error_code: NetError) -> bool {
    error_code == ERR_CONNECTION_RESET
}

fn net_result(n: usize) -> NetError {
    NetError::try_from(n).expect("an IO's length fits a net result")
}

/// DrainableIOBuffer over the request's head (and a merged body): the bytes not yet written start at
/// `consumed`.
struct DrainableBuffer {
    data: Vec<u8>,
    consumed: usize,
}

impl DrainableBuffer {
    fn size(&self) -> usize {
        self.data.len()
    }

    fn bytes_remaining(&self) -> usize {
        self.data.len() - self.consumed
    }

    fn did_consume(&mut self, bytes: usize) {
        assert!(bytes <= self.bytes_remaining());
        self.consumed += bytes;
    }

    fn remaining(&self) -> &[u8] {
        &self.data[self.consumed..]
    }
}

/// SeekableIOBuffer: the request body's send buffer, holding bytes written into it (`bytes_written`) that are
/// sent from `bytes_consumed` on. A body that is not chunked is read into it directly, so it shares its IoBuffer
/// with the read buffer.
struct SeekableIoBuffer {
    buf: IoBuffer,
    bytes_written: usize,
    bytes_consumed: usize,
}

impl SeekableIoBuffer {
    fn new(capacity: usize) -> Self {
        Self {
            buf: IoBuffer::new(capacity),
            bytes_written: 0,
            bytes_consumed: 0,
        }
    }

    fn did_consume(&mut self, bytes: usize) {
        assert!(self.bytes_consumed + bytes <= self.bytes_written);
        self.bytes_consumed += bytes;
    }

    fn bytes_remaining(&self) -> usize {
        self.bytes_written - self.bytes_consumed
    }

    fn did_append(&mut self, bytes: usize) {
        assert!(self.bytes_written + bytes <= self.buf.size());
        self.bytes_written += bytes;
    }

    fn clear(&mut self) {
        self.bytes_written = 0;
        self.bytes_consumed = 0;
    }
}

/// The parser's states. A FOO_COMPLETE state is the second half of a possibly asynchronous FOO, not a sign that
/// FOO is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Waiting for the caller's next call.
    None,
    SendHeaders,
    SendHeadersComplete,
    SendBody,
    SendBodyComplete,
    SendRequestReadBodyComplete,
    SendRequestComplete,
    ReadHeaders,
    ReadHeadersComplete,
    ReadBody,
    ReadBodyComplete,
    Done,
}

pub struct HttpStreamParser {
    io_state: State,
    url: Gurl,
    method: Vec<u8>,
    /// The request body, held until the request is sent.
    upload_data_stream: Option<Rc<RefCell<dyn UploadDataStream>>>,
    /// The request's head, and its body when merged.
    request_headers: Option<DrainableBuffer>,
    /// The head's length alone.
    request_headers_length: usize,
    /// Bytes read and not yet used: the head being parsed, or what follows a response.
    read_buf: GrowableIoBuffer,
    /// The first byte of `read_buf` not yet used; zero while reading a head.
    read_buf_unused_offset: usize,
    /// Where the status line starts in `read_buf`, once found.
    response_header_start_offset: Option<usize>,
    received_bytes: u64,
    sent_bytes: u64,
    /// The caller's response, written from SendRequest until the last head is read, as Chrome's response_ is
    /// set.
    response: Option<Rc<RefCell<HttpResponseInfo>>>,
    first_response_start_time: TimeTicks,
    current_response_start_time: TimeTicks,
    non_informational_response_start_time: TimeTicks,
    first_early_hints_time: TimeTicks,
    /// The body's length; -1 to read to the peer's close or to the chunked decoder's end.
    response_body_length: i64,
    response_is_keep_alive: bool,
    /// A status line was seen on this connection, so HTTP/0.9 is never inferred after it.
    has_seen_status_line: bool,
    response_body_read: i64,
    chunked_decoder: Option<HttpChunkedDecoder>,
    /// The caller's body buffer and the length it offered.
    user_read_buf: Option<IoBuffer>,
    user_read_buf_len: usize,
    /// callback_: a call answered ERR_IO_PENDING and waits for its result.
    callback_pending: bool,
    /// A ReadIfReady answered ERR_IO_PENDING and is issued again on readiness.
    read_pending: bool,
    /// OnConnectionClose ran: the socket is no longer the parser's to use.
    connection_closed: bool,
    connection_is_reused: bool,
    request_body_read_buf: Option<IoBuffer>,
    request_body_send_buf: Option<SeekableIoBuffer>,
    sent_last_chunk: bool,
    /// The Content-Length was known and bytes after it were discarded.
    discarded_extra_data: bool,
    truncate_to_content_length_enabled: bool,
    /// An error from sending the body, after which the response is still read.
    upload_error: NetError,
    clock: Box<dyn Clock>,
}

impl HttpStreamParser {
    /// `connection_is_reused` says the socket carried an earlier HTTP/1.x exchange. Bytes in `read_buffer` are
    /// used before the socket's, and what follows the response is left there. `upload_data_stream` has been
    /// initialized. `clock` stamps the request and response times.
    pub fn new(
        connection_is_reused: bool,
        url: Gurl,
        method: &[u8],
        upload_data_stream: Option<Rc<RefCell<dyn UploadDataStream>>>,
        read_buffer: GrowableIoBuffer,
        clock: Box<dyn Clock>,
    ) -> Self {
        Self {
            io_state: State::None,
            url,
            method: method.to_vec(),
            upload_data_stream,
            request_headers: None,
            request_headers_length: 0,
            read_buf: read_buffer,
            read_buf_unused_offset: 0,
            response_header_start_offset: None,
            received_bytes: 0,
            sent_bytes: 0,
            response: None,
            first_response_start_time: TimeTicks::default(),
            current_response_start_time: TimeTicks::default(),
            non_informational_response_start_time: TimeTicks::default(),
            first_early_hints_time: TimeTicks::default(),
            response_body_length: -1,
            response_is_keep_alive: false,
            has_seen_status_line: false,
            response_body_read: 0,
            chunked_decoder: None,
            user_read_buf: None,
            user_read_buf_len: 0,
            callback_pending: false,
            read_pending: false,
            connection_closed: false,
            connection_is_reused,
            request_body_read_buf: None,
            request_body_send_buf: None,
            sent_last_chunk: false,
            discarded_extra_data: false,
            truncate_to_content_length_enabled: TRUNCATE_BODY_TO_CONTENT_LENGTH,
            upload_error: OK,
            clock,
        }
    }

    /// The caller's response. Each borrow ends with the statement that takes it, and none is held across a call
    /// out.
    fn response(&self) -> Ref<'_, HttpResponseInfo> {
        self.response
            .as_ref()
            .expect("the response is read only until its last head")
            .borrow()
    }

    fn response_mut(&self) -> RefMut<'_, HttpResponseInfo> {
        self.response
            .as_ref()
            .expect("the response is written only until its last head")
            .borrow_mut()
    }

    fn headers(&self) -> Ref<'_, HttpResponseHeaders> {
        Ref::map(self.response(), |response| {
            response
                .headers
                .as_ref()
                .expect("a parsed head set the response's headers")
        })
    }

    /// The read buffer, holding what followed the response once it is read.
    pub fn read_buf(&self) -> &GrowableIoBuffer {
        &self.read_buf
    }

    /// The read buffer, for the stream that takes over the connection.
    pub fn into_read_buf(self) -> GrowableIoBuffer {
        self.read_buf
    }

    /// The clock, for the stream that takes over the connection.
    pub fn into_clock(self) -> Box<dyn Clock> {
        self.clock
    }

    pub fn url(&self) -> &Gurl {
        &self.url
    }

    pub fn method(&self) -> &[u8] {
        &self.method
    }

    pub fn received_bytes(&self) -> u64 {
        self.received_bytes
    }

    pub fn sent_bytes(&self) -> u64 {
        self.sent_bytes
    }

    pub fn first_response_start_time(&self) -> TimeTicks {
        self.first_response_start_time
    }

    pub fn non_informational_response_start_time(&self) -> TimeTicks {
        self.non_informational_response_start_time
    }

    pub fn first_early_hints_time(&self) -> TimeTicks {
        self.first_early_hints_time
    }

    fn assert_socket_usable(&self) {
        assert!(
            !self.connection_closed,
            "the socket is not used after OnConnectionClose"
        );
    }

    /// SendRequest: writes `request_line` (with its CRLF), the headers and the body. OK once sent, an error, or
    /// ERR_IO_PENDING. `response` is the caller's, which the parser fills until the last head is read.
    pub fn send_request(
        &mut self,
        socket: &mut dyn StreamSocket,
        request_line: &[u8],
        headers: &HttpRequestHeaders,
        response: Rc<RefCell<HttpResponseInfo>>,
    ) -> NetError {
        debug_assert_eq!(self.io_state, State::None);
        debug_assert!(!self.callback_pending);
        assert!(self.response.is_none(), "a parser sends one request");
        self.assert_socket_usable();
        self.response = Some(response);

        match socket.get_peer_address() {
            Ok(ip_endpoint) => self.response_mut().remote_endpoint = ip_endpoint,
            Err(result) => return result,
        }

        let mut request = request_line.to_vec();
        request.extend_from_slice(&headers.to_bytes());
        self.request_headers_length = request.len();

        if let Some(upload) = &self.upload_data_stream {
            let send_buf = SeekableIoBuffer::new(K_REQUEST_BODY_BUFFER_SIZE);
            self.request_body_read_buf = Some(if upload.borrow().is_chunked() {
                // Room for the chunk framing the send buffer adds.
                IoBuffer::new(K_REQUEST_BODY_BUFFER_SIZE - K_CHUNK_HEADER_FOOTER_SIZE)
            } else {
                send_buf.buf.clone()
            });
            self.request_body_send_buf = Some(send_buf);
        }

        self.io_state = State::SendHeaders;

        let upload = self.upload_data_stream.clone();
        let merge = upload
            .as_ref()
            .is_some_and(|u| should_merge_request_headers_and_body(&request, Some(&*u.borrow())));
        self.request_headers = Some(if merge {
            let upload = upload.expect("a merged body");
            let mut upload = upload.borrow_mut();
            let merged_size = self.request_headers_length
                + usize::try_from(upload.size()).expect("a merged body is small");
            let mut merged = request;
            while !upload.is_eof() {
                let remaining = merged_size - merged.len();
                assert!(remaining > 0);
                let buf = IoBuffer::new(remaining);
                let consumed = upload.read(&buf, remaining);
                // An in-memory body that is not chunked reads at once.
                assert!(consumed > 0, "an in-memory body read {consumed}");
                merged.extend_from_slice(&buf.span()[..consumed as usize]);
            }
            assert_eq!(merged.len(), merged_size);
            DrainableBuffer {
                data: merged,
                consumed: 0,
            }
        } else {
            DrainableBuffer {
                data: request,
                consumed: 0,
            }
        });

        let result = self.do_loop(socket, OK);
        if result == ERR_IO_PENDING {
            self.callback_pending = true;
        }
        if result > 0 { OK } else { result }
    }

    /// ReadResponseHeaders: reads and parses the next head. A 1xx head is returned too; the caller reads again
    /// for the final one.
    pub fn read_response_headers(&mut self, socket: &mut dyn StreamSocket) -> NetError {
        debug_assert!(matches!(self.io_state, State::None | State::Done));
        debug_assert!(!self.callback_pending);
        debug_assert_eq!(self.read_buf_unused_offset, 0);
        debug_assert!(self.send_request_buffers_empty());
        self.assert_socket_usable();

        // The connection closed after a 1xx head.
        if self.io_state == State::Done {
            return ERR_CONNECTION_CLOSED;
        }

        let mut result = OK;
        self.io_state = State::ReadHeaders;
        if self.read_buf.offset() > 0 {
            // As if the buffered bytes were just read from the socket.
            result = net_result(self.read_buf.offset());
            self.read_buf.set_offset(0);
        }
        if result > 0 {
            self.io_state = State::ReadHeadersComplete;
        }

        let result = self.do_loop(socket, result);
        if result == ERR_IO_PENDING {
            self.callback_pending = true;
        }
        if result > 0 { OK } else { result }
    }

    /// ReadResponseBody: up to `buf_len` body bytes into `buf`; 0 at the body's end.
    pub fn read_response_body(
        &mut self,
        socket: &mut dyn StreamSocket,
        buf: &IoBuffer,
        buf_len: usize,
    ) -> NetError {
        debug_assert!(matches!(self.io_state, State::None | State::Done));
        debug_assert!(!self.callback_pending);
        assert!(buf_len > 0 && buf_len <= K_MAX_BUF_SIZE && buf_len <= buf.size());
        debug_assert!(self.send_request_buffers_empty());

        if self.io_state == State::Done {
            return OK;
        }
        self.assert_socket_usable();

        self.user_read_buf = Some(buf.clone());
        self.user_read_buf_len = buf_len;
        self.io_state = State::ReadBody;

        let result = self.do_loop(socket, OK);
        if result == ERR_IO_PENDING {
            self.callback_pending = true;
        }
        result
    }

    /// OnIOComplete: a Write or an upload read that answered ERR_IO_PENDING completed with `result`.
    pub fn on_io_complete(&mut self, socket: &mut dyn StreamSocket, result: NetError) -> NetError {
        assert!(
            self.callback_pending,
            "an operation waits for its completion"
        );
        self.assert_socket_usable();
        let result = self.do_loop(socket, result);
        if result != ERR_IO_PENDING {
            self.callback_pending = false;
        }
        result
    }

    /// The socket's readiness after a ReadIfReady answered ERR_IO_PENDING: OK issues the read again, an error
    /// completes it.
    pub fn on_read_ready(&mut self, socket: &mut dyn StreamSocket, result: NetError) -> NetError {
        assert!(
            std::mem::take(&mut self.read_pending),
            "a read waits for readiness"
        );
        let mut result = result;
        if result == OK {
            result = self.read(socket);
            if result == ERR_IO_PENDING {
                return ERR_IO_PENDING;
            }
        }
        self.on_io_complete(socket, result)
    }

    /// Read into the buffer of the read state: the head buffer's free space, or the caller's body buffer.
    fn read(&mut self, socket: &mut dyn StreamSocket) -> NetError {
        let rv = match self.io_state {
            State::ReadHeadersComplete => socket.read_if_ready(self.read_buf.span_mut()),
            State::ReadBodyComplete => {
                let buf = self
                    .user_read_buf
                    .as_ref()
                    .expect("a body read has the caller's buffer");
                socket.read_if_ready(&mut buf.span_mut()[..self.user_read_buf_len])
            }
            state => unreachable!("{state:?} reads nothing"),
        };
        if rv == ERR_IO_PENDING {
            self.read_pending = true;
        }
        rv
    }

    fn do_loop(&mut self, socket: &mut dyn StreamSocket, mut result: NetError) -> NetError {
        loop {
            debug_assert_ne!(result, ERR_IO_PENDING);
            debug_assert!(!matches!(self.io_state, State::None | State::Done));
            let state = std::mem::replace(&mut self.io_state, State::None);
            result = match state {
                State::SendHeaders => {
                    debug_assert_eq!(result, OK);
                    let rv = self.do_send_headers(socket);
                    debug_assert_ne!(self.io_state, State::None);
                    rv
                }
                State::SendHeadersComplete => {
                    let rv = self.do_send_headers_complete(result);
                    debug_assert_ne!(self.io_state, State::None);
                    rv
                }
                State::SendBody => {
                    debug_assert_eq!(result, OK);
                    let rv = self.do_send_body(socket);
                    debug_assert_ne!(self.io_state, State::None);
                    rv
                }
                State::SendBodyComplete => {
                    let rv = self.do_send_body_complete(result);
                    debug_assert_ne!(self.io_state, State::None);
                    rv
                }
                State::SendRequestReadBodyComplete => {
                    let rv = self.do_send_request_read_body_complete(result);
                    debug_assert_ne!(self.io_state, State::None);
                    rv
                }
                State::SendRequestComplete => self.do_send_request_complete(result),
                State::ReadHeaders => {
                    debug_assert!(result >= 0);
                    self.do_read_headers(socket)
                }
                State::ReadHeadersComplete => self.do_read_headers_complete(result),
                State::ReadBody => {
                    debug_assert!(result >= 0);
                    self.do_read_body(socket)
                }
                State::ReadBodyComplete => self.do_read_body_complete(result),
                State::None | State::Done => unreachable!("the loop runs no {state:?}"),
            };
            if result == ERR_IO_PENDING || matches!(self.io_state, State::Done | State::None) {
                return result;
            }
        }
    }

    fn do_send_headers(&mut self, socket: &mut dyn StreamSocket) -> NetError {
        let request_headers = self.request_headers.as_ref().expect("a request to send");
        let bytes_remaining = request_headers.bytes_remaining();
        debug_assert!(bytes_remaining > 0);
        // The request time is when the first byte of the head goes out.
        if bytes_remaining == request_headers.size() {
            let now = self.clock.now();
            self.response_mut().request_time = now;
        }
        self.io_state = State::SendHeadersComplete;
        let request_headers = self.request_headers.as_ref().expect("a request to send");
        socket.write(request_headers.remaining())
    }

    fn do_send_headers_complete(&mut self, result: NetError) -> NetError {
        let request_headers = self.request_headers.as_mut().expect("a request being sent");
        if result < 0 {
            // A merged body whose head was all sent fails like a body that was sent apart: the response may
            // still be read after an error to try reading on.
            self.io_state = State::SendRequestComplete;
            if request_headers.consumed >= self.request_headers_length
                && should_try_reading_on_upload_error(result)
            {
                self.upload_error = result;
                return OK;
            }
            return result;
        }

        self.sent_bytes += result as u64;
        request_headers.did_consume(result as usize);
        if request_headers.bytes_remaining() > 0 {
            self.io_state = State::SendHeaders;
            return OK;
        }

        if let Some(upload) = &self.upload_data_stream {
            let upload = upload.borrow();
            // A body not yet at its end was not merged.
            if upload.is_chunked() || (upload.size() > 0 && !upload.is_eof()) {
                self.io_state = State::SendBody;
                return OK;
            }
        }

        self.io_state = State::SendRequestComplete;
        OK
    }

    fn do_send_body(&mut self, socket: &mut dyn StreamSocket) -> NetError {
        let send_buf = self
            .request_body_send_buf
            .as_mut()
            .expect("a body being sent");
        if send_buf.bytes_remaining() > 0 {
            self.io_state = State::SendBodyComplete;
            let bytes = send_buf.buf.span();
            return socket.write(&bytes[send_buf.bytes_consumed..send_buf.bytes_written]);
        }

        let upload = self.upload_data_stream.clone().expect("a body being sent");
        let is_chunked = upload.borrow().is_chunked();
        if is_chunked && self.sent_last_chunk {
            self.io_state = State::SendRequestComplete;
            return OK;
        }

        // request_body_read_buf_->Clear(): a body that is not chunked is read into the send buffer itself.
        if !is_chunked {
            send_buf.clear();
        }
        let read_buf = self
            .request_body_read_buf
            .clone()
            .expect("a body being sent");
        self.io_state = State::SendRequestReadBodyComplete;
        let capacity = read_buf.size();
        upload.borrow_mut().read(&read_buf, capacity)
    }

    fn do_send_body_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            // After an error to try reading on, the request counts as sent.
            self.io_state = State::SendRequestComplete;
            if should_try_reading_on_upload_error(result) {
                self.upload_error = result;
                return OK;
            }
            return result;
        }
        self.sent_bytes += result as u64;
        self.request_body_send_buf
            .as_mut()
            .expect("a body being sent")
            .did_consume(result as usize);
        self.io_state = State::SendBody;
        OK
    }

    /// The upload read DoSendBody issued answered `result`.
    fn do_send_request_read_body_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            self.io_state = State::SendRequestComplete;
            return result;
        }
        let upload = self.upload_data_stream.clone().expect("a body being sent");
        let upload = upload.borrow();
        let send_buf = self
            .request_body_send_buf
            .as_mut()
            .expect("a body being sent");
        let mut result = result;

        if upload.is_chunked() {
            if result == 0 {
                debug_assert!(upload.is_eof());
                self.sent_last_chunk = true;
            }
            // The bytes read are encoded as one chunk.
            let read_buf = self
                .request_body_read_buf
                .as_ref()
                .expect("a body being sent");
            let payload = read_buf.span()[..result as usize].to_vec();
            send_buf.clear();
            result = encode_chunk(&payload, &mut send_buf.buf.span_mut());
        }

        if result == 0 {
            // A body that is not chunked ends with its last byte; a chunked one with its last chunk.
            debug_assert!(upload.is_eof());
            debug_assert!(!upload.is_chunked());
            self.io_state = State::SendRequestComplete;
        } else if result > 0 {
            send_buf.did_append(result as usize);
            result = 0;
            self.io_state = State::SendBody;
        }
        result
    }

    fn do_send_request_complete(&mut self, result: NetError) -> NetError {
        debug_assert_ne!(result, ERR_IO_PENDING);
        self.request_headers = None;
        self.upload_data_stream = None;
        self.request_body_send_buf = None;
        self.request_body_read_buf = None;
        result
    }

    fn do_read_headers(&mut self, socket: &mut dyn StreamSocket) -> NetError {
        self.io_state = State::ReadHeadersComplete;
        if self.read_buf.remaining_capacity() == 0 {
            self.read_buf
                .set_capacity(self.read_buf.capacity() + K_HEADER_BUF_INITIAL_SIZE);
        }
        self.read(socket)
    }

    /// DoReadHeadersComplete: takes a Read's (byte count | error) and answers (error | OK).
    fn do_read_headers_complete(&mut self, result: NetError) -> NetError {
        let mut result = self.handle_read_header_result(result);

        // Still reading the head.
        if self.io_state == State::ReadHeaders {
            return result;
        }
        debug_assert_ne!(result, ERR_IO_PENDING);

        // After an error sending the body, the send's error is the result, unless a 1xx, 4xx or 5xx head
        // answers it.
        if self.upload_error != OK {
            if result < 0 {
                self.io_state = State::Done;
                self.response_mut().headers = None;
                result = self.upload_error;
            } else {
                let response_code_class = self.headers().response_code() / 100;
                if response_code_class != 1 && response_code_class != 4 && response_code_class != 5
                {
                    self.io_state = State::Done;
                    self.response_mut().headers = None;
                    result = self.upload_error;
                }
            }
        }

        // The last head read: the parser is done, no head was read, or the head is not 1xx.
        if self.io_state == State::Done
            || self
                .response()
                .headers
                .as_ref()
                .is_none_or(|h| h.response_code() / 100 != 1)
        {
            self.response = None;
        }
        result
    }

    fn do_read_body(&mut self, socket: &mut dyn StreamSocket) -> NetError {
        self.io_state = State::ReadBodyComplete;

        // Bytes after the body may wait in the socket; reading as much as fits finds them, and they are
        // discarded and the connection not reused.
        let mut remaining_read_len = self.user_read_buf_len as u64;
        let mut remaining_body = 0u64;
        if self.truncate_to_content_length_enabled
            && self.chunked_decoder.is_none()
            && self.response_body_length >= 0
        {
            remaining_body = u64::try_from(self.response_body_length - self.response_body_read)
                .expect("the body read stops at its length");
            remaining_read_len = remaining_read_len.min(remaining_body);
        }

        // Bytes left over from reading the head come first.
        if self.read_buf.offset() > 0 {
            let read_offset = self.read_buf.offset();
            assert!(read_offset >= self.read_buf_unused_offset);
            let available = read_offset - self.read_buf_unused_offset;
            if available > 0 {
                let bytes_from_buffer = (available as u64).min(remaining_read_len) as usize;
                {
                    let user_buf = self
                        .user_read_buf
                        .as_ref()
                        .expect("a body read has the caller's buffer");
                    let from = self.read_buf_unused_offset;
                    user_buf.span_mut()[..bytes_from_buffer].copy_from_slice(
                        &self.read_buf.everything()[from..from + bytes_from_buffer],
                    );
                }
                self.read_buf_unused_offset += bytes_from_buffer;
                // At the body's end, the rest is discarded.
                if self.truncate_to_content_length_enabled
                    && remaining_body == bytes_from_buffer as u64
                    && available > bytes_from_buffer
                {
                    self.read_buf.set_capacity(0);
                    self.read_buf_unused_offset = 0;
                    self.discarded_extra_data = true;
                } else if bytes_from_buffer == available {
                    self.read_buf.set_capacity(0);
                    self.read_buf_unused_offset = 0;
                }
                return net_result(bytes_from_buffer);
            }
            self.read_buf.set_capacity(0);
            self.read_buf_unused_offset = 0;
        }

        if self.is_response_body_complete() {
            return 0;
        }

        // DoReadBodyComplete truncates what this reads past the body.
        debug_assert_eq!(self.read_buf.offset(), 0);
        self.read(socket)
    }

    fn do_read_body_complete(&mut self, result: NetError) -> NetError {
        let mut result = result;
        // Bytes past the Content-Length are discarded before they are counted.
        if self.truncate_to_content_length_enabled
            && self.chunked_decoder.is_none()
            && self.response_body_length >= 0
        {
            let remaining_body = u64::try_from(self.response_body_length - self.response_body_read)
                .expect("the body read stops at its length");
            let remaining_read_len = (self.user_read_buf_len as u64).min(remaining_body);
            if result > 0 && result as u64 > remaining_read_len {
                result = remaining_read_len as NetError;
                self.discarded_extra_data = true;
            }
        }

        // The peer's close before a body's known end is an error: ERR_INCOMPLETE_CHUNKED_ENCODING for a chunked
        // body, and ERR_CONTENT_LENGTH_MISMATCH for one shorter than its Content-Length. A body with neither
        // ends at the close.
        if result == 0 && !self.is_response_body_complete() && self.can_find_end_of_response() {
            result = if self.chunked_decoder.is_some() {
                ERR_INCOMPLETE_CHUNKED_ENCODING
            } else {
                ERR_CONTENT_LENGTH_MISMATCH
            };
        }

        if result > 0 {
            self.received_bytes += result as u64;
        }

        if result > 0
            && let Some(decoder) = self.chunked_decoder.as_mut()
        {
            let buf = self
                .user_read_buf
                .as_ref()
                .expect("a body read has the caller's buffer");
            result = decoder.filter_buf(&mut buf.span_mut()[..result as usize]);
            if result == 0 && !decoder.reached_eof() {
                // Only framing was read: read again rather than report the end.
                self.io_state = State::ReadBody;
                return OK;
            }
        }

        if result > 0 {
            self.response_body_read += i64::from(result);
        }

        if result <= 0 || self.is_response_body_complete() {
            self.io_state = State::Done;

            // Bytes after the body go back to the read buffer: those in the caller's buffer after the body,
            // which came from the read buffer, so fit at its start, then those still unused there.
            let read_offset = self.read_buf.offset();
            assert!(read_offset >= self.read_buf_unused_offset);
            let additional_save_amount = read_offset - self.read_buf_unused_offset;
            let mut save_amount = 0usize;
            if let Some(decoder) = &self.chunked_decoder {
                save_amount = decoder.bytes_after_eof();
            } else if self.response_body_length >= 0 {
                let extra_data_read = self.response_body_read - self.response_body_length;
                if extra_data_read > 0 {
                    save_amount = extra_data_read as usize;
                    if result > 0 {
                        result -= save_amount as NetError;
                    }
                }
            }

            let new_capacity = save_amount + additional_save_amount;
            assert!(new_capacity <= K_MAX_BUF_SIZE);
            if self.read_buf.capacity() < new_capacity {
                self.read_buf.set_capacity(new_capacity);
            }

            if save_amount > 0 {
                self.received_bytes -= save_amount as u64;
                let user_buf = self
                    .user_read_buf
                    .as_ref()
                    .expect("a body read has the caller's buffer");
                let from = result as usize;
                self.read_buf.everything_mut()[..save_amount]
                    .copy_from_slice(&user_buf.span()[from..from + save_amount]);
            }
            self.read_buf.set_offset(save_amount);
            if additional_save_amount > 0 {
                let from = self.read_buf_unused_offset;
                self.read_buf
                    .everything_mut()
                    .copy_within(from..from + additional_save_amount, save_amount);
                self.read_buf.set_offset(new_capacity);
            }
            self.read_buf_unused_offset = 0;
        } else {
            // More of the body is to be read.
            self.user_read_buf = None;
            self.user_read_buf_len = 0;
        }
        result
    }

    fn handle_read_header_result(&mut self, result: NetError) -> NetError {
        debug_assert_eq!(self.read_buf_unused_offset, 0);
        let mut result = result;
        if result == 0 {
            result = ERR_CONNECTION_CLOSED;
        }

        if result == ERR_CONNECTION_CLOSED {
            // Closed with nothing more read.
            if self.read_buf.offset() == 0 {
                self.io_state = State::Done;
                // On a new connection this is more likely an error than an empty HTTP/0.9 response; on a
                // reused one, the server likely closed it before the request arrived.
                if !self.connection_is_reused {
                    return ERR_EMPTY_RESPONSE;
                }
                return result;
            }

            // A truncated head is refused over HTTPS, where a MITM could otherwise cut a status line to look
            // like a short HTTP/0.9 response at a record boundary.
            if self.url.scheme_is_cryptographic() {
                self.io_state = State::Done;
                return ERR_RESPONSE_HEADERS_TRUNCATED;
            }

            // Parsed as well as it can be, for the caller to decide on.
            let end_offset = if self.response_header_start_offset.is_some() {
                // A truncated HTTP/1.x head.
                self.io_state = State::ReadBodyComplete;
                self.read_buf.offset()
            } else {
                // HTTP/0.9: everything is body.
                0
            };
            let rv = self.parse_response_headers(end_offset);
            if rv < 0 {
                return rv;
            }
            return result;
        }

        if result < 0 {
            if result == ERR_SSL_CLIENT_AUTH_CERT_NEEDED {
                assert!(
                    self.url.scheme_is_cryptographic(),
                    "only a TLS socket asks for a client certificate"
                );
            }
            self.io_state = State::Done;
            return result;
        }

        // The response time is when the first byte of the head is read.
        if self.read_buf.offset() == 0 {
            let now = self.clock.now();
            {
                let mut response = self.response_mut();
                response.response_time = now;
                response.original_response_time = now;
            }
            self.current_response_start_time = self.clock.now_ticks();
        }

        // The first byte of any head, 1xx included, as Resource Timing's responseStart.
        if self.first_response_start_time.is_null() {
            self.first_response_start_time = self.current_response_start_time;
        }

        self.read_buf
            .set_offset(self.read_buf.offset() + result as usize);
        debug_assert!(result > 0);

        let end_of_header_offset = match self.find_and_parse_response_headers(result as usize) {
            Err(e) => return e,
            Ok(end) => end,
        };

        let Some(end_of_header_offset) = end_of_header_offset else {
            self.io_state = State::ReadHeaders;
            // The head buffer does not grow without bound.
            if self.read_buf.offset() >= K_MAX_HEADER_BUF_SIZE {
                self.io_state = State::Done;
                return ERR_RESPONSE_HEADERS_TOO_BIG;
            }
            return OK;
        };

        self.calculate_response_body_size();
        let response_code = self.headers().response_code();
        if response_code / 100 != 1 {
            debug_assert!(self.non_informational_response_start_time.is_null());
            self.non_informational_response_start_time = self.current_response_start_time;
        }

        // A caller may not read an empty body, which is where bytes after the head move to the read buffer's
        // start, so they move here.
        if self.response_body_length == 0 {
            let extra = self.read_buf.span_before_offset()[end_of_header_offset..].to_vec();
            self.read_buf.everything_mut()[..extra.len()].copy_from_slice(&extra);
            self.read_buf.set_capacity(extra.len());
            if response_code / 100 == 1 {
                // The caller reads the next head, and may refuse a 1xx answering a CONNECT, so it sees it.
                self.response_header_start_offset = None;
                self.response_body_length = -1;
                if response_code == HTTP_EARLY_HINTS && self.first_early_hints_time.is_null() {
                    self.first_early_hints_time = self.current_response_start_time;
                }
            } else {
                // Keep-alive follows the final head only.
                let is_keep_alive = self.headers().is_keep_alive();
                self.response_is_keep_alive = is_keep_alive;
                self.io_state = State::Done;
            }
            return OK;
        }

        let is_keep_alive = self.headers().is_keep_alive();
        self.response_is_keep_alive = is_keep_alive;
        // The body starts after the head.
        self.read_buf_unused_offset = end_of_header_offset;
        OK
    }

    /// FindAndParseResponseHeaders: the end of the head in the read buffer, parsed into the response, or None
    /// while it is incomplete. `new_bytes` were appended since the last call.
    fn find_and_parse_response_headers(
        &mut self,
        new_bytes: usize,
    ) -> Result<Option<usize>, NetError> {
        debug_assert!(new_bytes > 0);
        debug_assert_eq!(self.read_buf_unused_offset, 0);
        let mut end_offset = None;

        if self.response_header_start_offset.is_none() {
            self.response_header_start_offset =
                locate_start_of_status_line(self.read_buf.span_before_offset());
        }

        if let Some(start) = self.response_header_start_offset {
            // The blank line can begin at most 3 bytes before the new ones, so the search starts there rather
            // than rescanning the whole head on every read.
            let lower_bound = self.read_buf.offset().saturating_sub(new_bytes + 3);
            let search_start = start.max(lower_bound);
            end_offset = locate_end_of_headers(self.read_buf.span_before_offset(), search_start);
        } else if self.read_buf.offset() >= 8 {
            // Four bytes of slop and "http" not found: HTTP/0.9.
            end_offset = Some(0);
        }

        let Some(end_offset) = end_offset else {
            return Ok(None);
        };
        let rv = self.parse_response_headers(end_offset);
        if rv < 0 {
            return Err(rv);
        }
        Ok(Some(end_offset))
    }

    /// ParseResponseHeaders: the head in `read_buf[..end_offset]` into the response, or an HTTP/0.9 head.
    fn parse_response_headers(&mut self, end_offset: usize) -> NetError {
        debug_assert_eq!(self.read_buf_unused_offset, 0);
        let headers = if self.response_header_start_offset.is_some() {
            self.received_bytes += end_offset as u64;
            let Some(headers) =
                HttpResponseHeaders::try_to_create(&self.read_buf.everything()[..end_offset])
            else {
                return ERR_INVALID_HTTP_RESPONSE;
            };
            self.has_seen_status_line = true;
            headers
        } else {
            // No status line: HTTP/0.9, or a server that does not speak HTTP.
            if self.has_seen_status_line {
                // A server that sent a status line speaks HTTP/1.x.
                return ERR_INVALID_HTTP_RESPONSE;
            }
            // HTTP/0.9 is accepted on the scheme's default port only, apart from Shoutcast's "ICY" over http,
            // which relies on it on other ports.
            if default_port_for_scheme(self.url.scheme().as_bytes())
                != self.url.effective_int_port()
            {
                let start = &self.read_buf.everything()[..self.read_buf.offset().min(3)];
                if self.read_buf.offset() < 3
                    || self.url.scheme() != "http"
                    || !start.eq_ignore_ascii_case(b"icy")
                {
                    return ERR_INVALID_HTTP_RESPONSE;
                }
            }
            HttpResponseHeaders::new(b"HTTP/0.9 200 OK")
        };

        // Differing copies of these headers are a response smuggling attempt; Content-Length is framing only
        // when the body is not chunked.
        if !headers.is_chunk_encoded()
            && headers_contain_multiple_copies_of_field(&headers, b"Content-Length")
        {
            return ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_LENGTH;
        }
        if headers_contain_multiple_copies_of_field(&headers, b"Content-Disposition") {
            return ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION;
        }
        if headers_contain_multiple_copies_of_field(&headers, b"Location") {
            return ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION;
        }

        let version = headers.get_http_version();
        let mut response = self.response_mut();
        if version == HttpVersion::new(0, 9) {
            response.connection_info = HttpConnectionInfo::Http0_9;
        } else if version == HttpVersion::new(1, 0) {
            response.connection_info = HttpConnectionInfo::Http1_0;
        } else if version == HttpVersion::new(1, 1) {
            response.connection_info = HttpConnectionInfo::Http1_1;
        }
        response.headers = Some(headers);
        OK
    }

    /// CalculateResponseBodySize (RFC 9112 §6.3 message body length): no body for a 1xx, 204, 205 or 304
    /// response or a HEAD request; otherwise chunked coding over Content-Length, or the peer's close.
    fn calculate_response_body_size(&mut self) {
        let response = self
            .response
            .as_ref()
            .expect("a head is parsed while the response is set")
            .borrow();
        let headers = response
            .headers
            .as_ref()
            .expect("a parsed head set the response's headers");
        let response_code = headers.response_code();
        if response_code / 100 == 1
            || matches!(
                response_code,
                HTTP_NO_CONTENT | HTTP_RESET_CONTENT | HTTP_NOT_MODIFIED
            )
        {
            self.response_body_length = 0;
        }
        if self.method == b"HEAD" {
            self.response_body_length = 0;
        }
        if self.response_body_length == -1 {
            if headers.is_chunk_encoded() {
                self.chunked_decoder = Some(HttpChunkedDecoder::new());
            } else {
                self.response_body_length = headers.get_content_length().map_or(-1, |length| {
                    i64::try_from(length).expect("GetContentLength reads an int64")
                });
            }
        }
    }

    /// IsResponseBodyComplete.
    pub fn is_response_body_complete(&self) -> bool {
        if let Some(decoder) = &self.chunked_decoder {
            return decoder.reached_eof();
        }
        if self.response_body_length != -1 {
            return self.response_body_read >= self.response_body_length;
        }
        // Read to the peer's close.
        false
    }

    /// CanFindEndOfResponse: the body has a known end.
    pub fn can_find_end_of_response(&self) -> bool {
        self.chunked_decoder.is_some() || self.response_body_length >= 0
    }

    /// IsMoreDataBuffered.
    pub fn is_more_data_buffered(&self) -> bool {
        self.read_buf.offset() > 0 && self.read_buf.offset() > self.read_buf_unused_offset
    }

    /// CanReuseConnection: the socket is still connected, the final head allows keep-alive, the body has a
    /// known end, and nothing followed it.
    pub fn can_reuse_connection(&self, socket: &dyn StreamSocket) -> bool {
        if !self.can_find_end_of_response() || !self.response_is_keep_alive {
            return false;
        }
        // Bytes after the body make reuse unsafe, though this hides some server bugs.
        if (self.is_response_body_complete() && self.is_more_data_buffered())
            || self.discarded_extra_data
        {
            return false;
        }
        self.assert_socket_usable();
        socket.is_connected()
    }

    /// OnConnectionClose: the socket is closed and no longer reached through this parser.
    pub fn on_connection_close(&mut self) {
        self.connection_closed = true;
    }

    fn send_request_buffers_empty(&self) -> bool {
        self.request_headers.is_none()
            && self.request_body_send_buf.is_none()
            && self.request_body_read_buf.is_none()
    }
}

/// EncodeChunk: `payload` as one chunk, "HEX\r\n<payload>\r\n", into `output`; the length written, or
/// ERR_INVALID_ARGUMENT when it does not fit.
pub fn encode_chunk(payload: &[u8], output: &mut [u8]) -> NetError {
    if output.len() < payload.len() + K_CHUNK_HEADER_FOOTER_SIZE {
        return ERR_INVALID_ARGUMENT;
    }
    let header = format!("{:X}\r\n", payload.len());
    let mut n = 0;
    for part in [header.as_bytes(), payload, b"\r\n"] {
        output[n..n + part.len()].copy_from_slice(part);
        n += part.len();
    }
    net_result(n)
}

/// ShouldMergeRequestHeadersAndBody: a body in memory (so not chunked), not empty, that fits with the head in
/// kMaxMergedHeaderAndBodySize.
pub fn should_merge_request_headers_and_body(
    request_headers: &[u8],
    request_body: Option<&dyn UploadDataStream>,
) -> bool {
    let Some(request_body) = request_body else {
        return false;
    };
    request_body.is_in_memory()
        && request_body.size() > 0
        && request_headers.len() as u64 + request_body.size() <= K_MAX_MERGED_HEADER_AND_BODY_SIZE
}
