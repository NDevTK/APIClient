//! Chromium net/http/http_stream_parser_unittest.cc at 159.0.8154.112, case for case, over SequencedSocketData.
//! The test's run loop is Env: it runs the tasks the mock socket and the upload streams post and hands what
//! they complete to the parser, as Chrome's callbacks would be run. The controls at the end show that the cases
//! can fail.

use std::cell::{Cell, Ref, RefCell};
use std::rc::{Rc, Weak};

use url::Url;

use super::http_connection_info::HttpConnectionInfo;
use super::http_request_headers::HttpRequestHeaders;
use super::http_response_info::HttpResponseInfo;
use super::http_stream_parser::*;
use crate::base::chunked_upload_data_stream::ChunkedUploadDataStream;
use crate::base::elements_upload_data_stream::ElementsUploadDataStream;
use crate::base::io_buffer::{GrowableIoBuffer, IoBuffer};
use crate::base::net_errors::*;
use crate::base::time::{Clock, Time, TimeDelta, TimeTicks};
use crate::base::upload_bytes_element_reader::UploadBytesElementReader;
use crate::base::upload_data_stream::{UploadDataStream, UploadDataStreamState};
use crate::base::upload_element_reader::UploadElementReader;
use crate::base::upload_progress::UploadProgress;
use crate::socket::socket_test_util::*;

use IoMode::{Async, Synchronous};

/// kOutputSize: large enough for the EncodeChunk cases.
const K_OUTPUT_SIZE: usize = 1024;
/// kMaxPayloadSize: the payload that fits kOutputSize once framed.
const K_MAX_PAYLOAD_SIZE: usize = K_OUTPUT_SIZE - K_CHUNK_HEADER_FOOTER_SIZE;

/// TaskEnvironment's mock time, which a test advances.
#[derive(Clone)]
struct MockClock(Rc<Cell<i64>>);

impl MockClock {
    fn new() -> Self {
        Self(Rc::new(Cell::new(1_000_000)))
    }

    fn advance(&self, delta: TimeDelta) {
        self.0.set(self.0.get() + delta.in_microseconds());
    }

    fn now_ticks(&self) -> TimeTicks {
        TimeTicks::from_microseconds(self.0.get())
    }
}

impl Clock for MockClock {
    fn now(&mut self) -> Time {
        Time::UNIX_EPOCH + TimeDelta::from_microseconds(self.0.get())
    }

    fn now_ticks(&mut self) -> TimeTicks {
        MockClock::now_ticks(self)
    }
}

fn url(spec: &str) -> Url {
    Url::parse(spec, None).expect("an address")
}

fn headers(pairs: &[(&str, &str)]) -> HttpRequestHeaders {
    let mut headers = HttpRequestHeaders::new();
    for (k, v) in pairs {
        headers.set_header(k.as_bytes(), v.as_bytes());
    }
    headers
}

type SharedUpload = Rc<RefCell<dyn UploadDataStream>>;

/// The parser over a connected MockTCPClientSocket, with the test's run loop and its TestCompletionCallback.
struct Env {
    tasks: TaskRunner,
    data: Rc<RefCell<SequencedSocketData>>,
    socket: MockTcpClientSocket,
    parser: HttpStreamParser,
    /// The response SendRequest is given, which the parser fills.
    response: Rc<RefCell<HttpResponseInfo>>,
    clock: MockClock,
    /// The result the parser's callback was run with, not yet taken.
    result: Option<NetError>,
}

enum Completion {
    ReadReady(NetError),
    Io(NetError),
}

impl Env {
    fn new(
        reads: &[MockRead],
        writes: &[MockWrite],
        url: Url,
        method: &str,
        upload: Option<SharedUpload>,
    ) -> Self {
        Self::with_read_buffer(
            reads,
            writes,
            url,
            method,
            upload,
            GrowableIoBuffer::new(),
            &TaskRunner::default(),
        )
    }

    fn with_read_buffer(
        reads: &[MockRead],
        writes: &[MockWrite],
        url: Url,
        method: &str,
        upload: Option<SharedUpload>,
        read_buffer: GrowableIoBuffer,
        tasks: &TaskRunner,
    ) -> Self {
        let data = Rc::new(RefCell::new(SequencedSocketData::new(reads, writes, tasks)));
        let socket = MockTcpClientSocket::new(data.clone(), tasks);
        let clock = MockClock::new();
        let parser = HttpStreamParser::new(
            false,
            url,
            method.as_bytes(),
            upload,
            read_buffer,
            Box::new(clock.clone()),
        );
        Self {
            tasks: tasks.clone(),
            data,
            socket,
            parser,
            response: Rc::new(RefCell::new(HttpResponseInfo::default())),
            clock,
            result: None,
        }
    }

    fn send_request(&mut self, request_line: &str, headers: &HttpRequestHeaders) -> NetError {
        self.parser.send_request(
            &mut self.socket,
            request_line.as_bytes(),
            headers,
            self.response.clone(),
        )
    }

    fn read_response_headers(&mut self) -> NetError {
        self.parser.read_response_headers(&mut self.socket)
    }

    fn read_response_body(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        self.parser
            .read_response_body(&mut self.socket, buf, buf_len)
    }

    fn deliver(&mut self, completion: Completion) {
        let rv = match completion {
            Completion::ReadReady(r) => self.parser.on_read_ready(&mut self.socket, r),
            Completion::Io(r) => self.parser.on_io_complete(&mut self.socket, r),
        };
        if rv != ERR_IO_PENDING {
            assert_eq!(self.result, None, "the callback runs once");
            self.result = Some(rv);
        }
    }

    /// Hands an upload stream's completion, as AppendData returns it, to the parser.
    fn upload_completed(&mut self, completion: Option<NetError>) {
        if let Some(rv) = completion {
            self.deliver(Completion::Io(rv));
        }
    }

    fn run_task(&mut self, task: Task) {
        let completion = match task {
            Task::SequencedReadComplete => {
                let read = self.data.borrow_mut().on_read_complete();
                Some(Completion::ReadReady(self.socket.on_read_complete(read)))
            }
            Task::SequencedWriteComplete => {
                let rv = self.data.borrow_mut().on_write_complete();
                Some(Completion::Io(self.socket.on_write_complete(rv)))
            }
            Task::ReadIfReadyCallback(rv) => self
                .socket
                .run_read_if_ready_callback(rv)
                .map(Completion::ReadReady),
            Task::WriteCallback(rv) => Some(Completion::Io(self.socket.run_write_callback(rv))),
            Task::Run(f) => f().map(Completion::Io),
        };
        if let Some(completion) = completion {
            self.deliver(completion);
        }
    }

    fn pop_task(&self) -> Option<Task> {
        self.tasks.borrow_mut().pop_front()
    }

    /// RunLoop::RunUntilIdle.
    fn run_until_idle(&mut self) {
        while let Some(task) = self.pop_task() {
            self.run_task(task);
        }
    }

    fn have_result(&self) -> bool {
        self.result.is_some()
    }

    /// TestCompletionCallback::WaitForResult.
    fn wait_for_result(&mut self) -> NetError {
        loop {
            if let Some(rv) = self.result.take() {
                return rv;
            }
            let task = self
                .pop_task()
                .expect("a task runs while the callback waits");
            self.run_task(task);
        }
    }

    /// TestCompletionCallback::GetResult.
    fn get_result(&mut self, rv: NetError) -> NetError {
        if rv == ERR_IO_PENDING {
            self.wait_for_result()
        } else {
            rv
        }
    }

    /// SequencedSocketData::RunUntilPaused.
    fn run_until_paused(&mut self) {
        while !self.data.borrow().is_paused() {
            let task = self.pop_task().expect("a task runs until the data pauses");
            self.run_task(task);
        }
    }

    /// SequencedSocketData::Resume.
    fn resume(&mut self) {
        let resumed = self.data.borrow_mut().resume();
        match resumed {
            Some(Resumed::Read) => self.run_task(Task::SequencedReadComplete),
            Some(Resumed::Write) => self.run_task(Task::SequencedWriteComplete),
            None => {}
        }
    }
}

