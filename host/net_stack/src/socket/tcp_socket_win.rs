//! Chromium net/socket/tcp_socket_win.cc's TCPSocketDefaultWin at 159.0.8154.112, Chrome's Windows socket while
//! kTcpSocketIoCompletionPortWin is off (its default in 155), for a socket the zone connected and handed over
//! (net_process/src/broker.rs, AdoptConnectedSocket). Reads are WSAEventSelect's: ReadIfReady's recv answers
//! ERR_IO_PENDING where the kernel holds nothing, and the read event's watcher tells the owner to read again.
//! Writes are overlapped WSASends, whose event's watcher finishes one that did not complete at once. Each
//! watcher is an ObjectWatcher (base/win/object_watcher.rs) on the loop's MessagePumpForIo, and the owner is
//! told as tcp_socket.rs's OnReady says.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::os::windows::io::AsRawSocket;
use std::rc::{Rc, Weak};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Networking::WinSock::{
    FD_CLOSE, FD_READ, MSG_PEEK, SOCKET, SOCKET_ERROR, WSA_INVALID_EVENT, WSA_IO_PENDING, WSABUF,
    WSACloseEvent, WSACreateEvent, WSAEVENT, WSAEWOULDBLOCK, WSAEnumNetworkEvents, WSAEventSelect,
    WSAGetLastError, WSAGetOverlappedResult, WSANETWORKEVENTS, WSAResetEvent, WSASend, recv,
};
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::System::Threading::{ResetEvent, WaitForSingleObject};

use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::message_loop::message_pump_win::MessagePumpForIo;
use crate::base::net_errors::*;
use crate::base::net_errors_win::{map_io_error, map_system_error};
use crate::base::win::object_watcher::{ObjectWatcher, ObjectWatcherDelegate};
use crate::socket::tcp_socket::OnReady;

/// TCPSocketDefaultWin::CoreImpl: the events and the write's OVERLAPPED, which outlive the socket while a write
/// is in flight (WatchForWrite's AddRef, here `in_flight`).
struct Core {
    this: Weak<Core>,
    /// The socket that made this core, until Close detaches it.
    socket: RefCell<Weak<TcpSocketWin>>,
    /// The event WSAEventSelect signals for FD_READ and FD_CLOSE; WSA_INVALID_EVENT once detached.
    read_event: Cell<WSAEVENT>,
    /// The write's OVERLAPPED, its hEvent the write's event. The OS writes its status fields while a write is in
    /// flight, so it lives at a fixed address for the core's life.
    write_overlapped: Box<UnsafeCell<OVERLAPPED>>,
    /// The bytes of the write in flight, which the OS reads until it completes.
    write_buffer: RefCell<Option<Vec<u8>>>,
    non_blocking_reads_initialized: Cell<bool>,
    reader: Rc<ReadDelegate>,
    writer: Rc<WriteDelegate>,
    read_watcher: ObjectWatcher,
    write_watcher: ObjectWatcher,
    /// The core holds itself while a write is in flight.
    in_flight: RefCell<Option<Rc<Core>>>,
}

/// CoreImpl::ReadDelegate.
struct ReadDelegate(Weak<Core>);

/// CoreImpl::WriteDelegate.
struct WriteDelegate(Weak<Core>);

