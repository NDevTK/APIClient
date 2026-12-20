//! Chromium net/spdy/spdy_stream_unittest.cc at 155.0.8059.84, every case in the file's order; a case not ported
//! is named where it would be, with the reason. SpdyStreamTest's TearDown runs the loop once the case's socket
//! data is gone, when the socket's operations fail; here the environment's drop closes the session as the pool's
//! destructor does, without running the loop.

use super::spdy_session::{DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES, MAX_SPDY_FRAME_CHUNK_SIZE};
use super::spdy_stream::{SpdySendStatus, SpdyStream, SpdyStreamType};
use super::spdy_test_util_common::*;
use crate::base::net_errors::*;
use crate::base::request_priority::RequestPriority;
use crate::base::time::TimeDelta;
use crate::base::weak_ptr::WeakPtr;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_protocol::{
    DATA_FRAME_MINIMUM_SIZE, HTTP2_AUTHORITY_HEADER, HTTP2_METHOD_HEADER, HTTP2_PATH_HEADER,
    HTTP2_SCHEME_HEADER, HTTP2_STATUS_HEADER, SpdyErrorCode, SpdySerializedFrame,
};
use crate::socket::socket_test_util::{IoMode, MockRead, MockWrite};
use crate::url::gurl::Gurl;
use std::cell::RefCell;

const LOWEST: RequestPriority = RequestPriority::Lowest;

/// kPostBody with its size, std::size of the literal, so its NUL is sent.
const POST_BODY: &[u8] = b"\0hello!\xff\0";

/// SpdyStreamTest's Add{Read,Write}*: the socket's events, numbered in the order they are added.
#[derive(Default)]
struct SocketScript {
    writes: Vec<MockWrite>,
    reads: Vec<MockRead>,
    offset: usize,
}

impl SocketScript {
    fn next(&mut self) -> usize {
        self.offset += 1;
        self.offset - 1
    }

    fn add_read(&mut self, frame: &SpdySerializedFrame) {
        let seq = self.next();
        self.reads.push(create_mock_read(frame, seq));
    }

    fn add_write(&mut self, frame: &SpdySerializedFrame) {
        let seq = self.next();
        self.writes.push(create_mock_write(frame, seq));
    }

    fn add_read_eof(&mut self) {
        let seq = self.next();
        self.reads.push(MockRead::result(IoMode::Async, 0, seq));
    }

    fn add_read_pause(&mut self) {
        let seq = self.next();
        self.reads
            .push(MockRead::result(IoMode::Async, ERR_IO_PENDING, seq));
    }

    /// CreateDefaultSpdySession over the events added.
    fn create_default_spdy_session(&self) -> SessionEnv {
        SessionEnv::new(
            &self.reads,
            &self.writes,
            &SpdySessionDependencies::default(),
        )
    }
}

/// The stream a case makes, after checking it exists and has the default URL.
fn create_stream(
    env: &SessionEnv,
    stream_type: SpdyStreamType,
    detect_broken_connection: bool,
    heartbeat_interval: TimeDelta,
) -> WeakPtr<SpdyStream> {
    let url = Gurl::new(DEFAULT_URL);
    let stream = create_stream_synchronously_detecting(
        stream_type,
        &env.session(),
        &url,
        LOWEST,
        detect_broken_connection,
        heartbeat_interval,
    );
    assert!(stream.get().is_some());
    assert_eq!(DEFAULT_URL, stream.get().unwrap().url().spec());
    stream
}

fn send_post_headers(stream: &WeakPtr<SpdyStream>) {
    assert_eq!(
        ERR_IO_PENDING,
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_post_header_block(DEFAULT_URL, POST_BODY.len() as i64),
            SpdySendStatus::MoreDataToSend,
        )
    );
}

fn send_get_headers(stream: &WeakPtr<SpdyStream>) {
    assert_eq!(
        ERR_IO_PENDING,
        stream.get().unwrap().send_request_headers(
            SpdyTestUtil::construct_get_header_block(DEFAULT_URL),
            SpdySendStatus::NoMoreDataToSend,
        )
    );
}

