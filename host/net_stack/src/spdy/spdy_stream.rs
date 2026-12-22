//! Chromium net/spdy/spdy_stream.cc at 159.0.8154.112: one HTTP/2 stream of a SpdySession, its state, its send and
//! receive windows, and its delegate. The session owns it in an Rc; it reaches the session through a WeakPtr, and
//! its delegate through a Weak, since the delegate's owner detaches it before letting it go.
//!
//! Not ported: the NetLog (LogStreamError, GetInfoAsValue), the Net.SpdyResponseCode histogram, the traffic
//! annotation and the delegate's source_dependency, which only the NetLog reads.
//!
//! Also not ported: GetLocalAddress and WasEverUsed, which only SpdyProxyClientSocket reads and which land with it,
//! and GetSSLInfo, which nothing in net/spdy calls.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::spdy_buffer::{ConsumeSource, SpdyBuffer};
use super::spdy_buffer_producer::{SimpleBufferProducer, SpdyBufferProducer};
use super::spdy_session::{MAX_SPDY_FRAME_CHUNK_SIZE, SpdySession};
use super::spdy_write_queue::SpdyWriteQueueStream;
use crate::base::io_buffer::{DrainableIoBuffer, IoBuffer};
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::string_number_conversions::string_to_int;
use crate::base::time::{Time, TimeTicks};
use crate::base::weak_ptr::{WeakPtr, WeakPtrFactory};
use crate::http::http_status_code::{HTTP_EARLY_HINTS, HTTP_SWITCHING_PROTOCOLS};
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_protocol::{
    CONTROL_FLAG_FIN, CONTROL_FLAG_NONE, DATA_FLAG_FIN, DATA_FLAG_NONE, DATA_FRAME_MINIMUM_SIZE,
    HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT, HTTP2_STATUS_HEADER, SpdyFrameType, SpdySerializedFrame,
    SpdyStreamId,
};
use crate::ssl::ssl_config::NextProto;
use crate::url::gurl::Gurl;

/// SpdyStreamType.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpdyStreamType {
    /// Sends and receives data in any order.
    Bidirectional,
    /// The request is sent before the response is received.
    RequestResponse,
}

/// SpdySendStatus: whether the data being sent is the stream's last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpdySendStatus {
    MoreDataToSend,
    NoMoreDataToSend,
}

/// SpdyStream::Delegate: what the stream tells its user. A method may re-enter the stream or its session.
pub trait SpdyStreamDelegate {
    /// The request headers were written.
    fn on_headers_sent(&self);
    /// A 103 Early Hints response's headers.
    fn on_early_hints_received(&self, headers: &HttpHeaderBlock);
    /// The response headers, once.
    fn on_headers_received(&self, response_headers: &HttpHeaderBlock);
    /// Response data, or None at its end; for a request-response stream the stream may close right after.
    fn on_data_received(&self, buffer: Option<SpdyBuffer>);
    /// A data frame was written.
    fn on_data_sent(&self);
    fn on_trailers(&self, trailers: &HttpHeaderBlock);
    /// The stream closed with `status`, and the delegate is detached.
    fn on_close(&self, status: NetError);
    /// Whether a greased frame may follow this stream's data.
    fn can_grease_frame_type(&self) -> bool;
}

/// ShouldRequeueStream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShouldRequeueStream {
    Requeue,
    DoNotRequeue,
}

/// State: RFC 9113 §5.1 Stream States, as far as this end tracks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    Open,
    HalfClosedLocal,
    HalfClosedRemote,
    ReservedRemote,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResponseState {
    ReadyForHeaders,
    ReadyForDataOrTrailers,
    TrailersReceived,
}

/// SpdyStream::HeadersBufferProducer: the HEADERS frame is made when it is written, so its stream id and HPACK
/// state are the write's.
struct HeadersBufferProducer {
    stream: WeakPtr<SpdyStream>,
}

impl SpdyBufferProducer for HeadersBufferProducer {
    fn produce_buffer(self: Box<Self>) -> SpdyBuffer {
        let stream = self
            .stream
            .get()
            .expect("a stream outlives its queued HEADERS");
        debug_assert!(stream.stream_id() > 0, "a HEADERS frame has a stream id");
        SpdyBuffer::from_frame(stream.produce_headers_frame())
    }
}

