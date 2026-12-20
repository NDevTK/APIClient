//! Chromium net/spdy/spdy_http_stream.cc at 155.0.8059.84: an HttpStream over one request-response stream of a
//! SpdySession, whose delegate it is. It sends the request's headers, then its body in DATA frames of at most
//! REQUEST_BODY_BUFFER_SIZE, and keeps the response body until the caller reads it.
//!
//! It lives in an Rc, since its SpdyStream holds it as a delegate and the session's loop re-enters it; where
//! Chrome deletes it, its owner calls destroy. A body read that answered ERR_IO_PENDING completes when the body's
//! owner hands the result to on_request_body_read_completed, the callback Chrome binds to the read
//! (base/upload_data_stream.rs).
//!
//! Not ported: the NetLog source dependency, the traffic annotation, the socket tag, and closed_stream_id, which
//! nothing reads.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::multiplexed_http_stream::MultiplexedHttpStream;
use super::multiplexed_session::{MultiplexedSession, MultiplexedSessionHandle};
use super::spdy_buffer::SpdyBuffer;
use super::spdy_http_utils::{
    create_spdy_headers_from_http_request, spdy_headers_to_http_response,
};
use super::spdy_read_queue::SpdyReadQueue;
use super::spdy_session::{
    HTTP11_REQUIRED_ERROR_MESSAGE, MAX_SPDY_FRAME_CHUNK_SIZE, SpdySession, SpdyStreamRequest,
};
use super::spdy_stream::{SpdySendStatus, SpdyStream, SpdyStreamDelegate, SpdyStreamType};
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::request_priority::{DEFAULT_PRIORITY, RequestPriority};
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::TimeDelta;
use crate::base::timer::OneShotTimer;
use crate::base::weak_ptr::{WeakPtr, WeakPtrFactory};
use crate::from_here;
use crate::http::http_connection_info::{HttpConnectionInfo, http_connection_info_to_string};
use crate::http::http_request_headers::HttpRequestHeaders;
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_stream::HttpStream;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::ssl::ssl_config::NextProto;
use crate::ssl::ssl_info::SslInfo;

/// kRequestBodyBufferSize: a body read fills one DATA frame, kMaxSpdyFrameChunkSize, so no frame is cut short.
pub const REQUEST_BODY_BUFFER_SIZE: usize = MAX_SPDY_FRAME_CHUNK_SIZE as usize;

pub struct SpdyHttpStream {
    /// The Weak the stream holds this delegate by.
    weak_self: Weak<SpdyHttpStream>,
    weak_factory: WeakPtrFactory<SpdyHttpStream>,
    multiplexed: MultiplexedHttpStream,
    spdy_session: WeakPtr<SpdySession>,
    task_runner: Rc<SingleThreadTaskRunner>,
    is_reused: bool,
    stream_request: Rc<SpdyStreamRequest>,
    /// stream_: the session's stream once InitializeStream made it, until it closes.
    stream: RefCell<WeakPtr<SpdyStream>>,
    stream_closed: Cell<bool>,
    /// What the stream held as it closed, kept for the caller's later questions.
    closed_stream_status: Cell<NetError>,
    closed_stream_has_load_timing_info: Cell<bool>,
    closed_stream_load_timing_info: Cell<LoadTimingInfo>,
    closed_stream_received_bytes: Cell<u64>,
    closed_stream_sent_bytes: Cell<u64>,
    /// The request, let go once the response headers are in and the body is sent, whichever is later.
    request_info: RefCell<Option<Rc<HttpRequestInfo>>>,
    /// The caller's response, which the response headers fill.
    response_info: RefCell<Option<Rc<RefCell<HttpResponseInfo>>>>,
    response_headers_complete: Cell<bool>,
    upload_stream_in_progress: Cell<bool>,
    /// The response body as it arrives, until the caller reads it.
    response_body_queue: RefCell<SpdyReadQueue>,
    request_callback: RefCell<Option<CompletionOnceCallback>>,
    response_callback: RefCell<Option<CompletionOnceCallback>>,
    /// user_buffer_ and user_buffer_len_: the buffer and length of a body read waiting for data.
    user_buffer: RefCell<Option<(IoBuffer, usize)>>,
    /// The body's bytes read for the next DATA frame, and how many.
    request_body_buf: RefCell<Option<IoBuffer>>,
    request_body_buf_size: Cell<usize>,
    buffered_read_timer: OneShotTimer,
    /// The priority the request's Priority field states.
    priority: Cell<RequestPriority>,
    destroyed: Cell<bool>,
}

