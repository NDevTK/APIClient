//! Chromium net/spdy/spdy_test_util_common.cc and spdy_stream_test_util.cc at 159.0.8154.112, the parts the
//! session tests use: SpdyTestUtil's frames, the session parameters SpdySessionDependencies and HttpNetworkSession
//! give, a session over a SequencedSocketData or a StaticSocketDataProvider with a test pool, CreateStreamSynchronously,
//! TestCompletionCallback and the stream delegates.
//!
//! The mock socket posts its callbacks to its own queue; the harness moves each onto the session's task runner as
//! it is posted, so one FIFO orders them, as Chrome's single task runner does. The session reads through
//! ReadIfReady, where SpdySessionDependencies' MockTCPClientSocket reads through Read, so a completed read is
//! signalled as readiness (OK) and the session's next ReadIfReady takes its data or error; the session sees what
//! the Read path gives it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use super::spdy_buffer::SpdyBuffer;
use super::spdy_http_utils::{HTTP2_PRIORITY_HEADER, convert_request_priority_to_spdy_priority};
use super::spdy_read_queue::SpdyReadQueue;
use super::spdy_session::{
    DEFAULT_INITIAL_WINDOW_SIZE, GreasedHttp2Frame, SPDY_SESSION_MAX_QUEUED_CAPPED_FRAMES,
    SpdySession, SpdySessionParams, SpdySessionPool, SpdyStreamRequest,
};
use super::spdy_session_key::SpdySessionKey;
use super::spdy_stream::{SpdySendStatus, SpdyStream, SpdyStreamDelegate, SpdyStreamType};
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::host_port_pair::HostPortPair;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::{ConnectTiming, LoadTimingInfo};
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::network_handle::INVALID_NETWORK_HANDLE;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::request_priority::{
    DEFAULT_PRIORITY, DEFAULT_PRIORITY_INCREMENTAL, RequestPriority,
};
use crate::base::session_usage::SessionUsage;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::Clock;
use crate::base::time::{Time, TimeDelta, TimeTicks};
use crate::base::weak_ptr::WeakPtr;
use crate::cert::cert_status_flags::CertStatus;
use crate::dns::public::secure_dns_policy::SecureDnsPolicy;
use crate::http::http_network_session::add_default_http2_settings;
use crate::http::http_server_properties::HttpServerProperties;
use crate::quic::quic_context::default_supported_quic_versions;
use crate::quic::quic_http_utils::convert_request_priority_to_quic_priority;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_framer::{CompressionOption, SpdyFramer};
use crate::quiche::http2::core::spdy_protocol::{
    HTTP2_AUTHORITY_HEADER, HTTP2_METHOD_HEADER, HTTP2_PATH_HEADER, HTTP2_SCHEME_HEADER,
    SETTINGS_INITIAL_WINDOW_SIZE, SettingsMap, SpdyDataIR, SpdyErrorCode, SpdyGoAwayIR,
    SpdyHeadersIR, SpdyPingIR, SpdyPushPromiseIR, SpdyRstStreamIR, SpdySerializedFrame,
    SpdySettingsIR, SpdyStreamId, SpdyWindowUpdateIR, spdy3_priority_to_http2_weight,
};
use crate::quiche::quic::core::quic_stream_priority::{
    HttpStreamPriority, serialize_priority_field_value,
};
use crate::socket::socket_tag::SocketTag;
use crate::socket::socket_test_util::{
    IoMode, MockRead, MockTcpClientSocket, MockWrite, Resumed, SequencedSocketData,
    SocketDataProvider, StaticSocketDataProvider, Task, TaskRunner,
};
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use crate::ssl::ssl_config::NextProto;
use crate::ssl::ssl_connection_status_flags::{
    SslVersion, ssl_connection_status_set_cipher_suite, ssl_connection_status_set_version,
};
use crate::ssl::ssl_info::SslInfo;
use crate::test::cert_test_util::create_certificate_chain_from_file;
use crate::url::gurl::Gurl;

pub const DEFAULT_URL: &str = "https://www.example.org/";

/// Where the environment's mock clock starts. TaskEnvironment's MOCK_TIME clock starts from the real clock's
/// reading, so it is never the null TimeTicks a phase that did not happen holds; this fixed reading keeps runs
/// repeatable.
pub const MOCK_TIME_START: TimeTicks = TimeTicks::from_microseconds(1_000_000);
pub const UPLOAD_DATA: &str = "hello!";
pub const UPLOAD_DATA_SIZE: usize = UPLOAD_DATA.len();

pub use crate::http::http_network_session::{
    SPDY_MAX_HEADER_LIST_SIZE, SPDY_MAX_HEADER_TABLE_SIZE,
};

/// CreateMockRead(frame, seq): an ASYNC read of `frame`.
pub fn create_mock_read(frame: &SpdySerializedFrame, seq: usize) -> MockRead {
    MockRead::new(IoMode::Async, seq, frame.data())
}

/// CreateMockRead(frame, seq, mode).
pub fn create_mock_read_mode(frame: &SpdySerializedFrame, seq: usize, mode: IoMode) -> MockRead {
    MockRead::new(mode, seq, frame.data())
}

/// CreateMockWrite(frame, seq, mode).
pub fn create_mock_write_mode(frame: &SpdySerializedFrame, seq: usize, mode: IoMode) -> MockWrite {
    MockWrite::new(mode, seq, frame.data())
}

/// CreateMockWrite(frame, seq): an ASYNC write of `frame`.
pub fn create_mock_write(frame: &SpdySerializedFrame, seq: usize) -> MockWrite {
    MockWrite::new(IoMode::Async, seq, frame.data())
}

/// A StringIOBuffer of `data`.
pub fn string_io_buffer(data: &[u8]) -> IoBuffer {
    let buffer = IoBuffer::new(data.len());
    buffer.span_mut().copy_from_slice(data);
    buffer
}

/// CombineFrames: the frames' bytes, one after another, as one frame.
pub fn combine_frames(frames: &[&SpdySerializedFrame]) -> SpdySerializedFrame {
    SpdySerializedFrame::new(
        frames
            .iter()
            .flat_map(|frame| frame.data())
            .copied()
            .collect(),
    )
}

/// AppendToHeaderBlock: `extra_headers` is name, value, name, value, ...
fn append_to_header_block(extra_headers: &[&str], headers: &mut HttpHeaderBlock) {
    assert_eq!(
        extra_headers.len() % 2,
        0,
        "odd length header value pair list"
    );
    for pair in extra_headers.chunks(2) {
        assert!(!pair[0].is_empty(), "a header key is not empty");
        headers.append_value_or_add_header(pair[0].as_bytes(), pair[1].as_bytes());
    }
}

/// ParseUrl's parts of a test URL: its scheme, host (with a port that is not the default) and path.
fn parse_url(url: &str) -> (String, String, String) {
    let gurl = Gurl::new(url);
    assert!(gurl.is_valid(), "{url} is valid");
    let mut host = gurl.host().to_string();
    if gurl.has_port() {
        host = format!("{host}:{}", gurl.port());
    }
    (
        gurl.scheme().to_string(),
        host,
        gurl.path_for_request().to_string(),
    )
}