#[test]
fn send_data_after_open() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    script.add_read(&resp);
    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_write(&msg);
    let echo = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&echo);
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateSendImmediate::new(&stream, POST_BODY);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!(
        "200",
        delegate.get_response_header_value(HTTP2_STATUS_HEADER)
    );
    assert_eq!(POST_BODY, delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

#[test]
fn broken_connection_detection_successful_request() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    script.add_read(&resp);
    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_write(&msg);
    let echo = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&echo);
    script.add_read_pause();
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let session = env.session();
    let live = || session.get().unwrap();

    assert!(!live().is_broken_connection_detection_enabled());
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        true,
        TimeDelta::from_seconds(10),
    );
    assert!(live().is_broken_connection_detection_enabled());
    let delegate = StreamDelegateSendImmediate::new(&stream, POST_BODY);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    env.run_until_idle();
    assert!(live().is_broken_connection_detection_enabled());

    env.resume();
    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));
    assert!(!live().is_broken_connection_detection_enabled());
}

/// StreamDelegateWithTrailers: StreamDelegateWithBody that keeps the trailers it receives.
struct WithTrailers {
    with_body: WithBody,
    trailers: RefCell<HttpHeaderBlock>,
}

impl StreamDelegateKind for WithTrailers {
    fn on_headers_sent(delegate: &StreamDelegateBase<Self>) {
        delegate.kind().with_body.on_headers_sent(delegate);
    }

    fn on_trailers(delegate: &StreamDelegateBase<Self>, trailers: &HttpHeaderBlock) {
        delegate.kind().trailers.replace(trailers.clone());
    }
}

/// Trailers after the response's DATA reach the delegate (crbug.com/481033).
#[test]
fn trailers() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);
    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, true);
    script.add_write(&msg);
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    script.add_read(&resp);
    let echo = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&echo);
    let mut late_headers = HttpHeaderBlock::new();
    late_headers.insert((b"foo", b"bar"));
    let trailers = spdy_util.construct_spdy_response_headers(1, late_headers, false);
    script.add_read(&trailers);
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::RequestResponse,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateBase::with_kind(
        &stream,
        WithTrailers {
            with_body: WithBody::new(POST_BODY),
            trailers: RefCell::new(HttpHeaderBlock::new()),
        },
    );
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!(
        "200",
        delegate.get_response_header_value(HTTP2_STATUS_HEADER)
    );
    let received_trailers = delegate.kind().trailers.borrow();
    assert_eq!(
        b"bar".as_slice(),
        received_trailers.find(b"foo").expect("the trailer").1
    );
    assert_eq!(POST_BODY, delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

/// The NetLog half, which checks the stream's HTTP2_STREAM_ERROR entry, is not ported.
#[test]
fn stream_error() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    script.add_read(&resp);
    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_write(&msg);
    let echo = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&echo);
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateSendImmediate::new(&stream, POST_BODY);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert_eq!(1, delegate.stream_id());

    assert!(delegate.send_headers_completed());
    assert_eq!(
        "200",
        delegate.get_response_header_value(HTTP2_STATUS_HEADER)
    );
    assert_eq!(POST_BODY, delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

/// A large body is split into frame-sized chunks on a request/response (HTTP-like) stream.
#[test]
fn send_large_data_after_open_request_response() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);

    let chunk_data = vec![b'x'; MAX_SPDY_FRAME_CHUNK_SIZE as usize];
    let chunk = spdy_util.construct_spdy_data_frame_with(1, &chunk_data, false);
    script.add_write(&chunk);
    script.add_write(&chunk);

    let last_chunk = spdy_util.construct_spdy_data_frame_with(1, &chunk_data, true);
    script.add_write(&last_chunk);

    let resp = spdy_util.construct_spdy_post_reply(&[]);
    script.add_read(&resp);
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::RequestResponse,
        false,
        TimeDelta::default(),
    );

    let body_data = vec![b'x'; 3 * MAX_SPDY_FRAME_CHUNK_SIZE as usize];
    let delegate = StreamDelegateWithBody::new(&stream, &body_data);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!(
        "200",
        delegate.get_response_header_value(HTTP2_STATUS_HEADER)
    );
    assert_eq!(b"".as_slice(), delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

/// A large body is split into frame-sized chunks on a bidirectional (not HTTP-like) stream.
#[test]
fn send_large_data_after_open_bidirectional() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);

    let resp = spdy_util.construct_spdy_post_reply(&[]);
    script.add_read(&resp);

    let chunk_data = vec![b'x'; MAX_SPDY_FRAME_CHUNK_SIZE as usize];
    let chunk = spdy_util.construct_spdy_data_frame_with(1, &chunk_data, false);
    script.add_write(&chunk);
    script.add_write(&chunk);
    script.add_write(&chunk);

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let body_data = vec![b'x'; 3 * MAX_SPDY_FRAME_CHUNK_SIZE as usize];
    let delegate = StreamDelegateSendImmediate::new(&stream, &body_data);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!(
        "200",
        delegate.get_response_header_value(HTTP2_STATUS_HEADER)
    );
    assert_eq!(b"".as_slice(), delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

/// A GET whose response is one HEADERS frame `reply` that resets the stream with PROTOCOL_ERROR; the reply is
/// followed by `more_reads`, read before the reset is written.
fn run_protocol_error_reply_test(
    spdy_util: &mut SpdyTestUtil,
    reply: &SpdySerializedFrame,
    more_reads: &[&SpdySerializedFrame],
) {
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    script.add_write(&req);
    script.add_read(reply);
    for frame in more_reads {
        script.add_read(frame);
    }
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_PROTOCOL_ERROR);
    script.add_write(&rst);
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::RequestResponse,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateDoNothing::new(&stream);
    set_delegate(&stream, &delegate);

    send_get_headers(&stream);

    assert_eq!(ERR_HTTP2_PROTOCOL_ERROR, delegate.wait_for_close(&env));

    // Finish the network reads and writes.
    env.run_until_idle();

    assert!(env.all_write_data_consumed());
    assert!(env.all_read_data_consumed());
}

