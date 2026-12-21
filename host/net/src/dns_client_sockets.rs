//! The DNS client's sockets on Linux: the zone opens each one, as Chrome's UDPClientSocket and TCPClientSocket do,
//! and hands it to the DNS socket process, which alone writes and reads it (docs/net-stack-design.md §4 step 12).
//! The zone keeps no copy, so no nameserver's bytes reach it but as the process's answers.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, TcpStream, UdpSocket};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::rc::{Rc, Weak};
use std::sync::{Arc, mpsc};

use apiclient_net_stack::base::completion_once_callback::CompletionOnceCallback;
use apiclient_net_stack::base::io_buffer::IoBuffer;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::message_loop::watchable_io_message_pump_posix::{
    FdWatcher, WATCH_WRITE,
};
use apiclient_net_stack::base::message_loop::{FdWatchController, MessagePumpForIo, WorkScheduler};
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::net_errors_posix::{map_connect_error, map_io_error};
use apiclient_net_stack::base::rand_util::rand_int_inclusive;
use apiclient_net_stack::socket::client_socket_factory::ClientSocketFactory;
use apiclient_net_stack::socket::datagram_client_socket::{BindType, DatagramClientSocket};
use apiclient_net_stack::socket::transport_client_socket::TransportClientSocket;
use apiclient_sandbox::frame::FrameReader;
use apiclient_sandbox::socket::HandOff;
use apiclient_sandbox::{
    Channel, END_GRACE, Exit, Refused, Role, Sandboxed, Spec, ended_record, process_record,
};

use crate::dns_socket_protocol::{FromProcess, LEN_BYTES, MAX_PAYLOAD, SocketKind, ToProcess};

/// UDPSocketPosix's kBindRetries, kPortStart and kPortEnd.
const BIND_RETRIES: usize = 10;
const PORT_START: i32 = 1024;
const PORT_END: i32 = 65535;
/// OwnedUDPSocketCount::kMaxUdpSockets: a socket past it fails to open, which a DnsUdpTracker reads as low entropy.
const MAX_UDP_SOCKETS: usize = 6000;
/// TCPSocketPosix::SetDefaultOptionsForClient's kTCPKeepAliveSeconds.
const TCP_KEEP_ALIVE_SECONDS: libc::c_int = 45;

/// An operation out on a socket: what its answer fills, and whom it runs.
#[derive(Default)]
struct Pending {
    read: Option<(IoBuffer, CompletionOnceCallback)>,
    write: Option<(usize, CompletionOnceCallback)>,
}

/// The DNS socket process and the sockets handed to it. It is made on the loop that runs `pump`, whose every turn
/// calls `take_answers`.
pub struct DnsClientSockets {
    this: Weak<DnsClientSockets>,
    pump: Rc<MessagePumpForIo>,
    child: RefCell<Option<Sandboxed>>,
    chan: Arc<Channel>,
    /// The process's messages, then why there are no more.
    answers: mpsc::Receiver<Result<FromProcess, String>>,
    pending: RefCell<BTreeMap<u64, Pending>>,
    next_id: Cell<u64>,
    udp_sockets: Cell<usize>,
    /// Why the process answers nothing more, once it ended or broke the protocol.
    broken: RefCell<Option<String>>,
    /// The sandbox's process ids, read once the process has answered.
    pids: RefCell<Option<Vec<u32>>>,
}

