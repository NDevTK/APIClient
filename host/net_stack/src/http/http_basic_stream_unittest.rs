//! HttpBasicStream over a plain stream socket (MockTCPClientSocket over SequencedSocketData), driven through the
//! HttpStream trait: the request line it generates, a response read through it, reuse of its connection by the
//! next stream, and Close. Chromium has no unittest of its own for it at 155.0.8059.84; HttpNetworkTransaction's
//! tests drive it there.

use crate::url::gurl::Gurl;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::http_basic_stream::HttpBasicStream;
use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use super::http_stream::HttpStream;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::load_timing_info::{ConnectTiming, LoadTimingInfo};
use crate::base::net_errors::*;
use crate::base::request_priority::{DEFAULT_PRIORITY, DEFAULT_PRIORITY_INCREMENTAL};
use crate::base::time::{Clock, Time, TimeTicks};
use crate::socket::socket_test_util::*;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};

use IoMode::{Async, Synchronous};

struct FixedClock;

impl Clock for FixedClock {
    fn now(&mut self) -> Time {
        Time::from_time_t(1234)
    }

    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(1234)
    }
}

fn request(spec: &str, method: &str) -> Rc<HttpRequestInfo> {
    Rc::new(HttpRequestInfo {
        url: Gurl::new(spec),
        method: method.as_bytes().to_vec(),
        upload_data_stream: None,
        priority_incremental: DEFAULT_PRIORITY_INCREMENTAL,
    })
}

type Stream = Rc<HttpBasicStream<MockTcpClientSocket>>;

/// TestCompletionCallback: the result its callback was run with, not yet taken.
#[derive(Clone, Default)]
struct TestCompletionCallback(Rc<Cell<Option<NetError>>>);

impl TestCompletionCallback {
    fn callback(&self) -> CompletionOnceCallback {
        let result = self.0.clone();
        Box::new(move |rv| {
            assert_eq!(result.replace(Some(rv)), None, "the callback runs once");
        })
    }
}

struct Env {
    tasks: TaskRunner,
    data: Rc<RefCell<SequencedSocketData>>,
    stream: Stream,
    callback: TestCompletionCallback,
}

impl Env {
    fn new(reads: &[MockRead], writes: &[MockWrite], is_for_get_to_http_proxy: bool) -> Self {
        let tasks = TaskRunner::default();
        let data = Rc::new(RefCell::new(SequencedSocketData::new(
            reads, writes, &tasks,
        )));
        let socket = MockTcpClientSocket::new(data.clone(), &tasks);
        let stream = HttpBasicStream::new(
            StreamSocketHandle::new(socket, SocketReuseType::Unused),
            is_for_get_to_http_proxy,
            Box::new(FixedClock),
        );
        Self {
            tasks,
            data,
            stream,
            callback: TestCompletionCallback::default(),
        }
    }

    /// Runs one posted task, forwarding what the socket answers to the stream as its owner does.
    fn run_task(&self, task: Task) {
        match task {
            Task::SequencedReadComplete => {
                let read = self.data.borrow_mut().on_read_complete();
                let ready = self.stream.socket_mut().on_read_complete(read);
                self.stream.on_read_ready(ready);
            }
            Task::SequencedWriteComplete => {
                let rv = self.data.borrow_mut().on_write_complete();
                let written = self.stream.socket_mut().on_write_complete(rv);
                self.stream.on_io_complete(written);
            }
            Task::ReadIfReadyCallback(r) => {
                let ready = self.stream.socket_mut().run_read_if_ready_callback(r);
                if let Some(ready) = ready {
                    self.stream.on_read_ready(ready);
                }
            }
            Task::WriteCallback(r) => {
                let written = self.stream.socket_mut().run_write_callback(r);
                self.stream.on_io_complete(written);
            }
            Task::Run(_) => unreachable!("no upload stream posts here"),
        }
    }

    /// TestCompletionCallback::GetResult: runs posted tasks until the callback has run.
    fn get_result(&self, rv: NetError) -> NetError {
        if rv != ERR_IO_PENDING {
            assert_eq!(
                self.callback.0.get(),
                None,
                "an answered operation runs no callback"
            );
            return rv;
        }
        loop {
            if let Some(rv) = self.callback.0.take() {
                return rv;
            }
            let task = self
                .tasks
                .borrow_mut()
                .pop_front()
                .expect("a task runs while the stream waits");
            self.run_task(task);
        }
    }

    fn initialize_stream(&self, can_send_early: bool) -> NetError {
        self.stream
            .initialize_stream(can_send_early, DEFAULT_PRIORITY, self.callback.callback())
    }

    fn send_request(
        &self,
        headers: &HttpRequestHeaders,
        response: &Rc<RefCell<HttpResponseInfo>>,
    ) -> NetError {
        self.stream
            .send_request(headers, response.clone(), self.callback.callback())
    }

    fn read_response_headers(&self) -> NetError {
        self.stream.read_response_headers(self.callback.callback())
    }