/// A header with upper-case ASCII is a protocol error.
#[test]
fn upper_case_headers() {
    let mut spdy_util = SpdyTestUtil::new();
    let extra_headers = ["X-UpperCase", "yes"];
    let reply = spdy_util.construct_spdy_get_reply(&extra_headers, 1);
    run_protocol_error_reply_test(&mut spdy_util, &reply, &[]);
}

/// Response headers without ":status" are a protocol error.
#[test]
fn headers_must_have_status() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut header_block_without_status = HttpHeaderBlock::new();
    header_block_without_status.insert((HTTP2_METHOD_HEADER, b"GET"));
    header_block_without_status.insert((HTTP2_AUTHORITY_HEADER, b"www.example.org"));
    header_block_without_status.insert((HTTP2_SCHEME_HEADER, b"https"));
    header_block_without_status.insert((HTTP2_PATH_HEADER, b"/"));
    let reply = spdy_util.construct_spdy_reply(1, header_block_without_status);
    run_protocol_error_reply_test(&mut spdy_util, &reply, &[]);
}

/// Trailers after trailers are a protocol error.
#[test]
fn trailers_must_not_follow_trailers() {
    let mut spdy_util = SpdyTestUtil::new();
    let reply = spdy_util.construct_spdy_get_reply(&[], 1);
    let body = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    let mut trailers_block = HttpHeaderBlock::new();
    trailers_block.insert((b"foo", b"bar"));
    let first_trailers =
        spdy_util.construct_spdy_response_headers(1, trailers_block.clone(), false);
    // The second trailers' block is the first's after it was moved from, which is empty.
    let second_trailers =
        spdy_util.construct_spdy_response_headers(1, HttpHeaderBlock::new(), true);
    run_protocol_error_reply_test(
        &mut spdy_util,
        &reply,
        &[&body, &first_trailers, &second_trailers],
    );
}

