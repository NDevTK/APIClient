//! Chromium net/spdy/spdy_http_stream_unittest.cc at 155.0.8059.84, every case in the file's order; a case not
//! ported is named where it would be, with the reason. A test's SpdyHttpStream is owned as Chrome's unique_ptr owns
//! it, so leaving the case destroys it before the fixture's TearDown runs. A chunked body's owner hands the stream
//! the completion of a read that waited for data, as the stream's bound callback receives it in Chrome. The load
//! timing checks leave out socket_log_id, a NetLog id the stack does not keep.

use std::cell::RefCell;
use std::ops::Deref;
use std::rc::{Rc, Weak};

use super::spdy_http_stream::SpdyHttpStream;
use super::spdy_session::{DEFAULT_INITIAL_WINDOW_SIZE, SpdySession};
use super::spdy_test_util_common::*;
use crate::base::chunked_upload_data_stream::ChunkedUploadDataStream;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::load_timing_info_test_util::*;
use crate::base::net_errors::*;
use crate::base::request_priority::{
    DEFAULT_PRIORITY, DEFAULT_PRIORITY_INCREMENTAL, RequestPriority,
};
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::upload_data_stream::{UploadDataStream, UploadDataStreamState};
use crate::from_here;
use crate::http::http_request_headers::HttpRequestHeaders;
use crate::http::http_request_info::HttpRequestInfo;
use crate::http::http_response_info::HttpResponseInfo;
use crate::http::http_stream::HttpStream;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_protocol::{HTTP2_METHOD_HEADER, SpdyErrorCode};
use crate::socket::socket_test_util::{IoMode, MockRead, MockWrite};
use crate::url::gurl::Gurl;

const LOWEST: RequestPriority = RequestPriority::Lowest;

/// TestLoadTimingReused: a stream that is not its connection's first has its socket reused and no connect times.
fn test_load_timing_reused(stream: &dyn HttpStream) {
    let mut load_timing_info = LoadTimingInfo::default();
    assert!(stream.get_load_timing_info(&mut load_timing_info));
    assert!(load_timing_info.socket_reused);
    expect_connect_timing_has_no_times(&load_timing_info.connect_timing);
    expect_load_timing_has_only_connection_times(&load_timing_info);
}

/// TestLoadTimingNotReused: a connection's first stream has the connect's times.
fn test_load_timing_not_reused(stream: &dyn HttpStream) {
    let mut load_timing_info = LoadTimingInfo::default();
    assert!(stream.get_load_timing_info(&mut load_timing_info));
    assert!(!load_timing_info.socket_reused);
    expect_connect_timing_has_times(
        &load_timing_info.connect_timing,
        CONNECT_TIMING_HAS_DNS_TIMES | CONNECT_TIMING_HAS_SSL_TIMES,
    );
    expect_load_timing_has_only_connection_times(&load_timing_info);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FailureMode {
    Sync,
    Async,
}

/// ReadErrorUploadDataStream: a chunked body whose every read fails, at once or from a posted task.
struct ReadErrorUploadDataStream {
    state: UploadDataStreamState,
    mode: FailureMode,
    runner: Rc<SingleThreadTaskRunner>,
    /// The body itself and the stream its owner hands a posted read's completion to.
    completion: Option<(
        Weak<RefCell<ReadErrorUploadDataStream>>,
        Weak<SpdyHttpStream>,
    )>,
}

impl ReadErrorUploadDataStream {
    fn new(mode: FailureMode, runner: &Rc<SingleThreadTaskRunner>) -> Self {
        Self {
            state: UploadDataStreamState::new(true, false, 0),
            mode,
            runner: runner.clone(),
            completion: None,
        }
    }
}

impl UploadDataStream for ReadErrorUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        &mut self.state
    }

    fn init_internal(&mut self) -> NetError {
        OK
    }

    /// ReadInternal: ERR_FAILED, or, for ASYNC, CompleteRead's OnReadCompleted(ERR_FAILED) from a task.
    fn read_internal(&mut self, _buf: &IoBuffer, _buf_len: usize) -> NetError {
        if self.mode == FailureMode::Sync {
            return ERR_FAILED;
        }
        let (body, stream) = self
            .completion
            .clone()
            .expect("an ASYNC body knows whom its owner hands completions to");
        self.runner.post_task(
            from_here!(),
            Box::new(move || {
                let Some(body) = body.upgrade() else { return };
                let completion = body.borrow_mut().on_read_completed(ERR_FAILED);
                if let (Some(rv), Some(stream)) = (completion, stream.upgrade()) {
                    stream.on_request_body_read_completed(rv);
                }
            }),
        );
        ERR_IO_PENDING
    }

    fn reset_internal(&mut self) {}
}

