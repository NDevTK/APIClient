//! Chromium net/socket/socket_test_util.h at 159.0.8154.112, the part these tests use: a transport whose reads
//! are scripted and whose writes are recorded (MockTCPClientSocket over a socket data provider), which a test
//! drives as the owner of a real transport would.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::ssl::ssl_info::SslInfo;

use super::stream_socket::StreamSocket;

/// What the transport answers a read with, once the test queued it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportRead {
    Data(Vec<u8>),
    Eof,
    Error(NetError),
}

/// What the transport answers a write with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportWrite {
    /// Every byte offered is written at once.
    All,
    /// The transport keeps the bytes; the test completes the write with its count.
    Pending,
    Error(NetError),
}

/// The provider a test scripts: reads not yet answered (a read with none queued pends), each write's answer
/// (All once none is queued), and every write's offered bytes.
#[derive(Default)]
pub struct MockData {
    reads: VecDeque<TransportRead>,
    pub reads_asked: usize,
    pub write_results: VecDeque<TransportWrite>,
    pub writes: Vec<Vec<u8>>,
    pub disconnected: bool,
    /// A read or write carried bytes (WasEverUsed).
    pub used: bool,
}

impl MockData {
    pub fn add_read(&mut self, data: &[u8]) {
        self.reads.push_back(TransportRead::Data(data.to_vec()));
    }

    pub fn add_eof(&mut self) {
        self.reads.push_back(TransportRead::Eof);
    }

    pub fn add_read_error(&mut self, error: NetError) {
        self.reads.push_back(TransportRead::Error(error));
    }

    /// Every byte written so far, in order, taking each write as whole.
    pub fn written(&self) -> Vec<u8> {
        self.writes.concat()
    }
}

pub struct MockTransport {
    data: Rc<RefCell<MockData>>,
}

impl MockTransport {
    /// A transport and the provider the test keeps.
    pub fn new() -> (Self, Rc<RefCell<MockData>>) {
        let data = Rc::new(RefCell::new(MockData::default()));
        (Self { data: data.clone() }, data)
    }
}

impl StreamSocket for MockTransport {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        let mut d = self.data.borrow_mut();
        d.reads_asked += 1;
        match d.reads.pop_front() {
            None => ERR_IO_PENDING,
            Some(TransportRead::Data(bytes)) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                if n < bytes.len() {
                    d.reads.push_front(TransportRead::Data(bytes[n..].to_vec()));
                }
                d.used |= n > 0;
                n as NetError
            }
            Some(TransportRead::Eof) => 0,
            Some(TransportRead::Error(e)) => e,
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        assert!(!buf.is_empty());
        let mut d = self.data.borrow_mut();
        d.writes.push(buf.to_vec());
        match d.write_results.pop_front().unwrap_or(TransportWrite::All) {
            TransportWrite::All => {
                d.used = true;
                buf.len() as NetError
            }
            TransportWrite::Pending => ERR_IO_PENDING,
            TransportWrite::Error(e) => e,
        }
    }

    fn disconnect(&mut self) {
        self.data.borrow_mut().disconnected = true;
    }

    fn is_connected(&self) -> bool {
        !self.data.borrow().disconnected
    }

    fn is_connected_and_idle(&self) -> bool {
        let d = self.data.borrow();
        !d.disconnected && d.reads.is_empty()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if self.data.borrow().disconnected {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        Ok(mock_peer_address())
    }

    fn was_ever_used(&self) -> bool {
        self.data.borrow().used
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

/// MockConnect's peer_addr: 192.0.2.33, port 0.
pub fn mock_peer_address() -> IpEndPoint {
    IpEndPoint::new(IpAddress::from_bytes(&[192, 0, 2, 33]), 0)
}

/// kSOCKS5GreetRequest: version 5 offering no authentication.
pub const K_SOCKS5_GREET_REQUEST: &[u8] = &[0x05, 0x01, 0x00];
/// kSOCKS5GreetResponse: no authentication chosen.
pub const K_SOCKS5_GREET_RESPONSE: &[u8] = &[0x05, 0x00];
/// kSOCKS5OkResponse: succeeded, bound to 127.0.0.1:80.
pub const K_SOCKS5_OK_RESPONSE: &[u8] = &[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0x00, 0x50];

/// IoMode: whether a mock operation completes within the call or in a task it posts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoMode {
    Synchronous,
    Async,
}

/// MockRead and MockWrite (MockReadWrite): one event of a SequencedSocketData. `result` is a net error, or OK
/// for `data`; an ASYNC event whose result is ERR_IO_PENDING is a pause, and a SYNCHRONOUS one never completes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MockReadWrite {
    pub mode: IoMode,
    pub result: NetError,
    pub data: Vec<u8>,
    pub sequence_number: usize,
}

