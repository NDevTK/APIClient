//! Chromium net/spdy/spdy_session.cc at 159.0.8154.112: an HTTP/2 session over one connection. It owns its
//! streams, reads frames through BufferedSpdyFramer and writes the frames its write queue orders, with HTTP/2's
//! flow control on both sides, pings, SETTINGS and GOAWAY.
//!
//! The session lives in an Rc its pool holds; its methods take &self, since streams, delegates and buffer
//! callbacks re-enter it. Its read and write loops run as Chrome's do: the owner forwards the socket's readiness
//! (on_read_ready) and a pending write's completion (on_write_complete), and the session's own posted tasks run
//! on the task runner it is given. Where Chrome deletes the session, its pool calls destroy.
//!
//! Not ported: SpdyProtocolErrorDetails, MapFramerErrorToProtocolError and MapRstStreamStatusToProtocolError,
//! whose values feed only the Net.SpdySessionErrorDetails2 histogram; the NetLog, histograms and GetInfoAsValue;
//! the NetworkQualityEstimator's ping latency; NetworkChangeNotifier's default-network observer, since
//! IsDefaultNetworkActive is true on every platform but Android; traffic annotations; socket tags. What waits on
//! TransportSecurityState is the named residual at on_alt_svc.

use std::cell::{Cell, RefCell, RefMut};
use std::collections::{BTreeMap, VecDeque};
use std::rc::{Rc, Weak};

use super::alps_decoder::{AlpsDecoder, Error as AlpsError};
use super::buffered_spdy_framer::{BufferedSpdyFramer, BufferedSpdyFramerVisitorInterface};
use super::http2_priority_dependencies::Http2PriorityDependencies;
use super::multiplexed_session::MultiplexedSession;
use super::spdy_buffer::{ConsumeSource, SpdyBuffer};
use super::spdy_buffer_producer::{SimpleBufferProducer, SpdyBufferProducer};
use super::spdy_http_utils::convert_request_priority_to_spdy_priority;
use super::spdy_session_key::SpdySessionKey;
use super::spdy_stream::{ShouldRequeueStream, SpdyStream, SpdyStreamType};
use super::spdy_write_queue::{SpdyWriteQueue, is_spdy_frame_type_write_capped};
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::*;
use crate::base::request_priority::{
    MAXIMUM_PRIORITY, MINIMUM_PRIORITY, NUM_PRIORITIES, RequestPriority,
};
use crate::base::session_usage::SessionUsage;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Time, TimeDelta, TimeTicks};
use crate::base::timer::OneShotTimer;
use crate::base::weak_ptr::{WeakPtr, WeakPtrFactory};
use crate::cert::cert_status_flags::is_cert_status_error;
use crate::from_here;
use crate::http::alternative_service::process_alternative_services;
use crate::http::http_server_properties::HttpServerPropertiesWriter;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeServiceVector;
use crate::quiche::http2::core::spdy_protocol::{
    CONTROL_FLAG_FIN, DATA_FLAG_FIN, FRAME_MINIMUM_SIZE, HTTP2_CONNECTION_HEADER_PREFIX,
    HTTP2_STATUS_HEADER, SESSION_FLOW_CONTROL_STREAM_ID, SETTINGS_DEPRECATE_HTTP2_PRIORITIES,
    SETTINGS_ENABLE_CONNECT_PROTOCOL, SETTINGS_ENABLE_PUSH, SETTINGS_HEADER_TABLE_SIZE,
    SETTINGS_INITIAL_WINDOW_SIZE, SETTINGS_MAX_CONCURRENT_STREAMS, SETTINGS_MAX_FRAME_SIZE,
    SETTINGS_MAX_HEADER_LIST_SIZE, SettingsMap, SpdyErrorCode, SpdyFrameType,
    SpdyFramerDebugVisitorInterface, SpdyGoAwayIR, SpdyHeadersIR, SpdyPingId, SpdySerializedFrame,
    SpdySettingsIR, SpdySettingsId, SpdyStreamId, SpdyUnknownIR,
};
use crate::quiche::quic::core::quic_versions::ParsedQuicVersionVector;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use crate::ssl::ssl_cipher_suite_names::is_tls_cipher_suite_allowed_by_http2;
use crate::ssl::ssl_config::NextProto;
use crate::ssl::ssl_connection_status_flags::{
    SslVersion, ssl_connection_status_to_cipher_suite, ssl_connection_status_to_version,
};
use crate::ssl::ssl_info::SslInfo;
use crate::url::gurl::Gurl;
use crate::url::scheme_host_port::SchemeHostPort;
use crate::url::url_constants::HTTPS_SCHEME;

/// The largest DATA frame payload the session sends: a 16 KiB write less the frame header.
pub const MAX_SPDY_FRAME_CHUNK_SIZE: i32 = (16 * 1024) - 9;
/// RFC 9113 §6.9.2 Initial Flow-Control Window Size.
pub const DEFAULT_INITIAL_WINDOW_SIZE: i32 = 65535;
/// The concurrent streams a session allows until the peer's SETTINGS says otherwise.
pub const INITIAL_MAX_CONCURRENT_STREAMS: usize = 100;
/// The read loop yields after this many bytes, or this long, without yielding.
pub const YIELD_AFTER_BYTES_READ: i32 = 32 * 1024;
pub const YIELD_AFTER_DURATION_MILLISECONDS: i64 = 20;
pub const FIRST_STREAM_ID: SpdyStreamId = 1;
pub const LAST_STREAM_ID: SpdyStreamId = 0x7fff_ffff;
/// kHTTP11RequiredErrorMessage: the description of a session closed for a request that needs HTTP/1.1.
pub const HTTP11_REQUIRED_ERROR_MESSAGE: &str = "HTTP/1.x is required.";
/// The cap on queued frames of capped types, past which the session drains.
pub const SPDY_SESSION_MAX_QUEUED_CAPPED_FRAMES: i32 = 10000;
/// How long without a read before a new request's HEADERS is preceded by a PING.
pub const SPDY_DEFAULT_CONNECTION_AT_RISK_OF_LOSS_SECONDS: i64 = 10;
/// How long a receive window update below half the window waits.
pub const DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES: TimeDelta = TimeDelta::from_seconds(5);

const READ_BUFFER_SIZE: usize = 8 * 1024;
const HUNG_INTERVAL_SECONDS: i64 = 10;
/// RFC 9113 §6.5.2 Defined Settings' initial values.
const DEFAULT_INITIAL_HEADER_TABLE_SIZE: u32 = 4096;
const DEFAULT_INITIAL_ENABLE_PUSH: u32 = 1;
const DEFAULT_INITIAL_INITIAL_WINDOW_SIZE: u32 = 65535;
const DEFAULT_INITIAL_MAX_FRAME_SIZE: u32 = 16384;
/// The most concurrent streams a peer's SETTINGS may allow.
const MAX_CONCURRENT_STREAM_LIMIT: usize = 256;

/// SpdySessionPool::GreasedHttp2Frame: a frame of a reserved type sent after SETTINGS and stream frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreasedHttp2Frame {
    pub frame_type: u8,
    pub flags: u8,
    pub payload: Vec<u8>,
}

/// The pool's calls a session makes. The network process implements them and tells the zone.
pub trait SpdySessionPool {
    /// MakeSessionUnavailable: the session takes no new streams.
    fn make_session_unavailable(&self, session: &WeakPtr<SpdySession>);
    /// RemoveUnavailableSession: the pool destroys the session and lets it go.
    fn remove_unavailable_session(&self, session: &WeakPtr<SpdySession>);
}

/// The settings SpdySession's constructor takes from the pool (SpdySessionPool's members).
pub struct SpdySessionParams {
    pub enable_sending_initial_data: bool,
    pub enable_ping_based_connection_checking: bool,
    pub session_max_recv_window_size: i32,
    pub session_max_queued_capped_frames: i32,
    /// Holds SETTINGS_HEADER_TABLE_SIZE, SETTINGS_INITIAL_WINDOW_SIZE and SETTINGS_MAX_HEADER_LIST_SIZE.
    pub initial_settings: SettingsMap,
    pub enable_http2_settings_grease: bool,
    pub greased_http2_frame: Option<GreasedHttp2Frame>,
    pub http2_end_stream_with_data_frame: bool,
    pub enable_priority_update: bool,
    /// Where the session writes what it learns of servers: an ALTSVC frame's alternatives and HTTP_1_1_REQUIRED.
    pub http_server_properties: Rc<dyn HttpServerPropertiesWriter>,
    /// The QUIC versions an Alt-Svc entry's ALPN may name, and whether HTTP/2 and QUIC alternatives are enabled.
    pub quic_supported_versions: ParsedQuicVersionVector,
    pub is_http2_enabled: bool,
    pub is_quic_enabled: bool,
}

/// IsSpdySettingAtDefaultInitialValue: whether sending `value` for `setting_id` would change nothing.
fn is_spdy_setting_at_default_initial_value(setting_id: SpdySettingsId, value: u32) -> bool {
    match setting_id {
        SETTINGS_HEADER_TABLE_SIZE => value == DEFAULT_INITIAL_HEADER_TABLE_SIZE,
        SETTINGS_ENABLE_PUSH => value == DEFAULT_INITIAL_ENABLE_PUSH,
        // There is no initial limit on concurrent streams or header list size.
        SETTINGS_MAX_CONCURRENT_STREAMS | SETTINGS_MAX_HEADER_LIST_SIZE => false,
        SETTINGS_INITIAL_WINDOW_SIZE => value == DEFAULT_INITIAL_INITIAL_WINDOW_SIZE,
        SETTINGS_MAX_FRAME_SIZE => value == DEFAULT_INITIAL_MAX_FRAME_SIZE,
        SETTINGS_ENABLE_CONNECT_PROTOCOL => value == 0,
        // Undefined parameters have no initial value.
        _ => false,
    }
}

/// GreasedBufferProducer: the greased frame, with the stream id its stream has when it is written.
struct GreasedBufferProducer {
    stream: WeakPtr<SpdyStream>,
    greased_http2_frame: GreasedHttp2Frame,
    buffered_spdy_framer: Rc<BufferedSpdyFramer>,
}

impl SpdyBufferProducer for GreasedBufferProducer {
    fn produce_buffer(self: Box<Self>) -> SpdyBuffer {
        let stream_id = self.stream.get().map_or(0, |stream| stream.stream_id());
        let frame = SpdyUnknownIR::new(
            stream_id,
            self.greased_http2_frame.frame_type,
            self.greased_http2_frame.flags,
            self.greased_http2_frame.payload.clone(),
        );
        SpdyBuffer::from_frame(self.buffered_spdy_framer.serialize_frame(&frame))
    }
}

/// SpdyStreamRequest: a request for a stream, which waits while the session is at its concurrent stream limit.
pub struct SpdyStreamRequest {
    weak_ptr_factory: WeakPtrFactory<SpdyStreamRequest>,
    stream_type: Cell<SpdyStreamType>,
    session: RefCell<WeakPtr<SpdySession>>,
    stream: RefCell<WeakPtr<SpdyStream>>,
    url: RefCell<Gurl>,
    priority: Cell<RequestPriority>,
    callback: RefCell<Option<CompletionOnceCallback>>,
    confirm_handshake_end: Cell<TimeTicks>,
    max_stream_limit_pending_delay: Cell<TimeDelta>,
    detect_broken_connection: Cell<bool>,
    heartbeat_interval: Cell<TimeDelta>,
}

impl SpdyStreamRequest {
    pub fn new() -> Rc<Self> {
        Rc::new_cyclic(|weak| Self {
            weak_ptr_factory: WeakPtrFactory::new(weak.clone()),
            stream_type: Cell::new(SpdyStreamType::Bidirectional),
            session: RefCell::new(WeakPtr::null()),
            stream: RefCell::new(WeakPtr::null()),
            url: RefCell::new(Gurl::default()),
            priority: Cell::new(MINIMUM_PRIORITY),
            callback: RefCell::new(None),
            confirm_handshake_end: Cell::new(TimeTicks::default()),
            max_stream_limit_pending_delay: Cell::new(TimeDelta::default()),
            detect_broken_connection: Cell::new(false),
            heartbeat_interval: Cell::new(TimeDelta::default()),
        })
    }

    pub fn confirm_handshake_end(&self) -> TimeTicks {
        self.confirm_handshake_end.get()
    }

    pub fn max_stream_limit_pending_delay(&self) -> TimeDelta {
        self.max_stream_limit_pending_delay.get()
    }

    /// StartRequest: OK with a stream to release, ERR_IO_PENDING until `callback` runs, or an error.
    #[allow(clippy::too_many_arguments)]
    pub fn start_request(
        &self,
        stream_type: SpdyStreamType,
        session: &WeakPtr<SpdySession>,
        url: &Gurl,
        can_send_early: bool,
        priority: RequestPriority,
        callback: CompletionOnceCallback,
        detect_broken_connection: bool,
        heartbeat_interval: TimeDelta,
    ) -> NetError {
        let live_session = session.get().expect("a request starts on a live session");
        debug_assert!(self.session.borrow().get().is_none());
        debug_assert!(self.stream.borrow().get().is_none());
        debug_assert!(self.callback.borrow().is_none());
        debug_assert!(url.is_valid(), "a stream's URL is valid");
        self.stream_type.set(stream_type);
        self.session.replace(session.clone());
        self.url
            .replace(crate::base::url_util::simplify_url_for_request(url));
        self.priority.set(priority);
        self.callback.replace(Some(callback));
        self.detect_broken_connection.set(detect_broken_connection);
        self.heartbeat_interval.set(heartbeat_interval);

        let mut rv = OK;
        if !can_send_early {
            let weak = self.weak_ptr_factory.get_weak_ptr();
            rv = live_session.confirm_handshake(Box::new(move |rv| {
                if let Some(request) = weak.get() {
                    request.on_confirm_handshake_complete(rv);
                }
            }));
        }
        if rv != OK {
            // ERR_IO_PENDING: the request waits for the handshake's confirmation.
            return rv;
        }
        let (rv, stream) = live_session.try_create_stream(&self.weak_ptr_factory.get_weak_ptr());
        if rv != OK {
            return rv;
        }
        self.reset();
        self.stream.replace(stream);
        OK
    }