/// The case's SpdyHttpStream, owned as a std::unique_ptr owns it: dropping it deletes the stream.
struct OwnedHttpStream(Rc<SpdyHttpStream>);

impl Deref for OwnedHttpStream {
    type Target = SpdyHttpStream;
    fn deref(&self) -> &SpdyHttpStream {
        &self.0
    }
}

impl Drop for OwnedHttpStream {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.0.destroy();
        }
    }
}

/// SpdyHttpStreamTest: the session over the case's SequencedSocketData. Dropping it runs TearDown: the loop runs
/// until idle and the socket data is consumed, before the pool closes what is left.
struct SpdyHttpStreamTest {
    env: SessionEnv,
}

impl SpdyHttpStreamTest {
    /// InitSession.
    fn init_session(reads: &[MockRead], writes: &[MockWrite]) -> Self {
        Self::init_session_with(reads, writes, &SpdySessionDependencies::default())
    }

    fn init_session_with(
        reads: &[MockRead],
        writes: &[MockWrite],
        deps: &SpdySessionDependencies,
    ) -> Self {
        Self {
            env: SessionEnv::new(reads, writes, deps),
        }
    }

    fn session(&self) -> Rc<SpdySession> {
        self.env.session().get().expect("the session is alive")
    }

    /// HasSpdySession: the session is still in the pool and available.
    fn has_spdy_session(&self) -> bool {
        self.env.pool.has_spdy_session(&self.env.session())
    }

    fn new_stream(&self) -> OwnedHttpStream {
        OwnedHttpStream(SpdyHttpStream::new(&self.env.session()))
    }
}

impl Drop for SpdyHttpStreamTest {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.env.run_until_idle();
            assert!(self.env.all_read_data_consumed());
            assert!(self.env.all_write_data_consumed());
        }
    }
}

/// A request for `url` with `method` and `upload_data_stream`.
fn request(
    method: &str,
    url: &str,
    upload_data_stream: Option<Rc<RefCell<dyn UploadDataStream>>>,
) -> Rc<HttpRequestInfo> {
    Rc::new(HttpRequestInfo {
        url: Gurl::new(url),
        method: method.as_bytes().to_vec(),
        upload_data_stream,
        priority_incremental: DEFAULT_PRIORITY_INCREMENTAL,
    })
}

fn get_request() -> Rc<HttpRequestInfo> {
    request("GET", DEFAULT_URL, None)
}

/// The caller's HttpResponseInfo, which the stream fills.
fn response() -> Rc<RefCell<HttpResponseInfo>> {
    Rc::new(RefCell::new(HttpResponseInfo::default()))
}

/// The CompletionOnceCallback() a case passes where the operation completes at once.
fn no_callback() -> CompletionOnceCallback {
    Box::new(|_| panic!("the operation completed at once"))
}

/// A chunked body of no data yet, initialized.
fn chunked_upload_stream() -> Rc<RefCell<ChunkedUploadDataStream>> {
    let upload_stream = Rc::new(RefCell::new(ChunkedUploadDataStream::new(0, false)));
    assert_eq!(OK, upload_stream.borrow_mut().init());
    upload_stream
}

/// ChunkedUploadDataStream::AppendData, by the body's owner, who hands a read that waited for this data its
/// completion.
fn append_data(
    upload_stream: &Rc<RefCell<ChunkedUploadDataStream>>,
    http_stream: &SpdyHttpStream,
    data: &[u8],
    is_done: bool,
) {
    let completion = upload_stream.borrow_mut().append_data(data, is_done);
    if let Some(rv) = completion {
        http_stream.on_request_body_read_completed(rv);
    }
}

fn read_body(
    http_stream: &SpdyHttpStream,
    len: usize,
    callback: &TestCompletionCallback,
) -> (NetError, Vec<u8>) {
    let buf = IoBuffer::new(len);
    let rv = http_stream.read_response_body(&buf, len, callback.callback());
    let data = buf.span()[..rv.max(0) as usize].to_vec();
    (rv, data)
}

fn response_code(response: &Rc<RefCell<HttpResponseInfo>>) -> i32 {
    response
        .borrow()
        .headers
        .as_ref()
        .expect("the response has headers")
        .response_code()
}

#[test]
fn send_request() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    let writes = [create_mock_write(&req, 0)];
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let reads = [
        create_mock_read(&resp, 1),
        MockRead::result(IoMode::Synchronous, 0, 2),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    // Load timing asked for this early answers false.
    let mut load_timing_info = LoadTimingInfo::default();
    assert!(!http_stream.get_load_timing_info(&mut load_timing_info));

    http_stream.register_request(get_request());
    assert_eq!(
        OK,
        http_stream.initialize_stream(true, DEFAULT_PRIORITY, no_callback())
    );
    assert!(!http_stream.get_load_timing_info(&mut load_timing_info));

    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());
    assert!(!http_stream.get_load_timing_info(&mut load_timing_info));

    callback.wait_for_result(&test.env);

    // Once the stream has an id, it has load timing.
    test_load_timing_not_reused(&*http_stream.0);

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());

    test_load_timing_not_reused(&*http_stream.0);
    http_stream.close(true);
    // A closed stream still answers its load timing.
    test_load_timing_not_reused(&*http_stream.0);

    assert_eq!(req.size() as u64, http_stream.get_total_sent_bytes());
    assert_eq!(resp.size() as u64, http_stream.get_total_received_bytes());
}

