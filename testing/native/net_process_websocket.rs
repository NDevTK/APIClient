//! WebSockets through the sealed network process, from the zone's messages to a loopback server and back: the
//! handshake's bytes as Chrome 159 orders them, messages both ways past one direction's room, the closing handshake,
//! an answer that is no upgrade, and one handshake to a host at a time.
//!
//!   cargo test -p apiclient-net-process --test net_process_websocket

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use apiclient_net::web_socket::{CAPACITY, FromSocket, MessageType, Open};
use apiclient_net::{CredentialState, Header, NetProcess, PrivacyMode};
use apiclient_net_stack::websockets::websocket_basic_handshake_stream::compute_sec_websocket_accept;
use apiclient_net_stack::websockets::websocket_frame::*;
use apiclient_net_stack::websockets::websocket_frame_parser::WebSocketFrameParser;
use apiclient_sandbox::pump::{Next, Pump};

/// The server's end of one connection, past its request's head.
struct Accepted {
    stream: TcpStream,
    head: String,
}

fn accept(listener: &TcpListener) -> Accepted {
    let (mut stream, _) = listener.accept().expect("the process's connection");
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).expect("the request's head");
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).expect("the head is ASCII");
    Accepted { stream, head }
}

impl Accepted {
    fn field(&self, name: &str) -> &str {
        self.head
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name}: ")))
            .unwrap_or_else(|| panic!("no {name} in {}", self.head))
    }

    /// Answers with the upgrade, `fields` among it, and `after` in the same bytes.
    fn upgrade(&mut self, fields: &str, after: &[u8]) {
        let accept = compute_sec_websocket_accept(self.field("Sec-WebSocket-Key"));
        let head = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Accept: {accept}\r\n{fields}\r\n"
        );
        self.stream
            .write_all(&[head.as_bytes(), after].concat())
            .expect("the process reads");
    }

    /// The next `count` frames, each its first byte and its unmasked payload.
    fn frames(&mut self, count: usize) -> Vec<(u8, Vec<u8>)> {
        let mut parser = WebSocketFrameParser::default();
        let mut frames: Vec<(u8, WebSocketMaskingKey, Vec<u8>)> = Vec::new();
        let mut whole = 0;
        let mut buf = [0; 65536];
        while whole < count {
            let n = self.stream.read(&mut buf).expect("the process's frames");
            assert_ne!(n, 0, "the process ended the connection inside a frame");
            let mut chunks = Vec::new();
            parser.decode(&buf[..n], &mut chunks).expect("well-formed");
            for chunk in chunks {
                if let Some(h) = chunk.header {
                    let first = u8::from(h.is_final) << 7 | u8::from(h.reserved1) << 6 | h.opcode;
                    frames.push((first, h.masking_key.expect("masked"), Vec::new()));
                }
                let last = frames
                    .last_mut()
                    .expect("a frame's first chunk has its head");
                last.2.extend_from_slice(&chunk.payload);
                whole += usize::from(chunk.final_chunk);
            }
        }
        frames
            .into_iter()
            .map(|(first, key, mut payload)| {
                mask_websocket_frame_payload(&key, &mut payload);
                (first, payload)
            })
            .collect()
    }
}

/// The zone: the network process and the pump it is served by.
struct Zone {
    pump: Pump,
    net: NetProcess,
    /// What came while something else was waited for.
    told: Vec<(u64, FromSocket)>,
}

impl Zone {
    fn open(&mut self, url: &str, protocols: &[&str]) -> u64 {
        let headers = [
            ("Pragma", "no-cache"),
            ("Cache-Control", "no-cache"),
            ("User-Agent", "test"),
            ("Upgrade", "websocket"),
            ("Origin", "http://a.test"),
            ("Sec-WebSocket-Version", "13"),
            ("Accept-Encoding", "gzip, deflate, br, zstd"),
        ];
        let open = Open {
            partition: "http://a.test".to_owned(),
            privacy_mode: PrivacyMode::Disabled,
            url: url.to_owned(),
            headers: headers
                .iter()
                .map(|(name, value)| Header {
                    name: name.as_bytes().to_vec(),
                    value: value.as_bytes().to_vec(),
                })
                .collect(),
            protocols: protocols.iter().map(|p| (*p).to_owned()).collect(),
            proxy: None,
            spaces: apiclient_net::address_space::Spaces::ALL,
        };
        self.net
            .open_socket(open, CredentialState::Credentialed)
            .expect("the process is up")
    }

