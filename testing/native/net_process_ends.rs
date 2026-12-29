//! The zone against network processes that break the conversation: one that closes its channel and sleeps
//! fails the send that was out and ends within the pump's bound, and one that never answers holds no other
//! network process. A stand-in that answers two sends in the reverse of their order is taken at its word, each
//! answer completing its own send. The broker's rows: an honest stand-in asks a connection for its send, is
//! handed a socket the zone connected to the send's peer, writes to it, and exits when its channel closes (the
//! control); a stand-in asking a connection for a send that is not out is no longer trusted (armed); one that serves a send over
//! another connection while its own is being made, and ends the job of that, is handed none for it, and goes on with the next. A body of
//! hundreds of UploadChunk messages crosses to a stand-in that joins them and echoes it, whole. One that ends has another in its place
//! at the next send. The stand-ins
//! are this binary, started in the network role.
//!
//!   cargo test -p apiclient-net --test net_process_ends

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

use apiclient_net::address_space::Space;
use apiclient_net::load_timing::LoadTiming;
use apiclient_net::protocol::{ConnectCause, FromProcess, MessageReader, ToProcess, UploadBodies};
use apiclient_net::{
    Header, MAX_URL_CHARS, NetProcess, PrivacyMode, Protocol, Reply, Request, SendError,
};
use apiclient_sandbox::pump::Pump;
use apiclient_sandbox::socket::Inbox;
use apiclient_sandbox::{Channel, END_GRACE, Exit, Role, lockdown};

const MODE: &str = "--stand-in";

