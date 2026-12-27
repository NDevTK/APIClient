//! The zone's DNS client through the sealed DNS socket process, against a nameserver this test runs on loopback: what
//! the nameserver receives (RFC 1035 §4.1 Format's bytes, IDs, source ports, the TCP retry's framing, the retries'
//! timing), and what the client makes of a refusal and of the process's end.
//!
//!   cargo test -p apiclient-net-process --test net_process_dns

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("net_process_dns: the DNS client is Linux's");
}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeSet;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, UdpSocket};
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use apiclient_net::dns_client_sockets::DnsClientSockets;
    use apiclient_net_stack::base::ip_address::IpAddress;
    use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
    use apiclient_net_stack::base::message_loop::MessagePumpForIo;
    use apiclient_net_stack::base::message_loop::loop_clock::LoopClock;
    use apiclient_net_stack::base::message_loop::message_pump::{
        DelayedRunTime, Delegate, NextWorkInfo,
    };
    use apiclient_net_stack::base::net_errors::*;
    use apiclient_net_stack::base::rand_util::rand_int_inclusive;
    use apiclient_net_stack::dns::dns_config::DnsConfig;
    use apiclient_net_stack::dns::dns_session::DnsSession;
    use apiclient_net_stack::dns::dns_transaction::DnsTransactionFactory;
    use apiclient_net_stack::dns::public::dns_protocol;
    use apiclient_net_stack::dns::resolve_context::ResolveContext;
    use apiclient_sandbox::Exit;

    /// The question of `www.example.com`, type A, class IN.
    const QUESTION: &[u8] = b"\x03www\x07example\x03com\x00\x00\x01\x00\x01";
    /// Its answer: a pointer to the name, type A, class IN, TTL 60 and 192.0.2.7.
    const ANSWER: &[u8] = b"\xc0\x0c\x00\x01\x00\x01\x00\x00\x00\x3c\x00\x04\xc0\x00\x02\x07";

    /// One query the nameserver received.
    struct Query {
        from: SocketAddr,
        at: Instant,
        bytes: Vec<u8>,
    }

    impl Query {
        fn id(&self) -> [u8; 2] {
            [self.bytes[0], self.bytes[1]]
        }

        /// The response to it: flags `flags` over QR, RD and RA, and ANSWER where `answered`.
        fn response(&self, flags: u16, answered: bool) -> Vec<u8> {
            let mut out = self.id().to_vec();
            out.extend((0x8180 | flags).to_be_bytes());
            out.extend([0, 1, 0, u8::from(answered), 0, 0, 0, 0]);
            out.extend(QUESTION);
            if answered {
                out.extend(ANSWER);
            }
            out
        }
    }

    /// Chrome 155's query for the question: RD alone, one question, no OPT record.
    fn assert_is_chromes_query(bytes: &[u8]) {
        assert_eq!(
            bytes[2..12],
            [1, 0, 0, 1, 0, 0, 0, 0, 0, 0],
            "the header after the ID"
        );
        assert_eq!(&bytes[12..], QUESTION);
    }

    /// The client: its loop, its process and its session.
    struct Client {
        pump: Rc<MessagePumpForIo>,
        clock: LoopClock,
        sockets: Rc<DnsClientSockets>,
        done: Cell<bool>,
        end: Cell<Instant>,
    }

    impl Delegate for Client {
        fn do_work(&self) -> NextWorkInfo {
            assert!(Instant::now() < self.end.get(), "the lookup never ended");
            self.sockets.take_answers();
            self.clock.run_due_tasks(Instant::now());
            if self.done.get() {
                self.pump.quit();
            }
            let next = self.clock.next_work_info();
            match next.delayed_run_time {
                DelayedRunTime::Max => NextWorkInfo {
                    delayed_run_time: DelayedRunTime::At(self.end.get()),
                    ..next
                },
                _ => next,
            }
        }
        fn do_idle_work(&self) {}
    }

    /// What a lookup ended with: the result and the response's answer count.
    type Ended = (NetError, Option<usize>);

    impl Client {
        fn new() -> Rc<Self> {
            let pump = MessagePumpForIo::new();
            let bin = Path::new(env!("CARGO_BIN_EXE_apiclient-net-process"));
            let sockets =
                DnsClientSockets::spawn(&pump, bin).expect("the DNS socket process starts sealed");
            Rc::new(Self {
                pump,
                clock: LoopClock::new(),
                sockets,
                done: Cell::new(false),
                end: Cell::new(Instant::now()),
            })
        }

        /// Looks www.example.com up at `nameservers`, a new session's; `attempts` each.
        fn look_up(self: &Rc<Self>, nameservers: &[SocketAddr], attempts: i32) -> Ended {
            let config = DnsConfig {
                attempts,
                ..DnsConfig::new(
                    nameservers
                        .iter()
                        .map(|at| match at.ip() {
                            std::net::IpAddr::V4(ip) => {
                                IpEndPoint::new(IpAddress::from_bytes(&ip.octets()), at.port())
                            }
                            std::net::IpAddr::V6(ip) => {
                                IpEndPoint::new(IpAddress::from_bytes(&ip.octets()), at.port())
                            }
                        })
                        .collect(),
                )
            };
            let runner = &self.clock.task_runner;
            let session = DnsSession::new(config, Rc::new(rand_int_inclusive), runner.clone());
            let context = ResolveContext::new(self.sockets.clone(), runner.clone());
            context.invalidate_caches_and_per_session_data(Some(&session));
            let transaction = DnsTransactionFactory::new(session, runner.clone())
                .create_transaction(b"www.example.com", dns_protocol::TYPE_A, context, true);
            let ended = Rc::new(RefCell::new(None));
            let (client, slot) = (self.clone(), ended.clone());
            self.done.set(false);
            self.end.set(Instant::now() + Duration::from_secs(30));
            transaction.start(Box::new(move |rv, response| {
                slot.replace(Some((rv, response.map(|r| r.answer_count()))));
                client.done.set(true);
            }));
            self.pump.run(&**self);
            drop(transaction);
            ended.take().expect("the lookup ended")
        }
    }

    /// A UDP nameserver answering each query with `answer`'s bytes, or nothing, and the queries it received.
    fn nameserver(
        address: &str,
        answer: impl Fn(&Query) -> Option<Vec<u8>> + Send + 'static,
    ) -> (SocketAddr, mpsc::Receiver<Query>) {
        let socket = UdpSocket::bind(address).expect("a loopback nameserver");
        answering(socket, answer)
    }

    /// The same on this socket.
    fn answering(
        socket: UdpSocket,
        answer: impl Fn(&Query) -> Option<Vec<u8>> + Send + 'static,
    ) -> (SocketAddr, mpsc::Receiver<Query>) {
        let at = socket.local_addr().expect("its address");
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0; 1024];
            while let Ok((n, from)) = socket.recv_from(&mut buf) {
                let query = Query {
                    from,
                    at: Instant::now(),
                    bytes: buf[..n].to_vec(),
                };
                if let Some(bytes) = answer(&query) {
                    socket.send_to(&bytes, from).expect("the reply is sent");
                }
                if tx.send(query).is_err() {
                    return;
                }
            }
        });
        (at, rx)
    }

    /// Chrome's query reaches the nameserver and its answer the client; each lookup has an ID and a port of its own.
    fn an_answer_over_udp(client: &Rc<Client>, address: &str) {
        let (at, queries) = nameserver(address, |q| Some(q.response(0, true)));
        let (mut ids, mut ports) = (BTreeSet::new(), BTreeSet::new());
        for _ in 0..24 {
            assert_eq!(client.look_up(&[at], 1), (OK, Some(1)));
            let query = queries.recv().expect("one query");
            assert_is_chromes_query(&query.bytes);
            assert!(query.from.port() >= 1024);
            ids.insert(query.id());
            ports.insert(query.from.port());
        }
        assert!(queries.try_recv().is_err(), "one query each");
        assert!(ids.len() >= 22 && ports.len() >= 22, "{ids:?} {ports:?}");
        // The OS's own ports come from its ephemeral range; a random bind's come from outside it too.
        let range = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range")
            .expect("the ephemeral range");
        let bounds: Vec<u16> = range
            .split_whitespace()
            .map(|n| n.parse().expect("a port"))
            .collect();
        assert!(
            ports.iter().any(|p| !(bounds[0]..=bounds[1]).contains(p)),
            "every port of {ports:?} is in the OS's range {bounds:?}"
        );
    }

    /// A truncated reply is asked again over TCP, the length and the query in two segments. Whether the ID is another.
    fn a_truncated_reply_moves_to_tcp(client: &Rc<Client>) -> bool {
        const TC: u16 = 0x200;
        // Another program may have the number of one's port for the other.
        let both = || {
            let listener = TcpListener::bind("127.0.0.1:0").ok()?;
            Some((UdpSocket::bind(listener.local_addr().ok()?).ok()?, listener))
        };
        let (socket, listener) = std::iter::repeat_with(both)
            .take(100)
            .flatten()
            .next()
            .expect("a port that is free for both");
        let (at, queries) = answering(socket, |q| Some(q.response(TC, false)));
        let server = std::thread::spawn(move || {
            let (mut stream, from) = listener.accept().expect("the TCP retry connects");
            let mut length = [0; 2];
            stream.read_exact(&mut length).expect("the length");
            let mut bytes = vec![0; usize::from(u16::from_be_bytes(length))];
            stream.read_exact(&mut bytes).expect("the query");
            let query = Query {
                from,
                at: Instant::now(),
                bytes,
            };
            let response = query.response(0, true);
            let framed = [&(response.len() as u16).to_be_bytes()[..], &response].concat();
            // Cut inside the length and inside the message, each piece a read of its own.
            for piece in [&framed[..1], &framed[1..20], &framed[20..]] {
                stream.write_all(piece).expect("the reply is sent");
                std::thread::sleep(Duration::from_millis(20));
            }
            // The client closes once it has its answer.
            assert_eq!(stream.read(&mut [0; 8]).expect("the client's end"), 0);
            query
        });
        assert_eq!(client.look_up(&[at], 1), (OK, Some(1)));
        let over_udp = queries.recv().expect("the UDP query");
        let over_tcp = server.join().expect("the TCP exchange");
        assert_is_chromes_query(&over_tcp.bytes);
        over_udp.id() != over_tcp.id()
    }

    /// A silent nameserver is asked again after its fallback period, a second and what the RTT histogram's buckets
    /// round it to. Whether from another socket and with another ID.
    fn a_silent_server_is_asked_again(client: &Rc<Client>) -> bool {
        let (at, queries) = nameserver("127.0.0.1:0", |_| None);
        let start = Instant::now();
        assert_eq!(client.look_up(&[at], 2), (ERR_DNS_TIMED_OUT, None));
        let took = start.elapsed();
        let [first, second] = [(); 2].map(|()| queries.recv().expect("two queries"));
        let is_other = first.id() != second.id() && first.from.port() != second.from.port();
        // The period runs from the first attempt's start, so the gap at the nameserver is short of it by what the
        // first query's way through the process took.
        let gap = second.at - first.at;
        let second = Duration::from_secs(1);
        assert!(
            (second * 9 / 10..second * 2).contains(&gap),
            "asked again after {gap:?}"
        );
        // The second attempt's period is doubled.
        assert!(
            (second * 3..second * 5).contains(&took),
            "ended after {took:?}"
        );
        is_other
    }

    /// A port nothing listens on refuses at once, and the next nameserver answers.
    fn a_refusal_moves_to_the_next_server(client: &Rc<Client>) {
        let closed = UdpSocket::bind("127.0.0.1:0")
            .and_then(|s| s.local_addr())
            .expect("a port, closed");
        assert_eq!(client.look_up(&[closed], 1), (ERR_CONNECTION_REFUSED, None));
        let (at, _queries) = nameserver("127.0.0.1:0", |q| Some(q.response(0, true)));
        let start = Instant::now();
        assert_eq!(client.look_up(&[closed, at], 1), (OK, Some(1)));
        assert!(start.elapsed() < Duration::from_millis(900));
    }

    /// A reply over 512 octets does not fit the UDP read, so the attempt fails.
    fn an_oversized_reply_fails(client: &Rc<Client>) {
        let (at, _queries) = nameserver("127.0.0.1:0", |q| {
            let mut bytes = q.response(0, true);
            bytes.resize(600, 0);
            Some(bytes)
        });
        assert_eq!(client.look_up(&[at], 1), (ERR_MSG_TOO_BIG, None));
    }

    /// Once the process is gone a lookup fails rather than waits, and the reason is kept.
    fn a_process_that_ended_answers_nothing() {
        let client = Client::new();
        let (at, _queries) = nameserver("127.0.0.1:0", |q| Some(q.response(0, true)));
        assert_eq!(client.look_up(&[at], 1), (OK, Some(1)));
        assert_eq!(client.sockets.finish(), Some(Exit::Code(0)));
        let (rv, _) = client.look_up(&[at], 1);
        assert_eq!(rv, ERR_CONNECTION_REFUSED);
        assert!(client.sockets.broken().is_some());
    }

    /// A process killed with a read out fails that attempt at once, not at its fallback period.
    fn a_process_killed_mid_lookup_fails_it() {
        let client = Client::new();
        let (at, _queries) = nameserver("127.0.0.1:0", |q| Some(q.response(0, true)));
        assert_eq!(client.look_up(&[at], 1), (OK, Some(1)));
        let program = *client.sockets.pids().last().expect("it runs");
        let (silent, _queries) = nameserver("127.0.0.1:0", move |_| {
            let killed = std::process::Command::new("kill")
                .args(["-KILL", &program.to_string()])
                .status();
            assert!(killed.expect("kill runs").success());
            None
        });
        let start = Instant::now();
        assert_eq!(client.look_up(&[silent], 1), (ERR_FAILED, None));
        assert!(start.elapsed() < Duration::from_millis(900));
        let why = client.sockets.broken().expect("the process is gone");
        assert!(why.contains("closed its channel"), "{why}");
    }

    pub fn main() {
        apiclient_sandbox::enter_reaper_if_requested();
        let client = Client::new();
        an_answer_over_udp(&client, "127.0.0.1:0");
        if UdpSocket::bind("[::1]:0").is_ok() {
            an_answer_over_udp(&client, "[::1]:0");
        }
        // Two IDs drawn by chance are the same once in 65,536 times.
        let is_new = |ask: fn(&Rc<Client>) -> bool| (0..2).any(|_| ask(&client));
        assert!(is_new(a_truncated_reply_moves_to_tcp), "over TCP");
        assert!(is_new(a_silent_server_is_asked_again), "asked again");
        a_refusal_moves_to_the_next_server(&client);
        an_oversized_reply_fails(&client);
        assert_eq!(client.sockets.broken(), None);
        a_process_that_ended_answers_nothing();
        a_process_killed_mid_lookup_fails_it();
        println!("net_process_dns: ok");
    }
}
