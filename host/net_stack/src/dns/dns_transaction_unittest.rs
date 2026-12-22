//! net/dns/dns_transaction_unittest.cc at 159.0.8154.112, its classic DNS cases case for case. Not ported: the cases
//! over DoH and its probes, which wait for DnsHTTPAttempt; the platform attempt's, which only Android has; and the
//! WithLog and metric cases. Its sockets run over socket_test_util's SequencedSocketData, whose completions post to
//! the test's runner.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use super::dns_config::DnsConfig;
use super::dns_names_util::dotted_name_to_network;
use super::dns_query::{DnsQuery, PaddingStrategy};
use super::dns_response::{DnsResourceRecord, DnsResponse};
use super::dns_session::DnsSession;
use super::dns_test_util::*;
use super::dns_transaction::{DnsTransaction, DnsTransactionFactory};
use super::dns_udp_tracker::{PORT_REUSE_THRESHOLD, UNRECOGNIZED_ID_MISMATCH_THRESHOLD};
use super::public::dns_protocol;
use super::resolve_context::ResolveContext;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::rand_util::rand_int_inclusive;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::TimeDelta;
use crate::from_here;
use crate::socket::client_socket_factory::ClientSocketFactory;
use crate::socket::datagram_client_socket::{BindType, DatagramClientSocket};
use crate::socket::socket_test_util::IoMode::{self, Async, Synchronous};
use crate::socket::socket_test_util::{
    MockRead, MockWrite, Resumed, SequencedSocketData, SocketDataProvider, Task, TaskRunner,
};
use crate::socket::transport_client_socket::TransportClientSocket;
use crate::test::task_environment::TaskEnvironment;

