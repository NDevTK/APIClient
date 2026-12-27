//! Chromium net/spdy/spdy_session_unittest.cc at 159.0.8154.112, every case in the file's order; a case not ported
//! is named where it would be, with the reason. HasSpdySession(pool, key) reads the test pool's available
//! sessions, which hold the one session a test makes.
//! Each test runs on mock time, so SpdySessionTest's real-time cases see a delayed task run when the loop waits
//! for it, as a real loop would.

use super::multiplexed_session::MultiplexedSession;
use super::spdy_buffer::SpdyBuffer;
use super::spdy_session::*;
use super::spdy_session_key::SpdySessionKey;
use super::spdy_session_test_util::SpdySessionTestTaskObserver;
use super::spdy_stream::{SpdySendStatus, SpdyStream, SpdyStreamType};
use super::spdy_test_util_common::*;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::time::{TimeDelta, TimeTicks};
use crate::base::weak_ptr::WeakPtr;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_protocol::{
    FRAME_HEADER_SIZE, HTTP2_CONNECTION_HEADER_PREFIX, SESSION_FLOW_CONTROL_STREAM_ID,
    SETTINGS_DEPRECATE_HTTP2_PRIORITIES, SETTINGS_ENABLE_CONNECT_PROTOCOL, SETTINGS_ENABLE_PUSH,
    SETTINGS_HEADER_TABLE_SIZE, SETTINGS_INITIAL_WINDOW_SIZE, SETTINGS_MAX_CONCURRENT_STREAMS,
    SETTINGS_MAX_HEADER_LIST_SIZE, SettingsMap, SpdyErrorCode, SpdySerializedFrame,
};
use crate::quiche::http2::hpack::hpack_constants::DEFAULT_HEADER_TABLE_SIZE_SETTING;
use crate::socket::socket_test_util::{IoMode, MockRead, MockWrite};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use url::Url;

const MEDIUM: RequestPriority = RequestPriority::Medium;
const LOWEST: RequestPriority = RequestPriority::Lowest;
const HIGHEST: RequestPriority = RequestPriority::Highest;

/// kBodyData with its size, std::size of the literal, so its NUL is sent.
const BODY_DATA: &[u8] = b"Body data\0";

/// TheNearFuture: base::TimeTicks::Now plus the test's g_time_delta.
fn the_near_future(g_time_delta: &Rc<Cell<TimeDelta>>) -> Rc<dyn Fn(TimeTicks) -> TimeTicks> {
    let g_time_delta = g_time_delta.clone();
    Rc::new(move |now| now + g_time_delta.get())
}

/// SlowReads: each read of the time is YIELD_AFTER_DURATION_MILLISECONDS twice over later than the last.
fn slow_reads(g_time_delta: &Rc<Cell<TimeDelta>>) -> Rc<dyn Fn(TimeTicks) -> TimeTicks> {
    let g_time_delta = g_time_delta.clone();
    Rc::new(move |now| {
        g_time_delta.set(
            g_time_delta.get()
                + TimeDelta::from_milliseconds(2 * YIELD_AFTER_DURATION_MILLISECONDS),
        );
        now + g_time_delta.get()
    })
}

/// InstantaneousReads: the time SetUp read, the runner's start, whatever time it is.
fn instantaneous_reads() -> Rc<dyn Fn(TimeTicks) -> TimeTicks> {
    Rc::new(|_now| MOCK_TIME_START)
}

/// Two streams' GET requests, sent; the GOAWAY cases' common start.
fn send_two_gets(
    env: &SessionEnv,
    session: &WeakPtr<SpdySession>,
    test_url: &Url,
) -> [(WeakPtr<SpdyStream>, Rc<StreamDelegateDoNothing>); 2] {
    let streams = [(); 2].map(|_| {
        let stream =
            create_stream_synchronously(SpdyStreamType::RequestResponse, session, test_url, MEDIUM);
        let delegate = StreamDelegateDoNothing::new(&stream);
        set_delegate(&stream, &delegate);
        (stream, delegate)
    });
    for (stream, _) in &streams {
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
            SpdySendStatus::NoMoreDataToSend,
        );
    }
    env.run_until_idle();
    streams
}

#[test]
fn initial_read_error() {
    let reads = [MockRead::result(IoMode::Async, ERR_CONNECTION_CLOSED, 0)];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();

    assert!(session.get().is_some());
    // Flush the read.
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// StreamRequestDestroyingCallback: when it runs, it destroys the request it was given.
struct StreamRequestDestroyingCallback {
    request: Rc<RefCell<Option<Rc<SpdyStreamRequest>>>>,
    result: TestCompletionCallback,
}

impl StreamRequestDestroyingCallback {
    fn new() -> Self {
        Self {
            request: Rc::new(RefCell::new(None)),
            result: TestCompletionCallback::new(),
        }
    }

    fn set_request_to_destroy(&self, request: Rc<SpdyStreamRequest>) {
        self.request.replace(Some(request));
    }

    fn make_callback(&self) -> CompletionOnceCallback {
        let request = self.request.clone();
        let result = self.result.callback();
        Box::new(move |rv| {
            drop(request.take());
            result(rv);
        })
    }
}

/// Two requests wait at the stream limit, and the first's callback destroys the second. Closing the session runs
/// it, and nothing blows up (crbug.com/250841).
#[test]
fn pending_stream_cancelling_another() {
    let reads = [MockRead::result(IoMode::Async, 0, 0)];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    // Create the maximum number of concurrent streams.
    for _ in 0..INITIAL_MAX_CONCURRENT_STREAMS {
        let spdy_stream =
            create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
        assert!(spdy_stream.get().is_some());
    }

    let request1 = SpdyStreamRequest::new();
    let request2 = SpdyStreamRequest::new();

    let callback1 = StreamRequestDestroyingCallback::new();
    assert_eq!(
        ERR_IO_PENDING,
        request1.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            MEDIUM,
            callback1.make_callback(),
            false,
            TimeDelta::default(),
        )
    );

    // The second request's callback never runs.
    assert_eq!(
        ERR_IO_PENDING,
        request2.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            MEDIUM,
            Box::new(|_| panic!("the destroyed request's callback does not run")),
            false,
            TimeDelta::default(),
        )
    );

    callback1.set_request_to_destroy(request2);

    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "Aborting session", false);

    assert_eq!(ERR_ABORTED, callback1.result.wait_for_result(&env));
}

/// A session receiving a GOAWAY frame with no active streams closes.
#[test]
fn go_away_with_no_active_streams() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(1);
    let reads = [create_mock_read(&goaway, 0)];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();

    assert!(env.pool.has_spdy_session(&session));

    // Read and process the GOAWAY frame.
    env.run_until_idle();
    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().is_none());
}

#[test]
fn go_away_immediately_with_no_active_streams() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(1);
    let reads = [
        create_mock_read_mode(&goaway, 0, IoMode::Synchronous),
        MockRead::result(IoMode::Async, 0, 1), // EOF
    ];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    env.run_until_idle();

    assert!(session.get().is_none());
    assert!(!env.pool.has_spdy_session(&session));
    assert!(!env.all_read_data_consumed());
}

/// A session with active streams answers GOAWAY by closing the streams past its last good id, then closes once
/// the rest close.
#[test]
fn go_away_with_active_streams() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(1);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&goaway, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        MockRead::result(IoMode::Async, 0, 5), // EOF
    ];
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(3, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let [(spdy_stream1, _delegate1), (spdy_stream2, _delegate2)] =
        send_two_gets(&env, &session, &test_url);

    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(3, spdy_stream2.get().unwrap().stream_id());

    assert!(env.pool.has_spdy_session(&session));

    // Read and process the GOAWAY frame.
    env.resume();
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));

    assert!(!session.get().unwrap().is_stream_active(3));
    assert!(spdy_stream2.get().is_none());
    assert!(session.get().unwrap().is_stream_active(1));

    assert!(session.get().unwrap().is_going_away());

    // Closing the last stream closes the session.
    spdy_stream1.get().unwrap().close();
    assert!(spdy_stream1.get().is_none());

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// A GOAWAY read while one stream is active and another created closes both and the session
/// (crbug.com/547130).
#[test]
fn go_away_with_active_and_created_stream() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(0);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&goaway, 2),
    ];
    // No second request: the second stream is never activated.
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);
    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    // Activate stream 1.
    env.run_until_idle();
    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert!(session.get().unwrap().is_stream_active(1));

    // Create the stream of the next request.
    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);

    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    // Read and process the GOAWAY frame before the second stream could be activated.
    env.resume();
    env.run_until_idle();

    assert!(session.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// Two GOAWAY frames, the second closing the last active stream: the session closes after the second.
#[test]
fn go_away_twice() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway1 = spdy_util.construct_spdy_go_away(1);
    let goaway2 = spdy_util.construct_spdy_go_away(0);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&goaway1, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        create_mock_read(&goaway2, 5),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 6),
        MockRead::result(IoMode::Async, 0, 7), // EOF
    ];
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(3, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let [(spdy_stream1, _delegate1), (spdy_stream2, _delegate2)] =
        send_two_gets(&env, &session, &test_url);

    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(3, spdy_stream2.get().unwrap().stream_id());

    assert!(env.pool.has_spdy_session(&session));

    // Read and process the first GOAWAY frame.
    env.resume();
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));

    assert!(!session.get().unwrap().is_stream_active(3));
    assert!(spdy_stream2.get().is_none());
    assert!(session.get().unwrap().is_stream_active(1));
    assert!(session.get().unwrap().is_going_away());

    // Read and process the second GOAWAY frame, which closes the session.
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// A session with active streams receives a GOAWAY and is then closed; it is made unavailable in its pool once.
#[test]
fn go_away_with_active_streams_then_close() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(1);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&goaway, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        MockRead::result(IoMode::Async, 0, 5), // EOF
    ];
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(3, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let [(spdy_stream1, _delegate1), (spdy_stream2, _delegate2)] =
        send_two_gets(&env, &session, &test_url);

    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(3, spdy_stream2.get().unwrap().stream_id());

    assert!(env.pool.has_spdy_session(&session));

    // Read and process the GOAWAY frame.
    env.resume();
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));

    assert!(!session.get().unwrap().is_stream_active(3));
    assert!(spdy_stream2.get().is_none());
    assert!(session.get().unwrap().is_stream_active(1));
    assert!(session.get().unwrap().is_going_away());

    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "Aborting session", false);
    assert!(spdy_stream1.get().is_none());

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// One read holds a GOAWAY, the stream's last DATA and a second GOAWAY: the first drains the session, and the
/// rest of the read is processed gracefully (crbug.com/379469).
#[test]
fn go_away_while_draining() {
    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req, 0)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let goaway = spdy_util.construct_spdy_go_away(1);
    let body = spdy_util.construct_spdy_data_frame(1, true);

    // The GOAWAY and DATA frames, interleaved in one read.
    let joint_frames = combine_frames(&[&goaway, &body, &goaway]);
    assert_eq!(joint_frames.size(), goaway.size() * 2 + body.size());

    let reads = [
        create_mock_read(&resp, 1),
        create_mock_read(&joint_frames, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    env.run_until_idle();

    // The stream and the session closed gracefully.
    assert!(delegate.stream_is_closed());
    assert_eq!(OK, delegate.wait_for_close(&env));
    assert_eq!(UPLOAD_DATA.as_bytes(), delegate.take_received_data());
    assert!(session.get().is_none());
}

/// With a GOAWAY read, the session drains once every active stream received its END_STREAM DATA, though the peer
/// keeps the connection open (crbug.com/1510327).
#[test]
fn go_away_with_active_streams_then_end_streams() {
    const STREAM_ID1: u32 = 1;
    const STREAM_ID2: u32 = 3;

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(STREAM_ID1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(STREAM_ID2, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];

    let resp1 = spdy_util.construct_spdy_get_reply(&[], STREAM_ID1);
    let resp2 = spdy_util.construct_spdy_get_reply(&[], STREAM_ID2);

    let body1 = spdy_util.construct_spdy_data_frame(STREAM_ID1, true);
    let body2 = spdy_util.construct_spdy_data_frame(STREAM_ID2, true);

    let goaway = spdy_util.construct_spdy_go_away(STREAM_ID2);

    let reads = [
        create_mock_read(&resp1, 2),
        create_mock_read(&resp2, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4), // (1)
        create_mock_read(&goaway, 5),
        create_mock_read(&body1, 6),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 7), // (2)
        create_mock_read(&body2, 8),
        // No EOF.
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let [(spdy_stream1, _delegate1), (spdy_stream2, _delegate2)] =
        send_two_gets(&env, &session, &test_url);

    // (1) Read and process the GOAWAY frame and the response of STREAM_ID1.
    env.resume();
    env.run_until_idle();

    assert!(spdy_stream1.get().is_none());
    assert!(spdy_stream2.get().is_some());

    // (2) Read and process the response of STREAM_ID2.
    env.resume();
    env.run_until_idle();

    assert!(spdy_stream1.get().is_none());
    assert!(spdy_stream2.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());

    assert!(session.get().is_none());
}

/// Creating a stream after a GOAWAY fails.
#[test]
fn create_stream_after_go_away() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(1);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&goaway, 2),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 3),
        MockRead::result(IoMode::Async, 0, 4), // EOF
    ];
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req, 0)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    env.run_until_idle();

    assert_eq!(1, spdy_stream.get().unwrap().stream_id());

    assert!(env.pool.has_spdy_session(&session));

    // Read and process the GOAWAY frame.
    env.resume();
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().unwrap().is_stream_active(1));

    // can_send_early skips confirming the handshake. The callback is Chrome's null callback, never run.
    let stream_request = SpdyStreamRequest::new();
    let rv = stream_request.start_request(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        true,
        MEDIUM,
        Box::new(|_| panic!("a failed request runs no callback")),
        false,
        TimeDelta::default(),
    );
    assert_eq!(ERR_FAILED, rv);

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// A PUSH_PROMISE after a GOAWAY is a protocol error: the session sends its own GOAWAY and closes.
#[test]
fn headers_after_go_away() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway_received = spdy_util.construct_spdy_go_away(1);
    let push = spdy_util.construct_spdy_push_promise(1, 2, HttpHeaderBlock::new());
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&goaway_received, 2),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 3),
        create_mock_read(&push, 4),
        MockRead::result(IoMode::Async, 0, 6), // EOF
    ];
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let goaway_sent = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "PUSH_PROMISE received",
    );
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&goaway_sent, 5),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    env.run_until_idle();

    assert_eq!(1, spdy_stream.get().unwrap().stream_id());

    assert!(env.pool.has_spdy_session(&session));

    // Read and process the GOAWAY frame.
    env.resume();
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().unwrap().is_stream_active(1));

    // Read and process the PUSH_PROMISE, the GOAWAY it causes, and EOF.
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

// Not ported: NetworkChangeWithActiveStreams, which runs SpdySessionPool::OnIPAddressChanged; it lands with the
// zone's pool.

