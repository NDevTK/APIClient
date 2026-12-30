//! Local Network Access through the sealed network process: a request and a WebSocket that may reach the web alone, whose server is on this machine,
//! wait at their connection, which has no byte of them. The zone hears where they are, and has them go on or gives them up; a kept connection is
//! no way around that. The control is a request that may go there, which nobody is asked about.
//!
//!   cargo test -p apiclient-net-process --test net_process_reaches

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use apiclient_net::address_space::{Space, Spaces};
use apiclient_net::web_socket::{FromSocket, Open};
use apiclient_net::{CredentialState, NetProcess, PrivacyMode, Reply, Request, RequestPriority};
use apiclient_sandbox::pump::{Next, Pump};

const CREDENTIALS: CredentialState = CredentialState::Credentialed;

struct Zone {
    pump: Pump,
    net: NetProcess,
    listener: TcpListener,
    replies: Vec<(u64, Reply)>,
}

impl Zone {
    fn address(&self) -> String {
        self.listener.local_addr().expect("its address").to_string()
    }

    fn sends(&mut self, spaces: Spaces) -> u64 {
        let request = Request {
            method: "HEAD".into(),
            url: format!("http://{}/", self.address()),
            headers: vec![],
            body: None,
            priority: RequestPriority::Medium,
            priority_incremental: false,
        };
        let how = (false, spaces);
        let net = &mut self.net;
        let id = net.send("p", PrivacyMode::Disabled, &request, CREDENTIALS, how);
        id.expect("issued")
    }

    /// Goes on for so long, or until `ends` says something.
    fn until<T>(&mut self, long: Duration, ends: impl Fn(&mut Zone) -> Option<T>) -> Option<T> {
        let until = Instant::now() + long;
        loop {
            if let Some(end) = ends(self) {
                return Some(end);
            }
            match self.pump.next_any(Some(until)).expect("a peer") {
                Next::Peer(_, event) => {
                    let answers = self.net.take(event).into_iter();
                    let replies = answers.map(|(id, answer)| (id, answer.expect("a reply")));
                    self.replies.extend(replies);
                }
                Next::Woken => self.net.connected(),
                Next::Due => return None,
                Next::Stop => panic!("nobody stops the test"),
            }
        }
    }

    fn asks(&mut self, id: u64) {
        let asked = self.until(LONG, |zone| zone.net.take_asked().pop());
        assert_eq!(asked, Some((id, Space::Loopback)));
    }

    fn reply(&mut self, id: u64) {
        let (of, reply) = self.until(LONG, |zone| zone.replies.pop()).expect("one");
        assert_eq!((of, reply.status, reply.space), (id, 200, Space::Loopback));
        assert!(self.net.take_asked().is_empty());
    }
}

const LONG: Duration = Duration::from_secs(20);

/// Nothing came of the request.
fn is_silent(connection: &mut TcpStream) {
    let short = Some(Duration::from_millis(200));
    connection.set_read_timeout(short).expect("a timeout");
    let read = connection.read(&mut [0]);
    let kind = read.expect_err("a byte came of it").kind();
    let is_late = [ErrorKind::WouldBlock, ErrorKind::TimedOut].contains(&kind);
    assert!(is_late, "{kind:?}");
    connection.set_read_timeout(None).expect("no timeout");
}

/// Reads one request and answers it with a head alone, as one of HEAD has it.
fn answers(connection: &mut TcpStream) {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        connection.read_exact(&mut byte).expect("the request");
        head.push(byte[0]);
    }
    let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n";
    connection.write_all(reply).expect("the reply");
}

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
        listener: TcpListener::bind("127.0.0.1:0").expect("a loopback listener"),
        replies: Vec::new(),
    };
    let web = Spaces::from(Space::Public);

    let id = zone.sends(web);
    zone.asks(id);
    let mut connection = zone.listener.accept().expect("a connection").0;
    is_silent(&mut connection);
    zone.net.goes_on(id);
    answers(&mut connection);
    zone.reply(id);

    // The same over the connection that is kept by now, given up.
    let id = zone.sends(web);
    zone.asks(id);
    is_silent(&mut connection);
    zone.net.cancel(id);

    let id = zone.sends(Spaces::ALL);
    zone.listener.set_nonblocking(true).expect("a listener");
    let server = zone.listener.try_clone().expect("a listener");
    // The connection of the one that was given up may serve, or another.
    let serves = std::thread::spawn(move || {
        let until = Instant::now() + LONG;
        let short = Some(Duration::from_millis(20));
        connection.set_read_timeout(short).expect("a timeout");
        while Instant::now() < until {
            if matches!(connection.peek(&mut [0]), Ok(1)) {
                return answers(&mut connection);
            }
            if let Ok((mut other, _)) = server.accept() {
                other.set_nonblocking(false).expect("a connection");
                return answers(&mut other);
            }
        }
        panic!("the control never came");
    });
    zone.reply(id);
    serves.join().expect("it answered");

    let open = Open {
        partition: "p".to_owned(),
        privacy_mode: PrivacyMode::Disabled,
        url: format!("ws://{}/", zone.address()),
        headers: Vec::new(),
        protocols: Vec::new(),
        proxy: None,
        spaces: web,
    };
    let id = zone.net.open_socket(open, CREDENTIALS).expect("it opens");
    zone.asks(id);
    zone.net.fail_socket(id, "no leave");
    let events = zone.net.take_socket_events();
    let message = "no leave".to_owned();
    assert_eq!(events, [(id, FromSocket::Failed { message })]);
    assert!(
        zone.until(Duration::from_millis(200), |zone| zone
            .net
            .take_socket_events()
            .pop())
            .is_none()
    );
    zone.net.finish();
    println!("net_process_reaches: every row holds");
}
