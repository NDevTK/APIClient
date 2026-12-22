//! Chromium net/socket/socket_bio_adapter.cc at 159.0.8154.112: SocketBIOAdapter, the BIO between BoringSSL
//! and the transport. It reads the transport a buffer at a time and hands those bytes out as asked, keeping a
//! read's failure, and buffers what is written in a ring the transport drains, keeping a write's failure,
//! which it reports on the read side too once nothing is left to read (crbug.com/249848).
//!
//! This stack's Ssl takes its input pushed rather than pulling it through a BIO, so SSLClientSocketImpl calls
//! `bio_read` where BoringSSL would call BIO_read and hands the bytes to the Ssl. The delegate's OnReadReady and
//! OnWriteReady are returned to the caller as `Ready`, and the read readiness Chrome posts as a task is a flag
//! the caller runs on its next turn (`call_on_read_ready`).

use crate::base::net_errors::*;

use super::stream_socket::StreamSocket;

/// What a BIO_read or BIO_write answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bio {
    /// This many bytes moved.
    Bytes(usize),
    /// BIO_set_retry_read or BIO_set_retry_write: try again once the delegate is told the transport is ready.
    Retry,
    /// The transport's failure, which OpenSSLPutNetError queues.
    Error(NetError),
}

/// Which of the delegate's signals a transport completion raised, in the order Chrome raises them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ready {
    pub write: bool,
    pub read: bool,
}

pub struct SocketBioAdapter {
    read_buffer_capacity: usize,
    write_buffer_capacity: usize,
    /// read_buffer_ and read_offset_: the bytes of the last transport read, of which the first read_offset
    /// were handed out. Empty while no read's bytes are held.
    read_buffer: Vec<u8>,
    read_offset: usize,
    /// read_result_: 0 when no read is held, ERR_IO_PENDING while one waits, the byte count of the held read,
    /// or the error the last read failed with, which every later bio_read reports.
    read_result: NetError,
    /// write_buffer_: the ring, empty when nothing is buffered. Its bytes start at write_offset, wrapping at
    /// write_buffer_capacity, and write_buffer_used of them are unwritten.
    write_buffer: Vec<u8>,
    write_offset: usize,
    write_buffer_used: usize,
    /// write_error_: OK, ERR_IO_PENDING while a transport write waits, or the error a write failed with.
    write_error: NetError,
    /// CallOnReadReady, posted by a write that failed at once while a read waits.
    read_ready_posted: bool,
}

impl SocketBioAdapter {
    pub fn new(read_buffer_capacity: usize, write_buffer_capacity: usize) -> Self {
        assert!(read_buffer_capacity > 0 && write_buffer_capacity > 0);
        Self {
            read_buffer_capacity,
            write_buffer_capacity,
            read_buffer: Vec::new(),
            read_offset: 0,
            read_result: 0,
            write_buffer: Vec::new(),
            write_offset: 0,
            write_buffer_used: 0,
            write_error: OK,
            read_ready_posted: false,
        }
    }

    /// HasPendingReadData: a transport read's bytes are held and not all handed out.
    pub fn has_pending_read_data(&self) -> bool {
        self.read_result > 0
    }

    /// BIORead: up to `out.len()` bytes of the held read, reading the transport for a whole buffer first when
    /// none is held. A failed write is reported here once no read result is held.
    pub fn bio_read(&mut self, socket: &mut dyn StreamSocket, out: &mut [u8]) -> Bio {
        if out.is_empty() {
            return Bio::Bytes(0);
        }
        if self.write_error != OK
            && self.write_error != ERR_IO_PENDING
            && (self.read_result == 0 || self.read_result == ERR_IO_PENDING)
        {
            return Bio::Error(self.write_error);
        }
        if self.read_result == 0 {
            // Read a whole buffer although fewer bytes were asked for: the SSL layer reads a record's header
            // and body separately, and one transport read is cheaper.
            assert!(self.read_buffer.is_empty() && self.read_offset == 0);
            self.read_buffer = vec![0; self.read_buffer_capacity];
            self.read_result = ERR_IO_PENDING;
            let result = socket.read_if_ready(&mut self.read_buffer);
            if result == ERR_IO_PENDING {
                self.read_buffer = Vec::new();
            } else {
                self.handle_socket_read_result(result);
            }
        }
        if self.read_result == ERR_IO_PENDING {
            return Bio::Retry;
        }
        if self.read_result < 0 {
            return Bio::Error(self.read_result);
        }
        let held = self.read_result as usize;
        assert!(self.read_offset < held);
        let n = out.len().min(held - self.read_offset);
        out[..n].copy_from_slice(&self.read_buffer[self.read_offset..self.read_offset + n]);
        self.read_offset += n;
        if self.read_offset == held {
            self.read_buffer = Vec::new();
            self.read_offset = 0;
            self.read_result = 0;
        }
        Bio::Bytes(n)
    }

