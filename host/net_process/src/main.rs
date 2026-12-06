//! The network process: the zone's only route to the network. It links the network stack, which parses every
//! server's bytes in C, and answers the zone's messages (apiclient_net::protocol) on its sandbox channel until
//! the channel ends. Every send the zone hands it runs at once on one curl multi handle and is answered as its
//! transfer ends (stack.rs); each partition's connections live in its own curl share handle. One thread reads
//! the channel and hands each message to the stack's thread, waking its wait, so the loop needs no descriptor
//! of the channel and is the same on every platform.
//!
//!   apiclient-net-process --ca-bundle <pem file> [--host-resolver-rules <rules>] [--sandbox-control exec]
//!
//! The zone starts it through host/sandbox (apiclient_net::NetProcess::spawn). `--host-resolver-rules` is
//! Chromium's test switch, which the zone passes on when it was given it (stack.rs's host_resolver_connect_to). `--sandbox-control exec` is the
//! sandbox's armed control: once sealed, the process attempts execve(2), which the allowlist kills with SIGSYS.

mod boringssl;
mod chrome_wire;
mod curl;
mod stack;

use std::ffi::CString;
use std::io::Write;
use std::sync::mpsc;

use apiclient_net::protocol::{self, FromProcess, ToProcess};
use apiclient_sandbox::Channel;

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
            "usage: apiclient-net-process --ca-bundle <pem file> [--host-resolver-rules <rules>] \
             [--sandbox-control exec], and this was started with {args:?}"
        )
    };
    if args.len() < 3 || args[1] != "--ca-bundle" {
        usage();
    }
    let (mut rules, mut control) = (None, false);
    for pair in args[3..].chunks(2) {
        match pair {
            [k, v] if k == "--host-resolver-rules" && rules.is_none() => rules = Some(v.as_str()),
            [k, v] if k == "--sandbox-control" && v == "exec" && !control => control = true,
            _ => usage(),
        }
    }
    let ca = CString::new(args[2].as_bytes()).expect("a path argument holds no NUL");
    let curl = stack::global_init();
    // The network role's sandbox (host/sandbox): its channel, its stderr, TCP connect, the resolver's files
    // and the CA bundle.
    let mut locked = apiclient_sandbox::lockdown(
        apiclient_sandbox::Role::Network,
        &[std::path::Path::new(&args[2])],
    );
    let chan = locked.channel();
    let mut stack = stack::Stack::new(&curl, ca, rules);
    let waker = stack.waker();
    let (to_stack, messages) = mpsc::channel::<Option<ToProcess>>();
    std::thread::scope(|s| {
        // The reader is made, and has started, before the seal, which puts the role's policy on every thread.
        let (started, running) = mpsc::channel::<()>();
        s.spawn(|| read_channel(&chan, &to_stack, &waker, started));
        running.recv().expect("the channel's reader started");
        let sealed = locked.seal();
        if control {
            sealed.attempt_exec_for_test();
        }
        serve(&chan, &mut stack, &messages);
    });
}

/// The channel's reader: each frame decoded and handed to the stack's thread, and None once the zone closed
/// its end. The zone is the trusted side, so a frame that does not decode is a broken contract and fatal here.
fn read_channel(
    chan: &Channel,
    to_stack: &mpsc::Sender<Option<ToProcess>>,
    waker: &stack::Waker,
    started: mpsc::Sender<()>,
) {
    started
        .send(())
        .expect("the main thread waits for the reader");
    let mut frames = apiclient_sandbox::frame::FrameReader::new(
        chan,
        protocol::LEN_BYTES,
        protocol::MAX_PAYLOAD as u64,
    );
    while let Some(payload) = frames.read_frame().expect("the zone's channel is readable") {
        let payload =
            payload.unwrap_or_else(|e| panic!("the zone sent a malformed frame: {}", e.0));
        let message = ToProcess::decode(&payload)
            .unwrap_or_else(|e| panic!("the zone sent a malformed message: {}", e.0));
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
/// answered, until the zone closed the channel.
fn serve(chan: &Channel, stack: &mut stack::Stack, messages: &mpsc::Receiver<Option<ToProcess>>) {
    let answer = |a: FromProcess| {
        let mut w = chan;
        w.write_all(&a.encode())
            .and_then(|()| w.flush())
            .expect("the zone's channel is writable");
    };
    loop {
        loop {
            match messages.try_recv() {
                Ok(Some(ToProcess::Send {
                    id,
                    partition,
                    request,
                    proxy,
                })) => {
                    if let Err(error) = stack.start(id, partition, &request, proxy.as_deref()) {
                        answer(FromProcess::Error { id, error });
                    }
                }
                Ok(Some(ToProcess::TestEndpoint {
                    id,
                    partition,
                    host_port_address,
                })) => {
                    stack.endpoint_for_test(partition, &host_port_address);
                    answer(FromProcess::TestEndpointSet { id });
                }
                Ok(None) => return,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("the channel's reader ended without handing over the channel's end")
                }
            }
        }
        for (id, r) in stack.perform() {
            answer(match r {
                Ok(reply) => FromProcess::Reply { id, reply },
                Err(error) => FromProcess::Error { id, error },
            });
        }
        stack.wait();
    }
}
