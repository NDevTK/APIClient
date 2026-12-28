//! The HTTP/1.x cases of net/http/http_network_transaction_unittest.cc at 159.0.8154.112 over a plain connection,
//! driven against HttpNetworkTransaction with a test session in place of HttpNetworkSession: a pool that hands
//! out an idle socket of its one group, or a new MockTCPClientSocket over the next socket data provider, as
//! MockClientSocketFactory does. Assertions on the NetLog, histograms, load timing and byte counts are not
//! ported: the port has none of them.

use crate::http::http_stream::HttpStream;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::http_basic_stream::HttpBasicStream;
use super::http_network_transaction::{
    HttpNetworkTransaction, HttpStreamFactory, HttpStreamRequest,
};
use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use super::http_version::HttpVersion;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::elements_upload_data_stream::ElementsUploadDataStream;
use crate::base::host_port_pair::HostPortPair;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::*;
use crate::base::proxy_chain::ProxyChain;
use crate::base::proxy_server::{ProxyServer, Scheme};
use crate::base::request_priority::{DEFAULT_PRIORITY, RequestPriority};
use crate::base::time::{Clock, Time, TimeTicks};
use crate::base::upload_bytes_element_reader::UploadBytesElementReader;
use crate::socket::socket_test_util::*;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::{SocketReuseType, StreamSocketHandle};
use crate::ssl::ssl_config::NextProto;
use url::Url;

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

/// MockRead(data): a synchronous read of `data`.
fn read(data: &str) -> MockRead {
    MockRead::new(Synchronous, 0, data.as_bytes())
}

/// MockRead(mode, result): a read answering `result`, OK being the peer's end of stream.
fn read_result(mode: IoMode, result: NetError) -> MockRead {
    MockRead::result(mode, result, 0)
}

fn write(data: &str) -> MockWrite {
    MockWrite::new(Synchronous, 0, data.as_bytes())
}

/// One socket the session made: its own task runner, so a posted completion reaches the stream over it.
struct SocketEntry {
    tasks: TaskRunner,
    stream: RefCell<Weak<HttpBasicStream<MockTcpClientSocket>>>,
}

/// A stream request, cancelled when dropped.
struct StreamRequest(Rc<Cell<bool>>);

impl HttpStreamRequest for StreamRequest {
    fn negotiated_protocol(&self) -> Option<NextProto> {
        None
    }
}