fn shared<T: UploadDataStream + 'static>(stream: T) -> (Rc<RefCell<T>>, SharedUpload) {
    shared_rc(Rc::new(RefCell::new(stream)))
}

fn shared_rc<T: UploadDataStream + 'static>(
    stream: Rc<RefCell<T>>,
) -> (Rc<RefCell<T>>, SharedUpload) {
    let upload: SharedUpload = stream.clone();
    (stream, upload)
}

fn bytes_reader(bytes: &[u8]) -> Box<dyn UploadElementReader> {
    Box::new(UploadBytesElementReader::new(bytes.to_vec()))
}

/// ReadErrorUploadDataStream: a chunked body whose every read fails with ERR_FAILED, at once or in a task.
struct ReadErrorUploadDataStream {
    state: UploadDataStreamState,
    asynchronous: bool,
    tasks: TaskRunner,
    this: Weak<RefCell<ReadErrorUploadDataStream>>,
}

impl ReadErrorUploadDataStream {
    fn new(asynchronous: bool, tasks: &TaskRunner) -> Rc<RefCell<Self>> {
        Rc::new_cyclic(|this| {
            RefCell::new(Self {
                state: UploadDataStreamState::new(true, false, 0),
                asynchronous,
                tasks: tasks.clone(),
                this: this.clone(),
            })
        })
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

    fn read_internal(&mut self, _buf: &IoBuffer, _buf_len: usize) -> NetError {
        if !self.asynchronous {
            return ERR_FAILED;
        }
        let this = self.this.clone();
        self.tasks
            .borrow_mut()
            .push_back(Task::Run(Box::new(move || {
                this.upgrade()?.borrow_mut().on_read_completed(ERR_FAILED)
            })));
        ERR_IO_PENDING
    }

    fn reset_internal(&mut self) {}
}

#[test]
fn data_read_error_synchronous() {
    let writes = [
        MockWrite::new(Synchronous, 0, b"POST / HTTP/1.1\r\n"),
        MockWrite::new(Synchronous, 1, b"Content-Length: 12\r\n\r\n"),
    ];
    let tasks = TaskRunner::default();
    let stream = ReadErrorUploadDataStream::new(false, &tasks);
    // Upload progress before Init.
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );
    assert_eq!(stream.borrow_mut().init(), OK);
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );
    let upload: SharedUpload = stream.clone();
    let mut env = Env::with_read_buffer(
        &[],
        &writes,
        url("http://localhost"),
        "POST",
        Some(upload),
        GrowableIoBuffer::new(),
        &tasks,
    );
    let rv = env.send_request("POST / HTTP/1.1\r\n", &headers(&[("Content-Length", "12")]));
    assert_eq!(env.get_result(rv), ERR_FAILED);
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
}

#[test]
fn data_read_error_asynchronous() {
    let writes = [
        MockWrite::new(Async, 0, b"POST / HTTP/1.1\r\n"),
        MockWrite::new(Async, 1, b"Content-Length: 12\r\n\r\n"),
    ];
    let tasks = TaskRunner::default();
    let stream = ReadErrorUploadDataStream::new(true, &tasks);
    assert_eq!(stream.borrow_mut().init(), OK);
    let upload: SharedUpload = stream.clone();
    let mut env = Env::with_read_buffer(
        &[],
        &writes,
        url("http://localhost"),
        "POST",
        Some(upload),
        GrowableIoBuffer::new(),
        &tasks,
    );
    let rv = env.send_request("POST / HTTP/1.1\r\n", &headers(&[("Content-Length", "12")]));
    assert_eq!(rv, ERR_IO_PENDING);
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );
    assert_eq!(env.get_result(rv), ERR_FAILED);
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
}

/// InitAsyncUploadDataStream: a ChunkedUploadDataStream whose Init completes in a task.
struct InitAsyncUploadDataStream {
    inner: ChunkedUploadDataStream,
    tasks: TaskRunner,
    this: Weak<RefCell<InitAsyncUploadDataStream>>,
    /// The Init callback's result.
    init_result: Rc<Cell<Option<NetError>>>,
}

impl UploadDataStream for InitAsyncUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        self.inner.state()
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        self.inner.state_mut()
    }

    fn init_internal(&mut self) -> NetError {
        let this = self.this.clone();
        let init_result = self.init_result.clone();
        self.tasks
            .borrow_mut()
            .push_back(Task::Run(Box::new(move || {
                let this = this.upgrade()?;
                init_result.set(this.borrow_mut().on_init_completed(OK));
                None
            })));
        ERR_IO_PENDING
    }

    fn read_internal(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        self.inner.read_internal(buf, buf_len)
    }

    fn reset_internal(&mut self) {
        self.inner.reset_internal()
    }
}

#[test]
fn init_asynchronous_upload_data_stream() {
    let tasks = TaskRunner::default();
    let init_result = Rc::new(Cell::new(None));
    let stream = Rc::new_cyclic(|this| {
        RefCell::new(InitAsyncUploadDataStream {
            inner: ChunkedUploadDataStream::new(0, false),
            tasks: tasks.clone(),
            this: this.clone(),
            init_result: init_result.clone(),
        })
    });
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    // No progress while Init is in progress.
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );
    let task = tasks.borrow_mut().pop_front().expect("Init's task");
    let Task::Run(f) = task else {
        panic!("Init posts its own task")
    };
    assert_eq!(f(), None);
    assert_eq!(init_result.get(), Some(OK));
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );

    let writes = [
        MockWrite::new(Async, 0, b"POST / HTTP/1.1\r\n"),
        MockWrite::new(Async, 1, b"Transfer-Encoding: chunked\r\n\r\n"),
        MockWrite::new(Async, 2, b"7\r\nChunk 1\r\n"),
    ];
    let upload: SharedUpload = stream.clone();
    let mut env = Env::with_read_buffer(
        &[],
        &writes,
        url("http://localhost"),
        "POST",
        Some(upload),
        GrowableIoBuffer::new(),
        &tasks,
    );
    let rv = env.send_request(
        "POST / HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    env.run_until_idle();
    let completion = stream.borrow_mut().inner.append_data(b"Chunk 1", true);
    env.upload_completed(completion);
    // Progress after the read completes.
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(7, 0)
    );
    // Progress after Reset.
    stream.borrow_mut().reset();
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(0, 0)
    );
}

/// BufferSizeCheckingUploadDataStream: an in-memory body whose reads are asked for all that remains.
struct BufferSizeCheckingUploadDataStream {
    state: UploadDataStreamState,
    data: Vec<u8>,
    offset: usize,
}

impl UploadDataStream for BufferSizeCheckingUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        &mut self.state
    }

    fn is_in_memory(&self) -> bool {
        true
    }

    fn init_internal(&mut self) -> NetError {
        self.set_size(self.data.len() as u64);
        OK
    }

    fn read_internal(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        assert!(buf_len > 1);
        assert_eq!(buf_len, self.data.len() - self.offset);
        let n = buf_len.min(self.data.len() - self.offset);
        buf.span_mut()[..n].copy_from_slice(&self.data[self.offset..self.offset + n]);
        self.offset += n;
        n as NetError
    }

    fn reset_internal(&mut self) {
        self.offset = 0;
    }
}

fn encode(payload: &[u8]) -> Result<Vec<u8>, NetError> {
    let mut output = [0u8; K_OUTPUT_SIZE];
    let n = encode_chunk(payload, &mut output);
    if n < 0 {
        return Err(n);
    }
    Ok(output[..n as usize].to_vec())
}

#[test]
fn encode_chunk_empty_payload() {
    // The last chunk.
    assert_eq!(encode(b"").unwrap(), b"0\r\n\r\n");
}

#[test]
fn encode_chunk_short_payload() {
    assert_eq!(
        encode(b"foo\x00\x11\x22").unwrap(),
        b"6\r\nfoo\x00\x11\x22\r\n"
    );
}

