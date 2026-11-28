//! Sends the requests on stdin through apiclient-net in one partition, for testing/wire_native.mjs to compare
//! with what Chrome sent. One statement per line, tab-separated:
//!
//! ```text
//! endpoint <host:port:address> <ca pem>
//! request <method> <url> <weight>
//! header <name> <value>
//! send
//! ```
//!
//! Each send answers `reply <status> <protocol> <body bytes>`, or `error <message>`.

use std::io::{BufRead, Write};

use apiclient_net::{Header, Partition, Request};

fn main() {
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() == 2, "usage: net_send_replay <top-level site>");
    let mut p = Partition::new(&args[1]);
    let mut request: Option<(String, String, u16)> = None;
    let mut headers = Vec::new();
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin is readable text");
        let mut f = line.splitn(2, '\t');
        let (verb, rest) = (f.next().unwrap_or_default(), f.next().unwrap_or_default());
        match verb {
            "endpoint" => {
                let (hpa, ca) = rest
                    .split_once('\t')
                    .expect("an endpoint is <host:port:address> <ca pem>");
                p.endpoint_for_test(hpa, ca);
            }
            "request" => {
                let v: Vec<&str> = rest.split('\t').collect();
                assert!(v.len() == 3, "a request is <method> <url> <weight>");
                let weight = v[2].parse().expect("a weight is a number");
                request = Some((v[0].to_owned(), v[1].to_owned(), weight));
                headers.clear();
            }
            "header" => {
                let (name, value) = rest.split_once('\t').expect("a header is <name> <value>");
                headers.push(Header {
                    name: name.into(),
                    value: value.into(),
                });
            }
            "send" => {
                let (method, url, weight) = request.take().expect("a send follows a request");
                let r = Request {
                    method: &method,
                    url: &url,
                    headers: &headers,
                    body: None,
                    priority_weight: weight,
                };
                let mut out = stdout.lock();
                match p.send(&r) {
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
                headers.clear();
            }
            v => panic!("net_send_replay: an unknown statement {v:?}"),
        }
    }
}
