//! HttpBasicStream over a plain stream socket (MockTCPClientSocket over SequencedSocketData): the request line it
//! generates, a response read through it, reuse of its connection by the next stream, and Close. Chromium has no
//! unittest of its own for it at 155.0.8059.84; HttpNetworkTransaction's tests drive it there.

use crate::url::gurl::Gurl;
use std::cell::RefCell;
use std::rc::Rc;

use super::http_basic_stream::HttpBasicStream;
use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use crate::base::io_buffer::IoBuffer;
use crate::base::load_timing_info::{ConnectTiming, LoadTimingInfo};
use crate::base::net_errors::*;
use crate::base::request_priority::DEFAULT_PRIORITY_INCREMENTAL;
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

fn request(spec: &str, method: &str) -> HttpRequestInfo {
    HttpRequestInfo {
        url: Gurl::new(spec),
        method: method.as_bytes().to_vec(),
        upload_data_stream: None,
        priority_incremental: DEFAULT_PRIORITY_INCREMENTAL,
    }
}

struct Env {
    tasks: TaskRunner,
    data: Rc<RefCell<SequencedSocketData>>,
    stream: HttpBasicStream<MockTcpClientSocket>,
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
        );
        Self {
            tasks,
            data,
            stream,
        }
    }

    /// Runs posted tasks into the stream until it answers.
    fn get_result(&mut self, mut rv: NetError) -> NetError {
        while rv == ERR_IO_PENDING {
            let task = self
                .tasks
                .borrow_mut()
                .pop_front()
                .expect("a task runs while the stream waits");
            rv = match task {
                Task::SequencedReadComplete => {
                    let read = self.data.borrow_mut().on_read_complete();
                    let ready = self.stream.socket_mut().on_read_complete(read);
                    self.stream.on_read_ready(ready)
                }
                Task::SequencedWriteComplete => {
                    let rv = self.data.borrow_mut().on_write_complete();
                    let written = self.stream.socket_mut().on_write_complete(rv);
                    self.stream.on_io_complete(written)
                }
                Task::ReadIfReadyCallback(r) => {
                    match self.stream.socket_mut().run_read_if_ready_callback(r) {
                        Some(ready) => self.stream.on_read_ready(ready),
                        None => ERR_IO_PENDING,
                    }
                }
                Task::WriteCallback(r) => {
                    let written = self.stream.socket_mut().run_write_callback(r);
                    self.stream.on_io_complete(written)
                }
                Task::Run(_) => unreachable!("no upload stream posts here"),
            };
        }
        rv
    }

    fn read_body(&mut self) -> Vec<u8> {
        let buf = IoBuffer::new(64);
        let mut body = Vec::new();
        loop {
            let rv = self.stream.read_response_body(&buf, 64);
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
    assert_eq!(
        env.stream.initialize_stream(false, Box::new(FixedClock)),
        OK
    );
    assert!(!env.stream.is_connection_reused());
    let rv = env.stream.send_request(&keep_alive_headers("example.com"));
    assert_eq!(rv, ERR_IO_PENDING);
    assert_eq!(env.get_result(rv), OK);
    let rv = env.stream.read_response_headers();
    assert_eq!(env.get_result(rv), OK);
    let headers = env.stream.response_info().headers.as_ref().unwrap();
    assert_eq!(headers.response_code(), 200);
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
    let Env { data, stream, .. } = env;
    let mut next = stream.renew_stream_for_auth();
    next.set_connection_reused();
    assert!(next.is_connection_reused());
    next.register_request(request("http://example.com/c", "HEAD"));
    assert_eq!(next.initialize_stream(true, Box::new(FixedClock)), OK);
    assert_eq!(next.send_request(&keep_alive_headers("example.com")), OK);
    assert_eq!(next.read_response_headers(), OK);
    // A HEAD response has no body, whatever its Content-Length.
    assert!(next.is_response_body_complete());
    assert!(data.borrow().all_read_data_consumed());
    assert!(data.borrow().all_write_data_consumed());
}

/// A GET to an HTTP proxy names the absolute URL, without its credentials and fragment.
#[test]
fn get_to_http_proxy_names_absolute_url() {
    let writes = [MockWrite::new(
        Synchronous,
        0,
        b"GET http://example.com/a?b HTTP/1.1\r\nHost: example.com\r\nConnection: keep-alive\r\n\r\n",
    )];
    let mut env = Env::new(&[], &writes, true);
    env.stream
        .register_request(request("http://u:p@example.com/a?b#f", "GET"));
    assert_eq!(
        env.stream.initialize_stream(false, Box::new(FixedClock)),
        OK
    );
    assert_eq!(
        env.stream.send_request(&keep_alive_headers("example.com")),
        OK
    );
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
    let mut env = Env::new(&reads, &writes, false);
    env.stream
        .register_request(request("http://example.com/", "GET"));
    assert_eq!(
        env.stream.initialize_stream(false, Box::new(FixedClock)),
        OK
    );
    assert_eq!(
        env.stream.send_request(&keep_alive_headers("example.com")),
        OK
    );
    assert_eq!(env.stream.read_response_headers(), OK);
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
    let mut stream = HttpBasicStream::new(connection, false);

    let mut load_timing_info = LoadTimingInfo::default();
    assert!(!stream.get_load_timing_info(&mut load_timing_info));

    stream.register_request(request("http://example.com/", "GET"));
    assert_eq!(stream.initialize_stream(false, Box::new(FixedClock)), OK);
    assert_eq!(stream.send_request(&keep_alive_headers("example.com")), OK);
    assert_eq!(stream.read_response_headers(), OK);

    let mut load_timing_info = LoadTimingInfo::default();
    assert!(stream.get_load_timing_info(&mut load_timing_info));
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
    let mut next = stream.renew_stream_for_auth();
    next.set_connection_reused();
    next.register_request(request("http://example.com/", "GET"));
    assert_eq!(next.initialize_stream(true, Box::new(FixedClock)), OK);
    let mut load_timing_info = LoadTimingInfo::default();
    assert!(next.get_load_timing_info(&mut load_timing_info));
    assert!(load_timing_info.socket_reused);
    assert_eq!(ConnectTiming::default(), load_timing_info.connect_timing);
}