impl Drop for StreamRequest {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

/// HttpNetworkSession's stream factory over MockClientSocketFactory and the transport pool of one group.
struct Session {
    this: Weak<Session>,
    providers: RefCell<VecDeque<Rc<RefCell<dyn SocketDataProvider>>>>,
    idle: RefCell<Vec<(Rc<SocketEntry>, MockTcpClientSocket)>>,
    entries: RefCell<Vec<Rc<SocketEntry>>>,
    proxy_chain: ProxyChain,
    tasks: TaskRunner,
}

impl Session {
    fn new(proxy_chain: ProxyChain) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            providers: RefCell::default(),
            idle: RefCell::default(),
            entries: RefCell::default(),
            proxy_chain,
            tasks: TaskRunner::default(),
        })
    }

    fn add_socket_data_provider(&self, data: StaticSocketDataProvider) {
        self.providers
            .borrow_mut()
            .push_back(Rc::new(RefCell::new(data)));
    }

    fn idle_socket_count(&self) -> usize {
        self.idle.borrow().len()
    }

    /// The stream for one request: an idle socket the pool still finds connected, or a new one.
    fn make_stream(&self, request: &HttpRequestInfo) -> Rc<HttpBasicStream<MockTcpClientSocket>> {
        let reused = self.idle.borrow_mut().pop();
        let (entry, socket, reuse_type) = match reused {
            Some((entry, socket)) => (entry, socket, SocketReuseType::ReusedIdle),
            None => {
                let data = self
                    .providers
                    .borrow_mut()
                    .pop_front()
                    .expect("a socket data provider for each new connection");
                let entry = Rc::new(SocketEntry {
                    tasks: TaskRunner::default(),
                    stream: RefCell::default(),
                });
                self.entries.borrow_mut().push(entry.clone());
                let socket = MockTcpClientSocket::new(data, &entry.tasks);
                (entry, socket, SocketReuseType::Unused)
            }
        };
        let session = self.this.clone();
        let released = entry.clone();
        let handle = StreamSocketHandle::from_pool(
            socket,
            reuse_type,
            Box::new(move |socket: MockTcpClientSocket| {
                // TransportClientSocketPool::ReleaseSocket keeps a socket that is connected and idle.
                if let Some(session) = session.upgrade()
                    && socket.is_connected_and_idle()
                {
                    session.idle.borrow_mut().push((released, socket));
                }
            }),
        );
        let is_for_get_to_http_proxy =
            self.proxy_chain.is_get_to_proxy_allowed() && request.url.scheme() == "http";
        let stream = HttpBasicStream::new(handle, is_for_get_to_http_proxy, Box::new(FixedClock));
        entry.stream.replace(Rc::downgrade(&stream));
        stream
    }

    /// Runs one task: the session's own first, then each socket's, as one loop would.
    fn run_one_task(&self) -> bool {
        let task = self.tasks.borrow_mut().pop_front();
        if let Some(task) = task {
            let Task::Run(f) = task else {
                unreachable!("the session posts closures only")
            };
            assert!(f().is_none());
            return true;
        }
        let entries = self.entries.borrow().clone();
        for entry in entries {
            let task = entry.tasks.borrow_mut().pop_front();
            let Some(task) = task else {
                continue;
            };
            let stream = entry.stream.borrow().upgrade();
            match task {
                Task::ReadIfReadyCallback(r) => {
                    if let Some(stream) = stream {
                        let ready = stream.socket_mut().run_read_if_ready_callback(r);
                        if let Some(ready) = ready {
                            stream.on_read_ready(ready);
                        }
                    }
                }
                Task::WriteCallback(r) => {
                    let stream = stream.expect("a pending write's stream lives");
                    let written = stream.socket_mut().run_write_callback(r);
                    stream.on_io_complete(written);
                }
                _ => {
                    unreachable!("a StaticSocketDataProvider's socket posts its own callbacks only")
                }
            }
            return true;
        }
        false
    }

    /// WaitForResult: runs tasks until `result` holds the callback's result.
    fn wait_for(&self, result: &TestCompletionCallback) -> NetError {
        loop {
            if let Some(rv) = result.0.take() {
                return rv;
            }
            assert!(self.run_one_task(), "a task runs while an operation waits");
        }
    }

    /// GetResult: `rv`, or the callback's result once it answered ERR_IO_PENDING.
    fn get_result(&self, rv: NetError, result: &TestCompletionCallback) -> NetError {
        if rv == ERR_IO_PENDING {
            self.wait_for(result)
        } else {
            rv
        }
    }

    fn run_until_idle(&self) {
        while self.run_one_task() {}
    }
}

impl HttpStreamFactory for Session {
    fn now_ticks(&self) -> TimeTicks {
        TimeTicks::from_microseconds(1)
    }

    fn request_stream(
        &self,
        request_info: &Rc<HttpRequestInfo>,
        _priority: RequestPriority,
        delegate: Weak<HttpNetworkTransaction>,
        _enable_ip_based_pooling: bool,
        _enable_alternative_services: bool,
    ) -> Box<dyn HttpStreamRequest> {
        let cancelled = Rc::new(Cell::new(false));
        let session = self.this.clone();
        let request = request_info.clone();
        let flag = cancelled.clone();
        self.tasks
            .borrow_mut()
            .push_back(Task::Run(Box::new(move || {
                if flag.get() {
                    return None;
                }
                let session = session
                    .upgrade()
                    .expect("the session outlives its requests");
                let stream = session.make_stream(&request);
                if let Some(transaction) = delegate.upgrade() {
                    transaction.on_stream_ready(session.proxy_chain.clone(), stream);
                }
                None
            })));
        Box::new(StreamRequest(cancelled))
    }

    fn drain(&self, _stream: Rc<dyn HttpStream>) {
        unreachable!("every test here reads its bodies to the end");
    }
}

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