pub type MockRead = MockReadWrite;
pub type MockWrite = MockReadWrite;

impl MockReadWrite {
    /// MockReadWrite(mode, seq, data).
    pub fn new(mode: IoMode, sequence_number: usize, data: &[u8]) -> Self {
        Self {
            mode,
            result: OK,
            data: data.to_vec(),
            sequence_number,
        }
    }

    /// MockReadWrite(mode, result, seq): an event with no data; OK on a read is the peer's end of stream.
    pub fn result(mode: IoMode, result: NetError, sequence_number: usize) -> Self {
        Self {
            mode,
            result,
            data: Vec::new(),
            sequence_number,
        }
    }

    fn is_pause(&self) -> bool {
        self.mode == IoMode::Async && self.result == ERR_IO_PENDING
    }
}

/// CountReadBytes.
pub fn count_read_bytes(reads: &[MockRead]) -> u64 {
    reads.iter().map(|r| r.data.len() as u64).sum()
}

/// CountWriteBytes.
pub fn count_write_bytes(writes: &[MockWrite]) -> u64 {
    writes.iter().map(|w| w.data.len() as u64).sum()
}

/// A task posted to the test's single-threaded runner. Each names the callback Chrome would post; the test's
/// loop runs it and hands what it completes to the layer above the socket.
pub enum Task {
    /// SequencedSocketData::OnReadComplete.
    SequencedReadComplete,
    /// SequencedSocketData::OnWriteComplete.
    SequencedWriteComplete,
    /// MockTCPClientSocket::RunReadIfReadyCallback.
    ReadIfReadyCallback(NetError),
    /// A Write's callback, run by RunCallbackAsync.
    WriteCallback(NetError),
    /// A task a test's own object posted; it returns the result of an operation the layer above waits on.
    Run(Box<dyn FnOnce() -> Option<NetError>>),
}

pub type TaskRunner = Rc<RefCell<VecDeque<Task>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IoState {
    Idle,
    Pending,
    Completing,
    Paused,
}

/// What Resume completes at once, as Chrome's Resume calls OnReadComplete or OnWriteComplete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resumed {
    Read,
    Write,
}

/// SocketDataProvider: what a mock socket's reads and writes answer.
pub trait SocketDataProvider {
    /// OnRead: the next read's answer; a SYNCHRONOUS ERR_IO_PENDING when it completes later or never.
    fn on_read(&mut self) -> MockRead;
    /// OnWrite: the (mode, result) of writing `data`, which the provider checks against what it expects.
    fn on_write(&mut self, data: &[u8]) -> (IoMode, NetError);
    fn all_read_data_consumed(&self) -> bool;
    fn all_write_data_consumed(&self) -> bool;
    /// silently_closed: the connection closed with no read or write to report it, so the socket is no longer
    /// connected.
    fn silently_closed(&self) -> bool;
    fn set_silently_closed(&mut self);
}

/// StaticSocketDataHelper::VerifyWriteData: the bytes written begin with the next write's data, skipping pauses;
/// a partial write is legal.
fn verify_write_data(writes: &[MockWrite], data: &[u8]) {
    let expected = &writes
        .iter()
        .find(|w| !w.is_pause())
        .expect("a write after the pauses")
        .data;
    if !expected.is_empty() {
        let actual = &data[..expected.len().min(data.len())];
        assert_eq!(
            String::from_utf8_lossy(actual),
            String::from_utf8_lossy(expected),
            "the write's data"
        );
    }
}

