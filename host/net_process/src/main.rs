//! The network process: the zone's only route to the network. It links the network stack, which parses every
//! server's bytes in C, and answers the zone's messages (apiclient_net::protocol) on its sandbox channel, one at
//! a time, until the channel ends. Each partition's connections live in its own curl handle (stack.rs).
//!
//!   apiclient-net-process --ca-bundle <pem file> [--sandbox-control exec]
//!
//! The zone starts it through host/sandbox (apiclient_net::NetProcess::spawn). `--sandbox-control exec` is the
//! sandbox's armed control: once sealed, the process attempts execve(2), which the allowlist kills with SIGSYS.

mod boringssl;
mod chrome_wire;
mod curl;
mod stack;

use std::collections::HashMap;
use std::ffi::CString;
use std::io::Write;

use apiclient_net::protocol::{self, FromProcess, ToProcess};

fn main() {
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    let control = match args.len() {
        3 => false,
        5 if args[3] == "--sandbox-control" && args[4] == "exec" => true,
        _ => false,
    };
    assert!(
        (args.len() == 3 || control) && args[1] == "--ca-bundle",
        "usage: apiclient-net-process --ca-bundle <pem file> [--sandbox-control exec], and this was started with \
         {args:?}"
    );
    let ca = CString::new(args[2].as_bytes()).expect("a path argument holds no NUL");
    // The network role's sandbox (host/sandbox): its channel, its stderr, TCP connect, the resolver's files
    // and the CA bundle.
    let mut locked = apiclient_sandbox::lockdown(
        apiclient_sandbox::Role::Network,
        &[std::path::Path::new(&args[2])],
    );
    let chan = locked.channel();
    let sealed = locked.seal();
    if control {
        sealed.attempt_exec_for_test();
    }
    let mut partitions: HashMap<String, stack::Partition> = HashMap::new();
    // The zone is the trusted side, so a frame that does not decode is a broken contract and fatal here.
    let mut frames = apiclient_sandbox::frame::FrameReader::new(
        &chan,
        protocol::LEN_BYTES,
        protocol::MAX_PAYLOAD as u64,
    );
    while let Some(payload) = frames.read_frame().expect("the zone's channel is readable") {
        let payload =
            payload.unwrap_or_else(|e| panic!("the zone sent a malformed frame: {}", e.0));
        let message = ToProcess::decode(&payload)
            .unwrap_or_else(|e| panic!("the zone sent a malformed message: {}", e.0));
        let answer = match message {
            ToProcess::Send {
                id,
                partition,
                request,
            } => {
                let p = partitions
                    .entry(partition)
                    .or_insert_with(|| stack::Partition::new(&ca));
                match p.send(&request) {
                    Ok(reply) => FromProcess::Reply { id, reply },
                    Err(error) => FromProcess::Error { id, error },
                }
            }
            ToProcess::TestEndpoint {
                id,
                partition,
                host_port_address,
            } => {
                partitions
                    .entry(partition)
                    .or_insert_with(|| stack::Partition::new(&ca))
                    .endpoint_for_test(&host_port_address);
                FromProcess::TestEndpointSet { id }
            }
        };
        (&chan)
            .write_all(&answer.encode())
            .and_then(|()| (&chan).flush())
            .expect("the zone's channel is writable");
    }
}