/// SpdyTestUtil.
pub struct SpdyTestUtil {
    headerless_spdy_framer: SpdyFramer,
    request_spdy_framer: SpdyFramer,
    response_spdy_framer: SpdyFramer,
    /// The streams of each priority, in creation order, for the dependency a new request's HEADERS names.
    priority_to_stream_id_list: BTreeMap<RequestPriority, Vec<SpdyStreamId>>,
    /// Whether a request's HEADERS carry the RFC 9218 Priority field, as SpdyHttpStream's do.
    use_priority_header: bool,
}

impl SpdyTestUtil {
    /// SpdyTestUtil(use_priority_header = false), which the session and stream tests keep.
    pub fn new() -> Self {
        Self {
            headerless_spdy_framer: SpdyFramer::new(CompressionOption::EnableCompression),
            request_spdy_framer: SpdyFramer::new(CompressionOption::EnableCompression),
            response_spdy_framer: SpdyFramer::new(CompressionOption::EnableCompression),
            priority_to_stream_id_list: BTreeMap::new(),
            use_priority_header: false,
        }
    }

    /// SpdyTestUtil(use_priority_header = true).
    pub fn with_priority_header() -> Self {
        Self {
            use_priority_header: true,
            ..Self::new()
        }
    }

    /// AddUrlToHeaderBlock: :authority, :scheme and :path from `url`.
    pub fn add_url_to_header_block(url: &str, headers: &mut HttpHeaderBlock) {
        let (scheme, host, path) = parse_url(url);
        headers.insert((HTTP2_AUTHORITY_HEADER, host.as_bytes()));
        headers.insert((HTTP2_SCHEME_HEADER, scheme.as_bytes()));
        headers.insert((HTTP2_PATH_HEADER, path.as_bytes()));
    }

    /// AddPriorityToHeaderBlock: the Priority field of `request_priority`, with the default incremental flag,
    /// unless it states only defaults.
    fn add_priority_to_header_block(
        &self,
        request_priority: RequestPriority,
        headers: &mut HttpHeaderBlock,
    ) {
        if !self.use_priority_header {
            return;
        }
        let priority = HttpStreamPriority {
            urgency: i32::from(convert_request_priority_to_quic_priority(request_priority)),
            incremental: DEFAULT_PRIORITY_INCREMENTAL,
        };
        let serialized_priority = serialize_priority_field_value(priority);
        if !serialized_priority.is_empty() {
            headers.insert((HTTP2_PRIORITY_HEADER, serialized_priority.as_bytes()));
        }
    }

    /// ConstructHeaderBlock: the request pseudo-headers in Chrome's order, and content-length when given.
    pub fn construct_header_block(
        method: &str,
        url: &str,
        content_length: Option<i64>,
    ) -> HttpHeaderBlock {
        let (scheme, host, path) = parse_url(url);
        let mut headers = HttpHeaderBlock::new();
        headers.insert((b":method", method.as_bytes()));
        headers.insert((b":authority", host.as_bytes()));
        headers.insert((b":scheme", scheme.as_bytes()));
        headers.insert((b":path", path.as_bytes()));
        if let Some(content_length) = content_length {
            headers.insert((b"content-length", content_length.to_string().as_bytes()));
        }
        headers
    }

    pub fn construct_get_header_block(url: &str) -> HttpHeaderBlock {
        Self::construct_header_block("GET", url, None)
    }

    pub fn construct_post_header_block(url: &str, content_length: i64) -> HttpHeaderBlock {
        Self::construct_header_block("POST", url, Some(content_length))
    }

    pub fn construct_spdy_settings(&mut self, settings: &SettingsMap) -> SpdySerializedFrame {
        let mut settings_ir = SpdySettingsIR::new();
        for (&id, &value) in settings {
            settings_ir.add_setting(id, value);
        }
        self.headerless_spdy_framer.serialize_frame(&settings_ir)
    }

    pub fn construct_spdy_settings_ack(&mut self) -> SpdySerializedFrame {
        let mut settings_ir = SpdySettingsIR::new();
        settings_ir.set_is_ack(true);
        self.headerless_spdy_framer.serialize_frame(&settings_ir)
    }

    pub fn construct_spdy_ping(&mut self, ping_id: u32, is_ack: bool) -> SpdySerializedFrame {
        let mut ping_ir = SpdyPingIR::new(u64::from(ping_id));
        ping_ir.set_is_ack(is_ack);
        self.headerless_spdy_framer.serialize_frame(&ping_ir)
    }

    /// ConstructSpdyGoAway(last_good_stream_id): NO_ERROR, "go away".
    pub fn construct_spdy_go_away(
        &mut self,
        last_good_stream_id: SpdyStreamId,
    ) -> SpdySerializedFrame {
        let go_ir = SpdyGoAwayIR::new(
            last_good_stream_id,
            SpdyErrorCode::ERROR_CODE_NO_ERROR,
            "go away",
        );
        self.headerless_spdy_framer.serialize_frame(&go_ir)
    }

    /// ConstructSpdyGoAway(last_good_stream_id, error_code, desc).
    pub fn construct_spdy_go_away_with_error(
        &mut self,
        last_good_stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
        desc: &str,
    ) -> SpdySerializedFrame {
        let go_ir = SpdyGoAwayIR::new(last_good_stream_id, error_code, desc);
        self.headerless_spdy_framer.serialize_frame(&go_ir)
    }

    /// SerializeFrame: any frame, through the headerless framer.
    pub fn serialize_frame(
        &mut self,
        frame: &dyn crate::quiche::http2::core::spdy_protocol::SpdyFrameIR,
    ) -> SpdySerializedFrame {
        self.headerless_spdy_framer.serialize_frame(frame)
    }

    pub fn construct_spdy_rst_stream(
        &mut self,
        stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
    ) -> SpdySerializedFrame {
        let rst_ir = SpdyRstStreamIR::new(stream_id, error_code);
        self.headerless_spdy_framer.serialize_rst_stream(&rst_ir)
    }

    pub fn construct_spdy_window_update(
        &mut self,
        stream_id: SpdyStreamId,
        delta_window_size: i32,
    ) -> SpdySerializedFrame {
        let update_ir = SpdyWindowUpdateIR::new(stream_id, delta_window_size);
        self.headerless_spdy_framer.serialize_frame(&update_ir)
    }

    pub fn construct_spdy_push_promise(
        &mut self,
        associated_stream_id: SpdyStreamId,
        stream_id: SpdyStreamId,
        headers: HttpHeaderBlock,
    ) -> SpdySerializedFrame {
        let push_promise =
            SpdyPushPromiseIR::with_header_block(associated_stream_id, stream_id, headers);
        self.response_spdy_framer.serialize_frame(&push_promise)
    }

    /// ConstructSpdyReply: a response's HEADERS, without END_STREAM.
    pub fn construct_spdy_reply(
        &mut self,
        stream_id: SpdyStreamId,
        headers: HttpHeaderBlock,
    ) -> SpdySerializedFrame {
        let reply = SpdyHeadersIR::with_header_block(stream_id, headers);
        self.response_spdy_framer.serialize_frame(&reply)
    }

    /// ConstructSpdyResponseHeaders: a response's HEADERS, ending the stream when `fin`.
    pub fn construct_spdy_response_headers(
        &mut self,
        stream_id: SpdyStreamId,
        headers: HttpHeaderBlock,
        fin: bool,
    ) -> SpdySerializedFrame {
        let mut spdy_headers = SpdyHeadersIR::with_header_block(stream_id, headers);
        spdy_headers.set_fin(fin);
        self.response_spdy_framer.serialize_frame(&spdy_headers)
    }