fn request(method: &str, url: &str) -> HttpRequestInfo {
    HttpRequestInfo {
        method: method.as_bytes().to_vec(),
        ..HttpRequestInfo::new(Url::parse(url, None).expect("an address"))
    }
}

/// A body of `bytes` (ElementsUploadDataStream over an UploadBytesElementReader).
fn body(bytes: &[u8]) -> HttpRequestInfo {
    let mut r = request("POST", "http://www.foo.com/");
    r.upload_data_stream = Some(ElementsUploadDataStream::create_with_reader(Box::new(
        UploadBytesElementReader::new(bytes.to_vec()),
    )));
    r
}

/// Starts `request` on a new transaction and waits for its head.
fn start(
    session: &Rc<Session>,
    request: HttpRequestInfo,
) -> (Rc<HttpNetworkTransaction>, NetError) {
    let trans = HttpNetworkTransaction::new(DEFAULT_PRIORITY, session.clone());
    let callback = TestCompletionCallback::default();
    let rv = trans.start(Rc::new(request), callback.callback());
    assert_eq!(rv, ERR_IO_PENDING);
    let rv = session.wait_for(&callback);
    (trans, rv)
}

/// ReadTransaction: the body read to its end, or the error that ended it.
fn read_transaction(
    session: &Session,
    trans: &HttpNetworkTransaction,
) -> Result<Vec<u8>, NetError> {
    let mut out = Vec::new();
    let buf = IoBuffer::new(4);
    loop {
        let callback = TestCompletionCallback::default();
        let rv = trans.read(&buf, buf.size(), callback.callback());
        let rv = session.get_result(rv, &callback);
        if rv < 0 {
            return Err(rv);
        }
        if rv == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&buf.span()[..rv as usize]);
    }
}

fn status_line(trans: &HttpNetworkTransaction) -> String {
    let response = trans.get_response_info();
    let response = response.borrow();
    String::from_utf8_lossy(response.headers.as_ref().unwrap().get_status_line()).into_owned()
}

/// The result, status line and body of SimpleGetHelperForData: a GET of http://www.example.org/ over
/// `providers`.
struct SimpleGetHelperResult {
    rv: NetError,
    status_line: String,
    response_data: Vec<u8>,
}

fn simple_get_helper_for_data(providers: Vec<StaticSocketDataProvider>) -> SimpleGetHelperResult {
    let session = Session::new(ProxyChain::direct());
    for p in providers {
        session.add_socket_data_provider(p);
    }
    let (trans, rv) = start(&session, request("GET", "http://www.example.org/"));
    let mut out = SimpleGetHelperResult {
        rv,
        status_line: String::new(),
        response_data: Vec::new(),
    };
    if rv != OK {
        trans.destroy();
        return out;
    }
    out.status_line = status_line(&trans);
    // The mock connection's peer.
    assert_eq!(
        trans.get_response_info().borrow().remote_endpoint,
        mock_peer_address()
    );
    // BuildRequestHeaders' fields for a GET.
    let headers = trans.request_headers();
    let names: Vec<&[u8]> = headers.headers().iter().map(|h| h.key.as_slice()).collect();
    assert_eq!(names, [b"Host".as_slice(), b"Connection"]);
    out.response_data = read_transaction(&session, &trans).expect("the body reads to its end");
    trans.destroy();
    out
}

fn simple_get_helper(data_reads: &[MockRead]) -> SimpleGetHelperResult {
    let data_writes = [write(
        "GET / HTTP/1.1\r\nHost: www.example.org\r\nConnection: keep-alive\r\n\r\n",
    )];
    simple_get_helper_for_data(vec![StaticSocketDataProvider::new(
        data_reads,
        &data_writes,
    )])
}

/// SimpleGET.
#[test]
fn simple_get() {
    let out = simple_get_helper(&[
        read("HTTP/1.0 200 OK\r\n\r\n"),
        read("hello world"),
        read_result(Synchronous, OK),
    ]);
    assert_eq!(out.rv, OK);
    assert_eq!(out.status_line, "HTTP/1.0 200 OK");
    assert_eq!(out.response_data, b"hello world");
}