/// kFallbackPeriod.
const FALLBACK_PERIOD: TimeDelta = TimeDelta::from_seconds(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transport {
    Udp,
    Tcp,
}

/// DnsSocketData: a SocketDataProvider builder for one query.
struct DnsSocketData {
    query: DnsQuery,
    transport: Transport,
    writes: Vec<MockWrite>,
    reads: Vec<MockRead>,
}

impl DnsSocketData {
    fn new(id: u16, dotted_name: &[u8], qtype: u16, mode: IoMode, transport: Transport) -> Self {
        let qname = dotted_name_to_network(dotted_name, false).expect("a name with a wire form");
        let query = DnsQuery::new(id, &qname, qtype, None, PaddingStrategy::None);
        let mut writes = Vec::new();
        if transport == Transport::Tcp {
            let length = u16::try_from(query.io_buffer().len()).unwrap();
            writes.push(MockWrite::new(mode, 0, &length.to_be_bytes()));
        }
        writes.push(MockWrite::new(mode, writes.len(), query.io_buffer()));
        Self {
            query,
            transport,
            writes,
            reads: Vec::new(),
        }
    }

    fn num_reads_and_writes(&self) -> usize {
        self.reads.len() + self.writes.len()
    }

    fn clear_writes(&mut self) {
        self.writes.clear();
    }

    /// AddResponseWithLength: `tcp_length` is used over TCP only.
    fn add_response_with_length(&mut self, data: &[u8], mode: IoMode, tcp_length: usize) {
        if self.transport == Transport::Tcp {
            let length = u16::try_from(tcp_length).unwrap().to_be_bytes();
            self.reads
                .push(MockRead::new(mode, self.num_reads_and_writes(), &length));
        }
        self.reads
            .push(MockRead::new(mode, self.num_reads_and_writes(), data));
    }

    fn add_response_data(&mut self, data: &[u8], mode: IoMode) {
        self.add_response_with_length(data, mode, data.len());
    }

    /// AddRcode: the query answered with no record; `flags` is an RCODE and any header flags beside it.
    fn add_rcode(&mut self, flags: u16, mode: IoMode) {
        let mut data = self.query.io_buffer().to_vec();
        let header = u16::from_be_bytes([data[2], data[3]]) | dns_protocol::FLAG_RESPONSE | flags;
        data[2..4].copy_from_slice(&header.to_be_bytes());
        self.add_response_data(&data, mode);
    }

    fn add_read_error(&mut self, error: NetError, mode: IoMode) {
        self.reads
            .push(MockRead::result(mode, error, self.num_reads_and_writes()));
    }

    /// GetProvider: the reads end with one that never completes, so a transaction left waiting times out.
    fn into_socket_data(mut self) -> SocketData {
        self.add_read_error(ERR_IO_PENDING, Synchronous);
        let connect = match self.transport {
            Transport::Udp => (Async, OK),
            Transport::Tcp => (self.reads[0].mode, OK),
        };
        let tasks = TaskRunner::default();
        SocketData {
            connect,
            provider: Some(Rc::new(RefCell::new(SequencedSocketData::new(
                &self.reads,
                &self.writes,
                &tasks,
            )))),
            tasks,
            socket: Rc::default(),
        }
    }
}

/// What one mock socket runs over; a test keeps a clone to resume it.
#[derive(Clone)]
struct SocketData {
    /// MockConnect.
    connect: (IoMode, NetError),
    provider: Option<Rc<RefCell<SequencedSocketData>>>,
    tasks: TaskRunner,
    /// The socket made over it.
    socket: Rc<RefCell<Weak<MockSocket>>>,
}

impl SocketData {
    fn connect_failure(result: NetError) -> Self {
        Self {
            connect: (Async, result),
            provider: None,
            tasks: TaskRunner::default(),
            socket: Rc::default(),
        }
    }

    /// SequencedSocketData::Resume.
    fn resume(&self) {
        let provider = self.provider.as_ref().unwrap();
        let resumed = provider.borrow_mut().resume();
        let socket = self.socket.borrow().upgrade();
        match (resumed, socket) {
            (Some(Resumed::Read), Some(socket)) => socket.on_read_complete(),
            (Some(Resumed::Write), Some(socket)) => socket.on_write_complete(),
            _ => {}
        }
    }
}

/// MockUDPClientSocket and MockTCPClientSocket: they differ here in what connects them.
struct MockSocket {
    this: Weak<MockSocket>,
    task_runner: Rc<SingleThreadTaskRunner>,
    data: SocketData,
    source_port: u16,
    remote_endpoints: Rc<RefCell<Vec<IpEndPoint>>>,
    connected: Cell<bool>,
    pending_read: RefCell<Option<(IoBuffer, CompletionOnceCallback)>>,
    pending_write: RefCell<Option<CompletionOnceCallback>>,
    /// The bytes of the last read's data its buffer had no room for.
    leftover: RefCell<Vec<u8>>,
}

impl MockSocket {
    fn provider(&self) -> &Rc<RefCell<SequencedSocketData>> {
        self.data
            .provider
            .as_ref()
            .expect("a connected socket has data")
    }

    fn connect_mock(&self, callback: CompletionOnceCallback) -> NetError {
        self.connected.set(true);
        let (mode, result) = self.data.connect;
        if mode == Synchronous {
            return result;
        }
        let this = self.this.clone();
        self.task_runner.post_task(
            from_here!(),
            Box::new(move || {
                if this.upgrade().is_some() {
                    callback(result);
                }
            }),
        );
        ERR_IO_PENDING
    }

    /// Posts the completions the data provider asked for.
    fn post_provider_tasks(&self) {
        while let Some(task) = self.data.tasks.borrow_mut().pop_front() {
            let this = self.this.clone();
            let complete = match task {
                Task::SequencedReadComplete => MockSocket::on_read_complete,
                Task::SequencedWriteComplete => MockSocket::on_write_complete,
                _ => unreachable!("SequencedSocketData posts its two completions"),
            };
            self.task_runner.post_task(
                from_here!(),
                Box::new(move || {
                    if let Some(this) = this.upgrade() {
                        complete(&this);
                    }
                }),
            );
        }
    }

    /// The result of `data` read into `buf`.
    fn complete_read(&self, data: MockRead, buf: &IoBuffer) -> NetError {
        if data.data.is_empty() {
            return data.result;
        }
        let n = data.data.len().min(buf.size());
        buf.span_mut()[..n].copy_from_slice(&data.data[..n]);
        self.leftover.replace(data.data[n..].to_vec());
        NetError::try_from(n).unwrap()
    }

    fn on_read_complete(&self) {
        let data = self.provider().borrow_mut().on_read_complete();
        self.post_provider_tasks();
        let (buf, callback) = self.pending_read.take().expect("a read is pending");
        callback(self.complete_read(data, &buf));
    }

    fn on_write_complete(&self) {
        let rv = self.provider().borrow_mut().on_write_complete();
        self.post_provider_tasks();
        self.pending_write.take().expect("a write is pending")(rv);
    }

    fn read_mock(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        assert!(self.connected.get() && self.pending_read.borrow().is_none());
        let leftover = self.leftover.take();
        if !leftover.is_empty() {
            return self.complete_read(MockRead::new(Synchronous, 0, &leftover), buf);
        }
        let data = self.provider().borrow_mut().on_read();
        self.post_provider_tasks();
        if data.result == ERR_IO_PENDING {
            self.pending_read.replace(Some((buf.clone(), callback)));
            return ERR_IO_PENDING;
        }
        self.complete_read(data, buf)
    }

    fn write_mock(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError {
        assert!(self.connected.get());
        let (_, rv) = self.provider().borrow_mut().on_write(buf);
        self.post_provider_tasks();
        if rv == ERR_IO_PENDING {
            self.pending_write.replace(Some(callback));
        }
        rv
    }
}

impl DatagramClientSocket for MockSocket {
    fn connect_async(&self, address: &IpEndPoint, callback: CompletionOnceCallback) -> NetError {
        self.remote_endpoints.borrow_mut().push(address.clone());
        self.connect_mock(callback)
    }
    fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        self.read_mock(buf, callback)
    }
    fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError {
        self.write_mock(buf, callback)
    }
    fn get_local_address(&self) -> Result<IpEndPoint, NetError> {
        Ok(IpEndPoint::new(
            IpAddress::from_bytes(&[192, 0, 2, 33]),
            self.source_port,
        ))
    }
}

impl TransportClientSocket for MockSocket {
    fn connect(&self, callback: CompletionOnceCallback) -> NetError {
        self.connect_mock(callback)
    }
    fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        self.read_mock(buf, callback)
    }
    fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError {
        self.write_mock(buf, callback)
    }
}

/// FailingUDPClientSocket: always fails to connect, in the call.
struct FailingUdpClientSocket;

impl DatagramClientSocket for FailingUdpClientSocket {
    fn connect_async(&self, _: &IpEndPoint, _: CompletionOnceCallback) -> NetError {
        ERR_CONNECTION_REFUSED
    }
    fn read(&self, _: &IoBuffer, _: CompletionOnceCallback) -> NetError {
        panic!("a socket that failed to connect is read")
    }
    fn write(&self, _: &[u8], _: CompletionOnceCallback) -> NetError {
        panic!("a socket that failed to connect is written")
    }
    fn get_local_address(&self) -> Result<IpEndPoint, NetError> {
        Err(ERR_SOCKET_NOT_CONNECTED)
    }
}

/// TestSocketFactory: gives each socket the next data, and keeps the servers UDP sockets connected to.
struct TestSocketFactory {
    task_runner: Rc<SingleThreadTaskRunner>,
    mock_data: RefCell<VecDeque<SocketData>>,
    remote_endpoints: Rc<RefCell<Vec<IpEndPoint>>>,
    fail_next_socket: Cell<bool>,
    diverse_source_ports: Cell<bool>,
    next_source_port: Cell<u16>,
}

