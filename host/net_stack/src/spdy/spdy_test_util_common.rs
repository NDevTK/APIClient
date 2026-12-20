//! Chromium net/spdy/spdy_test_util_common.cc and spdy_stream_test_util.cc at 155.0.8059.84, the parts the
//! session tests use: SpdyTestUtil's frames, the session parameters SpdySessionDependencies and HttpNetworkSession
//! give, a session over a SequencedSocketData with a test pool, CreateStreamSynchronously and
//! StreamDelegateDoNothing.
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
use super::spdy_http_utils::convert_request_priority_to_spdy_priority;
use super::spdy_session::{
    DEFAULT_INITIAL_WINDOW_SIZE, SPDY_SESSION_MAX_QUEUED_CAPPED_FRAMES, SpdySession,
    SpdySessionParams, SpdySessionPool, SpdyStreamRequest,
};
use super::spdy_stream::{SpdyStream, SpdyStreamDelegate, SpdyStreamType};
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Time, TimeDelta, TimeTicks};
use crate::base::weak_ptr::WeakPtr;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_framer::{CompressionOption, SpdyFramer};
use crate::quiche::http2::core::spdy_protocol::{
    SETTINGS_ENABLE_PUSH, SETTINGS_HEADER_TABLE_SIZE, SETTINGS_INITIAL_WINDOW_SIZE,
    SETTINGS_MAX_HEADER_LIST_SIZE, SettingsMap, SpdyErrorCode, SpdyGoAwayIR, SpdyHeadersIR,
    SpdyPingIR, SpdySerializedFrame, SpdySettingsIR, SpdyStreamId, spdy3_priority_to_http2_weight,
};
use crate::socket::socket_test_util::{
    IoMode, MockRead, MockTcpClientSocket, MockWrite, SequencedSocketData, Task, TaskRunner,
};
use crate::socket::stream_socket::StreamSocket;
use crate::ssl::ssl_info::SslInfo;
use crate::url::gurl::Gurl;

pub const DEFAULT_URL: &str = "https://www.example.org/";

/// http_network_session.h's kSpdyMaxHeaderTableSize and kSpdyMaxHeaderListSize, and
/// http_network_session.cc's kSpdyDisablePush.
const SPDY_MAX_HEADER_TABLE_SIZE: u32 = 64 * 1024;
const SPDY_MAX_HEADER_LIST_SIZE: u32 = 256 * 1024;
const SPDY_DISABLE_PUSH: u32 = 0;

/// CreateMockRead(frame, seq): an ASYNC read of `frame`.
pub fn create_mock_read(frame: &SpdySerializedFrame, seq: usize) -> MockRead {
    MockRead::new(IoMode::Async, seq, frame.data())
}

/// CreateMockRead(frame, seq, mode).
pub fn create_mock_read_mode(frame: &SpdySerializedFrame, seq: usize, mode: IoMode) -> MockRead {
    MockRead::new(mode, seq, frame.data())
}

/// CreateMockWrite(frame, seq): an ASYNC write of `frame`.
pub fn create_mock_write(frame: &SpdySerializedFrame, seq: usize) -> MockWrite {
    MockWrite::new(IoMode::Async, seq, frame.data())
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
    /// The streams of each priority, in creation order, for the dependency a new request's HEADERS names.
    priority_to_stream_id_list: BTreeMap<RequestPriority, Vec<SpdyStreamId>>,
}

impl SpdyTestUtil {
    pub fn new() -> Self {
        Self {
            headerless_spdy_framer: SpdyFramer::new(CompressionOption::EnableCompression),
            request_spdy_framer: SpdyFramer::new(CompressionOption::EnableCompression),
            priority_to_stream_id_list: BTreeMap::new(),
        }
    }

    /// ConstructHeaderBlock: the request pseudo-headers in Chrome's order.
    pub fn construct_header_block(method: &str, url: &str) -> HttpHeaderBlock {
        let (scheme, host, path) = parse_url(url);
        let mut headers = HttpHeaderBlock::new();
        headers.insert((b":method", method.as_bytes()));
        headers.insert((b":authority", host.as_bytes()));
        headers.insert((b":scheme", scheme.as_bytes()));
        headers.insert((b":path", path.as_bytes()));
        headers
    }

    pub fn construct_get_header_block(url: &str) -> HttpHeaderBlock {
        Self::construct_header_block("GET", url)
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

    /// ConstructSpdyGet(extra_headers, stream_id, priority) over the default URL, with no extra headers.
    pub fn construct_spdy_get(
        &mut self,
        stream_id: SpdyStreamId,
        request_priority: RequestPriority,
    ) -> SpdySerializedFrame {
        let block = Self::construct_get_header_block(DEFAULT_URL);
        self.construct_spdy_headers(stream_id, block, request_priority, true)
    }

    /// ConstructSpdyHeaders: a request's HEADERS, its parent the newest stream of the same or a higher priority,
    /// as Http2PriorityDependencies picks it.
    pub fn construct_spdy_headers(
        &mut self,
        stream_id: SpdyStreamId,
        block: HttpHeaderBlock,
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
    /// TimeFunc; None is base::TimeTicks::Now.
    pub time_func: Option<Rc<dyn Fn() -> TimeTicks>>,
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
            time_func: None,
        }
    }
}