/// DATA after trailers is a protocol error.
#[test]
fn data_must_not_follow_trailers() {
    let mut spdy_util = SpdyTestUtil::new();
    let reply = spdy_util.construct_spdy_get_reply(&[], 1);
    let body = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    let mut trailers_block = HttpHeaderBlock::new();
    trailers_block.insert((b"foo", b"bar"));
    let trailers = spdy_util.construct_spdy_response_headers(1, trailers_block, false);
    run_protocol_error_reply_test(&mut spdy_util, &reply, &[&body, &trailers, &body]);
}

// Not ported yet: SpdyStreamTestWithMockClock's NonInformationalResponseStart, InformationalHeaders and EarlyHints,
// which read the delegate's LoadTimingInfo from SpdyStream::GetLoadTimingInfo, the stream's named residual; they
// land with it in piece 8.

#[test]
fn status_must_be_number() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut incorrect_headers = HttpHeaderBlock::new();
    incorrect_headers.insert((b":status", b"nan"));
    let reply = spdy_util.construct_spdy_response_headers(1, incorrect_headers, false);
    run_protocol_error_reply_test(&mut spdy_util, &reply, &[]);
}

#[test]
fn status_cannot_have_extra_text() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut headers_with_status_text = HttpHeaderBlock::new();
    headers_with_status_text.insert((b":status", b"200 Some random extra text describing status"));
    let reply = spdy_util.construct_spdy_response_headers(1, headers_with_status_text, false);
    run_protocol_error_reply_test(&mut spdy_util, &reply, &[]);
}

#[test]
fn status_must_be_present() {
    let mut spdy_util = SpdyTestUtil::new();
    let headers_without_status = HttpHeaderBlock::new();
    let reply = spdy_util.construct_spdy_response_headers(1, headers_without_status, false);
    let body = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, true);
    run_protocol_error_reply_test(&mut spdy_util, &reply, &[&body]);
}

/// IncreaseSendWindowSize with a delta that overflows an int32 resets the stream with FLOW_CONTROL_ERROR.
#[test]
fn increase_send_window_size_overflow() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);

    script.add_read_pause();

    // Sent on the overflowing IncreaseSendWindowSize below.
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_FLOW_CONTROL_ERROR);
    script.add_write(&rst);

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateSendImmediate::new(&stream, POST_BODY);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    env.run_until_paused();

    let old_send_window_size = stream.get().unwrap().send_window_size();
    assert!(old_send_window_size > 0);
    let delta_window_size = i32::MAX - old_send_window_size + 1;
    stream
        .get()
        .unwrap()
        .increase_send_window_size(delta_window_size);
    assert!(stream.get().is_none());

    env.resume();
    env.run_until_idle();

    assert_eq!(ERR_HTTP2_FLOW_CONTROL_ERROR, delegate.wait_for_close(&env));
}

/// StallStream: the stream's send window, taken down to 0.
fn stall_stream(stream: &WeakPtr<SpdyStream>) {
    let stream = stream.get().expect("the stream is alive");
    while stream.send_window_size() > 0 {
        stream.decrease_send_window_size(MAX_SPDY_FRAME_CHUNK_SIZE.min(stream.send_window_size()));
    }
}

fn increase_stream_send_window_size(stream: &WeakPtr<SpdyStream>, delta_window_size: i32) {
    let stream = stream.get().expect("the stream is alive");
    assert!(stream.send_stalled_by_flow_control());
    stream.increase_send_window_size(delta_window_size);
    assert!(!stream.send_stalled_by_flow_control());
}