impl TestSocketFactory {
    fn next_socket(&self) -> Rc<MockSocket> {
        let data = self
            .mock_data
            .borrow_mut()
            .pop_front()
            .expect("no more socket data for a new socket");
        // Real sockets very rarely repeat a source port several times in a row, so neither do these, unless the
        // case is about that.
        let source_port = if self.diverse_source_ports.get() {
            self.next_source_port
                .replace(self.next_source_port.get() + 1)
        } else {
            123
        };
        let socket = Rc::new_cyclic(|this| MockSocket {
            this: this.clone(),
            task_runner: self.task_runner.clone(),
            data: data.clone(),
            source_port,
            remote_endpoints: self.remote_endpoints.clone(),
            connected: Cell::new(false),
            pending_read: RefCell::new(None),
            pending_write: RefCell::new(None),
            leftover: RefCell::default(),
        });
        data.socket.replace(Rc::downgrade(&socket));
        socket
    }
}

impl ClientSocketFactory for TestSocketFactory {
    fn create_datagram_client_socket(&self, bind_type: BindType) -> Rc<dyn DatagramClientSocket> {
        assert_eq!(bind_type, BindType::RandomBind);
        if self.fail_next_socket.replace(false) {
            return Rc::new(FailingUdpClientSocket);
        }
        self.next_socket()
    }
    fn create_transport_client_socket(
        &self,
        addresses: &[IpEndPoint],
    ) -> Rc<dyn TransportClientSocket> {
        assert_eq!(addresses.len(), 1);
        self.next_socket()
    }
}

/// What a transaction ended with.
struct Completion {
    /// The response's RCODE, where there was a response.
    rcode: Option<u8>,
}

/// TransactionHelper: a transaction and what it ended with. `expected` is an answer count, or a net error.
struct TransactionHelper {
    expected: NetError,
    transaction: Rc<RefCell<Option<DnsTransaction>>>,
    cancel_in_callback: bool,
    completion: Rc<RefCell<Option<Completion>>>,
}

impl TransactionHelper {
    fn new(expected: impl TryInto<NetError>) -> Self {
        Self {
            expected: expected
                .try_into()
                .ok()
                .expect("an answer count or a net error"),
            transaction: Rc::default(),
            cancel_in_callback: false,
            completion: Rc::default(),
        }
    }

    fn start_transaction(&self, test: &DnsTransactionTest, hostname: &[u8], qtype: u16) {
        let transaction = test.transaction_factory.create_transaction(
            hostname,
            qtype,
            test.resolve_context.clone(),
            true,
        );
        self.start(transaction, qtype);
    }

    fn start(&self, transaction: DnsTransaction, qtype: u16) {
        assert_eq!(transaction.get_type(), qtype);
        let (expected, cancel) = (self.expected, self.cancel_in_callback);
        let (owner, completion) = (self.transaction.clone(), self.completion.clone());
        let callback = Box::new(move |rv, response: Option<&DnsResponse>| {
            let ended = Completion {
                rcode: response.map(DnsResponse::rcode),
            };
            assert!(completion.replace(Some(ended)).is_none(), "completed twice");
            if cancel {
                assert!(owner.take().is_some());
                return;
            }
            if expected < 0 {
                assert_eq!(rv, expected);
                return;
            }
            assert_eq!(rv, OK, "{}", error_to_string(rv));
            let response = response.expect("a success has a response");
            assert_eq!(response.answer_count(), usize::try_from(expected).unwrap());
            assert_eq!(response.get_single_qtype(), qtype);
            let mut parser = response.parser();
            let mut record = DnsResourceRecord::default();
            for _ in 0..expected {
                assert!(parser.read_record(&mut record));
            }
        });
        // The transaction completes in a later task, so the owner holds it before the callback can cancel it.
        transaction.start(callback);
        assert!(
            !self.has_completed(),
            "a transaction completed inside Start"
        );
        assert!(self.transaction.replace(Some(transaction)).is_none());
    }

    fn cancel(&self) {
        assert!(self.transaction.take().is_some());
    }

    fn has_completed(&self) -> bool {
        self.completion.borrow().is_some()
    }

    fn rcode(&self) -> Option<u8> {
        self.completion.borrow().as_ref().expect("completed").rcode
    }

    fn run_until_complete(&self, test: &DnsTransactionTest) {
        test.env.run_until(|| self.has_completed());
    }
}

/// DnsTransactionTestBase.
struct DnsTransactionTest {
    env: TaskEnvironment,
    config: DnsConfig,
    socket_data: Vec<SocketData>,
    transaction_ids: Rc<RefCell<VecDeque<u16>>>,
    socket_factory: Rc<TestSocketFactory>,
    resolve_context: Rc<ResolveContext>,
    session: Rc<DnsSession>,
    transaction_factory: DnsTransactionFactory,
}

fn random_id() -> u16 {
    u16::try_from(rand_int_inclusive(0, i32::from(u16::MAX))).unwrap()
}

impl DnsTransactionTest {
    /// SetUp: one server, one attempt.
    fn new() -> Self {
        Self::with_config(|_| {})
    }

    /// SetUp, with `configure`'s changes to the configuration (ConfigureFactory).
    fn with_config(configure: impl FnOnce(&mut DnsConfig)) -> Self {
        let mut config = DnsConfig {
            attempts: 1,
            fallback_period: FALLBACK_PERIOD,
            ..DnsConfig::new(nameservers(1))
        };
        configure(&mut config);
        let env = TaskEnvironment::default();
        let socket_factory = Rc::new(TestSocketFactory {
            task_runner: env.task_runner.clone(),
            mock_data: RefCell::default(),
            remote_endpoints: Rc::default(),
            fail_next_socket: Cell::new(false),
            diverse_source_ports: Cell::new(true),
            next_source_port: Cell::new(123),
        });
        let transaction_ids: Rc<RefCell<VecDeque<u16>>> = Rc::default();
        let ids = transaction_ids.clone();
        let session = DnsSession::new(
            config.clone(),
            Rc::new(move |min, max| {
                assert_eq!((min, max), (0, 65535));
                i32::from(
                    ids.borrow_mut()
                        .pop_front()
                        .expect("a query's ID is queued"),
                )
            }),
            env.task_runner.clone(),
        );
        let resolve_context = ResolveContext::new(socket_factory.clone(), env.task_runner.clone());
        resolve_context.invalidate_caches_and_per_session_data(Some(&session));
        Self {
            transaction_factory: DnsTransactionFactory::new(
                session.clone(),
                env.task_runner.clone(),
            ),
            env,
            config,
            socket_data: Vec::new(),
            transaction_ids,
            socket_factory,
            resolve_context,
            session,
        }
    }