impl SpdyHttpStream {
    /// A stream over `spdy_session`, which is alive.
    pub fn new(spdy_session: &WeakPtr<SpdySession>) -> Rc<Self> {
        let session = spdy_session
            .get()
            .expect("a SpdyHttpStream is made over a live session");
        let multiplexed_session = spdy_session
            .clone()
            .upcast(|session| -> Weak<dyn MultiplexedSession> { session });
        Rc::new_cyclic(|weak| Self {
            weak_self: weak.clone(),
            weak_factory: WeakPtrFactory::new(weak.clone()),
            multiplexed: MultiplexedHttpStream::new(MultiplexedSessionHandle::new(
                multiplexed_session,
            )),
            spdy_session: spdy_session.clone(),
            task_runner: session.task_runner().clone(),
            is_reused: session.is_reused(),
            stream_request: SpdyStreamRequest::new(),
            stream: RefCell::new(WeakPtr::null()),
            stream_closed: Cell::new(false),
            closed_stream_status: Cell::new(ERR_FAILED),
            closed_stream_has_load_timing_info: Cell::new(false),
            closed_stream_load_timing_info: Cell::new(LoadTimingInfo::default()),
            closed_stream_received_bytes: Cell::new(0),
            closed_stream_sent_bytes: Cell::new(0),
            request_info: RefCell::new(None),
            response_info: RefCell::new(None),
            response_headers_complete: Cell::new(false),
            upload_stream_in_progress: Cell::new(false),
            response_body_queue: RefCell::new(SpdyReadQueue::new()),
            request_callback: RefCell::new(None),
            response_callback: RefCell::new(None),
            user_buffer: RefCell::new(None),
            request_body_buf: RefCell::new(None),
            request_body_buf_size: Cell::new(0),
            buffered_read_timer: OneShotTimer::new(session.task_runner()),
            priority: Cell::new(DEFAULT_PRIORITY),
            destroyed: Cell::new(false),
        })
    }

    /// stream(): the open stream, or None before InitializeStream made it and once it closed.
    pub fn stream(&self) -> Option<Rc<SpdyStream>> {
        self.stream.borrow().get()
    }

    fn session(&self) -> Rc<SpdySession> {
        self.spdy_session
            .get()
            .expect("the session outlives the streams that send over it")
    }

    fn open_stream(&self) -> Rc<SpdyStream> {
        self.stream().expect("the stream is open")
    }

    /// Cancel: no callback runs any more, and the stream, if open, is cancelled and closes.
    pub fn cancel(&self) {
        self.request_callback.replace(None);
        self.response_callback.replace(None);
        if let Some(stream) = self.stream() {
            stream.cancel(ERR_ABORTED);
            debug_assert!(self.stream().is_none(), "a cancelled stream closed");
        }
    }

    /// InitializeStreamHelper: this becomes the stream's delegate.
    fn initialize_stream_helper(&self) {
        let delegate: Weak<dyn SpdyStreamDelegate> = self.weak_self.clone();
        self.open_stream().set_delegate(delegate);
    }

    /// ResetStream: the task a failed body read posts.
    fn reset_stream(&self, error: NetError) {
        let stream_id = self.open_stream().stream_id();
        self.session().reset_stream(stream_id, error, "");
    }

    /// HasUploadData: whether the request has a body to send; the request is held.
    fn has_upload_data(&self) -> bool {
        let request_info = self.request_info.borrow();
        let request_info = request_info.as_ref().expect("the request is held");
        request_info
            .upload_data_stream
            .as_ref()
            .is_some_and(|upload| {
                let upload = upload.borrow();
                upload.size() > 0 || upload.is_chunked()
            })
    }