impl DnsClientSockets {
    /// Starts the DNS socket process, the network process's `binary` in its other mode.
    pub fn spawn(pump: &Rc<MessagePumpForIo>, binary: &Path) -> Result<Rc<Self>, Refused> {
        let (chan, child_end) = apiclient_sandbox::channel();
        let child = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: binary,
            args: &[binary.as_os_str(), "--type=dns-sockets".as_ref()],
            env: &[],
            read: &[],
            channel: child_end,
        })?;
        let chan = Arc::new(chan);
        let (to_loop, answers) = mpsc::channel();
        let (reading, waker) = (chan.clone(), pump.work_scheduler());
        std::thread::Builder::new()
            .name("DnsSocketAnswers".to_owned())
            .spawn(move || read_answers(&reading, &to_loop, &waker))
            .expect("the OS starts a thread");
        Ok(Rc::new_cyclic(|this| Self {
            this: this.clone(),
            pump: pump.clone(),
            child: RefCell::new(Some(child)),
            chan,
            answers,
            pending: RefCell::default(),
            next_id: Cell::new(1),
            udp_sockets: Cell::new(0),
            broken: RefCell::new(None),
            pids: RefCell::new(None),
        }))
    }

    /// Runs the callbacks of every answer that arrived. A process that ended or broke the protocol answers what is
    /// out with ERR_FAILED, and is ended.
    pub fn take_answers(&self) {
        while let Ok(answer) = self.answers.try_recv() {
            match answer {
                Ok(m) => {
                    self.record_process();
                    if let Err(why) = self.complete(m) {
                        self.break_with(why);
                    }
                }
                Err(why) => self.break_with(why),
            }
        }
    }

    /// The run record's `@PROCESS` line, once the process has answered and its pid is its sandbox's.
    fn record_process(&self) {
        if self.pids.borrow().is_some() {
            return;
        }
        let Some(pids) = self.child.borrow().as_ref().map(Sandboxed::pids) else {
            return;
        };
        apiclient_check::emit(&process_record(Role::Network, &pids));
        self.pids.replace(Some(pids));
    }

    /// Ends the process, whose sockets are all closed, and answers how it ended.
    pub fn finish(&self) -> Option<Exit> {
        assert!(
            self.pending.borrow().is_empty(),
            "the DNS socket process was ended with sockets open"
        );
        self.end_process()
    }

    /// Ends the process by its sandbox, which closes its end of the channel and so ends the reader's thread.
    fn end_process(&self) -> Option<Exit> {
        let child = self.child.take()?;
        self.broken
            .borrow_mut()
            .get_or_insert_with(|| "the zone ended it".to_owned());
        // The channel stays open here, held by the reader too, so the process is ended rather than waited for.
        self.chan.shut_down();
        let exit = child.end(END_GRACE);
        if let Some(pids) = self.pids.take() {
            apiclient_check::emit(&ended_record(Role::Network, &pids, exit));
        }
        Some(exit)
    }

    /// The OS process ids of the process's sandbox (`Sandboxed::pids`); empty once it was ended.
    pub fn pids(&self) -> Vec<u32> {
        let child = self.child.borrow();
        child.as_ref().map(Sandboxed::pids).unwrap_or_default()
    }

    /// Why the process answers nothing more, if it does not.
    pub fn broken(&self) -> Option<String> {
        self.broken.borrow().clone()
    }

    fn break_with(&self, why: String) {
        if self.broken.borrow().is_some() {
            return;
        }
        eprintln!("the DNS socket process is of no more use: {why}");
        self.broken.replace(Some(why));
        self.end_process();
        // A callback may close its socket or open another, so the operations are taken first.
        let out: Vec<Pending> = self
            .pending
            .borrow_mut()
            .values_mut()
            .map(std::mem::take)
            .collect();
        for pending in out {
            if let Some((_, callback)) = pending.write {
                callback(ERR_FAILED);
            }
            if let Some((_, callback)) = pending.read {
                callback(ERR_FAILED);
            }
        }
    }

    /// Completes the operation `m` answers. An answer for a socket this side closed crossed its Close; one for an
    /// operation not out, or over its size, is a broken process.
    fn complete(&self, m: FromProcess) -> Result<(), String> {
        let id = match &m {
            FromProcess::Wrote { id, .. } | FromProcess::DidRead { id, .. } => *id,
        };
        if id >= self.next_id.get() {
            return Err(format!("it answers socket {id}, which was never opened"));
        }
        let mut pending = self.pending.borrow_mut();
        let Some(socket) = pending.get_mut(&id) else {
            return Ok(());
        };
        match m {
            FromProcess::Wrote { rv, .. } => {
                let (size, callback) = socket
                    .write
                    .take()
                    .ok_or_else(|| format!("it answers a write socket {id} did not make"))?;
                drop(pending);
                if rv == ERR_IO_PENDING || usize::try_from(rv).is_ok_and(|n| n > size) {
                    return Err(format!("it wrote {rv} of {size} bytes"));
                }
                callback(rv);
            }
            FromProcess::DidRead { result, .. } => {
                let (buf, callback) = socket
                    .read
                    .take()
                    .ok_or_else(|| format!("it answers a read socket {id} did not make"))?;
                drop(pending);
                let rv = match result {
                    Ok(bytes) if bytes.len() <= buf.size() => {
                        buf.span_mut()[..bytes.len()].copy_from_slice(&bytes);
                        NetError::try_from(bytes.len()).expect("at most MAX_READ")
                    }
                    Ok(bytes) => {
                        return Err(format!("it read {} into {}", bytes.len(), buf.size()));
                    }
                    Err(ERR_IO_PENDING) => return Err("it answers a read as pending".to_owned()),
                    Err(error) => error,
                };
                callback(rv);
            }
        }
        Ok(())
    }

    /// Hands `h`'s socket to the process, answering its id.
    fn open(&self, kind: SocketKind, h: HandOff) -> Result<u64, NetError> {
        let id = self.next_id.get();
        let handed = h.bytes.clone();
        let frame = ToProcess::Open { id, kind, handed }.encode();
        self.written(self.chan.write_handing(frame, h))?;
        self.next_id.set(id + 1);
        self.pending.borrow_mut().insert(id, Pending::default());
        Ok(id)
    }

    fn send(&self, m: &ToProcess) -> Result<(), NetError> {
        use std::io::Write;
        self.written((&*self.chan).write_all(&m.encode()))
    }

    /// A write that found the process ended is ERR_FAILED; its reader states why.
    fn written(&self, r: std::io::Result<()>) -> Result<(), NetError> {
        if self.broken.borrow().is_some() {
            return Err(ERR_FAILED);
        }
        r.map_err(|_| ERR_FAILED)
    }

    /// The process's id, which a hand-off names on an OS that duplicates into it.
    fn program_pid(&self) -> Result<u32, NetError> {
        let child = self.child.borrow();
        let pids = child.as_ref().ok_or(ERR_FAILED)?.pids();
        pids.last().copied().ok_or(ERR_FAILED)
    }

    fn write(&self, id: u64, bytes: &[u8], callback: CompletionOnceCallback) -> NetError {
        let m = ToProcess::Write {
            id,
            bytes: bytes.to_vec(),
        };
        if let Err(error) = self.send(&m) {
            return error;
        }
        let mut pending = self.pending.borrow_mut();
        let socket = pending.get_mut(&id).expect("an open socket is written");
        let old = socket.write.replace((bytes.len(), callback));
        assert!(old.is_none(), "one write is out on a socket");
        ERR_IO_PENDING
    }

    fn read(&self, id: u64, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        let size = u32::try_from(buf.size()).expect("a DNS message's buffer");
        if let Err(error) = self.send(&ToProcess::Read { id, size }) {
            return error;
        }
        let mut pending = self.pending.borrow_mut();
        let socket = pending.get_mut(&id).expect("an open socket is read");
        let old = socket.read.replace((buf.clone(), callback));
        assert!(old.is_none(), "one read is out on a socket");
        ERR_IO_PENDING
    }

    fn close(&self, id: u64) {
        self.pending.borrow_mut().remove(&id);
        // A process that ended has closed it.
        let _ = self.send(&ToProcess::Close { id });
    }
}