impl Core {
    fn new(pump: &Rc<MessagePumpForIo>) -> Rc<Core> {
        // SAFETY: no arguments; the events are closed in Detach and Drop.
        let (read_event, write_event) = unsafe { (WSACreateEvent(), WSACreateEvent()) };
        assert!(
            read_event != WSA_INVALID_EVENT && write_event != WSA_INVALID_EVENT,
            "WSACreateEvent: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: an all-zero OVERLAPPED is its documented initial state.
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = write_event as HANDLE;
        Rc::new_cyclic(|this| Core {
            this: this.clone(),
            socket: RefCell::new(Weak::new()),
            read_event: Cell::new(read_event),
            write_overlapped: Box::new(UnsafeCell::new(overlapped)),
            write_buffer: RefCell::new(None),
            non_blocking_reads_initialized: Cell::new(false),
            reader: Rc::new(ReadDelegate(this.clone())),
            writer: Rc::new(WriteDelegate(this.clone())),
            read_watcher: ObjectWatcher::new(pump),
            write_watcher: ObjectWatcher::new(pump),
            in_flight: RefCell::new(None),
        })
    }

    fn write_event(&self) -> HANDLE {
        // SAFETY: hEvent is set once at construction; the OS writes only the status fields.
        unsafe { (*self.write_overlapped.get()).hEvent }
    }

    /// WatchForRead: reads use WSAEventSelect, which closesocket cancels, so no reference is held for them.
    fn watch_for_read(&self) {
        let delegate: Weak<dyn ObjectWatcherDelegate> = Rc::downgrade(&self.reader) as _;
        self.read_watcher
            .start_watching_once(self.read_event.get() as HANDLE, delegate);
    }

    /// WatchForWrite: the core holds itself until the write's event is signaled.
    fn watch_for_write(&self) {
        *self.in_flight.borrow_mut() = Some(self.this.upgrade().expect("a watching core is held"));
        let delegate: Weak<dyn ObjectWatcherDelegate> = Rc::downgrade(&self.writer) as _;
        self.write_watcher
            .start_watching_once(self.write_event(), delegate);
    }

    /// Detach: the socket is closed; a read is no longer signaled, and its event goes.
    fn detach(&self) {
        self.read_watcher.stop_watching();
        // SAFETY: the read event this core made, closed once.
        unsafe { WSACloseEvent(self.read_event.replace(WSA_INVALID_EVENT)) };
        *self.socket.borrow_mut() = Weak::new();
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        debug_assert!(
            self.read_event.get() == WSA_INVALID_EVENT,
            "Detach was called before the core's last reference went"
        );
        self.write_watcher.stop_watching();
        // SAFETY: the write event this core made, closed once.
        unsafe { WSACloseEvent(self.write_event() as WSAEVENT) };
    }
}

/// ReadDelegate::OnObjectSignaled: a connect is never pending on a handed socket, so the signal is
/// DidSignalRead's.
impl ObjectWatcherDelegate for ReadDelegate {
    fn on_object_signaled(&self, object: HANDLE) {
        let core = self.0.upgrade().expect("a watched read's core is held");
        debug_assert!(object == core.read_event.get() as HANDLE);
        let socket = core
            .socket
            .borrow()
            .upgrade()
            .expect("a read is not signaled after Detach");
        socket.did_signal_read();
    }
}

/// WriteDelegate::OnObjectSignaled: the socket, if it still stands, finishes the write, and the core's
/// self-reference goes (WatchForWrite's AddRef, balanced).
impl ObjectWatcherDelegate for WriteDelegate {
    fn on_object_signaled(&self, object: HANDLE) {
        let core = self.0.upgrade().expect("a write in flight holds its core");
        debug_assert!(object == core.write_event());
        let socket = core.socket.borrow().upgrade();
        if let Some(socket) = socket {
            socket.did_complete_write(&core);
        }
        core.in_flight.borrow_mut().take();
    }
}

/// TCPSocketWin (TCPSocketDefaultWin): a connection's state, shared by its TCPClientSocket and the owner the
/// watchers' signals reach.
pub struct TcpSocketWin {
    this: Weak<TcpSocketWin>,
    /// The connection, until Close closes it.
    stream: RefCell<Option<TcpStream>>,
    core: RefCell<Option<Rc<Core>>>,
    peer: IpEndPoint,
    /// read_if_ready_callback_: a ReadIfReady answered ERR_IO_PENDING and waits on the read event.
    read_waiting: Cell<bool>,
    /// write_callback_: a Write answered ERR_IO_PENDING and waits on the write's event.
    write_waiting: Cell<bool>,
    /// Bytes were read or written (WasEverUsed).
    was_ever_used: Cell<bool>,
    on_ready: OnReady<TcpSocketWin>,
}

/// ResetEventIfSignaled: whether `event` was signaled, reset if it was.
fn reset_event_if_signaled(event: HANDLE) -> bool {
    // SAFETY: a live event; a zero timeout only polls it.
    if unsafe { WaitForSingleObject(event, 0) } != WAIT_OBJECT_0 {
        return false;
    }
    // SAFETY: a live event.
    let ok = unsafe { ResetEvent(event) };
    assert!(ok != 0, "ResetEvent: {}", std::io::Error::last_os_error());
    true
}

/// This thread's last Winsock error.
fn wsa_last_error() -> i32 {
    // SAFETY: reads this thread's last Winsock error.
    unsafe { WSAGetLastError() }
}

impl TcpSocketWin {
    /// AdoptConnectedSocket: the connected `stream`, made non-blocking, watched on `pump` and reporting its
    /// readiness to `on_ready`. Err with the net error when the zone's socket is already gone.
    pub fn new(
        stream: TcpStream,
        pump: &Rc<MessagePumpForIo>,
        on_ready: OnReady<TcpSocketWin>,
    ) -> Result<Rc<Self>, NetError> {
        stream.set_nonblocking(true).map_err(|e| map_io_error(&e))?;
        let peer = stream.peer_addr().map_err(|e| map_io_error(&e))?;
        let address = match peer.ip() {
            IpAddr::V4(a) => IpAddress::from_bytes(&a.octets()),
            IpAddr::V6(a) => IpAddress::from_bytes(&a.octets()),
        };
        let core = Core::new(pump);
        let socket = Rc::new_cyclic(|this| Self {
            this: this.clone(),
            stream: RefCell::new(Some(stream)),
            core: RefCell::new(Some(core.clone())),
            peer: IpEndPoint::new(address, peer.port()),
            read_waiting: Cell::new(false),
            write_waiting: Cell::new(false),
            was_ever_used: Cell::new(false),
            on_ready,
        });
        *core.socket.borrow_mut() = Rc::downgrade(&socket);
        Ok(socket)
    }