    fn read_body(&self) -> Vec<u8> {
        let buf = IoBuffer::new(64);
        let mut body = Vec::new();
        loop {
            let rv = self
                .stream
                .read_response_body(&buf, 64, self.callback.callback());
            let rv = self.get_result(rv);
            assert!(rv >= 0, "{rv}");
            if rv == 0 {
                return body;
            }
            body.extend_from_slice(&buf.span()[..rv as usize]);
        }
    }
}

fn keep_alive_headers(host: &str) -> HttpRequestHeaders {
    let mut headers = HttpRequestHeaders::new();
    headers.set_header(b"Host", host.as_bytes());
    headers.set_header(b"Connection", b"keep-alive");
    headers
}

/// A GET whose writes and reads complete in tasks, then a second request on the reused connection.
#[test]
fn get_then_reuse() {
    let writes = [
        MockWrite::new(
            Async,
            0,
            b"GET /a?b=1 HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
        ),
        MockWrite::new(
            Synchronous,
            3,
            b"HEAD /c HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
        ),
    ];
    let reads = [
        MockRead::new(Async, 1, b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"),
        MockRead::new(Async, 2, b"hello"),
        MockRead::new(
            Synchronous,
            4,
            b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\n",
        ),
    ];
    let mut env = Env::new(&reads, &writes, false);
    env.stream
        .register_request(request("http://example.com/a?b=1#frag", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    assert!(!env.stream.is_connection_reused());
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    let rv = env.send_request(&keep_alive_headers("example.com"), &response);
    assert_eq!(rv, ERR_IO_PENDING);
    assert_eq!(env.get_result(rv), OK);
    let rv = env.read_response_headers();
    assert_eq!(rv, ERR_IO_PENDING);
    assert_eq!(env.get_result(rv), OK);
    assert_eq!(
        response.borrow().headers.as_ref().unwrap().response_code(),
        200
    );
    assert_eq!(env.read_body(), b"hello");
    assert!(env.stream.is_response_body_complete());
    assert!(env.stream.can_reuse_connection());
    assert_eq!(
        env.stream.get_total_sent_bytes(),
        count_write_bytes(&writes[..1])
    );
    assert_eq!(
        env.stream.get_total_received_bytes(),
        count_read_bytes(&reads[..2])
    );
    assert_eq!(env.stream.get_remote_endpoint(), Ok(mock_peer_address()));
    assert!(env.stream.get_ssl_info().is_none());

    // The connection carries the next request.
    let next = env.stream.renew_basic_stream_for_auth();
    env.stream.destroy();
    env.stream = next;
    env.stream.set_connection_reused();
    assert!(env.stream.is_connection_reused());
    env.stream
        .register_request(request("http://example.com/c", "HEAD"));
    assert_eq!(env.initialize_stream(true), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    assert_eq!(env.read_response_headers(), OK);
    // A HEAD response has no body, whatever its Content-Length.
    assert!(env.stream.is_response_body_complete());
    assert!(env.data.borrow().all_read_data_consumed());
    assert!(env.data.borrow().all_write_data_consumed());
    env.stream.destroy();
}

/// RenewStreamForAuth through the trait hands the connection to a stream that carries the next request.
#[test]
fn renew_stream_for_auth_through_trait() {
    let writes = [
        MockWrite::new(
            Synchronous,
            0,
            b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
        ),
        MockWrite::new(
            Synchronous,
            2,
            b"GET /auth HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
        ),
    ];
    let reads = [
        MockRead::new(
            Synchronous,
            1,
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n",
        ),
        MockRead::new(
            Synchronous,
            3,
            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
        ),
    ];
    let env = Env::new(&reads, &writes, false);
    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    assert_eq!(env.read_response_headers(), OK);
    assert!(env.stream.is_response_body_complete());

    let next: Rc<dyn HttpStream> = env
        .stream
        .renew_stream_for_auth()
        .expect("an HTTP/1.x connection carries the next request");
    env.stream.destroy();
    next.register_request(request("http://example.com/auth", "GET"));
    assert_eq!(
        next.initialize_stream(true, DEFAULT_PRIORITY, env.callback.callback()),
        OK
    );
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        next.send_request(
            &keep_alive_headers("example.com"),
            response.clone(),
            env.callback.callback()
        ),
        OK
    );
    assert_eq!(next.read_response_headers(env.callback.callback()), OK);
    assert_eq!(
        response.borrow().headers.as_ref().unwrap().response_code(),
        200
    );
    assert!(env.data.borrow().all_write_data_consumed());
    next.destroy();
}

/// A GET to an HTTP proxy names the absolute URL, without its credentials and fragment.
#[test]
fn get_to_http_proxy_names_absolute_url() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET http://example.com/a?b HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
    )];
    let env = Env::new(&[], &writes, true);
    env.stream
        .register_request(request("http://u:p@example.com/a?b#f", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    env.stream.destroy();
}

/// Connection: close makes the connection unusable after the response; Close then disconnects the socket.
#[test]
fn close_not_reusable_disconnects() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
    )];
    let reads = [
        MockRead::new(
            Synchronous,
            1,
            b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok",
        ),
        MockRead::result(Synchronous, OK, 2),
    ];
    let env = Env::new(&reads, &writes, false);
    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    assert_eq!(env.read_response_headers(), OK);
    assert_eq!(env.read_body(), b"ok");
    assert!(!env.stream.can_reuse_connection());
    assert!(env.stream.socket_mut().is_connected());
    env.stream.close(true);
    // The handle let go of the socket.
    assert_eq!(
        env.stream.get_remote_endpoint(),
        Err(ERR_SOCKET_NOT_CONNECTED)
    );
    assert!(!env.stream.can_reuse_connection());
    env.stream.destroy();
}