    /// ConstructSpdyPostReply: ConstructSpdyGetReply on stream 1.
    pub fn construct_spdy_post_reply(&mut self, extra_headers: &[&str]) -> SpdySerializedFrame {
        self.construct_spdy_get_reply(extra_headers, 1)
    }

    /// ConstructSpdyGetReply: ":status: 200" and "hello: bye", then `extra_headers`.
    pub fn construct_spdy_get_reply(
        &mut self,
        extra_headers: &[&str],
        stream_id: SpdyStreamId,
    ) -> SpdySerializedFrame {
        let mut block = HttpHeaderBlock::new();
        block.insert((b":status", b"200"));
        block.insert((b"hello", b"bye"));
        append_to_header_block(extra_headers, &mut block);
        self.construct_spdy_reply(stream_id, block)
    }

    /// ConstructSpdyDataFrame(stream_id, fin): a DATA frame of UPLOAD_DATA.
    pub fn construct_spdy_data_frame(
        &mut self,
        stream_id: SpdyStreamId,
        fin: bool,
    ) -> SpdySerializedFrame {
        self.construct_spdy_data_frame_with(stream_id, UPLOAD_DATA.as_bytes(), fin)
    }

    /// ConstructSpdyDataFrame(stream_id, data, fin).
    pub fn construct_spdy_data_frame_with(
        &mut self,
        stream_id: SpdyStreamId,
        data: &[u8],
        fin: bool,
    ) -> SpdySerializedFrame {
        let mut data_ir = SpdyDataIR::new(stream_id, data);
        data_ir.set_fin(fin);
        SpdyFramer::serialize_data(&data_ir)
    }

    /// ConstructSpdyDataFrame(stream_id, data, fin, padding_length).
    pub fn construct_spdy_data_frame_padded(
        &mut self,
        stream_id: SpdyStreamId,
        data: &[u8],
        fin: bool,
        padding_length: i32,
    ) -> SpdySerializedFrame {
        let mut data_ir = SpdyDataIR::new(stream_id, data);
        data_ir.set_fin(fin);
        data_ir.set_padding_len(padding_length);
        SpdyFramer::serialize_data(&data_ir)
    }

    /// ConstructSpdyGet(extra_headers, stream_id, priority) over the default URL, with no extra headers.
    pub fn construct_spdy_get(
        &mut self,
        stream_id: SpdyStreamId,
        request_priority: RequestPriority,
    ) -> SpdySerializedFrame {
        let block = Self::construct_get_header_block(DEFAULT_URL);
        self.construct_spdy_headers(stream_id, block, request_priority, true)
    }

    /// ConstructSpdyGet(url, stream_id, priority).
    pub fn construct_spdy_get_url(
        &mut self,
        url: &str,
        stream_id: SpdyStreamId,
        request_priority: RequestPriority,
    ) -> SpdySerializedFrame {
        let block = Self::construct_get_header_block(url);
        self.construct_spdy_headers(stream_id, block, request_priority, true)
    }

    /// ConstructChunkedSpdyPost: stream 1's POST HEADERS at DEFAULT_PRIORITY, with no content-length and without
    /// END_STREAM.
    pub fn construct_chunked_spdy_post(&mut self, extra_headers: &[&str]) -> SpdySerializedFrame {
        let mut block = HttpHeaderBlock::new();
        block.insert((HTTP2_METHOD_HEADER, b"POST"));
        Self::add_url_to_header_block(DEFAULT_URL, &mut block);
        append_to_header_block(extra_headers, &mut block);
        self.construct_spdy_headers(1, block, DEFAULT_PRIORITY, false)
    }

    /// ConstructSpdyPost: a POST's HEADERS, without END_STREAM.
    pub fn construct_spdy_post(
        &mut self,
        url: &str,
        stream_id: SpdyStreamId,
        content_length: i64,
        request_priority: RequestPriority,
        extra_headers: &[&str],
    ) -> SpdySerializedFrame {
        let mut block = Self::construct_post_header_block(url, content_length);
        append_to_header_block(extra_headers, &mut block);
        self.construct_spdy_headers(stream_id, block, request_priority, false)
    }

    /// UpdateWithStreamDestruction: a closed stream is no longer a dependency for later requests.
    pub fn update_with_stream_destruction(&mut self, stream_id: SpdyStreamId) {
        for ids in self.priority_to_stream_id_list.values_mut() {
            if let Some(index) = ids.iter().position(|&id| id == stream_id) {
                ids.remove(index);
                return;
            }
        }
        unreachable!("stream {stream_id} was constructed");
    }

    /// ConstructSpdyHeaders: a request's HEADERS, its parent the newest stream of the same or a higher priority,
    /// as Http2PriorityDependencies picks it, and its Priority field unless it is a CONNECT.
    pub fn construct_spdy_headers(
        &mut self,
        stream_id: SpdyStreamId,
        mut block: HttpHeaderBlock,
        priority: RequestPriority,
        fin: bool,
    ) -> SpdySerializedFrame {
        let parent_stream_id = self
            .priority_to_stream_id_list
            .range(priority..)
            .find_map(|(_, ids)| ids.last().copied())
            .unwrap_or(0);
        self.priority_to_stream_id_list
            .entry(priority)
            .or_default()
            .push(stream_id);
        if block.find(HTTP2_METHOD_HEADER).map(|(_, method)| method) != Some(b"CONNECT".as_slice())
        {
            self.add_priority_to_header_block(priority, &mut block);
        }
        let mut headers = SpdyHeadersIR::with_header_block(stream_id, block);
        headers.set_has_priority(true);
        headers.set_weight(spdy3_priority_to_http2_weight(
            convert_request_priority_to_spdy_priority(priority),
        ));
        headers.set_parent_stream_id(parent_stream_id);
        headers.set_exclusive(true);
        headers.set_fin(fin);
        self.request_spdy_framer.serialize_frame(&headers)
    }
}

/// SpdySessionDependencies' session parameters, with HttpNetworkSession's AddDefaultHttp2Settings and the test
/// pool's SetEnableSendingInitialData(false).
pub struct SpdySessionDependencies {
    pub enable_ping: bool,
    pub session_max_recv_window_size: i32,
    pub session_max_queued_capped_frames: i32,
    pub http2_settings: SettingsMap,
    pub enable_sending_initial_data: bool,
    pub http2_end_stream_with_data_frame: bool,
    pub enable_priority_update: bool,
    pub greased_http2_frame: Option<GreasedHttp2Frame>,
    /// TimeFunc, given base::TimeTicks::Now; None is base::TimeTicks::Now.
    pub time_func: Option<Rc<dyn Fn(TimeTicks) -> TimeTicks>>,
    /// HttpNetworkSessionParams::enable_quic, false by default.
    pub enable_quic: bool,
    /// The fixture's key_, the session's key; None is DEFAULT_URL's (SpdySessionTest's key_).
    pub key: Option<SpdySessionKey>,
    /// SSLSocketDataProvider's ssl_info.cert_status, over its valid certificate.
    pub cert_status: CertStatus,
}