    /// OnStreamCreated: InitializeStream's request completed.
    fn on_stream_created(&self, callback: CompletionOnceCallback, rv: NetError) {
        if rv == OK {
            self.stream.replace(self.stream_request.release_stream());
            self.initialize_stream_helper();
        }
        callback(rv);
    }

    /// ReadAndSendRequestBodyData: reads the rest of the body into the next DATA frame, or reports the request
    /// sent once the body is read whole. The request has a body.
    fn read_and_send_request_body_data(&self) {
        assert!(self.has_upload_data());
        self.upload_stream_in_progress.set(true);
        assert_eq!(self.request_body_buf_size.get(), 0);
        let upload = self
            .request_info
            .borrow()
            .as_ref()
            .and_then(|request_info| request_info.upload_data_stream.clone())
            .expect("the request has a body");
        if upload.borrow().is_eof() {
            self.maybe_post_request_callback(OK);
            // The request is let go so that this stream may outlive its owner.
            self.upload_stream_in_progress.set(false);
            if self.response_headers_complete.get() {
                self.request_info.replace(None);
            }
            return;
        }
        let request_body_buf = self
            .request_body_buf
            .borrow()
            .clone()
            .expect("a request with a body has its buffer");
        let rv = upload
            .borrow_mut()
            .read(&request_body_buf, request_body_buf.size());
        if rv != ERR_IO_PENDING {
            self.on_request_body_read_completed(rv);
        }
    }

    /// SendEmptyBody: an empty DATA frame that ends the stream, which a greased frame may precede. The request has
    /// no body, and the session ends streams with a DATA frame.
    fn send_empty_body(&self) {
        assert!(!self.has_upload_data());
        assert!(self.session().end_stream_with_data_frame());
        let buffer = IoBuffer::new(0);
        self.open_stream()
            .send_data(&buffer, 0, SpdySendStatus::NoMoreDataToSend);
    }

