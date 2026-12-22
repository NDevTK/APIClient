//! Chromium net/socket/tcp_socket_posix.cc over socket_posix.cc at 159.0.8154.112, for a socket the zone
//! connected and handed over (net_process/src/broker.rs, TCPSocketPosix::AdoptConnectedSocket): a non-blocking
//! stream whose ReadIfReady and Write answer ERR_IO_PENDING where the kernel would block. A read or write that
//! would block watches the descriptor on the loop's MessagePumpForIo (MessagePumpEpoll on Linux,
//! MessagePumpKqueue on macOS), as SocketPosix's watchers do, and the readiness finishes a write the socket kept
//! and tells the connection's owner (tcp_socket.rs's OnReady).

use std::cell::{Cell, RefCell};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, TcpStream};
use std::os::fd::{AsRawFd, RawFd};
use std::rc::{Rc, Weak};

use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::net_errors_posix::map_io_error;
use crate::socket::tcp_socket::OnReady;

use crate::base::message_loop::watchable_io_message_pump_posix::{
    FdWatcher, WATCH_READ, WATCH_WRITE,
};
use crate::base::message_loop::{FdWatchController, MessagePumpForIo};

/// TCPSocketPosix: a connection's state, shared by its TCPClientSocket and the owner the pump's readiness
/// reaches.
pub struct TcpSocketPosix {
    this: Weak<TcpSocketPosix>,
    pump: Rc<MessagePumpForIo>,
    /// SocketPosix's read and write watchers. They are declared before the stream, so a dropped socket stops
    /// its watches before its descriptor closes.
    read_watcher: FdWatchController,
    write_watcher: FdWatchController,
    /// The connection, until Disconnect closes it.
    stream: RefCell<Option<TcpStream>>,
    peer: IpEndPoint,
    /// A ReadIfReady answered ERR_IO_PENDING; the read watcher waits for the socket to be readable.
    read_waiting: Cell<bool>,
    /// The bytes of a Write that answered ERR_IO_PENDING, kept until the socket takes them.
    pending_write: RefCell<Option<Vec<u8>>>,
    /// Bytes were read or written (WasEverUsed).
    was_ever_used: Cell<bool>,
    on_ready: OnReady<TcpSocketPosix>,
}

impl TcpSocketPosix {
    /// The connected `stream`, which the sandbox's hand-off made non-blocking, watched on `pump` and reporting
    /// its readiness to `on_ready`. Err with the net error when the zone's socket is already gone.
    pub fn new(
        stream: TcpStream,
        pump: &Rc<MessagePumpForIo>,
        on_ready: OnReady<TcpSocketPosix>,
    ) -> Result<Rc<Self>, NetError> {
        let peer = stream.peer_addr().map_err(|e| map_io_error(&e))?;
        let address = match peer.ip() {
            IpAddr::V4(a) => IpAddress::from_bytes(&a.octets()),
            IpAddr::V6(a) => IpAddress::from_bytes(&a.octets()),
        };
        Ok(Rc::new_cyclic(|this| Self {
            this: this.clone(),
            pump: pump.clone(),
            read_watcher: FdWatchController::new(),
            write_watcher: FdWatchController::new(),
            stream: RefCell::new(Some(stream)),
            peer: IpEndPoint::new(address, peer.port()),
            read_waiting: Cell::new(false),
            pending_write: RefCell::new(None),
            was_ever_used: Cell::new(false),
            on_ready,
        }))
    }

    fn fd(&self) -> RawFd {
        self.stream
            .borrow()
            .as_ref()
            .expect("an open connection is watched")
            .as_raw_fd()
    }

    /// WatchFileDescriptor(socket_fd_, persistent, `mode`) on the read or the write watcher.
    fn watch(&self, mode: i32) {
        let controller = if mode == WATCH_READ {
            &self.read_watcher
        } else {
            &self.write_watcher
        };
        let watcher: Weak<dyn FdWatcher> = self.this.clone() as _;
        assert!(
            self.pump
                .watch_file_descriptor(self.fd(), true, mode, controller, watcher)
        );
    }