/// AdjustStreamSendWindowSize: a negative adjustment is handled before the window opens.
fn adjust_stream_send_window_size(stream: &WeakPtr<SpdyStream>, delta_window_size: i32) {
    let stream = stream.get().expect("the stream is alive");
    assert!(stream.send_stalled_by_flow_control());
    assert!(stream.adjust_send_window_size(-delta_window_size));
    assert!(stream.send_stalled_by_flow_control());
    assert!(stream.adjust_send_window_size(delta_window_size));
    assert!(stream.send_stalled_by_flow_control());
    assert!(stream.adjust_send_window_size(delta_window_size));
    assert!(!stream.send_stalled_by_flow_control());
}

/// RunResumeAfterUnstallRequestResponseTest: a request/response (HTTP-like) stream resumes after a stall that
/// `unstall_function` ends.
fn run_resume_after_unstall_request_response_test(unstall_function: fn(&WeakPtr<SpdyStream>, i32)) {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);
    let body = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, true);
    script.add_write(&body);
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    script.add_read(&resp);
    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::RequestResponse,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateWithBody::new(&stream, POST_BODY);
    set_delegate(&stream, &delegate);

    assert!(!stream.get().unwrap().send_stalled_by_flow_control());

    send_post_headers(&stream);

    stall_stream(&stream);

    env.run_until_idle();

    assert!(stream.get().unwrap().send_stalled_by_flow_control());

    unstall_function(&stream, POST_BODY.len() as i32);

    assert!(!stream.get().unwrap().send_stalled_by_flow_control());

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!("200", delegate.get_response_header_value(":status"));
    assert_eq!(b"".as_slice(), delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

#[test]
fn resume_after_send_window_size_increase_request_response() {
    run_resume_after_unstall_request_response_test(increase_stream_send_window_size);
}

#[test]
fn resume_after_send_window_size_adjust_request_response() {
    run_resume_after_unstall_request_response_test(adjust_stream_send_window_size);
}

/// RunResumeAfterUnstallBidirectionalTest: a bidirectional (not HTTP-like) stream resumes after a stall that
/// `unstall_function` ends.
fn run_resume_after_unstall_bidirectional_test(unstall_function: fn(&WeakPtr<SpdyStream>, i32)) {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);

    script.add_read_pause();

    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    script.add_read(&resp);

    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_write(&msg);

    let echo = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&echo);

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateSendImmediate::new(&stream, POST_BODY);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    env.run_until_paused();

    assert!(!stream.get().unwrap().send_stalled_by_flow_control());

    stall_stream(&stream);

    env.resume();
    env.run_until_idle();

    assert!(stream.get().unwrap().send_stalled_by_flow_control());

    unstall_function(&stream, POST_BODY.len() as i32);

    assert!(!stream.get().unwrap().send_stalled_by_flow_control());

    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));

    assert!(delegate.send_headers_completed());
    assert_eq!("200", delegate.get_response_header_value(":status"));
    assert_eq!(POST_BODY, delegate.take_received_data());
    assert!(env.all_write_data_consumed());
}

#[test]
fn resume_after_send_window_size_increase_bidirectional() {
    run_resume_after_unstall_bidirectional_test(increase_stream_send_window_size);
}

#[test]
fn resume_after_send_window_size_adjust_bidirectional() {
    run_resume_after_unstall_bidirectional_test(adjust_stream_send_window_size);
}

/// The bytes the stream counts as received from the network: each frame's, its header included.
#[test]
fn received_bytes() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    script.add_write(&req);

    script.add_read_pause();

    let reply = spdy_util.construct_spdy_get_reply(&[], 1);
    script.add_read(&reply);

    script.add_read_pause();

    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&msg);

    script.add_read_pause();

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::RequestResponse,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateDoNothing::new(&stream);
    set_delegate(&stream, &delegate);

    send_get_headers(&stream);

    let reply_frame_len = reply.size() as u64;
    let data_header_len = DATA_FRAME_MINIMUM_SIZE as u64;
    let data_frame_len = data_header_len + POST_BODY.len() as u64;
    let response_len = reply_frame_len + data_frame_len;

    let raw_received_bytes = || stream.get().unwrap().raw_received_bytes();
    assert_eq!(0, raw_received_bytes());

    // The request.
    env.run_until_paused();
    assert_eq!(0, raw_received_bytes());

    // The reply.
    env.resume();
    env.run_until_paused();
    assert_eq!(reply_frame_len, raw_received_bytes());

    // The DATA.
    env.resume();
    env.run_until_paused();
    assert_eq!(response_len, raw_received_bytes());

    // The FIN.
    env.resume();
    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));
}