/// A stand-in, started as `<me> --stand-in <mode>`. The zone's first message, Configure, reaches every stand-in
/// that reads its channel, which passes over it.
fn stand_in(mode: &str) -> ! {
    let mut locked = lockdown(Role::Network, &[]);
    let chan = locked.channel();
    match mode {
        "close-sleep" => chan.close(),
        "silent" => {}
        "reorder" => {
            let mut frames = MessageReader::new(&chan);
            let mut ids = Vec::new();
            while ids.len() < 2 {
                let p = frames
                    .read_message()
                    .expect("the zone's channel reads")
                    .expect("the zone sends two sends")
                    .expect("well formed");
                let m = ToProcess::decode(&p).expect("a message decodes");
                if matches!(m, ToProcess::Configure { .. }) {
                    continue;
                }
                let ToProcess::Send { id, .. } = m else {
                    panic!("the reordering stand-in takes sends only");
                };
                ids.push(id);
            }
            for id in ids.into_iter().rev() {
                let error = SendError::Network(format!("stand-in answer {id}"));
                (&chan)
                    .write_all(&FromProcess::Error { id, error }.encode())
                    .expect("the zone's channel writes");
            }
            while frames
                .read_message()
                .expect("the zone's channel reads")
                .is_some()
            {}
            std::process::exit(0);
        }
        "honest" | "stray-connect" => {
            let inbox = std::rc::Rc::new(std::cell::RefCell::new(Inbox::default()));
            let reader = Receiving {
                chan: &chan,
                inbox: inbox.clone(),
            };
            let mut frames = MessageReader::new(reader);
            let mut asks = 0;
            while let Some(p) = frames.read_message().expect("the zone's channel reads") {
                let p = p.expect("well formed");
                match ToProcess::decode(&p).expect("a message decodes") {
                    ToProcess::Configure { .. } => {}
                    ToProcess::Send { id, .. } => {
                        asks = if mode == "honest" { id } else { id + 1000 };
                        (&chan)
                            .write_all(
                                &FromProcess::Connect {
                                    job: 1,
                                    send: asks,
                                    cause: ConnectCause::Job,
                                }
                                .encode(),
                            )
                            .expect("the zone's channel writes");
                    }
                    ToProcess::UploadChunk { .. } => panic!("the broker's rows send no body"),
                    ToProcess::RestartWithAuth { .. }
                    | ToProcess::ProxyAuthFailed { .. }
                    | ToProcess::CancelAuth { .. } => {
                        panic!("the broker's rows make no tunnel")
                    }
                    ToProcess::Cancel { .. } => panic!("the broker's rows give up no send"),
                    ToProcess::GoesOn { .. } => panic!("the broker's rows go anywhere"),
                    ToProcess::ClosesIdle => panic!("the broker's rows lock no site"),
                    ToProcess::Taken { .. } => panic!("the broker's rows have no body streamed"),
                    ToProcess::Socket { .. } => panic!("the broker's rows open no WebSocket"),
                    ToProcess::Resolved { job } => assert_eq!(job, 1, "the job that asked"),
                    ToProcess::Connected { job, socket } => {
                        assert_eq!(job, 1, "the job that asked");
                        let id = asks;
                        // The handed socket is non-blocking, and a fresh one takes four bytes at once.
                        inbox
                            .borrow_mut()
                            .take(&socket.expect("the zone connected the send's peer").socket)
                            .write_all(b"ping")
                            .expect("the handed socket writes");
                        let error = SendError::Network("handed".to_owned());
                        (&chan)
                            .write_all(&FromProcess::Error { id, error }.encode())
                            .expect("the zone's channel writes");
                    }
                }
            }
            std::process::exit(0);
        }
        "served-meanwhile" => {
            let inbox = std::rc::Rc::new(std::cell::RefCell::new(Inbox::default()));
            let mut frames = MessageReader::new(Receiving {
                chan: &chan,
                inbox: inbox.clone(),
            });
            let say = |said: Vec<u8>| {
                let mut chan = &chan;
                chan.write_all(&said).expect("the zone's channel writes");
            };
            // The send served meanwhile by its own number for a job, and one that is handed its connection.
            let (mut served, mut waits) = (None, None);
            let asks = |id| FromProcess::Connect {
                job: id,
                send: id,
                cause: ConnectCause::Job,
            };
            while let Some(p) = frames.read_message().expect("the zone's channel reads") {
                match ToProcess::decode(&p.expect("well formed")).expect("a message decodes") {
                    ToProcess::Configure { .. } => {}
                    ToProcess::Send { id, .. } if served.is_none() => {
                        served = Some(id);
                        // In one piece, so that the zone reads the answer before the connection can be there.
                        let error = SendError::Network("served".to_owned());
                        let answer = FromProcess::Error { id, error };
                        let ended = FromProcess::JobEnded { job: id };
                        say([asks(id).encode(), answer.encode(), ended.encode()].concat());
                    }
                    ToProcess::Send { id, .. } => {
                        waits = Some(id);
                        say(asks(id).encode());
                    }
                    ToProcess::Resolved { job } => assert_ne!(served, Some(job), "it is over"),
                    ToProcess::Connected { job: id, socket } => {
                        assert_eq!(waits, Some(id), "the job of the other is over");
                        let socket = socket.expect("the zone connected the send's peer").socket;
                        let mut socket = inbox.borrow_mut().take(&socket);
                        socket.write_all(b"ping").expect("the handed socket writes");
                        let error = SendError::Network("handed".to_owned());
                        say(FromProcess::Error { id, error }.encode());
                    }
                    m => panic!("the stand-in served meanwhile takes no {m:?}"),
                }
            }
            std::process::exit(0);
        }
        "ends-at-delete" => {
            let mut frames = MessageReader::new(&chan);
            let mut count = 0;
            while let Some(p) = frames.read_message().expect("the zone's channel reads") {
                match ToProcess::decode(&p.expect("well formed")).expect("a message decodes") {
                    ToProcess::Configure { .. } => count = 1,
                    ToProcess::Send { request, .. } if request.method == "DELETE" => {
                        std::process::exit(7);
                    }
                    ToProcess::Send { id, request, .. } if request.method == "GET" => {
                        assert_eq!(count, 1, "each is told its settings first");
                        let error = SendError::Network("alive".to_owned());
                        (&chan)
                            .write_all(&FromProcess::Error { id, error }.encode())
                            .expect("the zone's channel writes");
                    }
                    ToProcess::Send { .. } => {}
                    m => panic!("the stand-in that ends takes no {m:?}"),
                }
            }
            std::process::exit(0);
        }
        "echo-body" => {
            let mut frames = MessageReader::new(&chan);
            let mut bodies = UploadBodies::default();
            let mut chunks = 0;
            while let Some(p) = frames.read_message().expect("the zone's channel reads") {
                let (id, body) =
                    match ToProcess::decode(&p.expect("well formed")).expect("a message decodes") {
                        ToProcess::Configure { .. } => continue,
                        ToProcess::Send {
                            id,
                            body_length: Some(length),
                            ..
                        } => {
                            bodies.expect(id, length, ());
                            continue;
                        }
                        ToProcess::UploadChunk { id, bytes, last } => {
                            chunks += 1;
                            match bodies.chunk(id, bytes, last) {
                                Some(((), body)) => (id, body),
                                None => continue,
                            }
                        }
                        m => panic!("the echoing stand-in takes sends with bodies only, not {m:?}"),
                    };
                let reply = Reply {
                    status: 200,
                    protocol: Protocol::Http11,
                    headers: vec![Header {
                        name: b"x-chunks".to_vec(),
                        value: chunks.to_string().into_bytes(),
                    }],
                    status_text: vec![],
                    body,
                    timing: LoadTiming::default(),
                    encoded_length: 0,
                    space: Space::Public,
                };
                chunks = 0;
                (&chan)
                    .write_all(&FromProcess::Reply { id, reply }.encode())
                    .expect("the zone's channel writes");
            }
            std::process::exit(0);
        }
        m => panic!("no stand-in mode {m}"),
    }
    std::thread::sleep(Duration::from_secs(3600));
    panic!("a stand-in slept an hour");
}