/// SpdySessionTestWithMockTime.ClientPing. The NetworkQualityEstimator's ping count is not ported.
#[test]
fn client_ping() {
    let mut spdy_util = SpdyTestUtil::new();
    let deps = SpdySessionDependencies {
        enable_ping: true,
        ..SpdySessionDependencies::default()
    };
    let read_ping = spdy_util.construct_spdy_ping(1, true);
    let reads = [
        create_mock_read(&read_ping, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let write_ping = spdy_util.construct_spdy_ping(1, false);
    let writes = [create_mock_write(&write_ping, 0)];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    let delegate = StreamDelegateSendImmediate::new(&spdy_stream1, b"");
    set_delegate(&spdy_stream1, &delegate);

    let before_ping_time = env.now_ticks();
    let live = session.get().unwrap();

    // A negative value means a preface ping is always sent.
    live.set_connection_at_risk_of_loss_time_for_test(TimeDelta::from_seconds(-1));

    // Send a PING frame. This posts CheckPingStatus() with a delay.
    live.maybe_send_preface_ping_for_test();

    assert!(live.ping_in_flight_for_test());
    assert_eq!(2, live.next_ping_id_for_test());
    assert!(live.check_ping_status_pending_for_test());

    // No second PING while one is in flight.
    live.maybe_send_preface_ping_for_test();

    assert!(live.ping_in_flight_for_test());
    assert_eq!(2, live.next_ping_id_for_test());
    assert!(live.check_ping_status_pending_for_test());
    drop(live);

    // Run the posted CheckPingStatus() task.
    env.fast_forward_until_no_tasks_remain();
    env.run_until_idle();

    let live = session.get().unwrap();
    assert!(!live.ping_in_flight_for_test());
    assert_eq!(2, live.next_ping_id_for_test());
    assert!(!live.check_ping_status_pending_for_test());
    assert!(live.last_read_time_for_test() >= before_ping_time);
    drop(live);

    env.resume();
    env.run_until_idle();

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(env.main_thread_is_idle());
    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().is_none());
    assert!(spdy_stream1.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// The peer's PING is acknowledged; the EOF after it closes the session.
#[test]
fn server_ping() {
    let mut spdy_util = SpdyTestUtil::new();
    let read_ping = spdy_util.construct_spdy_ping(2, false);
    let reads = [
        create_mock_read(&read_ping, 0),
        MockRead::result(IoMode::Synchronous, 0, 0), // EOF
    ];
    let write_ping = spdy_util.construct_spdy_ping(2, true);
    let writes = [create_mock_write(&write_ping, 0)];
    let env = SessionEnv::new_static(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    let delegate = StreamDelegateSendImmediate::new(&spdy_stream1, b"");
    set_delegate(&spdy_stream1, &delegate);

    // Flush the read completion task.
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));

    assert!(session.get().is_none());
    assert!(spdy_stream1.get().is_none());
}

/// A PING enqueued while the write loop produces a HEADERS frame posts no second write loop
/// (crbug.com/261043).
#[test]
fn ping_and_write_loop() {
    let g_time_delta = Rc::new(Cell::new(TimeDelta::default()));
    let deps = SpdySessionDependencies {
        enable_ping: true,
        time_func: Some(the_near_future(&g_time_delta)),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let write_ping = spdy_util.construct_spdy_ping(1, false);
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&write_ping, 1),
    ];

    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Shift time so that a ping is sent.
    g_time_delta.set(TimeDelta::from_seconds(11));

    env.run_until_idle();
    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "Aborting", false);

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// SpdySessionTestWithMockTime.DetectBrokenConnectionPing: a stream that asks for broken connection detection
/// makes the session ping at each heartbeat. The NetworkQualityEstimator's ping count is not ported.
#[test]
fn detect_broken_connection_ping() {
    let deps = SpdySessionDependencies {
        enable_ping: true,
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let read_ping1 = spdy_util.construct_spdy_ping(1, true);
    let read_ping2 = spdy_util.construct_spdy_ping(2, true);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&read_ping1, 2),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 5),
        create_mock_read(&read_ping2, 6),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 7),
        MockRead::result(IoMode::Async, 0, 8), // EOF
    ];
    let write_ping1 = spdy_util.construct_spdy_ping(1, false);
    let write_ping2 = spdy_util.construct_spdy_ping(2, false);
    let writes = [
        create_mock_write(&write_ping1, 0),
        create_mock_write(&write_ping2, 4),
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    const HEARTBEAT_INTERVAL: TimeDelta = TimeDelta::from_seconds(15);
    assert!(
        !session
            .get()
            .unwrap()
            .is_broken_connection_detection_enabled()
    );
    let spdy_stream1 = create_stream_synchronously_detecting(
        SpdyStreamType::Bidirectional,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(spdy_stream1.get().is_some());
    assert!(
        session
            .get()
            .unwrap()
            .is_broken_connection_detection_enabled()
    );
    let delegate = StreamDelegateSendImmediate::new(&spdy_stream1, b"");
    set_delegate(&spdy_stream1, &delegate);

    let ping_in_flight = || session.get().unwrap().ping_in_flight_for_test();
    let check_ping_status_pending = || session.get().unwrap().check_ping_status_pending_for_test();

    // A negative value means a preface ping is always sent.
    session
        .get()
        .unwrap()
        .set_connection_at_risk_of_loss_time_for_test(TimeDelta::from_seconds(-1));

    // Initially no PING is in flight and no check pending.
    assert!(!ping_in_flight());
    assert!(!check_ping_status_pending());
    // After the heartbeat interval the first PING is in flight and its status check pending.
    env.fast_forward_by(HEARTBEAT_INTERVAL);
    assert!(ping_in_flight());
    assert!(check_ping_status_pending());

    // Consume the PING ack, running what is queued up to a posted quit.
    env.resume();
    let quit = Rc::new(Cell::new(false));
    {
        let quit = quit.clone();
        env.runner()
            .post_task(crate::from_here!(), Box::new(move || quit.set(true)));
    }
    env.run_until(|| quit.get());
    assert!(!ping_in_flight());
    assert!(check_ping_status_pending());
    // Consume the pending CheckPingStatus task; the session is back at its starting state.
    env.fast_forward_by(env.next_main_thread_pending_task_delay());
    assert!(!ping_in_flight());
    assert!(!check_ping_status_pending());

    // Unblock the data and run the next heartbeat.
    env.resume();
    env.fast_forward_by(env.next_main_thread_pending_task_delay());
    assert!(ping_in_flight());
    assert!(check_ping_status_pending());

    // Consume the PING ack and the CheckPingStatus task.
    env.resume();
    env.fast_forward_by(env.next_main_thread_pending_task_delay());
    assert!(!ping_in_flight());
    assert!(!check_ping_status_pending());

    env.resume();
    env.run_until_idle();
    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(env.main_thread_is_idle());
    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().is_none());
    assert!(spdy_stream1.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// With ids for two activations and room for three streams, four streams are started and two activated: the
/// session goes away, the created and waiting streams fail, and the active ones complete before it closes.
#[test]
fn stream_id_space_exhausted() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(LAST_STREAM_ID - 2, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(LAST_STREAM_ID, MEDIUM);

    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];

    let resp1 = spdy_util.construct_spdy_get_reply(&[], LAST_STREAM_ID - 2);
    let resp2 = spdy_util.construct_spdy_get_reply(&[], LAST_STREAM_ID);

    let body1 = spdy_util.construct_spdy_data_frame(LAST_STREAM_ID - 2, true);
    let body2 = spdy_util.construct_spdy_data_frame(LAST_STREAM_ID, true);

    let reads = [
        create_mock_read(&resp1, 2),
        create_mock_read(&resp2, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        create_mock_read(&body1, 5),
        create_mock_read(&body2, 6),
        MockRead::result(IoMode::Async, 0, 7), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    // Ids for two stream activations.
    live().set_stream_hi_water_mark_for_test(LAST_STREAM_ID - 2);
    // Room for three stream creations.
    live().set_max_concurrent_streams_for_test(3);

    // Create three streams synchronously, and begin a fourth, which waits.
    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate1 = StreamDelegateDoNothing::new(&stream1);
    set_delegate(&stream1, &delegate1);

    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate2 = StreamDelegateDoNothing::new(&stream2);
    set_delegate(&stream2, &delegate2);

    let stream3 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate3 = StreamDelegateDoNothing::new(&stream3);
    set_delegate(&stream3, &delegate3);

    let request4 = SpdyStreamRequest::new();
    let callback4 = TestCompletionCallback::new();
    assert_eq!(
        ERR_IO_PENDING,
        request4.start_request(
            SpdyStreamType::RequestResponse,
            &session,
            &test_url,
            false,
            MEDIUM,
            callback4.callback(),
            false,
            TimeDelta::default(),
        )
    );

    // Streams 1-3 were created and the fourth waits. No stream is active yet.
    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(3, live().num_created_streams_for_test());
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Activate stream 1. One id remains.
    stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    env.run_until_idle();

    assert_eq!(LAST_STREAM_ID - 2, stream1.get().unwrap().stream_id());
    assert_eq!(1, live().num_active_streams_for_test());
    assert_eq!(2, live().num_created_streams_for_test());
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Activate stream 2. The id space is used up.
    stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    env.run_until_idle();

    // The active streams remain active.
    assert_eq!(LAST_STREAM_ID, stream2.get().unwrap().stream_id());
    assert_eq!(2, live().num_active_streams_for_test());

    // The session is going away. The created and waiting streams were aborted.
    assert!(live().is_going_away());
    assert_eq!(ERR_HTTP2_PROTOCOL_ERROR, delegate3.wait_for_close(&env));
    assert_eq!(ERR_HTTP2_PROTOCOL_ERROR, callback4.wait_for_result(&env));
    assert_eq!(0, live().num_created_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Read the responses of the active streams.
    env.resume();
    env.run_until_idle();
    assert_eq!(OK, delegate1.wait_for_close(&env));
    assert_eq!(UPLOAD_DATA.as_bytes(), delegate1.take_received_data());
    assert_eq!(OK, delegate2.wait_for_close(&env));
    assert_eq!(UPLOAD_DATA.as_bytes(), delegate2.take_received_data());

    // The session was destroyed.
    assert!(session.get().is_none());
}

/// SETTINGS_MAX_CONCURRENT_STREAMS of zero holds a request until a later SETTINGS raises it
/// (crbug.com/481009).
#[test]
fn max_concurrent_streams_zero() {
    let mut spdy_util = SpdyTestUtil::new();
    // A SETTINGS frame setting max_concurrent_streams to zero, and its acknowledgement.
    let mut settings_zero = SettingsMap::new();
    settings_zero.insert(SETTINGS_MAX_CONCURRENT_STREAMS, 0);
    let settings_frame_zero = spdy_util.construct_spdy_settings(&settings_zero);
    let settings_ack0 = spdy_util.construct_spdy_settings_ack();

    // A SETTINGS frame setting max_concurrent_streams to one, and its acknowledgement.
    let mut settings_one = SettingsMap::new();
    settings_one.insert(SETTINGS_MAX_CONCURRENT_STREAMS, 1);
    let settings_frame_one = spdy_util.construct_spdy_settings(&settings_one);
    let settings_ack1 = spdy_util.construct_spdy_settings_ack();

    // The request and its response.
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let body = spdy_util.construct_spdy_data_frame(1, true);

    let reads = [
        create_mock_read(&settings_frame_zero, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&settings_frame_one, 3),
        create_mock_read(&resp, 6),
        create_mock_read(&body, 7),
        MockRead::result(IoMode::Async, 0, 8),
    ];
    let writes = [
        create_mock_write(&settings_ack0, 1),
        create_mock_write(&settings_ack1, 4),
        create_mock_write(&req, 5),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    // Read the SETTINGS frame setting max_concurrent_streams to zero.
    env.run_until_idle();
    assert_eq!(0, live().max_concurrent_streams_for_test());

    // Start a request.
    let request = SpdyStreamRequest::new();
    let callback = TestCompletionCallback::new();
    let rv = request.start_request(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        false,
        MEDIUM,
        callback.callback(),
        false,
        TimeDelta::default(),
    );
    assert_eq!(ERR_IO_PENDING, rv);

    // The stream waits.
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(MEDIUM));
    assert_eq!(0, live().num_created_streams_for_test());

    // Read the SETTINGS frame setting max_concurrent_streams to one.
    env.resume();
    env.run_until_idle();
    assert_eq!(1, live().max_concurrent_streams_for_test());

    // The stream is created.
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(MEDIUM));
    assert_eq!(1, live().num_created_streams_for_test());

    assert_eq!(OK, callback.wait_for_result(&env));

    // Send the request.
    let stream = request.release_stream();
    let delegate = StreamDelegateDoNothing::new(&stream);
    set_delegate(&stream, &delegate);
    stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    assert_eq!(OK, delegate.wait_for_close(&env));
    assert_eq!(b"hello!".as_slice(), delegate.take_received_data());

    // Finish the network reads and writes.
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());

    // The session is destroyed.
    assert!(session.get().is_none());
}

/// A request a stream's cancellation unstalls, raced by a new stream's creation, does not pass the concurrency
/// limit (crbug.com/373858).
#[test]
fn unstall_races_with_stream_creation() {
    let reads = [
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0), // Stall forever.
    ];
    let env = SessionEnv::new_static(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    // Room for one open stream.
    live().set_max_concurrent_streams_for_test(1);

    // Create two streams: one synchronously, and one which waits.
    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);

    let request2 = SpdyStreamRequest::new();
    let callback2 = TestCompletionCallback::new();
    assert_eq!(
        ERR_IO_PENDING,
        request2.start_request(
            SpdyStreamType::RequestResponse,
            &session,
            &test_url,
            false,
            MEDIUM,
            callback2.callback(),
            false,
            TimeDelta::default(),
        )
    );

    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Cancel the first stream. A task to unstall the second was posted, and does not run yet.
    stream1.get().unwrap().cancel(ERR_ABORTED);

    assert_eq!(0, live().num_created_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Create a third stream before the second stream's task runs.
    let stream3 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);

    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Run the loop. The unstalled request waits again.
    env.run_until_idle();
    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(MEDIUM));

    // Cancel the third stream and run the loop: the second stream's creation completes.
    stream3.get().unwrap().cancel(ERR_ABORTED);
    env.run_until_idle();

    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(MEDIUM));
    assert_eq!(OK, callback2.wait_for_result(&env));
}

/// SpdySessionTestWithMockTime.FailedPing: a PING unanswered past the hung interval closes the session with a
/// GOAWAY.
#[test]
fn failed_ping() {
    let g_time_delta = Rc::new(Cell::new(TimeDelta::default()));
    let deps = SpdySessionDependencies {
        enable_ping: true,
        time_func: Some(the_near_future(&g_time_delta)),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let reads = [MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0)]; // Stall forever.
    let write_ping = spdy_util.construct_spdy_ping(1, false);
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "Failed ping.",
    );
    let writes = [
        create_mock_write(&write_ping, 0),
        create_mock_write(&goaway, 0),
    ];
    let env = SessionEnv::new_static(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    let delegate = StreamDelegateSendImmediate::new(&spdy_stream1, b"");
    set_delegate(&spdy_stream1, &delegate);

    // A negative value means a preface ping is always sent.
    live().set_connection_at_risk_of_loss_time_for_test(TimeDelta::from_seconds(-1));

    // Send a PING frame. This posts CheckPingStatus() with a delay.
    live().maybe_send_preface_ping_for_test();
    assert!(live().ping_in_flight_for_test());
    assert_eq!(2, live().next_ping_id_for_test());
    assert!(live().check_ping_status_pending_for_test());

    // The session is not closed.
    assert!(live().is_available());
    assert!(0 < live().num_active_streams_for_test() + live().num_created_streams_for_test());
    assert!(env.pool.has_spdy_session(&session));

    // Run CheckPingStatus() with the hung interval passed.
    g_time_delta.set(TimeDelta::from_seconds(15));
    env.fast_forward_until_no_tasks_remain();
    env.run_until_idle();

    // With no answer to the PING, CheckPingStatus() closed the connection.
    assert!(env.main_thread_is_idle());
    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().is_none());
    assert!(spdy_stream1.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// SpdySessionTestWithMockTime.NoPingSentWhenCheckPingPending: while a CheckPingStatus task is pending, no
/// new PING is sent (crbug.com/784975).
#[test]
fn no_ping_sent_when_check_ping_pending() {
    let g_time_delta = Rc::new(Cell::new(TimeDelta::default()));
    let deps = SpdySessionDependencies {
        enable_ping: true,
        time_func: Some(the_near_future(&g_time_delta)),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let read_ping = spdy_util.construct_spdy_ping(1, true);
    let reads = [
        create_mock_read(&read_ping, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];

    let write_ping0 = spdy_util.construct_spdy_ping(1, false);
    let writes = [create_mock_write(&write_ping0, 0)];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    // A negative value means a preface ping is always sent.
    live().set_connection_at_risk_of_loss_time_for_test(TimeDelta::from_seconds(-1));

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    let delegate = StreamDelegateSendImmediate::new(&spdy_stream1, b"");
    set_delegate(&spdy_stream1, &delegate);

    assert!(!live().ping_in_flight_for_test());
    assert_eq!(1, live().next_ping_id_for_test());
    assert!(!live().check_ping_status_pending_for_test());

    // Send the preface ping and post CheckPingStatus() with a delay.
    live().maybe_send_preface_ping_for_test();

    assert!(live().ping_in_flight_for_test());
    assert_eq!(2, live().next_ping_id_for_test());
    assert!(live().check_ping_status_pending_for_test());

    // Read the PING ACK.
    env.run_until_idle();

    assert!(!live().ping_in_flight_for_test());
    assert!(live().check_ping_status_pending_for_test());

    // Move time so that another ping would be sent; with CheckPingStatus() still pending, none is.
    g_time_delta.set(TimeDelta::from_seconds(15));
    live().maybe_send_preface_ping_for_test();

    assert!(!live().ping_in_flight_for_test());
    assert_eq!(2, live().next_ping_id_for_test());
    assert!(live().check_ping_status_pending_for_test());

    // Run CheckPingStatus().
    env.fast_forward_until_no_tasks_remain();
    env.run_until_idle();

    assert!(!live().check_ping_status_pending_for_test());

    // Read EOF.
    env.resume();
    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    // Finish going away.
    env.run_until_idle();

    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A SETTINGS frame raising SETTINGS_MAX_CONCURRENT_STREAMS completes a request waiting at the limit, and is
/// acknowledged (crbug.com/57331).
#[test]
fn on_settings() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut new_settings = SettingsMap::new();
    let max_concurrent_streams = INITIAL_MAX_CONCURRENT_STREAMS as u32 + 1;
    new_settings.insert(SETTINGS_MAX_CONCURRENT_STREAMS, max_concurrent_streams);
    let settings_frame = spdy_util.construct_spdy_settings(&new_settings);
    let reads = [
        create_mock_read(&settings_frame, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];
    let settings_ack = spdy_util.construct_spdy_settings_ack();
    let writes = [create_mock_write(&settings_ack, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    // Create the maximum number of concurrent streams.
    for _ in 0..INITIAL_MAX_CONCURRENT_STREAMS {
        let spdy_stream =
            create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
        assert!(spdy_stream.get().is_some());
    }

    let stream_releaser = StreamReleaserCallback::new();
    let request = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            MEDIUM,
            stream_releaser.make_callback(&request),
            false,
            TimeDelta::default(),
        )
    );

    env.run_until_idle();
    assert_eq!(OK, stream_releaser.wait_for_result(&env));

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A request cancelled after the stream limit freed up does not run its callback when the posted completion
/// runs.
#[test]
fn cancel_pending_create_stream() {
    let reads = [
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0), // Stall forever.
    ];
    let env = SessionEnv::new_static(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    // Leave room for only one more stream.
    for _ in 0..INITIAL_MAX_CONCURRENT_STREAMS - 1 {
        let spdy_stream =
            create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
        assert!(spdy_stream.get().is_some());
    }

    // Create two more streams. The first succeeds, the second waits.
    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());

    // The callback fails the test if it runs after the request is cancelled.
    let request = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            MEDIUM,
            Box::new(|_| panic!("a cancelled request's callback does not run")),
            false,
            TimeDelta::default(),
        )
    );

    // Release the first one, which allows the second to be created.
    spdy_stream1.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream1.get().is_none());

    request.cancel_request();

    // Running the pending completion does not crash.
    env.run_until_idle();
}

/// A queued request's priority change moves it between queues; a completed request's moves its stream.
#[test]
fn change_stream_request_priority() {
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 0), // Stall forever.
    ];
    let env = SessionEnv::new_static(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    live().set_max_concurrent_streams_for_test(1);

    let callback1 = TestCompletionCallback::new();
    let request1 = SpdyStreamRequest::new();
    assert_eq!(
        OK,
        request1.start_request(
            SpdyStreamType::RequestResponse,
            &session,
            &test_url,
            false,
            LOWEST,
            callback1.callback(),
            false,
            TimeDelta::default(),
        )
    );
    let callback2 = TestCompletionCallback::new();
    let request2 = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request2.start_request(
            SpdyStreamType::RequestResponse,
            &session,
            &test_url,
            false,
            LOWEST,
            callback2.callback(),
            false,
            TimeDelta::default(),
        )
    );

    request1.set_priority(HIGHEST);
    request2.set_priority(MEDIUM);

    assert_eq!(0, live().pending_create_stream_queue_size_for_test(HIGHEST));
    // The queued request's priority changed.
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(MEDIUM));
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(LOWEST));

    let stream1 = request1.release_stream();
    // The completed request's stream has the new priority.
    assert_eq!(HIGHEST, stream1.get().unwrap().priority());
}

// Not ported: Initialize, which reads only the NetLog.

/// SpdySessionParametrizedTest's GetRemoteEndpointDisconnectedDrainsSessionSynchronously with
/// kDrainSpdySessionSynchronouslyOnRemoteEndpointDisconnect on, its default: a socket whose GetPeerAddress fails
/// takes the session out of the pool at once (https://crbug.com/482074640). The instance with the feature off is
/// not ported.
#[test]
fn get_remote_endpoint_disconnected_drains_session_synchronously() {
    let reads = [MockRead::result(IoMode::Async, ERR_IO_PENDING, 0)];
    let env = SessionEnv::new_static_failing_get_peer_address(
        &reads,
        &[],
        &SpdySessionDependencies::default(),
    );
    let session = env.session();
    assert!(env.pool.has_spdy_session(&session));

    assert_eq!(
        Err(ERR_SOCKET_NOT_CONNECTED),
        MultiplexedSession::get_remote_endpoint(&*session.get().unwrap())
    );

    // The session has left the pool.
    assert!(!env.pool.has_spdy_session(&session));
}

// Not ported: NetLogOnSessionGoaway and NetLogOnSessionEOF read only the NetLog, and HeadersCompressionHistograms
// only a histogram.

/// HEADERS go out by priority, not by the order they were queued in: the HIGHEST stream queued second gets id 1.
#[test]
fn out_of_order_headers() {
    let mut spdy_util = SpdyTestUtil::new();
    let req_highest = spdy_util.construct_spdy_get(1, HIGHEST);
    let req_lowest = spdy_util.construct_spdy_get(3, LOWEST);
    let writes = [
        create_mock_write(&req_highest, 0),
        create_mock_write(&req_lowest, 1),
    ];

    let resp_highest = spdy_util.construct_spdy_get_reply(&[], 1);
    let body_highest = spdy_util.construct_spdy_data_frame(1, true);
    let resp_lowest = spdy_util.construct_spdy_get_reply(&[], 3);
    let body_lowest = spdy_util.construct_spdy_data_frame(3, true);
    let reads = [
        create_mock_read(&resp_highest, 2),
        create_mock_read(&body_highest, 3),
        create_mock_read(&resp_lowest, 4),
        create_mock_read(&body_lowest, 5),
        MockRead::result(IoMode::Async, 0, 6), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream_lowest =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(spdy_stream_lowest.get().is_some());
    assert_eq!(0, spdy_stream_lowest.get().unwrap().stream_id());
    let delegate_lowest = StreamDelegateDoNothing::new(&spdy_stream_lowest);
    set_delegate(&spdy_stream_lowest, &delegate_lowest);

    let spdy_stream_highest = create_stream_synchronously(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        HIGHEST,
    );
    assert!(spdy_stream_highest.get().is_some());
    assert_eq!(0, spdy_stream_highest.get().unwrap().stream_id());
    let delegate_highest = StreamDelegateDoNothing::new(&spdy_stream_highest);
    set_delegate(&spdy_stream_highest, &delegate_highest);

    // Queue the lower priority one first.
    spdy_stream_lowest.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    spdy_stream_highest.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    env.run_until_idle();

    assert!(spdy_stream_lowest.get().is_none());
    assert!(spdy_stream_highest.get().is_none());
    assert_eq!(3, delegate_lowest.stream_id());
    assert_eq!(1, delegate_highest.stream_id());
}

/// A HIGHEST stream cancelled before its HEADERS are written never gets an id; the LOWEST one gets id 1.
#[test]
fn cancel_stream() {
    let mut spdy_util = SpdyTestUtil::new();
    let req2 = spdy_util.construct_spdy_get(1, LOWEST);
    let writes = [create_mock_write(&req2, 0)];

    let resp2 = spdy_util.construct_spdy_get_reply(&[], 1);
    let body2 = spdy_util.construct_spdy_data_frame(1, true);
    let reads = [
        create_mock_read(&resp2, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&body2, 3),
        MockRead::result(IoMode::Async, 0, 4), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 = create_stream_synchronously(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        HIGHEST,
    );
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(spdy_stream2.get().is_some());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());
    let delegate2 = StreamDelegateDoNothing::new(&spdy_stream2);
    set_delegate(&spdy_stream2, &delegate2);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    spdy_stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    spdy_stream1.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream1.get().is_none());

    assert_eq!(0, delegate1.stream_id());

    env.run_until_idle();

    assert_eq!(0, delegate1.stream_id());
    assert_eq!(1, delegate2.stream_id());

    spdy_stream2.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream2.get().is_none());
}