pub struct SpdyStream {
    weak_ptr_factory: WeakPtrFactory<SpdyStream>,
    stream_type: SpdyStreamType,
    stream_id: Cell<SpdyStreamId>,
    url: Gurl,
    priority: Cell<RequestPriority>,
    send_stalled_by_flow_control: Cell<bool>,
    send_window_size: Cell<i32>,
    max_recv_window_size: i32,
    recv_window_size: Cell<i32>,
    unacked_recv_window_bytes: Cell<i32>,
    last_recv_window_update: Cell<TimeTicks>,
    session: WeakPtr<SpdySession>,
    delegate: RefCell<Option<Weak<dyn SpdyStreamDelegate>>>,
    request_headers_valid: Cell<bool>,
    request_headers: RefCell<HttpHeaderBlock>,
    pending_send_data: RefCell<Option<DrainableIoBuffer>>,
    pending_send_status: Cell<SpdySendStatus>,
    request_time: Cell<Time>,
    response_headers: RefCell<HttpHeaderBlock>,
    response_state: Cell<ResponseState>,
    response_time: Cell<Time>,
    io_state: Cell<State>,
    send_time: Cell<TimeTicks>,
    recv_first_byte_time: Cell<TimeTicks>,
    recv_last_byte_time: Cell<TimeTicks>,
    recv_first_byte_time_for_non_informational_response: Cell<TimeTicks>,
    first_early_hints_time: Cell<TimeTicks>,
    raw_received_bytes: Cell<u64>,
    raw_sent_bytes: Cell<u64>,
    recv_bytes: Cell<i32>,
    /// Set while a write's delegate call runs, which must not delete the stream.
    write_handler_guard: Cell<bool>,
    detect_broken_connection: bool,
    /// Set by destroy, where Chrome's destructor runs.
    destroyed: Cell<bool>,
}