    /// OnRequestBodyReadCompleted: a body read's result, the bytes to send in the next DATA frame or an error,
    /// on which the stream is reset from a posted task. Only the final frame may be empty.
    pub fn on_request_body_read_completed(&self, status: NetError) {
        if status < 0 {
            debug_assert_ne!(ERR_IO_PENDING, status);
            let weak = self.weak_factory.get_weak_ptr();
            self.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(stream) = weak.get() {
                        stream.reset_stream(status);
                    }
                }),
            );
            return;
        }
        self.request_body_buf_size.set(status as usize);
        let eof = self
            .request_info
            .borrow()
            .as_ref()
            .and_then(|request_info| request_info.upload_data_stream.clone())
            .expect("the request has a body")
            .borrow()
            .is_eof();
        if !eof {
            assert!(self.request_body_buf_size.get() > 0);
        }
        let request_body_buf = self
            .request_body_buf
            .borrow()
            .clone()
            .expect("a request with a body has its buffer");
        self.open_stream().send_data(
            &request_body_buf,
            self.request_body_buf_size.get(),
            if eof {
                SpdySendStatus::NoMoreDataToSend
            } else {
                SpdySendStatus::MoreDataToSend
            },
        );
    }

    /// MaybeScheduleBufferedReadCallback: a read waiting for data is completed from a task, at once when the data
    /// fills its buffer, else after 1 ms, so data arriving close together is handed over at once.
    fn maybe_schedule_buffered_read_callback(&self) {
        debug_assert!(!self.stream_closed.get());
        let Some(user_buffer_len) = self.user_buffer.borrow().as_ref().map(|(_, len)| *len) else {
            return;
        };
        let weak = self.weak_factory.get_weak_ptr();
        let task = Box::new(move || {
            if let Some(stream) = weak.get() {
                stream.do_buffered_read_callback();
            }
        });
        let delay = if self.response_body_queue.borrow().get_total_size() >= user_buffer_len {
            TimeDelta::default()
        } else {
            TimeDelta::from_milliseconds(1)
        };
        self.buffered_read_timer.start(from_here!(), delay, task);
    }

    /// DoBufferedReadCallback: completes a read waiting for data with what is queued, or with the stream's close
    /// status once it closed.
    fn do_buffered_read_callback(&self) {
        self.buffered_read_timer.stop();
        // A cancelled or failed stream's read completes with its error.
        if self.stream_closed.get() && self.closed_stream_status.get() != OK {
            if self.response_callback.borrow().is_some() {
                self.do_response_callback(self.closed_stream_status.get());
            }
            return;
        }
        let Some((user_buffer, user_buffer_len)) = self.user_buffer.borrow().clone() else {
            return;
        };
        if !self.response_body_queue.borrow().is_empty() {
            // Dequeueing runs consume callbacks, which may tear the session down and destroy this stream.
            let this = self.weak_factory.get_weak_ptr();
            let rv = self
                .response_body_queue
                .borrow_mut()
                .dequeue(&mut user_buffer.span_mut()[..user_buffer_len]);
            if this.get().is_none() {
                return;
            }
            self.user_buffer.replace(None);
            if self.response_callback.borrow().is_some() {
                self.do_response_callback(rv as NetError);
            }
            return;
        }
        if self.stream_closed.get() && self.response_callback.borrow().is_some() {
            self.do_response_callback(self.closed_stream_status.get());
        }
    }

    /// DoRequestCallback: runs the request's callback, which may close or destroy this stream.
    fn do_request_callback(&self, rv: NetError) {
        assert_ne!(rv, ERR_IO_PENDING);
        let callback = self
            .request_callback
            .take()
            .expect("a pending request holds its callback");
        callback(rv);
    }

    /// MaybeDoRequestCallback.
    fn maybe_do_request_callback(&self, rv: NetError) {
        assert_ne!(ERR_IO_PENDING, rv);
        let callback = self.request_callback.take();
        if let Some(callback) = callback {
            callback(rv);
        }
    }

    /// MaybePostRequestCallback: the request's callback runs from a task, since it may destroy the stream, which
    /// the SpdyStream that called here does not allow.
    fn maybe_post_request_callback(&self, rv: NetError) {
        assert_ne!(ERR_IO_PENDING, rv);
        if self.request_callback.borrow().is_none() {
            return;
        }
        let weak = self.weak_factory.get_weak_ptr();
        self.task_runner.post_task(
            from_here!(),
            Box::new(move || {
                if let Some(stream) = weak.get() {
                    stream.maybe_do_request_callback(rv);
                }
            }),
        );
    }

    /// DoResponseCallback: runs the response's callback, which may close or destroy this stream.
    fn do_response_callback(&self, rv: NetError) {
        assert_ne!(rv, ERR_IO_PENDING);
        let callback = self
            .response_callback
            .take()
            .expect("a pending read holds its callback");
        callback(rv);
    }
}

impl HttpStream for SpdyHttpStream {
    fn register_request(&self, request_info: Rc<HttpRequestInfo>) {
        self.request_info.replace(Some(request_info));
    }

    fn initialize_stream(
        &self,
        can_send_early: bool,
        priority: RequestPriority,
        callback: CompletionOnceCallback,
    ) -> NetError {
        debug_assert!(self.stream().is_none());
        let url = self
            .request_info
            .borrow()
            .as_ref()
            .expect("a request is registered")
            .url
            .clone();
        if self.spdy_session.get().is_none() {
            return ERR_CONNECTION_CLOSED;
        }
        self.priority.set(priority);
        let weak = self.weak_factory.get_weak_ptr();
        let rv = self.stream_request.start_request(
            SpdyStreamType::RequestResponse,
            &self.spdy_session,
            &url,
            can_send_early,
            priority,
            Box::new(move |rv| {
                if let Some(stream) = weak.get() {
                    stream.on_stream_created(callback, rv);
                }
            }),
            false,
            TimeDelta::default(),
        );
        if rv == OK {
            self.stream.replace(self.stream_request.release_stream());
            self.initialize_stream_helper();
        }
        rv
    }