    /// CancelRequest: the request no longer waits, and its callback will not run.
    pub fn cancel_request(&self) {
        let weak = self.weak_ptr_factory.get_weak_ptr();
        if let Some(session) = self.session.borrow().get() {
            session.cancel_stream_request(&weak, self.priority.get());
        }
        self.reset();
        self.weak_ptr_factory.invalidate_weak_ptrs();
    }

    /// ReleaseStream: the stream the request made, once it completed.
    pub fn release_stream(&self) -> WeakPtr<SpdyStream> {
        debug_assert!(self.session.borrow().get().is_none());
        let stream = self.stream.borrow().clone();
        debug_assert!(stream.get().is_some(), "a completed request has a stream");
        self.reset();
        stream
    }

    pub fn set_priority(&self, priority: RequestPriority) {
        if self.priority.get() == priority {
            return;
        }
        let stream = self.stream.borrow().get();
        if let Some(stream) = stream {
            stream.set_priority(priority);
        }
        let session = self.session.borrow().get();
        if let Some(session) = session {
            session.change_stream_request_priority(
                &self.weak_ptr_factory.get_weak_ptr(),
                self.priority.get(),
                priority,
            );
        }
        self.priority.set(priority);
    }

    pub fn stream_type(&self) -> SpdyStreamType {
        self.stream_type.get()
    }

    pub fn url(&self) -> Gurl {
        self.url.borrow().clone()
    }

    pub fn priority(&self) -> RequestPriority {
        self.priority.get()
    }

    fn on_request_complete_success(&self, stream: WeakPtr<SpdyStream>) {
        debug_assert!(self.session.borrow().get().is_some());
        debug_assert!(self.stream.borrow().get().is_none());
        let callback = self
            .callback
            .take()
            .expect("a pending request holds its callback");
        self.reset();
        debug_assert!(stream.get().is_some());
        self.stream.replace(stream);
        callback(OK);
    }

    fn on_request_complete_failure(&self, rv: NetError) {
        debug_assert!(self.session.borrow().get().is_some());
        debug_assert!(self.stream.borrow().get().is_none());
        let callback = self
            .callback
            .take()
            .expect("a pending request holds its callback");
        self.reset();
        debug_assert_ne!(rv, OK);
        callback(rv);
    }

    fn reset(&self) {
        self.stream_type.set(SpdyStreamType::Bidirectional);
        self.session.replace(WeakPtr::null());
        self.stream.replace(WeakPtr::null());
        self.url.replace(Gurl::default());
        self.priority.set(MINIMUM_PRIORITY);
        self.callback.replace(None);
    }

    fn on_confirm_handshake_complete(&self, rv: NetError) {
        debug_assert_ne!(rv, ERR_IO_PENDING);
        let Some(session) = self.session.borrow().get() else {
            return;
        };
        if rv != OK {
            self.on_request_complete_failure(rv);
            return;
        }
        self.confirm_handshake_end.set(session.now_ticks());
        let (rv, stream) = session.try_create_stream(&self.weak_ptr_factory.get_weak_ptr());
        if rv == OK {
            self.on_request_complete_success(stream);
        } else if rv != ERR_IO_PENDING {
            self.on_request_complete_failure(rv);
        }
    }
}

impl Drop for SpdyStreamRequest {
    /// ~SpdyStreamRequest: CancelRequest.
    fn drop(&mut self) {
        self.cancel_request();
    }
}