// Not ported: PopulateLoadTimingInternalInfo_ResolutionDetails and
// PopulateLoadTimingInternalInfo_ResolutionDetails_ExistingSession, which read LoadTimingInternalInfo, Chrome's
// internal measurements, which the stack does not port (http/http_stream.rs).

/// The stream reads no request once the response headers are in, so the request's owner may let it go first.
#[test]
fn request_info_destroyed_before_read() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_spdy_get(1, LOWEST);
    let writes = [create_mock_write(&req, 0)];
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let body = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let reads = [
        create_mock_read(&resp, 1),
        create_mock_read(&body, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let request = get_request();
    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();

    http_stream.register_request(request.clone());
    assert_eq!(
        OK,
        http_stream.initialize_stream(true, DEFAULT_PRIORITY, no_callback())
    );
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    assert!(callback.wait_for_result(&test.env) >= 0);

    test_load_timing_not_reused(&*http_stream.0);
    let mut load_timing_info = LoadTimingInfo::default();
    assert!(http_stream.get_load_timing_info(&mut load_timing_info));

    // Perform all async reads.
    test.env.run_until_idle();

    // The request goes before the body is read: the stream no longer holds it.
    assert_eq!(1, Rc::strong_count(&request));
    drop(request);

    // Read the stream to its end.
    assert_eq!(0, read_body(&http_stream, 1, &callback).0);

    test_load_timing_not_reused(&*http_stream.0);

    assert_eq!(req.size() as u64, http_stream.get_total_sent_bytes());
    assert_eq!(
        (resp.size() + body.size()) as u64,
        http_stream.get_total_received_bytes()
    );
}

#[test]
fn load_timing_two_requests() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req1 = spdy_util.construct_spdy_get(1, LOWEST);
    let req2 = spdy_util.construct_spdy_get(3, LOWEST);
    let writes = [create_mock_write(&req1, 0), create_mock_write(&req2, 1)];
    let resp1 = spdy_util.construct_spdy_get_reply(&[], 1);
    let body1 = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let resp2 = spdy_util.construct_spdy_get_reply(&[], 3);
    let body2 = spdy_util.construct_spdy_data_frame_with(3, b"", true);
    let reads = [
        create_mock_read(&resp1, 2),
        create_mock_read(&body1, 3),
        create_mock_read(&resp2, 4),
        create_mock_read(&body2, 5),
        MockRead::result(IoMode::Async, 0, 6),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let callback1 = TestCompletionCallback::new();
    let response1 = response();
    let headers1 = HttpRequestHeaders::new();
    let http_stream1 = test.new_stream();

    let callback2 = TestCompletionCallback::new();
    let response2 = response();
    let headers2 = HttpRequestHeaders::new();
    let http_stream2 = test.new_stream();

    // The first write.
    http_stream1.register_request(get_request());
    assert_eq!(
        OK,
        http_stream1.initialize_stream(true, DEFAULT_PRIORITY, no_callback())
    );
    assert_eq!(
        ERR_IO_PENDING,
        http_stream1.send_request(&headers1, response1.clone(), callback1.callback())
    );
    assert!(test.has_spdy_session());

    assert!(callback1.wait_for_result(&test.env) >= 0);

    test_load_timing_not_reused(&*http_stream1.0);
    let mut load_timing_info1 = LoadTimingInfo::default();
    let mut load_timing_info2 = LoadTimingInfo::default();
    assert!(http_stream1.get_load_timing_info(&mut load_timing_info1));
    assert!(!http_stream2.get_load_timing_info(&mut load_timing_info2));

    // The second write.
    http_stream2.register_request(get_request());
    assert_eq!(
        OK,
        http_stream2.initialize_stream(true, DEFAULT_PRIORITY, no_callback())
    );
    assert_eq!(
        ERR_IO_PENDING,
        http_stream2.send_request(&headers2, response2.clone(), callback2.callback())
    );
    assert!(test.has_spdy_session());

    assert!(callback2.wait_for_result(&test.env) >= 0);

    // Perform all async reads.
    test.env.run_until_idle();

    test_load_timing_reused(&*http_stream2.0);
    assert!(http_stream2.get_load_timing_info(&mut load_timing_info2));

    // Read stream 1 to its end; both streams still answer their load timing.
    assert_eq!(0, read_body(&http_stream1, 1, &callback1).0);

    test_load_timing_not_reused(&*http_stream1.0);

    assert_eq!(req1.size() as u64, http_stream1.get_total_sent_bytes());
    assert_eq!(
        (resp1.size() + body1.size()) as u64,
        http_stream1.get_total_received_bytes()
    );

    // Stream 2 still has its body queued.
    test_load_timing_reused(&*http_stream2.0);

    assert_eq!(req2.size() as u64, http_stream2.get_total_sent_bytes());
    assert_eq!(
        (resp2.size() + body2.size()) as u64,
        http_stream2.get_total_received_bytes()
    );
}

#[test]
fn send_chunked_post() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let body = spdy_util.construct_spdy_data_frame(1, true);
    let writes = [create_mock_write(&req, 0), create_mock_write(&body, 1)];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let reads = [
        create_mock_read(&resp, 2),
        create_mock_read_mode(&body, 3, IoMode::Synchronous),
        MockRead::result(IoMode::Synchronous, 0, 4),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = Rc::new(RefCell::new(ChunkedUploadDataStream::new(0, false)));
    let (first_chunk, second_chunk) = UPLOAD_DATA.as_bytes().split_at(UPLOAD_DATA_SIZE / 2);
    assert_eq!(
        None,
        upload_stream.borrow_mut().append_data(first_chunk, false)
    );
    assert_eq!(
        None,
        upload_stream.borrow_mut().append_data(second_chunk, true)
    );
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(OK, upload_stream.borrow_mut().init());

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    assert_eq!(OK, callback.wait_for_result(&test.env));

    assert_eq!(
        (req.size() + body.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(
        (resp.size() + body.size()) as u64,
        http_stream.get_total_received_bytes()
    );

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());
}

/// The request callback runs for a chunked body whose only chunk is empty.
#[test]
fn send_chunked_post_last_empty() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let chunk = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let writes = [create_mock_write(&req, 0), create_mock_write(&chunk, 1)];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let reads = [
        create_mock_read(&resp, 2),
        create_mock_read_mode(&chunk, 3, IoMode::Synchronous),
        MockRead::result(IoMode::Synchronous, 0, 4),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = Rc::new(RefCell::new(ChunkedUploadDataStream::new(0, false)));
    assert_eq!(None, upload_stream.borrow_mut().append_data(b"", true));
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(OK, upload_stream.borrow_mut().init());

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    assert_eq!(OK, callback.wait_for_result(&test.env));

    assert_eq!(
        (req.size() + chunk.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(
        (resp.size() + chunk.size()) as u64,
        http_stream.get_total_received_bytes()
    );

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());
}

#[test]
fn connection_closed_during_chunked_post() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let body = spdy_util.construct_spdy_data_frame(1, false);
    let writes = [create_mock_write(&req, 0), create_mock_write(&body, 1)];
    // The server hangs up early.
    let reads = [MockRead::result(IoMode::Async, ERR_CONNECTION_CLOSED, 2)];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = Rc::new(RefCell::new(ChunkedUploadDataStream::new(0, false)));
    // The first chunk.
    assert_eq!(
        None,
        upload_stream
            .borrow_mut()
            .append_data(UPLOAD_DATA.as_bytes(), false)
    );
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(OK, upload_stream.borrow_mut().init());

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    assert_eq!(ERR_CONNECTION_CLOSED, callback.wait_for_result(&test.env));

    assert_eq!(
        (req.size() + body.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(0, http_stream.get_total_received_bytes());

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());

    // A second chunk now completes no read: the stream's close reset the body.
    append_data(&upload_stream, &http_stream, UPLOAD_DATA.as_bytes(), true);
    test.env.run_until_idle();

    // The bytes sent and received are unchanged.
    assert_eq!(
        (req.size() + body.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(0, http_stream.get_total_received_bytes());
}

/// The stream's state machine is not confused by a chunk that arrives while a write is pending.
#[test]
fn delayed_send_chunked_post() {
    const UPLOAD_DATA_1: &[u8] = b"12345678";
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let chunk1 = spdy_util.construct_spdy_data_frame(1, false);
    let chunk2 = spdy_util.construct_spdy_data_frame_with(1, UPLOAD_DATA_1, false);
    let chunk3 = spdy_util.construct_spdy_data_frame(1, true);
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&chunk1, 1),
        create_mock_write(&chunk2, 2),
        create_mock_write(&chunk3, 3),
    ];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let reads = [
        create_mock_read(&resp, 4),
        create_mock_read(&chunk1, 5),
        create_mock_read(&chunk2, 6),
        create_mock_read(&chunk3, 7),
        MockRead::result(IoMode::Async, 0, 8),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = chunked_upload_stream();
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(
        None,
        upload_stream
            .borrow_mut()
            .append_data(UPLOAD_DATA.as_bytes(), false)
    );

    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    let callback = TestCompletionCallback::new();
    let headers = HttpRequestHeaders::new();
    let response = response();
    // The request's headers are written asynchronously.
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    // The headers' and the first chunk's writes complete.
    test.env.run_until_idle();
    assert!(!callback.have_result());

    // The last two chunks, which queue two more writes.
    append_data(&upload_stream, &http_stream, UPLOAD_DATA_1, false);
    append_data(&upload_stream, &http_stream, UPLOAD_DATA.as_bytes(), true);

    // Every chunk is written and every read done.
    test.env.run_until_idle();
    assert!(callback.have_result());
    assert_eq!(OK, callback.wait_for_result(&test.env));

    assert_eq!(
        (req.size() + chunk1.size() + chunk2.size() + chunk3.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(
        (resp.size() + chunk1.size() + chunk2.size() + chunk3.size()) as u64,
        http_stream.get_total_received_bytes()
    );

    // The response headers.
    assert_eq!(OK, http_stream.read_response_headers(callback.callback()));

    // Each chunk's echo.
    assert_eq!(
        (
            UPLOAD_DATA_SIZE as NetError,
            UPLOAD_DATA.as_bytes().to_vec()
        ),
        read_body(&http_stream, UPLOAD_DATA_SIZE, &callback)
    );
    assert_eq!(
        (UPLOAD_DATA_1.len() as NetError, UPLOAD_DATA_1.to_vec()),
        read_body(&http_stream, UPLOAD_DATA_1.len(), &callback)
    );
    assert_eq!(
        (
            UPLOAD_DATA_SIZE as NetError,
            UPLOAD_DATA.as_bytes().to_vec()
        ),
        read_body(&http_stream, UPLOAD_DATA_SIZE, &callback)
    );

    assert_eq!(200, response_code(&response));
}

/// The stream's state machine sends a final empty DATA frame for a chunked body.
#[test]
fn delayed_send_chunked_post_with_empty_final_data_frame() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let chunk1 = spdy_util.construct_spdy_data_frame(1, false);
    let chunk2 = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&chunk1, 1),
        create_mock_write(&chunk2, 2),
    ];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let reads = [
        create_mock_read(&resp, 3),
        create_mock_read(&chunk1, 4),
        create_mock_read(&chunk2, 5),
        MockRead::result(IoMode::Async, 0, 6),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = chunked_upload_stream();
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(
        None,
        upload_stream
            .borrow_mut()
            .append_data(UPLOAD_DATA.as_bytes(), false)
    );

    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    let callback = TestCompletionCallback::new();
    let headers = HttpRequestHeaders::new();
    let response = response();
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    // The headers' and the first chunk's writes complete.
    test.env.run_until_idle();
    assert!(!callback.have_result());

    assert_eq!(
        (req.size() + chunk1.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(0, http_stream.get_total_received_bytes());

    // An empty DATA frame with END_STREAM ends the body.
    append_data(&upload_stream, &http_stream, b"", true);

    // The final frame is written, and every read done.
    test.env.run_until_idle();
    assert!(callback.have_result());
    assert_eq!(OK, callback.wait_for_result(&test.env));

    assert_eq!(OK, http_stream.read_response_headers(callback.callback()));

    assert_eq!(
        (req.size() + chunk1.size() + chunk2.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(
        (resp.size() + chunk1.size() + chunk2.size()) as u64,
        http_stream.get_total_received_bytes()
    );

    // The first chunk's echo, then the empty one's.
    assert_eq!(
        (
            UPLOAD_DATA_SIZE as NetError,
            UPLOAD_DATA.as_bytes().to_vec()
        ),
        read_body(&http_stream, UPLOAD_DATA_SIZE, &callback)
    );
    assert_eq!(0, read_body(&http_stream, UPLOAD_DATA_SIZE, &callback).0);

    assert_eq!(200, response_code(&response));
}

/// A chunked body with no data.
#[test]
fn chunked_post_with_empty_payload() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let chunk = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let writes = [create_mock_write(&req, 0), create_mock_write(&chunk, 1)];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let reads = [
        create_mock_read(&resp, 2),
        create_mock_read(&chunk, 3),
        MockRead::result(IoMode::Async, 0, 4),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = chunked_upload_stream();
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(None, upload_stream.borrow_mut().append_data(b"", true));

    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    let callback = TestCompletionCallback::new();
    let headers = HttpRequestHeaders::new();
    let response = response();
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    // The request is written, then a FIN.
    test.env.run_until_idle();
    assert!(callback.have_result());
    assert_eq!(OK, callback.wait_for_result(&test.env));

    assert_eq!(
        (req.size() + chunk.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(
        (resp.size() + chunk.size()) as u64,
        http_stream.get_total_received_bytes()
    );

    assert_eq!(OK, http_stream.read_response_headers(callback.callback()));

    // The empty chunk's echo.
    assert_eq!(0, read_body(&http_stream, 1, &callback).0);

    assert_eq!(200, response_code(&response));
}

/// The request's :path drops the URL's fragment (https://crbug.com/50058).
#[test]
fn spdy_url_test() {
    const FULL_URL: &str = "https://www.example.org/foo?query=what#anchor";
    const BASE_URL: &str = "https://www.example.org/foo?query=what";
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_spdy_get_url(BASE_URL, 1, LOWEST);
    let writes = [create_mock_write(&req, 0)];
    let resp = spdy_util.construct_spdy_get_reply(&[], 1);
    let reads = [
        create_mock_read(&resp, 1),
        MockRead::result(IoMode::Synchronous, 0, 2),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    http_stream.register_request(request("GET", FULL_URL, None));
    assert_eq!(
        OK,
        http_stream.initialize_stream(true, DEFAULT_PRIORITY, no_callback())
    );

    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );

    assert_eq!(
        BASE_URL,
        http_stream.stream().expect("the stream").url().spec()
    );

    callback.wait_for_result(&test.env);

    assert_eq!(req.size() as u64, http_stream.get_total_sent_bytes());
    assert_eq!(resp.size() as u64, http_stream.get_total_received_bytes());

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());
}

/// A WINDOW_UPDATE that arrives while the stream waits for a chunk.
#[test]
fn delayed_send_chunked_post_with_window_update() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let chunk1 = spdy_util.construct_spdy_data_frame(1, true);
    let writes = [create_mock_write(&req, 0), create_mock_write(&chunk1, 1)];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let window_update = spdy_util.construct_spdy_window_update(1, UPLOAD_DATA_SIZE as i32);
    let reads = [
        create_mock_read(&window_update, 2),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 3),
        create_mock_read(&resp, 4),
        create_mock_read(&chunk1, 5),
        MockRead::result(IoMode::Async, 0, 6),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = chunked_upload_stream();
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();

    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    let headers = HttpRequestHeaders::new();
    let response = response();
    let callback = TestCompletionCallback::new();
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );
    assert!(test.has_spdy_session());

    // The headers' write completes; the body waits for its chunk.
    test.env.run_until_idle();
    assert!(!callback.have_result());

    assert_eq!(req.size() as u64, http_stream.get_total_sent_bytes());
    assert_eq!(0, http_stream.get_total_received_bytes());

    append_data(&upload_stream, &http_stream, UPLOAD_DATA.as_bytes(), true);

    // The send window shrank.
    let send_window_size = || {
        http_stream
            .stream()
            .expect("the stream is open")
            .send_window_size()
    };
    assert_ne!(DEFAULT_INITIAL_WINDOW_SIZE, send_window_size());

    // The window update is read.
    test.env.run_until_idle();

    assert!(callback.have_result());
    assert_eq!(OK, callback.wait_for_result(&test.env));

    assert_eq!(
        (req.size() + chunk1.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    // A WINDOW_UPDATE is not counted to the stream's bytes received.
    assert_eq!(0, http_stream.get_total_received_bytes());

    // The window is restored.
    assert_eq!(DEFAULT_INITIAL_WINDOW_SIZE, send_window_size());

    // The rest of the data.
    test.env.resume();
    test.env.run_until_idle();

    assert_eq!(
        (req.size() + chunk1.size()) as u64,
        http_stream.get_total_sent_bytes()
    );
    assert_eq!(
        (resp.size() + chunk1.size()) as u64,
        http_stream.get_total_received_bytes()
    );

    assert_eq!(OK, http_stream.read_response_headers(callback.callback()));

    assert_eq!(
        (
            UPLOAD_DATA_SIZE as NetError,
            UPLOAD_DATA.as_bytes().to_vec()
        ),
        read_body(&http_stream, UPLOAD_DATA_SIZE, &callback)
    );

    assert_eq!(200, response_code(&response));
}

/// A body read that fails at once resets the stream with INTERNAL_ERROR.
#[test]
fn data_read_error_synchronous() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    // The client's internal failure, a body read's error, reaches the server as INTERNAL_ERROR.
    let rst_frame =
        spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR);
    let writes = [
        create_mock_write_mode(&req, 0, IoMode::Synchronous),
        create_mock_write_mode(&rst_frame, 1, IoMode::Synchronous),
    ];
    let resp = spdy_util.construct_spdy_post_reply(&[]);
    let reads = [
        create_mock_read(&resp, 2),
        MockRead::result(IoMode::Synchronous, 0, 3),
    ];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_data_stream = Rc::new(RefCell::new(ReadErrorUploadDataStream::new(
        FailureMode::Sync,
        test.env.runner(),
    )));
    assert_eq!(OK, upload_data_stream.borrow_mut().init());
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_data_stream.clone();

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    let result = http_stream.send_request(&headers, response.clone(), callback.callback());
    assert_eq!(ERR_FAILED, callback.get_result(result, &test.env));

    // The posted ResetStream task.
    test.env.run_until_idle();

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());
}

/// A body read that fails later resets the stream with INTERNAL_ERROR.
#[test]
fn data_read_error_asynchronous() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let rst_frame =
        spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_INTERNAL_ERROR);
    let writes = [create_mock_write(&req, 0), create_mock_write(&rst_frame, 1)];
    let reads = [MockRead::result(IoMode::Async, 0, 2)];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_data_stream = Rc::new(RefCell::new(ReadErrorUploadDataStream::new(
        FailureMode::Async,
        test.env.runner(),
    )));
    assert_eq!(OK, upload_data_stream.borrow_mut().init());
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_data_stream.clone();

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();
    upload_data_stream.borrow_mut().completion = Some((
        Rc::downgrade(&upload_data_stream),
        Rc::downgrade(&http_stream.0),
    ));
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    let result = http_stream.send_request(&headers, response.clone(), callback.callback());
    assert_eq!(ERR_IO_PENDING, result);
    assert_eq!(ERR_FAILED, callback.get_result(result, &test.env));

    // The posted ResetStream task.
    test.env.run_until_idle();

    // The server closed the connection, so the session is no longer in the pool.
    assert!(!test.has_spdy_session());
}

/// A request callback that cancels its stream (https://crbug.com/622447).
#[test]
fn request_callback_cancels_stream() {
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req = spdy_util.construct_chunked_spdy_post(&[]);
    let chunk = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let rst = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_CANCEL);
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&chunk, 1),
        create_mock_write(&rst, 2),
    ];
    let reads = [MockRead::result(IoMode::Async, 0, 3)];
    let test = SpdyHttpStreamTest::init_session(&reads, &writes);

    let upload_stream = chunked_upload_stream();
    let upload: Rc<RefCell<dyn UploadDataStream>> = upload_stream.clone();
    assert_eq!(None, upload_stream.borrow_mut().append_data(b"", true));

    let http_stream = test.new_stream();
    http_stream.register_request(request("POST", DEFAULT_URL, Some(upload)));
    assert_eq!(
        OK,
        http_stream.initialize_stream(false, DEFAULT_PRIORITY, no_callback())
    );

    // CancelStreamCallback.
    let callback = TestCompletionCallback::new();
    let cancel_stream_callback: CompletionOnceCallback = {
        let stream = Rc::downgrade(&http_stream.0);
        let set_result = callback.callback();
        Box::new(move |result| {
            stream.upgrade().expect("the stream is alive").cancel();
            set_result(result);
        })
    };
    let headers = HttpRequestHeaders::new();
    let response = response();
    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), cancel_stream_callback)
    );
    assert!(test.has_spdy_session());

    // The callback cancels the stream.
    assert_eq!(OK, callback.wait_for_result(&test.env));

    test.env.run_until_idle();

    assert!(!test.has_spdy_session());
}