#[test]
fn encode_chunk_large_payload() {
    let payload = vec![0xffu8; 1000];
    let mut expected = b"3E8\r\n".to_vec();
    expected.extend(&payload);
    expected.extend(b"\r\n");
    assert_eq!(encode(&payload).unwrap(), expected);
}

#[test]
fn encode_chunk_full_payload() {
    let payload = vec![0xffu8; K_MAX_PAYLOAD_SIZE];
    let mut expected = b"3F4\r\n".to_vec();
    expected.extend(&payload);
    expected.extend(b"\r\n");
    assert_eq!(encode(&payload).unwrap(), expected);
}

#[test]
fn encode_chunk_too_large_payload() {
    let payload = vec![0xffu8; K_MAX_PAYLOAD_SIZE + 1];
    assert_eq!(encode(&payload), Err(ERR_INVALID_ARGUMENT));
}

#[test]
fn should_merge_request_headers_and_body_no_body() {
    assert!(!should_merge_request_headers_and_body(b"some header", None));
}

#[test]
fn should_merge_request_headers_and_body_empty_body() {
    let body = ElementsUploadDataStream::new(Vec::new(), 0);
    assert_eq!(body.borrow_mut().init(), OK);
    assert!(!should_merge_request_headers_and_body(
        b"some header",
        Some(&*body.borrow())
    ));
}

#[test]
fn should_merge_request_headers_and_body_chunked_body() {
    let mut body = ChunkedUploadDataStream::new(0, false);
    assert_eq!(body.append_data(b"123", true), None);
    assert_eq!(body.init(), OK);
    assert!(!should_merge_request_headers_and_body(
        b"some header",
        Some(&body)
    ));
}

/// An ElementsUploadDataStream over an UploadFileElementReader: a body of `size` bytes not in memory. The
/// network process reads no file, so the stream is the test's own.
struct NotInMemoryUploadDataStream {
    state: UploadDataStreamState,
    size: u64,
}

impl UploadDataStream for NotInMemoryUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        &mut self.state
    }

    fn init_internal(&mut self) -> NetError {
        self.set_size(self.size);
        OK
    }

    fn read_internal(&mut self, _buf: &IoBuffer, _buf_len: usize) -> NetError {
        unreachable!("the body is not read")
    }

    fn reset_internal(&mut self) {}
}

#[test]
fn should_merge_request_headers_and_body_file_body() {
    // The case's file is empty.
    let mut body = NotInMemoryUploadDataStream {
        state: UploadDataStreamState::new(false, false, 0),
        size: 0,
    };
    assert_eq!(body.init(), OK);
    assert!(!should_merge_request_headers_and_body(
        b"some header",
        Some(&body)
    ));
}

#[test]
fn should_merge_request_headers_and_body_small_body_in_memory() {
    let body = ElementsUploadDataStream::create_with_reader(bytes_reader(b"123"));
    assert_eq!(body.borrow_mut().init(), OK);
    assert!(should_merge_request_headers_and_body(
        b"some header",
        Some(&*body.borrow())
    ));
}

#[test]
fn should_merge_request_headers_and_body_large_body_in_memory() {
    let body = ElementsUploadDataStream::create_with_reader(bytes_reader(&[b'a'; 10000]));
    assert_eq!(body.borrow_mut().init(), OK);
    assert!(!should_merge_request_headers_and_body(
        b"some header",
        Some(&*body.borrow())
    ));
}

#[test]
fn sent_bytes_no_headers() {
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let mut env = Env::new(&[], &writes, url("http://localhost"), "GET", None);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
        OK
    );
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
}

#[test]
fn sent_bytes_with_headers() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: Keep-Alive\r\n\r\n",
    )];
    let mut env = Env::new(&[], &writes, url("http://localhost"), "GET", None);
    let h = headers(&[("Host", "localhost"), ("Connection", "Keep-Alive")]);
    assert_eq!(env.send_request("GET / HTTP/1.1\r\n", &h), OK);
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
}

#[test]
fn sent_bytes_with_headers_multi_write() {
    let writes = [
        MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n"),
        MockWrite::new(Synchronous, 1, b"Host: localhost\r\n"),
        MockWrite::new(Synchronous, 2, b"Connection: Keep-Alive\r\n\r\n"),
    ];
    let mut env = Env::new(&[], &writes, url("http://localhost"), "GET", None);
    let h = headers(&[("Host", "localhost"), ("Connection", "Keep-Alive")]);
    assert_eq!(env.send_request("GET / HTTP/1.1\r\n", &h), OK);
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
}

#[test]
fn sent_bytes_with_error_writing_headers() {
    let writes = [
        MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n"),
        MockWrite::new(Synchronous, 1, b"Host: localhost\r\n"),
        MockWrite::result(Synchronous, ERR_CONNECTION_RESET, 2),
    ];
    let mut env = Env::new(&[], &writes, url("http://localhost"), "GET", None);
    let h = headers(&[("Host", "localhost"), ("Connection", "Keep-Alive")]);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &h),
        ERR_CONNECTION_RESET
    );
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
}

#[test]
fn sent_bytes_post() {
    let writes = [
        MockWrite::new(Synchronous, 0, b"POST / HTTP/1.1\r\n"),
        MockWrite::new(Synchronous, 1, b"Content-Length: 12\r\n\r\n"),
        MockWrite::new(Synchronous, 2, b"hello world!"),
    ];
    let (stream, upload) = shared_rc(ElementsUploadDataStream::create_with_reader(bytes_reader(
        b"hello world!",
    )));
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(&[], &writes, url("http://localhost"), "POST", Some(upload));
    assert_eq!(
        env.send_request("POST / HTTP/1.1\r\n", &headers(&[("Content-Length", "12")])),
        OK
    );
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(12, 12)
    );
}

#[test]
fn merged_upload_data_stream_not_read_one_byte_at_a_time() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"POST / HTTP/1.1\r\nContent-Length: 12\r\n\r\nhello world!",
    )];
    let (stream, upload) = shared(BufferSizeCheckingUploadDataStream {
        state: UploadDataStreamState::new(false, false, 0),
        data: b"hello world!".to_vec(),
        offset: 0,
    });
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(&[], &writes, url("http://localhost"), "POST", Some(upload));
    assert_eq!(
        env.send_request("POST / HTTP/1.1\r\n", &headers(&[("Content-Length", "12")])),
        OK
    );
}

#[test]
fn sent_bytes_chunked_post_error() {
    let writes = [
        MockWrite::new(Async, 0, b"POST / HTTP/1.1\r\n"),
        MockWrite::new(Async, 1, b"Transfer-Encoding: chunked\r\n\r\n"),
        MockWrite::new(Async, 2, b"7\r\nChunk 1\r\n"),
        MockWrite::result(Synchronous, ERR_FAILED, 3),
    ];
    let (stream, upload) = shared(ChunkedUploadDataStream::new(0, false));
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(&[], &writes, url("http://localhost"), "POST", Some(upload));
    let rv = env.send_request(
        "POST / HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    env.run_until_idle();
    let completion = stream.borrow_mut().append_data(b"Chunk 1", false);
    env.upload_completed(completion);
    env.run_until_idle();
    // This write fails.
    let completion = stream.borrow_mut().append_data(b"Chunk 1", false);
    env.upload_completed(completion);
    assert_eq!(env.wait_for_result(), ERR_FAILED);
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::new(14, 0)
    );
}

/// The response the chunked-upload cases read, at sequence numbers from `first`.
fn one_html_reads(first: usize) -> Vec<MockRead> {
    vec![
        MockRead::new(Async, first, b"HTTP/1.1 200 OK\r\n"),
        MockRead::new(Async, first + 1, b"Content-Length: 8\r\n\r\n"),
        MockRead::new(Async, first + 2, b"one.html"),
        // EOF.
        MockRead::result(Synchronous, OK, first + 3),
    ]
}