/// Two created streams that close themselves again on close, and a session close: nothing blows up
/// (crbug.com/139518).
#[test]
fn close_session_with_two_created_self_closing_streams() {
    // No data is sent.
    let writes = [MockWrite::result(IoMode::Async, 0, 1)]; // EOF
    let reads = [MockRead::result(IoMode::Async, 0, 0)]; // EOF
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, HIGHEST);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, LOWEST);
    assert!(spdy_stream2.get().is_some());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    let delegate1 = ClosingDelegate::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    let delegate2 = ClosingDelegate::new(&spdy_stream2);
    set_delegate(&spdy_stream2, &delegate2);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    spdy_stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The streams are not yet activated, so they have no id.
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    // Closing the session does not crash.
    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "", false);

    assert!(spdy_stream1.get().is_none());
    assert!(spdy_stream2.get().is_none());

    assert!(delegate1.stream_is_closed());
    assert!(delegate2.stream_is_closed());

    env.run_until_idle();
    assert!(session.get().is_none());
}

/// Two created streams that close each other on close, and a session close: nothing blows up.
#[test]
fn close_session_with_two_created_mutually_closing_streams() {
    let env = SessionEnv::new(&[], &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, HIGHEST);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, LOWEST);
    assert!(spdy_stream2.get().is_some());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    // The first stream closes the second.
    let delegate1 = ClosingDelegate::new(&spdy_stream2);
    set_delegate(&spdy_stream1, &delegate1);

    // The second stream closes the first.
    let delegate2 = ClosingDelegate::new(&spdy_stream1);
    set_delegate(&spdy_stream2, &delegate2);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    spdy_stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The streams are not yet activated, so they have no id.
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    // Closing the session does not crash.
    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "", false);

    assert!(spdy_stream1.get().is_none());
    assert!(spdy_stream2.get().is_none());

    assert!(delegate1.stream_is_closed());
    assert!(delegate2.stream_is_closed());

    env.run_until_idle();
    assert!(session.get().is_none());
}

/// Two activated streams that close themselves again on close, and a session close: nothing blows up.
#[test]
fn close_session_with_two_activated_self_closing_streams() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(3, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];

    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream2.get().is_some());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    let delegate1 = ClosingDelegate::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    let delegate2 = ClosingDelegate::new(&spdy_stream2);
    set_delegate(&spdy_stream2, &delegate2);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    spdy_stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The streams are not yet activated, so they have no id.
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    env.run_until_idle();

    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(3, spdy_stream2.get().unwrap().stream_id());

    // Closing the session does not crash.
    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "", false);

    assert!(spdy_stream1.get().is_none());
    assert!(spdy_stream2.get().is_none());

    assert!(delegate1.stream_is_closed());
    assert!(delegate2.stream_is_closed());

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// Two activated streams that close each other on close, and a session close: nothing blows up.
#[test]
fn close_session_with_two_activated_mutually_closing_streams() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(3, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];

    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream2.get().is_some());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    // The first stream closes the second.
    let delegate1 = ClosingDelegate::new(&spdy_stream2);
    set_delegate(&spdy_stream1, &delegate1);

    // The second stream closes the first.
    let delegate2 = ClosingDelegate::new(&spdy_stream1);
    set_delegate(&spdy_stream2, &delegate2);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    spdy_stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The streams are not yet activated, so they have no id.
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(0, spdy_stream2.get().unwrap().stream_id());

    env.run_until_idle();

    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(3, spdy_stream2.get().unwrap().stream_id());

    // Closing the session does not crash.
    session
        .get()
        .unwrap()
        .close_session_on_error(ERR_ABORTED, "", false);

    assert!(spdy_stream1.get().is_none());
    assert!(spdy_stream2.get().is_none());

    assert!(delegate1.stream_is_closed());
    assert!(delegate2.stream_is_closed());

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// SessionClosingDelegate: closes a session when its stream closes, in place of StreamDelegateBase's OnClose.
struct SessionClosing {
    session_to_close: WeakPtr<SpdySession>,
}

impl StreamDelegateKind for SessionClosing {
    fn on_close(delegate: &StreamDelegateBase<Self>, _status: NetError) {
        delegate
            .kind()
            .session_to_close
            .get()
            .expect("the session is alive")
            .close_session_on_error(ERR_HTTP2_PROTOCOL_ERROR, "Error", false);
    }
}

type SessionClosingDelegate = StreamDelegateBase<SessionClosing>;

/// Cancelling an activated stream whose delegate closes the session: nothing blows up (crbug.com/263691).
#[test]
fn close_activated_stream_that_closes_session() {
    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_CANCEL);
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "Error",
    );
    // The GOAWAY is of a higher priority than the RST_STREAM, and is written first though queued second.
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&goaway, 1),
        create_mock_write(&rst, 3),
    ];

    let reads = [MockRead::result(IoMode::Async, 0, 2)]; // EOF
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream.get().is_some());
    assert_eq!(0, spdy_stream.get().unwrap().stream_id());

    let delegate = SessionClosingDelegate::with_kind(
        &spdy_stream,
        SessionClosing {
            session_to_close: session.clone(),
        },
    );
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    assert_eq!(0, spdy_stream.get().unwrap().stream_id());

    env.run_until_idle();

    assert_eq!(1, spdy_stream.get().unwrap().stream_id());

    // Closing the stream, which closes the session, does not crash.
    spdy_stream.get().unwrap().cancel(ERR_ABORTED);

    assert!(spdy_stream.get().is_none());
    assert!(delegate.stream_is_closed());

    // Write the RST_STREAM and the GOAWAY.
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// HeadersSentDelegate: StreamDelegateDoNothing that runs its quit closure once the request headers are sent.
struct HeadersSent {
    quit: Rc<Cell<bool>>,
}

impl StreamDelegateKind for HeadersSent {
    fn on_headers_sent(delegate: &StreamDelegateBase<Self>) {
        delegate.record_headers_sent();
        delegate.kind().quit.set(true);
    }
}

type HeadersSentDelegate = StreamDelegateBase<HeadersSent>;

/// Queued capped frames past the limit when a stream's WINDOW_UPDATE is enqueued drain the session
/// (crbug.com/503420443).
#[test]
fn window_update_exceeds_capped_frames_limit() {
    // A capped frames limit of 1.
    let deps = SpdySessionDependencies {
        session_max_queued_capped_frames: 1,
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, LOWEST);
    let req2 = spdy_util.construct_spdy_get(3, LOWEST);
    let req3 = spdy_util.construct_spdy_get(5, LOWEST);
    let rst1 = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_CANCEL);
    let rst2 = spdy_util.construct_spdy_rst_stream(3, SpdyErrorCode::ERROR_CODE_CANCEL);

    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "Exceeded max queued capped frames",
    );

    let writes = [
        create_mock_write(&req1, 0),
        create_mock_write(&req2, 1),
        create_mock_write(&req3, 2),
        create_mock_write(&rst1, 3),
        create_mock_write(&rst2, 4),
        create_mock_write(&goaway, 5),
    ];

    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 6),
        MockRead::result(IoMode::Async, 0, 7), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    // Create three streams.
    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream1.get().is_some());
    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream2.get().is_some());
    let stream3 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream3.get().is_some());

    let delegate1 = StreamDelegateDoNothing::new(&stream1);
    set_delegate(&stream1, &delegate1);

    let delegate2 = StreamDelegateDoNothing::new(&stream2);
    set_delegate(&stream2, &delegate2);

    let quit = Rc::new(Cell::new(false));
    let delegate3 = HeadersSentDelegate::with_kind(&stream3, HeadersSent { quit: quit.clone() });
    set_delegate(&stream3, &delegate3);

    for stream in [&stream1, &stream2, &stream3] {
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
            SpdySendStatus::NoMoreDataToSend,
        );
    }

    // Wait for every stream's headers to be sent.
    env.run_until(|| quit.get());

    assert_eq!(1, stream1.get().unwrap().stream_id());
    assert_eq!(3, stream2.get().unwrap().stream_id());
    assert_eq!(5, stream3.get().unwrap().stream_id());

    // Cancelling the first two streams enqueues two capped frames (RST_STREAM), past the limit of 1.
    stream1.get().unwrap().cancel(ERR_ABORTED);
    stream2.get().unwrap().cancel(ERR_ABORTED);

    // A window update on the third stream enqueues a third capped frame, which drains the session.
    stream3.get().unwrap().increase_recv_window_size(40000);

    // The third stream closes as the session drains.
    assert_eq!(ERR_CONNECTION_CLOSED, delegate3.wait_for_close(&env));
}

/// Queued capped frames past the limit when SendData's preface PING is enqueued drain the session, after the
/// call returns (crbug.com/507365348). With a limit of 1, the two streams' RST_STREAM frames fill the queue, and
/// the PING an idle connection's SendData enqueues drains the session asynchronously.
#[test]
fn send_data_exceeds_capped_frames_limit_via_preface_ping() {
    let g_time_delta = Rc::new(Cell::new(TimeDelta::default()));
    let deps = SpdySessionDependencies {
        session_max_queued_capped_frames: 1,
        enable_ping: true,
        time_func: Some(the_near_future(&g_time_delta)),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, LOWEST);
    let req2 = spdy_util.construct_spdy_get(3, LOWEST);
    let req3 = spdy_util.construct_spdy_post(DEFAULT_URL, 5, UPLOAD_DATA_SIZE as i64, LOWEST, &[]);

    let rst1 = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_CANCEL);
    let rst2 = spdy_util.construct_spdy_rst_stream(3, SpdyErrorCode::ERROR_CODE_CANCEL);

    let writes = [
        create_mock_write(&req1, 1),
        create_mock_write(&req2, 2),
        create_mock_write(&req3, 3),
        create_mock_write(&rst1, 4),
        create_mock_write(&rst2, 5),
    ];

    let reads = [MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0)];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream1.get().is_some());
    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream2.get().is_some());
    let stream3 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream3.get().is_some());

    let delegate1 = StreamDelegateDoNothing::new(&stream1);
    set_delegate(&stream1, &delegate1);

    let delegate2 = StreamDelegateDoNothing::new(&stream2);
    set_delegate(&stream2, &delegate2);

    let quit = Rc::new(Cell::new(false));
    let delegate3 = HeadersSentDelegate::with_kind(&stream3, HeadersSent { quit: quit.clone() });
    set_delegate(&stream3, &delegate3);

    stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    stream3.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_post_header_block(DEFAULT_URL, UPLOAD_DATA_SIZE as i64),
        SpdySendStatus::MoreDataToSend,
    );

    env.run_until(|| quit.get());

    assert_eq!(1, stream1.get().unwrap().stream_id());
    assert_eq!(3, stream2.get().unwrap().stream_id());
    assert_eq!(5, stream3.get().unwrap().stream_id());

    stream1.get().unwrap().cancel(ERR_ABORTED);
    stream2.get().unwrap().cancel(ERR_ABORTED);

    // The connection looks idle, so the next SendData sends a preface PING.
    g_time_delta.set(
        g_time_delta.get()
            + TimeDelta::from_seconds(SPDY_DEFAULT_CONNECTION_AT_RISK_OF_LOSS_SECONDS + 1),
    );

    let body = string_io_buffer(UPLOAD_DATA.as_bytes());
    stream3
        .get()
        .unwrap()
        .send_data(&body, UPLOAD_DATA_SIZE, SpdySendStatus::NoMoreDataToSend);

    assert_eq!(ERR_CONNECTION_CLOSED, delegate3.wait_for_close(&env));
}

// Not ported yet: VerifyDomainAuthentication, which reads CanPool over TransportSecurityState, the named residual
// at on_alt_svc.

/// With SETTINGS_MAX_CONCURRENT_STREAMS of 1, three requests run one after another, each created as the one
/// before closes.
#[test]
fn close_two_stalled_create_stream() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut new_settings = SettingsMap::new();
    let max_concurrent_streams = 1;
    new_settings.insert(SETTINGS_MAX_CONCURRENT_STREAMS, max_concurrent_streams);

    let settings_ack = spdy_util.construct_spdy_settings_ack();
    let req1 = spdy_util.construct_spdy_get(1, LOWEST);
    spdy_util.update_with_stream_destruction(1);
    let req2 = spdy_util.construct_spdy_get(3, LOWEST);
    spdy_util.update_with_stream_destruction(3);
    let req3 = spdy_util.construct_spdy_get(5, LOWEST);
    let writes = [
        create_mock_write(&settings_ack, 1),
        create_mock_write(&req1, 2),
        create_mock_write(&req2, 5),
        create_mock_write(&req3, 8),
    ];

    // The socket reads a SETTINGS frame that sets the concurrent stream limit to 1.
    let settings_frame = spdy_util.construct_spdy_settings(&new_settings);

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);
    let body1 = spdy_util.construct_spdy_data_frame(1, true);

    let resp2 = spdy_util.construct_spdy_get_reply(&[], 3);
    let body2 = spdy_util.construct_spdy_data_frame(3, true);

    let resp3 = spdy_util.construct_spdy_get_reply(&[], 5);
    let body3 = spdy_util.construct_spdy_data_frame(5, true);

    let reads = [
        create_mock_read(&settings_frame, 0),
        create_mock_read(&resp1, 3),
        create_mock_read(&body1, 4),
        create_mock_read(&resp2, 6),
        create_mock_read(&body2, 7),
        create_mock_read(&resp3, 9),
        create_mock_read(&body3, 10),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 11),
        MockRead::result(IoMode::Async, 0, 12), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    // Read the SETTINGS frame.
    env.run_until_idle();

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    let callback2 = TestCompletionCallback::new();
    let request2 = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request2.start_request(
            SpdyStreamType::RequestResponse,
            &session,
            &test_url,
            false,
            LOWEST,
            callback2.callback(),
            false,
            TimeDelta::default(),
        )
    );

    let callback3 = TestCompletionCallback::new();
    let request3 = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request3.start_request(
            SpdyStreamType::RequestResponse,
            &session,
            &test_url,
            false,
            LOWEST,
            callback3.callback(),
            false,
            TimeDelta::default(),
        )
    );

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(2, live().pending_create_stream_queue_size_for_test(LOWEST));

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Run until the first stream is activated and then closed.
    assert_eq!(0, delegate1.stream_id());
    env.run_until_idle();
    assert!(spdy_stream1.get().is_none());
    assert_eq!(1, delegate1.stream_id());

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(LOWEST));

    // Run ProcessPendingStreamRequests()' task, which creates the second stream.
    env.run_until_idle();

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(LOWEST));

    let stream2 = request2.release_stream();
    let delegate2 = StreamDelegateDoNothing::new(&stream2);
    set_delegate(&stream2, &delegate2);
    stream2.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Run until the second stream is activated and then closed.
    assert_eq!(0, delegate2.stream_id());
    env.run_until_idle();
    assert!(stream2.get().is_none());
    assert_eq!(3, delegate2.stream_id());

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(LOWEST));

    // Run ProcessPendingStreamRequests()' task, which creates the third stream.
    env.run_until_idle();

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(1, live().num_created_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(LOWEST));

    let stream3 = request3.release_stream();
    let delegate3 = StreamDelegateDoNothing::new(&stream3);
    set_delegate(&stream3, &delegate3);
    stream3.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Run until the third stream is activated and then closed.
    assert_eq!(0, delegate3.stream_id());
    env.run_until_idle();
    assert!(stream3.get().is_none());
    assert_eq!(5, delegate3.stream_id());

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(0, live().num_created_streams_for_test());
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(LOWEST));

    env.resume();
    env.run_until_idle();
}

/// Cancelling each stream at the limit lets the next waiting request create its stream.
#[test]
fn cancel_two_stalled_create_stream() {
    let reads = [
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0), // Stall forever.
    ];
    let env = SessionEnv::new_static(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    // Leave room for only one more stream.
    for _ in 0..INITIAL_MAX_CONCURRENT_STREAMS - 1 {
        let spdy_stream =
            create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
        assert!(spdy_stream.get().is_some());
    }

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, LOWEST);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    let callback2 = TestCompletionCallback::new();
    let request2 = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request2.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            LOWEST,
            callback2.callback(),
            false,
            TimeDelta::default(),
        )
    );

    let callback3 = TestCompletionCallback::new();
    let request3 = SpdyStreamRequest::new();
    assert_eq!(
        ERR_IO_PENDING,
        request3.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            LOWEST,
            callback3.callback(),
            false,
            TimeDelta::default(),
        )
    );

    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(
        INITIAL_MAX_CONCURRENT_STREAMS,
        live().num_created_streams_for_test()
    );
    assert_eq!(2, live().pending_create_stream_queue_size_for_test(LOWEST));

    // Cancelling the first stream lets the second be created.
    assert!(spdy_stream1.get().is_some());
    spdy_stream1.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream1.get().is_none());

    assert_eq!(OK, callback2.wait_for_result(&env));
    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(
        INITIAL_MAX_CONCURRENT_STREAMS,
        live().num_created_streams_for_test()
    );
    assert_eq!(1, live().pending_create_stream_queue_size_for_test(LOWEST));

    // Cancelling the second stream lets the third be created.
    let spdy_stream2 = request2.release_stream();
    spdy_stream2.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream2.get().is_none());

    assert_eq!(OK, callback3.wait_for_result(&env));
    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(
        INITIAL_MAX_CONCURRENT_STREAMS,
        live().num_created_streams_for_test()
    );
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(LOWEST));

    // Cancel the third stream.
    let spdy_stream3 = request3.release_stream();
    spdy_stream3.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream3.get().is_none());
    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(
        INITIAL_MAX_CONCURRENT_STREAMS - 1,
        live().num_created_streams_for_test()
    );
    assert_eq!(0, live().pending_create_stream_queue_size_for_test(LOWEST));
}

/// A StartRequest that is the first to find the socket closed fails at once, and the other streams are told of
/// their closing in a posted task, not on the request's stack.
#[test]
fn spdy_stream_request_start_request_asynchronously_notifies_other_streams() {
    let env = SessionEnv::new_static(&[], &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    // A stream of the session, with a delegate to watch it.
    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    // Close the socket with no read or write event, so StartRequest is the first to notice.
    env.set_silently_closed();

    // can_send_early skips confirming the handshake, which would not look at the connection.
    let request = SpdyStreamRequest::new();
    let rv = request.start_request(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        true,
        LOWEST,
        Box::new(|_| panic!("a synchronous completion runs no callback")),
        false,
        TimeDelta::default(),
    );
    // The request fails at once.
    assert_eq!(ERR_CONNECTION_CLOSED, rv);

    // The session is going away and unavailable, but still exists.
    assert!(session.get().unwrap().is_going_away());
    assert!(!env.pool.has_spdy_session(&session));
    // The first stream was not closed synchronously; a task to close it was posted.
    assert!(!delegate.stream_is_closed());

    // Wait for the stream to close.
    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));
}