/// StaticSocketDataProvider: reads and writes each taken in its own order, with no order between the two. An
/// ASYNC event completes in a task its socket posts.
pub struct StaticSocketDataProvider {
    reads: Vec<MockRead>,
    writes: Vec<MockWrite>,
    read_index: usize,
    write_index: usize,
    silently_closed: bool,
}

impl StaticSocketDataProvider {
    pub fn new(reads: &[MockRead], writes: &[MockWrite]) -> Self {
        Self {
            reads: reads.to_vec(),
            writes: writes.to_vec(),
            read_index: 0,
            write_index: 0,
            silently_closed: false,
        }
    }
}

impl SocketDataProvider for StaticSocketDataProvider {
    /// OnRead: with the reads used up, a read never completes.
    fn on_read(&mut self) -> MockRead {
        if self.all_read_data_consumed() {
            return MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0);
        }
        self.read_index += 1;
        self.reads[self.read_index - 1].clone()
    }

    /// OnWrite: with no writes given, every write succeeds at once.
    fn on_write(&mut self, data: &[u8]) -> (IoMode, NetError) {
        if self.writes.is_empty() {
            return (IoMode::Synchronous, data.len() as NetError);
        }
        assert!(
            !self.all_write_data_consumed(),
            "no more mock data to match write {:?}",
            String::from_utf8_lossy(data)
        );
        verify_write_data(&self.writes[self.write_index..], data);
        let next_write = &self.writes[self.write_index];
        self.write_index += 1;
        let result = if next_write.result == OK {
            next_write.data.len() as NetError
        } else {
            next_write.result
        };
        (next_write.mode, result)
    }

    fn all_read_data_consumed(&self) -> bool {
        self.read_index == self.reads.len()
    }

    fn all_write_data_consumed(&self) -> bool {
        self.write_index == self.writes.len()
    }

    fn silently_closed(&self) -> bool {
        self.silently_closed
    }

    fn set_silently_closed(&mut self) {
        self.silently_closed = true;
    }
}

/// SequencedSocketData: reads and writes that happen in the order of their sequence numbers, which run from 0
/// with no gap. A read whose turn has not come waits for the writes before it, and a write for the reads.
pub struct SequencedSocketData {
    reads: Vec<MockRead>,
    writes: Vec<MockWrite>,
    read_index: usize,
    write_index: usize,
    sequence_number: usize,
    read_state: IoState,
    write_state: IoState,
    tasks: TaskRunner,
    silently_closed: bool,
}

impl SequencedSocketData {
    pub fn new(reads: &[MockRead], writes: &[MockWrite], tasks: &TaskRunner) -> Self {
        // The sequence numbers are contiguous from 0, with no two pauses in a row, no synchronous event after
        // a pause, and no pause last.
        let (mut r, mut w, mut next, mut last_was_pause) = (0, 0, 0, false);
        while r < reads.len() || w < writes.len() {
            let event = if r < reads.len() && reads[r].sequence_number == next {
                r += 1;
                &reads[r - 1]
            } else if w < writes.len() && writes[w].sequence_number == next {
                w += 1;
                &writes[w - 1]
            } else {
                panic!("sequence number {next} not found where expected");
            };
            if event.is_pause() {
                assert!(!last_was_pause, "two pauses in a row at {next}");
                last_was_pause = true;
            } else if last_was_pause {
                assert_eq!(
                    event.mode,
                    IoMode::Async,
                    "a sync event after a pause at {next}"
                );
                last_was_pause = false;
            }
            next += 1;
        }
        assert!(!last_was_pause, "the last event is not a pause");
        Self {
            reads: reads.to_vec(),
            writes: writes.to_vec(),
            read_index: 0,
            write_index: 0,
            sequence_number: 0,
            read_state: IoState::Idle,
            write_state: IoState::Idle,
            tasks: tasks.clone(),
            silently_closed: false,
        }
    }