/// SimpleGETNoHeaders: a response with no status line is HTTP/0.9.
#[test]
fn simple_get_no_headers() {
    let out = simple_get_helper(&[read("hello world"), read_result(Synchronous, OK)]);
    assert_eq!(out.rv, OK);
    assert_eq!(out.status_line, "HTTP/0.9 200 OK");
    assert_eq!(out.response_data, b"hello world");
}

/// SimpleGETNoHeadersWeirdPort: HTTP/0.9 is refused on a port other than the scheme's default.
#[test]
fn simple_get_no_headers_weird_port() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[read("hello world"), read_result(Synchronous, OK)],
        &[],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.example.com:2000/"));
    assert_eq!(rv, ERR_INVALID_HTTP_RESPONSE);
    trans.destroy();
}

/// ChunkedEncoding: bytes after the last chunk are not the body's.
#[test]
fn chunked_encoding() {
    let out = simple_get_helper(&[
        read("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"),
        read("5\r\nHello\r\n"),
        read("1\r\n"),
        read(" \r\n"),
        read("5\r\nworld\r\n"),
        read("0\r\n\r\nHTTP/1.1 200 OK\r\n"),
        read_result(Synchronous, OK),
    ]);
    assert_eq!(out.rv, OK);
    assert_eq!(out.status_line, "HTTP/1.1 200 OK");
    assert_eq!(out.response_data, b"Hello world");
}

/// MultipleContentLengthHeadersNoTransferEncoding.
#[test]
fn multiple_content_length_headers_no_transfer_encoding() {
    let out = simple_get_helper(&[
        read("HTTP/1.1 200 OK\r\n"),
        read("Content-Length: 10\r\n"),
        read("Content-Length: 5\r\n\r\n"),
    ]);
    assert_eq!(out.rv, ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_LENGTH);
}

/// Head: a HEAD's response has no body, whatever its Content-Length says.
#[test]
fn head() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 404 Not Found\r\n"),
            read("Server: Blah\r\n"),
            read("Content-Length: 1234\r\n\r\n"),
            read_result(Synchronous, ERR_UNEXPECTED),
        ],
        &[write(
            "HEAD / HTTP/1.1\r\nHost: www.example.org\r\nConnection: keep-alive\r\n\r\n",
        )],
    ));
    let (trans, rv) = start(&session, request("HEAD", "http://www.example.org/"));
    assert_eq!(rv, OK);
    {
        let response = trans.get_response_info();
        let response = response.borrow();
        let headers = response.headers.as_ref().unwrap();
        assert_eq!(headers.get_content_length(), Some(1234));
        assert_eq!(headers.get_status_line(), b"HTTP/1.1 404 Not Found");
        assert_eq!(
            headers.get_first_header(b"Server"),
            Some(b"Blah".as_slice())
        );
    }
    assert_eq!(read_transaction(&session, &trans), Ok(Vec::new()));
    trans.destroy();
}

/// ReuseConnection: the second transaction takes the first one's connection from the pool.
#[test]
fn reuse_connection() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"),
            read("hello"),
            read("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"),
            read("world"),
            read_result(Synchronous, OK),
        ],
        &[],
    ));
    for expected in [b"hello", b"world"] {
        let (trans, rv) = start(&session, request("GET", "http://www.example.org/"));
        assert_eq!(rv, OK);
        assert_eq!(status_line(&trans), "HTTP/1.1 200 OK");
        assert_eq!(read_transaction(&session, &trans), Ok(expected.to_vec()));
        trans.destroy();
    }
}

/// Ignores100: a 100 Continue before the response is skipped; the body's length is sent.
#[test]
fn ignores_100() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.0 100 Continue\r\n\r\n"),
            read("HTTP/1.0 200 OK\r\n\r\n"),
            read("hello world"),
            read_result(Synchronous, OK),
        ],
        &[],
    ));
    let (trans, rv) = start(&session, body(b"foo"));
    assert_eq!(rv, OK);
    assert_eq!(status_line(&trans), "HTTP/1.0 200 OK");
    assert_eq!(
        trans.request_headers().get_header(b"Content-Length"),
        Some(b"3".as_slice())
    );
    assert_eq!(
        read_transaction(&session, &trans),
        Ok(b"hello world".to_vec())
    );
    trans.destroy();
}

