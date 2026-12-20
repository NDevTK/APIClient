//! Chromium net/socket/tcp_client_socket.cc over tcp_socket_posix.cc at 155.0.8059.84, for a socket the zone
//! connected and handed over (broker.rs): a non-blocking stream whose ReadIfReady and Write answer ERR_IO_PENDING
//! where the kernel would block. The connection's state is a Transport: a read or write that would block watches
//! the descriptor on the loop's MessagePumpEpoll, as SocketPosix's watchers do, and the readiness finishes a write
//! the socket kept and tells the connection's owner (stream_socket.rs's contract).

use std::cell::{Cell, RefCell};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, TcpStream};
use std::os::fd::{AsRawFd, RawFd};
use std::rc::{Rc, Weak};

use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::ssl::ssl_info::SslInfo;

use crate::message_pump_epoll::{
    FdWatchController, FdWatcher, MessagePumpEpoll, WATCH_READ, WATCH_WRITE,
};

/// MapSystemError (net_errors_posix.cc), for the errors a connected socket's recv and send answer. The rest of
/// its table names file and handle errors no socket call returns; Chrome's default for an unlisted one is
/// ERR_FAILED.
pub fn map_system_error(e: &std::io::Error) -> NetError {
    match e.kind() {
        ErrorKind::WouldBlock => ERR_IO_PENDING,
        ErrorKind::PermissionDenied => ERR_ACCESS_DENIED,
        ErrorKind::NetworkDown => ERR_INTERNET_DISCONNECTED,
        ErrorKind::TimedOut => ERR_TIMED_OUT,
        ErrorKind::ConnectionReset | ErrorKind::BrokenPipe => ERR_CONNECTION_RESET,
        ErrorKind::ConnectionAborted => ERR_CONNECTION_ABORTED,
        ErrorKind::ConnectionRefused => ERR_CONNECTION_REFUSED,
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => ERR_ADDRESS_UNREACHABLE,
        ErrorKind::NotConnected => ERR_SOCKET_NOT_CONNECTED,
        ErrorKind::OutOfMemory => ERR_OUT_OF_MEMORY,
        _ => ERR_FAILED,
    }
}

/// What a connection's owner is told on its readiness: the kept write's result, once the socket took it or
/// failed, and whether a waiting read may be issued again.
pub type OnReady = Box<dyn Fn(&Rc<Transport>, Option<NetError>, bool)>;

/// A connection's state, shared by its socket and the owner the pump's readiness reaches.
pub struct Transport {
    this: Weak<Transport>,
    pump: Rc<MessagePumpEpoll>,
    /// SocketPosix's read and write watchers. They are declared before the stream, so a dropped Transport stops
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
    on_ready: OnReady,
}

impl Transport {
    /// The connected `stream`, which the sandbox's hand-off made non-blocking, watched on `pump` and reporting
    /// its readiness to `on_ready`. Err with the net error when the zone's socket is already gone.
    pub fn new(
        stream: TcpStream,
        pump: &Rc<MessagePumpEpoll>,
        on_ready: OnReady,
    ) -> Result<Rc<Self>, NetError> {
        let peer = stream.peer_addr().map_err(|e| map_system_error(&e))?;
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
                map_system_error(&e)
            }
        }
    }

    pub fn was_ever_used(&self) -> bool {
        self.was_ever_used.get()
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
impl FdWatcher for Transport {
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

/// TCPClientSocket over a shared Transport.
pub struct TcpClientSocket(pub Rc<Transport>);

impl StreamSocket for TcpClientSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        let t = &self.0;
        assert!(!buf.is_empty());
        let stream = t.stream.borrow();
        let Some(stream) = stream.as_ref() else {
            return ERR_SOCKET_NOT_CONNECTED;
        };
        match (&*stream).read(buf) {
            Ok(n) => {
                t.was_ever_used.set(true);
                NetError::try_from(n).expect("a read's count fits a net result")
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                t.read_waiting.set(true);
                t.watch(WATCH_READ);
                ERR_IO_PENDING
            }
            Err(e) => map_system_error(&e),
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        let t = &self.0;
        assert!(!buf.is_empty());
        assert!(
            t.pending_write.borrow().is_none(),
            "no other write is pending"
        );
        let stream = t.stream.borrow();
        let Some(stream) = stream.as_ref() else {
            return ERR_SOCKET_NOT_CONNECTED;
        };
        match (&*stream).write(buf) {
            Ok(n) => {
                t.was_ever_used.set(true);
                NetError::try_from(n).expect("a write's count fits a net result")
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                *t.pending_write.borrow_mut() = Some(buf.to_vec());
                t.watch(WATCH_WRITE);
                ERR_IO_PENDING
            }
            Err(e) => map_system_error(&e),
        }
    }

    /// Disconnect: the descriptor is closed now, whoever else holds the Transport; a pending read or write is
    /// abandoned.
    fn disconnect(&mut self) {
        let t = &self.0;
        t.read_watcher.stop_watching_file_descriptor();
        t.write_watcher.stop_watching_file_descriptor();
        t.stream.borrow_mut().take();
        t.read_waiting.set(false);
        t.pending_write.borrow_mut().take();
    }

    /// IsConnected: open, and the peer has not ended the stream; unread bytes still count as connected.
    fn is_connected(&self) -> bool {
        self.0.peek().is_some()
    }

    /// IsConnectedAndIdle: connected, with no unread byte.
    fn is_connected_and_idle(&self) -> bool {
        self.0.peek() == Some(false)
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if !self.is_connected() {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        Ok(self.0.peer.clone())
    }

    fn was_ever_used(&self) -> bool {
        self.0.was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}