    /// Serves the process until that moment, or until something came. Whether it did.
    fn serves(&mut self, until: Instant) -> bool {
        match self.pump.next_any(Some(until)) {
            Some(Next::Peer(id, event)) => {
                assert_eq!(Some(id), self.net.peer_id());
                assert!(self.net.take(event).is_empty(), "no send is out");
            }
            Some(Next::Woken) => self.net.connected(),
            _ => return false,
        }
        self.told.extend(self.net.take_socket_events());
        true
    }

    /// The events up to the first that `ends` accepts.
    fn until(&mut self, ends: impl Fn(&FromSocket) -> bool) -> Vec<(u64, FromSocket)> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.told.iter().any(|(_, e)| ends(e)) {
            assert!(self.serves(deadline), "told only {:?}", self.told);
        }
        std::mem::take(&mut self.told)
    }

    /// What the server's end comes to, which waits for the process: what the zone told that leaves as the pump runs.
    fn while_served<T: Send + 'static>(&mut self, work: impl FnOnce() -> T + Send + 'static) -> T {
        let works = std::thread::spawn(work);
        while !works.is_finished() {
            self.serves(Instant::now() + Duration::from_millis(10));
        }
        works.join().expect("the server's end")
    }

    fn frames(&mut self, mut server: Accepted, count: usize) -> (Accepted, Vec<(u8, Vec<u8>)>) {
        self.while_served(move || {
            let frames = server.frames(count);
            (server, frames)
        })
    }
}