impl Default for SpdySessionDependencies {
    fn default() -> Self {
        let mut http2_settings = SettingsMap::new();
        http2_settings.insert(
            SETTINGS_INITIAL_WINDOW_SIZE,
            DEFAULT_INITIAL_WINDOW_SIZE as u32,
        );
        Self {
            enable_ping: false,
            session_max_recv_window_size: DEFAULT_INITIAL_WINDOW_SIZE,
            session_max_queued_capped_frames: SPDY_SESSION_MAX_QUEUED_CAPPED_FRAMES,
            http2_settings,
            enable_sending_initial_data: false,
            http2_end_stream_with_data_frame: false,
            enable_priority_update: false,
            greased_http2_frame: None,
            time_func: None,
            enable_quic: false,
            key: None,
            cert_status: 0,
        }
    }
}

impl SpdySessionDependencies {
    /// SpdySessionTest's key_: DEFAULT_URL's host and port, direct, without privacy, the empty
    /// NetworkAnonymizationKey and certificate fetches allowed.
    pub fn default_key() -> SpdySessionKey {
        SpdySessionKey::new(
            HostPortPair::new("www.example.org", 443),
            PrivacyMode::Disabled,
            ProxyChain::direct(),
            SessionUsage::Destination,
            SocketTag,
            &NetworkAnonymizationKey::default(),
            SecureDnsPolicy::Allow,
            false,
            INVALID_NETWORK_HANDLE,
        )
    }

    /// AddDefaultHttp2Settings.
    fn initial_settings(&self) -> SettingsMap {
        add_default_http2_settings(self.http2_settings.clone())
    }
}

/// The test's pool: it holds its sessions and destroys one it is told to remove.
#[derive(Default)]
pub struct TestPool {
    sessions: RefCell<Vec<Rc<SpdySession>>>,
    unavailable: RefCell<Vec<WeakPtr<SpdySession>>>,
}

impl TestPool {
    /// HasSpdySession: whether `session` is held and available.
    pub fn has_spdy_session(&self, session: &WeakPtr<SpdySession>) -> bool {
        session.get().is_some_and(|s| {
            self.sessions
                .borrow()
                .iter()
                .any(|held| Rc::ptr_eq(held, &s))
                && !self.unavailable.borrow().iter().any(|u| u.ptr_eq(session))
        })
    }

    /// ~SpdySessionPool: CloseAllSessions, then every session left is removed, its queued writes unwritten.
    fn close_all_sessions_and_remove(&self) {
        let sessions = self.sessions.borrow().clone();
        for session in &sessions {
            if !session.is_draining() {
                session.close_session_on_error(ERR_ABORTED, "Closing all sessions.", false);
            }
        }
        loop {
            let first = self.sessions.borrow().first().cloned();
            let Some(session) = first else { break };
            self.remove_unavailable_session(&session.get_weak_ptr());
        }
    }
}

impl SpdySessionPool for TestPool {
    fn make_session_unavailable(&self, session: &WeakPtr<SpdySession>) {
        self.unavailable.borrow_mut().push(session.clone());
    }

    fn remove_unavailable_session(&self, session: &WeakPtr<SpdySession>) {
        let live = session.get().expect("a removed session is alive");
        live.destroy();
        self.sessions
            .borrow_mut()
            .retain(|held| !Rc::ptr_eq(held, &live));
    }
}

/// The socket the session owns: the test's MockTCPClientSocket, whose posted callbacks move to the runner.
struct TestSocket {
    socket: Rc<RefCell<MockTcpClientSocket>>,
    env: Weak<SessionEnvInner>,
    /// FailingGetPeerAddressSocket: GetPeerAddress fails as for a socket no longer connected.
    fail_get_peer_address: bool,
    ssl_info: SslInfo,
}

impl TestSocket {
    fn after_call(&self) {
        if let Some(env) = self.env.upgrade() {
            env.move_socket_tasks();
        }
    }
}

impl StreamSocket for TestSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        let rv = self.socket.borrow_mut().read_if_ready(buf);
        self.after_call();
        rv
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        let rv = self.socket.borrow_mut().write(buf);
        self.after_call();
        rv
    }

    fn disconnect(&mut self) {
        self.socket.borrow_mut().disconnect();
    }

    fn is_connected(&self) -> bool {
        self.socket.borrow().is_connected()
    }

    fn is_connected_and_idle(&self) -> bool {
        self.socket.borrow().is_connected_and_idle()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if self.fail_get_peer_address {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        self.socket.borrow().get_peer_address()
    }

    fn was_ever_used(&self) -> bool {
        self.socket.borrow().was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        Some(self.ssl_info.clone())
    }

    /// The TLS socket CreateSpdySession's connect job made negotiated HTTP/2 (SSLSocketDataProvider's
    /// next_proto).
    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        Some(NextProto::Http2)
    }
}

/// CreateFakeSpdySession's FakeSpdySessionClientSocket: a MockClientSocket, never connected, whose reads and
/// writes never complete.
struct FakeSpdySessionClientSocket;

impl StreamSocket for FakeSpdySessionClientSocket {
    fn read_if_ready(&mut self, _buf: &mut [u8]) -> NetError {
        ERR_IO_PENDING
    }

    fn write(&mut self, _buf: &[u8]) -> NetError {
        ERR_IO_PENDING
    }

    fn disconnect(&mut self) {}

    fn is_connected(&self) -> bool {
        false
    }

    fn is_connected_and_idle(&self) -> bool {
        false
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        Err(ERR_SOCKET_NOT_CONNECTED)
    }

    /// TLS 1.3 with TLS_CHACHA20_POLY1305_SHA256.
    fn was_ever_used(&self) -> bool {
        false
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        let mut ssl_info = SslInfo::default();
        ssl_connection_status_set_version(SslVersion::Tls1_3, &mut ssl_info.connection_status);
        ssl_connection_status_set_cipher_suite(0x1301, &mut ssl_info.connection_status);
        Some(ssl_info)
    }
}

/// A MockTCPClientSocket over its data provider; `sequenced` is the provider when it is a SequencedSocketData,
/// whose completions and Resume the harness runs.
struct MockTransport {
    data: Rc<RefCell<dyn SocketDataProvider>>,
    sequenced: Option<Rc<RefCell<SequencedSocketData>>>,
    socket: Rc<RefCell<MockTcpClientSocket>>,
    fail_get_peer_address: bool,
}

struct SessionEnvInner {
    runner: Rc<SingleThreadTaskRunner>,
    socket_tasks: TaskRunner,
    /// None over CreateFakeSpdySession's socket.
    mock: Option<MockTransport>,
    session: RefCell<WeakPtr<SpdySession>>,
}

impl SessionEnvInner {
    /// Moves the socket's newly posted callbacks onto the runner, in order.
    fn move_socket_tasks(self: &Rc<Self>) {
        loop {
            let task = self.socket_tasks.borrow_mut().pop_front();
            let Some(task) = task else { break };
            let env = Rc::downgrade(self);
            self.runner.post_task(
                crate::from_here!(),
                Box::new(move || {
                    if let Some(env) = env.upgrade() {
                        env.run_socket_task(task);
                    }
                }),
            );
        }
    }

    fn mock(&self) -> &MockTransport {
        self.mock
            .as_ref()
            .expect("the session runs over a mock socket")
    }