    fn add_socket_data(&mut self, data: DnsSocketData) -> SocketData {
        self.transaction_ids.borrow_mut().push_back(data.query.id());
        let data = data.into_socket_data();
        self.add_raw_socket_data(data.clone());
        data
    }

    fn add_raw_socket_data(&mut self, data: SocketData) {
        self.socket_factory
            .mock_data
            .borrow_mut()
            .push_back(data.clone());
        self.socket_data.push(data);
    }

    fn add_query_and_response(
        &mut self,
        id: u16,
        dotted_name: &[u8],
        qtype: u16,
        response_data: &[u8],
        mode: IoMode,
        transport: Transport,
    ) {
        let mut data = DnsSocketData::new(id, dotted_name, qtype, mode, transport);
        data.add_response_data(response_data, mode);
        self.add_socket_data(data);
    }

    fn add_async_query_and_response(&mut self, id: u16, name: &[u8], qtype: u16, data: &[u8]) {
        self.add_query_and_response(id, name, qtype, data, Async, Transport::Udp);
    }

    fn add_sync_query_and_response(&mut self, id: u16, name: &[u8], qtype: u16, data: &[u8]) {
        self.add_query_and_response(id, name, qtype, data, Synchronous, Transport::Udp);
    }

    /// AddHangingQuery: a query and no response.
    fn add_hanging_query(&mut self, dotted_name: &[u8], qtype: u16) {
        self.add_socket_data(DnsSocketData::new(
            random_id(),
            dotted_name,
            qtype,
            Async,
            Transport::Udp,
        ));
    }

    fn add_query_and_rcode(
        &mut self,
        dotted_name: &[u8],
        qtype: u16,
        flags: u16,
        mode: IoMode,
        transport: Transport,
    ) {
        let mut data = DnsSocketData::new(random_id(), dotted_name, qtype, mode, transport);
        data.add_rcode(flags, mode);
        self.add_socket_data(data);
    }

    fn add_async_query_and_rcode(&mut self, dotted_name: &[u8], qtype: u16, flags: u16) {
        self.add_query_and_rcode(dotted_name, qtype, flags, Async, Transport::Udp);
    }

    fn add_sync_query_and_rcode(&mut self, dotted_name: &[u8], qtype: u16, flags: u16) {
        self.add_query_and_rcode(dotted_name, qtype, flags, Synchronous, Transport::Udp);
    }

    /// CheckServerOrder: the UDP sockets connected to these servers, in order.
    fn check_server_order(&self, servers: &[usize]) {
        let expected: Vec<_> = servers
            .iter()
            .map(|&i| self.config.nameservers[i].clone())
            .collect();
        assert_eq!(*self.socket_factory.remote_endpoints.borrow(), expected);
    }

    /// Looks `hostname` up and waits for `expected`, an answer count or a net error.
    fn look_up(
        &self,
        hostname: &[u8],
        qtype: u16,
        expected: impl TryInto<NetError>,
    ) -> TransactionHelper {
        let helper = TransactionHelper::new(expected);
        helper.start_transaction(self, hostname, qtype);
        helper.run_until_complete(self);
        helper
    }

    /// One truncated UDP reply for T0, then `data` over TCP.
    fn add_truncated_then_tcp(&mut self, data: DnsSocketData) {
        self.add_async_query_and_rcode(T0_HOST_NAME, T0_QTYPE, dns_protocol::FLAG_TC);
        self.add_socket_data(data);
    }

    /// Lookups whose sockets all have one source port, which sets low_entropy; their data comes first.
    fn set_low_entropy(&mut self, then: impl FnOnce(&mut Self)) {
        self.socket_factory.diverse_source_ports.set(false);
        for _ in 0..=PORT_REUSE_THRESHOLD {
            self.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
        }
        then(self);
        for _ in 0..=PORT_REUSE_THRESHOLD {
            self.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
        }
        assert!(self.session.udp_tracker().low_entropy());
    }
}

impl Drop for DnsTransactionTest {
    /// TearDown: every query was written, and every queued ID used.
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        for (i, data) in self.socket_data.iter().enumerate() {
            let written = data
                .provider
                .as_ref()
                .is_none_or(|p| p.borrow().all_write_data_consumed());
            assert!(written, "socket {i}'s query was not written");
        }
        assert!(self.transaction_ids.borrow().is_empty());
    }
}

/// ConfigureNumServers.
fn nameservers(num_servers: u8) -> Vec<IpEndPoint> {
    (0..num_servers)
        .map(|i| {
            IpEndPoint::new(
                IpAddress::from_bytes(&[192, 168, 1, i]),
                dns_protocol::DEFAULT_PORT,
            )
        })
        .collect()
}

const NXDOMAIN: u16 = dns_protocol::RCODE_NXDOMAIN as u16;
const SERVFAIL: u16 = dns_protocol::RCODE_SERVFAIL as u16;
const TYPE_A: u16 = dns_protocol::TYPE_A;

fn search(suffixes: &[&[u8]]) -> Vec<Vec<u8>> {
    suffixes.iter().map(|s| s.to_vec()).collect()
}

/// The data of a T0 query with ID 0.
fn t0_data(mode: IoMode, transport: Transport) -> DnsSocketData {
    DnsSocketData::new(0, T0_HOST_NAME, T0_QTYPE, mode, transport)
}

#[test]
fn lookup() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

/// Concurrent lookup tests assume that DnsTransaction::Start immediately consumes a socket from the factory.
#[test]
fn concurrent_lookup() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.add_async_query_and_response(1, T1_HOST_NAME, T1_QTYPE, T1_RESPONSE_DATAGRAM);
    let helper0 = TransactionHelper::new(T0_RECORD_COUNT);
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    let helper1 = TransactionHelper::new(T1_RECORD_COUNT);
    helper1.start_transaction(&test, T1_HOST_NAME, T1_QTYPE);
    test.env.run_until_idle();
    assert!(helper0.has_completed());
    assert!(helper1.has_completed());
}