/// PendingStreamRequest.
struct PendingStreamRequest {
    request: WeakPtr<SpdyStreamRequest>,
    queue_first_enqueued_time: TimeTicks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum AvailabilityState {
    /// New streams may be created.
    Available,
    /// Existing streams finish; none are created.
    GoingAway,
    /// No streams remain, and only queued writes go out.
    Draining,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadState {
    DoRead,
    DoReadComplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WriteState {
    Idle,
    DoWrite,
    DoWriteComplete,
}

pub struct SpdySession {
    weak_factory: WeakPtrFactory<SpdySession>,
    spdy_session_key: SpdySessionKey,
    /// accept_ch_entries_received_via_alps_: each origin's ACCEPT_CH value from the ALPS data, the first for an
    /// origin kept.
    accept_ch_entries_received_via_alps: RefCell<BTreeMap<SchemeHostPort, Vec<u8>>>,
    http_server_properties: Rc<dyn HttpServerPropertiesWriter>,
    quic_supported_versions: ParsedQuicVersionVector,
    is_http2_enabled: bool,
    is_quic_enabled: bool,
    task_runner: Rc<SingleThreadTaskRunner>,
    /// Set while the read or write loop runs; nothing may delete the session then.
    in_io_loop: Cell<bool>,
    pool: RefCell<Option<Weak<dyn SpdySessionPool>>>,
    /// The connection, once InitializeWithSocketHandle ran.
    stream_socket_handle: RefCell<Option<StreamSocketHandle<Box<dyn StreamSocket>>>>,
    read_buffer: RefCell<Option<Vec<u8>>>,
    /// The next stream id to use.
    stream_hi_water_mark: Cell<SpdyStreamId>,
    pending_create_stream_queues: RefCell<[VecDeque<PendingStreamRequest>; NUM_PRIORITIES]>,
    active_streams: RefCell<BTreeMap<SpdyStreamId, Rc<SpdyStream>>>,
    /// Streams created and not yet activated, in creation order (Chrome orders them by address).
    created_streams: RefCell<Vec<Rc<SpdyStream>>>,
    write_queue: RefCell<SpdyWriteQueue<SpdyStream>>,
    in_flight_write: RefCell<Option<SpdyBuffer>>,
    in_flight_write_frame_type: Cell<SpdyFrameType>,
    in_flight_write_frame_size: Cell<usize>,
    in_flight_write_stream: RefCell<WeakPtr<SpdyStream>>,
    buffered_spdy_framer: RefCell<Option<Rc<BufferedSpdyFramer>>>,
    availability_state: Cell<AvailabilityState>,
    read_state: Cell<ReadState>,
    write_state: Cell<WriteState>,
    /// DoDrainSessionAsync's task is posted and has not run: the session is unavailable, reads no more, and
    /// closing its last stream does not drain it early.
    drain_session_pending: Cell<bool>,
    error_on_close: Cell<NetError>,
    error_on_unavailable: Cell<NetError>,
    initial_settings: SettingsMap,
    enable_http2_settings_grease: bool,
    greased_http2_frame: Option<GreasedHttp2Frame>,
    http2_end_stream_with_data_frame: bool,
    enable_priority_update: bool,
    deprecate_http2_priorities: Cell<bool>,
    settings_frame_received: Cell<bool>,
    waiting_for_confirmation_callbacks: RefCell<Vec<CompletionOnceCallback>>,
    in_confirm_handshake: Cell<bool>,
    max_concurrent_streams: Cell<usize>,
    streams_initiated_count: Cell<i32>,
    ping_in_flight: Cell<bool>,
    heartbeat_timer: OneShotTimer,
    heartbeat_interval: Cell<TimeDelta>,
    next_ping_id: Cell<SpdyPingId>,
    last_ping_sent_time: Cell<TimeTicks>,
    last_read_time: Cell<TimeTicks>,
    /// The compressed size of the last HEADERS frame read, counted to its stream.
    last_compressed_frame_len: Cell<usize>,
    check_ping_status_pending: Cell<bool>,
    session_send_window_size: Cell<i32>,
    session_max_recv_window_size: Cell<i32>,
    session_max_queued_capped_frames: i32,
    broken_connection_detection_requests: Cell<i32>,
    session_recv_window_size: Cell<i32>,
    session_unacked_recv_window_bytes: Cell<i32>,
    last_recv_window_update: Cell<TimeTicks>,
    time_to_buffer_small_window_updates: Cell<TimeDelta>,
    stream_initial_send_window_size: Cell<i32>,
    max_header_table_size: u32,
    stream_max_recv_window_size: i32,
    stream_send_unstall_queue: RefCell<[VecDeque<SpdyStreamId>; NUM_PRIORITIES]>,
    enable_sending_initial_data: bool,
    enable_ping_based_connection_checking: bool,
    support_websocket: Cell<bool>,
    connection_at_risk_of_loss_time: Cell<TimeDelta>,
    hung_interval: TimeDelta,
    /// TimeFunc: what the read loop's yield, the ping checks and the last read time read.
    time_func: Box<dyn Fn() -> TimeTicks>,
    priority_dependency_state: RefCell<Http2PriorityDependencies>,
    destroyed: Cell<bool>,
}

/// The session as BufferedSpdyFramer's visitor and as its deframer's debug visitor, for one process_input.
struct SessionVisitor<'a>(&'a SpdySession);

impl SpdySession {
    /// A session not yet initialized with a socket. `time_func` is TimeFunc; Chrome's default is
    /// base::TimeTicks::Now, the runner's clock.
    pub fn new(
        spdy_session_key: SpdySessionKey,
        params: SpdySessionParams,
        task_runner: &Rc<SingleThreadTaskRunner>,
        time_func: Box<dyn Fn() -> TimeTicks>,
    ) -> Rc<Self> {
        let initial_settings = params.initial_settings;
        let max_header_table_size = *initial_settings
            .get(&SETTINGS_HEADER_TABLE_SIZE)
            .expect("the initial settings hold SETTINGS_HEADER_TABLE_SIZE");
        let stream_max_recv_window_size = i32::try_from(
            *initial_settings
                .get(&SETTINGS_INITIAL_WINDOW_SIZE)
                .expect("the initial settings hold SETTINGS_INITIAL_WINDOW_SIZE"),
        )
        .expect("the initial window fits a window");
        if let Some(greased) = &params.greased_http2_frame {
            debug_assert_eq!(
                0x0b,
                greased.frame_type % 0x1f,
                "a greased frame type is reserved"
            );
        }
        let last_read_time = time_func();
        Rc::new_cyclic(|weak| Self {
            weak_factory: WeakPtrFactory::new(weak.clone()),
            spdy_session_key,
            accept_ch_entries_received_via_alps: RefCell::new(BTreeMap::new()),
            http_server_properties: params.http_server_properties,
            quic_supported_versions: params.quic_supported_versions,
            is_http2_enabled: params.is_http2_enabled,
            is_quic_enabled: params.is_quic_enabled,
            task_runner: task_runner.clone(),
            in_io_loop: Cell::new(false),
            pool: RefCell::new(None),
            stream_socket_handle: RefCell::new(None),
            read_buffer: RefCell::new(None),
            stream_hi_water_mark: Cell::new(FIRST_STREAM_ID),
            pending_create_stream_queues: RefCell::new(std::array::from_fn(|_| VecDeque::new())),
            active_streams: RefCell::new(BTreeMap::new()),
            created_streams: RefCell::new(Vec::new()),
            write_queue: RefCell::new(SpdyWriteQueue::new()),
            in_flight_write: RefCell::new(None),
            in_flight_write_frame_type: Cell::new(SpdyFrameType::DATA),
            in_flight_write_frame_size: Cell::new(0),
            in_flight_write_stream: RefCell::new(WeakPtr::null()),
            buffered_spdy_framer: RefCell::new(None),
            availability_state: Cell::new(AvailabilityState::Available),
            read_state: Cell::new(ReadState::DoRead),
            write_state: Cell::new(WriteState::Idle),
            drain_session_pending: Cell::new(false),
            error_on_close: Cell::new(OK),
            error_on_unavailable: Cell::new(OK),
            initial_settings,
            enable_http2_settings_grease: params.enable_http2_settings_grease,
            greased_http2_frame: params.greased_http2_frame,
            http2_end_stream_with_data_frame: params.http2_end_stream_with_data_frame,
            enable_priority_update: params.enable_priority_update,
            deprecate_http2_priorities: Cell::new(false),
            settings_frame_received: Cell::new(false),
            waiting_for_confirmation_callbacks: RefCell::new(Vec::new()),
            in_confirm_handshake: Cell::new(false),
            max_concurrent_streams: Cell::new(INITIAL_MAX_CONCURRENT_STREAMS),
            streams_initiated_count: Cell::new(0),
            ping_in_flight: Cell::new(false),
            heartbeat_timer: OneShotTimer::new(task_runner),
            heartbeat_interval: Cell::new(TimeDelta::default()),
            next_ping_id: Cell::new(1),
            last_ping_sent_time: Cell::new(TimeTicks::default()),
            last_read_time: Cell::new(last_read_time),
            last_compressed_frame_len: Cell::new(0),
            check_ping_status_pending: Cell::new(false),
            session_send_window_size: Cell::new(0),
            session_max_recv_window_size: Cell::new(params.session_max_recv_window_size),
            session_max_queued_capped_frames: params.session_max_queued_capped_frames,
            broken_connection_detection_requests: Cell::new(0),
            session_recv_window_size: Cell::new(0),
            session_unacked_recv_window_bytes: Cell::new(0),
            last_recv_window_update: Cell::new(task_runner.now_ticks()),
            time_to_buffer_small_window_updates: Cell::new(
                DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES,
            ),
            stream_initial_send_window_size: Cell::new(DEFAULT_INITIAL_WINDOW_SIZE),
            max_header_table_size,
            stream_max_recv_window_size,
            stream_send_unstall_queue: RefCell::new(std::array::from_fn(|_| VecDeque::new())),
            enable_sending_initial_data: params.enable_sending_initial_data,
            enable_ping_based_connection_checking: params.enable_ping_based_connection_checking,
            support_websocket: Cell::new(false),
            connection_at_risk_of_loss_time: Cell::new(TimeDelta::from_seconds(
                SPDY_DEFAULT_CONNECTION_AT_RISK_OF_LOSS_SECONDS,
            )),
            hung_interval: TimeDelta::from_seconds(HUNG_INTERVAL_SECONDS),
            time_func,
            priority_dependency_state: RefCell::new(Http2PriorityDependencies::new()),
            destroyed: Cell::new(false),
        })
    }

    /// ~SpdySession, run by the pool where Chrome deletes the session: the session has drained, its socket is
    /// disconnected and its WeakPtrs stop resolving.
    pub fn destroy(&self) {
        assert!(
            !self.in_io_loop.get(),
            "a session is not deleted from its own loop"
        );
        assert!(!self.destroyed.get(), "a session is destroyed once");
        self.dcheck_draining();
        debug_assert!(self.waiting_for_confirmation_callbacks.borrow().is_empty());
        debug_assert_eq!(self.broken_connection_detection_requests.get(), 0);
        self.socket().disconnect();
        self.destroyed.set(true);
        self.weak_factory.invalidate_weak_ptrs();
    }

    /// base::TimeTicks::Now.
    pub fn now_ticks(&self) -> TimeTicks {
        self.task_runner.now_ticks()
    }

    /// base::Time::Now.
    pub fn now(&self) -> Time {
        self.task_runner.now()
    }

    /// InitializeWithSocketHandle: the session runs over the handle's socket; it sends its initial data and starts
    /// reading. Chrome's InitializeWithSocket, over a socket the session owns, is HttpStreamPool's path, which
    /// kHappyEyeballsV3 (disabled by default) enables, so it is not ported.
    pub fn initialize_with_socket_handle(
        &self,
        stream_socket_handle: StreamSocketHandle<Box<dyn StreamSocket>>,
        pool: Weak<dyn SpdySessionPool>,
    ) {
        debug_assert!(self.stream_socket_handle.borrow().is_none());
        assert!(
            stream_socket_handle.socket().is_some(),
            "a session is handed a connected socket"
        );
        self.stream_socket_handle
            .replace(Some(stream_socket_handle));
        self.initialize_internal(pool);
    }

    /// socket_: the handle's socket. The borrow is the caller's statement's; it is never held across a call out.
    fn socket(&self) -> RefMut<'_, Box<dyn StreamSocket>> {
        RefMut::map(self.stream_socket_handle.borrow_mut(), |handle| {
            handle
                .as_mut()
                .and_then(StreamSocketHandle::socket_mut)
                .expect("an initialized session has a socket")
        })
    }

    /// HasAcceptableTransportSecurity: TLS 1.2 or later over a suite HTTP/2 allows.
    pub fn has_acceptable_transport_security(&self) -> bool {
        let ssl_info = self
            .socket()
            .get_ssl_info()
            .expect("an HTTP/2 session's socket is TLS");
        ssl_connection_status_to_version(ssl_info.connection_status) >= SslVersion::Tls1_2
            && is_tls_cipher_suite_allowed_by_http2(ssl_connection_status_to_cipher_suite(
                ssl_info.connection_status,
            ))
    }

    /// ParseAlps: applies the SETTINGS in the socket's ALPS data; OK, or ERR_HTTP2_PROTOCOL_ERROR, draining.
    pub fn parse_alps(&self, alps_data: Option<&[u8]>) -> NetError {
        let Some(alps_data) = alps_data else {
            return OK;
        };
        let mut alps_decoder = AlpsDecoder::new();
        let error = alps_decoder.decode(alps_data);
        if error != AlpsError::NoError {
            self.do_drain_session(
                ERR_HTTP2_PROTOCOL_ERROR,
                &format!("Error parsing ALPS: {}", error as i32),
                false,
            );
            return ERR_HTTP2_PROTOCOL_ERROR;
        }
        for (&identifier, &value) in alps_decoder.get_settings() {
            self.handle_setting(u32::from(identifier), value);
        }
        // An entry's origin must be a SchemeHostPort's serialization; an entry that is not one is skipped, and
        // does not fail the session.
        let mut entries = self.accept_ch_entries_received_via_alps.borrow_mut();
        for entry in alps_decoder.get_accept_ch() {
            let scheme_host_port = SchemeHostPort::from_url(&Gurl::from_bytes(&entry.origin));
            let serialized = scheme_host_port.serialize();
            if serialized.is_empty() || entry.origin != serialized.as_bytes() {
                continue;
            }
            entries
                .entry(scheme_host_port)
                .or_insert_with(|| entry.value.clone());
        }
        OK
    }

    /// GetAcceptChViaAlps: the ACCEPT_CH value the ALPS data gave for the origin, empty for none.
    pub fn get_accept_ch_via_alps(&self, scheme_host_port: &SchemeHostPort) -> Vec<u8> {
        self.accept_ch_entries_received_via_alps
            .borrow()
            .get(scheme_host_port)
            .cloned()
            .unwrap_or_default()
    }

    /// EnqueueStreamWrite: a HEADERS or DATA frame of `stream`, at its priority.
    pub fn enqueue_stream_write(
        &self,
        stream: &SpdyStream,
        frame_type: SpdyFrameType,
        producer: Box<dyn SpdyBufferProducer>,
    ) {
        debug_assert!(
            frame_type == SpdyFrameType::HEADERS || frame_type == SpdyFrameType::DATA,
            "a stream writes HEADERS and DATA"
        );
        self.enqueue_write(
            stream.priority(),
            frame_type,
            producer,
            stream.get_weak_ptr(),
        );
    }

    pub fn greased_frames_enabled(&self) -> bool {
        self.greased_http2_frame.is_some()
    }

    pub fn end_stream_with_data_frame(&self) -> bool {
        self.http2_end_stream_with_data_frame
    }

    /// EnqueueGreasedFrame: the greased frame after `stream`'s next frame.
    pub fn enqueue_greased_frame(&self, stream: &SpdyStream) {
        if self.availability_state.get() == AvailabilityState::Draining {
            return;
        }
        let greased = self
            .greased_http2_frame
            .clone()
            .expect("greasing is enabled");
        let frame_type = SpdyFrameType(greased.frame_type);
        self.enqueue_write(
            stream.priority(),
            frame_type,
            Box::new(GreasedBufferProducer {
                stream: stream.get_weak_ptr(),
                greased_http2_frame: greased,
                buffered_spdy_framer: self.framer(),
            }),
            stream.get_weak_ptr(),
        );
    }

    /// ShouldSendHttp2Priority: unless the peer deprecated RFC 7540 priorities and PRIORITY_UPDATE is enabled.
    pub fn should_send_http2_priority(&self) -> bool {
        !self.enable_priority_update || !self.deprecate_http2_priorities.get()
    }

    /// ShouldSendPriorityUpdate.
    pub fn should_send_priority_update(&self) -> bool {
        if !self.enable_priority_update {
            return false;
        }
        if self.settings_frame_received.get() {
            self.deprecate_http2_priorities.get()
        } else {
            true
        }
    }

    /// ConfirmHandshake: OK, an error, or ERR_IO_PENDING until `callback` runs.
    pub fn confirm_handshake(&self, callback: CompletionOnceCallback) -> NetError {
        if self.is_draining_or_drain_pending() {
            return ERR_CONNECTION_CLOSED;
        }
        if self.availability_state.get() == AvailabilityState::GoingAway {
            return ERR_FAILED;
        }
        let mut rv = ERR_IO_PENDING;
        if !self.in_confirm_handshake.get() {
            rv = self.socket().confirm_handshake();
            // StreamSocket's ConfirmHandshake completes at once; a pending one would need a callback.
            assert_ne!(rv, ERR_IO_PENDING, "a handshake confirms synchronously");
        }
        if rv == ERR_IO_PENDING {
            self.in_confirm_handshake.set(true);
            self.waiting_for_confirmation_callbacks
                .borrow_mut()
                .push(callback);
        }
        rv
    }

    /// CreateHeaders: the HEADERS frame of active stream `stream_id`, with its RFC 7540 priority.
    pub fn create_headers(
        &self,
        stream_id: SpdyStreamId,
        priority: RequestPriority,
        flags: u8,
        block: HttpHeaderBlock,
    ) -> SpdySerializedFrame {
        assert!(
            self.active_streams.borrow().contains_key(&stream_id),
            "HEADERS are made for an active stream"
        );
        self.maybe_send_preface_ping();
        let spdy_priority = convert_request_priority_to_spdy_priority(priority);
        let (parent_stream_id, weight, exclusive) = self
            .priority_dependency_state
            .borrow_mut()
            .on_stream_creation(stream_id, spdy_priority)
            .unwrap_or((0, 0, false));
        let mut headers = SpdyHeadersIR::with_header_block(stream_id, block);
        headers.set_has_priority(true);
        headers.set_weight(weight);
        headers.set_parent_stream_id(parent_stream_id);
        headers.set_exclusive(exclusive);
        headers.set_fin(flags & CONTROL_FLAG_FIN != 0);
        self.streams_initiated_count
            .set(self.streams_initiated_count.get() + 1);
        self.framer().serialize_frame(&headers)
    }

    /// CreateDataBuffer: the next DATA frame of active stream `stream_id`, with the payload length it carries and
    /// whether it ends the stream; None when a window stalls the stream, which is then queued to resume.
    pub fn create_data_buffer(
        &self,
        stream_id: SpdyStreamId,
        data: &IoBuffer,
        len: usize,
        mut flags: u8,
    ) -> Option<(SpdyBuffer, usize, bool)> {
        if self.availability_state.get() == AvailabilityState::Draining {
            return None;
        }
        let stream = self
            .active_streams
            .borrow()
            .get(&stream_id)
            .cloned()
            .expect("DATA is made for an active stream");
        assert_eq!(stream.stream_id(), stream_id);
        let len = i32::try_from(len).expect("a send fits an int");
        let mut effective_len = len.min(MAX_SPDY_FRAME_CHUNK_SIZE);
        let send_stalled_by_stream = stream.send_window_size() <= 0;
        let send_stalled_by_session = self.is_send_stalled();
        if send_stalled_by_stream {
            stream.set_send_stalled_by_flow_control(true);
            // The stream is queued even if the session is also stalled: the stream's window update may come
            // first.
            self.queue_send_stalled_stream(&stream);
            return None;
        }
        effective_len = effective_len.min(stream.send_window_size());
        if send_stalled_by_session {
            stream.set_send_stalled_by_flow_control(true);
            self.queue_send_stalled_stream(&stream);
            return None;
        }
        effective_len = effective_len.min(self.session_send_window_size.get());
        debug_assert!(effective_len >= 0);
        // The FIN goes with the frame that carries the last byte.
        if effective_len < len {
            flags &= !DATA_FLAG_FIN;
        }
        // A request body sent after a quiet period may find the connection dead.
        if effective_len > 0 {
            self.maybe_send_preface_ping();
        }
        let effective_len_usize = effective_len as usize;
        let frame = {
            let bytes = data.span();
            self.framer()
                .create_data_frame(stream_id, &bytes[..effective_len_usize], flags)
        };
        let mut data_buffer = SpdyBuffer::from_frame(frame);
        // Consumed bytes return to the window with the peer's WINDOW_UPDATE; discarded ones here.
        if effective_len != 0 {
            self.decrease_send_window_size(effective_len);
            let weak = self.get_weak_ptr();
            data_buffer.add_consume_callback(Box::new(move |size, source| {
                if let Some(session) = weak.get() {
                    session.on_write_buffer_consumed(effective_len_usize, size, source);
                }
            }));
        }
        let end_stream = flags & DATA_FLAG_FIN == DATA_FLAG_FIN;
        Some((data_buffer, effective_len_usize, end_stream))
    }

    /// UpdateStreamPriority: `stream`'s queued writes move, and an active stream's dependencies are re-sent.
    pub fn update_stream_priority(
        &self,
        stream: &SpdyStream,
        old_priority: RequestPriority,
        new_priority: RequestPriority,
    ) {
        // The stream's priority() still answers old_priority.
        self.write_queue
            .borrow_mut()
            .change_priority_of_writes_for_stream(stream, old_priority, new_priority);
        let stream_id = stream.stream_id();
        if stream_id == 0 {
            return;
        }
        debug_assert!(self.is_stream_active(stream_id));
        let updates = self
            .priority_dependency_state
            .borrow_mut()
            .on_stream_update(
                stream_id,
                convert_request_priority_to_spdy_priority(new_priority),
            );
        for u in updates {
            debug_assert!(self.is_stream_active(u.id));
            self.enqueue_priority_frame(u.id, u.parent_stream_id, u.weight, u.exclusive);
        }
    }

    /// CloseActiveStream: closes active stream `stream_id` with `status`, without a RST_STREAM.
    pub fn close_active_stream(&self, stream_id: SpdyStreamId, status: NetError) {
        debug_assert_ne!(stream_id, 0);
        assert!(
            self.active_streams.borrow().contains_key(&stream_id),
            "stream {stream_id} is active"
        );
        self.close_active_stream_iterator(stream_id, status);
    }

    /// CloseCreatedStream: closes `stream`, which was created and not activated, with `status`.
    pub fn close_created_stream(&self, stream: &WeakPtr<SpdyStream>, status: NetError) {
        let stream = stream.get().expect("a created stream is alive");
        debug_assert_eq!(stream.stream_id(), 0);
        self.close_created_stream_iterator(&stream, status);
    }

    /// ResetStream: sends RST_STREAM for active stream `stream_id` and closes it with `error`.
    pub fn reset_stream(&self, stream_id: SpdyStreamId, error: NetError, description: &str) {
        debug_assert_ne!(stream_id, 0);
        assert!(
            self.active_streams.borrow().contains_key(&stream_id),
            "stream {stream_id} is active"
        );
        self.reset_stream_iterator(stream_id, error, description);
    }

    pub fn is_stream_active(&self, stream_id: SpdyStreamId) -> bool {
        self.active_streams.borrow().contains_key(&stream_id)
    }

    /// SendStreamWindowUpdate: a WINDOW_UPDATE for active stream `stream_id`.
    pub fn send_stream_window_update(&self, stream_id: SpdyStreamId, delta_window_size: u32) {
        let priority = self
            .active_streams
            .borrow()
            .get(&stream_id)
            .expect("a window update is for an active stream")
            .priority();
        self.send_window_update_frame(stream_id, delta_window_size, priority);
    }

    pub fn set_time_to_buffer_small_window_updates(&self, buffer_time: TimeDelta) {
        self.time_to_buffer_small_window_updates.set(buffer_time);
    }

    pub fn time_to_buffer_small_window_updates(&self) -> TimeDelta {
        self.time_to_buffer_small_window_updates.get()
    }

    pub fn is_available(&self) -> bool {
        self.availability_state.get() == AvailabilityState::Available
    }

    pub fn is_going_away(&self) -> bool {
        self.availability_state.get() == AvailabilityState::GoingAway
    }

    pub fn is_draining(&self) -> bool {
        self.availability_state.get() == AvailabilityState::Draining
    }

    fn is_draining_or_drain_pending(&self) -> bool {
        self.is_draining() || self.drain_session_pending.get()
    }

    /// CloseSessionOnError: drains with `err`, an error.
    pub fn close_session_on_error(
        &self,
        err: NetError,
        description: &str,
        force_send_go_away: bool,
    ) {
        debug_assert!(err < ERR_IO_PENDING, "a session closes on an error");
        self.do_drain_session(err, description, force_send_go_away);
    }

    /// MakeUnavailable: the session takes no new streams, and the pool hears so.
    pub fn make_unavailable(&self, error: NetError) {
        if self.availability_state.get() == AvailabilityState::Available {
            self.availability_state.set(AvailabilityState::GoingAway);
            self.error_on_unavailable.set(error);
            self.pool().make_session_unavailable(&self.get_weak_ptr());
        }
    }

    /// StartGoingAway: fails pending requests and created streams, and closes active streams past
    /// `last_good_stream_id`, with `status`.
    pub fn start_going_away(&self, last_good_stream_id: SpdyStreamId, status: NetError) {
        debug_assert!(self.availability_state.get() >= AvailabilityState::GoingAway);
        debug_assert_ne!(status, OK);
        debug_assert_ne!(status, ERR_IO_PENDING);
        self.notify_requests_of_confirmation(status);
        while let Some(pending_request) = self.get_next_pending_stream_request().get() {
            pending_request.on_request_complete_failure(status);
        }
        loop {
            let next = self
                .active_streams
                .borrow()
                .range(last_good_stream_id.saturating_add(1)..)
                .next()
                .map(|(&id, _)| id);
            let Some(stream_id) = next else { break };
            self.close_active_stream_iterator(stream_id, status);
        }
        loop {
            let first = self.created_streams.borrow().first().cloned();
            let Some(stream) = first else { break };
            self.close_created_stream_iterator(&stream, status);
        }
        let producers = self
            .write_queue
            .borrow_mut()
            .remove_pending_writes_for_streams_after(last_good_stream_id);
        drop(producers);
        self.dcheck_going_away();
        self.maybe_finish_going_away();
    }

    /// MaybeFinishGoingAway: a going-away session with no streams drains.
    pub fn maybe_finish_going_away(&self) {
        if self.active_streams.borrow().is_empty()
            && self.created_streams.borrow().is_empty()
            && self.availability_state.get() == AvailabilityState::GoingAway
            && !self.drain_session_pending.get()
        {
            self.do_drain_session(OK, "Finished going away", false);
        }
    }

    /// IsReused: whether the session has received a frame, or its socket connected and then waited idle.
    pub fn is_reused(&self) -> bool {
        let frames_received = self
            .buffered_spdy_framer
            .borrow()
            .as_ref()
            .expect("an initialized session has a framer")
            .frames_received();
        if frames_received > 0 {
            return true;
        }
        self.stream_socket_handle
            .borrow()
            .as_ref()
            .expect("an initialized session has a socket handle")
            .reuse_type()
            == SocketReuseType::UnusedIdle
    }

    /// GetLoadTimingInfo: the connection's part of `stream_id`'s timing. Only the session's first stream counts
    /// its socket as fresh and has the connect's times.
    pub fn get_load_timing_info(
        &self,
        stream_id: SpdyStreamId,
        load_timing_info: &mut LoadTimingInfo,
    ) -> bool {
        self.stream_socket_handle
            .borrow()
            .as_ref()
            .expect("an initialized session has a socket handle")
            .get_load_timing_info(stream_id != FIRST_STREAM_ID, load_timing_info)
    }

    /// GetPeerAddress: the socket's peer, or ERR_SOCKET_NOT_CONNECTED while the session has no socket.
    pub fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        match self
            .stream_socket_handle
            .borrow()
            .as_ref()
            .and_then(StreamSocketHandle::socket)
        {
            Some(socket) => socket.get_peer_address(),
            None => Err(ERR_SOCKET_NOT_CONNECTED),
        }
    }