    fn sequenced(&self) -> &Rc<RefCell<SequencedSocketData>> {
        self.mock()
            .sequenced
            .as_ref()
            .expect("only a SequencedSocketData posts its own completions")
    }

    /// Runs a socket callback. Once the session is destroyed its socket is gone, so the data provider's
    /// completions reach no socket, as SequencedSocketData's do once its socket detached.
    fn run_socket_task(self: &Rc<Self>, task: Task) {
        let socket_alive = self.session.borrow().get().is_some();
        match task {
            Task::SequencedReadComplete => {
                let read = self.sequenced().borrow_mut().on_read_complete();
                self.move_socket_tasks();
                if !socket_alive {
                    return;
                }
                let rv = self.mock().socket.borrow_mut().on_read_complete(read);
                self.signal_read(rv);
            }
            Task::SequencedWriteComplete => {
                let rv = self.sequenced().borrow_mut().on_write_complete();
                self.move_socket_tasks();
                if !socket_alive {
                    return;
                }
                let rv = self.mock().socket.borrow_mut().on_write_complete(rv);
                self.signal_write(rv);
            }
            Task::ReadIfReadyCallback(result) => {
                let rv = self
                    .mock()
                    .socket
                    .borrow_mut()
                    .run_read_if_ready_callback(result);
                if let Some(rv) = rv {
                    self.signal_read(rv);
                }
            }
            Task::WriteCallback(result) => {
                if !socket_alive {
                    return;
                }
                let rv = self.mock().socket.borrow_mut().run_write_callback(result);
                self.signal_write(rv);
            }
            Task::Run(task) => {
                let _ = task();
            }
        }
    }

    /// A completed read is signalled as readiness; the session's next ReadIfReady takes the read's result.
    fn signal_read(&self, _rv: NetError) {
        let session = self.session.borrow().get();
        if let Some(session) = session {
            session.on_read_ready(OK);
        }
    }

    fn signal_write(&self, rv: NetError) {
        let session = self.session.borrow().get();
        if let Some(session) = session {
            session.on_write_complete(rv);
        }
    }
}

/// A SpdySessionTest's environment: the mock-time runner, the socket data, the pool and the session. Dropping
/// it is the fixture's teardown: the pool closes and removes the sessions it still holds.
pub struct SessionEnv {
    inner: Rc<SessionEnvInner>,
    pub pool: Rc<TestPool>,
    /// The network session's HttpServerProperties, made with the session on its runner.
    http_server_properties: Rc<HttpServerProperties>,
}

/// The wall clock HttpServerProperties reads: the runner's, as base::Time::Now is under MOCK_TIME.
struct RunnerClock(Rc<SingleThreadTaskRunner>);

impl Clock for RunnerClock {
    fn now(&mut self) -> Time {
        self.0.now()
    }

    fn now_ticks(&mut self) -> TimeTicks {
        self.0.now_ticks()
    }
}

impl SessionEnv {
    /// CreateNetworkSession and CreateSpdySession over a SequencedSocketData of `reads` and `writes`.
    pub fn new(reads: &[MockRead], writes: &[MockWrite], deps: &SpdySessionDependencies) -> Self {
        let socket_tasks = TaskRunner::default();
        let data = Rc::new(RefCell::new(SequencedSocketData::new(
            reads,
            writes,
            &socket_tasks,
        )));
        let mock = MockTransport {
            data: data.clone(),
            sequenced: Some(data.clone()),
            socket: Rc::new(RefCell::new(MockTcpClientSocket::new(data, &socket_tasks))),
            fail_get_peer_address: false,
        };
        Self::create(Some(mock), socket_tasks, deps)
    }

    /// CreateNetworkSession and CreateSpdySession over a SequencedSocketData of `reads` and `writes`, with the
    /// SSL socket's peer_application_settings, which the pool hands ParseAlps once the session is made.
    pub fn new_with_alps(
        reads: &[MockRead],
        writes: &[MockWrite],
        deps: &SpdySessionDependencies,
        peer_application_settings: &[u8],
    ) -> Self {
        let env = Self::new(reads, writes, deps);
        let rv = env
            .session()
            .get()
            .expect("a new session is alive")
            .parse_alps(Some(peer_application_settings));
        assert_eq!(OK, rv, "CreateSpdySession's ALPS data parses");
        env
    }

    /// CreateNetworkSession and CreateSpdySession over a StaticSocketDataProvider of `reads` and `writes`.
    pub fn new_static(
        reads: &[MockRead],
        writes: &[MockWrite],
        deps: &SpdySessionDependencies,
    ) -> Self {
        Self::new_static_over(reads, writes, deps, false)
    }

    /// new_static over FailingSocketFactory's socket, whose GetPeerAddress fails.
    pub fn new_static_failing_get_peer_address(
        reads: &[MockRead],
        writes: &[MockWrite],
        deps: &SpdySessionDependencies,
    ) -> Self {
        Self::new_static_over(reads, writes, deps, true)
    }

    fn new_static_over(
        reads: &[MockRead],
        writes: &[MockWrite],
        deps: &SpdySessionDependencies,
        fail_get_peer_address: bool,
    ) -> Self {
        let socket_tasks = TaskRunner::default();
        let data = Rc::new(RefCell::new(StaticSocketDataProvider::new(reads, writes)));
        let mock = MockTransport {
            data: data.clone(),
            sequenced: None,
            socket: Rc::new(RefCell::new(MockTcpClientSocket::new(data, &socket_tasks))),
            fail_get_peer_address,
        };
        Self::create(Some(mock), socket_tasks, deps)
    }

    /// CreateNetworkSession and CreateFakeSpdySession: a session over a socket that never reads or writes.
    pub fn new_fake(deps: &SpdySessionDependencies) -> Self {
        Self::create(None, TaskRunner::default(), deps)
    }

