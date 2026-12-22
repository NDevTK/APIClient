//! net/socket/udp_socket_posix.cc at 159.0.8154.112, the Read and Write halves over a socket the zone opened, bound,
//! connected and handed over: a non-blocking datagram socket whose Read and Write answer ERR_IO_PENDING where the
//! kernel would block, and complete through the loop's MessagePumpForIo.

use std::cell::RefCell;
use std::io::ErrorKind;
use std::net::UdpSocket;
use std::os::fd::{AsRawFd, RawFd};
use std::rc::{Rc, Weak};

use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::message_loop::watchable_io_message_pump_posix::{
    FdWatcher, WATCH_READ, WATCH_WRITE,
};
use crate::base::message_loop::{FdWatchController, MessagePumpForIo};
use crate::base::net_errors::*;
use crate::base::net_errors_posix::map_io_error;

/// UDPSocketPosix. Dropping it closes the socket and drops a pending callback.
pub struct UdpSocketPosix {
    this: Weak<UdpSocketPosix>,
    pump: Rc<MessagePumpForIo>,
    /// Declared before the socket, so a dropped socket stops its watches before its descriptor closes.
    read_socket_watcher: FdWatchController,
    write_socket_watcher: FdWatchController,
    socket: UdpSocket,
    pending_read: RefCell<Option<(IoBuffer, CompletionOnceCallback)>>,
    pending_write: RefCell<Option<(Vec<u8>, CompletionOnceCallback)>>,
}

impl UdpSocketPosix {
    /// The connected `socket`, which the sandbox's hand-off made non-blocking, watched on `pump`.
    pub fn new(socket: UdpSocket, pump: &Rc<MessagePumpForIo>) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            pump: pump.clone(),
            read_socket_watcher: FdWatchController::new(),
            write_socket_watcher: FdWatchController::new(),
            socket,
            pending_read: RefCell::new(None),
            pending_write: RefCell::new(None),
        })
    }

    /// Read: one datagram into `buf`, answering its size, or ERR_MSG_TOO_BIG for one longer than `buf`.
    pub fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        assert!(self.pending_read.borrow().is_none(), "one read is pending");
        assert!(buf.size() > 0);
        let rv = self.internal_recv(buf);
        if rv == ERR_IO_PENDING {
            self.pending_read.replace(Some((buf.clone(), callback)));
            self.watch(WATCH_READ, &self.read_socket_watcher);
        }
        rv
    }

    /// Write: `buf` as one datagram, answering the bytes sent.
    pub fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError {
        assert!(
            self.pending_write.borrow().is_none(),
            "one write is pending"
        );
        assert!(!buf.is_empty());
        let rv = self.internal_send(buf);
        if rv == ERR_IO_PENDING {
            self.pending_write.replace(Some((buf.to_vec(), callback)));
            self.watch(WATCH_WRITE, &self.write_socket_watcher);
        }
        rv
    }

    fn watch(&self, mode: i32, controller: &FdWatchController) {
        let watcher: Weak<dyn FdWatcher> = self.this.clone() as _;
        assert!(self.pump.watch_file_descriptor(
            self.socket.as_raw_fd(),
            true,
            mode,
            controller,
            watcher
        ));
    }

    /// InternalRecvFromNonConnectedSocket. One octet of room past `buf` stands for recvmsg(2)'s MSG_TRUNC: a
    /// datagram that reaches it is longer than `buf`.
    fn internal_recv(&self, buf: &IoBuffer) -> NetError {
        let mut bytes = vec![0; buf.size() + 1];
        loop {
            return match self.socket.recv(&mut bytes) {
                Ok(n) if n > buf.size() => ERR_MSG_TOO_BIG,
                Ok(n) => {
                    buf.span_mut()[..n].copy_from_slice(&bytes[..n]);
                    NetError::try_from(n).expect("a datagram's size fits a net result")
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => map_io_error(&e),
            };
        }
    }

    /// InternalSendTo with no address: the connected peer.
    fn internal_send(&self, buf: &[u8]) -> NetError {
        loop {
            return match self.socket.send(buf) {
                Ok(n) => NetError::try_from(n).expect("a datagram's size fits a net result"),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => map_io_error(&e),
            };
        }
    }
}

impl FdWatcher for UdpSocketPosix {
    fn on_file_can_read_without_blocking(&self, _fd: RawFd) {
        let (buf, callback) = self.pending_read.take().expect("a read is watched");
        let rv = self.internal_recv(&buf);
        if rv == ERR_IO_PENDING {
            self.pending_read.replace(Some((buf, callback)));
            return;
        }
        self.read_socket_watcher.stop_watching_file_descriptor();
        callback(rv);
    }