    /// GetNegotiatedProtocol: the protocol the socket's ALPN negotiated.
    pub fn get_negotiated_protocol(&self) -> Option<NextProto> {
        self.socket().get_negotiated_protocol()
    }

    /// The runner the session posts to, which is SingleThreadTaskRunner::GetCurrentDefault for the objects on its
    /// thread.
    pub fn task_runner(&self) -> &Rc<SingleThreadTaskRunner> {
        &self.task_runner
    }

    pub fn is_active(&self) -> bool {
        !self.active_streams.borrow().is_empty() || !self.created_streams.borrow().is_empty()
    }

    pub fn was_ever_used_to_create_streams(&self) -> bool {
        self.streams_initiated_count.get() > 0
    }

    pub fn support_websocket(&self) -> bool {
        self.support_websocket.get()
    }

    pub fn is_send_stalled(&self) -> bool {
        self.session_send_window_size.get() == 0
    }

    pub fn get_weak_ptr(&self) -> WeakPtr<SpdySession> {
        self.weak_factory.get_weak_ptr()
    }

    pub fn is_broken_connection_detection_enabled(&self) -> bool {
        self.heartbeat_timer.is_running()
    }

    /// The owner's signal for a ReadIfReady that answered ERR_IO_PENDING: the socket is readable.
    pub fn on_read_ready(&self, result: NetError) {
        self.pump_read_loop(ReadState::DoRead, result);
    }

    /// The owner's signal for a Write that answered ERR_IO_PENDING: it wrote `result` bytes or failed.
    pub fn on_write_complete(&self, result: NetError) {
        self.pump_write_loop(WriteState::DoWriteComplete, result);
    }

    fn pool(&self) -> Rc<dyn SpdySessionPool> {
        self.pool
            .borrow()
            .as_ref()
            .expect("an initialized session has a pool")
            .upgrade()
            .expect("the pool outlives its sessions")
    }

    fn framer(&self) -> Rc<BufferedSpdyFramer> {
        self.buffered_spdy_framer
            .borrow()
            .clone()
            .expect("an initialized session has a framer")
    }

    fn enable_broken_connection_detection(&self, heartbeat_interval: TimeDelta) {
        let requests = self.broken_connection_detection_requests.get();
        debug_assert!(requests >= 0);
        self.broken_connection_detection_requests.set(requests + 1);
        if requests > 0 {
            return;
        }
        debug_assert!(!self.is_broken_connection_detection_enabled());
        self.heartbeat_interval.set(heartbeat_interval);
        self.start_heartbeat_timer();
    }

    fn start_heartbeat_timer(&self) {
        let weak = self.get_weak_ptr();
        self.heartbeat_timer.start(
            from_here!(),
            self.heartbeat_interval.get(),
            Box::new(move || {
                if let Some(session) = weak.get() {
                    session.maybe_check_connection_status();
                }
            }),
        );
    }

    fn initialize_internal(&self, pool: Weak<dyn SpdySessionPool>) {
        assert!(!self.in_io_loop.get());
        debug_assert_eq!(self.availability_state.get(), AvailabilityState::Available);
        debug_assert_eq!(self.read_state.get(), ReadState::DoRead);
        debug_assert_eq!(self.write_state.get(), WriteState::Idle);
        self.session_send_window_size
            .set(DEFAULT_INITIAL_WINDOW_SIZE);
        self.session_recv_window_size
            .set(DEFAULT_INITIAL_WINDOW_SIZE);
        let max_header_list_size = *self
            .initial_settings
            .get(&SETTINGS_MAX_HEADER_LIST_SIZE)
            .expect("the initial settings hold SETTINGS_MAX_HEADER_LIST_SIZE");
        let clock = SessionClock {
            task_runner: self.task_runner.clone(),
        };
        let framer = Rc::new(BufferedSpdyFramer::new(
            max_header_list_size,
            Box::new(clock),
        ));
        framer.update_header_decoder_table_size(self.max_header_table_size);
        self.buffered_spdy_framer.replace(Some(framer));
        if self.enable_sending_initial_data {
            self.send_initial_data();
        }
        self.pool.replace(Some(pool));
        let weak = self.get_weak_ptr();
        self.task_runner.post_task(
            from_here!(),
            Box::new(move || {
                if let Some(session) = weak.get() {
                    session.pump_read_loop(ReadState::DoRead, OK);
                }
            }),
        );
    }

    /// TryCreateStream: OK with a stream, ERR_IO_PENDING with the request queued at the stream limit, or an
    /// error.
    fn try_create_stream(
        &self,
        request: &WeakPtr<SpdyStreamRequest>,
    ) -> (NetError, WeakPtr<SpdyStream>) {
        let live_request = request.get().expect("a request is alive");
        if self.is_draining_or_drain_pending() {
            return (ERR_CONNECTION_CLOSED, WeakPtr::null());
        }
        if self.availability_state.get() == AvailabilityState::GoingAway {
            return (ERR_FAILED, WeakPtr::null());
        }
        if self.active_streams.borrow().len() + self.created_streams.borrow().len()
            < self.max_concurrent_streams.get()
        {
            return self.create_stream(&live_request);
        }
        let priority = live_request.priority();
        self.pending_create_stream_queues.borrow_mut()[priority as usize].push_back(
            PendingStreamRequest {
                request: request.clone(),
                queue_first_enqueued_time: self.now_ticks(),
            },
        );
        (ERR_IO_PENDING, WeakPtr::null())
    }

    fn create_stream(&self, request: &SpdyStreamRequest) -> (NetError, WeakPtr<SpdyStream>) {
        assert_eq!(self.availability_state.get(), AvailabilityState::Available);
        assert!(!self.drain_session_pending.get());
        let connected = self.socket().is_connected();
        if !connected {
            self.do_drain_session_async(
                ERR_CONNECTION_CLOSED,
                "Tried to create SPDY stream for a closed socket connection.".to_string(),
                false,
            );
            return (ERR_CONNECTION_CLOSED, WeakPtr::null());
        }
        let new_stream = SpdyStream::new(
            request.stream_type(),
            self.get_weak_ptr(),
            request.url(),
            request.priority(),
            self.stream_initial_send_window_size.get(),
            self.stream_max_recv_window_size,
            request.detect_broken_connection.get(),
            self.now(),
            self.now_ticks(),
        );
        let stream = new_stream.get_weak_ptr();
        self.insert_created_stream(new_stream);
        if request.detect_broken_connection.get() {
            self.enable_broken_connection_detection(request.heartbeat_interval.get());
        }
        (OK, stream)
    }

    /// CancelStreamRequest: removes `request`, at `priority`, from the pending queue; whether it was there.
    fn cancel_stream_request(
        &self,
        request: &WeakPtr<SpdyStreamRequest>,
        priority: RequestPriority,
    ) -> bool {
        let mut queues = self.pending_create_stream_queues.borrow_mut();
        #[cfg(debug_assertions)]
        for (i, queue) in queues.iter().enumerate() {
            if i != priority as usize {
                debug_assert!(
                    !queue.iter().any(|p| p.request.ptr_eq(request)),
                    "a request at {priority:?} is queued at priority {i}"
                );
            }
        }
        let queue = &mut queues[priority as usize];
        let Some(index) = queue.iter().position(|p| p.request.ptr_eq(request)) else {
            return false;
        };
        queue.remove(index);
        debug_assert!(
            !queue.iter().any(|p| p.request.ptr_eq(request)),
            "a request is queued once"
        );
        true
    }

    fn change_stream_request_priority(
        &self,
        request: &WeakPtr<SpdyStreamRequest>,
        old_priority: RequestPriority,
        priority: RequestPriority,
    ) {
        debug_assert_ne!(priority, old_priority);
        if self.cancel_stream_request(request, old_priority) {
            self.pending_create_stream_queues.borrow_mut()[priority as usize].push_back(
                PendingStreamRequest {
                    request: request.clone(),
                    queue_first_enqueued_time: self.now_ticks(),
                },
            );
        }
    }

    /// GetNextPendingStreamRequest: the highest-priority request queued first, removed, or null.
    fn get_next_pending_stream_request(&self) -> WeakPtr<SpdyStreamRequest> {
        for j in (MINIMUM_PRIORITY as usize..=MAXIMUM_PRIORITY as usize).rev() {
            let pending_request = self.pending_create_stream_queues.borrow_mut()[j].pop_front();
            let Some(pending_request) = pending_request else {
                continue;
            };
            let request = pending_request
                .request
                .get()
                .expect("a cancelled request leaves the queue");
            request
                .max_stream_limit_pending_delay
                .set(self.now_ticks() - pending_request.queue_first_enqueued_time);
            return pending_request.request;
        }
        WeakPtr::null()
    }