/// Ignores1xx: a 102 and the response in one read.
#[test]
fn ignores_1xx() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 102 Unspecified status code\r\n\r\nHTTP/1.1 200 OK\r\n\r\n"),
            read("hello world"),
            read_result(Synchronous, OK),
        ],
        &[],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
    assert_eq!(rv, OK);
    assert_eq!(status_line(&trans), "HTTP/1.1 200 OK");
    assert_eq!(
        read_transaction(&session, &trans),
        Ok(b"hello world".to_vec())
    );
    trans.destroy();
}

/// This port's own case: a 103's fields are not the final response's.
#[test]
fn ignores_103() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 103 Early Hints\r\nLink: </a.css>; rel=preload\r\n\r\n"),
            read("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"),
            read_result(Synchronous, OK),
        ],
        &[],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
    assert_eq!(rv, OK);
    assert_eq!(status_line(&trans), "HTTP/1.1 200 OK");
    assert!(
        !trans
            .get_response_info()
            .borrow()
            .headers
            .as_ref()
            .unwrap()
            .has_header(b"Link")
    );
    assert_eq!(read_transaction(&session, &trans), Ok(b"ok".to_vec()));
    trans.destroy();
}

/// Incomplete200ThenEOF: a truncated head is accepted over HTTP.
#[test]
fn incomplete_200_then_eof() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[read("HTTP/1.0 200 OK\r\n"), read_result(Async, OK)],
        &[],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
    assert_eq!(rv, OK);
    assert_eq!(status_line(&trans), "HTTP/1.0 200 OK");
    assert_eq!(read_transaction(&session, &trans), Ok(Vec::new()));
    trans.destroy();
}

/// EmptyResponse: a new connection closed before any byte arrived is not retried.
#[test]
fn empty_response() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[read_result(Async, OK)],
        &[],
    ));
    let (trans, rv) = start(&session, request("POST", "http://www.foo.com/"));
    assert_eq!(rv, ERR_EMPTY_RESPONSE);
    trans.destroy();
}

/// KeepAliveConnectionResendRequestTest: the second request, on the first one's idle connection, meets
/// `write_failure` or `read_failure` and is sent again on a new connection.
fn keep_alive_connection_resend_request_test(
    write_failure: Option<MockWrite>,
    read_failure: Option<MockRead>,
) {
    let session = Session::new(ProxyChain::direct());
    let get = "GET / HTTP/1.1\r\nHost: www.foo.com\r\nConnection: keep-alive\r\n\r\n";
    let mut data1_writes = vec![write(get), write(get)];
    let mut data1_reads = vec![
        read("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"),
        read("hello"),
        read_result(Async, OK),
    ];
    match (write_failure, read_failure) {
        (Some(w), None) => data1_writes[1] = w,
        (None, Some(r)) => data1_reads[2] = r,
        _ => unreachable!("one failure"),
    }
    session.add_socket_data_provider(StaticSocketDataProvider::new(&data1_reads, &data1_writes));
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"),
            read("world"),
            read_result(Async, OK),
        ],
        &[],
    ));
    for expected in [b"hello", b"world"] {
        let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
        assert_eq!(rv, OK);
        let response = trans.get_response_info();
        assert_eq!(status_line(&trans), "HTTP/1.1 200 OK");
        drop(response);
        assert_eq!(read_transaction(&session, &trans), Ok(expected.to_vec()));
        trans.destroy();
    }
    assert_eq!(
        session.entries.borrow().len(),
        2,
        "the resend used a new connection"
    );
}

/// KeepAliveConnectionNotConnectedOnWrite.
#[test]
fn keep_alive_connection_not_connected_on_write() {
    keep_alive_connection_resend_request_test(
        Some(MockWrite::result(Async, ERR_SOCKET_NOT_CONNECTED, 0)),
        None,
    );
}

/// KeepAliveConnectionReset.
#[test]
fn keep_alive_connection_reset() {
    keep_alive_connection_resend_request_test(None, Some(read_result(Async, ERR_CONNECTION_RESET)));
}