impl Drop for DnsClientSockets {
    fn drop(&mut self) {
        self.end_process();
    }
}

impl ClientSocketFactory for DnsClientSockets {
    fn create_datagram_client_socket(&self, bind_type: BindType) -> Rc<dyn DatagramClientSocket> {
        assert_eq!(
            bind_type,
            BindType::RandomBind,
            "the DNS client binds its sockets to random ports"
        );
        Rc::new(ZoneDatagramSocket {
            sockets: self.this.upgrade().expect("the factory is held"),
            id: Cell::new(None),
            counted: Cell::new(false),
            local_address: RefCell::new(None),
        })
    }

    fn create_transport_client_socket(
        &self,
        addresses: &[IpEndPoint],
    ) -> Rc<dyn TransportClientSocket> {
        let [address] = addresses else {
            panic!("a DNS attempt's socket has one address, not {addresses:?}")
        };
        Rc::new_cyclic(|this| ZoneStreamSocket {
            this: this.clone(),
            sockets: self.this.upgrade().expect("the factory is held"),
            address: address.clone(),
            id: Cell::new(None),
            connect_watcher: FdWatchController::new(),
            connecting: RefCell::new(None),
        })
    }
}

/// The reader's thread: each of the process's messages to the loop, then why there are no more.
fn read_answers(
    chan: &Channel,
    to_loop: &mpsc::Sender<Result<FromProcess, String>>,
    waker: &WorkScheduler,
) {
    let mut frames = FrameReader::new(chan, LEN_BYTES, MAX_PAYLOAD as u64);
    loop {
        let answer = match frames.read_frame() {
            Ok(Some(Ok(payload))) => FromProcess::decode(&payload).map_err(|e| e.0),
            Ok(Some(Err(e))) => Err(e.0),
            Ok(None) => Err("it closed its channel".to_owned()),
            Err(e) => Err(format!("its channel failed: {e}")),
        };
        let last = answer.is_err();
        // The loop is gone once the factory is dropped.
        if to_loop.send(answer).is_err() || last {
            waker.schedule_work();
            return;
        }
        waker.schedule_work();
    }
}