    /// The socket is writable: the kept write's count once the kernel took some of it, its error, or
    /// ERR_IO_PENDING while none fit.
    fn complete_pending_write(&self) -> NetError {
        let mut pending = self.pending_write.borrow_mut();
        let bytes = pending
            .as_ref()
            .expect("the write watcher watches a kept write");
        let stream = self.stream.borrow();
        let stream = stream.as_ref().expect("Disconnect drops a pending write");
        match (&*stream).write(bytes) {
            Ok(n) => {
                *pending = None;
                self.was_ever_used.set(true);
                NetError::try_from(n).expect("a write's count fits a net result")
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => ERR_IO_PENDING,
            Err(e) => {
                *pending = None;
                map_io_error(&e)
            }
        }
    }

    pub fn was_ever_used(&self) -> bool {
        self.was_ever_used.get()
    }

    /// ReadIfReady: the bytes the kernel holds, or ERR_IO_PENDING with the read watcher waiting.
    pub fn read_if_ready(&self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        let stream = self.stream.borrow();
        let Some(stream) = stream.as_ref() else {
            return ERR_SOCKET_NOT_CONNECTED;
        };
        match (&*stream).read(buf) {
            Ok(n) => {
                self.was_ever_used.set(true);
                NetError::try_from(n).expect("a read's count fits a net result")
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                self.read_waiting.set(true);
                self.watch(WATCH_READ);
                ERR_IO_PENDING
            }
            Err(e) => map_io_error(&e),
        }
    }

    /// Write: the count the kernel took, or ERR_IO_PENDING with the bytes kept until the socket is writable.
    pub fn write(&self, buf: &[u8]) -> NetError {
        assert!(!buf.is_empty());
        assert!(
            self.pending_write.borrow().is_none(),
            "no other write is pending"
        );
        let stream = self.stream.borrow();
        let Some(stream) = stream.as_ref() else {
            return ERR_SOCKET_NOT_CONNECTED;
        };
        match (&*stream).write(buf) {
            Ok(n) => {
                self.was_ever_used.set(true);
                NetError::try_from(n).expect("a write's count fits a net result")
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                *self.pending_write.borrow_mut() = Some(buf.to_vec());
                self.watch(WATCH_WRITE);
                ERR_IO_PENDING
            }
            Err(e) => map_io_error(&e),
        }
    }

    /// Close: the descriptor is closed now, whoever else holds the socket; a pending read or write is abandoned.
    pub fn close(&self) {
        self.read_watcher.stop_watching_file_descriptor();
        self.write_watcher.stop_watching_file_descriptor();
        self.stream.borrow_mut().take();
        self.read_waiting.set(false);
        self.pending_write.borrow_mut().take();
    }

    /// IsConnected: open, and the peer has not ended the stream; unread bytes still count as connected.
    pub fn is_connected(&self) -> bool {
        self.peek().is_some()
    }

    /// IsConnectedAndIdle: connected, with no unread byte.
    pub fn is_connected_and_idle(&self) -> bool {
        self.peek() == Some(false)
    }

    /// GetPeerAddress: the address the zone connected.
    pub fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if !self.is_connected() {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        Ok(self.peer.clone())
    }

    /// TCPSocketPosix::IsConnected's peek: Some(true) for bytes waiting, Some(false) for none, None once the peer
    /// ended the stream or the socket failed.
    fn peek(&self) -> Option<bool> {
        let stream = self.stream.borrow();
        match stream.as_ref()?.peek(&mut [0]) {
            Ok(0) => None,
            Ok(_) => Some(true),
            Err(e) if e.kind() == ErrorKind::WouldBlock => Some(false),
            Err(_) => None,
        }
    }
}

/// SocketPosix's OnFileCanReadWithoutBlocking and OnFileCanWriteWithoutBlocking: a watch that is answered stops,
/// and the owner is told.
impl FdWatcher for TcpSocketPosix {
    fn on_file_can_read_without_blocking(&self, _fd: RawFd) {
        self.read_watcher.stop_watching_file_descriptor();
        assert!(
            self.read_waiting.replace(false),
            "the read watcher watches a waiting read"
        );
        let this = self.this.upgrade().expect("a watched transport is held");
        (self.on_ready)(&this, None, true);
    }

    fn on_file_can_write_without_blocking(&self, _fd: RawFd) {
        let rv = self.complete_pending_write();
        if rv == ERR_IO_PENDING {
            return;
        }
        self.write_watcher.stop_watching_file_descriptor();
        let this = self.this.upgrade().expect("a watched transport is held");
        (self.on_ready)(&this, Some(rv), false);
    }
}
