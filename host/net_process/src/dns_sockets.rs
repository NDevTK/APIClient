//! The DNS socket process (`--type=dns-sockets`): it writes the zone's queries to the nameservers and reads their
//! replies, over sockets the zone opened, bound and connected, and parses none of it. It is a process of its own
//! because the network process parses every server's bytes: one that also answered the lookups which decide where
//! its connections go could name any peer (docs/net-stack-design.md §4 step 12).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use apiclient_net::dns_socket_protocol::{
    FromProcess, LEN_BYTES, MAX_PAYLOAD, SocketKind, ToProcess,
};
use apiclient_net_stack::base::io_buffer::IoBuffer;
use apiclient_net_stack::base::message_loop::message_pump::{
    DelayedRunTime, Delegate, NextWorkInfo,
};
use apiclient_net_stack::base::message_loop::{MessagePumpForIo, WorkScheduler};
use apiclient_net_stack::base::net_errors::{ERR_IO_PENDING, NetError};
use apiclient_net_stack::socket::tcp_socket_posix::TcpSocketPosix;
use apiclient_net_stack::socket::udp_socket_posix::UdpSocketPosix;
use apiclient_sandbox::frame::FrameReader;
use apiclient_sandbox::socket::Inbox;
use apiclient_sandbox::{Channel, Locked};

use crate::Receiving;

/// A message as the channel's reader hands it over, an Open with its socket.
enum Message {
    Datagram(u64, std::net::UdpSocket),
    Stream(u64, std::net::TcpStream),
    Zone(ToProcess),
    /// The zone closed its end.
    End,
}

/// A stream socket and the Read out on it.
struct Stream {
    socket: Rc<TcpSocketPosix>,
    reading: Cell<Option<usize>>,
}

enum Socket {
    Datagram(Rc<UdpSocketPosix>),
    Stream(Stream),
    /// A stream whose connection ended before it arrived: the error every use of it answers.
    Gone(NetError),
}

/// Runs the process from its lockdown to the channel's end.
pub fn run(mut locked: Locked) {
    let chan = Arc::new(locked.channel());
    // Made before the seal, as main's are.
    let pump = MessagePumpForIo::new();
    let scheduler = pump.work_scheduler();
    let (to_loop, messages) = mpsc::channel();
    std::thread::scope(|s| {
        let (started, running) = mpsc::channel::<()>();
        s.spawn(|| read_channel(&chan, &to_loop, &scheduler, started));
        running.recv().expect("the channel's reader started");
        let _sealed = locked.seal();
        let relay = Rc::new(Relay {
            chan: chan.clone(),
            pump: pump.clone(),
            messages,
            sockets: RefCell::default(),
        });
        pump.run(&RelayLoop(relay));
    });
}

/// The channel's reader: each message with the socket its frame brought. The zone is the trusted side, so a message
/// that does not decode is fatal.
fn read_channel(
    chan: &Channel,
    to_loop: &mpsc::Sender<Message>,
    waker: &WorkScheduler,
    started: mpsc::Sender<()>,
) {
    started
        .send(())
        .expect("the main thread waits for the reader");
    let inbox = Rc::new(RefCell::new(Inbox::default()));
    let receiving = Receiving {
        chan,
        inbox: inbox.clone(),
    };
    let mut frames = FrameReader::new(receiving, LEN_BYTES, MAX_PAYLOAD as u64);
    while let Some(payload) = frames.read_frame().expect("the zone's channel is readable") {
        let payload = payload.unwrap_or_else(|e| panic!("the zone sent a bad frame: {}", e.0));
        let message = match ToProcess::decode(&payload)
            .unwrap_or_else(|e| panic!("the zone sent a malformed message: {}", e.0))
        {
            ToProcess::Open {
                id,
                kind: SocketKind::Datagram,
                handed,
            } => Message::Datagram(id, inbox.borrow_mut().take_datagram(&handed)),
            ToProcess::Open {
                id,
                kind: SocketKind::Stream,
                handed,
            } => Message::Stream(id, inbox.borrow_mut().take(&handed)),
            m => Message::Zone(m),
        };
        to_loop
            .send(message)
            .expect("the loop takes messages until the channel ends");
        waker.schedule_work();
    }
    to_loop
        .send(Message::End)
        .expect("the loop takes the channel's end");
    waker.schedule_work();
}

/// The sockets, and the zone they are for.
struct Relay {
    chan: Arc<Channel>,
    pump: Rc<MessagePumpForIo>,
    messages: mpsc::Receiver<Message>,
    sockets: RefCell<BTreeMap<u64, Rc<Socket>>>,
}