#[test]
fn cancel_lookup() {
    let mut test = DnsTransactionTest::new();
    let mut data = t0_data(Async, Transport::Udp);
    data.clear_writes();
    test.add_socket_data(data);
    test.add_async_query_and_response(1, T1_HOST_NAME, T1_QTYPE, T1_RESPONSE_DATAGRAM);
    let helper0 = TransactionHelper::new(T0_RECORD_COUNT);
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    let helper1 = TransactionHelper::new(T1_RECORD_COUNT);
    helper1.start_transaction(&test, T1_HOST_NAME, T1_QTYPE);
    helper0.cancel();
    test.env.run_until_idle();
    assert!(!helper0.has_completed());
    assert!(helper1.has_completed());
}

/// Destroying the factory does not affect running requests.
#[test]
fn destroy_factory() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    let factory = DnsTransactionFactory::new(test.session.clone(), test.env.task_runner.clone());
    let helper0 = TransactionHelper::new(T0_RECORD_COUNT);
    let context = test.resolve_context.clone();
    helper0.start(
        factory.create_transaction(T0_HOST_NAME, T0_QTYPE, context, true),
        T0_QTYPE,
    );
    drop(factory);
    helper0.run_until_complete(&test);
}

#[test]
fn cancel_from_callback() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    let mut helper0 = TransactionHelper::new(T0_RECORD_COUNT);
    helper0.cancel_in_callback = true;
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    helper0.run_until_complete(&test);
    assert!(helper0.transaction.borrow().is_none());
}

/// The first attempt's response mismatches and the second's is valid, both in `mode`.
fn mismatched_response(mode: IoMode) {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 2);
    for response in [T1_RESPONSE_DATAGRAM, T0_RESPONSE_DATAGRAM] {
        let mut data = t0_data(mode, Transport::Udp);
        data.add_response_data(response, mode);
        test.add_socket_data(data);
    }
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

#[test]
fn mismatched_response_sync() {
    mismatched_response(Synchronous);
}

#[test]
fn mismatched_response_async() {
    mismatched_response(Async);
}

/// Responses are not accepted when only the response ID mismatches (anti-pattern #1 of the NAME:WRECK report). The
/// attempt fails because only one is allowed.
#[test]
fn mismatched_response_fail() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_response(1, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_DNS_MALFORMED_RESPONSE);
}

/// The first attempt receives a mismatched response with a valid NXDOMAIN one behind it, the second a valid
/// NXDOMAIN response.
#[test]
fn mismatched_response_nxdomain() {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 2);
    let mut data = t0_data(Synchronous, Transport::Udp);
    data.add_response_data(T1_RESPONSE_DATAGRAM, Synchronous);
    data.add_rcode(NXDOMAIN, Async);
    test.add_socket_data(data);
    test.add_sync_query_and_rcode(T0_HOST_NAME, T0_QTYPE, NXDOMAIN);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_NAME_NOT_RESOLVED);
}

/// A zero size response fails its attempt and the next one succeeds (https://crbug.com/1410442).
#[test]
fn zero_size_response_async() {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 2);
    let mut data0 = t0_data(Async, Transport::Udp);
    data0.add_read_error(0, Async);
    test.add_socket_data(data0);
    test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

#[test]
fn rcode_to_error() {
    for (rcode, net_error) in [
        (dns_protocol::RCODE_FORMERR, ERR_DNS_FORMAT_ERROR),
        (dns_protocol::RCODE_SERVFAIL, ERR_DNS_SERVER_FAILURE),
        (dns_protocol::RCODE_NOTIMP, ERR_DNS_NOT_IMPLEMENTED),
        (dns_protocol::RCODE_REFUSED, ERR_DNS_REFUSED),
        // A random unassigned rcode.
        (15, ERR_DNS_OTHER_FAILURE),
    ] {
        let mut test = DnsTransactionTest::new();
        test.add_async_query_and_rcode(T0_HOST_NAME, T0_QTYPE, rcode.into());
        let helper0 = test.look_up(T0_HOST_NAME, T0_QTYPE, net_error);
        assert_eq!(helper0.rcode(), Some(rcode));
    }
}

#[test]
fn no_domain() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_rcode(T0_HOST_NAME, T0_QTYPE, NXDOMAIN);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_NAME_NOT_RESOLVED);
}

#[test]
fn timeout_fast_timeout() {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 3);
    for _ in 0..3 {
        test.add_hanging_query(T0_HOST_NAME, T0_QTYPE);
    }
    let helper0 = TransactionHelper::new(ERR_DNS_TIMED_OUT);
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    // Finish when the third attempt expires its fallback period.
    test.env.run_until_idle();
    for attempt in 0..3 {
        assert!(!helper0.has_completed());
        test.env
            .fast_forward_by(test.resolve_context.next_classic_fallback_period(
                0,
                attempt,
                &test.session,
            ));
    }
    assert!(helper0.has_completed());
}

/// Without fast_timeout, a transaction whose attempts all hang ends at the transaction timeout, 12 seconds from its
/// start. Not an upstream case: upstream covers this arm over DoH alone.
#[test]
fn timeout_waits_for_the_transaction_timeout() {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 2);
    for _ in 0..2 {
        test.add_hanging_query(T0_HOST_NAME, T0_QTYPE);
    }
    let helper0 = TransactionHelper::new(ERR_DNS_TIMED_OUT);
    let context = test.resolve_context.clone();
    helper0.start(
        test.transaction_factory
            .create_transaction(T0_HOST_NAME, T0_QTYPE, context, false),
        T0_QTYPE,
    );
    test.env
        .fast_forward_by(TimeDelta::from_milliseconds(11_999));
    assert!(!helper0.has_completed());
    test.env.fast_forward_by(TimeDelta::from_milliseconds(1));
    assert!(helper0.has_completed());
}