    fn peek_read(&self) -> &MockRead {
        &self.reads[self.read_index]
    }

    fn peek_write(&self) -> &MockWrite {
        &self.writes[self.write_index]
    }

    pub fn is_paused(&self) -> bool {
        debug_assert!(self.read_state != IoState::Paused || self.write_state != IoState::Paused);
        self.write_state == IoState::Paused || self.read_state == IoState::Paused
    }

    /// Resume: passes the pause; the event after it, if already waited on, completes at once: which one is
    /// returned, for the caller to complete within the call, as Chrome's Resume does.
    pub fn resume(&mut self) -> Option<Resumed> {
        assert!(self.is_paused(), "unable to Resume when not paused");
        self.sequence_number += 1;
        if self.read_state == IoState::Paused {
            self.read_state = IoState::Pending;
            self.read_index += 1;
        } else {
            self.write_state = IoState::Pending;
            self.write_index += 1;
        }
        if !self.all_write_data_consumed()
            && self.peek_write().sequence_number == self.sequence_number
        {
            if self.write_state != IoState::Pending {
                return None;
            }
            self.write_state = IoState::Completing;
            return Some(Resumed::Write);
        }
        assert!(!self.all_read_data_consumed());
        if self.read_state != IoState::Pending {
            return None;
        }
        self.read_state = IoState::Completing;
        Some(Resumed::Read)
    }

    fn maybe_post_read_complete_task(&mut self) {
        if self.read_state != IoState::Pending
            || self.peek_read().sequence_number != self.sequence_number
        {
            return;
        }
        if self.peek_read().result == ERR_IO_PENDING {
            self.read_state = IoState::Paused;
            return;
        }
        self.tasks
            .borrow_mut()
            .push_back(Task::SequencedReadComplete);
        assert_ne!(self.write_state, IoState::Completing);
        self.read_state = IoState::Completing;
    }

    fn maybe_post_write_complete_task(&mut self) {
        if self.write_state != IoState::Pending
            || self.write_index == self.writes.len()
            || self.peek_write().sequence_number != self.sequence_number
        {
            return;
        }
        if self.peek_write().result == ERR_IO_PENDING {
            self.write_state = IoState::Paused;
            return;
        }
        self.tasks
            .borrow_mut()
            .push_back(Task::SequencedWriteComplete);
        assert_ne!(self.read_state, IoState::Completing);
        self.write_state = IoState::Completing;
    }

    /// OnReadComplete: the read that was waiting, now at its turn.
    pub fn on_read_complete(&mut self) -> MockRead {
        assert_eq!(self.read_state, IoState::Completing);
        let data = self.reads[self.read_index].clone();
        self.read_index += 1;
        debug_assert_eq!(self.sequence_number, data.sequence_number);
        self.sequence_number += 1;
        self.read_state = IoState::Idle;
        self.maybe_post_write_complete_task();
        data
    }

    /// OnWriteComplete: the write that was waiting, now at its turn; its result.
    pub fn on_write_complete(&mut self) -> NetError {
        assert_eq!(self.write_state, IoState::Completing);
        let data = self.writes[self.write_index].clone();
        self.write_index += 1;
        debug_assert_eq!(self.sequence_number, data.sequence_number);
        self.sequence_number += 1;
        self.write_state = IoState::Idle;
        let rv = if data.result == OK {
            data.data.len() as NetError
        } else {
            data.result
        };
        if self.read_index < self.reads.len() {
            self.maybe_post_read_complete_task();
        }
        rv
    }
}

