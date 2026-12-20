//! Chromium net/spdy/spdy_session_unittest.cc at 155.0.8059.84. The cases below are ported, in the file's order;
//! the rest land with member 8's piece 7 (docs/net-stack-design.md step 6). HasSpdySession(pool, key) reads the
//! test pool's available sessions, which hold the one session a test makes. Each test runs on mock time, so
//! SpdySessionTest's real-time cases see a delayed task run when the loop waits for it, as a real loop would.
//!
//! Not ported, with the reason:
//! - NetworkChangeWithActiveStreams: SpdySessionPool::OnIPAddressChanged, the pool's, which lands with the zone's
//!   pool.
//! - Initialize, NetLogOnSessionGoaway, NetLogOnSessionEOF: they read only the NetLog.
//! - HeadersCompressionHistograms: it reads only a histogram.
//! - MapFramerErrorToProtocolError.MapsValues and MapRstStreamStatusToProtocolError.MapsValues, whose functions
//!   feed only a histogram.

use super::spdy_session::*;
use super::spdy_stream::{SpdySendStatus, SpdyStream, SpdyStreamType};
use super::spdy_test_util_common::*;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::time::{TimeDelta, TimeTicks};
use crate::base::weak_ptr::WeakPtr;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_protocol::{
    SETTINGS_MAX_CONCURRENT_STREAMS, SettingsMap, SpdyErrorCode,
};
use crate::socket::socket_test_util::{IoMode, MockRead};
use crate::url::gurl::Gurl;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const MEDIUM: RequestPriority = RequestPriority::Medium;
const LOWEST: RequestPriority = RequestPriority::Lowest;
const HIGHEST: RequestPriority = RequestPriority::Highest;

/// TheNearFuture: base::TimeTicks::Now plus the test's g_time_delta.
fn the_near_future(g_time_delta: &Rc<Cell<TimeDelta>>) -> Rc<dyn Fn(TimeTicks) -> TimeTicks> {
    let g_time_delta = g_time_delta.clone();
    Rc::new(move |now| now + g_time_delta.get())
}

/// Two streams' GET requests, sent; the GOAWAY cases' common start.
fn send_two_gets(
    env: &SessionEnv,
    session: &WeakPtr<SpdySession>,
    test_url: &Gurl,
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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    assert_eq!(UPLOAD_DATA, delegate.take_received_data());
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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
        env.runner().post_task(Box::new(move || quit.set(true)));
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
    let test_url = Gurl::new(DEFAULT_URL);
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
    assert_eq!(UPLOAD_DATA, delegate1.take_received_data());
    assert_eq!(OK, delegate2.wait_for_close(&env));
    assert_eq!(UPLOAD_DATA, delegate2.take_received_data());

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
    let test_url = Gurl::new(DEFAULT_URL);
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
    assert_eq!("hello!", delegate.take_received_data());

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
    let test_url = Gurl::new(DEFAULT_URL);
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
    let test_url = Gurl::new(DEFAULT_URL);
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
    let test_url = Gurl::new(DEFAULT_URL);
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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);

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
    let test_url = Gurl::new(DEFAULT_URL);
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
