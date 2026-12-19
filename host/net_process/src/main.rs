//! The network process: the zone's only route to the network. It links the network stack, which parses every server's
//! bytes in C, and answers the zone's messages (apiclient_net::protocol) on its sandbox channel until the channel ends.
//! Every send the zone hands it runs on one curl multi handle once its body has arrived, and is answered as its
//! transfer ends (stack.rs); each partition's connections live in its own curl share handle, and each new connection is
//! a socket the zone connected and handed over (broker.rs). One thread reads the channel and hands each message to the
//! stack's thread, waking its wait, or a Connected answer to the broker, which the stack's thread waits on inside curl;
//! so the loop needs no descriptor of the channel and is the same on every platform.
//!
//!   apiclient-net-process --ca-bundle <pem file> [--sandbox-control exec | --sandbox-control lookup:<name>]
//!
//! The zone starts it through host/sandbox (apiclient_net::NetProcess::spawn). `--sandbox-control exec` is the
//! sandbox's armed control: once sealed, the process attempts execve(2), which the allowlist kills with SIGSYS.
//! `--sandbox-control lookup:<name>` is the broker's: once sealed, the process opens a socket of its own and looks
//! up `<name>`, writes what each answered on its channel (`network_acts`), and ends.

mod boringssl;
mod broker;
mod chrome_wire;
mod curl;
mod stack;

use std::cell::RefCell;
use std::ffi::CString;
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use apiclient_net::protocol::{self, FromProcess, ToProcess};
use apiclient_sandbox::Channel;
use apiclient_sandbox::socket::Inbox;

fn main() {
    // The source revision this binary was compiled from (build_revision.rs), as apiclient-host states its own.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("apiclient-net-process {}", env!("APICLIENT_REVISION"));
        return;
    }
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    let usage = || -> ! {
        panic!(
            "usage: apiclient-net-process --ca-bundle <pem file> [--sandbox-control exec], and this was \
             started with {args:?}"
        )
    };
    if args.len() < 3 || args[1] != "--ca-bundle" {
        usage();
    }
    let (control, lookup) = match &args[3..] {
        [] => (false, None),
        [k, v] if k == "--sandbox-control" && v == "exec" => (true, None),
        [k, v] if k == "--sandbox-control" && v.starts_with("lookup:") => (false, Some(&v[7..])),
        _ => usage(),
    };
    let ca = CString::new(args[2].as_bytes()).expect("a path argument holds no NUL");
    let curl = stack::global_init();
    // The network role's sandbox (host/sandbox): its channel, its stderr and the CA bundle; no socket of its own.
    let mut locked = apiclient_sandbox::lockdown(
        apiclient_sandbox::Role::Network,
        &[std::path::Path::new(&args[2])],
    );
    let chan = Arc::new(locked.channel());
    if let Some(name) = lookup {
        network_acts(locked, &chan, name);
        return;
    }
    let (to_broker, connected) = mpsc::channel::<broker::Connected>();
    let mut stack = stack::Stack::new(&curl, ca, broker::Broker::new(chan.clone(), connected));
    let waker = stack.waker();
    let (to_stack, messages) = mpsc::channel::<Option<ToProcess>>();
    std::thread::scope(|s| {
        // The reader is made, and has started, before the seal, which puts the role's policy on every thread.
        let (started, running) = mpsc::channel::<()>();
        s.spawn(|| read_channel(&chan, &to_stack, to_broker, &waker, started));
        running.recv().expect("the channel's reader started");
        let sealed = locked.seal();
        if control {
            sealed.attempt_exec_for_test();
        }
        serve(&chan, &mut stack, &messages);
    });
}

/// The broker's sandbox control: a socket of the process's own and a lookup of `name`, both after the seal and
/// both refused (no socket, resolver file or network is left to it), each written as `ok` or the error's OS
/// code, on one line of the channel: `socket=1 lookup=...`. The zone making both is the control.
fn network_acts(locked: apiclient_sandbox::Locked, chan: &Channel, name: &str) {
    let outcome = |r: std::io::Result<()>| match r {
        Ok(()) => "ok".to_owned(),
        Err(e) => e
            .raw_os_error()
            .map_or_else(|| format!("{:?}", e.kind()), |c| c.to_string()),
    };
    let _sealed = locked.seal();
    let socket = outcome(std::net::UdpSocket::bind("0.0.0.0:0").map(drop));
    let lookup = outcome(std::net::ToSocketAddrs::to_socket_addrs(&(name, 443)).map(drop));
    let mut w = chan;
    writeln!(w, "socket={socket} lookup={lookup}").expect("the zone's channel is writable");
}