/// The channel as a byte stream whose reads keep the sockets that arrive beside the bytes.
struct Receiving<'a> {
    chan: &'a Channel,
    inbox: std::rc::Rc<std::cell::RefCell<Inbox>>,
}

impl Read for Receiving<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.chan.read_receiving(buf, &mut self.inbox.borrow_mut())
    }
}

/// Issues a send to a loopback listener in the stand-in `net` and answers its answer and what the listener read.
fn send_to_listener(net: &mut NetProcess) -> (apiclient_net::Answer, Vec<u8>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let port = l.local_addr().expect("its address").port();
    // localhost is one of Chrome's implicit proxy bypasses, so the send goes direct whatever the environment.
    net.endpoint_for_test("p", &format!("localhost:{port}:127.0.0.1"));
    let request = Request {
        method: "GET".into(),
        url: format!("https://localhost:{port}/"),
        headers: vec![],
        body: None,
        priority: apiclient_net::RequestPriority::Medium,
        priority_incremental: true,
    };
    let id = net
        .issue(
            "p",
            PrivacyMode::Disabled,
            &request,
            apiclient_net::CredentialState::Credentialed,
        )
        .expect("a live process takes a send");
    let done = net.next_answers();
    assert!(
        done.len() == 1 && done[0].0 == id,
        "the one send out is answered"
    );
    l.set_nonblocking(true).expect("a non-blocking listener");
    let mut read = Vec::new();
    if let Ok((c, _)) = l.accept() {
        c.set_nonblocking(false).expect("a blocking connection");
        c.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a read timeout");
        // One that the zone made for nobody may still stand, and says nothing.
        match c.take(4).read_to_end(&mut read) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            r => drop(r.expect("the stand-in's bytes")),
        }
    }
    (done.into_iter().next().expect("one answer").1, read)
}