    fn send_request(
        &self,
        request_headers: &HttpRequestHeaders,
        response: Rc<RefCell<HttpResponseInfo>>,
        callback: CompletionOnceCallback,
    ) -> NetError {
        if self.stream_closed.get() {
            return self.closed_stream_status.get();
        }
        let request_time = self.task_runner.now();
        let stream = self.open_stream();
        stream.set_request_time(request_time);
        debug_assert!(
            self.response_info.borrow().is_none(),
            "a request is sent once"
        );

        assert!(self.request_body_buf.borrow().is_none());
        if self.has_upload_data() {
            self.request_body_buf
                .replace(Some(IoBuffer::new(REQUEST_BODY_BUFFER_SIZE)));
            self.request_body_buf_size.set(0);
        }

        self.response_info.replace(Some(response.clone()));

        // The peer's address and port go into the response.
        match stream.get_peer_address() {
            Ok(address) => response.borrow_mut().remote_endpoint = address,
            Err(error) => return error,
        }

        let mut headers = HttpHeaderBlock::new();
        {
            let request_info = self.request_info.borrow();
            let request_info = request_info.as_ref().expect("a request is registered");
            create_spdy_headers_from_http_request(
                request_info,
                Some(self.priority.get()),
                request_headers,
                &mut headers,
            );
        }

        let will_send_data = self.has_upload_data() || self.session().end_stream_with_data_frame();
        let result = stream.send_request_headers(
            headers,
            if will_send_data {
                SpdySendStatus::MoreDataToSend
            } else {
                SpdySendStatus::NoMoreDataToSend
            },
        );

        if result == ERR_IO_PENDING {
            assert!(self.request_callback.borrow().is_none());
            self.request_callback.replace(Some(callback));
        }
        result
    }

    fn read_response_headers(&self, callback: CompletionOnceCallback) -> NetError {
        if self.stream_closed.get() {
            return self.closed_stream_status.get();
        }
        let stream = self.open_stream();
        if self.response_headers_complete.get() {
            assert!(!stream.is_idle());
            return OK;
        }
        assert!(self.response_callback.borrow().is_none());
        self.response_callback.replace(Some(callback));
        ERR_IO_PENDING
    }

    fn read_response_body(
        &self,
        buf: &IoBuffer,
        buf_len: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        if let Some(stream) = self.stream() {
            assert!(!stream.is_idle());
        }
        assert!(buf_len > 0 && buf_len <= buf.size());

        // Data that arrived already completes the read at once.
        if !self.response_body_queue.borrow().is_empty() {
            // Dequeueing runs consume callbacks, which may tear the session down and destroy this stream.
            let this = self.weak_factory.get_weak_ptr();
            let rv = self
                .response_body_queue
                .borrow_mut()
                .dequeue(&mut buf.span_mut()[..buf_len]);
            if this.get().is_none() {
                return ERR_CONNECTION_CLOSED;
            }
            return rv as NetError;
        } else if self.stream_closed.get() {
            return self.closed_stream_status.get();
        }

        assert!(self.response_callback.borrow().is_none());
        assert!(self.user_buffer.borrow().is_none());
        self.response_callback.replace(Some(callback));
        self.user_buffer.replace(Some((buf.clone(), buf_len)));
        ERR_IO_PENDING
    }

    /// Close: `not_reusable` means nothing for a stream of a multiplexed session.
    fn close(&self, _not_reusable: bool) {
        self.cancel();
        debug_assert!(self.stream().is_none());
    }

    fn is_response_body_complete(&self) -> bool {
        self.stream_closed.get()
    }

    /// IsConnectionReused: whether the session had received a frame, or its socket was idle, when this stream was
    /// made.
    fn is_connection_reused(&self) -> bool {
        self.is_reused
    }

    fn set_connection_reused(&self) {
        self.multiplexed.set_connection_reused();
    }

    fn can_reuse_connection(&self) -> bool {
        self.multiplexed.can_reuse_connection()
    }

    /// GetTotalReceivedBytes: the stream's DATA and HEADERS frames, headers included.
    fn get_total_received_bytes(&self) -> u64 {
        if self.stream_closed.get() {
            return self.closed_stream_received_bytes.get();
        }
        self.stream()
            .map_or(0, |stream| stream.raw_received_bytes())
    }

    /// GetTotalSentBytes: the stream's frames, headers included; a PING or another frame of no stream is not
    /// counted.
    fn get_total_sent_bytes(&self) -> u64 {
        if self.stream_closed.get() {
            return self.closed_stream_sent_bytes.get();
        }
        self.stream().map_or(0, |stream| stream.raw_sent_bytes())
    }