/// We fall back on both server failure and fallback period expiration, and the next request starts from the next
/// server.
#[test]
fn server_fallback_and_rotate() {
    let mut test = DnsTransactionTest::with_config(|config| {
        config.attempts = 2;
        config.rotate = true;
        config.nameservers = nameservers(3);
    });
    // Responses for first request.
    test.add_hanging_query(T0_HOST_NAME, T0_QTYPE);
    test.add_async_query_and_rcode(T0_HOST_NAME, T0_QTYPE, SERVFAIL);
    test.add_hanging_query(T0_HOST_NAME, T0_QTYPE);
    test.add_async_query_and_rcode(T0_HOST_NAME, T0_QTYPE, SERVFAIL);
    test.add_async_query_and_rcode(T0_HOST_NAME, T0_QTYPE, NXDOMAIN);
    // Responses for second request.
    test.add_async_query_and_rcode(T1_HOST_NAME, T1_QTYPE, SERVFAIL);
    test.add_async_query_and_rcode(T1_HOST_NAME, T1_QTYPE, SERVFAIL);
    test.add_async_query_and_rcode(T1_HOST_NAME, T1_QTYPE, NXDOMAIN);

    let helper0 = TransactionHelper::new(ERR_NAME_NOT_RESOLVED);
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    test.env.run_until_idle();
    assert!(!helper0.has_completed());
    test.env.fast_forward_until_no_tasks_remain();
    assert!(helper0.has_completed());

    test.look_up(T1_HOST_NAME, T1_QTYPE, ERR_NAME_NOT_RESOLVED);

    // The second transaction starts from the next server, and 0 is skipped because it already has 2 consecutive
    // failures.
    test.check_server_order(&[0, 1, 2, 0, 1, 1, 2, 1]);
}

#[test]
fn suffix_search_above_ndots() {
    let mut test = DnsTransactionTest::with_config(|config| {
        config.ndots = 2;
        config.search = search(&[b"a", b"b", b"c"]);
        config.rotate = true;
        config.nameservers = nameservers(2);
    });
    for name in [&b"x.y.z"[..], b"x.y.z.a", b"x.y.z.b", b"x.y.z.c"] {
        test.add_async_query_and_rcode(name, TYPE_A, NXDOMAIN);
    }
    test.look_up(b"x.y.z", TYPE_A, ERR_NAME_NOT_RESOLVED);
    // Also check if suffix search causes server rotation.
    test.check_server_order(&[0, 1, 0, 1]);
}

#[test]
fn suffix_search_below_ndots() {
    let mut test = DnsTransactionTest::with_config(|config| {
        config.ndots = 2;
        config.search = search(&[b"a", b"b", b"c"]);
    });
    for name in [&b"x.y.a"[..], b"x.y.b", b"x.y.c", b"x.y"] {
        test.add_async_query_and_rcode(name, TYPE_A, NXDOMAIN);
    }
    for name in [&b"x.a"[..], b"x.b", b"x.c"] {
        test.add_async_query_and_rcode(name, TYPE_A, NXDOMAIN);
    }
    test.add_async_query_and_rcode(b"x", dns_protocol::TYPE_AAAA, NXDOMAIN);

    test.look_up(b"x.y", TYPE_A, ERR_NAME_NOT_RESOLVED);
    // A single-label name.
    test.look_up(b"x", TYPE_A, ERR_NAME_NOT_RESOLVED);
    // A fully-qualified name.
    test.look_up(b"x.", dns_protocol::TYPE_AAAA, ERR_NAME_NOT_RESOLVED);
}

#[test]
fn empty_suffix_search() {
    let mut test = DnsTransactionTest::new();
    test.add_async_query_and_rcode(b"x", TYPE_A, NXDOMAIN);
    // A fully-qualified name.
    test.look_up(b"x.", TYPE_A, ERR_NAME_NOT_RESOLVED);
    // A single label name is not even attempted.
    test.look_up(b"singlelabel", TYPE_A, ERR_DNS_SEARCH_EMPTY);
}

#[test]
fn dont_append_to_multi_label_name() {
    let mut test = DnsTransactionTest::with_config(|config| {
        config.search = search(&[b"a", b"b", b"c"]);
        config.append_to_multi_label_name = false;
    });
    for name in [&b"x.y.z"[..], b"x.y", b"x.a", b"x.b", b"x.c"] {
        test.add_async_query_and_rcode(name, TYPE_A, NXDOMAIN);
    }
    for name in [&b"x.y.z"[..], b"x.y", b"x"] {
        test.look_up(name, TYPE_A, ERR_NAME_NOT_RESOLVED);
    }
}

