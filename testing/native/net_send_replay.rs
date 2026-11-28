//! Sends the requests on stdin through the network process in one partition, for testing/wire_native.mjs to
//! compare with what Chrome sent. Its arguments are the network process binary, the CA bundle the process
//! verifies with, and the partition's top-level site. One statement per line, tab-separated:
//!
//! ```text
//! endpoint <host:port:address>
//! request <method> <url> <weight>
//! header <name> <value>
//! send
//! ```
//!
//! Each send answers `reply <status> <protocol> <body bytes>`, or `error <message>`.

use std::io::{BufRead, Write};
use std::path::Path;

use apiclient_net::{Header, NetProcess, Request};

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--sandbox-control" {
        // The armed control, then the same process given no work as its control.
        let armed = NetProcess::sandbox_control_for_test(Path::new(&args[2]), Path::new(&args[3]));
        let idle = NetProcess::spawn(Path::new(&args[2]), Path::new(&args[3]));
        drop(idle);
        println!("sandbox control\texec {armed:?}\tidle Code(0)");
        std::process::exit(i32::from(
            armed != apiclient_sandbox::Exit::Terminated(libc::SIGSYS),
        ));
    }
    assert!(
        args.len() == 4,
        "usage: net_send_replay <network process> <ca pem> <top-level site>, or --sandbox-control <network \
         process> <ca pem>"
    );
    let mut net = NetProcess::spawn(Path::new(&args[1]), Path::new(&args[2]));
    let partition = &args[3];
    let mut request: Option<Request> = None;
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin is readable text");
        let mut f = line.splitn(2, '\t');
        let (verb, rest) = (f.next().unwrap_or_default(), f.next().unwrap_or_default());
        match verb {
            "endpoint" => net.endpoint_for_test(partition, rest),
            "request" => {
                let v: Vec<&str> = rest.split('\t').collect();
                assert!(v.len() == 3, "a request is <method> <url> <weight>");
                request = Some(Request {
                    method: v[0].to_owned(),
                    url: v[1].to_owned(),
                    headers: Vec::new(),
                    body: None,
                    priority_weight: v[2].parse().expect("a weight is a number"),
                });
            }
            "header" => {
                let (name, value) = rest.split_once('\t').expect("a header is <name> <value>");
                let r = request.as_mut().expect("a header follows a request");
                r.headers.push(Header {
                    name: name.into(),
                    value: value.into(),
                });
            }
            "send" => {
                let r = request.take().expect("a send follows a request");
                let mut out = stdout.lock();
                match net.send(partition, &r) {
                    Ok(reply) => writeln!(
                        out,
                        "reply\t{}\t{}\t{}",
                        reply.status,
                        reply.protocol.name(),
                        reply.body.len()
                    ),
                    Err(e) => writeln!(out, "error\t{e:?}"),
                }
                .and_then(|()| out.flush())
                .expect("stdout is writable");
            }
            v => panic!("net_send_replay: an unknown statement {v:?}"),
        }
    }
}
