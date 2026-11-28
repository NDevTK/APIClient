//! The network process: the zone's only route to the network. It links the network stack, which parses every
//! server's bytes in C, and answers the zone's messages (apiclient_net::protocol) on stdin and stdout, one at a
//! time, until stdin ends. Each partition's connections live in its own curl handle (stack.rs).
//!
//!   apiclient-net-process --ca-bundle <pem file>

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
    assert!(
        args.len() == 3 && args[1] == "--ca-bundle",
        "usage: apiclient-net-process --ca-bundle <pem file>, and this was started with {args:?}"
    );
    let ca = CString::new(args[2].as_bytes()).expect("a path argument holds no NUL");
    // Named residual. Not covered: the OS sandbox, which host/sandbox provides for every host process; this
    // one is to be held to sockets, DNS, its pipe and reading the CA bundle. Next diff: the call into that
    // crate here, before the first request is read. Its absence shows as Seccomp 0 and NoNewPrivs 0 in this
    // process's /proc/<pid>/status.
    let mut partitions: HashMap<String, stack::Partition> = HashMap::new();
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();
    // The zone is the trusted side, so a frame that does not decode is a broken contract and fatal here.
    while let Some(payload) = protocol::read_frame(&mut stdin).expect("the zone's pipe is readable")
    {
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
        stdout
            .write_all(&answer.encode())
            .and_then(|()| stdout.flush())
            .expect("the zone's pipe is writable");
    }
}