/// KeepAliveConnectionEOF.
#[test]
fn keep_alive_connection_eof() {
    keep_alive_connection_resend_request_test(None, Some(read_result(Synchronous, OK)));
}

/// KeepAlive408: a 408 on a reused connection is sent again on a new one.
#[test]
fn keep_alive_408() {
    keep_alive_connection_resend_request_test(
        None,
        Some(read(
            "HTTP/1.1 408 Request Timeout\r\nConnection: Keep-Alive\r\nContent-Length: 6\r\n\r\nPickle",
        )),
    );
}

/// KeepAliveConnection100ThenClose, KeepAliveConnection103ThenClose and KeepAliveConnectionMultiple1xxThenClose: a
/// reused connection closed after an informational response fails the request, which is not sent again and exposes
/// no headers. The Early Hints callback is not ported (the header's residual).
#[test]
fn keep_alive_connection_informational_response_then_close() {
    let get = "GET / HTTP/1.1\r\nHost: www.foo.com\r\nConnection: keep-alive\r\n\r\n";
    for informational_response in [
        "HTTP/1.1 100 Continue\r\n\r\n",
        "HTTP/1.1 103 Early Hints\r\nLink: </style.css>; rel=preload; as=style\r\n\r\n",
        "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 102 Processing\r\n\r\n",
    ] {
        let session = Session::new(ProxyChain::direct());
        session.add_socket_data_provider(StaticSocketDataProvider::new(
            &[
                read("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"),
                read("hello"),
                read(informational_response),
                read_result(Async, OK),
            ],
            &[write(get), write(get)],
        ));
        let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
        assert_eq!(rv, OK);
        assert_eq!(read_transaction(&session, &trans), Ok(b"hello".to_vec()));
        trans.destroy();
        session.run_until_idle();
        assert_eq!(session.idle_socket_count(), 1);

        let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
        assert_eq!(rv, ERR_CONNECTION_CLOSED, "{informational_response}");
        assert!(trans.get_response_info().borrow().headers.is_none());
        trans.destroy();
    }
}

/// NewConnection1xxThenClose.
#[test]
fn new_connection_1xx_then_close() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 100 Continue\r\n\r\n"),
            read_result(Async, OK),
        ],
        &[],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.foo.com/"));
    assert_eq!(rv, ERR_EMPTY_RESPONSE);
    assert!(trans.get_response_info().borrow().headers.is_none());
    trans.destroy();
}

/// NonKeepAliveConnectionReset: a new connection's error is the answer.
#[test]
fn non_keep_alive_connection_reset() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read_result(Async, ERR_CONNECTION_RESET),
            read("HTTP/1.0 200 OK\r\n\r\n"),
            read("hello world"),
            read_result(Synchronous, OK),
        ],
        &[],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.example.org/"));
    assert_eq!(rv, ERR_CONNECTION_RESET);
    assert_eq!(
        trans.get_response_info().borrow().remote_endpoint,
        mock_peer_address()
    );
    trans.destroy();
}

/// NonKeepAliveConnectionEOF.
#[test]
fn non_keep_alive_connection_eof() {
    let out = simple_get_helper(&[
        read_result(Synchronous, OK),
        read("HTTP/1.0 200 OK\r\n\r\n"),
        read("hello world"),
        read_result(Synchronous, OK),
    ]);
    assert_eq!(out.rv, ERR_EMPTY_RESPONSE);
}