impl SocketDataProvider for SequencedSocketData {
    /// OnRead: the next read's answer; a SYNCHRONOUS ERR_IO_PENDING when it completes later.
    fn on_read(&mut self) -> MockRead {
        assert_eq!(self.read_state, IoState::Idle);
        assert!(
            !self.all_read_data_consumed(),
            "the application read with no read data left"
        );
        let next_read = self.peek_read().clone();
        assert!(next_read.sequence_number >= self.sequence_number);
        if next_read.sequence_number <= self.sequence_number {
            if next_read.mode == IoMode::Synchronous {
                self.read_index += 1;
                self.sequence_number += 1;
                self.maybe_post_write_complete_task();
                return next_read;
            }
            if next_read.result == ERR_IO_PENDING {
                self.read_state = IoState::Paused;
                return MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0);
            }
            self.tasks
                .borrow_mut()
                .push_back(Task::SequencedReadComplete);
            assert_ne!(self.write_state, IoState::Completing);
            self.read_state = IoState::Completing;
        } else if next_read.mode == IoMode::Synchronous {
            panic!("unable to perform synchronous IO while stopped");
        } else {
            self.read_state = IoState::Pending;
        }
        MockRead::result(IoMode::Synchronous, ERR_IO_PENDING, 0)
    }

    /// OnWrite: the next write's (mode, result) after checking the bytes written begin with its data; a
    /// partial write is legal.
    fn on_write(&mut self, data: &[u8]) -> (IoMode, NetError) {
        assert_eq!(self.write_state, IoState::Idle);
        assert!(
            !self.all_write_data_consumed(),
            "no more mock data to match write {:?}",
            String::from_utf8_lossy(data)
        );
        let next_write = self.peek_write().clone();
        assert!(next_write.sequence_number >= self.sequence_number);
        verify_write_data(&self.writes[self.write_index..], data);
        if next_write.sequence_number <= self.sequence_number {
            if next_write.mode == IoMode::Synchronous {
                self.write_index += 1;
                self.sequence_number += 1;
                self.maybe_post_read_complete_task();
                let rv = if next_write.result != OK {
                    next_write.result
                } else {
                    next_write.data.len() as NetError
                };
                return (IoMode::Synchronous, rv);
            }
            if next_write.result == ERR_IO_PENDING {
                self.write_state = IoState::Paused;
                return (IoMode::Synchronous, ERR_IO_PENDING);
            }
            self.tasks
                .borrow_mut()
                .push_back(Task::SequencedWriteComplete);
            assert_ne!(self.read_state, IoState::Completing);
            self.write_state = IoState::Completing;
        } else if next_write.mode == IoMode::Synchronous {
            panic!("unable to perform synchronous IO while stopped");
        } else {
            self.write_state = IoState::Pending;
        }
        (IoMode::Synchronous, ERR_IO_PENDING)
    }

    fn all_read_data_consumed(&self) -> bool {
        self.read_index == self.reads.len()
    }

    fn all_write_data_consumed(&self) -> bool {
        self.write_index == self.writes.len()
    }

    fn silently_closed(&self) -> bool {
        self.silently_closed
    }

    fn set_silently_closed(&mut self) {
        self.silently_closed = true;
    }
}

/// MockTCPClientSocket over a socket data provider, connected (CreateConnectedSocket). Its ReadIfReady and
/// Write post their callbacks as Tasks to `tasks`, the test's runner; OnReadComplete and OnWriteComplete return
/// the callback's result.
pub struct MockTcpClientSocket {
    data: Rc<RefCell<dyn SocketDataProvider>>,
    tasks: TaskRunner,
    connected: bool,
    peer_closed_connection: bool,
    was_used_to_convey_data: bool,
    need_read_data: bool,
    read_data: MockRead,
    read_offset: usize,
    pending_read_if_ready_callback: bool,
    pending_write_callback: bool,
}

impl MockTcpClientSocket {
    pub fn new(data: Rc<RefCell<dyn SocketDataProvider>>, tasks: &TaskRunner) -> Self {
        Self {
            data,
            tasks: tasks.clone(),
            connected: true,
            peer_closed_connection: false,
            was_used_to_convey_data: false,
            need_read_data: true,
            read_data: MockRead::result(IoMode::Synchronous, ERR_UNEXPECTED, 0),
            read_offset: 0,
            pending_read_if_ready_callback: false,
            pending_write_callback: false,
        }
    }