fn text(events: &[(u64, FromSocket)]) -> Vec<u8> {
    events
        .iter()
        .filter_map(|(_, e)| match e {
            FromSocket::Frame { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

const DEFLATE: &str = "Sec-WebSocket-Extensions: permessage-deflate\r\n";

fn messages(zone: &mut Zone, listener: &TcpListener, port: u16) {
    let id = zone.open(&format!("ws://127.0.0.1:{port}/chat?x=1"), &["a", "b"]);
    let (gives, server) = mpsc::channel();
    let listener = listener.try_clone().expect("a listener");
    std::thread::spawn(move || {
        let mut c = accept(&listener);
        c.upgrade(
            &format!(
                "Sec-WebSocket-Protocol: b\r\nSet-Cookie: a=1\r\nset-cookie: b=2\r\n{DEFLATE}"
            ),
            b"\x81\x05early",
        );
        gives.send(c).expect("the test waits");
    });
    let told = zone.until(|e| matches!(e, FromSocket::Frame { .. }));
    assert_eq!(
        told[0],
        (
            id,
            FromSocket::Opened {
                protocol: "b".to_owned(),
                extensions: "permessage-deflate".to_owned(),
                cookies: vec![b"a=1".to_vec(), b"b=2".to_vec()],
            }
        )
    );
    assert_eq!(text(&told), b"early");
    let server = server.recv().expect("the server's end");
    let key = server.field("Sec-WebSocket-Key").to_owned();
    assert_eq!(
        server.head,
        format!(
            "GET /chat?x=1 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: Upgrade\r\nPragma: no-cache\r\n\
             Cache-Control: no-cache\r\nUser-Agent: test\r\nUpgrade: websocket\r\nOrigin: http://a.test\r\n\
             Sec-WebSocket-Version: 13\r\nAccept-Encoding: gzip, deflate, br, zstd\r\nSec-WebSocket-Key: {key}\r\n\
             Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n\
             Sec-WebSocket-Protocol: a, b\r\n\r\n"
        )
    );

    // What Chrome 159 sends for these three.
    let send = |zone: &mut Zone, kind, bytes: &[u8]| {
        zone.net.send_on_socket(id, kind, true, bytes.to_vec());
    };
    send(zone, MessageType::Text, b"hello hello hello hello");
    send(zone, MessageType::Binary, &[1, 2, 3]);
    send(zone, MessageType::Text, b"");
    let (server, frames) = zone.frames(server, 3);
    assert_eq!(
        frames,
        [
            (
                0xc1,
                b"\xca\x48\xcd\xc9\xc9\x57\xc8\x40\x27\x01\x00".to_vec()
            ),
            (0xc2, b"\x62\x64\x62\x06\x00".to_vec()),
            (0xc1, b"\x00".to_vec()),
        ]
    );

    // A message of three rooms comes as the zone takes it.
    let long = vec![b'x'; 3 * CAPACITY];
    let mut frame = vec![0x82, 0x7f];
    frame.extend_from_slice(&(long.len() as u64).to_be_bytes());
    frame.extend_from_slice(&long);
    let mut writer = server.stream.try_clone().expect("a stream");
    let writes = std::thread::spawn(move || writer.write_all(&frame).expect("the process reads"));
    let mut got = 0;
    while got < long.len() {
        let taken = text(&zone.until(|e| matches!(e, FromSocket::Frame { .. }))).len();
        got += taken;
        zone.net.socket_taken(id, taken as u64);
    }
    assert_eq!(got, long.len());
    writes.join().expect("the server wrote it all");

    zone.net.close_socket(id, 3001, "why".to_owned());
    let (mut server, frames) = zone.frames(server, 1);
    assert_eq!(frames, [(0x88, b"\x0b\xb9why".to_vec())]);
    server
        .stream
        .write_all(b"\x88\x05\x0b\xb9why")
        .expect("the process reads");
    drop(server);
    let told = zone.until(|e| matches!(e, FromSocket::Dropped { .. }));
    assert_eq!(
        told.last(),
        Some(&(
            id,
            FromSocket::Dropped {
                was_clean: true,
                code: 3001,
                reason: "why".to_owned()
            }
        ))
    );
}

/// The second handshake to the host waits for the first's end, which here is a refusal; it then opens and is dropped.
fn refused_then_dropped(zone: &mut Zone, listener: &TcpListener, port: u16) {
    let url = format!("ws://127.0.0.1:{port}/");
    let first = zone.open(&url, &[]);
    let second = zone.open(&url, &[]);
    let (gives, server) = mpsc::channel();
    let listener = listener.try_clone().expect("a listener");
    std::thread::spawn(move || {
        let mut one = accept(&listener);
        std::thread::sleep(Duration::from_millis(50));
        listener.set_nonblocking(true).expect("a listener");
        assert!(listener.accept().is_err(), "a second handshake at once");
        listener.set_nonblocking(false).expect("a listener");
        one.stream
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
            .expect("the process reads");
        let mut two = accept(&listener);
        two.upgrade("", b"");
        gives.send(two).expect("the test waits");
    });
    let told = zone.until(|e| matches!(e, FromSocket::Opened { .. }));
    let message = "Error during WebSocket handshake: Unexpected response code: 403".to_owned();
    assert_eq!(told[0], (first, FromSocket::Failed { message }));
    assert_eq!(told[1].0, second);
    let mut server = server.recv().expect("the server's end");
    zone.net.drop_socket(second);
    let rest = zone.while_served(move || {
        let mut rest = Vec::new();
        server.stream.read_to_end(&mut rest).expect("the end");
        rest
    });
    assert_eq!(rest, b"", "a dropped WebSocket sends no close frame");
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let pump = Pump::new();
    let bin = Path::new(env!("CARGO_BIN_EXE_apiclient-net-process"));
    let net = NetProcess::spawn(&pump, bin, &[]).expect("the network process starts sealed");
    let mut zone = Zone {
        pump,
        net,
        told: Vec::new(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let port = listener.local_addr().expect("its address").port();
    messages(&mut zone, &listener, port);
    refused_then_dropped(&mut zone, &listener, port);
    zone.net.finish();
    println!("net_process_websocket: every row holds");
}