    /// GetLoadTimingInfo: false until the stream has an id, since only then is its reuse known; once the request
    /// waited for the handshake's confirmation, ssl_end and connect_end move to its end.
    fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        if self.stream_closed.get() {
            if !self.closed_stream_has_load_timing_info.get() {
                return false;
            }
            *load_timing_info = self.closed_stream_load_timing_info.get();
        } else {
            let Some(stream) = self.stream() else {
                return false;
            };
            if stream.stream_id() == 0 || !stream.get_load_timing_info(load_timing_info) {
                return false;
            }
        }
        let confirm_handshake_end = self.stream_request.confirm_handshake_end();
        if !load_timing_info.connect_timing.ssl_end.is_null() && !confirm_handshake_end.is_null() {
            load_timing_info.connect_timing.ssl_end = confirm_handshake_end;
            load_timing_info.connect_timing.connect_end = confirm_handshake_end;
        }
        true
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        self.multiplexed.get_ssl_info()
    }

    /// GetRemoteEndpoint: the session's peer. Under kDrainSpdySessionSynchronouslyOnRemoteEndpointDisconnect,
    /// disabled by default, MultiplexedHttpStream's would answer and drain a disconnected session; that arm is
    /// not ported.
    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        match self.spdy_session.get() {
            Some(session) => session.get_peer_address(),
            None => Err(ERR_SOCKET_NOT_CONNECTED),
        }
    }

    fn set_priority(&self, priority: RequestPriority) {
        self.priority.set(priority);
        if let Some(stream) = self.stream() {
            stream.set_priority(priority);
        }
    }

    fn renew_stream_for_auth(&self) -> Option<Rc<dyn HttpStream>> {
        self.multiplexed.renew_stream_for_auth()
    }

    /// SetHTTP11Required: the session closes with ERR_HTTP_1_1_REQUIRED, sending a GOAWAY.
    fn set_http11_required(&self) {
        if let Some(session) = self.spdy_session.get() {
            session.close_session_on_error(
                ERR_HTTP_1_1_REQUIRED,
                HTTP11_REQUIRED_ERROR_MESSAGE,
                true,
            );
        }
    }

    /// ~SpdyHttpStream: an open stream loses its delegate and is cancelled, the stream request is cancelled, and
    /// no task or callback reaches this stream after.
    fn destroy(&self) {
        assert!(!self.destroyed.get(), "a stream is destroyed once");
        self.destroyed.set(true);
        if let Some(stream) = self.stream() {
            stream.detach_delegate();
            debug_assert!(self.stream().is_none(), "the detached stream was deleted");
        }
        self.weak_factory.invalidate_weak_ptrs();
        self.buffered_read_timer.stop();
        self.stream_request.cancel_request();
    }
}

impl SpdyStreamDelegate for SpdyHttpStream {
    /// OnHeadersSent: the body follows the headers; with none, an empty DATA frame ends the stream where the
    /// session ends streams so, else the request is sent.
    fn on_headers_sent(&self) {
        if self.has_upload_data() {
            self.read_and_send_request_body_data();
        } else if self.session().end_stream_with_data_frame() {
            self.send_empty_body();
        } else {
            self.maybe_post_request_callback(OK);
        }
    }

    fn on_early_hints_received(&self, headers: &HttpHeaderBlock) {
        debug_assert!(!self.response_headers_complete.get());
        let response_info = self
            .response_info
            .borrow()
            .clone()
            .expect("a response arrives for a sent request");
        debug_assert_eq!(
            self.open_stream().stream_type(),
            SpdyStreamType::RequestResponse
        );
        let rv = spdy_headers_to_http_response(headers, &mut response_info.borrow_mut());
        assert_ne!(rv, ERR_INCOMPLETE_HTTP2_HEADERS);
        if self.response_callback.borrow().is_some() {
            self.do_response_callback(OK);
        }
    }