/// DoReadLoop reads 32 KiB less one byte without yielding: it posts no task of its own.
#[test]
fn read_data_without_yielding() {
    let deps = SpdySessionDependencies {
        time_func: Some(instantaneous_reads()),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];

    // A frame of a quarter of YIELD_AFTER_BYTES_READ, less a frame header.
    assert_eq!(32 * 1024, YIELD_AFTER_BYTES_READ);
    let payload_size = YIELD_AFTER_BYTES_READ as usize / 4 - FRAME_HEADER_SIZE;
    let payload = vec![b'a'; payload_size];

    let partial_data_frame = spdy_util.construct_spdy_data_frame_with(1, &payload, false);
    let finish_data_frame =
        spdy_util.construct_spdy_data_frame_with(1, &payload[payload_size - 1..], true);

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);

    // One byte less than the read limit, to check that DoRead reads up to 32 KiB.
    let reads = [
        create_mock_read(&resp1, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&partial_data_frame, 3),
        create_mock_read_mode(&partial_data_frame, 4, IoMode::Synchronous),
        create_mock_read_mode(&partial_data_frame, 5, IoMode::Synchronous),
        create_mock_read_mode(&finish_data_frame, 6, IoMode::Synchronous),
        MockRead::result(IoMode::Async, 0, 7), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The observer checks that DoReadLoop posts no task.
    let observer =
        SpdySessionTestTaskObserver::new(env.runner(), "spdy_session.rs", "do_read_loop");

    // Run until the first read.
    assert_eq!(0, delegate1.stream_id());
    env.run_until_idle();
    assert_eq!(1, delegate1.stream_id());
    assert_eq!(0, observer.executed_count());

    // Read all the data; DoReadLoop posts no task.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream1.get().is_none());

    // No task ran, so DoRead read all the data available.
    assert_eq!(0, observer.executed_count());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// DoReadLoop yields once more than YIELD_AFTER_DURATION_MILLISECONDS have passed; the time function makes the
/// response look slow to read.
#[test]
fn test_yielding_slow_reads() {
    let g_time_delta = Rc::new(Cell::new(TimeDelta::default()));
    let deps = SpdySessionDependencies {
        time_func: Some(slow_reads(&g_time_delta)),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);

    let reads = [
        create_mock_read(&resp1, 1),
        MockRead::result(IoMode::Async, 0, 2), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The observer checks that DoReadLoop posts a task.
    let observer =
        SpdySessionTestTaskObserver::new(env.runner(), "spdy_session.rs", "do_read_loop");

    assert_eq!(0, delegate1.stream_id());
    assert_eq!(0, observer.executed_count());

    // Read all the data; DoReadLoop posts a task.
    env.run_until_idle();
    assert_eq!(1, delegate1.stream_id());
    assert!(spdy_stream1.get().is_none());

    // One task ran: DoRead yielded once, though data was there to read.
    assert_eq!(1, observer.executed_count());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A DoRead that takes long but completes synchronously (crbug.com/531570).
#[test]
fn test_yielding_slow_synchronous_reads() {
    let g_time_delta = Rc::new(Cell::new(TimeDelta::default()));
    let deps = SpdySessionDependencies {
        time_func: Some(slow_reads(&g_time_delta)),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];

    let partial_data_frame = spdy_util.construct_spdy_data_frame_with(1, b"foo ", false);
    let finish_data_frame = spdy_util.construct_spdy_data_frame_with(1, b"bar", true);

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);

    let reads = [
        create_mock_read(&resp1, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read_mode(&partial_data_frame, 3, IoMode::Async),
        create_mock_read_mode(&partial_data_frame, 4, IoMode::Synchronous),
        create_mock_read_mode(&partial_data_frame, 5, IoMode::Synchronous),
        create_mock_read_mode(&finish_data_frame, 6, IoMode::Synchronous),
        MockRead::result(IoMode::Async, 0, 7), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Run until the first read.
    assert_eq!(0, delegate1.stream_id());
    env.run_until_idle();
    assert_eq!(1, delegate1.stream_id());

    // Read all the data; DoReadLoop posts a task.
    env.resume();
    env.run_until_idle();
    assert_eq!(
        b"foo foo foo bar".as_slice(),
        delegate1.take_received_data()
    );
    assert!(spdy_stream1.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// DoReadLoop yields after 32 KiB and one byte were read, though the socket had more data to read.
#[test]
fn test_yielding_during_read_data() {
    let deps = SpdySessionDependencies {
        time_func: Some(instantaneous_reads()),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];

    // A frame of a quarter of YIELD_AFTER_BYTES_READ, less a frame header.
    assert_eq!(32 * 1024, YIELD_AFTER_BYTES_READ);
    let payload_size = YIELD_AFTER_BYTES_READ as usize / 4 - FRAME_HEADER_SIZE;
    let payload = vec![b'a'; payload_size];

    let partial_data_frame = spdy_util.construct_spdy_data_frame_with(1, &payload, false);
    let finish_data_frame = spdy_util.construct_spdy_data_frame_with(1, b"h", true);

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);

    // One byte more than the read limit, to check that DoRead yields.
    let reads = [
        create_mock_read(&resp1, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&partial_data_frame, 3),
        create_mock_read_mode(&partial_data_frame, 4, IoMode::Synchronous),
        create_mock_read_mode(&partial_data_frame, 5, IoMode::Synchronous),
        create_mock_read_mode(&partial_data_frame, 6, IoMode::Synchronous),
        create_mock_read_mode(&finish_data_frame, 7, IoMode::Synchronous),
        MockRead::result(IoMode::Async, 0, 8), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The observer checks that DoReadLoop posts a task.
    let observer =
        SpdySessionTestTaskObserver::new(env.runner(), "spdy_session.rs", "do_read_loop");

    // Run until the first read.
    assert_eq!(0, delegate1.stream_id());
    env.run_until_idle();
    assert_eq!(1, delegate1.stream_id());
    assert_eq!(0, observer.executed_count());

    // Read all the data; DoReadLoop posts a task.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream1.get().is_none());

    // One task ran: DoRead yielded once, though data was there to read.
    assert_eq!(1, observer.executed_count());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// Yielding and asynchronous reads together: 26 KiB of synchronous reads, then an asynchronous one, so DoRead
/// returns ERR_IO_PENDING and the loop returns without a task; once that read completes, the rest is read
/// synchronously, and the loop yields once past 32 KiB.
#[test]
fn test_yielding_during_async_read_data() {
    let deps = SpdySessionDependencies {
        time_func: Some(instantaneous_reads()),
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];

    // A frame of a quarter of YIELD_AFTER_BYTES_READ, less a frame header.
    assert_eq!(32 * 1024, YIELD_AFTER_BYTES_READ);
    let eightk_payload_size = YIELD_AFTER_BYTES_READ as usize / 4 - FRAME_HEADER_SIZE;
    let eightk_payload = vec![b'a'; eightk_payload_size];

    // A 2 KiB frame.
    let twok_payload_size = eightk_payload_size - 6 * 1024;
    let twok_payload = vec![b'a'; twok_payload_size];

    let eightk_data_frame = spdy_util.construct_spdy_data_frame_with(1, &eightk_payload, false);
    let twok_data_frame = spdy_util.construct_spdy_data_frame_with(1, &twok_payload, false);
    let finish_data_frame = spdy_util.construct_spdy_data_frame_with(1, b"h", true);

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);

    let reads = [
        create_mock_read(&resp1, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&eightk_data_frame, 3),
        create_mock_read_mode(&eightk_data_frame, 4, IoMode::Synchronous),
        create_mock_read_mode(&eightk_data_frame, 5, IoMode::Synchronous),
        create_mock_read_mode(&twok_data_frame, 6, IoMode::Synchronous),
        create_mock_read_mode(&eightk_data_frame, 7, IoMode::Async),
        create_mock_read_mode(&eightk_data_frame, 8, IoMode::Synchronous),
        create_mock_read_mode(&eightk_data_frame, 9, IoMode::Synchronous),
        create_mock_read_mode(&eightk_data_frame, 10, IoMode::Synchronous),
        create_mock_read_mode(&twok_data_frame, 11, IoMode::Synchronous),
        create_mock_read_mode(&finish_data_frame, 12, IoMode::Synchronous),
        MockRead::result(IoMode::Async, 0, 13), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // The observer watches DoReadLoop's posted tasks.
    let observer =
        SpdySessionTestTaskObserver::new(env.runner(), "spdy_session.rs", "do_read_loop");

    // Run until the first read.
    assert_eq!(0, delegate1.stream_id());
    env.run_until_idle();
    assert_eq!(1, delegate1.stream_id());
    assert_eq!(0, observer.executed_count());

    // Read all the data; DoReadLoop posts a task.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream1.get().is_none());

    // One task ran: DoRead yielded once, though data was there to read.
    assert_eq!(1, observer.executed_count());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A GOAWAY read within DoReadLoop: nothing blows up.
#[test]
fn go_away_while_in_do_read_loop() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req1, 0)];

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);
    let body1 = spdy_util.construct_spdy_data_frame(1, true);
    let goaway = spdy_util.construct_spdy_go_away(0);

    let reads = [
        create_mock_read(&resp1, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&body1, 3),
        create_mock_read(&goaway, 4),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);
    assert!(spdy_stream1.get().is_some());
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());

    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Run until the first read.
    assert_eq!(0, spdy_stream1.get().unwrap().stream_id());
    env.run_until_idle();
    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());

    // Run until the GOAWAY.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream1.get().is_none());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
    assert!(session.get().is_none());
}

/// A new session has HTTP/2's flow control on the session, at the default window. CreateFakeSpdySession's socket
/// takes no data provider, so the case's StaticSocketDataProvider, which no socket reads, is not made.
#[test]
fn protocol_negotiation() {
    let env = SessionEnv::new_fake(&SpdySessionDependencies::default());
    let session = env.session();
    let live = session.get().unwrap();

    assert_eq!(
        DEFAULT_INITIAL_WINDOW_SIZE,
        live.session_send_window_size_for_test()
    );
    assert_eq!(
        DEFAULT_INITIAL_WINDOW_SIZE,
        live.session_recv_window_size_for_test()
    );
    assert_eq!(0, live.session_unacked_recv_window_bytes_for_test());
}

// Not ported: CloseOneIdleConnection, CloseOneIdleConnectionWithAlias, CloseSessionOnIdleWhenPoolStalled,
// CloseSessionOnIdleWhenPoolStalledDrainsAsynchronously and SpdySessionKeyPrivacyMode, which read the pool's own state (its idle sessions, aliases and keys); they land with
// the zone's pool.

/// StreamCreatingDelegate: creates another stream when its stream closes, in place of StreamDelegateBase's OnClose.
struct StreamCreating {
    session: WeakPtr<SpdySession>,
}

impl StreamDelegateKind for StreamCreating {
    fn on_close(delegate: &StreamDelegateBase<Self>, _status: NetError) {
        let url = Url::parse(DEFAULT_URL, None).expect("an address");
        let _ = create_stream_synchronously(
            SpdyStreamType::RequestResponse,
            &delegate.kind().session,
            &url,
            MEDIUM,
        );
    }
}

type StreamCreatingDelegate = StreamDelegateBase<StreamCreating>;

/// A stream created when another is reset: nothing blows up (crbug.com/263690).
#[test]
fn create_stream_on_stream_reset() {
    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req, 0)];

    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_REFUSED_STREAM);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&rst, 2),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 3),
        MockRead::result(IoMode::Async, 0, 4), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(spdy_stream.get().is_some());
    assert_eq!(0, spdy_stream.get().unwrap().stream_id());

    let delegate = StreamCreatingDelegate::with_kind(
        &spdy_stream,
        StreamCreating {
            session: session.clone(),
        },
    );
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    assert_eq!(0, spdy_stream.get().unwrap().stream_id());

    env.run_until_idle();

    assert_eq!(1, spdy_stream.get().unwrap().stream_id());

    // The stream's reset makes the delegate create another stream.
    env.resume();
    env.run_until_idle();

    assert!(spdy_stream.get().is_none());
    assert!(delegate.stream_is_closed());
    assert_eq!(0, live().num_active_streams_for_test());
    assert_eq!(1, live().num_created_streams_for_test());

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// A SETTINGS_INITIAL_WINDOW_SIZE moves the windows of the streams there are and of those created after.
#[test]
fn update_streams_send_window_size() {
    let mut spdy_util = SpdyTestUtil::new();
    // A small SETTINGS_INITIAL_WINDOW_SIZE, so a WINDOW_UPDATE is sent.
    let mut new_settings = SettingsMap::new();
    let window_size: i32 = 1;
    new_settings.insert(SETTINGS_INITIAL_WINDOW_SIZE, window_size as u32);

    // The socket reads a SETTINGS frame that sets INITIAL_WINDOW_SIZE.
    let settings_frame = spdy_util.construct_spdy_settings(&new_settings);
    let reads = [
        create_mock_read(&settings_frame, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        MockRead::result(IoMode::Async, 0, 2), // EOF
    ];

    let settings_ack = spdy_util.construct_spdy_settings_ack();
    let writes = [create_mock_write(&settings_ack, 3)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream1.get().is_some());
    assert_ne!(spdy_stream1.get().unwrap().send_window_size(), window_size);

    // Process the SETTINGS frame.
    env.run_until_idle();
    assert_eq!(
        session
            .get()
            .unwrap()
            .stream_initial_send_window_size_for_test(),
        window_size
    );
    assert_eq!(spdy_stream1.get().unwrap().send_window_size(), window_size);

    // Release the first stream, which lets the second be created.
    spdy_stream1.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream1.get().is_none());

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(spdy_stream2.get().is_some());
    assert_eq!(spdy_stream2.get().unwrap().send_window_size(), window_size);
    spdy_stream2.get().unwrap().cancel(ERR_ABORTED);
    assert!(spdy_stream2.get().is_none());

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// IncreaseRecvWindowSize and DecreaseRecvWindowSize move the session's receive window, and an increase past half
/// the window sends a WINDOW_UPDATE.
#[test]
fn adjust_recv_window_size() {
    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;
    let delta_window_size = 100;

    let mut spdy_util = SpdyTestUtil::new();
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        MockRead::result(IoMode::Async, 0, 2), // EOF
    ];
    let window_update = spdy_util.construct_spdy_window_update(
        SESSION_FLOW_CONTROL_STREAM_ID,
        initial_window_size + delta_window_size,
    );
    let writes = [create_mock_write(&window_update, 0)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();

    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    live().increase_recv_window_size_for_test(delta_window_size);
    assert_eq!(
        initial_window_size + delta_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(
        delta_window_size,
        live().session_unacked_recv_window_bytes_for_test()
    );

    // This sends a WINDOW_UPDATE frame.
    live().increase_recv_window_size_for_test(initial_window_size);
    assert_eq!(
        initial_window_size + delta_window_size + initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    env.run_until_idle();

    // DecreaseRecvWindowSize runs in the IO loop.
    live().set_in_io_loop_for_test(true);
    live().decrease_recv_window_size_for_test(
        initial_window_size + delta_window_size + initial_window_size,
    );
    live().set_in_io_loop_for_test(false);
    assert_eq!(0, live().session_recv_window_size_for_test());
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// SpdySessionTestWithMockTime.FlowControlSlowReads: a small increase sends a WINDOW_UPDATE once
/// DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES has passed. CreateFakeSpdySession's socket takes no data
/// provider, so the case's StaticSocketDataProvider is not made.
#[test]
fn flow_control_slow_reads() {
    let env = SessionEnv::new_fake(&SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();

    // The time-based window update buffering, which the harness turns off.
    live().set_time_to_buffer_small_window_updates(DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES);

    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;
    let delta_window_size = 100;

    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    // Data received takes some of the receive window.
    live().set_in_io_loop_for_test(true);
    live().decrease_recv_window_size_for_test(delta_window_size);
    live().set_in_io_loop_for_test(false);

    assert_eq!(
        initial_window_size - delta_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    // Consuming the data returns that part of the window, locally.
    live().increase_recv_window_size_for_test(delta_window_size);
    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(
        delta_window_size,
        live().session_unacked_recv_window_bytes_for_test()
    );

    // Data received takes some of the receive window.
    live().set_in_io_loop_for_test(true);
    live().decrease_recv_window_size_for_test(delta_window_size);
    live().set_in_io_loop_for_test(false);

    // Once the buffering time has passed, an update sends a WINDOW_UPDATE, draining the unacknowledged bytes.
    env.advance_clock(DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES);
    live().increase_recv_window_size_for_test(delta_window_size);
    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());
}

/// SpdySessionTestWithMockTime.PendingStreamRequestQueueWaitTime: a request that waited at the stream limit
/// records how long it waited.
#[test]
fn pending_stream_request_queue_wait_time() {
    let reads = [
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0), // Stall forever.
    ];
    let env = SessionEnv::new_static(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    // Create INITIAL_MAX_CONCURRENT_STREAMS streams.
    let mut streams = Vec::new();
    for _ in 0..INITIAL_MAX_CONCURRENT_STREAMS {
        let spdy_stream =
            create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
        assert!(spdy_stream.get().is_some());
        streams.push(spdy_stream);
    }

    // This request waits.
    let callback = TestCompletionCallback::new();
    let request = SpdyStreamRequest::new();
    let rv = request.start_request(
        SpdyStreamType::Bidirectional,
        &session,
        &test_url,
        false,
        MEDIUM,
        callback.callback(),
        false,
        TimeDelta::default(),
    );
    assert_eq!(ERR_IO_PENDING, rv);

    // Advance time by 100 ms.
    const WAIT_TIME: TimeDelta = TimeDelta::from_milliseconds(100);
    env.fast_forward_by(WAIT_TIME);

    // Close one of the streams.
    streams[0].get().unwrap().close();

    // The waiting request completes.
    assert_eq!(OK, callback.wait_for_result(&env));

    // The time it waited.
    assert!(request.max_stream_limit_pending_delay() >= WAIT_TIME);
}

/// IncreaseSendWindowSize and DecreaseSendWindowSize move the session's send window. CreateFakeSpdySession's
/// socket takes no data provider, so the case's StaticSocketDataProvider is not made.
#[test]
fn adjust_send_window_size() {
    let env = SessionEnv::new_fake(&SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();

    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;
    let delta_window_size = 100;

    assert_eq!(
        initial_window_size,
        live().session_send_window_size_for_test()
    );

    live().increase_send_window_size_for_test(delta_window_size);
    assert_eq!(
        initial_window_size + delta_window_size,
        live().session_send_window_size_for_test()
    );

    live().decrease_send_window_size_for_test(delta_window_size);
    assert_eq!(
        initial_window_size,
        live().session_send_window_size_for_test()
    );
}

/// Data for an inactive stream leaves the session's receive window as it was, but counts as unacknowledged.
#[test]
fn session_flow_control_inactive_stream() {
    let mut spdy_util = SpdyTestUtil::new();
    let resp = spdy_util.construct_spdy_data_frame(1, false);
    let reads = [
        create_mock_read(&resp, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        MockRead::result(IoMode::Async, 0, 2), // EOF
    ];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();

    assert_eq!(
        DEFAULT_INITIAL_WINDOW_SIZE,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    env.run_until_idle();

    assert_eq!(
        DEFAULT_INITIAL_WINDOW_SIZE,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(
        UPLOAD_DATA_SIZE as i32,
        live().session_unacked_recv_window_bytes_for_test()
    );

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// Flow control counts a DATA frame's payload, its pad length and padding included, and not its header.
#[test]
fn session_flow_control_padding() {
    let padding_length = 42;
    let mut spdy_util = SpdyTestUtil::new();
    let resp = spdy_util.construct_spdy_data_frame_padded(
        1,
        UPLOAD_DATA.as_bytes(),
        false,
        padding_length,
    );
    let reads = [
        create_mock_read(&resp, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        MockRead::result(IoMode::Async, 0, 2), // EOF
    ];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();

    assert_eq!(
        DEFAULT_INITIAL_WINDOW_SIZE,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    env.run_until_idle();

    assert_eq!(
        DEFAULT_INITIAL_WINDOW_SIZE,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(
        UPLOAD_DATA_SIZE as i32 + padding_length,
        live().session_unacked_recv_window_bytes_for_test()
    );

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// The peer sends more data than the stream's receive window: the stream is reset with FLOW_CONTROL_ERROR.
#[test]
fn stream_flow_control_too_much_data() {
    let stream_max_recv_window_size: i32 = 1024;
    let data_frame_size = 2 * stream_max_recv_window_size;

    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR);
    let writes = [create_mock_write(&req, 0), create_mock_write(&rst, 4)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let payload = vec![b'a'; data_frame_size as usize];
    let data_frame = spdy_util.construct_spdy_data_frame_with(1, &payload, false);
    let reads = [
        create_mock_read(&resp, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&data_frame, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 5),
        MockRead::result(IoMode::Async, 0, 6),
    ];

    let mut deps = SpdySessionDependencies::default();
    deps.http2_settings.insert(
        SETTINGS_INITIAL_WINDOW_SIZE,
        stream_max_recv_window_size as u32,
    );
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert_eq!(
        stream_max_recv_window_size,
        spdy_stream.get().unwrap().recv_window_size()
    );

    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    assert_eq!(
        ERR_IO_PENDING,
        spdy_stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
            SpdySendStatus::NoMoreDataToSend,
        )
    );

    // The request and the response.
    env.run_until_idle();
    assert_eq!(1, spdy_stream.get().unwrap().stream_id());

    // A DATA frame too large for the window is a flow control error, which closes the stream.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream.get().is_none());

    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// The session's receive window check counts no WINDOW_UPDATE that was not sent: two DATA frames that together
/// pass the window close the session.
#[test]
fn session_flow_control_too_much_data_two_data_frames() {
    let session_max_recv_window_size: i32 = 500;
    let first_data_frame_size: i32 = 200;
    let second_data_frame_size: i32 = 400;

    // The first DATA frame does not send a WINDOW_UPDATE.
    assert!(session_max_recv_window_size / 2 > first_data_frame_size);
    // The second would fit, had there been a WINDOW_UPDATE.
    assert!(session_max_recv_window_size > second_data_frame_size);
    // Together they pass the session's receive window.
    assert!(session_max_recv_window_size < first_data_frame_size + second_data_frame_size);

    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
        "delta_window_size is 400 in DecreaseRecvWindowSize, which is larger than the receive \
         window size of 300",
    );
    let writes = [create_mock_write(&goaway, 4)];

    let first_data_frame = vec![b'a'; first_data_frame_size as usize];
    let first = spdy_util.construct_spdy_data_frame_with(1, &first_data_frame, false);
    let second_data_frame = vec![b'b'; second_data_frame_size as usize];
    let second = spdy_util.construct_spdy_data_frame_with(1, &second_data_frame, false);
    let reads = [
        create_mock_read(&first, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&second, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();
    // A session receive window smaller than the initial one cannot be set through the pool's parameters.
    live().set_session_recv_window_size_for_test(session_max_recv_window_size);

    // The first DATA frame is consumed at once and sends no WINDOW_UPDATE.
    env.run_until_idle();
    assert_eq!(
        first_data_frame_size,
        live().session_unacked_recv_window_bytes_for_test()
    );
    assert_eq!(
        session_max_recv_window_size,
        live().session_recv_window_size_for_test()
    );
    assert!(live().is_available());

    // The second DATA frame passes the receive window, which closes the session.
    env.resume();
    env.run_until_idle();
    assert!(live().is_draining());
}

/// The stream's receive window check counts no WINDOW_UPDATE that was not sent: two DATA frames that together
/// pass the window reset the stream.
#[test]
fn stream_flow_control_too_much_data_two_data_frames() {
    let stream_max_recv_window_size: i32 = 500;
    let first_data_frame_size: i32 = 200;
    let second_data_frame_size: i32 = 400;

    // The first DATA frame does not send a WINDOW_UPDATE.
    assert!(stream_max_recv_window_size / 2 > first_data_frame_size);
    // The second would fit, had there been a WINDOW_UPDATE.
    assert!(stream_max_recv_window_size > second_data_frame_size);
    // Together they pass the stream's receive window.
    assert!(stream_max_recv_window_size < first_data_frame_size + second_data_frame_size);

    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR);
    let writes = [create_mock_write(&req, 0), create_mock_write(&rst, 6)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let first_data_frame = vec![b'a'; first_data_frame_size as usize];
    let first = spdy_util.construct_spdy_data_frame_with(1, &first_data_frame, false);
    let second_data_frame = vec![b'b'; second_data_frame_size as usize];
    let second = spdy_util.construct_spdy_data_frame_with(1, &second_data_frame, false);
    let reads = [
        create_mock_read(&resp, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&first, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        create_mock_read(&second, 5),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 7),
        MockRead::result(IoMode::Async, 0, 8),
    ];

    let mut deps = SpdySessionDependencies::default();
    deps.http2_settings.insert(
        SETTINGS_INITIAL_WINDOW_SIZE,
        stream_max_recv_window_size as u32,
    );
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    assert_eq!(
        ERR_IO_PENDING,
        spdy_stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
            SpdySendStatus::NoMoreDataToSend,
        )
    );

    // The request and the response.
    env.run_until_idle();
    assert!(spdy_stream.get().unwrap().is_locally_closed());
    assert_eq!(
        stream_max_recv_window_size,
        spdy_stream.get().unwrap().recv_window_size()
    );

    // The first DATA frame.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream.get().unwrap().is_locally_closed());
    assert_eq!(
        stream_max_recv_window_size - first_data_frame_size,
        spdy_stream.get().unwrap().recv_window_size()
    );

    // Consuming the first DATA frame sends no WINDOW_UPDATE.
    let received_data = delegate.take_received_data();
    assert_eq!(first_data_frame_size as usize, received_data.len());
    assert_eq!(
        stream_max_recv_window_size,
        spdy_stream.get().unwrap().recv_window_size()
    );

    // The second DATA frame passes the receive window, which closes the stream.
    env.resume();
    env.run_until_idle();
    assert!(spdy_stream.get().is_none());

    // RST_STREAM.
    assert!(session.get().is_some());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// DropReceivedDataDelegate: StreamDelegateSendImmediate that drops the data it receives.
struct DropReceivedData {
    send_immediate: SendImmediate,
}

impl StreamDelegateKind for DropReceivedData {
    fn on_headers_received(
        delegate: &StreamDelegateBase<Self>,
        response_headers: &HttpHeaderBlock,
    ) {
        delegate
            .kind()
            .send_immediate
            .on_headers_received(delegate, response_headers);
    }

    fn on_data_received(_delegate: &StreamDelegateBase<Self>, _buffer: Option<SpdyBuffer>) {}
}

type DropReceivedDataDelegate = StreamDelegateBase<DropReceivedData>;

/// Data sent back and forth to a delegate that drops what it receives: the receive window still returns to its
/// first size, so no bytes leak from it.
#[test]
fn session_flow_control_no_receive_leaks() {
    const MSG_DATA_SIZE: i32 = 100;
    let msg_data = vec![b'a'; MSG_DATA_SIZE as usize];

    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, i64::from(MSG_DATA_SIZE), MEDIUM, &[]);
    let msg = spdy_util.construct_spdy_data_frame_with(1, &msg_data, false);
    let writes = [create_mock_write(&req, 0), create_mock_write(&msg, 2)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let echo = spdy_util.construct_spdy_data_frame_with(1, &msg_data, false);
    let _window_update =
        spdy_util.construct_spdy_window_update(SESSION_FLOW_CONTROL_STREAM_ID, MSG_DATA_SIZE);
    let reads = [
        create_mock_read(&resp, 1),
        create_mock_read(&echo, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        MockRead::result(IoMode::Async, 0, 5), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(stream.get().is_some());
    assert_eq!(0, stream.get().unwrap().stream_id());

    let delegate = DropReceivedDataDelegate::with_kind(
        &stream,
        DropReceivedData {
            send_immediate: SendImmediate::new(&msg_data),
        },
    );
    set_delegate(&stream, &delegate);

    assert_eq!(
        ERR_IO_PENDING,
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, i64::from(MSG_DATA_SIZE)),
            SpdySendStatus::MoreDataToSend,
        )
    );

    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;
    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(0, live().session_unacked_recv_window_bytes_for_test());

    env.run_until_idle();

    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(
        MSG_DATA_SIZE,
        live().session_unacked_recv_window_bytes_for_test()
    );

    stream.get().unwrap().close();
    assert!(stream.get().is_none());

    assert_eq!(OK, delegate.wait_for_close(&env));

    assert_eq!(
        initial_window_size,
        live().session_recv_window_size_for_test()
    );
    assert_eq!(
        MSG_DATA_SIZE,
        live().session_unacked_recv_window_bytes_for_test()
    );

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// A stream closed before its DATA frame is written returns the frame's bytes to the session's send window, so
/// none leak from it.
#[test]
fn session_flow_control_no_send_leaks() {
    const MSG_DATA_SIZE: i32 = 100;
    let msg_data = vec![b'a'; MSG_DATA_SIZE as usize];

    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, i64::from(MSG_DATA_SIZE), MEDIUM, &[]);
    let writes = [create_mock_write(&req, 0)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&resp, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(stream.get().is_some());
    assert_eq!(0, stream.get().unwrap().stream_id());

    let delegate = StreamDelegateSendImmediate::new(&stream, &msg_data);
    set_delegate(&stream, &delegate);

    assert_eq!(
        ERR_IO_PENDING,
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, i64::from(MSG_DATA_SIZE)),
            SpdySendStatus::MoreDataToSend,
        )
    );

    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;
    assert_eq!(
        initial_window_size,
        live().session_send_window_size_for_test()
    );

    // Write the request.
    env.run_until_idle();

    assert_eq!(
        initial_window_size,
        live().session_send_window_size_for_test()
    );

    // Read the response without running the loop, so the body is not written.
    env.resume();

    assert_eq!(
        initial_window_size - MSG_DATA_SIZE,
        live().session_send_window_size_for_test()
    );

    // Closing the stream returns the bytes to the session's send window.
    stream.get().unwrap().close();
    assert!(stream.get().is_none());

    assert_eq!(
        initial_window_size,
        live().session_send_window_size_for_test()
    );

    assert_eq!(OK, delegate.wait_for_close(&env));

    env.run_until_idle();
    assert!(session.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A cancelled stream's queued DATA, refunded to a session send window a WINDOW_UPDATE took to i32::MAX, drains the
/// session in a posted task, not under Cancel (crbug.com/565797214).
#[test]
fn session_flow_control_cancel_stream_send_window_overflow_drains_asynchronously() {
    const MSG_DATA_SIZE: i32 = 100;
    let msg_data = vec![b'a'; MSG_DATA_SIZE as usize];
    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;

    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, i64::from(MSG_DATA_SIZE), MEDIUM, &[]);
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_CANCEL);
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "Received WINDOW_UPDATE [delta: 100] for session overflows \
         session_send_window_size_ [current: 2147483647]",
    );
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&rst, 5),
        create_mock_write(&goaway, 6),
    ];
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let delta_window_size = i32::MAX - (initial_window_size - MSG_DATA_SIZE);
    let window_update =
        spdy_util.construct_spdy_window_update(SESSION_FLOW_CONTROL_STREAM_ID, delta_window_size);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&resp, 2),
        create_mock_read_mode(&window_update, 3, IoMode::Synchronous),
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 4),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();
    live().set_max_concurrent_streams_for_test(1);

    let stream1 =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    let delegate = StreamDelegateSendImmediate::new(&stream1, &msg_data);
    set_delegate(&stream1, &delegate);
    assert_eq!(
        ERR_IO_PENDING,
        stream1.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, i64::from(MSG_DATA_SIZE)),
            SpdySendStatus::MoreDataToSend,
        )
    );

    // A second request waits for a stream slot.
    let request2 = SpdyStreamRequest::new();
    let callback2 = TestCompletionCallback::new();
    assert_eq!(
        ERR_IO_PENDING,
        request2.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            MEDIUM,
            callback2.callback(),
            false,
            TimeDelta::default(),
        )
    );

    env.run_until_paused();
    assert_eq!(1, stream1.get().unwrap().stream_id());
    assert_eq!(
        initial_window_size,
        live().session_send_window_size_for_test()
    );

    // The reply queues the DATA frame, and the WINDOW_UPDATE after it inflates the session's window; the loop does
    // not run, so the DATA stays queued.
    env.resume();
    assert_eq!(i32::MAX, live().session_send_window_size_for_test());

    stream1.get().unwrap().cancel(ERR_ABORTED);
    assert!(stream1.get().is_none());
    assert!(!callback2.have_result());

    assert_eq!(ERR_HTTP2_PROTOCOL_ERROR, callback2.wait_for_result(&env));
    env.run_until_condition(|| session.get().is_none());
    assert!(env.all_read_data_consumed());
    assert!(env.all_write_data_consumed());
}

/// With a drain pending, a cancelled stream's refunded DATA resumes no stream the session's window stalled.
#[test]
fn session_flow_control_do_not_resume_send_stalled_streams_when_drain_pending() {
    const MSG_DATA_SIZE: i32 = 100;
    let msg_data = vec![b'a'; MSG_DATA_SIZE as usize];

    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_post(DEFAULT_URL, 1, i64::from(MSG_DATA_SIZE), MEDIUM, &[]);
    let req2 = spdy_util.construct_spdy_post(DEFAULT_URL, 3, i64::from(MSG_DATA_SIZE), MEDIUM, &[]);
    let ping_ack = spdy_util.construct_spdy_ping(1, true);
    let writes = [
        create_mock_write(&req1, 0),
        create_mock_write(&req2, 1),
        create_mock_write(&ping_ack, 7),
    ];
    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);
    let resp2 = spdy_util.construct_spdy_get_reply(&[], 3);
    let ping = spdy_util.construct_spdy_ping(1, false);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&resp1, 3),
        create_mock_read_mode(&resp2, 4, IoMode::Synchronous),
        create_mock_read_mode(&ping, 5, IoMode::Synchronous),
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 6),
    ];
    let deps = SpdySessionDependencies {
        session_max_queued_capped_frames: 0,
        ..SpdySessionDependencies::default()
    };
    let env = SessionEnv::new(&reads, &writes, &deps);
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream = || {
        let stream =
            create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
        let delegate = StreamDelegateSendImmediate::new(&stream, &msg_data);
        set_delegate(&stream, &delegate);
        assert_eq!(
            ERR_IO_PENDING,
            stream.get().unwrap().send_request_headers(
                SpdyTestUtil::construct_post_header_block(DEFAULT_URL, i64::from(MSG_DATA_SIZE)),
                SpdySendStatus::MoreDataToSend,
            )
        );
        (stream, delegate)
    };
    let (stream1, _delegate1) = stream();
    let (stream2, delegate2) = stream();

    env.run_until_paused();
    assert_eq!(1, stream1.get().unwrap().stream_id());
    assert_eq!(3, stream2.get().unwrap().stream_id());

    // The first reply's DATA takes the whole session window, the second stalls, and the PING queues its ACK, a
    // capped frame.
    while live().session_send_window_size_for_test() > MSG_DATA_SIZE {
        let excess = live().session_send_window_size_for_test() - MSG_DATA_SIZE;
        live().decrease_send_window_size_for_test(excess.min(MAX_SPDY_FRAME_CHUNK_SIZE));
    }
    env.resume();
    assert_eq!(0, live().session_send_window_size_for_test());
    assert!(stream2.get().unwrap().send_stalled_by_flow_control());

    // The RST_STREAM passes the capped frame limit, so the session's drain is posted before the DATA is refunded.
    stream1.get().unwrap().cancel(ERR_ABORTED);
    assert!(stream1.get().is_none());
    assert!(stream2.get().unwrap().send_stalled_by_flow_control());

    assert_eq!(ERR_CONNECTION_CLOSED, delegate2.wait_for_close(&env));
    env.run_until_condition(|| session.get().is_none());
    assert!(env.all_read_data_consumed());
    assert!(env.all_write_data_consumed());
}

/// Data sent back and forth: the send and receive windows move as each is sent, read, acknowledged and consumed.
#[test]
fn session_flow_control_end_to_end() {
    const MSG_DATA_SIZE: i32 = 100;
    let msg_data = vec![b'a'; MSG_DATA_SIZE as usize];

    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, i64::from(MSG_DATA_SIZE), MEDIUM, &[]);
    let msg = spdy_util.construct_spdy_data_frame_with(1, &msg_data, false);
    let writes = [create_mock_write(&req, 0), create_mock_write(&msg, 2)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let echo = spdy_util.construct_spdy_data_frame_with(1, &msg_data, false);
    let window_update =
        spdy_util.construct_spdy_window_update(SESSION_FLOW_CONTROL_STREAM_ID, MSG_DATA_SIZE);
    let reads = [
        create_mock_read(&resp, 1),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 3),
        create_mock_read(&echo, 4),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 5),
        create_mock_read(&window_update, 6),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 7),
        MockRead::result(IoMode::Async, 0, 8), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream =
        create_stream_synchronously(SpdyStreamType::Bidirectional, &session, &test_url, MEDIUM);
    assert!(stream.get().is_some());
    assert_eq!(0, stream.get().unwrap().stream_id());

    let delegate = StreamDelegateSendImmediate::new(&stream, &msg_data);
    set_delegate(&stream, &delegate);

    assert_eq!(
        ERR_IO_PENDING,
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, i64::from(MSG_DATA_SIZE)),
            SpdySendStatus::MoreDataToSend,
        )
    );

    let initial_window_size = DEFAULT_INITIAL_WINDOW_SIZE;
    let windows = || {
        (
            live().session_send_window_size_for_test(),
            live().session_recv_window_size_for_test(),
            live().session_unacked_recv_window_bytes_for_test(),
        )
    };
    assert_eq!((initial_window_size, initial_window_size, 0), windows());

    // Send the request and the message.
    env.run_until_idle();

    assert_eq!(
        (initial_window_size - MSG_DATA_SIZE, initial_window_size, 0),
        windows()
    );

    // Read the echo.
    env.resume();
    env.run_until_idle();

    assert_eq!(
        (
            initial_window_size - MSG_DATA_SIZE,
            initial_window_size - MSG_DATA_SIZE,
            0
        ),
        windows()
    );

    // Read the window update.
    env.resume();
    env.run_until_idle();

    assert_eq!(
        (initial_window_size, initial_window_size - MSG_DATA_SIZE, 0),
        windows()
    );

    assert_eq!(msg_data, delegate.take_received_data());

    // Draining the delegate's read queue returns the bytes to the session's receive window.
    assert_eq!(
        (initial_window_size, initial_window_size, MSG_DATA_SIZE),
        windows()
    );

    stream.get().unwrap().close();
    assert!(stream.get().is_none());

    assert_eq!(OK, delegate.wait_for_close(&env));

    assert_eq!(
        (initial_window_size, initial_window_size, MSG_DATA_SIZE),
        windows()
    );

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// StallSessionSend: the session's send window, taken down to 0.
fn stall_session_send(session: &SpdySession) {
    while session.session_send_window_size_for_test() > 0 {
        session.decrease_send_window_size_for_test(
            MAX_SPDY_FRAME_CHUNK_SIZE.min(session.session_send_window_size_for_test()),
        );
    }
}