    fn on_file_can_write_without_blocking(&self, _fd: RawFd) {
        let (buf, callback) = self.pending_write.take().expect("a write is watched");
        let rv = self.internal_send(&buf);
        if rv == ERR_IO_PENDING {
            self.pending_write.replace(Some((buf, callback)));
            return;
        }
        self.write_socket_watcher.stop_watching_file_descriptor();
        callback(rv);
    }
}

#[cfg(test)]
mod tests {
    //! What net/socket/udp_socket_unittest.cc's ClientReadLimit and connected-socket cases check of these halves,
    //! over loopback sockets this test opens as the zone does.
    use std::cell::Cell;
    use std::time::Duration;

    use super::*;
    use crate::base::message_loop::message_pump::{DelayedRunTime, Delegate, NextWorkInfo};

    /// Runs the pump until `done` holds, failing after 10 seconds.
    struct Until<'a> {
        pump: &'a MessagePumpForIo,
        done: &'a dyn Fn() -> bool,
        end: std::time::Instant,
    }

    impl Delegate for Until<'_> {
        fn do_work(&self) -> NextWorkInfo {
            let recent_now = std::time::Instant::now();
            assert!(recent_now < self.end, "the awaited completion never came");
            if (self.done)() {
                self.pump.quit();
            }
            NextWorkInfo {
                delayed_run_time: DelayedRunTime::At(self.end),
                recent_now,
            }
        }
        fn do_idle_work(&self) {}
    }

    fn run_until(pump: &MessagePumpForIo, done: &dyn Fn() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        pump.run(&Until { pump, done, end });
    }

    /// A server, and a socket connected to it over a pump.
    fn connected() -> (UdpSocket, Rc<MessagePumpForIo>, Rc<UdpSocketPosix>) {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client.connect(server.local_addr().unwrap()).unwrap();
        server.connect(client.local_addr().unwrap()).unwrap();
        client.set_nonblocking(true).unwrap();
        let pump = MessagePumpForIo::new();
        let socket = UdpSocketPosix::new(client, &pump);
        (server, pump, socket)
    }

    fn no_callback() -> CompletionOnceCallback {
        Box::new(|rv| panic!("completed with {rv}"))
    }

    /// A callback and where it puts its result.
    fn result() -> (Rc<Cell<Option<NetError>>>, CompletionOnceCallback) {
        let slot = Rc::new(Cell::new(None));
        let set = slot.clone();
        (slot, Box::new(move |rv| set.set(Some(rv))))
    }

    #[test]
    fn a_pending_read_completes_with_the_datagram() {
        let (server, pump, socket) = connected();
        assert_eq!(socket.write(b"hello", no_callback()), 5);
        let mut query = [0; 16];
        let n = server.recv(&mut query).unwrap();
        assert_eq!(&query[..n], b"hello");

        let buf = IoBuffer::new(8);
        let (rv, callback) = result();
        assert_eq!(socket.read(&buf, callback), ERR_IO_PENDING);
        server.send(b"reply").unwrap();
        run_until(&pump, &|| rv.get().is_some());
        assert_eq!(rv.get(), Some(5));
        assert_eq!(&buf.span()[..5], b"reply");
    }

    /// A datagram of the buffer's size fits, and one octet more is too big, with the next datagram unharmed.
    #[test]
    fn a_datagram_longer_than_the_buffer_is_too_big() {
        let (server, pump, socket) = connected();
        for (sent, expected) in [(8, 8), (9, ERR_MSG_TOO_BIG), (0, 0), (3, 3)] {
            server.send(&vec![7; sent]).unwrap();
            let (rv, callback) = result();
            let now = socket.read(&IoBuffer::new(8), callback);
            if now == ERR_IO_PENDING {
                run_until(&pump, &|| rv.get().is_some());
            }
            let got = rv.get().unwrap_or(now);
            assert_eq!(got, expected, "{sent} octets into 8");
        }
    }

    /// The peer's port closed: the ICMP error is the read's.
    #[test]
    fn a_closed_port_refuses_the_read() {
        let (server, pump, socket) = connected();
        drop(server);
        assert_eq!(socket.write(b"hello", no_callback()), 5);
        let (rv, callback) = result();
        let now = socket.read(&IoBuffer::new(8), callback);
        if now == ERR_IO_PENDING {
            run_until(&pump, &|| rv.get().is_some());
        }
        assert_eq!(rv.get().unwrap_or(now), ERR_CONNECTION_REFUSED);
    }
}