/// The body the chunked-upload cases read, after their request completed.
fn read_one_html(env: &mut Env, reads: &[MockRead], writes: &[MockWrite]) {
    const K_BODY_SIZE: usize = 8;
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);
    assert_eq!(env.wait_for_result(), OK);
    let body = IoBuffer::new(K_BODY_SIZE);
    assert_eq!(env.read_response_body(&body, K_BODY_SIZE), ERR_IO_PENDING);
    assert_eq!(env.wait_for_result(), K_BODY_SIZE as NetError);
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(writes));
    assert_eq!(env.parser.received_bytes(), count_read_bytes(reads));
}

/// The state machine is not confused by a chunked body of one chunk that arrives after the head is written.
#[test]
fn async_single_chunk_and_async_socket() {
    let writes = [
        MockWrite::new(
            Async,
            0,
            b"GET /one.html HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        ),
        MockWrite::new(Async, 1, b"5\r\nChunk\r\n"),
        MockWrite::new(Async, 2, b"0\r\n\r\n"),
    ];
    let reads = one_html_reads(3);
    let (stream, upload) = shared(ChunkedUploadDataStream::new(0, false));
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(
        &reads,
        &writes,
        url("http://localhost"),
        "POST",
        Some(upload),
    );
    let rv = env.send_request(
        "GET /one.html HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    // The head's write completes; the callback is not run.
    env.run_until_idle();
    assert!(!env.have_result());
    let completion = stream.borrow_mut().append_data(b"Chunk", true);
    env.upload_completed(completion);
    assert_eq!(env.wait_for_result(), OK);
    read_one_html(&mut env, &reads, &writes);
}

/// The state machine is not confused by a chunked body of one chunk that is there from the start.
#[test]
fn sync_single_chunk_and_async_socket() {
    let writes = [
        MockWrite::new(
            Async,
            0,
            b"GET /one.html HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        ),
        MockWrite::new(Async, 1, b"5\r\nChunk\r\n"),
        MockWrite::new(Async, 2, b"0\r\n\r\n"),
    ];
    let reads = one_html_reads(3);
    let (stream, upload) = shared(ChunkedUploadDataStream::new(0, false));
    assert_eq!(stream.borrow_mut().init(), OK);
    assert_eq!(stream.borrow_mut().append_data(b"Chunk", true), None);
    let mut env = Env::new(
        &reads,
        &writes,
        url("http://localhost"),
        "GET",
        Some(upload),
    );
    let rv = env.send_request(
        "GET /one.html HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    assert_eq!(env.wait_for_result(), OK);
    read_one_html(&mut env, &reads, &writes);
}

/// Chunks arriving while a write of an earlier one is pending (crbug.com/132243).
#[test]
fn async_chunk_and_async_socket_with_multiple_chunks() {
    let writes = [
        MockWrite::new(
            Async,
            0,
            b"GET /one.html HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        ),
        MockWrite::new(Async, 1, b"7\r\nChunk 1\r\n"),
        MockWrite::new(Async, 2, b"8\r\nChunky 2\r\n"),
        MockWrite::new(Async, 3, b"6\r\nTest 3\r\n"),
        MockWrite::new(Async, 4, b"0\r\n\r\n"),
    ];
    let reads = one_html_reads(5);
    let (stream, upload) = shared(ChunkedUploadDataStream::new(0, false));
    assert_eq!(stream.borrow_mut().append_data(b"Chunk 1", false), None);
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(
        &reads,
        &writes,
        url("http://localhost"),
        "GET",
        Some(upload),
    );
    let rv = env.send_request(
        "GET /one.html HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    assert!(!env.have_result());
    // The head and the first chunk are sent.
    env.run_until_idle();
    assert!(!env.have_result());
    let completion = stream.borrow_mut().append_data(b"Chunky 2", false);
    env.upload_completed(completion);
    assert!(!env.have_result());
    // The final chunk, while the second's write is pending.
    let completion = stream.borrow_mut().append_data(b"Test 3", true);
    env.upload_completed(completion);
    assert!(!env.have_result());
    assert_eq!(env.wait_for_result(), OK);
    read_one_html(&mut env, &reads, &writes);
}

/// A chunked body of one empty last chunk, appended after the head is written.
#[test]
fn async_empty_chunked_upload() {
    let writes = [
        MockWrite::new(
            Async,
            0,
            b"GET /one.html HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        ),
        MockWrite::new(Async, 1, b"0\r\n\r\n"),
    ];
    let reads = one_html_reads(2);
    let (stream, upload) = shared(ChunkedUploadDataStream::new(0, false));
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(
        &reads,
        &writes,
        url("http://localhost"),
        "GET",
        Some(upload),
    );
    let rv = env.send_request(
        "GET /one.html HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    let completion = stream.borrow_mut().append_data(b"", true);
    env.upload_completed(completion);
    assert!(!env.have_result());
    assert_eq!(env.wait_for_result(), OK);
    read_one_html(&mut env, &reads, &writes);
}

/// A chunked body of one empty last chunk, appended before the request starts.
#[test]
fn sync_empty_chunked_upload() {
    let writes = [
        MockWrite::new(
            Async,
            0,
            b"GET /one.html HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        ),
        MockWrite::new(Async, 1, b"0\r\n\r\n"),
    ];
    let reads = one_html_reads(2);
    let (stream, upload) = shared(ChunkedUploadDataStream::new(0, false));
    assert_eq!(stream.borrow_mut().init(), OK);
    assert_eq!(stream.borrow_mut().append_data(b"", true), None);
    let mut env = Env::new(
        &reads,
        &writes,
        url("http://localhost"),
        "GET",
        Some(upload),
    );
    let rv = env.send_request(
        "GET /one.html HTTP/1.1\r\n",
        &headers(&[("Transfer-Encoding", "chunked")]),
    );
    assert_eq!(rv, ERR_IO_PENDING);
    assert_eq!(env.wait_for_result(), OK);
    read_one_html(&mut env, &reads, &writes);
}

#[test]
fn truncated_headers() {
    let heads: [&[u8]; 6] = [
        b"HTTP/1.1 20",
        b"HTTP/1.1 200 Ok\r\n",
        b"HTTP/1.1 200 Ok\r\nHead",
        b"HTTP/1.1 200 Ok\r\nHeader: foo\r\n",
        b"HTTP/1.1 200 Ok\r\nHeader: foo\r\n\r",
        b"HTTP/1.1 200 Ok\r\nHeader: foo\r\n\r\n",
    ];
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    for spec in ["http://localhost", "https://localhost"] {
        for (i, head) in heads.iter().enumerate() {
            let reads = [
                MockRead::new(Synchronous, 1, head),
                MockRead::result(Synchronous, OK, 2),
            ];
            let mut env = Env::new(&reads, &writes, url(spec), "GET", None);
            assert_eq!(
                env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
                OK
            );
            let rv = env.read_response_headers();
            assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
            let response = env.response.borrow();
            if i == heads.len() - 1 {
                assert_eq!(rv, OK, "{spec} {i}");
                assert!(response.headers.is_some());
                assert_eq!(env.parser.received_bytes(), count_read_bytes(&reads));
            } else if spec.starts_with("http:") {
                assert_eq!(rv, ERR_CONNECTION_CLOSED, "{spec} {i}");
                assert!(response.headers.is_some());
                assert_eq!(env.parser.received_bytes(), count_read_bytes(&reads));
            } else {
                assert_eq!(rv, ERR_RESPONSE_HEADERS_TRUNCATED, "{spec} {i}");
                assert!(response.headers.is_none());
                assert_eq!(env.parser.received_bytes(), 0);
            }
        }
    }
}

/// On a 101 the head is parsed and what follows stays in the read buffer.
#[test]
fn web_socket_101_response() {
    let reads = [MockRead::new(
        Synchronous,
        1,
        b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n\
          a fake websocket frame",
    )];
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let mut env = Env::new(&reads, &writes, url("http://localhost"), "GET", None);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
        OK
    );
    assert_eq!(env.read_response_headers(), OK);
    let response = env.response.borrow();
    let headers = response.headers.as_ref().expect("the 101's head");
    assert_eq!(headers.response_code(), 101);
    assert!(headers.has_header_value(b"Connection", b"Upgrade"));
    assert!(headers.has_header_value(b"Upgrade", b"websocket"));
    let read_buffer = env.parser.read_buf();
    assert_eq!(read_buffer.capacity(), read_buffer.offset());
    assert_eq!(read_buffer.everything(), b"a fake websocket frame");
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
    assert_eq!(
        env.parser.received_bytes(),
        count_read_bytes(&reads) - b"a fake websocket frame".len() as u64
    );
}

/// SimpleGetRunner: a GET whose response reads are added one by one.
struct SimpleGetRunner {
    url: Url,
    read_buffer: GrowableIoBuffer,
    reads: Vec<MockRead>,
    writes: Vec<MockWrite>,
    sequence_number: usize,
    env: Option<Env>,
}

impl SimpleGetRunner {
    fn new() -> Self {
        Self {
            url: url("http://localhost"),
            read_buffer: GrowableIoBuffer::new(),
            reads: Vec::new(),
            writes: vec![MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")],
            sequence_number: 1,
            env: None,
        }
    }

    fn set_url(&mut self, spec: &str) {
        self.url = url(spec);
    }

    fn env(&mut self) -> &mut Env {
        self.env.as_mut().expect("the parser is set up")
    }

    fn parser(&self) -> &HttpStreamParser {
        &self.env.as_ref().expect("the parser is set up").parser
    }

    fn response(&self) -> Ref<'_, HttpResponseInfo> {
        self.env
            .as_ref()
            .expect("the parser is set up")
            .response
            .borrow()
    }

    fn add_initial_data(&mut self, data: &[u8]) {
        let offset = self.read_buffer.offset();
        self.read_buffer.set_capacity(offset + data.len());
        self.read_buffer.everything_mut()[offset..].copy_from_slice(data);
        self.read_buffer.set_offset(offset + data.len());
    }

    fn add_read(&mut self, data: &[u8]) {
        self.reads
            .push(MockRead::new(Synchronous, self.sequence_number, data));
        self.sequence_number += 1;
    }

    fn add_async_read(&mut self, data: &[u8]) {
        self.reads
            .push(MockRead::new(Async, self.sequence_number, data));
        self.sequence_number += 1;
    }

    fn setup_parser_and_send_request(&mut self) {
        // EOF.
        self.reads
            .push(MockRead::result(Synchronous, OK, self.sequence_number));
        self.sequence_number += 1;
        let mut env = Env::with_read_buffer(
            &self.reads,
            &self.writes,
            self.url.clone(),
            "GET",
            None,
            std::mem::take(&mut self.read_buffer),
            &TaskRunner::default(),
        );
        assert_eq!(
            env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
            OK
        );
        self.env = Some(env);
    }

    fn read_headers_expecting_error(&mut self, error: NetError) {
        assert_eq!(self.env().read_response_headers(), error);
    }

    fn read_headers(&mut self) {
        self.read_headers_expecting_error(OK);
    }

    /// ReadBody: reads with a `user_buf_len` buffer until the end, each result as `read_lengths` lists it, an
    /// ERR_IO_PENDING followed by the callback's.
    fn read_body(&mut self, user_buf_len: usize, read_lengths: &[NetError]) -> Vec<u8> {
        let env = self.env();
        let buffer = IoBuffer::new(user_buf_len);
        let mut body = Vec::new();
        let mut i = 0;
        loop {
            let mut rv = env.read_response_body(&buffer, user_buf_len);
            assert_eq!(rv, read_lengths[i], "read {i}");
            if rv == ERR_IO_PENDING {
                rv = env.wait_for_result();
                i += 1;
                assert_eq!(rv, read_lengths[i], "read {i}");
            }
            if rv <= 0 {
                return body;
            }
            body.extend_from_slice(&buffer.span()[..rv as usize]);
            i += 1;
        }
    }

    fn status_line(&self) -> Vec<u8> {
        self.response()
            .headers
            .as_ref()
            .expect("a head")
            .get_status_line()
            .to_vec()
    }
}

/// HTTP/0.9 works on the ports it should be enabled on.
#[test]
fn http09_port_tests() {
    // (url, the result for a response that is not Shoutcast's, the result for Shoutcast's).
    let test_cases = [
        // Default ports work, whether written or not.
        ("http://foo.com/", OK, OK),
        ("http://foo.com:80/", OK, OK),
        ("https://foo.com/", OK, OK),
        ("https://foo.com:443/", OK, OK),
        // Other ports do not.
        ("http://foo.com:8080/", ERR_INVALID_HTTP_RESPONSE, OK),
        (
            "https://foo.com:8080/",
            ERR_INVALID_HTTP_RESPONSE,
            ERR_INVALID_HTTP_RESPONSE,
        ),
        ("http://foo.com:443/", ERR_INVALID_HTTP_RESPONSE, OK),
        (
            "https://foo.com:80/",
            ERR_INVALID_HTTP_RESPONSE,
            ERR_INVALID_HTTP_RESPONSE,
        ),
    ];
    for (response, shoutcast) in [
        (&b"hello\r\nworld\r\n"[..], false),
        (b"ICY 200 blah\r\n\r\n", true),
    ] {
        for (spec, expected_09, expected_shoutcast) in test_cases {
            let expected = if shoutcast {
                expected_shoutcast
            } else {
                expected_09
            };
            let mut runner = SimpleGetRunner::new();
            runner.set_url(spec);
            runner.add_read(response);
            runner.setup_parser_and_send_request();
            runner.read_headers_expecting_error(expected);
            if expected != OK {
                continue;
            }
            assert_eq!(runner.status_line(), b"HTTP/0.9 200 OK", "{spec}");
            assert_eq!(runner.parser().received_bytes(), 0);
            runner.read_body(response.len(), &[response.len() as NetError, 0]);
            assert_eq!(runner.parser().received_bytes(), response.len() as u64);
            assert_eq!(
                runner.response().connection_info,
                HttpConnectionInfo::Http0_9
            );
        }
    }
}

#[test]
fn continue_with_body() {
    let mut runner = SimpleGetRunner::new();
    runner.set_url("http://foo.com/");
    runner.add_read(b"HTTP/1.1 100 Continue\r\n\r\nhello\r\nworld\r\n");
    runner.setup_parser_and_send_request();
    runner.read_headers_expecting_error(OK);
    assert_eq!(runner.status_line(), b"HTTP/1.1 100 Continue");
    // The next head is read after a 1xx; what follows is not one.
    runner.read_headers_expecting_error(ERR_INVALID_HTTP_RESPONSE);
}

#[test]
fn null_fails() {
    const K_TEST_HEADERS: &[u8] = b"HTTP/1.1 200 OK\r\nFoo: Bar\r\nContent-Length: 4\r\n\r\n";
    // A NUL anywhere is an error. From 4, since without "HTTP" the response is HTTP/0.9; to one before the end,
    // since "\r\n\r" ends a head.
    for i in 4..K_TEST_HEADERS.len() {
        let mut read_data = K_TEST_HEADERS.to_vec();
        read_data.insert(i, 0);
        read_data.extend_from_slice(b"body");
        let mut runner = SimpleGetRunner::new();
        runner.set_url("http://foo.test/");
        runner.add_read(&read_data);
        runner.setup_parser_and_send_request();
        runner.read_headers_expecting_error(ERR_INVALID_HTTP_RESPONSE);
    }
}

/// Shoutcast is recognized one byte at a time.
#[test]
fn shoutcast_single_byte_reads() {
    let mut runner = SimpleGetRunner::new();
    runner.set_url("http://foo.com:8080/");
    runner.add_read(b"i");
    runner.add_read(b"c");
    runner.add_read(b"Y");
    // A short head is ERR_CONNECTION_CLOSED, which HttpNetworkTransaction turns into OK.
    runner.add_read(b" Extra stuff");
    runner.setup_parser_and_send_request();
    runner.read_headers_expecting_error(OK);
    assert_eq!(runner.status_line(), b"HTTP/0.9 200 OK");
}

/// Shoutcast is any "ICY", in any case, with nothing required after it.
#[test]
fn shoutcast_weird_header() {
    let mut runner = SimpleGetRunner::new();
    runner.set_url("http://foo.com:8080/");
    runner.add_read(b"iCyCreamSundae");
    runner.setup_parser_and_send_request();
    runner.read_headers_expecting_error(OK);
    assert_eq!(runner.status_line(), b"HTTP/0.9 200 OK");
}

/// A truncated head on another port is not taken as HTTP/0.9.
#[test]
fn http09_truncated_header_port_test() {
    let mut runner = SimpleGetRunner::new();
    runner.set_url("http://foo.com:8080/");
    runner.add_read(b"HT");
    runner.setup_parser_and_send_request();
    runner.read_headers_expecting_error(ERR_INVALID_HTTP_RESPONSE);
}

/// No keep-alive and no extra data, the whole response in one read.
#[test]
fn received_bytes_normal() {
    let headers = b"HTTP/1.0 200 OK\r\nContent-Length: 7\r\n\r\n";
    let body = b"content";
    let response = [&headers[..], body].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(&response);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(body.len(), &[body.len() as NetError, 0]);
    assert_eq!(runner.parser().received_bytes(), response.len() as u64);
    assert_eq!(
        runner.response().connection_info,
        HttpConnectionInfo::Http1_0
    );
}

/// The next response's bytes are not this one's.
#[test]
fn received_bytes_excludes_next_response() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length:  8\r\n\r\n";
    let body = b"content8";
    let response = [&headers[..], body].concat();
    let data = [&response[..], b"HTTP/1.1 200 OK\r\n\r\nFOO"].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(&data);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), 39);
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(body.len(), &[body.len() as NetError, 0]);
    assert_eq!(runner.parser().received_bytes(), response.len() as u64);
    assert_eq!(runner.parser().read_buf().offset(), 0);
    assert_eq!(
        runner.response().connection_info,
        HttpConnectionInfo::Http1_1
    );
}

/// The last read holds more than the caller asked for: the body's end and the next response's start.
#[test]
fn received_bytes_multi_read_excludes_next_response() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 36\r\n\r\n";
    let user_buf_len = 32;
    let body_start = vec![b'#'; user_buf_len];
    let response_start = [&headers[..], &body_start].concat();
    let body_end = b"abcd";
    let response_end = [&body_end[..], b"HTTP/1.1 200 OK\r\n\r\nFOO"].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(&response_start);
    runner.add_read(&response_end);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(
        user_buf_len,
        &[user_buf_len as NetError, body_end.len() as NetError, 0],
    );
    assert_eq!(
        runner.parser().received_bytes(),
        (response_start.len() + body_end.len()) as u64
    );
    assert_eq!(runner.parser().read_buf().offset(), 0);
    let env = runner.env.as_ref().unwrap();
    assert!(!env.parser.can_reuse_connection(&env.socket));
}

#[test]
fn received_bytes_multi_read_excludes_extra_data() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 36\r\n\r\n";
    let user_buf_len = 32;
    let body_start = vec![b'#'; user_buf_len];
    let body_end = b"abcd";
    let body = [&body_start[..], body_end].concat();
    let read_data = [&body[..], b"HTTP/1.1 200 OK\r\n\r\nFOO"].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(headers);
    runner.add_read(&read_data);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(
        user_buf_len,
        &[user_buf_len as NetError, body_end.len() as NetError, 0],
    );
    assert_eq!(
        runner.parser().received_bytes(),
        (headers.len() + body.len()) as u64
    );
    assert_eq!(runner.parser().read_buf().offset(), 0);
    let env = runner.env.as_ref().unwrap();
    assert!(!env.parser.can_reuse_connection(&env.socket));
}

#[test]
fn received_bytes_async_multi_read_excludes_extra_data() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 36\r\n\r\n";
    let user_buf_len = 32;
    let body_start = vec![b'#'; user_buf_len];
    let body_end = b"abcd";
    let read_data = [&body_end[..], b"HTTP/1.1 200 OK\r\n\r\nFOO"].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(headers);
    runner.add_read(&body_start);
    runner.add_async_read(&read_data);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(
        user_buf_len,
        &[
            user_buf_len as NetError,
            ERR_IO_PENDING,
            body_end.len() as NetError,
            0,
        ],
    );
    assert_eq!(
        runner.parser().received_bytes(),
        (headers.len() + user_buf_len + body_end.len()) as u64
    );
    assert_eq!(runner.parser().read_buf().offset(), 0);
    let env = runner.env.as_ref().unwrap();
    assert!(!env.parser.can_reuse_connection(&env.socket));
}

#[test]
fn received_bytes_excludes_extra_data_large_buffer() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 36\r\n\r\n";
    let body = vec![b'#'; 36];
    let response = [&headers[..], &body, &[b'!'; 14]].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(&response);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(response.len(), &[body.len() as NetError, 0]);
    assert_eq!(
        runner.parser().received_bytes(),
        (headers.len() + body.len()) as u64
    );
    assert_eq!(runner.parser().read_buf().offset(), 0);
    let env = runner.env.as_ref().unwrap();
    assert!(!env.parser.can_reuse_connection(&env.socket));
}

#[test]
fn received_bytes_excludes_extra_data_small_buffer() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 36\r\n\r\n";
    let body = vec![b'#'; 36];
    let response = [&headers[..], &body, &[b'!'; 14]].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_read(&response);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(10, &[10, 10, 10, 6, 0]);
    assert_eq!(
        runner.parser().received_bytes(),
        (headers.len() + body.len()) as u64
    );
    assert_eq!(runner.parser().read_buf().offset(), 0);
    let env = runner.env.as_ref().unwrap();
    assert!(!env.parser.can_reuse_connection(&env.socket));
}