    /// OnReadComplete: the read the data provider completed; the ReadIfReady callback's result.
    pub fn on_read_complete(&mut self, data: MockRead) -> NetError {
        assert!(self.pending_read_if_ready_callback, "a read is pending");
        assert_ne!(data.result, ERR_IO_PENDING);
        assert!(self.need_read_data);
        self.read_data = data;
        self.need_read_data = false;
        self.read_data.mode = IoMode::Synchronous;
        self.pending_read_if_ready_callback = false;
        if self.read_data.result > 0 {
            OK
        } else {
            self.read_data.result
        }
    }

    /// OnWriteComplete: the write callback's result.
    pub fn on_write_complete(&mut self, rv: NetError) -> NetError {
        assert!(self.pending_write_callback, "a write is pending");
        self.pending_write_callback = false;
        rv
    }

    /// RunReadIfReadyCallback: None when the ReadIfReady was cancelled.
    pub fn run_read_if_ready_callback(&mut self, result: NetError) -> Option<NetError> {
        std::mem::take(&mut self.pending_read_if_ready_callback).then_some(result)
    }

    /// A Write callback posted by RunCallbackAsync.
    pub fn run_write_callback(&mut self, result: NetError) -> NetError {
        self.on_write_complete(result)
    }
}

impl StreamSocket for MockTcpClientSocket {
    /// ReadIfReadyImpl.
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        if !self.connected {
            return ERR_UNEXPECTED;
        }
        assert!(!self.pending_read_if_ready_callback);
        if self.need_read_data {
            self.read_data = self.data.borrow_mut().on_read();
            if self.read_data.result == ERR_CONNECTION_CLOSED {
                self.peer_closed_connection = true;
            }
            if self.read_data.result == ERR_IO_PENDING {
                self.pending_read_if_ready_callback = true;
                return ERR_IO_PENDING;
            }
            self.need_read_data = false;
        }
        let mut result = self.read_data.result;
        assert_ne!(result, ERR_IO_PENDING);
        if self.read_data.mode == IoMode::Async {
            self.read_data.mode = IoMode::Synchronous;
            self.pending_read_if_ready_callback = true;
            self.tasks
                .borrow_mut()
                .push_back(Task::ReadIfReadyCallback(result));
            return ERR_IO_PENDING;
        }
        self.was_used_to_convey_data = true;
        if !self.read_data.data.is_empty() {
            let remaining = self.read_data.data.len() - self.read_offset;
            let n = buf.len().min(remaining);
            buf[..n].copy_from_slice(&self.read_data.data[self.read_offset..self.read_offset + n]);
            self.read_offset += n;
            if self.read_offset == self.read_data.data.len() {
                self.need_read_data = true;
                self.read_offset = 0;
            }
            result = n as NetError;
        }
        result
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        assert!(!buf.is_empty());
        if !self.connected {
            return ERR_UNEXPECTED;
        }
        let (mode, result) = self.data.borrow_mut().on_write(buf);
        self.was_used_to_convey_data = true;
        if result == ERR_CONNECTION_CLOSED {
            self.peer_closed_connection = true;
        }
        if result == ERR_IO_PENDING {
            self.pending_write_callback = true;
            return ERR_IO_PENDING;
        }
        if mode == IoMode::Async {
            self.pending_write_callback = true;
            self.tasks
                .borrow_mut()
                .push_back(Task::WriteCallback(result));
            return ERR_IO_PENDING;
        }
        result
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.pending_read_if_ready_callback = false;
    }

    fn is_connected(&self) -> bool {
        self.connected && !self.peer_closed_connection && !self.data.borrow().silently_closed()
    }

    /// IsConnectedAndIdle: SequencedSocketData::IsIdle without busy_before_sync_reads_ is always idle.
    fn is_connected_and_idle(&self) -> bool {
        self.is_connected()
    }

    /// MockClientSocket::GetPeerAddress over an empty AddressList.
    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if !self.is_connected() {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        Ok(mock_peer_address())
    }

    fn was_ever_used(&self) -> bool {
        self.was_used_to_convey_data
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}