    /// ProcessPendingStreamRequests: completes, in posted tasks, as many queued requests as the limit allows.
    fn process_pending_stream_requests(&self) {
        if self.availability_state.get() != AvailabilityState::Available {
            return;
        }
        let in_use = self.active_streams.borrow().len() + self.created_streams.borrow().len();
        let max_requests_to_process = self.max_concurrent_streams.get().saturating_sub(in_use);
        for _ in 0..max_requests_to_process {
            let pending_request = self.get_next_pending_stream_request();
            if pending_request.get().is_none() {
                break;
            }
            // The request completes asynchronously, as a pending request always does.
            let weak = self.get_weak_ptr();
            self.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(session) = weak.get() {
                        session.complete_stream_request(&pending_request);
                    }
                }),
            );
        }
    }

    fn close_active_stream_iterator(&self, stream_id: SpdyStreamId, status: NetError) {
        let owned_stream = self
            .active_streams
            .borrow_mut()
            .remove(&stream_id)
            .expect("the stream is active");
        self.priority_dependency_state
            .borrow_mut()
            .on_stream_destruction(owned_stream.stream_id());
        self.delete_stream(owned_stream, status);
    }

    fn close_created_stream_iterator(&self, stream: &Rc<SpdyStream>, status: NetError) {
        let owned_stream = {
            let mut created = self.created_streams.borrow_mut();
            let index = created
                .iter()
                .position(|s| Rc::ptr_eq(s, stream))
                .expect("the stream is created");
            created.remove(index)
        };
        self.delete_stream(owned_stream, status);
    }

    fn reset_stream_iterator(&self, stream_id: SpdyStreamId, error: NetError, description: &str) {
        // Send the RST_STREAM before closing the stream, whose delegate may write.
        let error_code = match error {
            ERR_FAILED => SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR,
            ERR_ABORTED => SpdyErrorCode::ERROR_CODE_CANCEL,
            ERR_HTTP2_FLOW_CONTROL_ERROR => SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
            ERR_TIMED_OUT => SpdyErrorCode::ERROR_CODE_REFUSED_STREAM,
            ERR_HTTP2_STREAM_CLOSED => SpdyErrorCode::ERROR_CODE_STREAM_CLOSED,
            _ => SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        };
        let priority = self
            .active_streams
            .borrow()
            .get(&stream_id)
            .expect("the stream is active")
            .priority();
        self.enqueue_reset_stream_frame(stream_id, priority, error_code, description);
        // Enqueueing the RST_STREAM can drain the session, which closes the stream.
        if !self.active_streams.borrow().contains_key(&stream_id) {
            return;
        }
        self.close_active_stream_iterator(stream_id, error);
    }

    fn enqueue_reset_stream_frame(
        &self,
        stream_id: SpdyStreamId,
        priority: RequestPriority,
        error_code: SpdyErrorCode,
        _description: &str,
    ) {
        debug_assert_ne!(stream_id, 0);
        let rst_frame = self.framer().create_rst_stream(stream_id, error_code);
        self.enqueue_session_write(priority, SpdyFrameType::RST_STREAM, rst_frame);
    }

    fn enqueue_priority_frame(
        &self,
        stream_id: SpdyStreamId,
        dependency_id: SpdyStreamId,
        weight: i32,
        exclusive: bool,
    ) {
        let frame = self
            .framer()
            .create_priority(stream_id, dependency_id, weight, exclusive);
        self.enqueue_write(
            RequestPriority::Highest,
            SpdyFrameType::PRIORITY,
            Box::new(SimpleBufferProducer::new(SpdyBuffer::from_frame(frame))),
            WeakPtr::null(),
        );
    }

    fn pump_read_loop(&self, expected_read_state: ReadState, result: NetError) {
        assert!(!self.in_io_loop.get());
        if self.is_draining_or_drain_pending() {
            return;
        }
        let _ = self.do_read_loop(expected_read_state, result);
    }

    fn do_read_loop(&self, expected_read_state: ReadState, mut result: NetError) -> NetError {
        assert!(!self.in_io_loop.get());
        assert_eq!(self.read_state.get(), expected_read_state);
        self.in_io_loop.set(true);
        let mut bytes_read_without_yielding = 0;
        let yield_after_time =
            (self.time_func)() + TimeDelta::from_milliseconds(YIELD_AFTER_DURATION_MILLISECONDS);
        // Loop until the session is draining, the read blocks, or the read limit is reached.
        loop {
            match self.read_state.get() {
                ReadState::DoRead => {
                    assert_eq!(result, OK, "a readable socket signals OK");
                    result = self.do_read();
                }
                ReadState::DoReadComplete => {
                    if result > 0 {
                        bytes_read_without_yielding += result;
                    }
                    result = self.do_read_complete(result);
                }
            }
            if self.is_draining_or_drain_pending() {
                break;
            }
            if result == ERR_IO_PENDING {
                break;
            }
            if self.read_state.get() == ReadState::DoRead
                && (bytes_read_without_yielding > YIELD_AFTER_BYTES_READ
                    || (self.time_func)() > yield_after_time)
            {
                let weak = self.get_weak_ptr();
                self.task_runner.post_task(
                    from_here!(),
                    Box::new(move || {
                        if let Some(session) = weak.get() {
                            session.pump_read_loop(ReadState::DoRead, OK);
                        }
                    }),
                );
                result = ERR_IO_PENDING;
                break;
            }
        }
        assert!(self.in_io_loop.get());
        self.in_io_loop.set(false);
        result
    }

    fn do_read(&self) -> NetError {
        debug_assert!(self.read_buffer.borrow().is_none());
        assert!(self.in_io_loop.get());
        self.read_state.set(ReadState::DoReadComplete);
        let mut read_buffer = vec![0u8; READ_BUFFER_SIZE];
        let rv = self.socket().read_if_ready(&mut read_buffer);
        if rv == ERR_IO_PENDING {
            self.read_state.set(ReadState::DoRead);
            return rv;
        }
        self.read_buffer.replace(Some(read_buffer));
        rv
    }

    fn do_read_complete(&self, result: NetError) -> NetError {
        assert!(self.in_io_loop.get());
        let read_buffer = self
            .read_buffer
            .take()
            .expect("a completed read filled the buffer");
        if result == 0 {
            self.do_drain_session(ERR_CONNECTION_CLOSED, "Connection closed", false);
            return ERR_CONNECTION_CLOSED;
        }
        if result < 0 {
            self.do_drain_session(
                result,
                &format!("Error {} reading from socket.", -result),
                false,
            );
            return result;
        }
        let result = usize::try_from(result).expect("a read's count is positive");
        assert!(result <= READ_BUFFER_SIZE);
        self.last_read_time.set((self.time_func)());
        let framer = self.framer();
        let mut available_data = &read_buffer[..result];
        while !available_data.is_empty() {
            let bytes_processed = framer.process_input(available_data, &mut SessionVisitor(self));
            available_data = &available_data[bytes_processed..];
            if self.is_draining_or_drain_pending() {
                return ERR_CONNECTION_CLOSED;
            }
            debug_assert_eq!(framer.spdy_framer_error(), SpdyFramerError::SPDY_NO_ERROR);
        }
        self.read_state.set(ReadState::DoRead);
        OK
    }

    fn pump_write_loop(&self, expected_write_state: WriteState, result: NetError) {
        assert!(!self.in_io_loop.get());
        debug_assert_eq!(self.write_state.get(), expected_write_state);
        let _ = self.do_write_loop(expected_write_state, result);
        if self.availability_state.get() == AvailabilityState::Draining
            && self.in_flight_write.borrow().is_none()
            && self.write_queue.borrow().is_empty()
        {
            // The pool destroys the session.
            self.pool().remove_unavailable_session(&self.get_weak_ptr());
        }
    }

    fn maybe_post_write_loop(&self) {
        if self.write_state.get() == WriteState::Idle {
            assert!(self.in_flight_write.borrow().is_none());
            self.write_state.set(WriteState::DoWrite);
            let weak = self.get_weak_ptr();
            self.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(session) = weak.get() {
                        session.pump_write_loop(WriteState::DoWrite, OK);
                    }
                }),
            );
        }
    }

    fn do_write_loop(&self, expected_write_state: WriteState, mut result: NetError) -> NetError {
        assert!(!self.in_io_loop.get());
        debug_assert_ne!(self.write_state.get(), WriteState::Idle);
        debug_assert_eq!(self.write_state.get(), expected_write_state);
        self.in_io_loop.set(true);
        loop {
            match self.write_state.get() {
                WriteState::DoWrite => {
                    debug_assert_eq!(result, OK);
                    result = self.do_write();
                }
                WriteState::DoWriteComplete => {
                    result = self.do_write_complete(result);
                }
                WriteState::Idle => unreachable!("the write loop runs with a write state"),
            }
            if self.write_state.get() == WriteState::Idle {
                debug_assert_eq!(result, ERR_IO_PENDING);
                break;
            }
            if result == ERR_IO_PENDING {
                break;
            }
        }
        assert!(self.in_io_loop.get());
        self.in_io_loop.set(false);
        result
    }

    fn do_write(&self) -> NetError {
        assert!(self.in_io_loop.get());
        if let Some(in_flight) = self.in_flight_write.borrow().as_ref() {
            debug_assert!(in_flight.get_remaining_size() > 0);
        }
        if self.in_flight_write.borrow().is_none() {
            let Some((frame_type, producer, stream)) = self.write_queue.borrow_mut().dequeue()
            else {
                self.write_state.set(WriteState::Idle);
                return ERR_IO_PENDING;
            };
            let live_stream = stream.get();
            if let Some(stream) = &live_stream {
                assert!(
                    !stream.is_closed(),
                    "a closed stream's writes leave the queue"
                );
            }
            // A stream's HEADERS activates it: its id is assigned in write order.
            if frame_type == SpdyFrameType::HEADERS {
                let stream = live_stream.as_ref().expect("HEADERS have a stream");
                assert_eq!(stream.stream_id(), 0);
                let owned_stream = self.activate_created_stream(stream);
                self.insert_activated_stream(owned_stream);
                if self.stream_hi_water_mark.get() > LAST_STREAM_ID {
                    assert_eq!(stream.stream_id(), LAST_STREAM_ID);
                    // The stream id space is used up; no more streams.
                    self.make_unavailable(ERR_HTTP2_PROTOCOL_ERROR);
                    self.start_going_away(LAST_STREAM_ID, ERR_HTTP2_PROTOCOL_ERROR);
                }
            }
            let buffer = producer.produce_buffer();
            self.in_flight_write_frame_type.set(frame_type);
            self.in_flight_write_frame_size
                .set(buffer.get_remaining_size());
            debug_assert!(self.in_flight_write_frame_size.get() >= FRAME_MINIMUM_SIZE);
            self.in_flight_write.replace(Some(buffer));
            self.in_flight_write_stream.replace(stream);
        }
        self.write_state.set(WriteState::DoWriteComplete);
        let write_io_buffer = self
            .in_flight_write
            .borrow()
            .as_ref()
            .expect("a write is in flight")
            .get_io_buffer_for_remaining_data();
        self.socket().write(write_io_buffer.span())
    }

    fn do_write_complete(&self, result: NetError) -> NetError {
        assert!(self.in_io_loop.get());
        debug_assert_ne!(result, ERR_IO_PENDING);
        debug_assert!(
            self.in_flight_write
                .borrow()
                .as_ref()
                .is_some_and(|w| w.get_remaining_size() > 0)
        );
        if result < 0 {
            let discarded = self.in_flight_write.take();
            self.in_flight_write_frame_type.set(SpdyFrameType::DATA);
            self.in_flight_write_frame_size.set(0);
            self.in_flight_write_stream.replace(WeakPtr::null());
            self.write_state.set(WriteState::DoWrite);
            drop(discarded);
            self.do_drain_session(result, "Write error", false);
            return OK;
        }
        let written = usize::try_from(result).expect("a write's count is not negative");
        if written > 0 {
            let remaining = {
                let mut in_flight = self.in_flight_write.borrow_mut();
                let in_flight = in_flight.as_mut().expect("a write is in flight");
                debug_assert!(written <= in_flight.get_remaining_size());
                in_flight.consume(written);
                in_flight.get_remaining_size()
            };
            let stream = self.in_flight_write_stream.borrow().get();
            if let Some(stream) = &stream {
                stream.add_raw_sent_bytes(written);
            }
            if remaining == 0 {
                if let Some(stream) = stream {
                    debug_assert!(self.in_flight_write_frame_size.get() > 0);
                    stream.on_frame_write_complete(
                        self.in_flight_write_frame_type.get(),
                        self.in_flight_write_frame_size.get(),
                    );
                }
                let done = self.in_flight_write.take();
                self.in_flight_write_frame_type.set(SpdyFrameType::DATA);
                self.in_flight_write_frame_size.set(0);
                self.in_flight_write_stream.replace(WeakPtr::null());
                drop(done);
            }
        }
        self.write_state.set(WriteState::DoWrite);
        OK
    }

    fn notify_requests_of_confirmation(&self, rv: NetError) {
        let callbacks = self.waiting_for_confirmation_callbacks.take();
        for callback in callbacks {
            self.task_runner
                .post_task(from_here!(), Box::new(move || callback(rv)));
        }
        self.in_confirm_handshake.set(false);
    }

    /// SendInitialData: the connection preface, SETTINGS and the session's WINDOW_UPDATE, as one write.
    fn send_initial_data(&self) {
        debug_assert!(self.enable_sending_initial_data);
        let mut settings_map = SettingsMap::new();
        for (&id, &value) in &self.initial_settings {
            if !is_spdy_setting_at_default_initial_value(id, value) {
                settings_map.insert(id, value);
            }
        }
        // Named residual. Not covered: SETTINGS GREASE (an identifier of the form 0x?a?a and a random value),
        // which Chrome sends only under its off-by-default enable_http2_settings_grease. Next diff: the setting
        // over the stack's random source. Absence shows as a panic here when the option is set.
        assert!(
            !self.enable_http2_settings_grease,
            "SETTINGS GREASE is not built"
        );
        let framer = self.framer();
        let settings_frame = framer.create_settings(&settings_map);
        debug_assert!(
            self.session_max_recv_window_size.get() >= self.session_recv_window_size.get()
        );
        debug_assert!(self.session_recv_window_size.get() >= 0);
        debug_assert_eq!(0, self.session_unacked_recv_window_bytes.get());
        let mut window_update_frame = None;
        if self.session_max_recv_window_size.get() > self.session_recv_window_size.get() {
            let delta_window_size =
                self.session_max_recv_window_size.get() - self.session_recv_window_size.get();
            self.session_recv_window_size
                .set(self.session_recv_window_size.get() + delta_window_size);
            self.last_recv_window_update.set(self.now_ticks());
            self.session_unacked_recv_window_bytes
                .set(self.session_unacked_recv_window_bytes.get() + delta_window_size);
            window_update_frame = Some(
                framer.create_window_update(
                    SESSION_FLOW_CONTROL_STREAM_ID,
                    u32::try_from(self.session_unacked_recv_window_bytes.get())
                        .expect("the update is positive"),
                ),
            );
            self.session_unacked_recv_window_bytes.set(0);
        }
        let mut initial_frame = HTTP2_CONNECTION_HEADER_PREFIX.to_vec();
        initial_frame.extend_from_slice(settings_frame.data());
        if let Some(window_update_frame) = &window_update_frame {
            initial_frame.extend_from_slice(window_update_frame.data());
        }
        self.enqueue_session_write(
            RequestPriority::Highest,
            SpdyFrameType::SETTINGS,
            SpdySerializedFrame::new(initial_frame),
        );
    }

    /// HandleSetting: one parameter of the peer's SETTINGS (RFC 9113 §6.5.2 Defined Settings), or of ALPS data.
    fn handle_setting(&self, id: u32, value: u32) {
        let Ok(id) = SpdySettingsId::try_from(id) else {
            return;
        };
        match id {
            SETTINGS_HEADER_TABLE_SIZE => self.framer().update_header_encoder_table_size(value),
            SETTINGS_MAX_CONCURRENT_STREAMS => {
                self.max_concurrent_streams
                    .set((value as usize).min(MAX_CONCURRENT_STREAM_LIMIT));
                self.process_pending_stream_requests();
            }
            SETTINGS_INITIAL_WINDOW_SIZE => {
                let Ok(value) = i32::try_from(value) else {
                    return;
                };
                // RFC 9113 §6.9.2: the change applies to every stream's window.
                let delta_window_size = value - self.stream_initial_send_window_size.get();
                self.stream_initial_send_window_size.set(value);
                self.update_streams_send_window_size(delta_window_size);
            }
            SETTINGS_ENABLE_CONNECT_PROTOCOL => {
                if (value != 0 && value != 1) || (self.support_websocket.get() && value == 0) {
                    self.do_drain_session(
                        ERR_HTTP2_PROTOCOL_ERROR,
                        "Invalid value for spdy::SETTINGS_ENABLE_CONNECT_PROTOCOL.",
                        false,
                    );
                    return;
                }
                if value == 1 {
                    self.support_websocket.set(true);
                }
            }
            SETTINGS_DEPRECATE_HTTP2_PRIORITIES => {
                if value != 0 && value != 1 {
                    self.do_drain_session(
                        ERR_HTTP2_PROTOCOL_ERROR,
                        "Invalid value for spdy::SETTINGS_DEPRECATE_HTTP2_PRIORITIES.",
                        false,
                    );
                    return;
                }
                if self.settings_frame_received.get() {
                    if value != u32::from(self.deprecate_http2_priorities.get()) {
                        self.do_drain_session(
                            ERR_HTTP2_PROTOCOL_ERROR,
                            "spdy::SETTINGS_DEPRECATE_HTTP2_PRIORITIES value changed after first \
                             SETTINGS frame.",
                            false,
                        );
                    }
                } else if value == 1 {
                    self.deprecate_http2_priorities.set(true);
                }
            }
            _ => {}
        }
    }

    fn update_streams_send_window_size(&self, delta_window_size: i32) {
        let active: Vec<Rc<SpdyStream>> = self.active_streams.borrow().values().cloned().collect();
        let created: Vec<Rc<SpdyStream>> = self.created_streams.borrow().clone();
        for stream in active.iter().chain(created.iter()) {
            if !stream.adjust_send_window_size(delta_window_size) {
                self.do_drain_session(
                    ERR_HTTP2_FLOW_CONTROL_ERROR,
                    &format!(
                        "New spdy::SETTINGS_INITIAL_WINDOW_SIZE value overflows flow control \
                         window of stream {}.",
                        stream.stream_id()
                    ),
                    false,
                );
                return;
            }
        }
    }

    /// MaybeCheckConnectionStatus: the default network is active everywhere this runs.
    fn maybe_check_connection_status(&self) {
        self.check_connection_status();
    }

    fn check_connection_status(&self) {
        self.maybe_send_preface_ping();
        // The next check.
        self.start_heartbeat_timer();
    }

    /// MaybeSendPrefacePing: a PING before a request on a connection quiet past the at-risk time.
    fn maybe_send_preface_ping(&self) {
        if self.ping_in_flight.get()
            || self.check_ping_status_pending.get()
            || !self.enable_ping_based_connection_checking
        {
            return;
        }
        if (self.time_func)()
            > self.last_read_time.get() + self.connection_at_risk_of_loss_time.get()
        {
            self.write_ping_frame(self.next_ping_id.get(), false);
        }
    }

    fn send_window_update_frame(
        &self,
        stream_id: SpdyStreamId,
        delta_window_size: u32,
        priority: RequestPriority,
    ) {
        if let Some(stream) = self.active_streams.borrow().get(&stream_id) {
            assert_eq!(stream.stream_id(), stream_id);
        } else {
            assert_eq!(stream_id, SESSION_FLOW_CONTROL_STREAM_ID);
        }
        let window_update_frame = self
            .framer()
            .create_window_update(stream_id, delta_window_size);
        self.enqueue_session_write(priority, SpdyFrameType::WINDOW_UPDATE, window_update_frame);
    }

    fn write_ping_frame(&self, unique_id: SpdyPingId, is_ack: bool) {
        let ping_frame = self.framer().create_ping_frame(unique_id, is_ack);
        self.enqueue_session_write(RequestPriority::Highest, SpdyFrameType::PING, ping_frame);
        if !is_ack {
            debug_assert!(!self.ping_in_flight.get());
            self.ping_in_flight.set(true);
            self.next_ping_id.set(self.next_ping_id.get() + 1);
            self.plan_to_check_ping_status();
            self.last_ping_sent_time.set((self.time_func)());
        }
    }

    fn plan_to_check_ping_status(&self) {
        if self.check_ping_status_pending.get() {
            return;
        }
        self.check_ping_status_pending.set(true);
        self.post_check_ping_status((self.time_func)(), self.hung_interval);
    }

    fn post_check_ping_status(&self, last_check_time: TimeTicks, delay: TimeDelta) {
        let weak = self.get_weak_ptr();
        self.task_runner.post_delayed_task(
            from_here!(),
            Box::new(move || {
                if let Some(session) = weak.get() {
                    session.check_ping_status(last_check_time);
                }
            }),
            delay,
        );
    }

    /// CheckPingStatus: a ping unanswered past the hung interval drains the session.
    fn check_ping_status(&self, last_check_time: TimeTicks) {
        assert!(!self.in_io_loop.get());
        debug_assert!(self.check_ping_status_pending.get());
        if !self.ping_in_flight.get() {
            // The ping was answered.
            self.check_ping_status_pending.set(false);
            return;
        }
        let now = (self.time_func)();
        if now > self.last_read_time.get() + self.hung_interval
            || self.last_read_time.get() < last_check_time
        {
            self.check_ping_status_pending.set(false);
            self.do_drain_session(ERR_HTTP2_PING_FAILED, "Failed ping.", false);
            return;
        }
        // Check again at the hung interval after the last read.
        let delay = self.last_read_time.get() + self.hung_interval - now;
        self.post_check_ping_status(now, delay);
    }

    fn get_new_stream_id(&self) -> SpdyStreamId {
        let id = self.stream_hi_water_mark.get();
        assert!(id <= LAST_STREAM_ID);
        self.stream_hi_water_mark.set(id + 2);
        id
    }

    /// EnqueueSessionWrite: a frame of the session's own, which counts against the capped-frame limit.
    fn enqueue_session_write(
        &self,
        priority: RequestPriority,
        frame_type: SpdyFrameType,
        frame: SpdySerializedFrame,
    ) {
        debug_assert!(
            is_spdy_frame_type_write_capped(frame_type),
            "a session write is of a capped type"
        );
        if self.write_queue.borrow().num_queued_capped_frames()
            > self.session_max_queued_capped_frames as usize
        {
            self.do_drain_session_async(
                ERR_CONNECTION_CLOSED,
                "Exceeded max queued capped frames".to_string(),
                false,
            );
            return;
        }
        self.enqueue_write(
            priority,
            frame_type,
            Box::new(SimpleBufferProducer::new(SpdyBuffer::from_frame(frame))),
            WeakPtr::null(),
        );
        if let Some(greased) = &self.greased_http2_frame
            && frame_type == SpdyFrameType::SETTINGS
        {
            self.enqueue_write(
                priority,
                SpdyFrameType(greased.frame_type),
                Box::new(GreasedBufferProducer {
                    stream: WeakPtr::null(),
                    greased_http2_frame: greased.clone(),
                    buffered_spdy_framer: self.framer(),
                }),
                WeakPtr::null(),
            );
        }
    }

    fn enqueue_write(
        &self,
        priority: RequestPriority,
        frame_type: SpdyFrameType,
        producer: Box<dyn SpdyBufferProducer>,
        stream: WeakPtr<SpdyStream>,
    ) {
        if self.availability_state.get() == AvailabilityState::Draining {
            return;
        }
        self.write_queue
            .borrow_mut()
            .enqueue(priority, frame_type, producer, stream);
        self.maybe_post_write_loop();
    }

    fn insert_created_stream(&self, stream: Rc<SpdyStream>) {
        assert_eq!(stream.stream_id(), 0);
        let mut created = self.created_streams.borrow_mut();
        assert!(!created.iter().any(|s| Rc::ptr_eq(s, &stream)));
        created.push(stream);
    }

    fn activate_created_stream(&self, stream: &SpdyStream) -> Rc<SpdyStream> {
        assert_eq!(stream.stream_id(), 0);
        let mut created = self.created_streams.borrow_mut();
        let index = created
            .iter()
            .position(|s| std::ptr::eq(Rc::as_ptr(s), stream))
            .expect("the stream is created");
        stream.set_stream_id(self.get_new_stream_id());
        created.remove(index)
    }

    fn insert_activated_stream(&self, stream: Rc<SpdyStream>) {
        let stream_id = stream.stream_id();
        assert_ne!(stream_id, 0);
        let previous = self.active_streams.borrow_mut().insert(stream_id, stream);
        assert!(previous.is_none(), "stream {stream_id} is activated once");
    }

    /// DeleteStream: the stream, removed from its map, closes and is destroyed. A going-away session left with no
    /// stream drains before the pending requests are read, so none is popped by a session about to drain. The
    /// session owns its socket, so no socket pool stalled on it drains it here.
    fn delete_stream(&self, stream: Rc<SpdyStream>, status: NetError) {
        let in_flight = self.in_flight_write_stream.borrow().get();
        if in_flight.is_some_and(|s| Rc::ptr_eq(&s, &stream)) {
            self.in_flight_write_stream.replace(WeakPtr::null());
        }
        let producers = self
            .write_queue
            .borrow_mut()
            .remove_pending_writes_for_stream(&stream);
        drop(producers);
        if stream.detect_broken_connection() {
            self.maybe_disable_broken_connection_detection();
        }
        stream.on_close(status);
        self.maybe_finish_going_away();
        if self.availability_state.get() == AvailabilityState::Available {
            self.process_pending_stream_requests();
        }
        stream.destroy();
    }

    fn dcheck_going_away(&self) {
        debug_assert!(self.availability_state.get() >= AvailabilityState::GoingAway);
        debug_assert!(
            self.pending_create_stream_queues
                .borrow()
                .iter()
                .all(VecDeque::is_empty)
        );
        debug_assert!(self.created_streams.borrow().is_empty());
    }

    fn dcheck_draining(&self) {
        self.dcheck_going_away();
        debug_assert_eq!(self.availability_state.get(), AvailabilityState::Draining);
        debug_assert!(self.active_streams.borrow().is_empty());
    }

    /// DoDrainSession: the session stops taking streams, fails its streams with `err`, sends GOAWAY unless the
    /// error is one the peer caused or already knows, and writes what is queued.
    fn do_drain_session(&self, err: NetError, _description: &str, force_send_go_away: bool) {
        self.drain_session_pending.set(false);
        if self.availability_state.get() == AvailabilityState::Draining {
            return;
        }
        self.make_unavailable(err);
        // The server requires HTTP/1.1 of later connections.
        if err == ERR_HTTP_1_1_REQUIRED {
            let host_port_pair = self.spdy_session_key.host_port_pair();
            self.http_server_properties.set_http11_required(
                &SchemeHostPort::new(HTTPS_SCHEME, host_port_pair.host(), host_port_pair.port()),
                self.spdy_session_key.network_anonymization_key(),
            );
        }
        if force_send_go_away
            || (err != OK
                && err != ERR_ABORTED
                && err != ERR_NETWORK_CHANGED
                && err != ERR_SOCKET_NOT_CONNECTED
                && err != ERR_HTTP_1_1_REQUIRED
                && err != ERR_CONNECTION_CLOSED
                && err != ERR_CONNECTION_RESET)
        {
            let goaway_ir =
                SpdyGoAwayIR::new(0, map_net_error_to_go_away_status(err), _description);
            let frame = self.framer().serialize_frame(&goaway_ir);
            self.enqueue_session_write(RequestPriority::Highest, SpdyFrameType::GOAWAY, frame);
        }
        self.availability_state.set(AvailabilityState::Draining);
        self.error_on_close.set(err);
        if err == OK {
            self.dcheck_going_away();
        } else {
            self.start_going_away(0, err);
        }
        self.dcheck_draining();
        self.maybe_post_write_loop();
    }

    /// DoDrainSessionAsync: the session is unavailable now, and drains in a posted task, so a caller with a
    /// stream's consumer on the stack fails no other stream or request under it.
    fn do_drain_session_async(&self, err: NetError, description: String, force_send_go_away: bool) {
        if self.is_draining_or_drain_pending() {
            return;
        }
        self.make_unavailable(err);
        self.drain_session_pending.set(true);
        let weak = self.get_weak_ptr();
        self.task_runner.post_task(
            from_here!(),
            Box::new(move || {
                if let Some(session) = weak.get() {
                    session.do_drain_session(err, &description, force_send_go_away);
                }
            }),
        );
    }

    fn complete_stream_request(&self, pending_request: &WeakPtr<SpdyStreamRequest>) {
        // The request was cancelled meanwhile.
        if pending_request.get().is_none() {
            return;
        }
        let (rv, stream) = self.try_create_stream(pending_request);
        let request = pending_request.get().expect("the request is alive");
        if rv == OK {
            debug_assert!(stream.get().is_some());
            request.on_request_complete_success(stream);
            return;
        }
        debug_assert!(stream.get().is_none());
        if rv != ERR_IO_PENDING {
            request.on_request_complete_failure(rv);
        }
    }

    fn on_error(&self, spdy_framer_error: SpdyFramerError) {
        assert!(self.in_io_loop.get());
        let description = format!(
            "Framer error: {} ({}).",
            spdy_framer_error as i32,
            crate::quiche::http2::core::http2_frame_decoder_adapter::Http2DecoderAdapter::spdy_framer_error_to_string(
                spdy_framer_error
            )
        );
        self.do_drain_session(
            map_framer_error_to_net_error(spdy_framer_error),
            &description,
            false,
        );
    }

    fn on_stream_error(&self, stream_id: SpdyStreamId, description: &str) {
        assert!(self.in_io_loop.get());
        if !self.active_streams.borrow().contains_key(&stream_id) {
            // The stream may have been cancelled meanwhile.
            self.enqueue_reset_stream_frame(
                stream_id,
                RequestPriority::Idle,
                SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
                description,
            );
            return;
        }
        self.reset_stream_iterator(stream_id, ERR_HTTP2_PROTOCOL_ERROR, description);
    }

    fn on_ping(&self, unique_id: SpdyPingId, is_ack: bool) {
        assert!(self.in_io_loop.get());
        // The peer's ping is answered with the same id.
        if !is_ack {
            self.write_ping_frame(unique_id, true);
            return;
        }
        if !self.ping_in_flight.get() {
            self.do_drain_session(ERR_HTTP2_PROTOCOL_ERROR, "Unexpected PING ACK.", false);
            return;
        }
        self.ping_in_flight.set(false);
    }

    fn on_rst_stream(&self, stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        assert!(self.in_io_loop.get());
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            // The stream may have been cancelled meanwhile.
            return;
        };
        assert_eq!(stream.stream_id(), stream_id);
        if stream.is_remote_closed() {
            // RFC 9113 §8.1: a server may reset a stream whose response it finished with NO_ERROR.
            if error_code == SpdyErrorCode::ERROR_CODE_NO_ERROR {
                self.close_active_stream_iterator(stream_id, OK);
                return;
            }
            // A redirect or error response reset with CANCEL or STREAM_CLOSED is complete.
            if error_code == SpdyErrorCode::ERROR_CODE_CANCEL
                || error_code == SpdyErrorCode::ERROR_CODE_STREAM_CLOSED
            {
                let status = stream
                    .response_headers()
                    .find(HTTP2_STATUS_HEADER)
                    .map(|(_, v)| {
                        crate::base::string_number_conversions::string_to_int(
                            &String::from_utf8_lossy(v),
                        )
                    });
                if let Some((status, true)) = status
                    && status >= 300
                {
                    self.close_active_stream_iterator(stream_id, OK);
                    return;
                }
            }
        }
        if error_code == SpdyErrorCode::ERROR_CODE_NO_ERROR {
            self.close_active_stream_iterator(stream_id, ERR_HTTP2_RST_STREAM_NO_ERROR_RECEIVED);
        } else if error_code == SpdyErrorCode::ERROR_CODE_REFUSED_STREAM {
            self.close_active_stream_iterator(stream_id, ERR_HTTP2_SERVER_REFUSED_STREAM);
        } else if error_code == SpdyErrorCode::ERROR_CODE_HTTP_1_1_REQUIRED {
            // The session closes so that the request can be retried over HTTP/1.1.
            self.do_drain_session(
                ERR_HTTP_1_1_REQUIRED,
                "HTTP_1_1_REQUIRED for stream.",
                false,
            );
        } else {
            self.close_active_stream_iterator(stream_id, ERR_HTTP2_PROTOCOL_ERROR);
        }
    }

    /// OnAltSvc: an ALTSVC frame (RFC 7838 §4). On stream 0 it names its origin, which must be https and one the
    /// connection may serve; on another stream it names none and is for that stream's https origin. A proxy
    /// session is authoritative for no tunnelled stream's origin, so only its stream 0 is read.
    ///
    /// Named residual. Not covered: CanPool, VerifyDomainAuthentication and HasAcceptableTransportSecurity
    /// (TransportSecurityState, the certificate's status, client certificates), so a stream-0 frame with a valid
    /// https origin is not read; pooled aliases and CloseOneIdleConnection. Next
    /// diff: CanPool with TransportSecurityState. Its absence shows as an origin's stream-0 ALTSVC frame never
    /// moving its next request to HTTP/3, where Chrome's does.
    fn on_alt_svc(
        &self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        if self.spdy_session_key.session_usage() == SessionUsage::Proxy && stream_id != 0 {
            return;
        }
        // Alternative services outlive the connection, so one whose certificate has an error, a bypassed one
        // included, states none.
        let ssl_info = MultiplexedSession::get_ssl_info(self);
        if !ssl_info.is_some_and(|i| i.is_valid() && !is_cert_status_error(i.cert_status)) {
            return;
        }
        if stream_id == 0 {
            if origin.is_empty() {
                return;
            }
            let gurl = Gurl::from_bytes(origin);
            if !gurl.is_valid() || gurl.host().is_empty() || !gurl.scheme_is(HTTPS_SCHEME) {
                return;
            }
            // The residual above: CanPool would decide here.
            return;
        }
        if !origin.is_empty() {
            return;
        }
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            return;
        };
        let gurl = stream.url();
        if !gurl.scheme_is(HTTPS_SCHEME) {
            return;
        }
        let scheme_host_port = SchemeHostPort::from_url(gurl);
        self.http_server_properties.set_alternative_services(
            &scheme_host_port,
            self.spdy_session_key.network_anonymization_key(),
            &process_alternative_services(
                altsvc_vector,
                self.is_http2_enabled,
                self.is_quic_enabled,
                &self.quic_supported_versions,
                self.task_runner.now(),
            ),
        );
    }

    /// The key the session is pooled by.
    pub fn spdy_session_key(&self) -> &SpdySessionKey {
        &self.spdy_session_key
    }

    fn on_go_away(
        &self,
        last_accepted_stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
        _debug_data: &[u8],
    ) {
        assert!(self.in_io_loop.get());
        let net_error = match error_code {
            SpdyErrorCode::ERROR_CODE_HTTP_1_1_REQUIRED => ERR_HTTP_1_1_REQUIRED,
            SpdyErrorCode::ERROR_CODE_NO_ERROR => ERR_HTTP2_SERVER_REFUSED_STREAM,
            _ => ERR_HTTP2_PROTOCOL_ERROR,
        };
        self.make_unavailable(net_error);
        if net_error == ERR_HTTP_1_1_REQUIRED {
            // The request will be retried over HTTP/1.1.
            self.do_drain_session(net_error, "HTTP_1_1_REQUIRED for stream.", false);
        } else {
            self.start_going_away(last_accepted_stream_id, net_error);
        }
        // This is to handle the case when we already don't have any active streams.
        self.maybe_finish_going_away();
    }

    fn on_data_frame_header(&self, stream_id: SpdyStreamId, _length: usize, _fin: bool) {
        assert!(self.in_io_loop.get());
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            return;
        };
        assert_eq!(stream.stream_id(), stream_id);
        stream.add_raw_received_bytes(
            crate::quiche::http2::core::spdy_protocol::DATA_FRAME_MINIMUM_SIZE,
        );
    }

    fn on_stream_frame_data(&self, stream_id: SpdyStreamId, data: &[u8]) {
        assert!(self.in_io_loop.get());
        debug_assert!(data.len() < 1 << 24);
        // The session's window counts the data whether or not its stream is still active.
        let mut buffer = None;
        if !data.is_empty() {
            assert!(data.len() <= READ_BUFFER_SIZE);
            let mut data_buffer = SpdyBuffer::new(data);
            self.decrease_recv_window_size(i32::try_from(data.len()).expect("a read fits an int"));
            let weak = self.get_weak_ptr();
            data_buffer.add_consume_callback(Box::new(move |size, source| {
                if let Some(session) = weak.get() {
                    session.on_read_buffer_consumed(size, source);
                }
            }));
            buffer = Some(data_buffer);
        }
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            return;
        };
        assert_eq!(stream.stream_id(), stream_id);
        stream.add_raw_received_bytes(data.len());
        stream.on_data_received(buffer);
    }

    fn on_stream_end(&self, stream_id: SpdyStreamId) {
        assert!(self.in_io_loop.get());
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            return;
        };
        assert_eq!(stream.stream_id(), stream_id);
        stream.on_data_received(None);
    }

    fn on_stream_padding(&self, stream_id: SpdyStreamId, len: usize) {
        assert!(self.in_io_loop.get());
        // Padding counts against the session's window and is returned at once.
        let len_i32 = i32::try_from(len).expect("padding fits an int");
        self.decrease_recv_window_size(len_i32);
        self.increase_recv_window_size(len_i32);
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            return;
        };
        stream.on_padding_consumed(len);
    }

    fn on_settings(&self) {
        assert!(self.in_io_loop.get());
        // RFC 9113 §6.5.3 Settings Synchronization: the receiver acknowledges.
        let mut settings_ir = SpdySettingsIR::new();
        settings_ir.set_is_ack(true);
        let frame = self.framer().serialize_frame(&settings_ir);
        self.enqueue_session_write(RequestPriority::Highest, SpdyFrameType::SETTINGS, frame);
    }

    fn on_window_update(&self, stream_id: SpdyStreamId, delta_window_size: i32) {
        assert!(self.in_io_loop.get());
        if stream_id == SESSION_FLOW_CONTROL_STREAM_ID {
            // RFC 9113 §6.9: a zero increment on the connection is a connection error.
            if delta_window_size < 1 {
                self.do_drain_session(
                    ERR_HTTP2_PROTOCOL_ERROR,
                    &format!(
                        "Received WINDOW_UPDATE with an invalid delta_window_size {delta_window_size}"
                    ),
                    false,
                );
                return;
            }
            self.increase_send_window_size(delta_window_size);
        } else {
            let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
                return;
            };
            assert_eq!(stream.stream_id(), stream_id);
            if delta_window_size < 1 {
                self.reset_stream_iterator(
                    stream_id,
                    ERR_HTTP2_FLOW_CONTROL_ERROR,
                    "Received WINDOW_UPDATE with an invalid delta_window_size.",
                );
                return;
            }
            stream.increase_send_window_size(delta_window_size);
        }
    }

    fn on_headers(
        &self,
        stream_id: SpdyStreamId,
        headers: HttpHeaderBlock,
        recv_first_byte_time: TimeTicks,
    ) {
        assert!(self.in_io_loop.get());
        let Some(stream) = self.active_streams.borrow().get(&stream_id).cloned() else {
            return;
        };
        assert_eq!(stream.stream_id(), stream_id);
        stream.add_raw_received_bytes(self.last_compressed_frame_len.get());
        self.last_compressed_frame_len.set(0);
        stream.on_headers_received(&headers, self.now(), recv_first_byte_time);
    }

    /// OnUnknownFrame: a frame of an unknown type is ignored on a stream this end could have opened, or stream 0.
    fn on_unknown_frame(&self, stream_id: SpdyStreamId, _frame_type: u8) -> bool {
        if stream_id % 2 == 1 {
            stream_id <= self.stream_hi_water_mark.get()
        } else {
            // Reject frames on even (push) streams other than stream 0.
            stream_id == 0
        }
    }

    fn on_write_buffer_consumed(
        &self,
        frame_payload_size: usize,
        consume_size: usize,
        consume_source: ConsumeSource,
    ) {
        // Called with in_io_loop set when a write buffer is dropped while reading.
        if consume_source == ConsumeSource::Discard {
            let remaining_payload_bytes = consume_size.min(frame_payload_size);
            debug_assert!(remaining_payload_bytes > 0);
            self.increase_send_window_size(
                i32::try_from(remaining_payload_bytes).expect("a frame's payload fits a window"),
            );
        }
    }

    fn increase_send_window_size(&self, delta_window_size: i32) {
        debug_assert!(delta_window_size >= 1);
        let max_delta_window_size = i32::MAX - self.session_send_window_size.get();
        if delta_window_size > max_delta_window_size {
            // Discarding a cancelled stream's queued data refunds the window with that stream's consumer on the
            // stack.
            self.do_drain_session_async(
                ERR_HTTP2_PROTOCOL_ERROR,
                format!(
                    "Received WINDOW_UPDATE [delta: {delta_window_size}] for session overflows \
                     session_send_window_size_ [current: {}]",
                    self.session_send_window_size.get()
                ),
                false,
            );
            return;
        }
        self.session_send_window_size
            .set(self.session_send_window_size.get() + delta_window_size);
        debug_assert!(!self.is_send_stalled());
        self.resume_send_stalled_streams();
    }

    fn decrease_send_window_size(&self, delta_window_size: i32) {
        debug_assert!(delta_window_size >= 1);
        debug_assert!(delta_window_size <= MAX_SPDY_FRAME_CHUNK_SIZE);
        debug_assert!(self.session_send_window_size.get() >= delta_window_size);
        self.session_send_window_size
            .set(self.session_send_window_size.get() - delta_window_size);
    }

    fn on_read_buffer_consumed(&self, consume_size: usize, _consume_source: ConsumeSource) {
        debug_assert!(consume_size >= 1);
        self.increase_recv_window_size(
            i32::try_from(consume_size).expect("a consume fits a window"),
        );
    }

    /// IncreaseRecvWindowSize: the session's WINDOW_UPDATE goes out past half the window or after the
    /// buffering time.
    fn increase_recv_window_size(&self, delta_window_size: i32) {
        let unacked = self.session_unacked_recv_window_bytes.get();
        let recv = self.session_recv_window_size.get();
        debug_assert!(unacked >= 0);
        debug_assert!(recv >= unacked);
        debug_assert!(delta_window_size >= 1);
        debug_assert!(delta_window_size <= i32::MAX - recv);
        self.session_recv_window_size.set(recv + delta_window_size);
        let unacked = unacked + delta_window_size;
        self.session_unacked_recv_window_bytes.set(unacked);
        let now = self.now_ticks();
        let elapsed = now - self.last_recv_window_update.get();
        if unacked > self.session_max_recv_window_size.get() / 2
            || elapsed >= self.time_to_buffer_small_window_updates.get()
        {
            self.last_recv_window_update.set(now);
            self.send_window_update_frame(
                SESSION_FLOW_CONTROL_STREAM_ID,
                u32::try_from(unacked).expect("the update is positive"),
                RequestPriority::Highest,
            );
            self.session_unacked_recv_window_bytes.set(0);
        }
    }

    fn decrease_recv_window_size(&self, delta_window_size: i32) {
        assert!(self.in_io_loop.get());
        debug_assert!(delta_window_size >= 1);
        // The peer may send no more than the window this end advertised (RFC 9113 §6.9.1).
        let receiving_window_size =
            self.session_recv_window_size.get() - self.session_unacked_recv_window_bytes.get();
        if delta_window_size > receiving_window_size {
            self.do_drain_session(
                ERR_HTTP2_FLOW_CONTROL_ERROR,
                &format!(
                    "delta_window_size is {delta_window_size} in DecreaseRecvWindowSize, which is \
                     larger than the receive window size of {receiving_window_size}"
                ),
                false,
            );
            return;
        }
        self.session_recv_window_size
            .set(self.session_recv_window_size.get() - delta_window_size);
    }

    fn queue_send_stalled_stream(&self, stream: &SpdyStream) {
        debug_assert!(stream.send_stalled_by_flow_control() || self.is_send_stalled());
        let priority = stream.priority();
        self.stream_send_unstall_queue.borrow_mut()[priority as usize]
            .push_back(stream.stream_id());
    }

    /// ResumeSendStalledStreams: while the session's window is open, streams stalled on it resume by priority;
    /// those their own window still stalls are queued again. A draining session resumes none; one going away
    /// still does, so streams the peer accepted before its GOAWAY finish.
    fn resume_send_stalled_streams(&self) {
        if self.is_draining_or_drain_pending() {
            return;
        }
        let mut streams_to_requeue = VecDeque::new();
        while !self.is_send_stalled() {
            let stream_id = self.pop_stream_to_possibly_resume();
            if stream_id == 0 {
                break;
            }
            let stream = self.active_streams.borrow().get(&stream_id).cloned();
            // The stream may have been closed since it was queued.
            if let Some(stream) = stream
                && stream.possibly_resume_if_send_stalled() == ShouldRequeueStream::Requeue
            {
                streams_to_requeue.push_back(stream);
            }
        }
        while let Some(stream) = streams_to_requeue.pop_front() {
            self.queue_send_stalled_stream(&stream);
        }
    }

    fn pop_stream_to_possibly_resume(&self) -> SpdyStreamId {
        let mut queues = self.stream_send_unstall_queue.borrow_mut();
        for i in (MINIMUM_PRIORITY as usize..=MAXIMUM_PRIORITY as usize).rev() {
            if let Some(stream_id) = queues[i].pop_front() {
                return stream_id;
            }
        }
        0
    }

    fn maybe_disable_broken_connection_detection(&self) {
        let requests = self.broken_connection_detection_requests.get();
        debug_assert!(requests > 0);
        debug_assert!(self.is_broken_connection_detection_enabled());
        self.broken_connection_detection_requests.set(requests - 1);
        if requests - 1 > 0 {
            return;
        }
        self.heartbeat_timer.stop();
    }
}