fn unstall_session_send(session: &SpdySession, delta_window_size: i32) {
    session.increase_send_window_size_for_test(delta_window_size);
}

/// StallStreamSend: the stream's send window, taken down to 0.
fn stall_stream_send(stream: &SpdyStream) {
    while stream.send_window_size() > 0 {
        stream.decrease_send_window_size(MAX_SPDY_FRAME_CHUNK_SIZE.min(stream.send_window_size()));
    }
}

fn unstall_stream_send(stream: &SpdyStream, delta_window_size: i32) {
    stream.increase_send_window_size(delta_window_size);
}

/// RunResumeAfterUnstallTest: a stream that `stall_function` stalls sends its body once `unstall_function`
/// unstalls it.
fn run_resume_after_unstall_test(
    stall_function: fn(&SpdySession, &SpdyStream),
    unstall_function: fn(&SpdySession, &SpdyStream, i32),
) {
    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, BODY_DATA.len() as i64, LOWEST, &[]);
    let body = spdy_util.construct_spdy_data_frame_with(1, BODY_DATA, true);
    let writes = [create_mock_write(&req, 0), create_mock_write(&body, 1)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let _echo = spdy_util.construct_spdy_data_frame_with(1, BODY_DATA, false);
    let reads = [
        create_mock_read(&resp, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream.get().is_some());

    let delegate = StreamDelegateWithBody::new(&stream, BODY_DATA);
    set_delegate(&stream, &delegate);

    assert!(!stream.get().unwrap().send_stalled_by_flow_control());

    assert_eq!(
        ERR_IO_PENDING,
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
            SpdySendStatus::MoreDataToSend,
        )
    );
    assert_eq!(DEFAULT_URL, stream.get().unwrap().url().as_str());

    stall_function(&session.get().unwrap(), &stream.get().unwrap());

    env.run_until_idle();

    assert!(stream.get().unwrap().send_stalled_by_flow_control());

    unstall_function(
        &session.get().unwrap(),
        &stream.get().unwrap(),
        BODY_DATA.len() as i32,
    );

    assert!(!stream.get().unwrap().send_stalled_by_flow_control());

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!("200", delegate.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate.take_received_data());

    // Run SpdySession::PumpWriteLoop, which destroys the session.
    env.run_until_idle();

    assert!(session.get().is_none());
    assert!(env.all_write_data_consumed());
}