/// With no reads at all, the read buffer holding two responses, only the first is counted.
#[test]
fn received_bytes_from_read_buf_excludes_next_response() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n";
    let body = b"content";
    let response = [&headers[..], body].concat();
    let data = [&response[..], b"HTTP/1.1 200 OK\r\n\r\nFOO"].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_initial_data(&data);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(body.len(), &[body.len() as NetError, 0]);
    assert_eq!(runner.parser().received_bytes(), response.len() as u64);
    assert_eq!(runner.parser().read_buf().offset(), 0);
    let env = runner.env.as_ref().unwrap();
    assert!(!env.parser.can_reuse_connection(&env.socket));
}

/// Part of the head was left in the read buffer by an earlier parser.
#[test]
fn received_bytes_use_read_buf() {
    let buffer = b"HTTP/1.1 200 OK\r\n";
    let remaining_headers = b"Content-Length: 7\r\n\r\n";
    let headers_size = (buffer.len() + remaining_headers.len()) as u64;
    let body = b"content";
    let response = [&remaining_headers[..], body].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_initial_data(buffer);
    runner.add_read(&response);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers_size);
    runner.read_body(body.len(), &[body.len() as NetError, 0]);
    assert_eq!(
        runner.parser().received_bytes(),
        headers_size + body.len() as u64
    );
    assert_eq!(runner.parser().read_buf().offset(), 0);
}