/// Close while a read waits: the connection goes, and the read's callback never runs.
#[test]
fn close_drops_waiting_callback() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
    )];
    let reads = [MockRead::new(
        Async,
        1,
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
    )];
    let env = Env::new(&reads, &writes, false);
    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    assert_eq!(env.read_response_headers(), ERR_IO_PENDING);
    env.stream.close(true);
    assert_eq!(
        env.stream.get_remote_endpoint(),
        Err(ERR_SOCKET_NOT_CONNECTED)
    );
    // The read the socket posted has no socket left to complete on.
    assert_eq!(env.callback.0.get(), None);
    env.stream.destroy();
}

/// A callback re-enters the stream: the response headers' callback starts the body's read, which the same
/// socket signal then completes.
#[test]
fn callback_reenters_stream() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
    )];
    let reads = [
        MockRead::new(Async, 1, b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n"),
        MockRead::new(Async, 2, b"abc"),
    ];
    let env = Env::new(&reads, &writes, false);
    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    let buf = IoBuffer::new(8);
    let body_rv = Rc::new(Cell::new(None));
    let stream = Rc::downgrade(&env.stream);
    let (read_buf, body_rv_in) = (buf.clone(), body_rv.clone());
    let body_callback = env.callback.callback();
    let rv = env.stream.read_response_headers(Box::new(move |rv| {
        assert_eq!(rv, OK);
        let stream = stream.upgrade().expect("the stream outlives its callback");
        body_rv_in.set(Some(stream.read_response_body(&read_buf, 8, body_callback)));
    }));
    assert_eq!(rv, ERR_IO_PENDING);
    let task = env.tasks.borrow_mut().pop_front().unwrap();
    env.run_task(task);
    assert_eq!(body_rv.get(), Some(ERR_IO_PENDING));
    assert_eq!(env.get_result(ERR_IO_PENDING), 3);
    assert_eq!(&buf.span()[..3], b"abc");
    env.stream.destroy();
}

/// GetLoadTimingInfo: nothing before the stream is initialized; then the handle's connect times for a fresh
/// socket, and the response's start once its head is read; a reused socket has no connect times.
#[test]
fn load_timing() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
    )];
    let reads = [MockRead::new(
        Synchronous,
        1,
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",
    )];
    let tasks = TaskRunner::default();
    let data = Rc::new(RefCell::new(SequencedSocketData::new(
        &reads, &writes, &tasks,
    )));
    let mut connection = StreamSocketHandle::new(
        MockTcpClientSocket::new(data.clone(), &tasks),
        SocketReuseType::Unused,
    );
    let connect_timing = ConnectTiming {
        connect_start: TimeTicks::from_microseconds(10),
        connect_end: TimeTicks::from_microseconds(20),
        ..ConnectTiming::default()
    };
    connection.set_connect_timing(connect_timing);
    let mut env = Env {
        tasks,
        data,
        stream: HttpBasicStream::new(connection, false, Box::new(FixedClock)),
        callback: TestCompletionCallback::default(),
    };

    let mut load_timing_info = LoadTimingInfo::default();
    assert!(!env.stream.get_load_timing_info(&mut load_timing_info));

    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(env.initialize_stream(false), OK);
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        env.send_request(&keep_alive_headers("example.com"), &response),
        OK
    );
    assert_eq!(env.read_response_headers(), OK);

    let mut load_timing_info = LoadTimingInfo::default();
    assert!(env.stream.get_load_timing_info(&mut load_timing_info));
    assert!(!load_timing_info.socket_reused);
    assert_eq!(connect_timing, load_timing_info.connect_timing);
    // FixedClock's reading when the head's first byte arrived.
    assert_eq!(
        TimeTicks::from_microseconds(1234),
        load_timing_info.receive_headers_start
    );
    assert_eq!(
        TimeTicks::from_microseconds(1234),
        load_timing_info.receive_non_informational_headers_start
    );
    assert!(load_timing_info.first_early_hints_time.is_null());

    // The connection's next stream reuses the socket, so it has no connect times.
    let next = env.stream.renew_basic_stream_for_auth();
    env.stream.destroy();
    env.stream = next;
    env.stream.set_connection_reused();
    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(env.initialize_stream(true), OK);
    let mut load_timing_info = LoadTimingInfo::default();
    assert!(env.stream.get_load_timing_info(&mut load_timing_info));
    assert!(load_timing_info.socket_reused);
    assert_eq!(ConnectTiming::default(), load_timing_info.connect_timing);
    env.stream.destroy();
}