fn spawn(pump: &Pump, mode: &str) -> NetProcess {
    let me = std::env::current_exe().expect("this binary's path");
    NetProcess::spawn_with_args_for_test(pump, &me, &[], &[OsStr::new(MODE), OsStr::new(mode)])
        .unwrap_or_else(|r| panic!("{}", r.0))
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == MODE {
        stand_in(&args[2]);
    }
    let pump = Pump::new();

    // The broker's control: the honest stand-in writes through the socket the zone connected for its send.
    let mut honest = spawn(&pump, "honest");
    let (answer, read) = send_to_listener(&mut honest);
    assert_eq!(answer, Err(SendError::Network("handed".into())));
    assert_eq!(
        read, b"ping",
        "the listener reads what the stand-in wrote on its handed socket"
    );
    assert_eq!(honest.finish(), Exit::Code(0));
    // Armed: a connection asked for a send that is not out breaks the process, and no connection is made.
    let mut stray = spawn(&pump, "stray-connect");
    let (answer, read) = send_to_listener(&mut stray);
    match answer {
        Err(SendError::Network(why)) => {
            assert!(why.contains("which is no send that is out"), "{why}")
        }
        r => panic!("a stray connection was answered {r:?}"),
    }
    assert!(
        read.is_empty(),
        "the zone connected nothing for a send that is not out"
    );
    drop(stray);

    // A send served over another connection while its own was being made is answered, and the process goes on with the next.
    let mut served = spawn(&pump, "served-meanwhile");
    let (answer, _) = send_to_listener(&mut served);
    assert_eq!(answer, Err(SendError::Network("served".into())));
    let (answer, read) = send_to_listener(&mut served);
    assert_eq!(answer, Err(SendError::Network("handed".into())));
    assert_eq!(read, b"ping");
    assert_eq!(served.finish(), Exit::Code(0));

    // A process that closed its channel and sleeps fails the send, and is killed once its grace runs out.
    let t = Instant::now();
    let request = Request {
        method: "GET".into(),
        url: "https://example.com/".into(),
        headers: vec![],
        body: None,
        priority: apiclient_net::RequestPriority::Medium,
        priority_incremental: true,
    };
    let mut closed = spawn(&pump, "close-sleep");
    let id = closed
        .issue(
            "https://example.com",
            PrivacyMode::Disabled,
            &request,
            apiclient_net::CredentialState::Credentialed,
        )
        .expect("a live process takes a send");
    let done = closed.next_answers();
    assert!(
        done.len() == 1 && done[0].0 == id,
        "the one send out is answered"
    );
    match done.into_iter().next().expect("one answer").1 {
        Err(SendError::Network(why)) => assert!(
            why.starts_with("the network process ended")
                && why.ends_with("(the network process ended: Killed)"),
            "{why}"
        ),
        r => panic!("a closed network process answered {r:?}"),
    }
    assert!(t.elapsed() >= END_GRACE, "killed before its grace");

    // Answers arriving in the reverse of the sends' order each complete their own send. Both sends' URLs are
    // MAX_URL_CHARS long, the longest Chrome sends; one character more is refused before anything is sent.
    let mut reorder = spawn(&pump, "reorder");
    let at_limit = |extra: usize| {
        let mut url = String::from("https://example.com/?");
        url.extend(std::iter::repeat_n('a', MAX_URL_CHARS - url.len() + extra));
        Request {
            url,
            ..request.clone()
        }
    };
    match reorder.issue(
        "p",
        PrivacyMode::Disabled,
        &at_limit(1),
        apiclient_net::CredentialState::Credentialed,
    ) {
        Err(SendError::Refused(why)) => assert!(why.contains("url::kMaxURLChars"), "{why}"),
        r => panic!("a URL over url::kMaxURLChars was issued: {r:?}"),
    }
    assert_eq!(reorder.outstanding(), 0, "a refused send is not out");
    let first = reorder
        .issue(
            "p",
            PrivacyMode::Disabled,
            &at_limit(0),
            apiclient_net::CredentialState::Credentialed,
        )
        .expect("a live process takes a send");
    let second = reorder
        .issue(
            "p",
            PrivacyMode::Disabled,
            &at_limit(0),
            apiclient_net::CredentialState::Credentialed,
        )
        .expect("a live process takes a send");
    let mut order = Vec::new();
    while reorder.outstanding() > 0 {
        for (id, a) in reorder.next_answers() {
            assert_eq!(a, Err(SendError::Network(format!("stand-in answer {id}"))));
            order.push(id);
        }
    }
    assert_eq!(order, [second, first]);
    assert_eq!(reorder.finish(), Exit::Code(0));

    // A body of 1 MiB and 7 bytes crosses as 257 UploadChunk messages of at most 4096 bytes, which the stand-in
    // joins and echoes; an empty body crosses as one empty last chunk.
    let mut echo = spawn(&pump, "echo-body");
    echo.set_upload_chunk_for_test(4096);
    let body: Vec<u8> = (0..(1 << 20) + 7u32).map(|i| (i % 251) as u8).collect();
    for (body, chunks) in [(body, "257"), (vec![], "1")] {
        let id = echo
            .issue(
                "p",
                PrivacyMode::Disabled,
                &Request {
                    method: "POST".into(),
                    body: Some(body.clone()),
                    ..request.clone()
                },
                apiclient_net::CredentialState::Credentialed,
            )
            .expect("a live process takes a send");
        let done = echo.next_answers();
        assert!(
            done.len() == 1 && done[0].0 == id,
            "the one send out is answered"
        );
        let reply = done
            .into_iter()
            .next()
            .expect("one answer")
            .1
            .expect("the echo");
        assert_eq!(
            reply.headers[0].value,
            chunks.as_bytes(),
            "the chunks the stand-in read"
        );
        assert!(
            reply.body == body,
            "the echoed body of {} bytes differs",
            body.len()
        );
    }
    assert_eq!(echo.finish(), Exit::Code(0));

    // A process that ends fails what was out, and the next send is another process's.
    let mut ends = spawn(&pump, "ends-at-delete");
    let send = |net: &mut NetProcess, method: &str| {
        let request = Request {
            method: method.into(),
            ..request.clone()
        };
        let credentials = apiclient_net::CredentialState::Credentialed;
        let id = net.issue("p", PrivacyMode::Disabled, &request, credentials);
        id.expect("there is a process each time")
    };
    for _ in 0..2 {
        let first = ends.peer_id();
        let out = [send(&mut ends, "PUT"), send(&mut ends, "DELETE")];
        let failed = ends.next_answers();
        assert_eq!([failed[0].0, failed[1].0], out);
        for (_, answer) in failed {
            match answer {
                Err(SendError::Network(why)) => assert!(why.contains("Code(7)"), "{why}"),
                answer => panic!("a process that ended answered {answer:?}"),
            }
        }
        assert_eq!(ends.peer_id(), None);
        let next = send(&mut ends, "GET");
        assert_ne!(ends.peer_id(), first);
        let alive = Err(SendError::Network("alive".into()));
        assert_eq!(ends.next_answers(), [(next, alive)]);
    }
    assert_eq!(ends.finish(), Exit::Code(0));

    // A process that never answers holds no other network process.
    let silent = spawn(&pump, "silent");
    let mut honest = spawn(&pump, "honest");
    let (answer, _) = send_to_listener(&mut honest);
    assert_eq!(answer, Err(SendError::Network("handed".into())));
    assert_eq!(honest.finish(), Exit::Code(0));
    drop(silent);
    println!("net_process_ends: every row holds");
}