/// KeepAliveEarlyClose and KeepAliveEarlyClose2: a body cut short fails, and its connection is not kept.
#[test]
fn keep_alive_early_close() {
    for with_body in [true, false] {
        let session = Session::new(ProxyChain::direct());
        let mut reads = vec![
            read("HTTP/1.0 200 OK\r\n"),
            read("Connection: keep-alive\r\n"),
            read("Content-Length: 100\r\n\r\n"),
        ];
        if with_body {
            reads.push(read("hello"));
        }
        reads.push(read_result(Synchronous, OK));
        session.add_socket_data_provider(StaticSocketDataProvider::new(&reads, &[]));
        let (trans, rv) = start(&session, request("GET", "http://www.example.org/"));
        assert_eq!(rv, OK);
        let buf = IoBuffer::new(100);
        if with_body {
            let callback = TestCompletionCallback::default();
            let rv = trans.read(&buf, 100, callback.callback());
            assert_eq!(session.get_result(rv, &callback), 5);
        }
        let callback = TestCompletionCallback::default();
        let rv = trans.read(&buf, 100, callback.callback());
        assert_eq!(
            session.get_result(rv, &callback),
            ERR_CONTENT_LENGTH_MISMATCH
        );
        trans.destroy();
        session.run_until_idle();
        assert_eq!(session.idle_socket_count(), 0);
    }
}

/// BuildRequest_PostContentLengthZero, BuildRequest_PutContentLengthZero and BuildRequest_HeadContentLengthZero:
/// an empty POST or PUT states its length; a HEAD does not.
#[test]
fn build_request_content_length_zero() {
    for (method, length) in [("POST", true), ("PUT", true), ("HEAD", false)] {
        let session = Session::new(ProxyChain::direct());
        let mut head =
            format!("{method} / HTTP/1.1\r\nHost: www.example.org\r\nConnection: keep-alive\r\n");
        if length {
            head.push_str("Content-Length: 0\r\n");
        }
        head.push_str("\r\n");
        session.add_socket_data_provider(StaticSocketDataProvider::new(
            &[
                read("HTTP/1.0 200 OK\r\n"),
                read("Content-Type: text/html; charset=iso-8859-1\r\n"),
                read("Content-Length: 100\r\n\r\n"),
                read_result(Synchronous, OK),
            ],
            &[write(&head)],
        ));
        let (trans, rv) = start(&session, request(method, "http://www.example.org/"));
        assert_eq!(rv, OK, "{method}");
        trans.destroy();
    }
}

/// BuildRequest_ExtraHeaders and BuildRequest_ExtraHeadersStripped: the request's own fields follow, spelled
/// and ordered as given.
#[test]
fn build_request_extra_headers() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.0 200 OK\r\n"),
            read("Content-Length: 100\r\n\r\n"),
            read_result(Synchronous, OK),
        ],
        &[write(
            "GET / HTTP/1.1\r\nHost: www.example.org\r\nConnection: keep-alive\r\nReferer: www.foo.com\r\n\
             hEllo: Kitty\r\nFoO: bar\r\n\r\n",
        )],
    ));
    let mut r = request("GET", "http://www.example.org/");
    let mut extra = HttpRequestHeaders::new();
    extra.set_header(b"Referer", b"www.foo.com");
    extra.set_header(b"hEllo", b"Kitty");
    extra.set_header(b"FoO", b"bar");
    r.extra_headers = extra;
    let (trans, rv) = start(&session, r);
    assert_eq!(rv, OK);
    trans.destroy();
}

/// This port's own case: a field the request names that BuildRequestHeaders also sets keeps the transaction's
/// position and takes the request's value, as MergeFrom does.
#[test]
fn build_request_merge_keeps_first_position() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[read("HTTP/1.1 204 No Content\r\n\r\n")],
        &[write(
            "POST / HTTP/1.1\r\nHost: www.foo.com\r\nConnection: keep-alive\r\nContent-Length: 3\r\n\
             Origin: http://a.test\r\n\r\nfoo",
        )],
    ));
    let mut r = body(b"foo");
    let mut extra = HttpRequestHeaders::new();
    extra.set_header(b"Content-Length", b"3");
    extra.set_header(b"Origin", b"http://a.test");
    r.extra_headers = extra;
    let (trans, rv) = start(&session, r);
    assert_eq!(rv, OK);
    trans.destroy();
}