// The resume-after-unstall case with every order of stalling and unstalling.

#[test]
fn resume_after_unstall_session() {
    run_resume_after_unstall_test(
        |session, _stream| stall_session_send(session),
        |session, _stream, delta| unstall_session_send(session, delta),
    );
}

/// The same as SpdyStreamTest.ResumeAfterSendWindowSizeIncrease.
#[test]
fn resume_after_unstall_stream() {
    run_resume_after_unstall_test(
        |_session, stream| stall_stream_send(stream),
        |_session, stream, delta| unstall_stream_send(stream, delta),
    );
}

#[test]
fn stall_session_stream_resume_after_unstall_session_stream() {
    run_resume_after_unstall_test(
        |session, stream| {
            stall_session_send(session);
            stall_stream_send(stream);
        },
        |session, stream, delta| {
            unstall_session_send(session, delta);
            unstall_stream_send(stream, delta);
        },
    );
}

#[test]
fn stall_stream_session_resume_after_unstall_session_stream() {
    run_resume_after_unstall_test(
        |session, stream| {
            stall_stream_send(stream);
            stall_session_send(session);
        },
        |session, stream, delta| {
            unstall_session_send(session, delta);
            unstall_stream_send(stream, delta);
        },
    );
}

#[test]
fn stall_stream_session_resume_after_unstall_stream_session() {
    run_resume_after_unstall_test(
        |session, stream| {
            stall_stream_send(stream);
            stall_session_send(session);
        },
        |session, stream, delta| {
            unstall_stream_send(stream, delta);
            unstall_session_send(session, delta);
        },
    );
}

#[test]
fn stall_session_stream_resume_after_unstall_stream_session() {
    run_resume_after_unstall_test(
        |session, stream| {
            stall_session_send(session);
            stall_stream_send(stream);
        },
        |session, stream, delta| {
            unstall_stream_send(stream, delta);
            unstall_session_send(session, delta);
        },
    );
}

/// With the send window at 0, the streams resume by priority when it grows.
#[test]
fn resume_by_priority_after_send_window_size_increase() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_post(DEFAULT_URL, 1, BODY_DATA.len() as i64, LOWEST, &[]);
    let req2 = spdy_util.construct_spdy_post(DEFAULT_URL, 3, BODY_DATA.len() as i64, MEDIUM, &[]);
    let body1 = spdy_util.construct_spdy_data_frame_with(1, BODY_DATA, true);
    let body2 = spdy_util.construct_spdy_data_frame_with(3, BODY_DATA, true);
    let writes = [
        create_mock_write(&req1, 0),
        create_mock_write(&req2, 1),
        create_mock_write(&body2, 2),
        create_mock_write(&body1, 3),
    ];

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);
    let resp2 = spdy_util.construct_spdy_get_reply(&[], 3);
    let reads = [
        create_mock_read(&resp1, 4),
        create_mock_read(&resp2, 5),
        MockRead::result(IoMode::Async, 0, 6), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream1.get().is_some());

    let delegate1 = StreamDelegateWithBody::new(&stream1, BODY_DATA);
    set_delegate(&stream1, &delegate1);

    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    assert!(stream2.get().is_some());

    let delegate2 = StreamDelegateWithBody::new(&stream2, BODY_DATA);
    set_delegate(&stream2, &delegate2);

    let stalled =
        |stream: &WeakPtr<SpdyStream>| stream.get().unwrap().send_stalled_by_flow_control();
    assert!(!stalled(&stream1));
    assert!(!stalled(&stream2));

    stall_session_send(&live());

    assert_eq!(
        ERR_IO_PENDING,
        stream1.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
            SpdySendStatus::MoreDataToSend,
        )
    );
    assert_eq!(DEFAULT_URL, stream1.get().unwrap().url().as_str());

    env.run_until_idle();
    assert_eq!(1, stream1.get().unwrap().stream_id());
    assert!(stalled(&stream1));

    assert_eq!(
        ERR_IO_PENDING,
        stream2.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
            SpdySendStatus::MoreDataToSend,
        )
    );
    assert_eq!(DEFAULT_URL, stream2.get().unwrap().url().as_str());

    env.run_until_idle();
    assert_eq!(3, stream2.get().unwrap().stream_id());
    assert!(stalled(&stream2));

    // This unstalls only the second stream.
    unstall_session_send(&live(), BODY_DATA.len() as i32);

    assert!(stalled(&stream1));
    assert!(!stalled(&stream2));

    env.run_until_idle();

    assert!(stalled(&stream1));
    assert!(!stalled(&stream2));

    // This unstalls the first stream.
    unstall_session_send(&live(), BODY_DATA.len() as i32);

    assert!(!stalled(&stream1));
    assert!(!stalled(&stream2));

    env.run_until_idle();

    assert_eq!(ERR_CONNECTION_CLOSED, delegate1.wait_for_close(&env));
    assert_eq!(ERR_CONNECTION_CLOSED, delegate2.wait_for_close(&env));

    assert!(delegate1.send_headers_completed());
    assert_eq!("200", delegate1.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate1.take_received_data());

    assert!(delegate2.send_headers_completed());
    assert_eq!("200", delegate2.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate2.take_received_data());

    assert!(session.get().is_none());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// An upload stream is stalled when the session is unstalled, and the session stalls again when the stream is
/// unstalled: the stream does not fail (crbug.com/761919).
#[test]
fn resume_session_with_stalled_stream() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_post(DEFAULT_URL, 1, BODY_DATA.len() as i64, LOWEST, &[]);
    let req2 = spdy_util.construct_spdy_post(DEFAULT_URL, 3, BODY_DATA.len() as i64, LOWEST, &[]);
    let body1 = spdy_util.construct_spdy_data_frame_with(3, BODY_DATA, true);
    let body2 = spdy_util.construct_spdy_data_frame_with(1, BODY_DATA, true);
    let writes = [
        create_mock_write(&req1, 0),
        create_mock_write(&req2, 1),
        create_mock_write(&body1, 2),
        create_mock_write(&body2, 3),
    ];

    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);
    let resp2 = spdy_util.construct_spdy_get_reply(&[], 3);
    let reads = [
        create_mock_read(&resp1, 4),
        create_mock_read(&resp2, 5),
        MockRead::result(IoMode::Async, 0, 6),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream1.get().is_some());

    let delegate1 = StreamDelegateWithBody::new(&stream1, BODY_DATA);
    set_delegate(&stream1, &delegate1);

    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream2.get().is_some());

    let delegate2 = StreamDelegateWithBody::new(&stream2, BODY_DATA);
    set_delegate(&stream2, &delegate2);

    let stalled =
        |stream: &WeakPtr<SpdyStream>| stream.get().unwrap().send_stalled_by_flow_control();
    assert!(!stalled(&stream1));
    assert!(!stalled(&stream2));

    stall_session_send(&live());

    assert_eq!(
        ERR_IO_PENDING,
        stream1.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
            SpdySendStatus::MoreDataToSend,
        )
    );
    assert_eq!(DEFAULT_URL, stream1.get().unwrap().url().as_str());

    env.run_until_idle();
    assert_eq!(1, stream1.get().unwrap().stream_id());
    assert!(stalled(&stream1));

    assert_eq!(
        ERR_IO_PENDING,
        stream2.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
            SpdySendStatus::MoreDataToSend,
        )
    );
    assert_eq!(DEFAULT_URL, stream2.get().unwrap().url().as_str());

    env.run_until_idle();
    assert_eq!(3, stream2.get().unwrap().stream_id());
    assert!(stalled(&stream2));

    stall_stream_send(&stream1.get().unwrap());

    // The session and the first stream are both stalled by their windows. Unstalling the session resumes the
    // first stream, which its own window still stalls, so it stays in the session's unstall queue; the second
    // stream then sends its data, which stalls the session again.
    unstall_session_send(&live(), BODY_DATA.len() as i32);

    assert!(stalled(&stream1));
    assert!(!stalled(&stream2));

    // The session is stalled; otherwise the first stream would resume as soon as it is unstalled, hiding the
    // defect.
    assert!(live().is_send_stalled());
    unstall_stream_send(&stream1.get().unwrap(), BODY_DATA.len() as i32);

    // Unstall the session.
    unstall_session_send(&live(), BODY_DATA.len() as i32);

    assert!(!stalled(&stream1));
    assert!(!stalled(&stream2));

    env.run_until_idle();

    assert_eq!(ERR_CONNECTION_CLOSED, delegate1.wait_for_close(&env));
    assert_eq!(ERR_CONNECTION_CLOSED, delegate2.wait_for_close(&env));

    assert!(delegate1.send_headers_completed());
    assert_eq!("200", delegate1.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate1.take_received_data());

    assert!(delegate2.send_headers_completed());
    assert_eq!("200", delegate2.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate2.take_received_data());

    assert!(session.get().is_none());
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// StreamBrokenConnectionDetectionCheckDelegate: checks, as its stream closes, whether the session still detects
/// broken connections, in place of StreamDelegateBase's OnClose.
struct StreamBrokenConnectionDetectionCheck {
    session: WeakPtr<SpdySession>,
    expected_is_broken_connection_detection_enabled: bool,
}

impl StreamDelegateKind for StreamBrokenConnectionDetectionCheck {
    fn on_close(delegate: &StreamDelegateBase<Self>, _status: NetError) {
        let kind = delegate.kind();
        assert_eq!(
            kind.expected_is_broken_connection_detection_enabled,
            kind.session
                .get()
                .expect("the session is alive")
                .is_broken_connection_detection_enabled()
        );
    }
}

type StreamBrokenConnectionDetectionCheckDelegate =
    StreamDelegateBase<StreamBrokenConnectionDetectionCheck>;

fn broken_connection_detection_check_delegate(
    stream: &WeakPtr<SpdyStream>,
    session: &WeakPtr<SpdySession>,
    expected_is_broken_connection_detection_enabled: bool,
) -> Rc<StreamBrokenConnectionDetectionCheckDelegate> {
    StreamBrokenConnectionDetectionCheckDelegate::with_kind(
        stream,
        StreamBrokenConnectionDetectionCheck {
            session: session.clone(),
            expected_is_broken_connection_detection_enabled,
        },
    )
}

/// SpdySessionTest's kHeartbeatInterval, for the broken connection detection cases.
const HEARTBEAT_INTERVAL: TimeDelta = TimeDelta::from_seconds(10);

/// A stream that asked for broken connection detection, closed by EOF: detection is off as it closes.
#[test]
fn broken_connection_detection_eof() {
    let reads = [MockRead::result(IoMode::Async, 0, 0)]; // EOF
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    assert!(!live().is_broken_connection_detection_enabled());
    let stream = create_stream_synchronously_detecting(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(stream.get().is_some());
    assert!(live().is_broken_connection_detection_enabled());
    let delegate = broken_connection_detection_check_delegate(&stream, &session, false);
    set_delegate(&stream, &delegate);

    // The delegate checks the detection's state in OnClose.
    env.run_until_idle();
    assert!(session.get().is_none());
}

#[test]
fn broken_connection_detection_close_session() {
    let reads = [MockRead::result(IoMode::Async, 0, 0)]; // EOF
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    assert!(!live().is_broken_connection_detection_enabled());
    let stream = create_stream_synchronously_detecting(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(stream.get().is_some());
    assert!(live().is_broken_connection_detection_enabled());
    let delegate = broken_connection_detection_check_delegate(&stream, &session, false);
    set_delegate(&stream, &delegate);

    live().close_session_on_error(ERR_ABORTED, "Aborting session", false);
    assert!(!live().is_broken_connection_detection_enabled());

    env.run_until_idle();
    assert!(session.get().is_none());
}

#[test]
fn broken_connection_detection_close_stream() {
    let reads = [MockRead::result(IoMode::Async, 0, 0)]; // EOF
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    assert!(!live().is_broken_connection_detection_enabled());
    let stream = create_stream_synchronously_detecting(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(stream.get().is_some());
    assert!(live().is_broken_connection_detection_enabled());
    let delegate = broken_connection_detection_check_delegate(&stream, &session, false);
    set_delegate(&stream, &delegate);

    stream.get().unwrap().close();
    assert!(!live().is_broken_connection_detection_enabled());

    env.run_until_idle();
    assert!(session.get().is_none());
}

#[test]
fn broken_connection_detection_cancel_stream() {
    let reads = [MockRead::result(IoMode::Async, 0, 0)];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    assert!(!live().is_broken_connection_detection_enabled());
    let stream = create_stream_synchronously_detecting(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(stream.get().is_some());
    assert!(live().is_broken_connection_detection_enabled());
    let delegate = broken_connection_detection_check_delegate(&stream, &session, false);
    set_delegate(&stream, &delegate);

    stream.get().unwrap().cancel(ERR_ABORTED);
    assert!(!live().is_broken_connection_detection_enabled());

    env.run_until_idle();
    assert!(session.get().is_none());
}

/// With several streams asking for broken connection detection, only the last to close turns it off.
#[test]
fn broken_connection_detection_multiple_requests() {
    let mut spdy_util = SpdyTestUtil::new();
    let goaway = spdy_util.construct_spdy_go_away(1);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&goaway, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 4),
        MockRead::result(IoMode::Async, 0, 5), // EOF
    ];
    let req1 = spdy_util.construct_spdy_get(1, MEDIUM);
    let req2 = spdy_util.construct_spdy_get(3, MEDIUM);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    assert!(!live().is_broken_connection_detection_enabled());
    let spdy_stream1 = create_stream_synchronously_detecting(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(spdy_stream1.get().is_some());
    assert!(live().is_broken_connection_detection_enabled());
    let delegate1 = broken_connection_detection_check_delegate(&spdy_stream1, &session, false);
    set_delegate(&spdy_stream1, &delegate1);

    let spdy_stream2 = create_stream_synchronously_detecting(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        MEDIUM,
        true,
        HEARTBEAT_INTERVAL,
    );
    assert!(spdy_stream2.get().is_some());
    assert!(live().is_broken_connection_detection_enabled());
    let delegate2 = broken_connection_detection_check_delegate(&spdy_stream2, &session, true);
    set_delegate(&spdy_stream2, &delegate2);

    for stream in [&spdy_stream1, &spdy_stream2] {
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
            SpdySendStatus::NoMoreDataToSend,
        );
    }

    env.run_until_idle();

    assert!(live().is_broken_connection_detection_enabled());
    assert_eq!(1, spdy_stream1.get().unwrap().stream_id());
    assert_eq!(3, spdy_stream2.get().unwrap().stream_id());

    // Read and process the GOAWAY frame.
    env.resume();
    env.run_until_idle();

    assert!(live().is_broken_connection_detection_enabled());
    assert!(!live().is_stream_active(3));
    assert!(spdy_stream2.get().is_none());
    assert!(live().is_stream_active(1));
    assert!(live().is_going_away());

    // Closing the last stream closes the session.
    spdy_stream1.get().unwrap().close();
    assert!(spdy_stream1.get().is_none());

    assert!(session.get().is_some());
    assert!(!live().is_broken_connection_detection_enabled());
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());
}

/// StreamClosingDelegate: StreamDelegateWithBody that closes a given stream once its body is sent.
struct StreamClosing {
    with_body: WithBody,
    stream_to_close: RefCell<WeakPtr<SpdyStream>>,
}

impl StreamDelegateKind for StreamClosing {
    fn on_headers_sent(delegate: &StreamDelegateBase<Self>) {
        delegate.kind().with_body.on_headers_sent(delegate);
    }

    fn on_data_sent(delegate: &StreamDelegateBase<Self>) {
        let stream_to_close = delegate.kind().stream_to_close.borrow().clone();
        if let Some(stream) = stream_to_close.get() {
            stream.close();
            assert!(stream_to_close.get().is_none());
        }
    }
}

type StreamClosingDelegate = StreamDelegateBase<StreamClosing>;

/// With the send window at 0, unstalling the session handles streams deleted meanwhile.
#[test]
fn send_window_size_increase_with_deleted_streams() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_post(DEFAULT_URL, 1, BODY_DATA.len() as i64, LOWEST, &[]);
    let req2 = spdy_util.construct_spdy_post(DEFAULT_URL, 3, BODY_DATA.len() as i64, LOWEST, &[]);
    let req3 = spdy_util.construct_spdy_post(DEFAULT_URL, 5, BODY_DATA.len() as i64, LOWEST, &[]);
    let body2 = spdy_util.construct_spdy_data_frame_with(3, BODY_DATA, true);
    let writes = [
        create_mock_write(&req1, 0),
        create_mock_write(&req2, 1),
        create_mock_write(&req3, 2),
        create_mock_write(&body2, 3),
    ];

    let resp2 = spdy_util.construct_spdy_get_reply(&[], 3);
    let reads = [
        create_mock_read(&resp2, 4),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 5),
        MockRead::result(IoMode::Async, 0, 6), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream1.get().is_some());

    let delegate1 = StreamDelegateWithBody::new(&stream1, BODY_DATA);
    set_delegate(&stream1, &delegate1);

    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream2.get().is_some());

    let delegate2 = StreamClosingDelegate::with_kind(
        &stream2,
        StreamClosing {
            with_body: WithBody::new(BODY_DATA),
            stream_to_close: RefCell::new(WeakPtr::null()),
        },
    );
    set_delegate(&stream2, &delegate2);

    let stream3 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream3.get().is_some());

    let delegate3 = StreamDelegateWithBody::new(&stream3, BODY_DATA);
    set_delegate(&stream3, &delegate3);

    let stalled =
        |stream: &WeakPtr<SpdyStream>| stream.get().unwrap().send_stalled_by_flow_control();
    assert!(!stalled(&stream1));
    assert!(!stalled(&stream2));
    assert!(!stalled(&stream3));

    stall_session_send(&live());

    for (stream, id) in [(&stream1, 1), (&stream2, 3), (&stream3, 5)] {
        assert_eq!(
            ERR_IO_PENDING,
            stream.get().unwrap().send_request_headers(
                SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
                SpdySendStatus::MoreDataToSend,
            )
        );
        assert_eq!(DEFAULT_URL, stream.get().unwrap().url().as_str());

        env.run_until_idle();
        assert_eq!(id, stream.get().unwrap().stream_id());
        assert!(stalled(stream));
    }

    let stream_id1 = stream1.get().unwrap().stream_id();
    let stream_id2 = stream2.get().unwrap().stream_id();
    let stream_id3 = stream3.get().unwrap().stream_id();

    // Close the first stream before it can send.
    live().close_active_stream(stream_id1, ERR_CONNECTION_CLOSED);
    assert!(stream1.get().is_none());

    assert!(!live().is_stream_active(stream_id1));
    assert!(live().is_stream_active(stream_id2));
    assert!(live().is_stream_active(stream_id3));

    // Unstall the second stream, which then closes the third.
    delegate2.kind().stream_to_close.replace(stream3.clone());
    unstall_session_send(&live(), BODY_DATA.len() as i32);

    env.run_until_idle();
    assert!(stream3.get().is_none());

    assert!(!stalled(&stream2));
    assert!(!live().is_stream_active(stream_id1));
    assert!(live().is_stream_active(stream_id2));
    assert!(!live().is_stream_active(stream_id3));

    env.resume();
    env.run_until_idle();
    assert!(stream2.get().is_none());
    assert!(session.get().is_none());

    assert_eq!(ERR_CONNECTION_CLOSED, delegate1.wait_for_close(&env));
    assert_eq!(ERR_CONNECTION_CLOSED, delegate2.wait_for_close(&env));
    assert_eq!(OK, delegate3.wait_for_close(&env));

    assert!(delegate1.send_headers_completed());
    assert_eq!(b"".as_slice(), delegate1.take_received_data());

    assert!(delegate2.send_headers_completed());
    assert_eq!("200", delegate2.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate2.take_received_data());

    assert!(delegate3.send_headers_completed());
    assert_eq!(b"".as_slice(), delegate3.take_received_data());

    assert!(env.all_write_data_consumed());
}