/// SpdySessionTest's friend access.
#[cfg(test)]
impl SpdySession {
    pub(crate) fn maybe_send_preface_ping_for_test(&self) {
        self.maybe_send_preface_ping();
    }

    pub(crate) fn ping_in_flight_for_test(&self) -> bool {
        self.ping_in_flight.get()
    }

    pub(crate) fn next_ping_id_for_test(&self) -> SpdyPingId {
        self.next_ping_id.get()
    }

    pub(crate) fn check_ping_status_pending_for_test(&self) -> bool {
        self.check_ping_status_pending.get()
    }

    pub(crate) fn last_read_time_for_test(&self) -> TimeTicks {
        self.last_read_time.get()
    }

    pub(crate) fn set_connection_at_risk_of_loss_time_for_test(&self, duration: TimeDelta) {
        self.connection_at_risk_of_loss_time.set(duration);
    }

    pub(crate) fn set_stream_hi_water_mark_for_test(&self, stream_hi_water_mark: SpdyStreamId) {
        self.stream_hi_water_mark.set(stream_hi_water_mark);
    }

    pub(crate) fn max_concurrent_streams_for_test(&self) -> usize {
        self.max_concurrent_streams.get()
    }

    pub(crate) fn set_max_concurrent_streams_for_test(&self, max_concurrent_streams: usize) {
        self.max_concurrent_streams.set(max_concurrent_streams);
    }