    /// HandleSocketReadResult: a transport read's result, its end of stream canonicalized to
    /// ERR_CONNECTION_CLOSED so that no layer above reads it as success.
    fn handle_socket_read_result(&mut self, result: NetError) {
        assert_ne!(result, ERR_IO_PENDING);
        assert_eq!(self.read_result, ERR_IO_PENDING);
        let result = if result == 0 {
            ERR_CONNECTION_CLOSED
        } else {
            result
        };
        if result > 0 {
            self.read_buffer.truncate(result as usize);
        } else {
            self.read_buffer = Vec::new();
        }
        self.read_result = result;
    }

    /// OnSocketReadIfReadyComplete: the transport's ReadIfReady may be retried (OK) or failed. OK here is not
    /// an end of stream. The delegate's OnReadReady follows.
    pub fn on_socket_read_if_ready_complete(&mut self, result: NetError) -> Ready {
        assert_eq!(self.read_result, ERR_IO_PENDING);
        assert!(
            result <= OK,
            "ReadIfReady completes with OK or an error, not {result}"
        );
        self.read_result = result;
        Ready {
            write: false,
            read: true,
        }
    }

    /// BIOWrite: as much of `data` as the ring has room for, then a transport write of what it holds.
    pub fn bio_write(&mut self, socket: &mut dyn StreamSocket, data: &[u8]) -> Bio {
        if data.is_empty() {
            return Bio::Bytes(0);
        }
        // A buffered byte means a transport write is pending to flush it.
        assert!(self.write_buffer_used == 0 || self.write_error == ERR_IO_PENDING);
        if self.write_error != OK && self.write_error != ERR_IO_PENDING {
            return Bio::Error(self.write_error);
        }
        if self.write_buffer.is_empty() {
            assert_eq!(self.write_buffer_used, 0);
            self.write_buffer = vec![0; self.write_buffer_capacity];
            self.write_offset = 0;
        }
        let capacity = self.write_buffer_capacity;
        if self.write_buffer_used == capacity {
            return Bio::Retry;
        }
        // Fill from the end of the unwritten bytes to the end of the ring, then wrap to its start.
        let mut copied = 0;
        while copied < data.len() && self.write_buffer_used < capacity {
            let end = (self.write_offset + self.write_buffer_used) % capacity;
            let room = if end >= self.write_offset {
                capacity - end
            } else {
                self.write_offset - end
            };
            let chunk = room.min(data.len() - copied);
            self.write_buffer[end..end + chunk].copy_from_slice(&data[copied..copied + chunk]);
            copied += chunk;
            self.write_buffer_used += chunk;
        }
        assert!(copied == data.len() || self.write_buffer_used == capacity);
        self.socket_write(socket);
        // A write that failed at once while a read waits signals that read on the next turn, not reentrantly.
        if self.write_error != OK
            && self.write_error != ERR_IO_PENDING
            && self.read_result == ERR_IO_PENDING
        {
            self.read_ready_posted = true;
        }
        Bio::Bytes(copied)
    }

    /// SocketWrite: transport writes of the ring's contiguous unwritten bytes until one pends or fails.
    fn socket_write(&mut self, socket: &mut dyn StreamSocket) {
        while self.write_error == OK && self.write_buffer_used > 0 {
            let size = self
                .write_buffer_used
                .min(self.write_buffer_capacity - self.write_offset);
            self.write_error = ERR_IO_PENDING;
            let result =
                socket.write(&self.write_buffer[self.write_offset..self.write_offset + size]);
            if result != ERR_IO_PENDING {
                self.handle_socket_write_result(result);
            }
        }
    }

    /// HandleSocketWriteResult: a failure is kept and the ring dropped; otherwise the ring advances.
    fn handle_socket_write_result(&mut self, result: NetError) {
        assert_ne!(result, ERR_IO_PENDING);
        assert_eq!(self.write_error, ERR_IO_PENDING);
        if result < 0 {
            self.write_error = result;
            self.write_buffer = Vec::new();
            self.write_buffer_used = 0;
            return;
        }
        let written = result as usize;
        assert!(written <= self.write_buffer_used);
        assert!(written <= self.write_buffer_capacity - self.write_offset);
        self.write_offset += written;
        self.write_buffer_used -= written;
        if self.write_offset == self.write_buffer_capacity {
            self.write_offset = 0;
        }
        self.write_error = OK;
        if self.write_buffer_used == 0 {
            self.write_buffer = Vec::new();
            self.write_offset = 0;
        }
    }