    fn on_headers_received(&self, response_headers: &HttpHeaderBlock) {
        debug_assert!(!self.response_headers_complete.get());
        let response_info = self
            .response_info
            .borrow()
            .clone()
            .expect("a response arrives for a sent request");
        self.response_headers_complete.set(true);

        let rv = spdy_headers_to_http_response(response_headers, &mut response_info.borrow_mut());
        debug_assert_ne!(rv, ERR_INCOMPLETE_HTTP2_HEADERS);

        if rv == ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION
            || rv == ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION
        {
            // The cancel runs OnClose, which may run callbacks that destroy this stream.
            self.open_stream().cancel(rv);
            return;
        }

        let stream = self.open_stream();
        {
            let mut response = response_info.borrow_mut();
            response.response_time = stream.response_time();
            response.original_response_time = response.response_time;
            // The SSL info goes into the response where the transaction puts it, not here.
            assert_eq!(stream.get_negotiated_protocol(), Some(NextProto::Http2));
            response.was_alpn_negotiated = true;
            response.request_time = stream.get_request_time();
            response.connection_info = HttpConnectionInfo::Http2;
            response.alpn_negotiated_protocol =
                http_connection_info_to_string(response.connection_info).to_string();
        }

        // The request is let go so that this stream may outlive its owner.
        if !self.upload_stream_in_progress.get() {
            self.request_info.replace(None);
        }

        if self.response_callback.borrow().is_some() {
            self.do_response_callback(OK);
        }
    }

    /// OnDataReceived: data may arrive before the caller reads, so it is queued.
    fn on_data_received(&self, buffer: Option<SpdyBuffer>) {
        debug_assert!(self.response_headers_complete.get());
        debug_assert!(self.stream().is_some_and(|stream| !stream.is_closed()));
        if let Some(buffer) = buffer {
            self.response_body_queue.borrow_mut().enqueue(buffer);
            self.maybe_schedule_buffered_read_callback();
        }
    }

    /// OnDataSent: the next DATA frame of the body, or, once the empty frame that ends the stream was sent, the
    /// request is sent.
    fn on_data_sent(&self) {
        if self.request_info.borrow().is_some() && self.has_upload_data() {
            self.request_body_buf_size.set(0);
            self.read_and_send_request_body_data();
        } else {
            assert!(self.session().end_stream_with_data_frame());
            self.maybe_post_request_callback(OK);
        }
    }

    /// OnTrailers: the trailers are dropped, as Chrome's are.
    fn on_trailers(&self, _trailers: &HttpHeaderBlock) {}

    /// OnClose: the stream's last state is kept for the caller, then the pending callbacks run with `status`.
    fn on_close(&self, status: NetError) {
        let stream = self.open_stream();

        // A body read in progress is abandoned.
        let upload = self
            .request_info
            .borrow()
            .as_ref()
            .and_then(|request_info| request_info.upload_data_stream.clone());
        if let Some(upload) = upload {
            upload.borrow_mut().reset();
        }

        self.stream_closed.set(true);
        self.closed_stream_status.set(status);
        let mut load_timing_info = LoadTimingInfo::default();
        self.closed_stream_has_load_timing_info
            .set(stream.get_load_timing_info(&mut load_timing_info));
        self.closed_stream_load_timing_info.set(load_timing_info);
        self.closed_stream_received_bytes
            .set(stream.raw_received_bytes());
        self.closed_stream_sent_bytes.set(stream.raw_sent_bytes());
        self.stream.replace(WeakPtr::null());

        // A callback may destroy this stream.
        let this = self.weak_factory.get_weak_ptr();
        if self.request_callback.borrow().is_some() {
            self.do_request_callback(status);
            if this.get().is_none() {
                return;
            }
        }
        if status == OK {
            // A read waiting for data completes now.
            self.do_buffered_read_callback();
            if this.get().is_none() {
                return;
            }
        }
        if self.response_callback.borrow().is_some() {
            self.do_response_callback(status);
        }
    }

    fn can_grease_frame_type(&self) -> bool {
        true
    }
}

impl Drop for SpdyHttpStream {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            debug_assert!(
                self.destroyed.get(),
                "a stream is destroyed by its owner before it is dropped"
            );
        }
    }
}