    /// The session, with time-based receive window updates off, as CreateSpdySession and CreateFakeSpdySession
    /// leave it so no case depends on the clock unless it asks.
    fn create(
        mock: Option<MockTransport>,
        socket_tasks: TaskRunner,
        deps: &SpdySessionDependencies,
    ) -> Self {
        let runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, MOCK_TIME_START);
        let inner = Rc::new(SessionEnvInner {
            runner: runner.clone(),
            socket_tasks,
            mock,
            session: RefCell::new(WeakPtr::null()),
        });
        let pool = Rc::new(TestPool::default());
        let http_server_properties = Rc::new(HttpServerProperties::new(
            Box::new(RunnerClock(runner.clone())),
            &runner,
        ));
        let params = SpdySessionParams {
            enable_sending_initial_data: deps.enable_sending_initial_data,
            enable_ping_based_connection_checking: deps.enable_ping,
            session_max_recv_window_size: deps.session_max_recv_window_size,
            session_max_queued_capped_frames: deps.session_max_queued_capped_frames,
            initial_settings: deps.initial_settings(),
            enable_http2_settings_grease: false,
            greased_http2_frame: deps.greased_http2_frame.clone(),
            http2_end_stream_with_data_frame: deps.http2_end_stream_with_data_frame,
            enable_priority_update: deps.enable_priority_update,
            http_server_properties: http_server_properties.clone(),
            quic_supported_versions: default_supported_quic_versions(),
            is_http2_enabled: true,
            is_quic_enabled: deps.enable_quic,
        };
        let time_func: Box<dyn Fn() -> TimeTicks> = {
            let runner = runner.clone();
            match &deps.time_func {
                Some(f) => {
                    let f = f.clone();
                    Box::new(move || f(runner.now_ticks()))
                }
                None => Box::new(move || runner.now_ticks()),
            }
        };
        let key = deps
            .key
            .clone()
            .unwrap_or_else(SpdySessionDependencies::default_key);
        let session = SpdySession::new(key, params, &runner, time_func);
        inner.session.replace(session.get_weak_ptr());
        pool.sessions.borrow_mut().push(session.clone());
        let pool_dyn: Rc<dyn SpdySessionPool> = pool.clone();
        let socket: Box<dyn StreamSocket> = match &inner.mock {
            Some(mock) => Box::new(TestSocket {
                socket: mock.socket.clone(),
                env: Rc::downgrade(&inner),
                fail_get_peer_address: mock.fail_get_peer_address,
                ssl_info: SslInfo {
                    cert: Some(create_certificate_chain_from_file("ok_cert.pem")),
                    cert_status: deps.cert_status,
                    ..SslInfo::default()
                },
            }),
            None => Box::new(FakeSpdySessionClientSocket),
        };
        // CreateSpdySession's ClientSocketHandle, whose connect job resolves the host, connects and completes the
        // TLS handshake at once.
        let now = runner.now_ticks();
        let mut connection = StreamSocketHandle::new(socket, SocketReuseType::Unused);
        connection.set_connect_timing(ConnectTiming {
            domain_lookup_start: now,
            domain_lookup_end: now,
            connect_start: now,
            connect_end: now,
            ssl_start: now,
            ssl_end: now,
        });
        session.initialize_with_socket_handle(connection, Rc::downgrade(&pool_dyn));
        inner.move_socket_tasks();
        session.set_time_to_buffer_small_window_updates(TimeDelta::MAX);
        Self {
            inner,
            pool,
            http_server_properties,
        }
    }

    /// spdy_session_pool_->http_server_properties().
    pub fn http_server_properties(&self) -> &HttpServerProperties {
        &self.http_server_properties
    }

    pub fn session(&self) -> WeakPtr<SpdySession> {
        self.inner.session.borrow().clone()
    }

    pub fn runner(&self) -> &Rc<SingleThreadTaskRunner> {
        &self.inner.runner
    }

    /// base::RunLoop().RunUntilIdle().
    pub fn run_until_idle(&self) {
        self.inner.runner.run_until_idle();
    }

    /// RunLoop::Run until `done`, which a task makes true as a quit closure would: tasks run one at a time, and
    /// mock time moves to a delayed task when nothing is due, as MOCK_TIME's idle loop does.
    pub fn run_until(&self, done: impl Fn() -> bool) {
        while !done() {
            assert!(
                self.inner.runner.has_pending_task(),
                "the run loop would wait forever: no task is left to quit it"
            );
            self.inner.runner.process_next_n_tasks(Some(1));
        }
    }

    /// base::test::RunUntil: the loop runs until `condition` holds, which is read only once no task is due, as
    /// CurrentThread's next-idle callback reads it; while it does not, mock time moves to the next delayed task.
    pub fn run_until_condition(&self, condition: impl Fn() -> bool) {
        loop {
            self.inner.runner.run_until_idle();
            if condition() {
                return;
            }
            assert!(
                self.inner.runner.has_pending_task(),
                "RunUntil would time out: no task is left to make its condition true"
            );
            self.inner.runner.process_next_n_tasks(Some(1));
        }
    }

    /// SequencedSocketData::IsPaused.
    pub fn is_paused(&self) -> bool {
        self.inner.sequenced().borrow().is_paused()
    }

    /// SequencedSocketData::RunUntilPaused: runs the loop until the data reaches a pause.
    pub fn run_until_paused(&self) {
        let sequenced = self.inner.sequenced().clone();
        self.run_until(|| sequenced.borrow().is_paused());
    }

    /// TaskEnvironment::FastForwardBy.
    pub fn fast_forward_by(&self, delta: TimeDelta) {
        self.inner.runner.fast_forward_by(delta);
    }

    /// TaskEnvironment::FastForwardUntilNoTasksRemain.
    pub fn fast_forward_until_no_tasks_remain(&self) {
        self.inner.runner.fast_forward_until_no_tasks_remain();
    }

    /// TaskEnvironment::AdvanceClock: the clock moves by `delta` and no task runs.
    pub fn advance_clock(&self, delta: TimeDelta) {
        self.inner.runner.advance_tick_clock(delta);
    }

    /// TaskEnvironment::NextMainThreadPendingTaskDelay.
    pub fn next_main_thread_pending_task_delay(&self) -> TimeDelta {
        self.inner.runner.next_pending_task_delay()
    }

    /// TaskEnvironment::MainThreadIsIdle: no task is due now.
    pub fn main_thread_is_idle(&self) -> bool {
        self.inner.runner.next_pending_task_delay() > TimeDelta::default()
    }

    /// base::TimeTicks::Now.
    pub fn now_ticks(&self) -> TimeTicks {
        self.inner.runner.now_ticks()
    }

    /// SequencedSocketData::Resume: an event the resume completes at once completes within the call, as Chrome's
    /// Resume runs OnReadComplete or OnWriteComplete, and the socket its callback, before returning.
    pub fn resume(&self) {
        let resumed = self.inner.sequenced().borrow_mut().resume();
        self.inner.move_socket_tasks();
        match resumed {
            Some(Resumed::Read) => self.inner.run_socket_task(Task::SequencedReadComplete),
            Some(Resumed::Write) => self.inner.run_socket_task(Task::SequencedWriteComplete),
            None => {}
        }
    }

    /// SocketDataProvider::set_silently_closed.
    pub fn set_silently_closed(&self) {
        self.inner.mock().data.borrow_mut().set_silently_closed();
    }

    pub fn all_read_data_consumed(&self) -> bool {
        self.inner.mock().data.borrow().all_read_data_consumed()
    }

    pub fn all_write_data_consumed(&self) -> bool {
        self.inner.mock().data.borrow().all_write_data_consumed()
    }
}

impl Drop for SessionEnv {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.pool.close_all_sessions_and_remove();
        }
    }
}

/// TestCompletionCallback: records the result a completion callback runs with.
#[derive(Default)]
pub struct TestCompletionCallback {
    result: Rc<Cell<Option<NetError>>>,
}

impl TestCompletionCallback {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn callback(&self) -> CompletionOnceCallback {
        let result = self.result.clone();
        Box::new(move |rv| result.set(Some(rv)))
    }

    /// SetResult, for a callback a test composes itself.
    pub fn set_result(&self, rv: NetError) {
        self.result.set(Some(rv));
    }

    pub fn have_result(&self) -> bool {
        self.result.get().is_some()
    }

    /// WaitForResult: runs the loop only until the callback has run, then takes its result.
    pub fn wait_for_result(&self, env: &SessionEnv) -> NetError {
        env.run_until(|| self.have_result());
        self.result.take().expect("the callback ran")
    }

    /// GetResult: `result`, or the callback's once it runs when `result` is ERR_IO_PENDING.
    pub fn get_result(&self, result: NetError, env: &SessionEnv) -> NetError {
        if result != ERR_IO_PENDING {
            return result;
        }
        self.wait_for_result(env)
    }
}