    fn raw(&self) -> Option<SOCKET> {
        self.stream
            .borrow()
            .as_ref()
            .map(|s| s.as_raw_socket() as SOCKET)
    }

    fn core(&self) -> Rc<Core> {
        self.core
            .borrow()
            .clone()
            .expect("an open socket has its core")
    }

    pub fn was_ever_used(&self) -> bool {
        self.was_ever_used.get()
    }

    /// HasPendingRead.
    fn has_pending_read(&self) -> bool {
        self.read_waiting.get()
    }

    /// ReadIfReady: the bytes the kernel holds, or ERR_IO_PENDING with the read event watched. The first call
    /// selects FD_READ and FD_CLOSE on the read event.
    pub fn read_if_ready(&self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        assert!(!self.read_waiting.get(), "no other read waits");
        let Some(socket) = self.raw() else {
            return ERR_SOCKET_NOT_CONNECTED;
        };
        let core = self.core();
        if !core.non_blocking_reads_initialized.get() {
            // SAFETY: a socket this process owns and the core's live event.
            unsafe {
                WSAEventSelect(
                    socket,
                    core.read_event.get(),
                    i32::try_from(FD_READ | FD_CLOSE).expect("the event bits fit"),
                )
            };
            core.non_blocking_reads_initialized.set(true);
        }
        let len = i32::try_from(buf.len()).unwrap_or(i32::MAX);
        // SAFETY: `buf` is writable for `len` bytes.
        let rv = unsafe { recv(socket, buf.as_mut_ptr(), len, 0) };
        let os_error = wsa_last_error();
        if rv != SOCKET_ERROR {
            self.was_ever_used.set(true);
            return rv;
        }
        if os_error != WSAEWOULDBLOCK {
            return map_system_error(os_error);
        }
        self.read_waiting.set(true);
        core.watch_for_read();
        ERR_IO_PENDING
    }

    /// Write: an overlapped WSASend of a copy of `buf`, which the OS reads until it completes. The count where it
    /// completed at once, or ERR_IO_PENDING with the write's event watched.
    pub fn write(&self, buf: &[u8]) -> NetError {
        assert!(!buf.is_empty());
        assert!(!self.write_waiting.get(), "no other write is pending");
        let Some(socket) = self.raw() else {
            return ERR_SOCKET_NOT_CONNECTED;
        };
        let core = self.core();
        let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        let mut bytes = core.write_buffer.borrow_mut();
        assert!(bytes.is_none(), "the core holds no other write's bytes");
        let data = bytes.insert(buf[..len as usize].to_vec());
        let write_buffer = WSABUF {
            len,
            buf: data.as_mut_ptr(),
        };
        let mut num = 0u32;
        // SAFETY: the buffer the WSABUF names and the core's OVERLAPPED live until the write completes: the
        // core keeps both, and holds itself while the write is in flight.
        let rv = unsafe {
            WSASend(
                socket,
                &write_buffer,
                1,
                &mut num,
                0,
                core.write_overlapped.get(),
                None,
            )
        };
        let os_error = wsa_last_error();
        if rv == 0 {
            if reset_event_if_signaled(core.write_event()) {
                *bytes = None;
                if num > len {
                    // A Winsock interceptor reported more written than was asked (a broken LSP).
                    return ERR_WINSOCK_UNEXPECTED_WRITTEN_BYTES;
                }
                self.was_ever_used.set(true);
                return NetError::try_from(num).expect("a write's count fits a net result");
            }
        } else if os_error != WSA_IO_PENDING {
            *bytes = None;
            return map_system_error(os_error);
        }
        drop(bytes);
        self.write_waiting.set(true);
        core.watch_for_write();
        ERR_IO_PENDING
    }

