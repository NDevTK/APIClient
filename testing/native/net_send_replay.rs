//! Sends the requests on stdin through the network process in one partition, for testing/wire_native.mjs to
//! compare with what Chrome sent. Its arguments are the network process binary, a PEM file of the roots the
//! process trusts beside the Chrome Root Store (the test server's), and the partition's top-level site. One statement per line, tab-separated:
//!
//! ```text
//! endpoint <host:port:address>
//! request <method> <url> <priority> <incremental>
//! header <name> <value>
//! body <the body's bytes in hex>
//! send
//! ```
//!
//! `<priority>` is a RequestPriority's name (RequestPriorityToString), `<incremental>` 0 or 1. Each send answers
//! `reply <status> <protocol> <body bytes>`, or `error <message>`.

use std::ffi::OsStr;
use std::io::{BufRead, Write};
use std::path::Path;

use apiclient_net::{
    Header, NetProcess, PrivacyMode, Request, RequestPriority, request_priority_to_string,
};
use apiclient_sandbox::Exit;
use apiclient_sandbox::pump::Pump;

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    let pump = Pump::new();
    if args.len() == 3 && args[1] == "--sandbox-control" {
        // The armed control, then the same process given no work as its control.
        let bin = Path::new(&args[2]);
        let armed = NetProcess::spawn_with_args_for_test(
            &pump,
            bin,
            &[],
            &[OsStr::new("--sandbox-control"), OsStr::new("exec")],
        )
        .unwrap_or_else(|r| panic!("{}", r.0))
        .finish();
        let idle = NetProcess::spawn(&pump, bin, &[])
            .unwrap_or_else(|r| panic!("{}", r.0))
            .finish();
        println!("sandbox control\texec {armed:?}\tidle {idle:?}");
        std::process::exit(i32::from(
            armed != apiclient_sandbox::policy_kill() || idle != Exit::Code(0),
        ));
    }
    assert!(
        args.len() == 4,
        "usage: net_send_replay <network process> <roots pem> <top-level site>, or --sandbox-control \
         <network process>"
    );
    let anchors = apiclient_net::read_trust_anchors(Path::new(&args[2]))
        .unwrap_or_else(|why| panic!("the roots: {why}"));
    let mut net = NetProcess::spawn(&pump, Path::new(&args[1]), &anchors)
        .unwrap_or_else(|r| panic!("{}", r.0));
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
                assert!(
                    v.len() == 4,
                    "a request is <method> <url> <priority> <incremental>"
                );
                let priority = *RequestPriority::ALL
                    .iter()
                    .find(|&&p| request_priority_to_string(p) == v[2])
                    .unwrap_or_else(|| panic!("{:?} is no RequestPriority", v[2]));
                request = Some(Request {
                    method: v[0].to_owned(),
                    url: v[1].to_owned(),
                    headers: Vec::new(),
                    body: None,
                    priority,
                    priority_incremental: match v[3] {
                        "0" => false,
                        "1" => true,
                        f => panic!("an incremental flag of {f:?}"),
                    },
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
            "body" => {
                let r = request.as_mut().expect("a body follows a request");
                let hex = rest.as_bytes();
                assert!(hex.len() % 2 == 0, "a body is hex, two digits a byte");
                r.body = Some(
                    hex.chunks(2)
                        .map(|d| {
                            u8::from_str_radix(std::str::from_utf8(d).expect("hex digits"), 16)
                                .expect("a body is hex")
                        })
                        .collect(),
                );
            }
            "send" => {
                let r = request.take().expect("a send follows a request");
                let mut out = stdout.lock();
                let answer = net
                    .issue(
                        partition,
                        PrivacyMode::Disabled,
                        &r,
                        apiclient_net::CredentialState::Credentialed,
                    )
                    .and_then(|id| {
                        let done = net.next_answers();
                        assert!(
                            done.len() == 1 && done[0].0 == id,
                            "one send is out, so its answer is the one that arrives"
                        );
                        done.into_iter().next().expect("one answer").1
                    });
                match answer {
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
    let end = net.finish();
    assert!(
        end == Exit::Code(0),
        "the network process ended with {end:?} at the end of its work"
    );
}
