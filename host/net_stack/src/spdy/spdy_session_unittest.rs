//! Chromium net/spdy/spdy_session_unittest.cc at 155.0.8059.84. The cases below are ported; the rest land with
//! member 8's pieces 6 and 7 (docs/net-stack-design.md step 6). HasSpdySession(pool, key) reads the test pool's
//! available sessions, which hold the one session a test makes.
//!
//! Not ported: MapFramerErrorToProtocolError.MapsValues and MapRstStreamStatusToProtocolError.MapsValues, whose
//! functions feed only a histogram.

use super::spdy_session::*;
use super::spdy_stream::{SpdySendStatus, SpdyStreamType};
use super::spdy_test_util_common::*;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::time::TimeDelta;
use crate::quiche::http2::core::http2_frame_decoder_adapter::SpdyFramerError;
use crate::quiche::http2::core::spdy_protocol::{
    SETTINGS_MAX_CONCURRENT_STREAMS, SettingsMap, SpdyErrorCode,
};
use crate::socket::socket_test_util::{IoMode, MockRead};
use crate::url::gurl::Gurl;
use std::cell::Cell;
use std::rc::Rc;

const MEDIUM: RequestPriority = RequestPriority::Medium;

#[test]
fn initial_read_error() {
    let reads = [MockRead::result(IoMode::Async, ERR_CONNECTION_CLOSED, 0)];
    let env = SessionEnv::new(&reads, &[], &SpdySessionDependencies::default());
    let session = env.session();

    assert!(session.get().is_some());
    env.run_until_idle();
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

    let spdy_stream1 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate1 = StreamDelegateDoNothing::new(&spdy_stream1);
    set_delegate(&spdy_stream1, &delegate1);

    let spdy_stream2 =
        create_stream_synchronously(SpdyStreamType::RequestResponse, &session, &test_url, MEDIUM);
    let delegate2 = StreamDelegateDoNothing::new(&spdy_stream2);
    set_delegate(&spdy_stream2, &delegate2);

    let headers = SpdyTestUtil::construct_get_header_block(DEFAULT_URL);
    let headers2 = headers.clone();

    spdy_stream1
        .get()
        .unwrap()
        .send_request_headers(headers, SpdySendStatus::NoMoreDataToSend);
    spdy_stream2
        .get()
        .unwrap()
        .send_request_headers(headers2, SpdySendStatus::NoMoreDataToSend);

    env.run_until_idle();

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

/// SpdySessionTestWithMockTime.ClientPing. StreamDelegateSendImmediate with no data is StreamDelegateDoNothing;
/// the NetworkQualityEstimator's ping count is not ported.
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
    let delegate = StreamDelegateDoNothing::new(&spdy_stream1);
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

    assert_eq!(Some(ERR_CONNECTION_CLOSED), delegate.closed_status());

    assert!(!env.pool.has_spdy_session(&session));
    assert!(session.get().is_none());
    assert!(spdy_stream1.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A SETTINGS frame raising SETTINGS_MAX_CONCURRENT_STREAMS completes a request waiting at the limit, and is
/// acknowledged.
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

    // StreamReleaserCallback: the completed request's stream is released and cancelled.
    let request = SpdyStreamRequest::new();
    let result = Rc::new(Cell::new(None));
    let releaser = {
        let request = Rc::downgrade(&request);
        let result = result.clone();
        Box::new(move |rv: NetError| {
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
    };
    assert_eq!(
        ERR_IO_PENDING,
        request.start_request(
            SpdyStreamType::Bidirectional,
            &session,
            &test_url,
            false,
            MEDIUM,
            releaser,
            false,
            TimeDelta::default(),
        )
    );

    env.run_until_idle();
    assert_eq!(Some(OK), result.get());

    env.resume();
    env.run_until_idle();
    assert!(session.get().is_none());

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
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