    pub(crate) fn pending_create_stream_queue_size_for_test(
        &self,
        priority: RequestPriority,
    ) -> usize {
        self.pending_create_stream_queues.borrow()[priority as usize].len()
    }

    pub(crate) fn num_active_streams_for_test(&self) -> usize {
        self.active_streams.borrow().len()
    }

    pub(crate) fn num_created_streams_for_test(&self) -> usize {
        self.created_streams.borrow().len()
    }

    pub(crate) fn session_send_window_size_for_test(&self) -> i32 {
        self.session_send_window_size.get()
    }

    pub(crate) fn session_recv_window_size_for_test(&self) -> i32 {
        self.session_recv_window_size.get()
    }

    pub(crate) fn session_unacked_recv_window_bytes_for_test(&self) -> i32 {
        self.session_unacked_recv_window_bytes.get()
    }

    pub(crate) fn set_session_max_recv_window_size_for_test(
        &self,
        session_max_recv_window_size: i32,
    ) {
        self.session_max_recv_window_size
            .set(session_max_recv_window_size);
    }

    pub(crate) fn set_session_recv_window_size_for_test(&self, session_recv_window_size: i32) {
        self.session_recv_window_size.set(session_recv_window_size);
    }

    pub(crate) fn stream_initial_send_window_size_for_test(&self) -> i32 {
        self.stream_initial_send_window_size.get()
    }