/// DATA on a stream the peer half-closed resets it with STREAM_CLOSED (crbug.com/810763).
#[test]
fn data_on_half_closed_remove_stream() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);

    let mut response_headers = HttpHeaderBlock::new();
    response_headers.insert((HTTP2_STATUS_HEADER, b"200"));
    let resp = spdy_util.construct_spdy_response_headers(1, response_headers, true);
    script.add_read(&resp);

    let data_frame = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, true);
    script.add_read(&data_frame);

    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_STREAM_CLOSED);
    script.add_write(&rst);

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateDoNothing::new(&stream);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    assert_eq!(ERR_HTTP2_STREAM_CLOSED, delegate.wait_for_close(&env));

    env.run_until_idle();

    assert!(env.all_read_data_consumed());
    assert!(env.all_write_data_consumed());
}

#[test]
fn delegate_is_informed_of_eof() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_post(DEFAULT_URL, 1, POST_BODY.len() as i64, LOWEST, &[]);
    script.add_write(&req);

    let mut response_headers = HttpHeaderBlock::new();
    response_headers.insert((HTTP2_STATUS_HEADER, b"200"));
    let resp = spdy_util.construct_spdy_response_headers(1, response_headers, true);
    script.add_read(&resp);

    let data_frame = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, true);
    script.add_read(&data_frame);

    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_STREAM_CLOSED);
    script.add_write(&rst);

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    let stream = create_stream(
        &env,
        SpdyStreamType::Bidirectional,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateDetectEof::new(&stream);
    set_delegate(&stream, &delegate);

    send_post_headers(&stream);

    env.run_until_idle();

    assert!(delegate.eof_detected());

    assert!(env.all_read_data_consumed());
    assert!(env.all_write_data_consumed());
}

/// SpdyStreamTestWithMockClock.FlowControlSlowReads: a small read sends a receive window update, taking the
/// unacknowledged bytes to zero, only once DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES has passed.
#[test]
fn flow_control_slow_reads() {
    let mut spdy_util = SpdyTestUtil::new();
    let mut script = SocketScript::default();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    script.add_write(&req);

    script.add_read_pause();

    let reply = spdy_util.construct_spdy_get_reply(&[], 1);
    script.add_read(&reply);

    script.add_read_pause();

    let msg = spdy_util.construct_spdy_data_frame_with(1, POST_BODY, false);
    script.add_read(&msg);

    script.add_read_pause();

    script.add_read_eof();

    let env = script.create_default_spdy_session();
    env.session()
        .get()
        .unwrap()
        .set_time_to_buffer_small_window_updates(DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES);

    let stream = create_stream(
        &env,
        SpdyStreamType::RequestResponse,
        false,
        TimeDelta::default(),
    );

    let delegate = StreamDelegateConsumeData::new(&stream);
    set_delegate(&stream, &delegate);

    let unacked_recv_window_bytes = || stream.get().unwrap().unacked_recv_window_bytes_for_test();
    assert_eq!(0, unacked_recv_window_bytes());

    send_get_headers(&stream);

    // The request.
    env.run_until_paused();

    // The reply.
    env.resume();
    env.run_until_paused();

    // Wait long enough that the read sends a window update, taking the unacknowledged bytes back to zero.
    env.advance_clock(DEFAULT_TIME_TO_BUFFER_SMALL_WINDOW_UPDATES);

    // The DATA.
    env.resume();
    env.run_until_paused();

    assert_eq!(0, unacked_recv_window_bytes());

    // The FIN.
    env.resume();
    assert_eq!(ERR_CONNECTION_CLOSED, delegate.wait_for_close(&env));
}