/// With the send window at 0, unstalling the session handles the session's own closing.
#[test]
fn send_window_size_increase_with_deleted_session() {
    let mut spdy_util = SpdyTestUtil::new();
    let req1 = spdy_util.construct_spdy_post(DEFAULT_URL, 1, BODY_DATA.len() as i64, LOWEST, &[]);
    let req2 = spdy_util.construct_spdy_post(DEFAULT_URL, 3, BODY_DATA.len() as i64, LOWEST, &[]);
    let _body1 = spdy_util.construct_spdy_data_frame_with(1, BODY_DATA, false);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];

    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    let live = || session.get().unwrap();

    let stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream1.get().is_some());

    let delegate1 = StreamDelegateWithBody::new(&stream1, BODY_DATA);
    set_delegate(&stream1, &delegate1);

    let stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(stream2.get().is_some());

    let delegate2 = StreamDelegateWithBody::new(&stream2, BODY_DATA);
    set_delegate(&stream2, &delegate2);

    let stalled =
        |stream: &WeakPtr<SpdyStream>| stream.get().unwrap().send_stalled_by_flow_control();
    assert!(!stalled(&stream1));
    assert!(!stalled(&stream2));

    stall_session_send(&live());

    for (stream, id) in [(&stream1, 1), (&stream2, 3)] {
        assert_eq!(
            ERR_IO_PENDING,
            stream.get().unwrap().send_request_headers(
                SpdyTestUtil::construct_post_header_block(DEFAULT_URL, BODY_DATA.len() as i64),
                SpdySendStatus::MoreDataToSend,
            )
        );
        assert_eq!(DEFAULT_URL, stream.get().unwrap().url().as_str());

        env.run_until_idle();
        assert_eq!(id, stream.get().unwrap().stream_id());
        assert!(stalled(stream));
    }

    assert!(env.pool.has_spdy_session(&session));

    // Unstall the first stream.
    unstall_session_send(&live(), BODY_DATA.len() as i32);

    // Close the session, which a delegate cannot do from within the stream's loop.
    live().close_session_on_error(ERR_CONNECTION_CLOSED, "Closing session", false);
    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());

    assert!(!env.pool.has_spdy_session(&session));

    assert_eq!(ERR_CONNECTION_CLOSED, delegate1.wait_for_close(&env));
    assert_eq!(ERR_CONNECTION_CLOSED, delegate2.wait_for_close(&env));

    assert!(delegate1.send_headers_completed());
    assert_eq!(b"".as_slice(), delegate1.take_received_data());

    assert!(delegate2.send_headers_completed());
    assert_eq!(b"".as_slice(), delegate2.take_received_data());

    assert!(env.all_write_data_consumed());
}

/// DATA past the session's receive window is a flow control error: the session sends GOAWAY and closes.
#[test]
fn go_away_on_session_flow_control_error() {
    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
        "delta_window_size is 6 in DecreaseRecvWindowSize, which is larger than the receive \
         window size of 1",
    );
    let writes = [create_mock_write(&req, 0), create_mock_write(&goaway, 4)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let body = spdy_util.construct_spdy_data_frame(1, true);
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 1),
        create_mock_read(&resp, 2),
        create_mock_read(&body, 3),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, LOWEST);
    assert!(spdy_stream.get().is_some());
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    // Write the request.
    env.run_until_idle();

    // The session's receive window is at the edge.
    session
        .get()
        .unwrap()
        .set_session_recv_window_size_for_test(1);

    // Read the response headers and body. The body overflows the session's window, and a GOAWAY is written.
    env.resume();
    env.run_until_idle();

    assert_eq!(ERR_HTTP2_FLOW_CONTROL_ERROR, delegate.wait_for_close(&env));
    assert!(session.get().is_none());
}

/// An unknown frame is ignored on a stream this end could have opened or on stream 0, and rejected elsewhere.
#[test]
fn reject_invalid_unknown_frames() {
    let reads = [
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0), // Stall forever.
    ];
    let env = SessionEnv::new_static(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();
    let live = || session.get().unwrap();

    live().set_stream_hi_water_mark_for_test(5);
    // Low client (odd) ids are fine.
    assert!(live().on_unknown_frame_for_test(3, 0));
    // A client id past the high water mark.
    assert!(!live().on_unknown_frame_for_test(9, 0));

    // Frames on push streams are rejected.
    assert!(!live().on_unknown_frame_for_test(2, 0));
}

#[test]
fn enable_web_socket() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut settings_map = SettingsMap::new();
    settings_map.insert(SETTINGS_ENABLE_CONNECT_PROTOCOL, 1);
    let settings = spdy_util.construct_spdy_settings(&settings_map);
    let reads = [
        create_mock_read(&settings, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];

    let ack = spdy_util.construct_spdy_settings_ack();
    let writes = [create_mock_write(&ack, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();

    assert!(!session.get().unwrap().support_websocket());

    // Read the SETTINGS frame.
    env.run_until_idle();

    assert!(session.get().unwrap().support_websocket());

    // Read EOF.
    env.resume();
    env.run_until_idle();

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
    assert!(session.get().is_none());
}

#[test]
fn disable_web_socket_does_nothing() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut settings_map = SettingsMap::new();
    settings_map.insert(SETTINGS_ENABLE_CONNECT_PROTOCOL, 0);
    let settings = spdy_util.construct_spdy_settings(&settings_map);
    let reads = [
        create_mock_read(&settings, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];

    let ack = spdy_util.construct_spdy_settings_ack();
    let writes = [create_mock_write(&ack, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();

    assert!(!session.get().unwrap().support_websocket());

    // Read the SETTINGS frame.
    env.run_until_idle();

    assert!(!session.get().unwrap().support_websocket());

    // Read EOF.
    env.resume();
    env.run_until_idle();

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
    assert!(session.get().is_none());
}

#[test]
fn enable_web_socket_then_disable_is_protocol_error() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut settings_map1 = SettingsMap::new();
    settings_map1.insert(SETTINGS_ENABLE_CONNECT_PROTOCOL, 1);
    let settings1 = spdy_util.construct_spdy_settings(&settings_map1);
    let mut settings_map2 = SettingsMap::new();
    settings_map2.insert(SETTINGS_ENABLE_CONNECT_PROTOCOL, 0);
    let settings2 = spdy_util.construct_spdy_settings(&settings_map2);
    let reads = [
        create_mock_read(&settings1, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&settings2, 3),
    ];

    let ack1 = spdy_util.construct_spdy_settings_ack();
    let ack2 = spdy_util.construct_spdy_settings_ack();
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "Invalid value for spdy::SETTINGS_ENABLE_CONNECT_PROTOCOL.",
    );
    let writes = [
        create_mock_write(&ack1, 1),
        create_mock_write(&ack2, 4),
        create_mock_write(&goaway, 5),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();

    assert!(!session.get().unwrap().support_websocket());

    // Read the first SETTINGS frame.
    env.run_until_idle();

    assert!(session.get().unwrap().support_websocket());

    // Read the second SETTINGS frame.
    env.resume();
    env.run_until_idle();

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
    assert!(session.get().is_none());
}

/// The greased frame goes out on stream 0 right after the initial SETTINGS frame.
#[test]
fn grease_frame_type_after_settings() {
    let frame_type: u8 = 0x0b;
    let flags: u8 = 0xcc;
    let payload = b"foo".to_vec();
    let deps = SpdySessionDependencies {
        greased_http2_frame: Some(GreasedHttp2Frame {
            frame_type,
            flags,
            payload,
        }),
        // SpdySessionPoolPeer::SetEnableSendingInitialData(true).
        enable_sending_initial_data: true,
        ..SpdySessionDependencies::default()
    };

    // The connection preface.
    let preface = SpdySerializedFrame::new(HTTP2_CONNECTION_HEADER_PREFIX.to_vec());

    // The initial SETTINGS frame.
    let mut spdy_util = SpdyTestUtil::new();
    let mut expected_settings = SettingsMap::new();
    expected_settings.insert(SETTINGS_HEADER_TABLE_SIZE, SPDY_MAX_HEADER_TABLE_SIZE);
    expected_settings.insert(SETTINGS_MAX_HEADER_LIST_SIZE, SPDY_MAX_HEADER_LIST_SIZE);
    expected_settings.insert(SETTINGS_ENABLE_PUSH, 0);
    let settings_frame = spdy_util.construct_spdy_settings(&expected_settings);

    let combined_frame = combine_frames(&[&preface, &settings_frame]);

    // The greased frame, on stream 0, after the initial SETTINGS frame.
    let raw_frame_data: [u8; 12] = [
        0x00, 0x00, 0x03, // length
        0x0b, // type
        0xcc, // flags
        0x00, 0x00, 0x00, 0x00, // stream id
        b'f', b'o', b'o', // payload
    ];
    let grease = SpdySerializedFrame::new(raw_frame_data.to_vec());

    let writes = [
        create_mock_write(&combined_frame, 0),
        create_mock_write(&grease, 1),
    ];

    let reads = [MockRead::result(IoMode::Async, 0, 2)];
    let env = SessionEnv::new(&reads, &writes, &deps);
    env.run_until_idle();

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// SpdySessionReadIfReadyTest.ReadIfReady, with ReadIfReady supported. The instance where the transport does not
/// implement ReadIfReady is not ported: the session reads only through ReadIfReady, which every StreamSocket the
/// network process gives it implements.
#[test]
fn read_if_ready() {
    let mut spdy_util = SpdyTestUtil::new();
    let req = spdy_util.construct_spdy_get(1, HIGHEST);
    let writes = [create_mock_write(&req, 0)];

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let body = spdy_util.construct_spdy_data_frame(1, true);
    let reads = [
        create_mock_read(&resp, 1),
        create_mock_read(&body, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");

    let spdy_stream = create_stream_synchronously(
        SpdyStreamType::RequestResponse,
        &session,
        &test_url,
        HIGHEST,
    );
    assert!(spdy_stream.get().is_some());
    assert_eq!(0, spdy_stream.get().unwrap().stream_id());
    let delegate = StreamDelegateDoNothing::new(&spdy_stream);
    set_delegate(&spdy_stream, &delegate);

    spdy_stream.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );

    env.run_until_idle();

    assert!(spdy_stream.get().is_none());
    assert_eq!(1, delegate.stream_id());
}

/// SendInitialSettingsOnNewSpdySessionTest::RunInitialSettingsTest: the session's first write is the preface
/// and a SETTINGS frame of `expected_settings`.
fn run_initial_settings_test(mut deps: SpdySessionDependencies, expected_settings: &SettingsMap) {
    let reads = [MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0)];

    let mut spdy_util = SpdyTestUtil::new();
    let preface = SpdySerializedFrame::new(HTTP2_CONNECTION_HEADER_PREFIX.to_vec());
    let settings_frame = spdy_util.construct_spdy_settings(expected_settings);

    let combined_frame = combine_frames(&[&preface, &settings_frame]);
    let writes = [create_mock_write(&combined_frame, 0)];

    // SpdySessionPoolPeer::SetEnableSendingInitialData(true).
    deps.enable_sending_initial_data = true;
    let env = SessionEnv::new_static(&reads, &writes, &deps);

    env.run_until_idle();
    assert!(env.all_write_data_consumed());
}

/// SendInitialSettingsOnNewSpdySessionTest.Empty: with no http2_settings given. SETTINGS_INITIAL_WINDOW_SIZE is
/// sent in production, at a value not the default, and not here, where the protocol's default is used.
#[test]
fn send_initial_settings_on_new_spdy_session_empty() {
    let mut expected_settings = SettingsMap::new();
    expected_settings.insert(SETTINGS_HEADER_TABLE_SIZE, SPDY_MAX_HEADER_TABLE_SIZE);
    expected_settings.insert(SETTINGS_MAX_HEADER_LIST_SIZE, SPDY_MAX_HEADER_LIST_SIZE);
    expected_settings.insert(SETTINGS_ENABLE_PUSH, 0);
    run_initial_settings_test(SpdySessionDependencies::default(), &expected_settings);
}

/// SendInitialSettingsOnNewSpdySessionTest.ProtocolDefault: a setting at the protocol's default is not sent.
#[test]
fn send_initial_settings_on_new_spdy_session_protocol_default() {
    let mut deps = SpdySessionDependencies::default();
    // SETTINGS_ENABLE_PUSH is always 0.
    deps.http2_settings.insert(SETTINGS_ENABLE_PUSH, 1);

    // The protocol's defaults, set explicitly.
    deps.http2_settings.insert(SETTINGS_HEADER_TABLE_SIZE, 4096);
    deps.http2_settings
        .insert(SETTINGS_INITIAL_WINDOW_SIZE, 64 * 1024 - 1);

    let mut expected_settings = SettingsMap::new();
    expected_settings.insert(SETTINGS_MAX_HEADER_LIST_SIZE, SPDY_MAX_HEADER_LIST_SIZE);
    expected_settings.insert(SETTINGS_ENABLE_PUSH, 0);
    run_initial_settings_test(deps, &expected_settings);
}

/// SendInitialSettingsOnNewSpdySessionTest.OverwriteValues: http2_settings replace Chrome's defaults.
#[test]
fn send_initial_settings_on_new_spdy_session_overwrite_values() {
    let mut deps = SpdySessionDependencies::default();
    deps.http2_settings
        .insert(SETTINGS_HEADER_TABLE_SIZE, 16 * 1024);
    deps.http2_settings.insert(SETTINGS_ENABLE_PUSH, 0);
    deps.http2_settings
        .insert(SETTINGS_MAX_CONCURRENT_STREAMS, 42);
    deps.http2_settings
        .insert(SETTINGS_INITIAL_WINDOW_SIZE, 32 * 1024);
    deps.http2_settings
        .insert(SETTINGS_MAX_HEADER_LIST_SIZE, 101 * 1024);

    let mut expected_settings = SettingsMap::new();
    expected_settings.insert(SETTINGS_HEADER_TABLE_SIZE, 16 * 1024);
    expected_settings.insert(SETTINGS_ENABLE_PUSH, 0);
    expected_settings.insert(SETTINGS_MAX_CONCURRENT_STREAMS, 42);
    expected_settings.insert(SETTINGS_INITIAL_WINDOW_SIZE, 32 * 1024);
    expected_settings.insert(SETTINGS_MAX_HEADER_LIST_SIZE, 101 * 1024);
    run_initial_settings_test(deps, &expected_settings);
}

/// SendInitialSettingsOnNewSpdySessionTest.UnknownSettings: parameters HTTP/2 does not define are sent too.
#[test]
fn send_initial_settings_on_new_spdy_session_unknown_settings() {
    let mut deps = SpdySessionDependencies::default();
    deps.http2_settings.insert(7, 1234);
    deps.http2_settings.insert(25, 5678);

    let mut expected_settings = SettingsMap::new();
    expected_settings.insert(SETTINGS_HEADER_TABLE_SIZE, SPDY_MAX_HEADER_TABLE_SIZE);
    expected_settings.insert(SETTINGS_MAX_HEADER_LIST_SIZE, SPDY_MAX_HEADER_LIST_SIZE);
    expected_settings.insert(SETTINGS_ENABLE_PUSH, 0);
    expected_settings.insert(7, 1234);
    expected_settings.insert(25, 5678);
    run_initial_settings_test(deps, &expected_settings);
}

// AltSvcFrameTest. Not ported yet: ProcessAltSvcFrame, IgnoreQuicAltSvcWithUnsupportedVersion,
// DoNotProcessAltSvcFrameForOriginNotCoveredByCert and ProcessAltSvcFrameOnProxySessionOnStreamZero, whose stream-0
// frames CanPool admits, the named residual at SpdySession::on_alt_svc.

/// AltSvcFrameTest's alternative_service_: QUIC's ALPN for the default version at alternative.example.org:443,
/// for a day. QUIC is enabled so the frames these cases ignore would otherwise be read.
fn alt_svc_frame_test_alternative_service()
-> crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeService {
    use crate::quic::quic_context::default_supported_quic_versions;
    use crate::quiche::quic::core::quic_versions::alpn_for_version;
    crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeService {
        protocol_id: alpn_for_version(default_supported_quic_versions()[0]).into_bytes(),
        host: b"alternative.example.org".to_vec(),
        port: 443,
        max_age_seconds: 86400,
        version: Vec::new(),
    }
}

fn alt_svc_frame_test_deps() -> SpdySessionDependencies {
    SpdySessionDependencies {
        enable_quic: true,
        ..SpdySessionDependencies::default()
    }
}

/// AddSocketData and CreateSpdySession: the frame, then EOF, with no writes; the loop then runs until idle.
fn alt_svc_frame_session(
    altsvc_ir: &crate::quiche::http2::core::spdy_protocol::SpdyAltSvcIR,
) -> SessionEnv {
    let mut spdy_util = SpdyTestUtil::new();
    let altsvc_frame = spdy_util.serialize_frame(altsvc_ir);
    let reads = [
        create_mock_read(&altsvc_frame, 0),
        MockRead::result(IoMode::Async, 0, 1),
    ];
    let env = SessionEnv::new(&reads, &[], &alt_svc_frame_test_deps());
    env.run_until_idle();
    env
}

/// The session's origin, https://www.example.org.
fn session_origin() -> crate::base::scheme_host_port::SchemeHostPort {
    let test_url = Url::parse(DEFAULT_URL, None).expect("an address");
    crate::base::scheme_host_port::SchemeHostPort::from_url(&test_url)
}

fn no_alternative_services(
    env: &SessionEnv,
    origin: &crate::base::scheme_host_port::SchemeHostPort,
    key: &crate::base::network_anonymization_key::NetworkAnonymizationKey,
) -> bool {
    env.http_server_properties()
        .get_alternative_service_infos(origin, key)
        .is_empty()
}

#[test]
fn alt_svc_frame_do_not_process_alt_svc_frame_with_empty_origin_on_stream_zero() {
    let mut altsvc_ir = crate::quiche::http2::core::spdy_protocol::SpdyAltSvcIR::new(0);
    altsvc_ir.add_altsvc(alt_svc_frame_test_alternative_service());
    let env = alt_svc_frame_session(&altsvc_ir);
    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
}

/// A frame on a stream other than 0 that names an origin is ignored (RFC 7838 §4).
#[test]
fn alt_svc_frame_do_not_process_alt_svc_frame_with_non_empty_origin_on_non_zero_stream() {
    let mut altsvc_ir = crate::quiche::http2::core::spdy_protocol::SpdyAltSvcIR::new(1);
    altsvc_ir.add_altsvc(alt_svc_frame_test_alternative_service());
    altsvc_ir.set_origin("https://mail.example.org");
    let env = alt_svc_frame_session(&altsvc_ir);
    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
}

/// A request for `request_origin` on stream 1, answered by an ALTSVC frame on its stream and a REFUSED_STREAM
/// RST_STREAM, then EOF; the session runs until idle, or until it closes with `wait_for_close`.
fn alt_svc_frame_on_stream(
    request_origin: &str,
    deps: &SpdySessionDependencies,
    wait_for_close: bool,
) -> SessionEnv {
    let mut spdy_util = SpdyTestUtil::new();
    let mut altsvc_ir = crate::quiche::http2::core::spdy_protocol::SpdyAltSvcIR::new(1);
    altsvc_ir.add_altsvc(alt_svc_frame_test_alternative_service());
    let altsvc_frame = spdy_util.serialize_frame(&altsvc_ir);
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_REFUSED_STREAM);
    let reads = [
        create_mock_read(&altsvc_frame, 1),
        create_mock_read(&rst, 2),
        MockRead::result(IoMode::Async, 0, 3), // EOF
    ];
    let req = spdy_util.construct_spdy_get_url(request_origin, 1, MEDIUM);
    let writes = [create_mock_write(&req, 0)];
    let env = SessionEnv::new(&reads, &writes, deps);
    let session = env.session();

    let spdy_stream1 = create_stream_synchronously(
        SpdyStreamType::RequestResponse,
        &session,
        &Url::parse(request_origin, None).expect("an address"),
        MEDIUM,
    );
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);
    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(request_origin),
        SpdySendStatus::NoMoreDataToSend,
    );

    if wait_for_close {
        // WaitForSessionClose.
        env.run_until_condition(|| session.get().is_none());
        assert!(env.all_write_data_consumed());
        assert!(env.all_read_data_consumed());
    } else {
        env.run_until_idle();
    }
    env
}

/// The one alternative an ALTSVC frame names, as GetAlternativeServiceInfos reads it.
fn expect_alternative_example_org(
    env: &SessionEnv,
    origin: &crate::base::scheme_host_port::SchemeHostPort,
    key: &crate::base::network_anonymization_key::NetworkAnonymizationKey,
) {
    let altsvc_info_vector = env
        .http_server_properties()
        .get_alternative_service_infos(origin, key);
    assert_eq!(1, altsvc_info_vector.len());
    let alternative_service = altsvc_info_vector[0].alternative_service();
    assert_eq!(
        Some(crate::ssl::ssl_config::NextProto::Quic),
        alternative_service.protocol
    );
    assert_eq!("alternative.example.org", alternative_service.host);
    assert_eq!(443, alternative_service.port);
}

#[test]
fn alt_svc_frame_process_alt_svc_frame_on_active_stream() {
    let request_origin = "https://mail.example.org";
    let env = alt_svc_frame_on_stream(request_origin, &alt_svc_frame_test_deps(), false);

    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
    expect_alternative_example_org(
        &env,
        &crate::base::scheme_host_port::SchemeHostPort::from_url(
            &Url::parse(request_origin, None).expect("an address"),
        ),
        &Default::default(),
    );
}

#[test]
fn alt_svc_frame_process_alt_svc_frame_on_active_stream_with_network_anonymization_key() {
    use crate::base::network_anonymization_key::{
        NetworkAnonymizationKey, ScopedPartitionConnectionsByNetworkIsolationKey,
    };
    // SpdySessionKeys hold NetworkAnonymizationKeys only while connections are partitioned by them, and the
    // properties, made with the session, read the feature then.
    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let network_anonymization_key1 = NetworkAnonymizationKey::create_same_site("https://foo.test");
    let network_anonymization_key2 = NetworkAnonymizationKey::create_same_site("https://bar.test");
    let key = SpdySessionKey::new(
        crate::base::host_port_pair::HostPortPair::new("www.example.org", 443),
        crate::base::privacy_mode::PrivacyMode::Disabled,
        crate::base::proxy_chain::ProxyChain::direct(),
        crate::base::session_usage::SessionUsage::Destination,
        crate::socket::socket_tag::SocketTag,
        &network_anonymization_key1,
        crate::dns::public::secure_dns_policy::SecureDnsPolicy::Allow,
        false,
        crate::base::network_handle::INVALID_NETWORK_HANDLE,
    );
    let deps = SpdySessionDependencies {
        key: Some(key),
        ..alt_svc_frame_test_deps()
    };
    let request_origin = "https://mail.example.org";
    let env = alt_svc_frame_on_stream(request_origin, &deps, false);
    let request_server = crate::base::scheme_host_port::SchemeHostPort::from_url(
        &Url::parse(request_origin, None).expect("an address"),
    );

    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &NetworkAnonymizationKey::default()
    ));
    expect_alternative_example_org(&env, &request_server, &network_anonymization_key1);

    // The alternative is the first key's alone.
    assert!(no_alternative_services(
        &env,
        &request_server,
        &network_anonymization_key2
    ));
    assert!(no_alternative_services(
        &env,
        &request_server,
        &NetworkAnonymizationKey::default()
    ));
}