impl SpdyStream {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        stream_type: SpdyStreamType,
        session: WeakPtr<SpdySession>,
        url: Gurl,
        priority: RequestPriority,
        initial_send_window_size: i32,
        max_recv_window_size: i32,
        detect_broken_connection: bool,
        now: Time,
        now_ticks: TimeTicks,
    ) -> Rc<Self> {
        Rc::new_cyclic(|weak| Self {
            weak_ptr_factory: WeakPtrFactory::new(weak.clone()),
            stream_type,
            stream_id: Cell::new(0),
            url,
            priority: Cell::new(priority),
            send_stalled_by_flow_control: Cell::new(false),
            send_window_size: Cell::new(initial_send_window_size),
            max_recv_window_size,
            recv_window_size: Cell::new(max_recv_window_size),
            unacked_recv_window_bytes: Cell::new(0),
            last_recv_window_update: Cell::new(now_ticks),
            session,
            delegate: RefCell::new(None),
            request_headers_valid: Cell::new(false),
            request_headers: RefCell::new(HttpHeaderBlock::new()),
            pending_send_data: RefCell::new(None),
            pending_send_status: Cell::new(SpdySendStatus::MoreDataToSend),
            request_time: Cell::new(now),
            response_headers: RefCell::new(HttpHeaderBlock::new()),
            response_state: Cell::new(ResponseState::ReadyForHeaders),
            response_time: Cell::new(Time::UNIX_EPOCH),
            io_state: Cell::new(State::Idle),
            send_time: Cell::new(TimeTicks::default()),
            recv_first_byte_time: Cell::new(TimeTicks::default()),
            recv_last_byte_time: Cell::new(TimeTicks::default()),
            recv_first_byte_time_for_non_informational_response: Cell::new(TimeTicks::default()),
            first_early_hints_time: Cell::new(TimeTicks::default()),
            raw_received_bytes: Cell::new(0),
            raw_sent_bytes: Cell::new(0),
            recv_bytes: Cell::new(0),
            write_handler_guard: Cell::new(false),
            detect_broken_connection,
            destroyed: Cell::new(false),
        })
    }

    /// ~SpdyStream, run by the session where Chrome deletes the stream: its WeakPtrs stop resolving.
    pub fn destroy(&self) {
        assert!(
            !self.write_handler_guard.get(),
            "a stream is not deleted from its own write handler"
        );
        assert!(!self.destroyed.get(), "a stream is destroyed once");
        self.destroyed.set(true);
        self.weak_ptr_factory.invalidate_weak_ptrs();
    }

    fn session(&self) -> Rc<SpdySession> {
        self.session.get().expect("a stream's session outlives it")
    }

    fn delegate(&self) -> Option<Rc<dyn SpdyStreamDelegate>> {
        self.delegate.borrow().as_ref().map(|d| {
            d.upgrade()
                .expect("a delegate is detached before it is dropped")
        })
    }

    /// SetDelegate: the stream has none, and has not been opened.
    pub fn set_delegate(&self, delegate: Weak<dyn SpdyStreamDelegate>) {
        assert!(
            self.delegate.borrow().is_none(),
            "a stream has one delegate"
        );
        self.delegate.replace(Some(delegate));
        assert!(matches!(
            self.io_state.get(),
            State::Idle | State::ReservedRemote
        ));
    }

    /// DetachDelegate: the delegate is going away; the stream is cancelled.
    pub fn detach_delegate(&self) {
        debug_assert!(!self.is_closed(), "a closed stream has no delegate");
        self.delegate.replace(None);
        self.cancel(ERR_ABORTED);
    }

    pub fn response_time(&self) -> Time {
        self.response_time.get()
    }

    pub fn stream_type(&self) -> SpdyStreamType {
        self.stream_type
    }

    /// The stream's id, 0 until its HEADERS is written and again once it closes.
    pub fn stream_id(&self) -> SpdyStreamId {
        self.stream_id.get()
    }

    pub fn priority(&self) -> RequestPriority {
        self.priority.get()
    }

    pub fn set_stream_id(&self, stream_id: SpdyStreamId) {
        self.stream_id.set(stream_id);
    }

    pub fn url(&self) -> &Gurl {
        &self.url
    }

    pub fn set_priority(&self, priority: RequestPriority) {
        if self.priority.get() == priority {
            return;
        }
        self.session()
            .update_stream_priority(self, self.priority.get(), priority);
        self.priority.set(priority);
    }

    pub fn send_window_size(&self) -> i32 {
        self.send_window_size.get()
    }

    pub fn recv_window_size(&self) -> i32 {
        self.recv_window_size.get()
    }

    pub fn send_stalled_by_flow_control(&self) -> bool {
        self.send_stalled_by_flow_control.get()
    }

    pub fn set_send_stalled_by_flow_control(&self, stalled: bool) {
        self.send_stalled_by_flow_control.set(stalled);
    }

    /// AdjustSendWindowSize: false when `delta_window_size` would overflow the window, which is then unchanged.
    #[must_use]
    pub fn adjust_send_window_size(&self, delta_window_size: i32) -> bool {
        if self.is_closed() {
            return true;
        }
        let send_window_size = self.send_window_size.get();
        if delta_window_size > 0 {
            if send_window_size > i32::MAX - delta_window_size {
                return false;
            }
        } else {
            debug_assert!(
                i32::MIN - delta_window_size <= send_window_size,
                "a window of {send_window_size} shrinks by {delta_window_size}"
            );
        }
        self.send_window_size
            .set(send_window_size + delta_window_size);
        self.possibly_resume_if_send_stalled();
        true
    }

    /// OnWriteBufferConsumed: a discarded DATA frame's payload returns to the window.
    pub fn on_write_buffer_consumed(
        &self,
        frame_payload_size: usize,
        consume_size: usize,
        consume_source: ConsumeSource,
    ) {
        if consume_source == ConsumeSource::Discard {
            let remaining_payload_bytes = consume_size.min(frame_payload_size);
            debug_assert!(remaining_payload_bytes > 0);
            self.increase_send_window_size(
                i32::try_from(remaining_payload_bytes).expect("a frame's payload fits a window"),
            );
        }
    }

    /// IncreaseSendWindowSize: a WINDOW_UPDATE's delta; an overflow resets the stream.
    pub fn increase_send_window_size(&self, delta_window_size: i32) {
        debug_assert!(delta_window_size >= 1);
        // A discarded write refunds a stream the session has already removed.
        if !self.session().is_stream_active(self.stream_id()) {
            return;
        }
        if !self.adjust_send_window_size(delta_window_size) {
            let desc = format!(
                "Received WINDOW_UPDATE [delta: {delta_window_size}] for stream {} overflows \
                 send_window_size_ [current: {}]",
                self.stream_id(),
                self.send_window_size.get()
            );
            self.session()
                .reset_stream(self.stream_id(), ERR_HTTP2_FLOW_CONTROL_ERROR, &desc);
        }
    }

    pub fn decrease_send_window_size(&self, delta_window_size: i32) {
        if self.is_closed() {
            return;
        }
        debug_assert!(delta_window_size >= 1);
        debug_assert!(delta_window_size <= MAX_SPDY_FRAME_CHUNK_SIZE);
        debug_assert!(self.send_window_size.get() >= delta_window_size);
        self.send_window_size
            .set(self.send_window_size.get() - delta_window_size);
    }

    /// OnReadBufferConsumed: bytes the delegate read return to the receive window.
    pub fn on_read_buffer_consumed(&self, consume_size: usize, _consume_source: ConsumeSource) {
        debug_assert!(consume_size >= 1);
        self.increase_recv_window_size(
            i32::try_from(consume_size).expect("a consume fits a window"),
        );
    }

    /// IncreaseRecvWindowSize: a WINDOW_UPDATE goes out once the unacknowledged bytes pass half the window or the
    /// session's buffering time has passed since the last one.
    pub fn increase_recv_window_size(&self, delta_window_size: i32) {
        let session = self.session();
        // A stream that is closing may have its data's buffers consumed after it left the session.
        if !session.is_stream_active(self.stream_id()) {
            return;
        }
        let unacked = self.unacked_recv_window_bytes.get();
        let recv_window_size = self.recv_window_size.get();
        debug_assert!(unacked >= 0);
        debug_assert!(recv_window_size >= unacked);
        debug_assert!(delta_window_size >= 1);
        debug_assert!(delta_window_size <= i32::MAX - recv_window_size);
        self.recv_window_size
            .set(recv_window_size + delta_window_size);
        let unacked = unacked + delta_window_size;
        self.unacked_recv_window_bytes.set(unacked);
        let now = session.now_ticks();
        let elapsed = now - self.last_recv_window_update.get();
        if unacked > self.max_recv_window_size / 2
            || elapsed >= session.time_to_buffer_small_window_updates()
        {
            self.last_recv_window_update.set(now);
            let weak_this = self.get_weak_ptr();
            session.send_stream_window_update(
                self.stream_id(),
                u32::try_from(unacked).expect("unacknowledged bytes are positive"),
            );
            if weak_this.get().is_none() {
                return;
            }
            self.unacked_recv_window_bytes.set(0);
        }
    }

    /// DecreaseRecvWindowSize: received bytes beyond the window reset the stream.
    pub fn decrease_recv_window_size(&self, delta_window_size: i32) {
        let session = self.session();
        debug_assert!(session.is_stream_active(self.stream_id()));
        debug_assert!(delta_window_size >= 1);
        let receiving = self.recv_window_size.get() - self.unacked_recv_window_bytes.get();
        if delta_window_size > receiving {
            session.reset_stream(
                self.stream_id(),
                ERR_HTTP2_FLOW_CONTROL_ERROR,
                &format!(
                    "delta_window_size is {delta_window_size} in DecreaseRecvWindowSize, which is \
                     larger than the receive window size of {}",
                    self.recv_window_size.get()
                ),
            );
            return;
        }
        self.recv_window_size
            .set(self.recv_window_size.get() - delta_window_size);
    }

    pub fn get_request_time(&self) -> Time {
        self.request_time.get()
    }

    pub fn set_request_time(&self, t: Time) {
        self.request_time.set(t);
    }

    /// OnHeadersReceived: a header block for this stream, whose first non-informational one is the response.
    pub fn on_headers_received(
        &self,
        response_headers: &HttpHeaderBlock,
        response_time: Time,
        recv_first_byte_time: TimeTicks,
    ) {
        match self.response_state.get() {
            ResponseState::ReadyForHeaders => {
                debug_assert!(self.response_headers.borrow().is_empty());
                let Some((_, status)) = response_headers.find(HTTP2_STATUS_HEADER) else {
                    self.session().reset_stream(
                        self.stream_id(),
                        ERR_HTTP2_PROTOCOL_ERROR,
                        "Response headers do not include :status.",
                    );
                    return;
                };
                let (status, valid) = string_to_int(&String::from_utf8_lossy(status));
                if !valid {
                    self.session().reset_stream(
                        self.stream_id(),
                        ERR_HTTP2_PROTOCOL_ERROR,
                        "Cannot parse :status.",
                    );
                    return;
                }
                if self.recv_first_byte_time.get().is_null() {
                    self.recv_first_byte_time.set(recv_first_byte_time);
                }
                if status / 100 != 1 {
                    debug_assert!(
                        self.recv_first_byte_time_for_non_informational_response
                            .get()
                            .is_null()
                    );
                    self.recv_first_byte_time_for_non_informational_response
                        .set(recv_first_byte_time);
                }
                // A 1xx other than 101 Switching Protocols is informational: more headers follow.
                if status / 100 == 1 && status != HTTP_SWITCHING_PROTOCOLS {
                    if status == HTTP_EARLY_HINTS {
                        self.on_early_hints_received(response_headers, recv_first_byte_time);
                    }
                    return;
                }
                self.response_state
                    .set(ResponseState::ReadyForDataOrTrailers);
                // Both stream types send their request before a response may arrive.
                if self.io_state.get() == State::Idle {
                    self.session().reset_stream(
                        self.stream_id(),
                        ERR_HTTP2_PROTOCOL_ERROR,
                        "Response received before request sent.",
                    );
                    return;
                }
                self.response_time.set(response_time);
                self.save_response_headers(response_headers);
            }
            ResponseState::ReadyForDataOrTrailers => {
                self.response_state.set(ResponseState::TrailersReceived);
                self.delegate()
                    .expect("an open stream has a delegate")
                    .on_trailers(response_headers);
            }
            ResponseState::TrailersReceived => {
                self.session().reset_stream(
                    self.stream_id(),
                    ERR_HTTP2_PROTOCOL_ERROR,
                    "Header block received after trailers.",
                );
            }
        }
    }

    /// OnDataReceived: a DATA frame's payload, or None for the end of the peer's data.
    pub fn on_data_received(&self, buffer: Option<SpdyBuffer>) {
        let session = self.session();
        debug_assert!(session.is_stream_active(self.stream_id()));
        if self.response_state.get() == ResponseState::ReadyForHeaders {
            session.reset_stream(
                self.stream_id(),
                ERR_HTTP2_PROTOCOL_ERROR,
                "DATA received before headers.",
            );
            return;
        }
        if self.response_state.get() == ResponseState::TrailersReceived && buffer.is_some() {
            session.reset_stream(
                self.stream_id(),
                ERR_HTTP2_PROTOCOL_ERROR,
                "DATA received after trailers.",
            );
            return;
        }
        if self.io_state.get() == State::HalfClosedRemote {
            session.reset_stream(
                self.stream_id(),
                ERR_HTTP2_STREAM_CLOSED,
                "DATA received on half-closed (remove) stream.",
            );
            return;
        }
        self.recv_bytes.set(
            self.recv_bytes.get()
                + buffer.as_ref().map_or(0, |b| {
                    i32::try_from(b.get_remaining_size()).expect("a frame fits an int")
                }),
        );
        self.recv_last_byte_time.set(session.now_ticks());
        assert!(!self.is_closed(), "a closed stream receives no data");

        let Some(mut buffer) = buffer else {
            match self.io_state.get() {
                State::Open => {
                    self.io_state.set(State::HalfClosedRemote);
                    // The delegate may close the stream.
                    self.delegate()
                        .expect("an open stream has a delegate")
                        .on_data_received(None);
                }
                State::HalfClosedLocal => {
                    self.io_state.set(State::Closed);
                    session.close_active_stream(self.stream_id(), OK);
                }
                state => unreachable!("the peer ends a stream in state {state:?}"),
            }
            return;
        };

        let length = buffer.get_remaining_size();
        debug_assert!(length <= HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT as usize);
        let weak_this = self.get_weak_ptr();
        self.decrease_recv_window_size(i32::try_from(length).expect("a frame fits an int"));
        if weak_this.get().is_none() {
            return;
        }
        let weak = self.get_weak_ptr();
        buffer.add_consume_callback(Box::new(move |size, source| {
            if let Some(stream) = weak.get() {
                stream.on_read_buffer_consumed(size, source);
            }
        }));
        // The delegate may close the stream.
        self.delegate()
            .expect("an open stream has a delegate")
            .on_data_received(Some(buffer));
    }

    /// OnPaddingConsumed: padding counts against the window and is returned at once.
    pub fn on_padding_consumed(&self, len: usize) {
        let weak_this = self.get_weak_ptr();
        let len = i32::try_from(len).expect("padding fits an int");
        self.decrease_recv_window_size(len);
        if weak_this.get().is_none() {
            return;
        }
        self.increase_recv_window_size(len);
    }

    /// OnFrameWriteComplete: the session wrote a frame of this stream.
    pub fn on_frame_write_complete(&self, frame_type: SpdyFrameType, frame_size: usize) {
        if frame_type != SpdyFrameType::HEADERS && frame_type != SpdyFrameType::DATA {
            return;
        }
        let result = if frame_type == SpdyFrameType::HEADERS {
            self.on_headers_sent()
        } else {
            self.on_data_sent(frame_size)
        };
        if result == ERR_IO_PENDING {
            // More data remains to send.
            return;
        }
        if self.pending_send_status.get() == SpdySendStatus::NoMoreDataToSend {
            match self.io_state.get() {
                State::Open => self.io_state.set(State::HalfClosedLocal),
                State::HalfClosedRemote => self.io_state.set(State::Closed),
                state => unreachable!("a stream finishes sending in state {state:?}"),
            }
        }
        let delegate = self
            .delegate()
            .expect("a stream that writes has a delegate");
        let weak_this = self.get_weak_ptr();
        self.write_handler_guard.set(true);
        if frame_type == SpdyFrameType::HEADERS {
            delegate.on_headers_sent();
        } else {
            delegate.on_data_sent();
        }
        assert!(
            weak_this.get().is_some(),
            "a write handler does not delete its stream"
        );
        self.write_handler_guard.set(false);
        if self.io_state.get() == State::Closed {
            self.session().close_active_stream(self.stream_id(), OK);
        }
    }

    /// OnHeadersSent: OK, the stream now open.
    fn on_headers_sent(&self) -> NetError {
        assert_eq!(self.io_state.get(), State::Idle);
        assert_ne!(self.stream_id(), 0);
        self.io_state.set(State::Open);
        OK
    }

    /// OnDataSent: OK once the pending data is sent, ERR_IO_PENDING with its next frame queued.
    fn on_data_sent(&self, frame_size: usize) -> NetError {
        assert!(
            matches!(self.io_state.get(), State::Open | State::HalfClosedRemote),
            "data is sent in state {:?}",
            self.io_state.get()
        );
        assert!(frame_size >= DATA_FRAME_MINIMUM_SIZE);
        let frame_payload_size = frame_size - DATA_FRAME_MINIMUM_SIZE;
        assert!(frame_payload_size <= HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT as usize);
        let remaining = {
            let mut pending = self.pending_send_data.borrow_mut();
            let pending = pending.as_mut().expect("a DATA frame was pending data");
            pending.did_consume(frame_payload_size);
            pending.bytes_remaining()
        };
        if remaining > 0 {
            self.queue_next_data_frame();
            ERR_IO_PENDING
        } else {
            self.pending_send_data.replace(None);
            OK
        }
    }

    /// OnClose: the session closed the stream with `status`; the delegate is detached and told.
    pub fn on_close(&self, status: NetError) {
        self.io_state.set(State::Closed);
        // A RST_STREAM with NO_ERROR before the response headers is a protocol error; after them it ends the
        // response.
        let status = if status == ERR_HTTP2_RST_STREAM_NO_ERROR_RECEIVED {
            if self.response_state.get() == ResponseState::ReadyForHeaders {
                ERR_HTTP2_PROTOCOL_ERROR
            } else {
                OK
            }
        } else {
            status
        };
        let delegate = self.delegate();
        self.delegate.replace(None);
        if let Some(delegate) = delegate {
            delegate.on_close(status);
        }
        // The stream may be closed again; its id is no longer its session's.
        self.stream_id.set(0);
    }

    /// Cancel: closes the stream with `error`, resetting it if it was sent.
    pub fn cancel(&self, error: NetError) {
        // A delegate's OnClose may cancel again.
        if self.io_state.get() == State::Closed {
            return;
        }
        if self.stream_id() != 0 {
            self.session().reset_stream(self.stream_id(), error, "");
        } else {
            self.session()
                .close_created_stream(&self.get_weak_ptr(), error);
        }
    }

    /// Close: closes the stream with OK.
    pub fn close(&self) {
        if self.io_state.get() == State::Closed {
            return;
        }
        if self.stream_id() != 0 {
            self.session().close_active_stream(self.stream_id(), OK);
        } else {
            self.session()
                .close_created_stream(&self.get_weak_ptr(), OK);
        }
    }

    /// GetPeerAddress: the session's.
    pub fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        self.session().get_peer_address()
    }

    /// GetNegotiatedProtocol: the session's.
    pub fn get_negotiated_protocol(&self) -> Option<NextProto> {
        self.session().get_negotiated_protocol()
    }

    pub fn get_weak_ptr(&self) -> WeakPtr<SpdyStream> {
        self.weak_ptr_factory.get_weak_ptr()
    }

    /// SendRequestHeaders: queues the HEADERS frame; ERR_IO_PENDING, until on_headers_sent.
    pub fn send_request_headers(
        &self,
        request_headers: HttpHeaderBlock,
        send_status: SpdySendStatus,
    ) -> NetError {
        assert_eq!(
            self.pending_send_status.get(),
            SpdySendStatus::MoreDataToSend
        );
        assert!(!self.request_headers_valid.get());
        assert!(self.pending_send_data.borrow().is_none());
        assert_eq!(self.io_state.get(), State::Idle);
        self.request_headers.replace(request_headers);
        self.request_headers_valid.set(true);
        self.pending_send_status.set(send_status);
        self.session().enqueue_stream_write(
            self,
            SpdyFrameType::HEADERS,
            Box::new(HeadersBufferProducer {
                stream: self.get_weak_ptr(),
            }),
        );
        ERR_IO_PENDING
    }

    /// SendData: queues `length` bytes of `data` as DATA frames; the delegate's on_data_sent follows each.
    pub fn send_data(&self, data: &IoBuffer, length: usize, send_status: SpdySendStatus) {
        assert_eq!(
            self.pending_send_status.get(),
            SpdySendStatus::MoreDataToSend
        );
        assert!(
            matches!(self.io_state.get(), State::Open | State::HalfClosedRemote),
            "data is sent in state {:?}",
            self.io_state.get()
        );
        assert!(self.pending_send_data.borrow().is_none());
        self.pending_send_data
            .replace(Some(DrainableIoBuffer::new(data.clone(), length)));
        self.pending_send_status.set(send_status);
        self.queue_next_data_frame();
    }

    /// PossiblyResumeIfSendStalled: sends the next DATA frame if neither window stalls it any longer.
    pub fn possibly_resume_if_send_stalled(&self) -> ShouldRequeueStream {
        if self.is_locally_closed() || !self.send_stalled_by_flow_control.get() {
            return ShouldRequeueStream::DoNotRequeue;
        }
        if self.session().is_send_stalled() || self.send_window_size.get() <= 0 {
            return ShouldRequeueStream::Requeue;
        }
        self.send_stalled_by_flow_control.set(false);
        self.queue_next_data_frame();
        ShouldRequeueStream::DoNotRequeue
    }

    pub fn is_closed(&self) -> bool {
        self.io_state.get() == State::Closed
    }

    pub fn is_locally_closed(&self) -> bool {
        matches!(self.io_state.get(), State::HalfClosedLocal | State::Closed)
    }

    pub fn is_remote_closed(&self) -> bool {
        self.io_state.get() == State::HalfClosedRemote
    }

    pub fn is_idle(&self) -> bool {
        self.io_state.get() == State::Idle
    }

    pub fn is_open(&self) -> bool {
        self.io_state.get() == State::Open
    }

    pub fn is_reserved_remote(&self) -> bool {
        self.io_state.get() == State::ReservedRemote
    }

    pub fn add_raw_received_bytes(&self, received_bytes: usize) {
        self.raw_received_bytes
            .set(self.raw_received_bytes.get() + received_bytes as u64);
    }

    pub fn add_raw_sent_bytes(&self, sent_bytes: usize) {
        self.raw_sent_bytes
            .set(self.raw_sent_bytes.get() + sent_bytes as u64);
    }

    pub fn raw_received_bytes(&self) -> u64 {
        self.raw_received_bytes.get()
    }

    pub fn raw_sent_bytes(&self) -> u64 {
        self.raw_sent_bytes.get()
    }

    pub fn recv_bytes(&self) -> i32 {
        self.recv_bytes.get()
    }

    pub fn request_headers(&self) -> std::cell::Ref<'_, HttpHeaderBlock> {
        self.request_headers.borrow()
    }

    pub fn response_headers(&self) -> std::cell::Ref<'_, HttpHeaderBlock> {
        self.response_headers.borrow()
    }

    pub fn detect_broken_connection(&self) -> bool {
        self.detect_broken_connection
    }

    pub fn send_time(&self) -> TimeTicks {
        self.send_time.get()
    }

    pub fn recv_last_byte_time(&self) -> TimeTicks {
        self.recv_last_byte_time.get()
    }

    /// GetLoadTimingInfo: the session's part for this stream, then the response's start times, which are set
    /// whatever the session answers. False before the stream has an id.
    pub fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool {
        if self.stream_id() == 0 {
            return false;
        }
        let result = self
            .session()
            .get_load_timing_info(self.stream_id(), load_timing_info);
        // A HEADERS frame's receive time is when its frame header was read (BufferedSpdyFramer::OnHeaders).
        load_timing_info.receive_headers_start = self.recv_first_byte_time.get();
        load_timing_info.receive_non_informational_headers_start = self
            .recv_first_byte_time_for_non_informational_response
            .get();
        load_timing_info.first_early_hints_time = self.first_early_hints_time.get();
        result
    }

    /// ProduceHeadersFrame: the request's HEADERS frame, made as it is written.
    fn produce_headers_frame(&self) -> SpdySerializedFrame {
        assert_eq!(self.io_state.get(), State::Idle);
        assert!(self.request_headers_valid.get());
        assert!(self.stream_id() > 0);
        let flags = if self.pending_send_status.get() == SpdySendStatus::NoMoreDataToSend {
            CONTROL_FLAG_FIN
        } else {
            CONTROL_FLAG_NONE
        };
        let session = self.session();
        let headers = self.request_headers.take();
        let frame = session.create_headers(self.stream_id(), self.priority(), flags, headers);
        self.request_headers_valid.set(false);
        self.send_time.set(session.now_ticks());
        frame
    }

    /// QueueNextDataFrame: the next DATA frame of the pending data, as far as both windows allow.
    fn queue_next_data_frame(&self) {
        assert!(
            matches!(self.io_state.get(), State::Open | State::HalfClosedRemote),
            "data is queued in state {:?}",
            self.io_state.get()
        );
        assert!(self.stream_id() > 0);
        let (data, remaining) = {
            let pending = self.pending_send_data.borrow();
            let pending = pending.as_ref().expect("data is pending");
            (pending.data(), pending.bytes_remaining())
        };
        if self.pending_send_status.get() == SpdySendStatus::MoreDataToSend {
            assert!(remaining > 0, "data that is not the last is not empty");
        }
        let flags = if self.pending_send_status.get() == SpdySendStatus::NoMoreDataToSend {
            DATA_FLAG_FIN
        } else {
            DATA_FLAG_NONE
        };
        let session = self.session();
        // None when a window stalls the stream; it resumes on a window update.
        let Some((mut data_buffer, _effective_len, _end_stream)) =
            session.create_data_buffer(self.stream_id(), &data, remaining, flags)
        else {
            return;
        };
        debug_assert!(data_buffer.get_remaining_size() >= DATA_FRAME_MINIMUM_SIZE);
        let payload_size = data_buffer.get_remaining_size() - DATA_FRAME_MINIMUM_SIZE;
        debug_assert!(payload_size <= HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT as usize);
        // The window update comes when the peer sends one; a discarded frame returns its payload here.
        if payload_size != 0 {
            self.decrease_send_window_size(
                i32::try_from(payload_size).expect("a frame's payload fits a window"),
            );
            let weak = self.get_weak_ptr();
            data_buffer.add_consume_callback(Box::new(move |size, source| {
                if let Some(stream) = weak.get() {
                    stream.on_write_buffer_consumed(payload_size, size, source);
                }
            }));
        }
        if session.greased_frames_enabled()
            && self
                .delegate()
                .is_some_and(|delegate| delegate.can_grease_frame_type())
        {
            session.enqueue_greased_frame(self);
        }
        session.enqueue_stream_write(
            self,
            SpdyFrameType::DATA,
            Box::new(SimpleBufferProducer::new(data_buffer)),
        );
    }

    /// OnEarlyHintsReceived: a 103's headers, which only a request-response stream that sent its request takes.
    fn on_early_hints_received(
        &self,
        response_headers: &HttpHeaderBlock,
        recv_first_byte_time: TimeTicks,
    ) {
        if self.first_early_hints_time.get().is_null() {
            self.first_early_hints_time.set(recv_first_byte_time);
        }
        // RFC 9113 §8.2.2 Connection-Specific Header Fields.
        if response_headers.contains(b"transfer-encoding") {
            self.session().reset_stream(
                self.stream_id(),
                ERR_HTTP2_PROTOCOL_ERROR,
                "Received transfer-encoding header",
            );
            return;
        }
        if self.stream_type != SpdyStreamType::RequestResponse || self.io_state.get() == State::Idle
        {
            self.session().reset_stream(
                self.stream_id(),
                ERR_HTTP2_PROTOCOL_ERROR,
                "Early Hints received before request sent.",
            );
            return;
        }
        self.delegate()
            .expect("an open stream has a delegate")
            .on_early_hints_received(response_headers);
    }

    /// SaveResponseHeaders: keeps the response headers and tells the delegate, if any.
    fn save_response_headers(&self, response_headers: &HttpHeaderBlock) {
        // RFC 9113 §8.2.2 Connection-Specific Header Fields.
        if response_headers.contains(b"transfer-encoding") {
            self.session().reset_stream(
                self.stream_id(),
                ERR_HTTP2_PROTOCOL_ERROR,
                "Received transfer-encoding header",
            );
            return;
        }
        debug_assert!(self.response_headers.borrow().is_empty());
        self.response_headers.replace(response_headers.clone());
        // The delegate may have been detached by a cancel.
        let Some(delegate) = self.delegate() else {
            return;
        };
        let headers = self.response_headers.borrow().clone();
        delegate.on_headers_received(&headers);
    }
}

impl SpdyWriteQueueStream for SpdyStream {
    fn priority(&self) -> RequestPriority {
        SpdyStream::priority(self)
    }

    fn stream_id(&self) -> SpdyStreamId {
        SpdyStream::stream_id(self)
    }
}

/// SpdyStreamTest's friend access.
#[cfg(test)]
impl SpdyStream {
    pub(crate) fn unacked_recv_window_bytes_for_test(&self) -> i32 {
        self.unacked_recv_window_bytes.get()
    }
}

impl Drop for SpdyStream {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            debug_assert!(
                self.destroyed.get(),
                "a stream is destroyed by its session before it is dropped"
            );
        }
    }
}