/// The read buffer ends holding both unused bytes and bytes the chunked decoder found after its end.
#[test]
fn received_bytes_chunked_transfer_excludes_next_response() {
    let response = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
                     7\r\nChunk 1\r\n8\r\nChunky 2\r\n6\r\nTest 3\r\n0\r\n\r\n";
    let next_response = b"foo bar\r\n";
    let data = [&response[..], next_response].concat();
    let mut runner = SimpleGetRunner::new();
    runner.add_initial_data(&data);
    runner.setup_parser_and_send_request();
    runner.read_headers();
    runner.read_body(7, &[4, 3, 6, 2, 6, 0]);
    assert_eq!(runner.parser().received_bytes(), response.len() as u64);
    assert_eq!(runner.parser().read_buf().offset(), next_response.len());
}

/// Four-byte reads into a five-byte buffer, for every misalignment.
#[test]
fn received_bytes_multiple_reads() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Length: 33\r\n\r\n";
    let body = b"foo bar baz\r\nsputnik mir babushka";
    let response = [&headers[..], body].concat();
    let receive_length = 4;
    let mut runner = SimpleGetRunner::new();
    for block in response.chunks(receive_length) {
        runner.add_read(block);
    }
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(runner.parser().received_bytes(), headers.len() as u64);
    runner.read_body(receive_length + 1, &[1, 4, 4, 4, 4, 4, 4, 4, 4, 0]);
    assert_eq!(runner.parser().received_bytes(), response.len() as u64);
}

