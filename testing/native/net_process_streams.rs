//! Replies whose bodies the zone wants as they come, through the sealed network process over loopback: the head is there before the
//! body, each piece as the server sends it, decoded; what the zone does not take holds the server up; one that is given up has its
//! connection closed, or kept where little is left of it, and its request leaves where it had its connection by then; and a body that
//! is cut says so behind its bytes. Any number that a server writes for its status is one, of which the zone has the low 16 bits, as a
//! page has in Chrome 159.
//!
//!   cargo test -p apiclient-net-process --test net_process_streams

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use apiclient_net::load_timing::LoadTiming;
use apiclient_net::stream::{CAPACITY, FromStream};
use apiclient_net::{CredentialState, NetProcess, PrivacyMode, Reply, Request, RequestPriority};
use apiclient_sandbox::pump::{Next, Pump};

/// Reads one request's head.
fn asked(connection: &mut TcpStream) {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        connection.read_exact(&mut byte).expect("the request");
        head.push(byte[0]);
    }
}

struct Zone {
    pump: Pump,
    net: NetProcess,
    events: VecDeque<(u64, FromStream)>,
}

impl Zone {
    fn issue(&mut self, listener: &TcpListener) -> u64 {
        let port = listener.local_addr().expect("its address").port();
        let request = Request {
            method: "GET".into(),
            url: format!("http://127.0.0.1:{port}/"),
            headers: vec![],
            body: None,
            priority: RequestPriority::Medium,
            priority_incremental: false,
        };
        let credentials = CredentialState::Credentialed;
        let net = &mut self.net;
        let id = net.issue_streaming("p", PrivacyMode::Disabled, &request, credentials);
        id.expect("issued")
    }

    /// Waits for the head of the send's reply, whose status is 200, and when the parts of that were done.
    fn head(&mut self, id: u64) -> LoadTiming {
        let reply = self.reply(id);
        assert_eq!(reply.status, 200);
        reply.timing
    }

    fn status(&mut self, id: u64) -> (u16, Vec<u8>) {
        let reply = self.reply(id);
        (reply.status, reply.status_text)
    }

    fn reply(&mut self, id: u64) -> Reply {
        let mut answers = self.net.next_answers();
        let (of, answer) = answers.remove(0);
        let reply = answer.expect("a reply");
        assert_eq!((of, reply.body.len()), (id, 0));
        reply
    }

    /// The next thing that comes of the body, or none within the time.
    fn next(&mut self, id: u64, within: Duration) -> Option<FromStream> {
        let until = std::time::Instant::now() + within;
        loop {
            self.events.extend(self.net.take_stream_events());
            if let Some((of, event)) = self.events.pop_front() {
                assert_eq!(of, id);
                return Some(event);
            }
            match self.pump.next_any(Some(until)).expect("a peer") {
                Next::Peer(_, event) => assert!(self.net.take(event).is_empty()),
                Next::Woken => self.net.connected(),
                Next::Due => return None,
                Next::Stop => panic!("nobody stops the test"),
            }
        }
    }

    /// The bytes that come next, so many at the least, which are taken.
    fn bytes(&mut self, id: u64, count: usize) -> Vec<u8> {
        let mut all = Vec::new();
        while all.len() < count {
            match self.next(id, Duration::from_secs(20)) {
                Some(FromStream::Bytes(bytes)) => {
                    self.net.stream_taken(id, bytes.len());
                    all.extend(bytes);
                }
                other => panic!("{other:?} behind {} bytes", all.len()),
            }
        }
        all
    }

    fn drop_stream(&mut self, id: u64) {
        self.net.drop_stream(id);
        self.events.clear();
    }
}