/// IPEndPoint::ToSockAddr.
fn to_socket_addr(endpoint: &IpEndPoint) -> SocketAddr {
    let bytes = endpoint.address().bytes();
    if let Ok(v4) = <[u8; 4]>::try_from(bytes) {
        return SocketAddr::new(Ipv4Addr::from(v4).into(), endpoint.port());
    }
    let v6 = <[u8; 16]>::try_from(bytes).expect("a nameserver's address is IPv4 or IPv6");
    SocketAddrV6::new(
        Ipv6Addr::from(v6),
        endpoint.port(),
        0,
        endpoint.scope_id().unwrap_or(0),
    )
    .into()
}

/// IPEndPoint::FromSockAddr.
fn from_socket_addr(at: &SocketAddr) -> IpEndPoint {
    match at {
        SocketAddr::V4(at) => IpEndPoint::new(IpAddress::from_bytes(&at.ip().octets()), at.port()),
        SocketAddr::V6(at) => {
            IpEndPoint::from_sockaddr_in6(at.ip().octets(), at.port(), at.scope_id())
        }
    }
}

/// UDPSocketPosix::RandomBind: up to BIND_RETRIES random ports of any interface in `peer`'s family, then the OS's.
fn random_bind(peer: &SocketAddr) -> std::io::Result<UdpSocket> {
    let any: IpAddr = match peer {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    for _ in 0..BIND_RETRIES {
        let port = u16::try_from(rand_int_inclusive(PORT_START, PORT_END)).expect("a port");
        match UdpSocket::bind((any, port)) {
            Err(e) if e.raw_os_error() == Some(libc::EADDRINUSE) => {}
            bound => return bound,
        }
    }
    UdpSocket::bind((any, 0))
}

/// UDPClientSocket over a socket the process reads and writes. IsPortAllowedForIpEndpoint restricts no port:
/// kRestrictAbusePortsOnLocalhost's list is empty outside a field trial.
struct ZoneDatagramSocket {
    sockets: Rc<DnsClientSockets>,
    id: Cell<Option<u64>>,
    /// It holds one of the MAX_UDP_SOCKETS.
    counted: Cell<bool>,
    local_address: RefCell<Option<IpEndPoint>>,
}

impl ZoneDatagramSocket {
    fn open(&self, address: &IpEndPoint) -> Result<(), NetError> {
        let count = self.sockets.udp_sockets.get();
        if count >= MAX_UDP_SOCKETS {
            return Err(ERR_INSUFFICIENT_RESOURCES);
        }
        self.sockets.udp_sockets.set(count + 1);
        self.counted.set(true);
        let peer = to_socket_addr(address);
        let socket = random_bind(&peer).map_err(|e| map_io_error(&e))?;
        socket.connect(peer).map_err(|e| map_io_error(&e))?;
        let local = socket.local_addr().map_err(|e| map_io_error(&e))?;
        let pid = self.sockets.program_pid()?;
        let h = HandOff::new_datagram(socket, pid).map_err(|e| map_io_error(&e))?;
        self.id
            .set(Some(self.sockets.open(SocketKind::Datagram, h)?));
        self.local_address.replace(Some(from_socket_addr(&local)));
        Ok(())
    }
}

impl DatagramClientSocket for ZoneDatagramSocket {
    /// UDPClientSocket::ConnectAsync, which completes in the call.
    fn connect_async(&self, address: &IpEndPoint, _callback: CompletionOnceCallback) -> NetError {
        assert!(!self.counted.get(), "a datagram socket connects once");
        self.open(address).err().unwrap_or(OK)
    }

    fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        let id = self.id.get().expect("a connected socket is read");
        self.sockets.read(id, buf, callback)
    }

    fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError {
        let id = self.id.get().expect("a connected socket is written");
        self.sockets.write(id, buf, callback)
    }

    fn get_local_address(&self) -> Result<IpEndPoint, NetError> {
        self.local_address
            .borrow()
            .clone()
            .ok_or(ERR_SOCKET_NOT_CONNECTED)
    }
}