    /// Close: a graceful shutdown of the send side, as Winsock needs one, then closesocket, which cancels a
    /// pending read or write; the core is detached and outlives the socket while a write is in flight.
    pub fn close(&self) {
        if let Some(stream) = self.stream.borrow_mut().take() {
            // Chrome disregards shutdown's result: a peer that already ended the connection refuses it.
            let _ = stream.shutdown(Shutdown::Write);
            drop(stream);
        }
        if let Some(core) = self.core.borrow_mut().take() {
            core.detach();
        }
        self.read_waiting.set(false);
        self.write_waiting.set(false);
    }

    /// A one-byte MSG_PEEK recv: its result and Winsock error.
    fn peek(&self, socket: SOCKET) -> (i32, i32) {
        let mut c = 0u8;
        // SAFETY: one writable byte.
        let rv = unsafe { recv(socket, &mut c, 1, MSG_PEEK) };
        (rv, wsa_last_error())
    }

    /// IsConnected: open, and the peer has not ended the stream; unread bytes, or a read waiting, still count as
    /// connected.
    pub fn is_connected(&self) -> bool {
        let Some(socket) = self.raw() else {
            return false;
        };
        if self.has_pending_read() {
            return true;
        }
        match self.peek(socket) {
            (0, _) => false,
            (SOCKET_ERROR, e) if e != WSAEWOULDBLOCK => false,
            _ => true,
        }
    }

    /// IsConnectedAndIdle: connected, with no unread byte; a read waiting counts as idle.
    pub fn is_connected_and_idle(&self) -> bool {
        let Some(socket) = self.raw() else {
            return false;
        };
        if self.has_pending_read() {
            return true;
        }
        match self.peek(socket) {
            (rv, _) if rv >= 0 => false,
            (_, e) => e == WSAEWOULDBLOCK,
        }
    }

    /// GetPeerAddress: the address the zone connected.
    pub fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        if self.raw().is_none() {
            return Err(ERR_SOCKET_NOT_CONNECTED);
        }
        Ok(self.peer.clone())
    }

    /// DidCompleteWrite: the write's result, and the owner told it.
    fn did_complete_write(&self, core: &Rc<Core>) {
        assert!(self.write_waiting.replace(false), "a write was pending");
        let socket = self.raw().expect("a socket with a pending write is open");
        let mut num_bytes = 0u32;
        let mut flags = 0u32;
        // SAFETY: the core's OVERLAPPED, whose write completed (its event was signaled).
        let ok = unsafe {
            WSAGetOverlappedResult(
                socket,
                core.write_overlapped.get(),
                &mut num_bytes,
                0,
                &mut flags,
            )
        };
        let os_error = wsa_last_error();
        // SAFETY: the write's live event.
        unsafe { WSAResetEvent(core.write_event() as WSAEVENT) };
        let asked = core
            .write_buffer
            .borrow_mut()
            .take()
            .expect("a completed write's bytes are kept")
            .len();
        let rv = if ok == 0 {
            map_system_error(os_error)
        } else if num_bytes as usize > asked {
            ERR_WINSOCK_UNEXPECTED_WRITTEN_BYTES
        } else {
            self.was_ever_used.set(true);
            NetError::try_from(num_bytes).expect("a write's count fits a net result")
        };
        debug_assert!(rv != ERR_IO_PENDING);
        let this = self.this.upgrade().expect("a signaled socket is held");
        (self.on_ready)(&this, Some(rv), false);
    }

    /// DidSignalRead: FD_READ or FD_CLOSE was signaled, and the owner reads again, whose recv reports what ended
    /// the stream. With no event recorded (a read consumed the data before the signal ran), the read event is
    /// watched again. An error of WSAEnumNetworkEvents itself is the next recv's too, so the owner reads again.
    fn did_signal_read(&self) {
        assert!(self.read_waiting.get(), "a read waits");
        let socket = self.raw().expect("a socket with a waiting read is open");
        let core = self.core();
        // SAFETY: a zeroed WSANETWORKEVENTS is valid output storage.
        let mut network_events: WSANETWORKEVENTS = unsafe { std::mem::zeroed() };
        // SAFETY: a socket this process owns, the core's live event and writable output.
        let rv =
            unsafe { WSAEnumNetworkEvents(socket, core.read_event.get(), &mut network_events) };
        if rv != SOCKET_ERROR && network_events.lNetworkEvents == 0 {
            core.watch_for_read();
            return;
        }
        if rv != SOCKET_ERROR {
            debug_assert!(
                network_events.lNetworkEvents & !((FD_READ | FD_CLOSE) as i32) == 0,
                "only FD_READ and FD_CLOSE are selected"
            );
        }
        self.read_waiting.set(false);
        let this = self.this.upgrade().expect("a signaled socket is held");
        (self.on_ready)(&this, None, true);
    }
}