/// CreateStreamSynchronously: a stream of `session`'s, or null when the request does not complete at once.
pub fn create_stream_synchronously(
    stream_type: SpdyStreamType,
    session: &WeakPtr<SpdySession>,
    url: &Gurl,
    priority: RequestPriority,
) -> WeakPtr<SpdyStream> {
    create_stream_synchronously_detecting(
        stream_type,
        session,
        url,
        priority,
        false,
        TimeDelta::default(),
    )
}

/// CreateStreamSynchronously with its detect_broken_connection and heartbeat_interval arguments.
pub fn create_stream_synchronously_detecting(
    stream_type: SpdyStreamType,
    session: &WeakPtr<SpdySession>,
    url: &Gurl,
    priority: RequestPriority,
    detect_broken_connection: bool,
    heartbeat_interval: TimeDelta,
) -> WeakPtr<SpdyStream> {
    let stream_request = SpdyStreamRequest::new();
    let rv = stream_request.start_request(
        stream_type,
        session,
        url,
        false,
        priority,
        Box::new(|_| panic!("a synchronous request runs no callback")),
        detect_broken_connection,
        heartbeat_interval,
    );
    if rv == OK {
        stream_request.release_stream()
    } else {
        WeakPtr::null()
    }
}

/// StreamReleaserCallback: a completed request's stream is released and cancelled.
#[derive(Default)]
pub struct StreamReleaserCallback {
    result: TestCompletionCallback,
}

impl StreamReleaserCallback {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn make_callback(&self, request: &Rc<SpdyStreamRequest>) -> CompletionOnceCallback {
        let request = Rc::downgrade(request);
        let result = self.result.result.clone();
        Box::new(move |rv| {
            if rv == OK {
                let request = request.upgrade().expect("the request is alive");
                request
                    .release_stream()
                    .get()
                    .expect("the request made a stream")
                    .cancel(ERR_ABORTED);
            }
            result.set(Some(rv));
        })
    }

    pub fn wait_for_result(&self, env: &SessionEnv) -> NetError {
        self.result.wait_for_result(env)
    }
}

/// What a test delegate does beyond StreamDelegateBase, as its Chrome subclass overrides it.
pub trait StreamDelegateKind: Sized + 'static {
    fn on_headers_sent(delegate: &StreamDelegateBase<Self>) {
        delegate.record_headers_sent();
    }

    fn on_headers_received(
        delegate: &StreamDelegateBase<Self>,
        response_headers: &HttpHeaderBlock,
    ) {
        delegate.record_response_headers(response_headers);
    }

    fn on_data_received(delegate: &StreamDelegateBase<Self>, buffer: Option<SpdyBuffer>) {
        delegate.queue_received_data(buffer);
    }

    fn on_data_sent(_delegate: &StreamDelegateBase<Self>) {}

    fn on_trailers(_delegate: &StreamDelegateBase<Self>, _trailers: &HttpHeaderBlock) {}

    fn on_close(delegate: &StreamDelegateBase<Self>, status: NetError) {
        delegate.record_close(status);
    }
}

/// StreamDelegateBase: records what the stream reports, and its close status for WaitForClose.
pub struct StreamDelegateBase<K> {
    stream: RefCell<WeakPtr<SpdyStream>>,
    stream_id: Cell<SpdyStreamId>,
    send_headers_completed: Cell<bool>,
    early_hints: RefCell<Vec<HttpHeaderBlock>>,
    response_headers: RefCell<HttpHeaderBlock>,
    received_data_queue: RefCell<SpdyReadQueue>,
    callback: TestCompletionCallback,
    /// The stream's load timing, recorded as it closes.
    load_timing_info: Cell<LoadTimingInfo>,
    kind: K,
}

impl<K: StreamDelegateKind> StreamDelegateBase<K> {
    /// A delegate of `kind`, for a test's own delegate class.
    pub fn with_kind(stream: &WeakPtr<SpdyStream>, kind: K) -> Rc<Self> {
        Rc::new(Self {
            stream: RefCell::new(stream.clone()),
            stream_id: Cell::new(0),
            send_headers_completed: Cell::new(false),
            early_hints: RefCell::new(Vec::new()),
            response_headers: RefCell::new(HttpHeaderBlock::new()),
            received_data_queue: RefCell::new(SpdyReadQueue::new()),
            callback: TestCompletionCallback::new(),
            load_timing_info: Cell::new(LoadTimingInfo::default()),
            kind,
        })
    }

    /// WaitForClose: runs the loop until the stream closed; its close status.
    pub fn wait_for_close(&self, env: &SessionEnv) -> NetError {
        let result = self.callback.wait_for_result(env);
        assert!(self.stream.borrow().get().is_none());
        result
    }

    pub fn stream_is_closed(&self) -> bool {
        self.stream.borrow().get().is_none()
    }

    pub fn stream_id(&self) -> SpdyStreamId {
        self.stream_id.get()
    }

    pub fn send_headers_completed(&self) -> bool {
        self.send_headers_completed.get()
    }

    /// The 103 Early Hints responses' headers, in order.
    pub fn early_hints(&self) -> std::cell::Ref<'_, Vec<HttpHeaderBlock>> {
        self.early_hints.borrow()
    }

    /// GetLoadTimingInfo: the stream's, as it was when it closed.
    pub fn get_load_timing_info(&self) -> LoadTimingInfo {
        assert!(self.stream_is_closed());
        self.load_timing_info.get()
    }

    /// GetResponseHeaderValue: the header's value, or empty.
    pub fn get_response_header_value(&self, name: impl AsRef<[u8]>) -> String {
        self.response_headers
            .borrow()
            .find(name.as_ref())
            .map(|(_, value)| String::from_utf8_lossy(value).into_owned())
            .unwrap_or_default()
    }

    /// TakeReceivedData: the bytes received so far, drained.
    pub fn take_received_data(&self) -> Vec<u8> {
        let mut queue = self.received_data_queue.borrow_mut();
        let len = queue.get_total_size();
        let mut received_data = vec![0u8; len];
        if len > 0 {
            assert_eq!(queue.dequeue(&mut received_data), len);
        }
        received_data
    }

    pub fn kind(&self) -> &K {
        &self.kind
    }

    /// The stream, for a delegate that writes from a callback.
    fn stream(&self) -> Rc<SpdyStream> {
        self.stream.borrow().get().expect("the stream is alive")
    }

    pub fn record_headers_sent(&self) {
        self.stream_id.set(self.stream().stream_id());
        assert_ne!(self.stream_id.get(), 0);
        self.send_headers_completed.set(true);
    }

    fn record_response_headers(&self, response_headers: &HttpHeaderBlock) {
        assert!(self.send_headers_completed.get());
        self.response_headers.replace(response_headers.clone());
    }

    /// StreamDelegateBase::OnClose.
    pub fn record_close(&self, status: NetError) {
        let stream = self.stream.borrow().get();
        let Some(stream) = stream else { return };
        self.stream_id.set(stream.stream_id());
        let mut load_timing_info = self.load_timing_info.get();
        stream.get_load_timing_info(&mut load_timing_info);
        self.load_timing_info.set(load_timing_info);
        self.stream.replace(WeakPtr::null());
        self.callback.set_result(status);
    }

    fn queue_received_data(&self, buffer: Option<SpdyBuffer>) {
        if let Some(buffer) = buffer {
            self.received_data_queue.borrow_mut().enqueue(buffer);
        }
    }
}