/// SendRequest's callback runs once the request is sent, though greased frames may follow a stream's data
/// (https://crbug.com/1082683).
#[test]
fn download_with_empty_data_frame() {
    let deps = SpdySessionDependencies {
        http2_end_stream_with_data_frame: true,
        ..SpdySessionDependencies::default()
    };
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    // HEADERS without END_STREAM.
    let mut request_headers = HttpHeaderBlock::new();
    request_headers.insert((HTTP2_METHOD_HEADER, b"GET"));
    SpdyTestUtil::add_url_to_header_block(DEFAULT_URL, &mut request_headers);
    let req = spdy_util.construct_spdy_headers(1, request_headers, LOWEST, false);
    // An empty DATA frame with END_STREAM.
    let empty_body = spdy_util.construct_spdy_data_frame_with(1, b"", true);
    let writes = [
        create_mock_write(&req, 0),
        create_mock_write(&empty_body, 1),
    ];
    // Only the request matters, so the reads pause and then close.
    let reads = [
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 2),
        MockRead::result(IoMode::Async, 0, 3),
    ];
    let test = SpdyHttpStreamTest::init_session_with(&reads, &writes, &deps);

    let callback = TestCompletionCallback::new();
    let response = response();
    let headers = HttpRequestHeaders::new();
    let http_stream = test.new_stream();

    http_stream.register_request(get_request());
    assert_eq!(
        OK,
        http_stream.initialize_stream(true, DEFAULT_PRIORITY, no_callback())
    );

    assert_eq!(
        ERR_IO_PENDING,
        http_stream.send_request(&headers, response.clone(), callback.callback())
    );

    // The request callback runs though no response has arrived.
    assert_eq!(OK, callback.wait_for_result(&test.env));

    test.env.resume();
    test.env.run_until_idle();
}