#[test]
fn alt_svc_frame_do_not_process_alt_svc_frame_on_stream_with_insecure_origin() {
    let request_origin = "http://mail.example.org";
    let env = alt_svc_frame_on_stream(request_origin, &alt_svc_frame_test_deps(), true);

    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
    assert!(no_alternative_services(
        &env,
        &crate::base::scheme_host_port::SchemeHostPort::from_url(
            &Url::parse(request_origin, None).expect("an address")
        ),
        &Default::default()
    ));
}

/// A connection whose certificate has an error, even a bypassed one, states no alternative.
#[test]
fn alt_svc_frame_do_not_process_alt_svc_frame_on_active_stream_with_cert_error() {
    let deps = SpdySessionDependencies {
        cert_status: crate::cert::cert_status_flags::CERT_STATUS_AUTHORITY_INVALID,
        ..alt_svc_frame_test_deps()
    };
    let request_origin = "https://mail.example.org";
    let env = alt_svc_frame_on_stream(request_origin, &deps, true);

    assert!(no_alternative_services(
        &env,
        &crate::base::scheme_host_port::SchemeHostPort::from_url(
            &Url::parse(request_origin, None).expect("an address")
        ),
        &Default::default()
    ));
}

/// A session carrying tunnels to other destinations is not authoritative for a tunnel stream's origin.
#[test]
fn alt_svc_frame_do_not_process_alt_svc_frame_on_proxy_session() {
    let key = SpdySessionKey::new(
        crate::base::host_port_pair::HostPortPair::new("www.example.org", 443),
        crate::base::privacy_mode::PrivacyMode::Disabled,
        crate::base::proxy_chain::ProxyChain::direct(),
        crate::base::session_usage::SessionUsage::Proxy,
        crate::socket::socket_tag::SocketTag,
        &Default::default(),
        crate::dns::public::secure_dns_policy::SecureDnsPolicy::Allow,
        true,
        crate::base::network_handle::INVALID_NETWORK_HANDLE,
    );
    let deps = SpdySessionDependencies {
        key: Some(key),
        ..alt_svc_frame_test_deps()
    };
    let request_origin = "https://invalid.example.org";
    let env = alt_svc_frame_on_stream(request_origin, &deps, true);

    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
    assert!(no_alternative_services(
        &env,
        &crate::base::scheme_host_port::SchemeHostPort::from_url(
            &Url::parse(request_origin, None).expect("an address")
        ),
        &Default::default()
    ));
}

#[test]
fn alt_svc_frame_do_not_process_alt_svc_frame_on_non_existent_stream() {
    let mut altsvc_ir = crate::quiche::http2::core::spdy_protocol::SpdyAltSvcIR::new(1);
    altsvc_ir.add_altsvc(alt_svc_frame_test_alternative_service());
    let env = alt_svc_frame_session(&altsvc_ir);
    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
}

/// An origin that is no address (crbug.com/810404).
#[test]
fn alt_svc_frame_invalid_origin() {
    let origin = "https:?";
    assert_eq!(Url::parse(origin, None), None);

    let mut altsvc_ir = crate::quiche::http2::core::spdy_protocol::SpdyAltSvcIR::new(0);
    altsvc_ir.add_altsvc(alt_svc_frame_test_alternative_service());
    altsvc_ir.set_origin(origin);
    let env = alt_svc_frame_session(&altsvc_ir);
    assert!(no_alternative_services(
        &env,
        &session_origin(),
        &Default::default()
    ));
}

/// This crate's case: a RST_STREAM with HTTP_1_1_REQUIRED drains the session, which writes that the session's
/// server requires HTTP/1.1 under its key (DoDrainSession).
#[test]
fn http_1_1_required_rst_stream_sets_http11_required() {
    let mut spdy_util = SpdyTestUtil::new();
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_HTTP_1_1_REQUIRED);
    let reads = [
        create_mock_read(&rst, 1),
        MockRead::result(IoMode::Async, 0, 2),
    ];
    let req = spdy_util.construct_spdy_get(1, MEDIUM);
    let writes = [create_mock_write(&req, 0)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    assert!(
        !env.http_server_properties()
            .requires_http11(&session_origin(), &Default::default())
    );

    let spdy_stream1 = create_stream_synchronously(
        SpdyStreamType::RequestResponse,
        &session,
        &Url::parse(DEFAULT_URL, None).expect("an address"),
        MEDIUM,
    );
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);
    spdy_stream1.get().unwrap().send_request_headers(
        SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
        SpdySendStatus::NoMoreDataToSend,
    );
    env.run_until_condition(|| session.get().is_none());

    assert!(
        env.http_server_properties()
            .requires_http11(&session_origin(), &Default::default())
    );
}

// Not ported: MapFramerErrorToProtocolError.MapsValues and MapRstStreamStatusToProtocolError.MapsValues, whose
// functions feed only a histogram.

#[test]
fn map_framer_error_to_net_error_maps_value() {
    assert_eq!(
        ERR_HTTP2_PROTOCOL_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME)
    );
    assert_eq!(
        ERR_HTTP2_COMPRESSION_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_DECOMPRESS_FAILURE)
    );
    assert_eq!(
        ERR_HTTP2_FRAME_SIZE_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_CONTROL_PAYLOAD_TOO_LARGE)
    );
    assert_eq!(
        ERR_HTTP2_FRAME_SIZE_ERROR,
        map_framer_error_to_net_error(SpdyFramerError::SPDY_OVERSIZED_PAYLOAD)
    );
}

#[test]
fn map_net_error_to_go_away_status_maps_value() {
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_INADEQUATE_SECURITY,
        map_net_error_to_go_away_status(ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_FLOW_CONTROL_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_PROTOCOL_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_COMPRESSION_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_COMPRESSION_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_FRAME_SIZE_ERROR,
        map_net_error_to_go_away_status(ERR_HTTP2_FRAME_SIZE_ERROR)
    );
    assert_eq!(
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        map_net_error_to_go_away_status(ERR_UNEXPECTED)
    );
}

// Not ported yet: the CanPoolTest cases CanPool, CanNotPoolWithCertErrors, CanNotPoolWithClientCerts,
// CanNotPoolWithBadPins, CanNotPoolWithBadCTWhenCTRequired, CanPoolWithBadCTWhenCTNotRequired,
// CanPoolWithGoodCTWhenCTRequired, CanPoolWithAcceptablePins and CanPoolWithClientCertsAndPolicy. They read
// CanPool over TransportSecurityState, certificate errors and client certificates, the named residual at
// on_alt_svc.

/// The peer's SETTINGS_HEADER_TABLE_SIZE sets the encoder's table size.
#[test]
fn update_header_table_size() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut settings = SettingsMap::new();
    settings.insert(SETTINGS_HEADER_TABLE_SIZE, 12345);
    let settings_frame = spdy_util.construct_spdy_settings(&settings);
    let reads = [
        create_mock_read(&settings_frame, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];

    let settings_ack = spdy_util.construct_spdy_settings_ack();
    let writes = [create_mock_write(&settings_ack, 1)];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());
    let session = env.session();
    let header_encoder_table_size = || session.get().unwrap().header_encoder_table_size_for_test();

    assert_eq!(
        DEFAULT_HEADER_TABLE_SIZE_SETTING,
        header_encoder_table_size()
    );
    env.run_until_idle();
    assert_eq!(12345, header_encoder_table_size());

    env.resume();
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A session over a SETTINGS frame of SETTINGS_DEPRECATE_HTTP2_PRIORITIES `deprecate`, with PRIORITY_UPDATE
/// enabled as given; the common setup of the PriorityUpdate cases.
fn priority_update_env(enable_priority_update: bool, deprecate: u32) -> SessionEnv {
    let deps = SpdySessionDependencies {
        enable_priority_update,
        ..SpdySessionDependencies::default()
    };

    let mut spdy_util = SpdyTestUtil::new();
    let mut settings = SettingsMap::new();
    settings.insert(SETTINGS_DEPRECATE_HTTP2_PRIORITIES, deprecate);
    let settings_frame = spdy_util.construct_spdy_settings(&settings);
    let settings_ack = spdy_util.construct_spdy_settings_ack();

    let reads = [
        create_mock_read(&settings_frame, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];
    let writes = [create_mock_write(&settings_ack, 1)];
    SessionEnv::new(&reads, &writes, &deps)
}

#[test]
fn priority_update_disabled() {
    let env = priority_update_env(false, 1);
    let session = env.session();
    let live = || session.get().unwrap();

    // HTTP/2 priorities are on by default, and PRIORITY_UPDATE is off with enable_priority_update false.
    assert!(live().should_send_http2_priority());
    assert!(!live().should_send_priority_update());

    // Receive the SETTINGS frame.
    env.run_until_idle();

    // With enable_priority_update false, SETTINGS_DEPRECATE_HTTP2_PRIORITIES has no effect.
    assert!(live().should_send_http2_priority());
    assert!(!live().should_send_priority_update());

    env.resume();
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

#[test]
fn priority_update_enabled_http2_priorities_deprecated() {
    let env = priority_update_env(true, 1);
    let session = env.session();
    let live = || session.get().unwrap();

    // Both priority schemes are on until a SETTINGS frame is received.
    assert!(live().should_send_http2_priority());
    assert!(live().should_send_priority_update());

    // Receive the SETTINGS frame.
    env.run_until_idle();

    // SETTINGS_DEPRECATE_HTTP2_PRIORITIES 1 turns HTTP/2 priorities off.
    assert!(!live().should_send_http2_priority());
    assert!(live().should_send_priority_update());

    env.resume();
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

#[test]
fn priority_update_enabled_http2_priorities_not_deprecated() {
    let env = priority_update_env(true, 0);
    let session = env.session();
    let live = || session.get().unwrap();

    // Both priority schemes are on until a SETTINGS frame is received.
    assert!(live().should_send_http2_priority());
    assert!(live().should_send_priority_update());

    // Receive the SETTINGS frame.
    env.run_until_idle();

    // SETTINGS_DEPRECATE_HTTP2_PRIORITIES 0 turns PRIORITY_UPDATE off.
    assert!(live().should_send_http2_priority());
    assert!(!live().should_send_priority_update());

    env.resume();
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A SETTINGS_DEPRECATE_HTTP2_PRIORITIES that changes after the first SETTINGS frame is a protocol error.
#[test]
fn settings_deprecate_http2_priorities_value_must_not_change() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut settings0 = SettingsMap::new();
    settings0.insert(SETTINGS_DEPRECATE_HTTP2_PRIORITIES, 0);
    let settings_frame0 = spdy_util.construct_spdy_settings(&settings0);
    let mut settings1 = SettingsMap::new();
    settings1.insert(SETTINGS_DEPRECATE_HTTP2_PRIORITIES, 1);
    let settings_frame1 = spdy_util.construct_spdy_settings(&settings1);
    let reads = [
        create_mock_read(&settings_frame1, 0),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        create_mock_read(&settings_frame1, 3),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 5),
        create_mock_read(&settings_frame0, 6),
    ];

    let settings_ack = spdy_util.construct_spdy_settings_ack();
    let goaway = spdy_util.construct_spdy_go_away_with_error(
        0,
        SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR,
        "spdy::SETTINGS_DEPRECATE_HTTP2_PRIORITIES value changed after first SETTINGS frame.",
    );
    let writes = [
        create_mock_write(&settings_ack, 1),
        create_mock_write(&settings_ack, 4),
        create_mock_write(&settings_ack, 7),
        create_mock_write(&goaway, 8),
    ];
    let env = SessionEnv::new(&reads, &writes, &SpdySessionDependencies::default());

    env.run_until_idle();
    env.resume();
    env.run_until_idle();
    env.resume();
    env.run_until_idle();
    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// Empty ALPS data gives no ACCEPT_CH value. The histograms the case also reads are not ported.
#[test]
fn alps_empty() {
    let env = SessionEnv::new_with_alps(&[], &[], &SpdySessionDependencies::default(), b"");
    let session = env.session();
    assert_eq!(
        b"",
        session
            .get()
            .unwrap()
            .get_accept_ch_via_alps(&scheme_host_port("https://www.example.org"))
            .as_slice()
    );
}

fn scheme_host_port(url: &str) -> crate::base::scheme_host_port::SchemeHostPort {
    crate::base::scheme_host_port::SchemeHostPort::from_url(
        &Url::parse(url, None).expect("an address"),
    )
}

/// A SETTINGS frame in the ALPS data applies as the peer's SETTINGS would. The histograms it also reads are not
/// ported.
#[test]
fn alps_settings() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut settings = SettingsMap::new();
    settings.insert(SETTINGS_HEADER_TABLE_SIZE, 12345);
    let settings_frame = spdy_util.construct_spdy_settings(&settings);

    let env = SessionEnv::new_with_alps(
        &[],
        &[],
        &SpdySessionDependencies::default(),
        settings_frame.data(),
    );
    let session = env.session();

    assert_eq!(
        12345,
        session.get().unwrap().header_encoder_table_size_for_test()
    );
}

/// An ACCEPT_CH frame in the ALPS data gives its origin's value, and no other origin's. The histograms the case
/// also reads are not ported.
#[test]
fn alps_accept_ch() {
    let alps_data = crate::test::ct_test_util::hex_decode(concat!(
        "00001e",                   // length
        "89",                       // type ACCEPT_CH
        "00",                       // flags
        "00000000",                 // stream ID
        "0017",                     // origin length
        "68747470733a2f2f7777772e", //
        "6578616d706c652e636f6d",   // origin "https://www.example.com"
        "0003",                     // value length
        "666f6f",                   // value "foo"
    ));
    let env = SessionEnv::new_with_alps(&[], &[], &SpdySessionDependencies::default(), &alps_data);
    let session = env.session();
    let session = session.get().unwrap();

    assert_eq!(
        b"foo",
        session
            .get_accept_ch_via_alps(&scheme_host_port("https://www.example.com"))
            .as_slice()
    );
    assert_eq!(
        b"",
        session
            .get_accept_ch_via_alps(&scheme_host_port("https://www.example.org"))
            .as_slice()
    );
}

/// An ACCEPT_CH entry whose origin is not a SchemeHostPort's serialization is skipped, and the session stays
/// available. The histograms the case also reads are not ported; this port reads that no origin got the value.
#[test]
fn alps_accept_ch_invalid_origin() {
    // "www.example.com" has no scheme, so it is not an origin.
    let alps_data = crate::test::ct_test_util::hex_decode(concat!(
        "000017",                           // length
        "89",                               // type ACCEPT_CH
        "00",                               // flags
        "00000000",                         // stream ID
        "0010",                             // origin length
        "2f7777772e6578616d706c652e636f6d", // origin "www.example.com"
        "0003",                             // value length
        "666f6f",                           // value "foo"
    ));
    let env = SessionEnv::new_with_alps(&[], &[], &SpdySessionDependencies::default(), &alps_data);
    let session = env.session();
    let session = session.get().unwrap();

    // The invalid origin does not fail the connection.
    assert!(session.is_available());
    assert_eq!(
        b"",
        session
            .get_accept_ch_via_alps(&scheme_host_port("https://www.example.com"))
            .as_slice()
    );
}

// Not ported yet: ConfirmHandshakeAfterClose, whose socket's ConfirmHandshake completes later: StreamSocket's
// ConfirmHandshake completes at once, and the session asserts so where it calls it.