impl Relay {
    /// Writes `m`; a zone that ended closed the channel, which ends the loop through its reader.
    fn answer(&self, m: &FromProcess) {
        let mut w = &*self.chan;
        match w.write_all(&m.encode()).and_then(|()| w.flush()) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
            Err(e) => panic!("the zone's channel is writable: {e:?}"),
        }
    }

    fn open(&self, id: u64, socket: Socket) {
        let old = self.sockets.borrow_mut().insert(id, Rc::new(socket));
        assert!(old.is_none(), "the zone opened socket {id} twice");
    }

    fn socket(&self, id: u64) -> Rc<Socket> {
        self.sockets
            .borrow()
            .get(&id)
            .unwrap_or_else(|| panic!("the zone names socket {id}, which is not open"))
            .clone()
    }

    fn wrote(&self, id: u64, rv: NetError) {
        self.answer(&FromProcess::Wrote { id, rv });
    }

    /// Answers a Read with `rv`, whose octets are at the front of `buf`.
    fn did_read(&self, id: u64, rv: NetError, buf: &[u8]) {
        let result = usize::try_from(rv)
            .map(|n| buf[..n].to_vec())
            .map_err(|_| rv);
        self.answer(&FromProcess::DidRead { id, result });
    }

    fn write(self: &Rc<Self>, id: u64, bytes: &[u8]) {
        let rv = match &*self.socket(id) {
            Socket::Datagram(socket) => {
                let relay = self.clone();
                socket.write(bytes, Box::new(move |rv| relay.wrote(id, rv)))
            }
            Socket::Stream(stream) => stream.socket.write(bytes),
            Socket::Gone(error) => *error,
        };
        if rv != ERR_IO_PENDING {
            self.wrote(id, rv);
        }
    }

    fn read(self: &Rc<Self>, id: u64, size: usize) {
        match &*self.socket(id) {
            Socket::Datagram(socket) => {
                let buf = IoBuffer::new(size);
                let (relay, filled) = (self.clone(), buf.clone());
                let callback = Box::new(move |rv| relay.did_read(id, rv, &filled.span()));
                let rv = socket.read(&buf, callback);
                if rv != ERR_IO_PENDING {
                    self.did_read(id, rv, &buf.span());
                }
            }
            Socket::Stream(stream) => {
                assert!(
                    stream.reading.replace(Some(size)).is_none(),
                    "one read is out on a socket"
                );
                self.read_stream(id, stream);
            }
            Socket::Gone(error) => self.did_read(id, *error, &[]),
        }
    }

    /// The stream's Read, first tried or tried again once the socket is readable.
    fn read_stream(&self, id: u64, stream: &Stream) {
        let Some(size) = stream.reading.get() else {
            return;
        };
        let mut buf = vec![0; size];
        let rv = stream.socket.read_if_ready(&mut buf);
        if rv != ERR_IO_PENDING {
            stream.reading.set(None);
            self.did_read(id, rv, &buf);
        }
    }

    fn open_stream(self: &Rc<Self>, id: u64, stream: std::net::TcpStream) {
        let relay = self.clone();
        let socket = TcpSocketPosix::new(
            stream,
            &self.pump,
            Box::new(move |_, written, readable| {
                if let Some(rv) = written {
                    relay.wrote(id, rv);
                }
                if readable && let Socket::Stream(stream) = &*relay.socket(id) {
                    relay.read_stream(id, stream);
                }
            }),
        );
        self.open(
            id,
            match socket {
                Ok(socket) => Socket::Stream(Stream {
                    socket,
                    reading: Cell::new(None),
                }),
                Err(error) => Socket::Gone(error),
            },
        );
    }

    /// Acts on one message; false at the channel's end.
    fn act(self: &Rc<Self>, message: Message) -> bool {
        match message {
            Message::Datagram(id, socket) => {
                self.open(
                    id,
                    Socket::Datagram(UdpSocketPosix::new(socket, &self.pump)),
                );
            }
            Message::Stream(id, stream) => self.open_stream(id, stream),
            Message::Zone(ToProcess::Write { id, bytes }) => self.write(id, &bytes),
            Message::Zone(ToProcess::Read { id, size }) => self.read(id, size as usize),
            Message::Zone(ToProcess::Close { id }) => {
                let socket = self.sockets.borrow_mut().remove(&id);
                assert!(socket.is_some(), "the zone closed socket {id}, not open");
            }
            Message::Zone(ToProcess::Open { .. }) => unreachable!("the reader took its socket"),
            Message::End => return false,
        }
        true
    }
}

/// The pump's delegate: each DoWork acts on every message that arrived. The relay has no timer, so the wait has no
/// end but a message or a socket's readiness.
struct RelayLoop(Rc<Relay>);

impl Delegate for RelayLoop {
    fn do_work(&self) -> NextWorkInfo {
        while let Ok(message) = self.0.messages.try_recv() {
            if !self.0.act(message) {
                self.0.pump.quit();
                break;
            }
        }
        NextWorkInfo {
            delayed_run_time: DelayedRunTime::Max,
            recent_now: std::time::Instant::now(),
        }
    }

    fn do_idle_work(&self) {}
}