/// The timing of a response with no informational head.
fn check_non_informational_response_start(response_headers2: &[u8], response_body: &[u8]) {
    let response_headers1 = b"HTTP/1.1 200 OK\r\n";
    let response_headers_size = (response_headers1.len() + response_headers2.len()) as u64;
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    // A pause between the head's pieces lets the test advance the clock.
    let mut reads = vec![
        MockRead::new(Async, 1, response_headers1),
        MockRead::result(Async, ERR_IO_PENDING, 2),
        MockRead::new(Async, 3, response_headers2),
    ];
    if !response_body.is_empty() {
        reads.push(MockRead::new(Async, 4, response_body));
    }
    let mut env = Env::new(&reads, &writes, url("http://localhost"), "GET", None);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
        OK
    );
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=1 --> seq=2] The head's first piece is read, then the data pauses.
    let first_response_start_time = env.clock.now_ticks();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=3] The head's second piece.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        200
    );
    assert_eq!(env.parser.received_bytes(), response_headers_size);
    // With no informational head the two times are one.
    assert_eq!(
        env.parser.first_response_start_time(),
        first_response_start_time
    );
    assert_eq!(
        env.parser.non_informational_response_start_time(),
        first_response_start_time
    );

    // [seq=4] The body.
    let size = response_body.len().max(10);
    let body = IoBuffer::new(size);
    let rv = env.read_response_body(
        &body,
        if response_body.is_empty() {
            10
        } else {
            response_body.len()
        },
    );
    assert_eq!(env.get_result(rv), response_body.len() as NetError);
    assert_eq!(
        env.parser.received_bytes(),
        response_headers_size + response_body.len() as u64
    );
}

#[test]
fn non_informational_response_start() {
    check_non_informational_response_start(b"Content-Length: 7\r\n\r\n", b"content");
}

/// As NonInformationalResponseStart, with no body.
#[test]
fn non_informational_response_start_without_body() {
    check_non_informational_response_start(b"Content-Length: 0\r\n\r\n", b"");
}

/// A 100 Continue head counts in received_bytes.
#[test]
fn received_bytes_includes_continue_header() {
    let status100_1 = b"HTTP/1.1 100 ";
    let status100_2 = b"Continue\r\n\r\n";
    let status100_size = (status100_1.len() + status100_2.len()) as u64;
    let response_headers1 = b"HTTP/1.1 200 OK\r\n";
    let response_headers2 = b"Content-Length: 7\r\n\r\n";
    let response_headers_size = (response_headers1.len() + response_headers2.len()) as u64;
    let response_body = b"content";
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let reads = [
        // The 100 head, in two pieces.
        MockRead::new(Async, 1, status100_1),
        MockRead::result(Async, ERR_IO_PENDING, 2),
        MockRead::new(Async, 3, status100_2),
        MockRead::result(Async, ERR_IO_PENDING, 4),
        // The final head, in two pieces, and the body.
        MockRead::new(Async, 5, response_headers1),
        MockRead::result(Async, ERR_IO_PENDING, 6),
        MockRead::new(Async, 7, response_headers2),
        MockRead::new(Async, 8, response_body),
    ];
    let mut env = Env::new(&reads, &writes, url("http://localhost"), "GET", None);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
        OK
    );
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);

    // [seq=1 --> seq=2] The 100 head's first piece.
    let first_response_start_time = env.clock.now_ticks();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=3] Its second piece.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        100
    );
    assert_eq!(env.parser.received_bytes(), status100_size);

    // [seq=4] The data pauses before the final head.
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=5 --> seq=6] The final head's first piece.
    let non_informational_response_start_time = env.clock.now_ticks();
    env.resume();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=7] Its second piece.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    env.clock.advance(TimeDelta::from_seconds(1));
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        200
    );
    assert_eq!(
        env.parser.received_bytes(),
        status100_size + response_headers_size
    );
    assert_eq!(
        env.parser.first_response_start_time(),
        first_response_start_time
    );
    assert_eq!(
        env.parser.non_informational_response_start_time(),
        non_informational_response_start_time
    );
    assert!(
        env.parser.first_response_start_time() < env.parser.non_informational_response_start_time()
    );

    // [seq=8] The body.
    let body = IoBuffer::new(response_body.len());
    let rv = env.read_response_body(&body, response_body.len());
    assert_eq!(env.get_result(rv), response_body.len() as NetError);
    assert_eq!(
        env.parser.received_bytes(),
        status100_size + response_headers_size + response_body.len() as u64
    );
}

/// A 103 Early Hints head and the times it records.
#[test]
fn early_hints() {
    let status103_1 = b"HTTP/1.1 103 Early Hints\r\n";
    let status103_2 = b"Link: </style.css>; rel=preload; as=style\r\n";
    let status103_3 = b"Link: </script.js>; rel=preload; as=script\r\n\r\n";
    let status103_size = (status103_1.len() + status103_2.len() + status103_3.len()) as u64;
    let response_headers1 = b"HTTP/1.1 200 OK\r\n";
    let response_headers2 = b"Content-Length: 7\r\n\r\n";
    let response_headers_size = (response_headers1.len() + response_headers2.len()) as u64;
    let response_body = b"content";
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let reads = [
        // The 103 head, in three pieces.
        MockRead::new(Async, 1, status103_1),
        MockRead::result(Async, ERR_IO_PENDING, 2),
        MockRead::new(Async, 3, status103_2),
        MockRead::result(Async, ERR_IO_PENDING, 4),
        MockRead::new(Async, 5, status103_3),
        MockRead::result(Async, ERR_IO_PENDING, 6),
        // The final head, in two pieces, and the body.
        MockRead::new(Async, 7, response_headers1),
        MockRead::result(Async, ERR_IO_PENDING, 8),
        MockRead::new(Async, 9, response_headers2),
        MockRead::new(Async, 10, response_body),
    ];
    let mut env = Env::new(&reads, &writes, url("http://localhost"), "GET", None);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
        OK
    );
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);

    // [seq=1 --> seq=2] The 103 head's first piece.
    let first_response_start_time = env.clock.now_ticks();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=3 --> seq=4] Its second piece.
    env.resume();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=5] Its last piece.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        103
    );
    assert_eq!(env.parser.received_bytes(), status103_size);

    // [seq=6] The data pauses before the final head.
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=7 --> seq=8] The final head's first piece.
    let non_informational_response_start_time = env.clock.now_ticks();
    env.resume();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=9] Its second piece.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    env.clock.advance(TimeDelta::from_seconds(1));
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        200
    );
    assert_eq!(
        env.parser.received_bytes(),
        status103_size + response_headers_size
    );
    assert_eq!(
        env.parser.first_response_start_time(),
        first_response_start_time
    );
    assert_eq!(
        env.parser.first_early_hints_time(),
        first_response_start_time
    );
    assert_eq!(
        env.parser.non_informational_response_start_time(),
        non_informational_response_start_time
    );
    assert!(
        env.parser.first_response_start_time() < env.parser.non_informational_response_start_time()
    );

    // [seq=10] The body.
    let body = IoBuffer::new(response_body.len());
    let rv = env.read_response_body(&body, response_body.len());
    assert_eq!(env.get_result(rv), response_body.len() as NetError);
    assert_eq!(
        env.parser.received_bytes(),
        status103_size + response_headers_size + response_body.len() as u64
    );
}