impl<K: StreamDelegateKind> SpdyStreamDelegate for StreamDelegateBase<K> {
    fn on_headers_sent(&self) {
        K::on_headers_sent(self);
    }

    fn on_early_hints_received(&self, headers: &HttpHeaderBlock) {
        assert!(self.send_headers_completed.get());
        self.early_hints.borrow_mut().push(headers.clone());
    }

    fn on_headers_received(&self, response_headers: &HttpHeaderBlock) {
        K::on_headers_received(self, response_headers);
    }

    fn on_data_received(&self, buffer: Option<SpdyBuffer>) {
        K::on_data_received(self, buffer);
    }

    fn on_data_sent(&self) {
        K::on_data_sent(self);
    }

    fn on_trailers(&self, trailers: &HttpHeaderBlock) {
        K::on_trailers(self, trailers);
    }

    fn on_close(&self, status: NetError) {
        K::on_close(self, status);
    }

    fn can_grease_frame_type(&self) -> bool {
        false
    }
}

/// StreamDelegateDoNothing.
pub struct DoNothing;
impl StreamDelegateKind for DoNothing {}
pub type StreamDelegateDoNothing = StreamDelegateBase<DoNothing>;

impl StreamDelegateDoNothing {
    pub fn new(stream: &WeakPtr<SpdyStream>) -> Rc<Self> {
        Self::with_kind(stream, DoNothing)
    }
}

/// StreamDelegateConsumeData: received data is consumed at once.
pub struct ConsumeData;
impl StreamDelegateKind for ConsumeData {
    fn on_data_received(_delegate: &StreamDelegateBase<Self>, buffer: Option<SpdyBuffer>) {
        let mut buffer = buffer.expect("the delegate is given data");
        let size = buffer.get_remaining_size();
        buffer.consume(size);
    }
}
pub type StreamDelegateConsumeData = StreamDelegateBase<ConsumeData>;

impl StreamDelegateConsumeData {
    pub fn new(stream: &WeakPtr<SpdyStream>) -> Rc<Self> {
        Self::with_kind(stream, ConsumeData)
    }
}

/// StreamDelegateSendImmediate: sends its data, with more to follow, when the response headers arrive.
pub struct SendImmediate {
    data: Vec<u8>,
}

impl SendImmediate {
    pub fn new(data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
        }
    }

    /// StreamDelegateSendImmediate::OnHeadersReceived, for a delegate kind that extends it.
    pub fn on_headers_received<K: StreamDelegateKind>(
        &self,
        delegate: &StreamDelegateBase<K>,
        response_headers: &HttpHeaderBlock,
    ) {
        delegate.record_response_headers(response_headers);
        let buf = string_io_buffer(&self.data);
        delegate
            .stream()
            .send_data(&buf, buf.size(), SpdySendStatus::MoreDataToSend);
    }
}

impl StreamDelegateKind for SendImmediate {
    fn on_headers_received(
        delegate: &StreamDelegateBase<Self>,
        response_headers: &HttpHeaderBlock,
    ) {
        delegate
            .kind
            .on_headers_received(delegate, response_headers);
    }
}
pub type StreamDelegateSendImmediate = StreamDelegateBase<SendImmediate>;

impl StreamDelegateSendImmediate {
    pub fn new(stream: &WeakPtr<SpdyStream>, data: &[u8]) -> Rc<Self> {
        Self::with_kind(stream, SendImmediate::new(data))
    }
}

/// StreamDelegateWithBody: sends its body, ending the stream, once the request headers are sent.
pub struct WithBody {
    buf: IoBuffer,
}

impl WithBody {
    pub fn new(data: &[u8]) -> Self {
        Self {
            buf: string_io_buffer(data),
        }
    }

    /// StreamDelegateWithBody::OnHeadersSent, for a delegate kind that extends it.
    pub fn on_headers_sent<K: StreamDelegateKind>(&self, delegate: &StreamDelegateBase<K>) {
        delegate.record_headers_sent();
        delegate
            .stream()
            .send_data(&self.buf, self.buf.size(), SpdySendStatus::NoMoreDataToSend);
    }
}

impl StreamDelegateKind for WithBody {
    fn on_headers_sent(delegate: &StreamDelegateBase<Self>) {
        delegate.kind.on_headers_sent(delegate);
    }
}
pub type StreamDelegateWithBody = StreamDelegateBase<WithBody>;

impl StreamDelegateWithBody {
    pub fn new(stream: &WeakPtr<SpdyStream>, data: &[u8]) -> Rc<Self> {
        Self::with_kind(stream, WithBody::new(data))
    }
}

/// StreamDelegateDetectEOF: notes the end of the stream's data.
pub struct DetectEof {
    eof_detected: Cell<bool>,
}
impl StreamDelegateKind for DetectEof {
    fn on_data_received(delegate: &StreamDelegateBase<Self>, buffer: Option<SpdyBuffer>) {
        if buffer.is_none() {
            delegate.kind.eof_detected.set(true);
        }
    }
}
pub type StreamDelegateDetectEof = StreamDelegateBase<DetectEof>;

impl StreamDelegateDetectEof {
    pub fn new(stream: &WeakPtr<SpdyStream>) -> Rc<Self> {
        Self::with_kind(
            stream,
            DetectEof {
                eof_detected: Cell::new(false),
            },
        )
    }

    pub fn eof_detected(&self) -> bool {
        self.kind.eof_detected.get()
    }
}

/// ClosingDelegate: closes its stream when the stream closes.
pub struct ClosingDelegate {
    stream: WeakPtr<SpdyStream>,
}

impl ClosingDelegate {
    pub fn new(stream: &WeakPtr<SpdyStream>) -> Rc<Self> {
        assert!(stream.get().is_some());
        Rc::new(Self {
            stream: stream.clone(),
        })
    }

    pub fn stream_is_closed(&self) -> bool {
        self.stream.get().is_none()
    }
}

impl SpdyStreamDelegate for ClosingDelegate {
    fn on_headers_sent(&self) {}

    fn on_early_hints_received(&self, _headers: &HttpHeaderBlock) {}

    fn on_headers_received(&self, _response_headers: &HttpHeaderBlock) {}

    fn on_data_received(&self, _buffer: Option<SpdyBuffer>) {}

    fn on_data_sent(&self) {}

    fn on_trailers(&self, _trailers: &HttpHeaderBlock) {}

    /// OnClose: the stream may still be alive, if this is its delegate.
    fn on_close(&self, _status: NetError) {
        self.stream.get().expect("the stream is alive").close();
    }

    fn can_grease_frame_type(&self) -> bool {
        false
    }
}

/// Attaches `delegate` to `stream`; the test keeps the delegate alive.
pub fn set_delegate<D: SpdyStreamDelegate + 'static>(
    stream: &WeakPtr<SpdyStream>,
    delegate: &Rc<D>,
) {
    let delegate: Rc<dyn SpdyStreamDelegate> = delegate.clone();
    stream
        .get()
        .expect("the stream is alive")
        .set_delegate(Rc::downgrade(&delegate));
}