impl SpdySessionDependencies {
    /// AddDefaultHttp2Settings.
    fn initial_settings(&self) -> SettingsMap {
        let mut settings = self.http2_settings.clone();
        settings.insert(SETTINGS_ENABLE_PUSH, SPDY_DISABLE_PUSH);
        settings
            .entry(SETTINGS_HEADER_TABLE_SIZE)
            .or_insert(SPDY_MAX_HEADER_TABLE_SIZE);
        settings
            .entry(SETTINGS_MAX_HEADER_LIST_SIZE)
            .or_insert(SPDY_MAX_HEADER_LIST_SIZE);
        settings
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
        self.socket.borrow().get_peer_address()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

struct SessionEnvInner {
    runner: Rc<SingleThreadTaskRunner>,
    socket_tasks: TaskRunner,
    data: Rc<RefCell<SequencedSocketData>>,
    socket: Rc<RefCell<MockTcpClientSocket>>,
    session: RefCell<WeakPtr<SpdySession>>,
}

impl SessionEnvInner {
    /// Moves the socket's newly posted callbacks onto the runner, in order.
    fn move_socket_tasks(self: &Rc<Self>) {
        loop {
            let task = self.socket_tasks.borrow_mut().pop_front();
            let Some(task) = task else { break };
            let env = Rc::downgrade(self);
            self.runner.post_task(Box::new(move || {
                if let Some(env) = env.upgrade() {
                    env.run_socket_task(task);
                }
            }));
        }
    }

    /// Runs a socket callback. Once the session is destroyed its socket is gone, so the data provider's
    /// completions reach no socket, as SequencedSocketData's do once its socket detached.
    fn run_socket_task(self: &Rc<Self>, task: Task) {
        let socket_alive = self.session.borrow().get().is_some();
        match task {
            Task::SequencedReadComplete => {
                let read = self.data.borrow_mut().on_read_complete();
                self.move_socket_tasks();
                if !socket_alive {
                    return;
                }
                let rv = self.socket.borrow_mut().on_read_complete(read);
                self.signal_read(rv);
            }
            Task::SequencedWriteComplete => {
                let rv = self.data.borrow_mut().on_write_complete();
                self.move_socket_tasks();
                if !socket_alive {
                    return;
                }
                let rv = self.socket.borrow_mut().on_write_complete(rv);
                self.signal_write(rv);
            }
            Task::ReadIfReadyCallback(result) => {
                let rv = self.socket.borrow_mut().run_read_if_ready_callback(result);
                if let Some(rv) = rv {
                    self.signal_read(rv);
                }
            }
            Task::WriteCallback(result) => {
                let rv = self.socket.borrow_mut().run_write_callback(result);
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

/// A SpdySessionTest's environment: the mock-time runner, the socket data, the pool and the session.
pub struct SessionEnv {
    inner: Rc<SessionEnvInner>,
    pub pool: Rc<TestPool>,
}

impl SessionEnv {
    /// CreateNetworkSession and CreateSpdySession over `reads` and `writes`.
    pub fn new(reads: &[MockRead], writes: &[MockWrite], deps: &SpdySessionDependencies) -> Self {
        let runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        let socket_tasks = TaskRunner::default();
        let data = Rc::new(RefCell::new(SequencedSocketData::new(
            reads,
            writes,
            &socket_tasks,
        )));
        let socket = Rc::new(RefCell::new(MockTcpClientSocket::new(&data)));
        let inner = Rc::new(SessionEnvInner {
            runner: runner.clone(),
            socket_tasks,
            data,
            socket: socket.clone(),
            session: RefCell::new(WeakPtr::null()),
        });
        let pool = Rc::new(TestPool::default());
        let params = SpdySessionParams {
            enable_sending_initial_data: deps.enable_sending_initial_data,
            enable_ping_based_connection_checking: deps.enable_ping,
            session_max_recv_window_size: deps.session_max_recv_window_size,
            session_max_queued_capped_frames: deps.session_max_queued_capped_frames,
            initial_settings: deps.initial_settings(),
            enable_http2_settings_grease: false,
            greased_http2_frame: None,
            http2_end_stream_with_data_frame: deps.http2_end_stream_with_data_frame,
            enable_priority_update: deps.enable_priority_update,
        };
        let time_func: Box<dyn Fn() -> TimeTicks> = match &deps.time_func {
            Some(f) => {
                let f = f.clone();
                Box::new(move || f())
            }
            None => {
                let runner = runner.clone();
                Box::new(move || runner.now_ticks())
            }
        };
        let session = SpdySession::new(params, &runner, time_func);
        inner.session.replace(session.get_weak_ptr());
        pool.sessions.borrow_mut().push(session.clone());
        let pool_dyn: Rc<dyn SpdySessionPool> = pool.clone();
        session.initialize_with_socket(
            Box::new(TestSocket {
                socket,
                env: Rc::downgrade(&inner),
            }),
            Rc::downgrade(&pool_dyn),
        );
        inner.move_socket_tasks();
        Self { inner, pool }
    }

    pub fn session(&self) -> WeakPtr<SpdySession> {
        self.inner.session.borrow().clone()
    }

    /// base::RunLoop().RunUntilIdle().
    pub fn run_until_idle(&self) {
        self.inner.runner.run_until_idle();
    }

    /// TaskEnvironment::FastForwardUntilNoTasksRemain.
    pub fn fast_forward_until_no_tasks_remain(&self) {
        self.inner.runner.fast_forward_until_no_tasks_remain();
    }

    /// base::TimeTicks::Now.
    pub fn now_ticks(&self) -> TimeTicks {
        self.inner.runner.now_ticks()
    }

    /// SequencedSocketData::Resume: an event the resume completes at once runs as its posted task would.
    pub fn resume(&self) {
        let resumed = self.inner.data.borrow_mut().resume();
        self.inner.move_socket_tasks();
        match resumed {
            Some(crate::socket::socket_test_util::Resumed::Read) => {
                let env = self.inner.clone();
                self.inner.runner.post_task(Box::new(move || {
                    env.run_socket_task(Task::SequencedReadComplete);
                }));
            }
            Some(crate::socket::socket_test_util::Resumed::Write) => {
                let env = self.inner.clone();
                self.inner.runner.post_task(Box::new(move || {
                    env.run_socket_task(Task::SequencedWriteComplete);
                }));
            }
            None => {}
        }
    }

    pub fn all_read_data_consumed(&self) -> bool {
        self.inner.data.borrow().all_read_data_consumed()
    }

    pub fn all_write_data_consumed(&self) -> bool {
        self.inner.data.borrow().all_write_data_consumed()
    }
}

/// CreateStreamSynchronously: a stream of `session`'s, or null when the request does not complete at once.
pub fn create_stream_synchronously(
    stream_type: SpdyStreamType,
    session: &WeakPtr<SpdySession>,
    url: &Gurl,
    priority: RequestPriority,
) -> WeakPtr<SpdyStream> {
    let stream_request = SpdyStreamRequest::new();
    let rv = stream_request.start_request(
        stream_type,
        session,
        url,
        false,
        priority,
        Box::new(|_| panic!("a synchronous request runs no callback")),
        false,
        TimeDelta::default(),
    );
    if rv == OK {
        stream_request.release_stream()
    } else {
        WeakPtr::null()
    }
}

/// StreamDelegateBase and StreamDelegateDoNothing: records what the stream reports.
pub struct StreamDelegateDoNothing {
    stream: RefCell<WeakPtr<SpdyStream>>,
    stream_id: Cell<SpdyStreamId>,
    send_headers_completed: Cell<bool>,
    response_headers: RefCell<HttpHeaderBlock>,
    callback_result: Cell<Option<NetError>>,
}

impl StreamDelegateDoNothing {
    pub fn new(stream: &WeakPtr<SpdyStream>) -> Rc<Self> {
        Rc::new(Self {
            stream: RefCell::new(stream.clone()),
            stream_id: Cell::new(0),
            send_headers_completed: Cell::new(false),
            response_headers: RefCell::new(HttpHeaderBlock::new()),
            callback_result: Cell::new(None),
        })
    }

    /// WaitForClose's result, once the stream closed.
    pub fn closed_status(&self) -> Option<NetError> {
        self.callback_result.get()
    }
}

impl SpdyStreamDelegate for StreamDelegateDoNothing {
    fn on_headers_sent(&self) {
        let stream = self.stream.borrow().get().expect("the stream is alive");
        self.stream_id.set(stream.stream_id());
        assert_ne!(self.stream_id.get(), 0);
        self.send_headers_completed.set(true);
    }

    fn on_early_hints_received(&self, _headers: &HttpHeaderBlock) {}

    fn on_headers_received(&self, response_headers: &HttpHeaderBlock) {
        assert!(self.response_headers.borrow().is_empty());
        self.response_headers.replace(response_headers.clone());
    }

    fn on_data_received(&self, _buffer: Option<SpdyBuffer>) {}

    fn on_data_sent(&self) {}

    fn on_trailers(&self, _trailers: &HttpHeaderBlock) {}

    fn on_close(&self, status: NetError) {
        self.callback_result.set(Some(status));
        self.stream.replace(WeakPtr::null());
    }

    fn can_grease_frame_type(&self) -> bool {
        false
    }
}

/// Attaches `delegate` to `stream`.
pub fn set_delegate(stream: &WeakPtr<SpdyStream>, delegate: &Rc<StreamDelegateDoNothing>) {
    let delegate: Rc<dyn SpdyStreamDelegate> = delegate.clone();
    stream
        .get()
        .expect("the stream is alive")
        .set_delegate(Rc::downgrade(&delegate));
}