/// The channel as a byte stream whose reads keep the sockets that arrive beside the bytes.
struct Receiving<'a> {
    chan: &'a Channel,
    inbox: Rc<RefCell<Inbox>>,
}

impl Read for Receiving<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.chan.read_receiving(buf, &mut self.inbox.borrow_mut())
    }
}

/// The channel's reader: each Connected answer handed to the broker with its socket, every other frame decoded
/// and handed to the stack's thread, and None once the zone closed its end. The zone is the trusted side, so a
/// frame that does not decode is a broken contract and fatal here.
fn read_channel(
    chan: &Channel,
    to_stack: &mpsc::Sender<Option<ToProcess>>,
    to_broker: mpsc::Sender<broker::Connected>,
    waker: &stack::Waker,
    started: mpsc::Sender<()>,
) {
    started
        .send(())
        .expect("the main thread waits for the reader");
    let inbox = Rc::new(RefCell::new(Inbox::default()));
    let mut messages = protocol::MessageReader::new(Receiving {
        chan,
        inbox: inbox.clone(),
    });
    while let Some(payload) = messages
        .read_message()
        .expect("the zone's channel is readable")
    {
        let payload =
            payload.unwrap_or_else(|e| panic!("the zone sent a malformed frame: {}", e.0));
        let message = ToProcess::decode(&payload)
            .unwrap_or_else(|e| panic!("the zone sent a malformed message: {}", e.0));
        if let ToProcess::Connected { id, socket } = message {
            let socket = socket.map(|bytes| inbox.borrow_mut().take(&bytes));
            to_broker
                .send((id, socket))
                .expect("the stack's thread takes connections until the channel ends");
            continue;
        }
        to_stack
            .send(Some(message))
            .expect("the stack's thread takes messages until the channel ends");
        waker.wake();
    }
    to_stack
        .send(None)
        .expect("the stack's thread takes the channel's end");
    waker.wake();
}

/// The stack's loop: every message the reader handed over started, every transfer run, every ended one
/// answered, until the zone closed the channel. A send with a body starts once its last chunk arrived, curl
/// taking the whole body (stack.rs).
fn serve(
    chan: &Arc<Channel>,
    stack: &mut stack::Stack,
    messages: &mpsc::Receiver<Option<ToProcess>>,
) {
    let answer = |a: FromProcess| {
        let mut w = &**chan;
        w.write_all(&a.encode())
            .and_then(|()| w.flush())
            .expect("the zone's channel is writable");
    };
    // The sends whose body is still arriving, each with its body's bytes so far.
    let mut bodies = protocol::UploadBodies::<stack::Send>::default();
    loop {
        loop {
            let (id, send) = match messages.try_recv() {
                Ok(Some(ToProcess::Send {
                    id,
                    partition,
                    request,
                    body_length,
                    proxy,
                    peer,
                })) => {
                    let send = stack::Send {
                        partition,
                        request: request.with_body(None),
                        proxy,
                        peer,
                    };
                    match body_length {
                        None => (id, send),
                        Some(length) => {
                            bodies.expect(id, length, send);
                            continue;
                        }
                    }
                }
                Ok(Some(ToProcess::UploadChunk { id, bytes, last })) => {
                    let Some((mut send, body)) = bodies.chunk(id, bytes, last) else {
                        continue;
                    };
                    send.request.body = Some(body);
                    (id, send)
                }
                Ok(Some(ToProcess::Connected { .. })) => {
                    unreachable!("the reader hands Connected answers to the broker")
                }
                Ok(None) => return,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("the channel's reader ended without handing over the channel's end")
                }
            };
            if let Err(error) = stack.start(id, &send) {
                answer(FromProcess::Error { id, error });
            }
        }
        for e in stack.perform() {
            answer(match e {
                stack::Event::Written(id) => FromProcess::Written { id },
                stack::Event::Answered(id, Ok(reply)) => FromProcess::Reply { id, reply },
                stack::Event::Answered(id, Err(error)) => FromProcess::Error { id, error },
            });
        }
        stack.wait();
    }
}