impl Drop for ZoneDatagramSocket {
    fn drop(&mut self) {
        if let Some(id) = self.id.get() {
            self.sockets.close(id);
        }
        if self.counted.get() {
            let count = self.sockets.udp_sockets.get();
            self.sockets.udp_sockets.set(count - 1);
        }
    }
}

/// TCPClientSocket: connected here, without blocking, and read and written by the process.
struct ZoneStreamSocket {
    this: Weak<ZoneStreamSocket>,
    sockets: Rc<DnsClientSockets>,
    address: IpEndPoint,
    id: Cell<Option<u64>>,
    /// Declared before `connecting`, so a dropped socket stops its watch before its descriptor closes.
    connect_watcher: FdWatchController,
    connecting: RefCell<Option<(OwnedFd, CompletionOnceCallback)>>,
}

/// setsockopt(2) of an int. A socket keeps working without the option, so Chrome does not read the failure.
fn set_option(fd: &OwnedFd, level: libc::c_int, name: libc::c_int, value: libc::c_int) {
    // SAFETY: a live socket and an int option.
    unsafe {
        libc::setsockopt(
            fd.as_raw_fd(),
            level,
            name,
            (&raw const value).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        );
    }
}

/// SocketPosix's Open and TCPSocketPosix's SetDefaultOptionsForClient, then connect(2) started: the socket, and
/// whether the connection is made already.
fn start_connect(peer: &SocketAddr) -> Result<(OwnedFd, bool), std::io::Error> {
    let family = match peer {
        SocketAddr::V4(_) => libc::AF_INET,
        SocketAddr::V6(_) => libc::AF_INET6,
    };
    let kind = libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC;
    // SAFETY: integer arguments only.
    let fd = unsafe { libc::socket(family, kind, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: a new descriptor nothing else owns.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    set_option(&fd, libc::SOL_TCP, libc::TCP_NODELAY, 1);
    set_option(&fd, libc::SOL_SOCKET, libc::SO_KEEPALIVE, 1);
    set_option(
        &fd,
        libc::SOL_TCP,
        libc::TCP_KEEPIDLE,
        TCP_KEEP_ALIVE_SECONDS,
    );
    set_option(
        &fd,
        libc::SOL_TCP,
        libc::TCP_KEEPINTVL,
        TCP_KEEP_ALIVE_SECONDS,
    );
    let rc = match peer {
        SocketAddr::V4(at) => {
            let address = libc::sockaddr_in {
                sin_family: libc::AF_INET as libc::sa_family_t,
                sin_port: at.port().to_be(),
                sin_addr: libc::in_addr {
                    s_addr: u32::from_ne_bytes(at.ip().octets()),
                },
                sin_zero: [0; 8],
            };
            connect(&fd, &address)
        }
        SocketAddr::V6(at) => {
            let address = libc::sockaddr_in6 {
                sin6_family: libc::AF_INET6 as libc::sa_family_t,
                sin6_port: at.port().to_be(),
                sin6_flowinfo: 0,
                sin6_addr: libc::in6_addr {
                    s6_addr: at.ip().octets(),
                },
                sin6_scope_id: at.scope_id(),
            };
            connect(&fd, &address)
        }
    };
    match rc {
        Ok(()) => Ok((fd, true)),
        Err(e) if e.raw_os_error() == Some(libc::EINPROGRESS) => Ok((fd, false)),
        Err(e) => Err(e),
    }
}

/// connect(2) to `address`, a sockaddr_in or sockaddr_in6.
fn connect<A>(fd: &OwnedFd, address: &A) -> std::io::Result<()> {
    loop {
        // SAFETY: a live socket and a live sockaddr of the size stated.
        let rc = unsafe {
            libc::connect(
                fd.as_raw_fd(),
                (&raw const *address).cast(),
                size_of::<A>() as libc::socklen_t,
            )
        };
        if rc == 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// MapConnectError of an I/O error.
fn connect_error(e: &std::io::Error) -> NetError {
    e.raw_os_error()
        .map_or(ERR_CONNECTION_FAILED, map_connect_error)
}

impl ZoneStreamSocket {
    /// Hands the connected stream to the process.
    fn hand_over(&self, stream: TcpStream) -> NetError {
        let opened = self.sockets.program_pid().and_then(|pid| {
            let h = HandOff::new(stream, pid).map_err(|e| map_io_error(&e))?;
            self.sockets.open(SocketKind::Stream, h)
        });
        match opened {
            Ok(id) => {
                self.id.set(Some(id));
                OK
            }
            Err(error) => error,
        }
    }
}

impl TransportClientSocket for ZoneStreamSocket {
    fn connect(&self, callback: CompletionOnceCallback) -> NetError {
        assert!(self.id.get().is_none() && self.connecting.borrow().is_none());
        match start_connect(&to_socket_addr(&self.address)) {
            Err(e) => connect_error(&e),
            Ok((fd, true)) => self.hand_over(fd.into()),
            Ok((fd, false)) => {
                let watcher: Weak<dyn FdWatcher> = self.this.clone() as _;
                assert!(self.sockets.pump.watch_file_descriptor(
                    fd.as_raw_fd(),
                    true,
                    WATCH_WRITE,
                    &self.connect_watcher,
                    watcher
                ));
                self.connecting.replace(Some((fd, callback)));
                ERR_IO_PENDING
            }
        }
    }

    fn read(&self, buf: &IoBuffer, callback: CompletionOnceCallback) -> NetError {
        let id = self.id.get().expect("a connected socket is read");
        self.sockets.read(id, buf, callback)
    }

    fn write(&self, buf: &[u8], callback: CompletionOnceCallback) -> NetError {
        let id = self.id.get().expect("a connected socket is written");
        self.sockets.write(id, buf, callback)
    }
}

impl FdWatcher for ZoneStreamSocket {
    fn on_file_can_read_without_blocking(&self, _fd: RawFd) {
        unreachable!("a connecting socket is watched for writes");
    }

    /// SocketPosix::DoConnect's completion: SO_ERROR is the connection's result.
    fn on_file_can_write_without_blocking(&self, _fd: RawFd) {
        self.connect_watcher.stop_watching_file_descriptor();
        let (fd, callback) = self.connecting.take().expect("the watch is a connection's");
        let stream = TcpStream::from(fd);
        let rv = match stream.take_error() {
            Ok(None) => self.hand_over(stream),
            Ok(Some(e)) | Err(e) => connect_error(&e),
        };
        callback(rv);
    }
}

impl Drop for ZoneStreamSocket {
    fn drop(&mut self) {
        if let Some(id) = self.id.get() {
            self.sockets.close(id);
        }
    }
}