/// CheckContentEncodingMatching.
fn check_content_encoding_matching(
    accept_encoding: &str,
    content_encoding: &str,
    location: &str,
    should_match: bool,
) {
    let session = Session::new(ProxyChain::direct());
    let mut response_code = "200 OK".to_owned();
    if !location.is_empty() {
        response_code = format!("301 Redirect\r\nLocation: {location}");
    }
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.0 "),
            read(&response_code),
            read("\r\nContent-Encoding: "),
            read(content_encoding),
            read("\r\n\r\n"),
            read_result(Synchronous, OK),
        ],
        &[write(&format!(
            "GET / HTTP/1.1\r\nHost: www.foo.com\r\nConnection: keep-alive\r\nAccept-Encoding: \
             {accept_encoding}\r\n\r\n"
        ))],
    ));
    let mut r = request("GET", "http://www.foo.com/");
    r.extra_headers
        .set_header(b"Accept-Encoding", accept_encoding.as_bytes());
    let (trans, rv) = start(&session, r);
    assert_eq!(
        rv,
        if should_match {
            OK
        } else {
            ERR_CONTENT_DECODING_FAILED
        },
        "{accept_encoding:?} {content_encoding:?} {location:?}"
    );
    trans.destroy();
}

/// MatchContentEncoding1 to 4.
#[test]
fn match_content_encoding() {
    check_content_encoding_matching("gzip,sdch", "br", "", false);
    check_content_encoding_matching("identity;q=1, *;q=0", "", "", true);
    check_content_encoding_matching("identity;q=1, *;q=0", "gzip", "", false);
    check_content_encoding_matching("identity;q=1, *;q=0", "gzip", "www.foo.com/other", true);
}

/// ProxyGet: through an HTTP proxy, an `http:` request goes in absolute form with Proxy-Connection.
#[test]
fn proxy_get() {
    let session = Session::new(ProxyChain::single(ProxyServer::new(
        Scheme::Http,
        HostPortPair::new("myproxy", 70),
    )));
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[
            read("HTTP/1.1 200 OK\r\n"),
            read("Content-Type: text/html; charset=iso-8859-1\r\n"),
            read("Content-Length: 100\r\n\r\n"),
            read_result(Synchronous, OK),
        ],
        &[write(
            "GET http://www.example.org/ HTTP/1.1\r\nHost: www.example.org\r\nProxy-Connection: keep-alive\r\n\r\n",
        )],
    ));
    let (trans, rv) = start(&session, request("GET", "http://www.example.org/"));
    assert_eq!(rv, OK);
    {
        let response = trans.get_response_info();
        let response = response.borrow();
        let headers = response.headers.as_ref().unwrap();
        assert!(headers.is_keep_alive());
        assert_eq!(headers.response_code(), 200);
        assert_eq!(headers.get_content_length(), Some(100));
        assert_eq!(headers.get_http_version(), HttpVersion::new(1, 1));
    }
    // The body is read before the transaction goes, since a session here drains none; the mock connection
    // ends before the 100 bytes it announced.
    assert_eq!(
        read_transaction(&session, &trans),
        Err(ERR_CONTENT_LENGTH_MISMATCH)
    );
    trans.destroy();
}

/// This port's own case: a 421 is sent again once, with pooling and alternative services off, and a second
/// 421 is the answer.
#[test]
fn misdirected_request_retried_once() {
    let session = Session::new(ProxyChain::direct());
    let misdirected =
        "HTTP/1.1 421 Misdirected Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    for _ in 0..2 {
        session.add_socket_data_provider(StaticSocketDataProvider::new(
            &[read(misdirected), read_result(Synchronous, OK)],
            &[],
        ));
    }
    let (trans, rv) = start(&session, request("GET", "http://www.example.org/"));
    assert_eq!(rv, OK);
    assert_eq!(status_line(&trans), "HTTP/1.1 421 Misdirected Request");
    assert_eq!(session.entries.borrow().len(), 2);
    trans.destroy();
}

/// This port's own case: HTTP/0.9 has no PUT.
#[test]
fn http09_put_not_supported() {
    let session = Session::new(ProxyChain::direct());
    session.add_socket_data_provider(StaticSocketDataProvider::new(
        &[read("hello world"), read_result(Synchronous, OK)],
        &[],
    ));
    let (trans, rv) = start(&session, request("PUT", "http://www.example.org/"));
    assert_eq!(rv, ERR_METHOD_NOT_SUPPORTED);
    trans.destroy();
}