    pub(crate) fn header_encoder_table_size_for_test(&self) -> u32 {
        self.framer().header_encoder_table_size()
    }

    pub(crate) fn on_unknown_frame_for_test(
        &self,
        stream_id: SpdyStreamId,
        frame_type: u8,
    ) -> bool {
        self.on_unknown_frame(stream_id, frame_type)
    }

    pub(crate) fn set_in_io_loop_for_test(&self, in_io_loop: bool) {
        self.in_io_loop.set(in_io_loop);
    }

    pub(crate) fn increase_send_window_size_for_test(&self, delta_window_size: i32) {
        self.increase_send_window_size(delta_window_size);
    }

    pub(crate) fn decrease_send_window_size_for_test(&self, delta_window_size: i32) {
        self.decrease_send_window_size(delta_window_size);
    }

    pub(crate) fn increase_recv_window_size_for_test(&self, delta_window_size: i32) {
        self.increase_recv_window_size(delta_window_size);
    }

    pub(crate) fn decrease_recv_window_size_for_test(&self, delta_window_size: i32) {
        self.decrease_recv_window_size(delta_window_size);
    }
}

impl MultiplexedSession for SpdySession {
    /// GetSSLInfo: the socket's.
    fn get_ssl_info(&self) -> Option<SslInfo> {
        self.socket().get_ssl_info()
    }

    /// GetRemoteEndpoint: GetPeerAddress, and a disconnected socket drains the session
    /// (kDrainSpdySessionSynchronouslyOnRemoteEndpointDisconnect, enabled by default), so it leaves the pool
    /// before a retry can take it again.
    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        let rv = self.get_peer_address();
        if matches!(rv, Err(ERR_SOCKET_NOT_CONNECTED)) {
            self.do_drain_session_async(
                ERR_CONNECTION_CLOSED,
                "Remote endpoint disconnected".to_string(),
                false,
            );
        }
        rv
    }

    fn get_accept_ch_via_alps(&self, scheme_host_port: &SchemeHostPort) -> Vec<u8> {
        SpdySession::get_accept_ch_via_alps(self, scheme_host_port)
    }
}

impl Drop for SpdySession {
    fn drop(&mut self) {
        if !std::thread::panicking() && self.stream_socket_handle.get_mut().is_some() {
            debug_assert!(
                self.destroyed.get(),
                "an initialized session is destroyed by its pool before it is dropped"
            );
        }
    }
}

/// The clock BufferedSpdyFramer stamps a HEADERS frame's arrival with: the runner's.
struct SessionClock {
    task_runner: Rc<SingleThreadTaskRunner>,
}

impl crate::base::time::Clock for SessionClock {
    fn now(&mut self) -> Time {
        self.task_runner.now()
    }

    fn now_ticks(&mut self) -> TimeTicks {
        self.task_runner.now_ticks()
    }
}

impl BufferedSpdyFramerVisitorInterface for SessionVisitor<'_> {
    fn on_error(&mut self, spdy_framer_error: SpdyFramerError) {
        self.0.on_error(spdy_framer_error);
    }

    fn on_stream_error(&mut self, stream_id: SpdyStreamId, description: &str) {
        self.0.on_stream_error(stream_id, description);
    }

    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        _has_priority: bool,
        _weight: i32,
        _parent_stream_id: SpdyStreamId,
        _exclusive: bool,
        _fin: bool,
        headers: HttpHeaderBlock,
        recv_first_byte_time: TimeTicks,
    ) {
        self.0.on_headers(stream_id, headers, recv_first_byte_time);
    }

    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, length: usize, fin: bool) {
        self.0.on_data_frame_header(stream_id, length, fin);
    }

    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]) {
        self.0.on_stream_frame_data(stream_id, data);
    }

    fn on_stream_end(&mut self, stream_id: SpdyStreamId) {
        self.0.on_stream_end(stream_id);
    }

    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize) {
        self.0.on_stream_padding(stream_id, len);
    }

    fn on_settings(&mut self) {
        self.0.on_settings();
    }

    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        assert!(self.0.in_io_loop.get());
        self.0.handle_setting(u32::from(id), value);
    }

    fn on_settings_ack(&mut self) {
        assert!(self.0.in_io_loop.get());
    }

    fn on_settings_end(&mut self) {
        self.0.settings_frame_received.set(true);
    }

    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool) {
        self.0.on_ping(unique_id, is_ack);
    }

    fn on_rst_stream(&mut self, stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        self.0.on_rst_stream(stream_id, error_code);
    }

    fn on_go_away(
        &mut self,
        last_accepted_stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
        debug_data: &[u8],
    ) {
        self.0
            .on_go_away(last_accepted_stream_id, error_code, debug_data);
    }

    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32) {
        self.0.on_window_update(stream_id, delta_window_size);
    }

    /// A server push: Chrome advertises SETTINGS_ENABLE_PUSH 0, so a PUSH_PROMISE is a protocol error.
    fn on_push_promise(
        &mut self,
        _stream_id: SpdyStreamId,
        _promised_stream_id: SpdyStreamId,
        _headers: HttpHeaderBlock,
    ) {
        assert!(self.0.in_io_loop.get());
        self.0
            .do_drain_session(ERR_HTTP2_PROTOCOL_ERROR, "PUSH_PROMISE received", false);
    }

    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        self.0.on_alt_svc(stream_id, origin, altsvc_vector);
    }

    fn on_unknown_frame(&mut self, stream_id: SpdyStreamId, frame_type: u8) -> bool {
        self.0.on_unknown_frame(stream_id, frame_type)
    }

    fn debug_visitor(&mut self) -> Option<&mut dyn SpdyFramerDebugVisitorInterface> {
        Some(self)
    }
}

impl SpdyFramerDebugVisitorInterface for SessionVisitor<'_> {
    /// OnReceiveCompressedFrame: the HEADERS frame's compressed size, counted to its stream in on_headers.
    fn on_receive_compressed_frame(
        &mut self,
        _stream_id: SpdyStreamId,
        _frame_type: SpdyFrameType,
        frame_len: usize,
    ) {
        self.0.last_compressed_frame_len.set(frame_len);
    }
}

/// MapFramerErrorToNetError: the net error a session closes with on a framing error; `err` is not LAST_ERROR.
pub fn map_framer_error_to_net_error(err: SpdyFramerError) -> NetError {
    use SpdyFramerError::*;
    match err {
        SPDY_NO_ERROR => OK,
        SPDY_INVALID_CONTROL_FRAME => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_CONTROL_PAYLOAD_TOO_LARGE => ERR_HTTP2_FRAME_SIZE_ERROR,
        SPDY_DECOMPRESS_FAILURE
        | SPDY_HPACK_INDEX_VARINT_ERROR
        | SPDY_HPACK_NAME_LENGTH_VARINT_ERROR
        | SPDY_HPACK_VALUE_LENGTH_VARINT_ERROR
        | SPDY_HPACK_NAME_TOO_LONG
        | SPDY_HPACK_VALUE_TOO_LONG
        | SPDY_HPACK_NAME_HUFFMAN_ERROR
        | SPDY_HPACK_VALUE_HUFFMAN_ERROR
        | SPDY_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE
        | SPDY_HPACK_INVALID_INDEX
        | SPDY_HPACK_INVALID_NAME_INDEX
        | SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED
        | SPDY_HPACK_INITIAL_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK
        | SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING
        | SPDY_HPACK_TRUNCATED_BLOCK
        | SPDY_HPACK_FRAGMENT_TOO_LONG
        | SPDY_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT => ERR_HTTP2_COMPRESSION_ERROR,
        SPDY_STOP_PROCESSING => ERR_HTTP2_COMPRESSION_ERROR,
        SPDY_INVALID_PADDING => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_INVALID_DATA_FRAME_FLAGS => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_UNEXPECTED_FRAME => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_INTERNAL_FRAMER_ERROR => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_INVALID_CONTROL_FRAME_SIZE => ERR_HTTP2_FRAME_SIZE_ERROR,
        SPDY_INVALID_STREAM_ID => ERR_HTTP2_PROTOCOL_ERROR,
        SPDY_OVERSIZED_PAYLOAD => ERR_HTTP2_FRAME_SIZE_ERROR,
        LAST_ERROR => unreachable!("LAST_ERROR is past the framer's errors"),
    }
}

/// MapNetErrorToGoAwayStatus: the GOAWAY error code a session sends when it closes with `err`.
pub fn map_net_error_to_go_away_status(err: NetError) -> SpdyErrorCode {
    match err {
        OK => SpdyErrorCode::ERROR_CODE_NO_ERROR,
        ERR_HTTP2_PROTOCOL_ERROR => SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        ERR_HTTP2_FLOW_CONTROL_ERROR => SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
        ERR_HTTP2_FRAME_SIZE_ERROR => SpdyErrorCode::ERROR_CODE_FRAME_SIZE_ERROR,
        ERR_HTTP2_COMPRESSION_ERROR => SpdyErrorCode::ERROR_CODE_COMPRESSION_ERROR,
        ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY => SpdyErrorCode::ERROR_CODE_INADEQUATE_SECURITY,
        _ => SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
    }
}