/// kResponseNoData: x.y.z.b has no A record; its SOA has TTL 0x3E6 and minimal RDATA.
#[rustfmt::skip]
const RESPONSE_NO_DATA: &[u8] = &[
    0x00, 0x00, 0x81, 0x80, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
    0x01, b'x', 0x01, b'y', 0x01, b'z', 0x01, b'b', 0x00, 0x00, 0x01, 0x00, 0x01,
    0x01, b'z', 0x00, 0x00, 0x06, 0x00, 0x01, 0x00, 0x00, 0x03, 0xE6,
    0x00, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[test]
fn suffix_search_stop() {
    let mut test = DnsTransactionTest::with_config(|config| {
        config.ndots = 2;
        config.search = search(&[b"a", b"b", b"c"]);
    });
    test.add_async_query_and_rcode(b"x.y.z", TYPE_A, NXDOMAIN);
    test.add_async_query_and_rcode(b"x.y.z.a", TYPE_A, NXDOMAIN);
    test.add_async_query_and_response(0, b"x.y.z.b", TYPE_A, RESPONSE_NO_DATA);
    test.look_up(b"x.y.z", TYPE_A, 0);
}

fn with_search() -> DnsTransactionTest {
    DnsTransactionTest::with_config(|config| {
        config.search = search(&[b"lab.ccs.neu.edu", b"ccs.neu.edu"]);
    })
}

#[test]
fn sync_first_query() {
    let mut test = with_search();
    test.add_sync_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

#[test]
fn sync_first_query_with_search() {
    let mut test = with_search();
    test.add_sync_query_and_rcode(b"www.lab.ccs.neu.edu", T2_QTYPE, NXDOMAIN);
    test.add_async_query_and_response(2, T2_HOST_NAME, T2_QTYPE, T2_RESPONSE_DATAGRAM);
    test.look_up(b"www", T2_QTYPE, T2_RECORD_COUNT);
}

#[test]
fn sync_search_query() {
    let mut test = with_search();
    test.add_async_query_and_rcode(b"www.lab.ccs.neu.edu", TYPE_A, NXDOMAIN);
    test.add_sync_query_and_response(2, T2_HOST_NAME, T2_QTYPE, T2_RESPONSE_DATAGRAM);
    test.look_up(b"www", T2_QTYPE, T2_RECORD_COUNT);
}

/// A single socket whose connection fails with `connect_error`; whether the session's entropy is then low.
fn connect_failure(connect_error: NetError) -> bool {
    let mut test = DnsTransactionTest::new();
    test.add_raw_socket_data(SocketData::connect_failure(connect_error));
    // Needed to make a DnsUDPAttempt.
    test.transaction_ids.borrow_mut().push_back(0);
    let helper0 = test.look_up(b"www.chromium.org", TYPE_A, ERR_CONNECTION_REFUSED);
    assert_eq!(helper0.rcode(), None);
    test.session.udp_tracker().low_entropy()
}

#[test]
fn connect_failure_() {
    assert!(!connect_failure(ERR_FAILED));
}

#[test]
fn connect_failure_socket_limit_reached() {
    assert!(connect_failure(ERR_INSUFFICIENT_RESOURCES));
}

/// Retry after server failure.
#[test]
fn connect_failure_followed_by_success() {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 2);
    // First server connection attempt fails.
    test.transaction_ids.borrow_mut().push_back(0);
    test.socket_factory.fail_next_socket.set(true);
    // Second DNS query succeeds.
    test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

#[test]
fn tcp_lookup_udp_retry() {
    let mut test = DnsTransactionTest::new();
    let mut data = t0_data(Async, Transport::Tcp);
    data.add_response_data(T0_RESPONSE_DATAGRAM, Async);
    test.add_truncated_then_tcp(data);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

#[test]
fn tcp_lookup_low_entropy() {
    let mut test = DnsTransactionTest::new();
    test.set_low_entropy(|test| {
        test.add_query_and_response(
            0,
            T0_HOST_NAME,
            T0_QTYPE,
            T0_RESPONSE_DATAGRAM,
            Async,
            Transport::Tcp,
        );
    });
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
    assert!(test.session.udp_tracker().low_entropy());
}

#[test]
fn tcp_failure() {
    let mut test = DnsTransactionTest::new();
    let mut data = t0_data(Async, Transport::Tcp);
    data.add_rcode(SERVFAIL, Async);
    test.add_truncated_then_tcp(data);
    let helper0 = test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_DNS_SERVER_FAILURE);
    assert_eq!(helper0.rcode(), Some(dns_protocol::RCODE_SERVFAIL));
}

/// A valid response but its length too short, truncated in the question section: a response truncated in its
/// answers is only found out when they are read.
#[test]
fn tcp_malformed() {
    let mut test = DnsTransactionTest::new();
    let mut data = t0_data(Async, Transport::Tcp);
    data.add_response_with_length(T0_RESPONSE_DATAGRAM, Async, T0_QUERY_SIZE - 1);
    test.add_truncated_then_tcp(data);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_DNS_MALFORMED_RESPONSE);
}

/// A lookup whose TCP query hangs ends with ERR_DNS_TIMED_OUT once time passes.
fn tcp_timeout(test: &DnsTransactionTest) {
    let helper0 = TransactionHelper::new(ERR_DNS_TIMED_OUT);
    helper0.start_transaction(test, T0_HOST_NAME, T0_QTYPE);
    test.env.run_until_idle();
    assert!(!helper0.has_completed());
    test.env.fast_forward_until_no_tasks_remain();
    assert!(helper0.has_completed());
}

#[test]
fn tcp_timeout_udp_retry() {
    let mut test = DnsTransactionTest::new();
    test.add_truncated_then_tcp(DnsSocketData::new(
        1,
        T0_HOST_NAME,
        T0_QTYPE,
        Async,
        Transport::Tcp,
    ));
    tcp_timeout(&test);
}

#[test]
fn tcp_timeout_low_entropy() {
    let mut test = DnsTransactionTest::new();
    test.set_low_entropy(|test| {
        test.add_socket_data(DnsSocketData::new(
            1,
            T0_HOST_NAME,
            T0_QTYPE,
            Async,
            Transport::Tcp,
        ));
    });
    tcp_timeout(&test);
}

/// All but the last byte of a TCP response, then the end of the stream, both in `mode`.
fn tcp_read_returns_zero(mode: IoMode) {
    let mut test = DnsTransactionTest::new();
    let mut data = t0_data(Async, Transport::Tcp);
    let (_, response) = T0_RESPONSE_DATAGRAM.split_last().unwrap();
    data.add_response_with_length(response, mode, T0_RESPONSE_DATAGRAM.len());
    data.add_read_error(0, mode);
    test.add_truncated_then_tcp(data);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_CONNECTION_CLOSED);
}

#[test]
fn tcp_read_returns_zero_async() {
    tcp_read_returns_zero(Async);
}

#[test]
fn tcp_read_returns_zero_synchronous() {
    tcp_read_returns_zero(Synchronous);
}

fn tcp_connection_closed(mode: IoMode) {
    let mut test = DnsTransactionTest::new();
    let mut data = t0_data(Async, Transport::Tcp);
    data.add_read_error(ERR_CONNECTION_CLOSED, mode);
    test.add_truncated_then_tcp(data);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_CONNECTION_CLOSED);
}