impl Drop for TcpSocketWin {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// The readiness a socket's owner was told, in order: each write result and whether a read may go again.
    type Told = Rc<RefCell<Vec<(Option<NetError>, bool)>>>;

    /// A connected pair over loopback: the socket under test, with the readiness it was told, and the peer.
    fn pair(pump: &Rc<MessagePumpForIo>) -> (Rc<TcpSocketWin>, Told, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let client = TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
        let (peer, _) = listener.accept().expect("accept");
        let told = Rc::new(RefCell::new(Vec::new()));
        let t = told.clone();
        let socket = TcpSocketWin::new(
            client,
            pump,
            Box::new(move |_, write, read| t.borrow_mut().push((write, read))),
        )
        .expect("the socket is adopted");
        (socket, told, peer)
    }

    /// tcp_socket_unittest.cc's ReadIfReady shape: nothing held answers ERR_IO_PENDING, the peer's bytes signal
    /// the read event, and the next read takes them.
    #[test]
    fn read_if_ready_waits_then_reads() {
        let pump = MessagePumpForIo::new();
        let (socket, told, mut peer) = pair(&pump);
        let mut buf = [0u8; 16];
        assert_eq!(socket.read_if_ready(&mut buf), ERR_IO_PENDING);
        assert!(socket.is_connected(), "a waiting read counts as connected");
        peer.write_all(b"hello").expect("the peer writes");
        while told.borrow().is_empty() {
            assert!(pump.wait_for_io_completion(windows_sys::Win32::System::Threading::INFINITE));
        }
        assert_eq!(told.borrow()[0], (None, true));
        assert_eq!(socket.read_if_ready(&mut buf), 5);
        assert_eq!(&buf[..5], b"hello");
        assert!(socket.was_ever_used());
    }

    /// A write the kernel takes at once answers its count, and the peer reads it.
    #[test]
    fn write_completes_at_once() {
        let pump = MessagePumpForIo::new();
        let (socket, _told, mut peer) = pair(&pump);
        assert_eq!(socket.write(b"abc"), 3);
        let mut got = [0u8; 3];
        peer.read_exact(&mut got).expect("the peer reads");
        assert_eq!(&got, b"abc");
    }

    /// The peer's close: the waiting read is signaled (FD_CLOSE) and the next read answers 0, and the socket
    /// reads as not connected.
    #[test]
    fn peer_close_ends_the_stream() {
        let pump = MessagePumpForIo::new();
        let (socket, told, peer) = pair(&pump);
        let mut buf = [0u8; 4];
        assert_eq!(socket.read_if_ready(&mut buf), ERR_IO_PENDING);
        drop(peer);
        while told.borrow().is_empty() {
            assert!(pump.wait_for_io_completion(windows_sys::Win32::System::Threading::INFINITE));
        }
        assert_eq!(socket.read_if_ready(&mut buf), 0);
        assert!(!socket.is_connected());
        assert!(!socket.is_connected_and_idle());
    }

    /// An idle connection reads as connected and idle; one with unread bytes as connected and not idle.
    #[test]
    fn idle_and_not_idle() {
        let pump = MessagePumpForIo::new();
        let (socket, _told, mut peer) = pair(&pump);
        assert!(socket.is_connected_and_idle());
        peer.write_all(b"x").expect("the peer writes");
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(socket.is_connected());
        assert!(!socket.is_connected_and_idle());
    }

    /// Close: the socket reads as closed, and its reads and writes answer ERR_SOCKET_NOT_CONNECTED.
    #[test]
    fn close_ends_the_socket() {
        let pump = MessagePumpForIo::new();
        let (socket, _told, _peer) = pair(&pump);
        socket.close();
        assert!(!socket.is_connected());
        assert_eq!(
            socket.read_if_ready(&mut [0u8; 1]),
            ERR_SOCKET_NOT_CONNECTED
        );
        assert_eq!(socket.write(b"x"), ERR_SOCKET_NOT_CONNECTED);
        assert_eq!(
            socket.get_peer_address().err(),
            Some(ERR_SOCKET_NOT_CONNECTED)
        );
    }
}
