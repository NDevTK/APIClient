//! Chromium net/socket/socket_test_util.h at 155.0.8059.84, the part these tests use: a transport whose reads
//! are scripted and whose writes are recorded (MockTCPClientSocket over a socket data provider), which a test
//! drives as the owner of a real transport would.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::base::net_errors::*;

use super::stream_socket::StreamSocket;

/// What the transport answers a read with, once the test queued it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MockRead {
    Data(Vec<u8>),
    Eof,
    Error(NetError),
}

/// What the transport answers a write with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MockWrite {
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
    reads: VecDeque<MockRead>,
    pub reads_asked: usize,
    pub write_results: VecDeque<MockWrite>,
    pub writes: Vec<Vec<u8>>,
    pub disconnected: bool,
}

impl MockData {
    pub fn add_read(&mut self, data: &[u8]) {
        self.reads.push_back(MockRead::Data(data.to_vec()));
    }

    pub fn add_eof(&mut self) {
        self.reads.push_back(MockRead::Eof);
    }

    pub fn add_read_error(&mut self, error: NetError) {
        self.reads.push_back(MockRead::Error(error));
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
            Some(MockRead::Data(bytes)) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                if n < bytes.len() {
                    d.reads.push_front(MockRead::Data(bytes[n..].to_vec()));
                }
                n as NetError
            }
            Some(MockRead::Eof) => 0,
            Some(MockRead::Error(e)) => e,
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        assert!(!buf.is_empty());
        let mut d = self.data.borrow_mut();
        d.writes.push(buf.to_vec());
        match d.write_results.pop_front().unwrap_or(MockWrite::All) {
            MockWrite::All => buf.len() as NetError,
            MockWrite::Pending => ERR_IO_PENDING,
            MockWrite::Error(e) => e,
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
}