#[test]
fn read_response_body_exceeds_capped_frames_limit() {
    // A capped frames limit of 1.
    let deps = SpdySessionDependencies {
        session_max_queued_capped_frames: 1,
        ..SpdySessionDependencies::default()
    };
    let mut spdy_util = SpdyTestUtil::with_priority_header();
    let req1 = spdy_util.construct_spdy_get(1, LOWEST);
    let req2 = spdy_util.construct_spdy_get(3, LOWEST);
    let req3 = spdy_util.construct_spdy_get(5, LOWEST);
    let rst1 = spdy_util.construct_spdy_rst_stream(1, SpdyErrorCode::ERROR_CODE_CANCEL);
    let rst2 = spdy_util.construct_spdy_rst_stream(3, SpdyErrorCode::ERROR_CODE_CANCEL);
    let writes = [
        create_mock_write(&req1, 0),
        create_mock_write(&req2, 1),
        create_mock_write(&req3, 2),
        create_mock_write(&rst1, 5),
        create_mock_write(&rst2, 6),
    ];
    let resp3 = spdy_util.construct_spdy_get_reply(&[], 5);
    let body3 = spdy_util.construct_spdy_data_frame_with(5, b"some data", false);
    let reads = [
        create_mock_read(&resp3, 3),
        create_mock_read(&body3, 4),
        MockRead::result(IoMode::Async, ERR_IO_PENDING, 7),
        MockRead::result(IoMode::Async, 0, 8),
    ];
    let test = SpdyHttpStreamTest::init_session_with(&reads, &writes, &deps);

    // A small session receive window, so that reading "some data" (9 bytes) sends a WINDOW_UPDATE.
    test.session().set_session_max_recv_window_size_for_test(10);
    test.session().set_session_recv_window_size_for_test(10);

    let http_stream1 = test.new_stream();
    http_stream1.register_request(get_request());
    assert_eq!(
        OK,
        http_stream1.initialize_stream(true, LOWEST, no_callback())
    );

    let http_stream2 = test.new_stream();
    http_stream2.register_request(get_request());
    assert_eq!(
        OK,
        http_stream2.initialize_stream(true, LOWEST, no_callback())
    );

    let http_stream3 = test.new_stream();
    http_stream3.register_request(get_request());
    assert_eq!(
        OK,
        http_stream3.initialize_stream(true, LOWEST, no_callback())
    );

    let (response1, response2, response3) = (response(), response(), response());
    let (callback1, callback2, callback3) = (
        TestCompletionCallback::new(),
        TestCompletionCallback::new(),
        TestCompletionCallback::new(),
    );
    let headers = HttpRequestHeaders::new();

    assert_eq!(
        ERR_IO_PENDING,
        http_stream1.send_request(&headers, response1, callback1.callback())
    );
    assert_eq!(
        ERR_IO_PENDING,
        http_stream2.send_request(&headers, response2, callback2.callback())
    );
    assert_eq!(
        ERR_IO_PENDING,
        http_stream3.send_request(&headers, response3, callback3.callback())
    );

    assert_eq!(OK, callback3.wait_for_result(&test.env));

    // Stream 3's response headers first.
    let headers_callback3 = TestCompletionCallback::new();
    let rv = http_stream3.read_response_headers(headers_callback3.callback());
    assert_eq!(OK, headers_callback3.get_result(rv, &test.env));

    // Wait for body3 (sequence 4) to be read and queued before the other streams are cancelled.
    let received_bytes_after_headers = http_stream3.get_total_received_bytes();
    test.env.run_until_condition(|| {
        http_stream3.get_total_received_bytes() > received_bytes_after_headers
    });

    // Cancelling streams 1 and 2 queues two capped frames (RST_STREAM), which stay queued while no task runs.
    http_stream1.close(true);
    http_stream2.close(true);

    // Reading stream 3's body consumes its data, whose WINDOW_UPDATE is a third capped frame past the limit of 1,
    // so the session drains, from a posted task.
    let read_callback = TestCompletionCallback::new();
    let (rv, _) = read_body(&http_stream3, 10, &read_callback);
    let rv = read_callback.get_result(rv, &test.env);
    assert!(rv > 0);

    // The posted DoDrainSession closes the stream.
    test.env
        .run_until_condition(|| http_stream3.is_response_body_complete());

    test.env.resume();
    test.env
        .run_until_condition(|| test.env.all_read_data_consumed());

    assert!(http_stream3.is_response_body_complete());
}