#[test]
fn tcp_connection_closed_async() {
    tcp_connection_closed(Async);
}

#[test]
fn tcp_connection_closed_synchronous() {
    tcp_connection_closed(Synchronous);
}

/// The first attempt gets a mismatched response, with one that asks for TCP behind it that is never read.
fn mismatched_then_tcp() -> DnsTransactionTest {
    let mut test = DnsTransactionTest::with_config(|config| config.attempts = 2);
    let mut data = t0_data(Synchronous, Transport::Udp);
    data.add_response_data(T1_RESPONSE_DATAGRAM, Synchronous);
    data.add_rcode(dns_protocol::FLAG_TC, Async);
    test.add_socket_data(data);
    test
}

#[test]
fn mismatched_then_nxdomain_then_tcp() {
    let mut test = mismatched_then_tcp();
    test.add_sync_query_and_rcode(T0_HOST_NAME, T0_QTYPE, NXDOMAIN);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_NAME_NOT_RESOLVED);
}

#[test]
fn mismatched_then_ok_then_tcp() {
    let mut test = mismatched_then_tcp();
    test.add_sync_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}

/// The second attempt's error is the last one allowed, so it is the transaction's result.
#[test]
fn mismatched_then_refused_then_tcp() {
    let mut test = mismatched_then_tcp();
    let mut data = t0_data(Synchronous, Transport::Udp);
    data.add_read_error(ERR_CONNECTION_REFUSED, Synchronous);
    test.add_socket_data(data);
    test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_CONNECTION_REFUSED);
}

#[test]
fn invalid_query() {
    let test = DnsTransactionTest::new();
    test.look_up(b".", TYPE_A, ERR_INVALID_ARGUMENT);
    test.look_up(b"foo,bar.com", TYPE_A, ERR_INVALID_ARGUMENT);
}

#[test]
fn rejects_querying_long_names() {
    let mut long_dotted_name = Vec::new();
    while long_dotted_name.len() <= dns_protocol::MAX_NAME_LENGTH {
        long_dotted_name.extend_from_slice(b"naaaaaamelabel.");
    }
    long_dotted_name.extend_from_slice(b"test");
    let test = DnsTransactionTest::new();
    test.look_up(&long_dotted_name, TYPE_A, ERR_INVALID_ARGUMENT);
}

/// ERR_CONNECTION_REFUSED after a TCP attempt's fallback leaves the later attempt running (https://crbug.com/1334250).
#[test]
fn tcp_connection_refused_after_fallback() {
    let mut test = DnsTransactionTest::with_config(|config| config.nameservers = nameservers(2));
    let mut tcp = Vec::new();
    test.set_low_entropy(|test| {
        let mut data1 = t0_data(Async, Transport::Tcp);
        data1.add_read_error(ERR_IO_PENDING, Async);
        data1.add_read_error(ERR_CONNECTION_REFUSED, Async);
        tcp.push(test.add_socket_data(data1));
        let mut data2 = t0_data(Async, Transport::Tcp);
        data2.add_read_error(ERR_IO_PENDING, Async);
        data2.add_response_data(T0_RESPONSE_DATAGRAM, Async);
        tcp.push(test.add_socket_data(data2));
    });

    let helper0 = TransactionHelper::new(T0_RECORD_COUNT);
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    test.env.run_until_idle();
    assert!(!helper0.has_completed());
    test.env
        .fast_forward_by(
            test.resolve_context
                .next_classic_fallback_period(0, 0, &test.session),
        );

    // Resume the first query.
    tcp[0].resume();
    test.env.run_until_idle();
    assert!(!helper0.has_completed());

    // Resume the second query.
    tcp[1].resume();
    test.env.run_until_idle();
    assert!(helper0.has_completed());
}

// The cases below are this port's own: each holds a step no upstream classic case fails without.

/// The TCP retry runs for twice the UDP attempt's fallback period.
#[test]
fn tcp_retry_doubles_the_fallback_period() {
    let mut test = DnsTransactionTest::new();
    test.add_truncated_then_tcp(t0_data(Async, Transport::Tcp));
    let period = test
        .resolve_context
        .next_classic_fallback_period(0, 0, &test.session);
    let helper0 = TransactionHelper::new(ERR_DNS_TIMED_OUT);
    helper0.start_transaction(&test, T0_HOST_NAME, T0_QTYPE);
    let ms = TimeDelta::from_milliseconds(1);
    test.env.fast_forward_by(period * 2 - ms);
    assert!(!helper0.has_completed());
    test.env.fast_forward_by(ms);
    assert!(helper0.has_completed());
}

/// Quick replies bring the server's fallback period down from the configured second to the least one.
#[test]
fn replies_record_their_round_trip() {
    let mut test = DnsTransactionTest::new();
    for _ in 0..200 {
        test.add_async_query_and_response(0, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
        test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
    }
    assert_eq!(
        test.resolve_context
            .next_classic_fallback_period(0, 0, &test.session),
        TimeDelta::from_milliseconds(10)
    );
}

/// Replies whose IDs match no query, as a forger's guesses do not, move the session to TCP.
#[test]
fn mismatched_ids_move_the_session_to_tcp() {
    let mut test = DnsTransactionTest::new();
    for _ in 0..UNRECOGNIZED_ID_MISMATCH_THRESHOLD {
        assert!(!test.session.udp_tracker().low_entropy());
        test.add_async_query_and_response(1, T0_HOST_NAME, T0_QTYPE, T0_RESPONSE_DATAGRAM);
        test.look_up(T0_HOST_NAME, T0_QTYPE, ERR_DNS_MALFORMED_RESPONSE);
    }
    assert!(test.session.udp_tracker().low_entropy());
    let mut data = t0_data(Async, Transport::Tcp);
    data.add_response_data(T0_RESPONSE_DATAGRAM, Async);
    test.add_socket_data(data);
    test.look_up(T0_HOST_NAME, T0_QTYPE, T0_RECORD_COUNT);
}