const LONG: Duration = Duration::from_secs(20);

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    // SAFETY: the test runs one thread while it changes the environment.
    unsafe { std::env::set_var("no_proxy", "*") };
    let pump = Pump::new();
    let bin = Path::new(env!("CARGO_BIN_EXE_apiclient-net-process"));
    let net = NetProcess::spawn(&pump, bin, &[]).expect("the network process starts sealed");
    let mut zone = Zone {
        pump,
        net,
        events: VecDeque::new(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");

    // Each piece as it was sent, the next once the one before it was read; in chunks, and compressed by a coding that has blocks.
    let (go, goes) = mpsc::channel();
    let server = listener.try_clone().expect("a listener");
    let serves = std::thread::spawn(move || {
        let mut connection = server.accept().expect("a connection").0;
        asked(&mut connection);
        let mut send = |bytes: &[u8]| {
            goes.recv().expect("the zone goes on");
            connection.write_all(bytes).expect("the zone reads");
        };
        send(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Encoding: gzip\r\n\r\n");
        send(b"11\r\n\x1f\x8b\x08\0\0\0\0\0\0\x03\0\x02\0\xfd\xffhi\r\n");
        send(b"0f\r\n\x01\x02\0\xfd\xffho\0\0\0\0\x04\0\0\0\r\n");
        send(b"0\r\n\r\n");
        asked(&mut connection);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            CAPACITY + 1000
        );
        connection.write_all(head.as_bytes()).expect("the head");
        let rest = vec![b'x'; CAPACITY + 1000];
        connection.write_all(&rest).expect("the kernel has room");
        // What was given up had little left, and its connection serves the next.
        asked(&mut connection);
        let cut = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc";
        connection.write_all(cut).expect("the cut one");
    });
    let id = zone.issue(&listener);
    go.send(()).expect("the server waits");
    let timing = zone.head(id);
    let made = timing.connection.expect("the first has a connection made");
    let [begins, stands] = made.connect;
    let times = [begins, stands, timing.request_start, timing.response_start];
    assert!(times.is_sorted() && made.secure.is_none(), "{timing:?}");
    assert_eq!(timing.head_start, timing.response_start);
    assert_eq!(zone.next(id, Duration::from_millis(200)), None);
    go.send(()).expect("the server waits");
    assert_eq!(zone.bytes(id, 2), b"hi");
    go.send(()).expect("the server waits");
    assert_eq!(zone.bytes(id, 2), b"ho");
    assert_eq!(zone.next(id, Duration::from_millis(200)), None);
    go.send(()).expect("the server waits");
    // Of 32 bytes in two chunks.
    assert_eq!(zone.next(id, LONG), Some(FromStream::Ended(Ok(32))));

    let id = zone.issue(&listener);
    assert_eq!(zone.head(id).connection, None, "it has the one before it");
    let mut told = 0;
    while let Some(event) = zone.next(id, Duration::from_millis(300)) {
        let FromStream::Bytes(bytes) = event else {
            panic!("{event:?} though the zone took nothing");
        };
        told += bytes.len();
    }
    assert_eq!(told, CAPACITY, "no more than the zone has room for");
    zone.drop_stream(id);

    let id = zone.issue(&listener);
    zone.head(id);
    assert_eq!(zone.bytes(id, 3), b"abc");
    let end = zone.next(id, LONG);
    assert!(matches!(end, Some(FromStream::Ended(Err(_)))), "{end:?}");
    serves.join().expect("one connection served all");

    const STATUSES: [(&str, u16, &str); 4] = [
        ("0 OK", 0, "OK"),
        ("1000 NOT  OK", 1000, "NOT  OK"),
        ("65736 N", 200, "N"),
        ("99999999999", 65535, ""),
    ];
    let server = listener.try_clone().expect("a listener");
    let serves = std::thread::spawn(move || {
        for (line, ..) in STATUSES {
            let mut connection = server.accept().expect("a connection").0;
            asked(&mut connection);
            let reply = format!("HTTP/1.1 {line}\r\nConnection: close\r\n\r\n");
            connection.write_all(reply.as_bytes()).expect("the reply");
        }
    });
    for (_, status, text) in STATUSES {
        let id = zone.issue(&listener);
        assert_eq!(zone.status(id), (status, text.into()));
        assert_eq!(zone.next(id, LONG), Some(FromStream::Ended(Ok(0))));
    }
    serves.join().expect("each was answered");

    // One that is given up as soon as it was asked has its connection there, so its request leaves, and then the connection closes. The
    // two messages come together at some times and not at others.
    for _ in 0..10 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let server = listener.try_clone().expect("a listener");
        let serves = std::thread::spawn(move || {
            let mut connection = server.accept().expect("a connection").0;
            let long = connection.set_read_timeout(Some(LONG));
            long.expect("a time to wait");
            asked(&mut connection);
            let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
            connection.write_all(reply).expect("the reply");
            asked(&mut connection);
            assert_eq!(connection.read(&mut [0]).unwrap_or(0), 0);
        });
        let id = zone.issue(&listener);
        zone.head(id);
        assert_eq!(zone.next(id, LONG), Some(FromStream::Ended(Ok(0))));
        let id = zone.issue(&listener);
        zone.net.cancel(id);
        assert_eq!(zone.next(id, Duration::from_millis(5)), None);
        serves.join().expect("the request came");
    }

    // One without an end holds its server up while nobody takes it, and its connection closes as it is given up.
    let server = listener.try_clone().expect("a listener");
    let serves = std::thread::spawn(move || {
        let mut connection = server.accept().expect("a connection").0;
        asked(&mut connection);
        let head = b"HTTP/1.1 200 OK\r\n\r\n";
        connection.write_all(head).expect("the head");
        while connection.write_all(&[b'x'; 65536]).is_ok() {}
    });
    let id = zone.issue(&listener);
    zone.head(id);
    zone.bytes(id, 4 * CAPACITY);
    zone.drop_stream(id);
    assert_eq!(zone.next(id, Duration::from_millis(200)), None);
    serves.join().expect("its connection was closed");
    zone.net.finish();
    println!("net_process_streams: every row holds");
}