    /// OnSocketWriteComplete: the pending transport write's result. OnWriteReady follows when the ring was
    /// full, and OnReadReady when the write failed while a read waits, since bio_read reports it.
    pub fn on_socket_write_complete(
        &mut self,
        socket: &mut dyn StreamSocket,
        result: NetError,
    ) -> Ready {
        assert_eq!(self.write_error, ERR_IO_PENDING);
        let was_full = self.write_buffer_used == self.write_buffer_capacity;
        self.handle_socket_write_result(result);
        self.socket_write(socket);
        Ready {
            write: was_full,
            read: result < 0 && self.read_result == ERR_IO_PENDING,
        }
    }

    /// CallOnReadReady, the task a failed write posted: OnReadReady, if a read still waits.
    pub fn call_on_read_ready(&mut self) -> Ready {
        let posted = std::mem::take(&mut self.read_ready_posted);
        Ready {
            write: false,
            read: posted && self.read_result == ERR_IO_PENDING,
        }
    }

    /// Whether CallOnReadReady is posted and has not run.
    pub fn read_ready_posted(&self) -> bool {
        self.read_ready_posted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::socket::socket_test_util::{MockTransport, TransportWrite};

    /// A read of a whole buffer is handed out in pieces; the end of stream reads as ERR_CONNECTION_CLOSED, and
    /// keeps doing so.
    #[test]
    fn reads() {
        let (mut t, data) = MockTransport::new();
        data.borrow_mut().add_read(b"abcdef");
        let mut a = SocketBioAdapter::new(4, 4);
        let mut out = [0u8; 2];
        assert_eq!(a.bio_read(&mut t, &mut out), Bio::Bytes(2));
        assert_eq!(&out, b"ab");
        assert!(a.has_pending_read_data());
        assert_eq!(a.bio_read(&mut t, &mut out), Bio::Bytes(2));
        assert_eq!(&out, b"cd");
        assert!(!a.has_pending_read_data());
        assert_eq!(a.bio_read(&mut t, &mut out), Bio::Bytes(2));
        assert_eq!(&out, b"ef");
        assert_eq!(a.bio_read(&mut t, &mut out), Bio::Retry);
        assert_eq!(data.borrow().reads_asked, 3);
        data.borrow_mut().add_eof();
        assert!(a.on_socket_read_if_ready_complete(OK).read);
        assert_eq!(
            a.bio_read(&mut t, &mut out),
            Bio::Error(ERR_CONNECTION_CLOSED)
        );
        assert_eq!(
            a.bio_read(&mut t, &mut out),
            Bio::Error(ERR_CONNECTION_CLOSED)
        );
    }

    /// The ring takes what fits, the transport drains it in contiguous pieces across the wrap, a full ring
    /// asks for a retry, and its draining signals write readiness.
    #[test]
    fn ring() {
        let (mut t, data) = MockTransport::new();
        data.borrow_mut().write_results = vec![TransportWrite::Pending].into();
        let mut a = SocketBioAdapter::new(8, 8);
        assert_eq!(a.bio_write(&mut t, b"0123456789"), Bio::Bytes(8));
        assert_eq!(a.bio_write(&mut t, b"89"), Bio::Retry);
        // The transport took the first five bytes of the pending write.
        data.borrow_mut().write_results = vec![TransportWrite::Pending].into();
        let ready = a.on_socket_write_complete(&mut t, 5);
        assert_eq!(
            ready,
            Ready {
                write: true,
                read: false
            }
        );
        assert_eq!(a.bio_write(&mut t, b"89abcdef"), Bio::Bytes(5));
        data.borrow_mut().write_results = vec![TransportWrite::All].into();
        assert_eq!(
            a.on_socket_write_complete(&mut t, 3),
            Ready {
                write: true,
                read: false
            }
        );
        // Each transport write offers contiguous ring bytes: the whole ring, the 3 left before its end once 5
        // were written, then the 5 wrapped to its start.
        let d = data.borrow();
        let offered: Vec<&[u8]> = d.writes.iter().map(Vec::as_slice).collect();
        assert_eq!(offered, [&b"01234567"[..], b"567", b"89abc"]);
    }

    /// A failed write is reported by the next read, and signals a waiting read on the next turn.
    #[test]
    fn write_error_reaches_reads() {
        let (mut t, data) = MockTransport::new();
        let mut a = SocketBioAdapter::new(8, 8);
        let mut out = [0u8; 8];
        assert_eq!(a.bio_read(&mut t, &mut out), Bio::Retry);
        data.borrow_mut().write_results = vec![TransportWrite::Error(ERR_CONNECTION_RESET)].into();
        assert_eq!(a.bio_write(&mut t, b"x"), Bio::Bytes(1));
        assert!(a.read_ready_posted());
        assert!(a.call_on_read_ready().read);
        assert_eq!(
            a.bio_read(&mut t, &mut out),
            Bio::Error(ERR_CONNECTION_RESET)
        );
        assert_eq!(a.bio_write(&mut t, b"y"), Bio::Error(ERR_CONNECTION_RESET));
    }
}
