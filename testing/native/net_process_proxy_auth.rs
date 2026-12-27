//! A tunnel's proxy authentication through the sealed network process and the zone's controller
//! (docs/net-stack-design.md §3): a local HTTP proxy answers the first CONNECT 407 Basic, the zone's controller
//! takes the person's foo:bar (the test answers what the window would show), the process restarts on the
//! same connection with the field, and the proxy's 200 stands the tunnel, over which the TLS handshake begins. A
//! second send's first CONNECT carries the field from the cache. An uncredentialed send carries none and its
//! challenge is cancelled (the control): the 407 is its response, whose body Read refuses.
//!
//!   cargo test -p apiclient-net-process --test net_process_proxy_auth

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc;

use apiclient_net::{
    CredentialState, NetProcess, PrivacyMode, Request, RequestPriority, SendError,
};
use apiclient_net_stack::base::auth::AuthCredentials;
use apiclient_sandbox::pump::Pump;

const FIELD: &str = "Proxy-Authorization: Basic Zm9vOmJhcg==\r\n";

/// What the proxy saw on one connection: each CONNECT head, and the first bytes after the tunnel stood.
#[derive(Debug, Default)]
struct Seen {
    connects: Vec<String>,
    after_tunnel: Vec<u8>,
}

/// One request head, read up to its blank line.
fn read_head(c: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut b = [0u8];
    while !head.ends_with(b"\r\n\r\n") {
        if c.read(&mut b).expect("the proxy reads") == 0 {
            break;
        }
        head.push(b[0]);
    }
    String::from_utf8(head).expect("an ASCII head")
}

/// The proxy for one connection: it answers 407 Basic to a CONNECT without the field, as the realm MyRealm1
/// on a kept connection, and 200 to one with it, then reads the TLS record header the client sends.
fn serve(mut c: TcpStream) -> Seen {
    let mut seen = Seen::default();
    loop {
        let head = read_head(&mut c);
        if head.is_empty() {
            return seen;
        }
        let authorized = head.contains(FIELD);
        seen.connects.push(head);
        if !authorized {
            c.write_all(
                b"HTTP/1.1 407 Proxy Authentication Required\r\n\
                  Proxy-Authenticate: Basic realm=\"MyRealm1\"\r\nContent-Length: 0\r\n\r\n",
            )
            .expect("the 407");
            continue;
        }
        c.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .expect("the 200");
        let mut record = [0u8; 5];
        c.read_exact(&mut record).expect("the TLS record header");
        seen.after_tunnel = record.to_vec();
        return seen;
    }
}

fn get(url: &str) -> Request {
    Request {
        method: "GET".into(),
        url: url.into(),
        headers: vec![],
        body: None,
        priority: RequestPriority::Medium,
        priority_incremental: false,
    }
}

/// The send's network error, once answered.
fn failure(net: &mut NetProcess, id: u64) -> String {
    let mut answers = net.next_answers();
    for (job, send, info) in net.take_prompts() {
        assert!(send == id && info.is_proxy && net.is_prompted(job));
        net.answer_prompt(job, Some(&AuthCredentials::new("foo", "bar")));
        answers = net.next_answers();
    }
    match answers.as_slice() {
        [(got, Err(SendError::Network(why)))] if *got == id => why.clone(),
        a => panic!("send {id} failed, and was answered {a:?}"),
    }
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let listener = TcpListener::bind("127.0.0.1:0").expect("the proxy's listener");
    let proxy = format!("http://{}", listener.local_addr().expect("its address"));
    for name in [
        "all_proxy",
        "ALL_PROXY",
        "no_proxy",
        "NO_PROXY",
        "SOCKS_SERVER",
    ] {
        // SAFETY: no other thread runs yet, so nothing reads the environment while it changes.
        unsafe { std::env::remove_var(name) };
    }
    for name in ["https_proxy", "HTTPS_PROXY"] {
        // SAFETY: as above.
        unsafe { std::env::set_var(name, &proxy) };
    }
    let (tx, seen) = mpsc::channel();
    std::thread::spawn(move || {
        for c in listener.incoming() {
            tx.send(serve(c.expect("a connection")))
                .expect("the test waits");
        }
    });

    let pump = Pump::new();
    let bin = Path::new(env!("CARGO_BIN_EXE_apiclient-net-process"));
    let mut net = NetProcess::spawn(&pump, bin, &[]).expect("the network process starts sealed");
    net.asks_person();

    // The 407 round on one connection: no field, then the person's.
    let credentialed = CredentialState::Credentialed;
    let id = net
        .issue(
            "https://example.test",
            PrivacyMode::Disabled,
            &get("https://example.test/"),
            credentialed,
        )
        .expect("issued");
    let why = failure(&mut net, id);
    assert!(!why.contains("ERR_PROXY_AUTH_REQUESTED"), "{why}");
    let first = seen.recv().expect("the first connection");
    assert_eq!(first.connects.len(), 2, "{first:?}");
    assert!(first.connects[0].starts_with("CONNECT example.test:443 HTTP/1.1\r\n"));
    assert!(
        !first.connects[0].contains("Proxy-Authorization"),
        "{first:?}"
    );
    assert!(first.connects[1].contains(FIELD), "{first:?}");
    assert_eq!(
        &first.after_tunnel[..2],
        &[0x16, 0x03],
        "a TLS handshake record"
    );
    // The proxy ends the handshake, so SSLConnectJob's legacy fallback tries once more on a new connection,
    // whose tunnel carries the field at once.
    let fallback = seen.recv().expect("the fallback's connection");
    assert_eq!(fallback.connects.len(), 1, "{fallback:?}");
    assert!(fallback.connects[0].contains(FIELD), "{fallback:?}");

    // The cache's field rides on the next send's first CONNECT.
    let id = net
        .issue(
            "https://example.test",
            PrivacyMode::Disabled,
            &get("https://example.test/b"),
            credentialed,
        )
        .expect("issued");
    failure(&mut net, id);
    for _ in 0..2 {
        let second = seen.recv().expect("the second send's connection");
        assert_eq!(second.connects.len(), 1, "{second:?}");
        assert!(second.connects[0].contains(FIELD), "{second:?}");
        assert_eq!(&second.after_tunnel[..2], &[0x16, 0x03]);
    }

    // The control: an uncredentialed send carries nothing and its challenge is cancelled.
    let id = net
        .issue(
            "https://example.test",
            PrivacyMode::Enabled,
            &get("https://example.test/c"),
            CredentialState::Uncredentialed,
        )
        .expect("issued");
    let why = failure(&mut net, id);
    assert!(why.contains("ERR_TUNNEL_CONNECTION_FAILED"), "{why}");
    let third = seen.recv().expect("the third connection");
    assert_eq!(third.connects.len(), 1, "{third:?}");
    assert!(
        !third.connects[0].contains("Proxy-Authorization"),
        "{third:?}"
    );
    println!("net_process_proxy_auth: every row holds");
}