/// One read ends a 100 head and starts the final one.
#[test]
fn mixed_response_headers() {
    let status100 = b"HTTP/1.1 100 ";
    let mixed = b"Continue\r\n\r\nHTTP/1.1 200 OK\r\n";
    let response_headers = b"Content-Length: 7\r\n\r\n";
    let status100_size = (status100.len() + 12) as u64;
    let response_headers_size = (response_headers.len() + 17) as u64;
    let response_body = b"content";
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let reads = [
        // The 100 head's first piece.
        MockRead::new(Async, 1, status100),
        MockRead::result(Async, ERR_IO_PENDING, 2),
        // Its rest, and the final head's start.
        MockRead::new(Async, 3, mixed),
        MockRead::result(Async, ERR_IO_PENDING, 4),
        // The final head's rest, and the body.
        MockRead::new(Async, 5, response_headers),
        MockRead::new(Async, 6, response_body),
    ];
    let mut env = Env::new(&reads, &writes, url("http://localhost"), "GET", None);
    assert_eq!(
        env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
        OK
    );
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);

    // [seq=1 --> seq=2] The 100 head's first piece.
    let first_response_start_time = env.clock.now_ticks();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=3 --> seq=4] Its rest, and the final head's start.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        100
    );
    assert_eq!(env.parser.received_bytes(), status100_size);

    // The final head starts in the bytes already read.
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);
    let non_informational_response_start_time = env.clock.now_ticks();
    env.run_until_paused();
    env.clock.advance(TimeDelta::from_seconds(1));

    // [seq=5] The final head's rest.
    env.resume();
    assert_eq!(env.wait_for_result(), OK);
    assert_eq!(
        env.response
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .response_code(),
        200
    );
    assert_eq!(
        env.parser.received_bytes(),
        status100_size + response_headers_size
    );
    assert_eq!(
        env.parser.first_response_start_time(),
        first_response_start_time
    );
    assert_eq!(
        env.parser.non_informational_response_start_time(),
        non_informational_response_start_time
    );
    assert!(
        env.parser.first_response_start_time() < env.parser.non_informational_response_start_time()
    );

    // [seq=6] The body.
    let body = IoBuffer::new(response_body.len());
    let rv = env.read_response_body(&body, response_body.len());
    assert_eq!(env.get_result(rv), response_body.len() as NetError);
    assert_eq!(
        env.parser.received_bytes(),
        status100_size + response_headers_size + response_body.len() as u64
    );
}

/// The body is read after the caller dropped the request body, its headers and its response: the parser let go
/// of the body once the request was sent.
#[test]
fn read_after_unowned_objects_destroyed() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET /foo.html HTTP/1.1\r\nContent-Length: 3\r\n\r\n123",
    )];
    const K_BODY_SIZE: usize = 1;
    let reads = [
        MockRead::new(Synchronous, 1, b"HTTP/1.1 200 OK\r\n"),
        MockRead::new(Synchronous, 2, b"Content-Length: 1\r\n"),
        MockRead::new(Synchronous, 3, b"Connection: Keep-Alive\r\n\r\n"),
        MockRead::new(Synchronous, 4, b"1"),
        MockRead::result(Synchronous, OK, 5),
    ];
    let (stream, upload) = shared_rc(ElementsUploadDataStream::create_with_reader(bytes_reader(
        b"123",
    )));
    assert_eq!(stream.borrow_mut().init(), OK);
    let mut env = Env::new(
        &reads,
        &writes,
        url("http://somewhere/foo.html"),
        "POST",
        Some(upload),
    );
    let request_headers = headers(&[("Content-Length", "3")]);
    assert_eq!(
        env.send_request("GET /foo.html HTTP/1.1\r\n", &request_headers),
        OK
    );
    assert_eq!(env.read_response_headers(), OK);
    assert_eq!(
        Rc::strong_count(&stream),
        1,
        "the parser let go of the body"
    );
    drop(stream);
    drop(request_headers);

    let body = IoBuffer::new(K_BODY_SIZE);
    assert_eq!(
        env.read_response_body(&body, K_BODY_SIZE),
        K_BODY_SIZE as NetError
    );
    assert_eq!(env.parser.sent_bytes(), count_write_bytes(&writes));
    assert_eq!(env.parser.received_bytes(), count_read_bytes(&reads));
}

#[test]
fn receive_one_byte_at_a_time() {
    let response_headers = b"HTTP/1.0 200 OK\r\nFoo: Bar\r\n\r\n";
    let response_body = b"hi";
    let mut runner = SimpleGetRunner::new();
    for byte in response_headers.chunks(1) {
        runner.add_read(byte);
    }
    for byte in response_body.chunks(1) {
        runner.add_read(byte);
    }
    runner.add_read(b"");
    runner.setup_parser_and_send_request();
    runner.read_headers();
    assert_eq!(
        runner
            .response()
            .headers
            .as_ref()
            .unwrap()
            .get_normalized_header(b"Foo")
            .as_deref(),
        Some(&b"Bar"[..])
    );
    assert_eq!(
        runner.read_body(response_body.len(), &[1, 1, 0]),
        response_body
    );
}

// Controls: each shows a case above can fail.

/// The mock checks what is written: a request that differs from the expected write fails the case.
#[test]
#[should_panic(expected = "the write's data")]
fn control_mismatched_write_fails() {
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let mut env = Env::new(&[], &writes, url("http://localhost"), "GET", None);
    env.send_request("POST / HTTP/1.1\r\n", &HttpRequestHeaders::new());
}

/// The truncated-header case's last head parses; a head cut one byte short does not.
#[test]
fn control_head_one_byte_short_is_truncated() {
    let writes = [MockWrite::new(Synchronous, 0, b"GET / HTTP/1.1\r\n\r\n")];
    let complete = b"HTTP/1.1 200 Ok\r\nHeader: foo\r\n\r\n";
    for (head, expected) in [
        (&complete[..], OK),
        (
            &complete[..complete.len() - 1],
            ERR_RESPONSE_HEADERS_TRUNCATED,
        ),
    ] {
        let reads = [
            MockRead::new(Synchronous, 1, head),
            MockRead::result(Synchronous, OK, 2),
        ];
        let mut env = Env::new(&reads, &writes, url("https://localhost"), "GET", None);
        assert_eq!(
            env.send_request("GET / HTTP/1.1\r\n", &HttpRequestHeaders::new()),
            OK
        );
        assert_eq!(env.read_response_headers(), expected);
    }
}

/// A head with differing Content-Length values is refused, and one with two equal values is not.
#[test]
fn control_multiple_content_length() {
    for (head, expected) in [
        (
            &b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n"[..],
            ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_LENGTH,
        ),
        (
            b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\n",
            OK,
        ),
        (
            b"HTTP/1.1 200 OK\r\nLocation: /a\r\nLocation: /b\r\n\r\n",
            ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION,
        ),
        (
            b"HTTP/1.1 200 OK\r\nContent-Disposition: a\r\nContent-Disposition: b\r\n\r\n",
            ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION,
        ),
    ] {
        let mut runner = SimpleGetRunner::new();
        runner.add_read(head);
        runner.setup_parser_and_send_request();
        runner.read_headers_expecting_error(expected);
    }
}

/// A body shorter than its Content-Length at the peer's close is ERR_CONTENT_LENGTH_MISMATCH, and a chunked one
/// without its last chunk ERR_INCOMPLETE_CHUNKED_ENCODING; a body framed by the close is complete.
#[test]
fn control_body_ended_by_close() {
    for (response, read_lengths) in [
        (
            &b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabc"[..],
            &[3, ERR_CONTENT_LENGTH_MISMATCH][..],
        ),
        (
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n",
            &[3, ERR_INCOMPLETE_CHUNKED_ENCODING],
        ),
        (b"HTTP/1.1 200 OK\r\n\r\nabc", &[3, 0]),
    ] {
        let mut runner = SimpleGetRunner::new();
        runner.add_read(response);
        runner.setup_parser_and_send_request();
        runner.read_headers();
        runner.read_body(16, read_lengths);
    }
}
