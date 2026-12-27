//! Connections of several sends through the sealed network process, made beside each other over loopback, where a listener whose queue is
//! full drops each SYN: the kernel sends one again after a second, as over a network that lost it.
//!
//! A server that takes no connection holds no other server's send up; the one send to it has a second connection beside the first after
//! 250 ms (TransportClientSocketPool's backup job); and a send that comes to nothing has its answer once the server takes one.
//!
//!   cargo test -p apiclient-net-process --test net_process_connects

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    apiclient_check::install();
    #[cfg(target_os = "linux")]
    rows::run();
}

#[cfg(target_os = "linux")]
mod rows {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::os::fd::AsRawFd;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use apiclient_net::{
        CredentialState, NetProcess, PrivacyMode, Reply, Request, RequestPriority,
    };
    use apiclient_sandbox::pump::Pump;

    unsafe extern "C" {
        fn listen(fd: i32, backlog: i32) -> i32;
    }

    /// A listener whose queue of one is full, with what fills it.
    fn full() -> (TcpListener, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        // SAFETY: the descriptor is a listening socket of this process, whose queue this call sizes.
        assert_eq!(unsafe { listen(listener.as_raw_fd(), 0) }, 0);
        let address = listener.local_addr().expect("its address");
        let fills = TcpStream::connect(address).expect("the queue has room for one");
        (listener, fills)
    }

    /// Answers one request on a connection that a listener took.
    fn answers(mut connection: TcpStream) {
        let mut head = Vec::new();
        let mut byte = [0];
        while !head.ends_with(b"\r\n\r\n") {
            connection.read_exact(&mut byte).expect("the request");
            head.push(byte[0]);
        }
        let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
        connection.write_all(reply).expect("the reply");
    }

    fn issue(net: &mut NetProcess, listener: &TcpListener) -> u64 {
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
        let id = net.issue("p", PrivacyMode::Disabled, &request, credentials);
        id.expect("issued")
    }

    /// The next answer, which is a reply.
    fn next(net: &mut NetProcess) -> (u64, Reply) {
        let mut answers = net.next_answers();
        assert_eq!(answers.len(), 1);
        let (id, answer) = answers.remove(0);
        (id, answer.expect("a reply"))
    }

    pub fn run() {
        // SAFETY: the test runs one thread while it changes the environment.
        unsafe { std::env::set_var("no_proxy", "*") };
        let pump = Pump::new();
        let bin = Path::new(env!("CARGO_BIN_EXE_apiclient-net-process"));
        let mut net =
            NetProcess::spawn(&pump, bin, &[]).expect("the network process starts sealed");
        let (slow, _fills) = full();
        let quick = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let to_slow = issue(&mut net, &slow);
        let began = Instant::now();
        for _ in 0..3 {
            let to_quick = issue(&mut net, &quick);
            let served = quick.try_clone().expect("a listener");
            let serves = std::thread::spawn(move || {
                answers(served.accept().expect("a connection").0);
            });
            assert_eq!(
                next(&mut net).0,
                to_quick,
                "the slow server holds nobody up"
            );
            serves.join().expect("it answered");
        }
        let took = began.elapsed();
        assert!(
            took < Duration::from_secs(1),
            "three quick ones took {took:?}"
        );

        // The queue has room behind the time of the second connection, and both come.
        std::thread::sleep(Duration::from_millis(600).saturating_sub(began.elapsed()));
        // SAFETY: as above.
        assert_eq!(unsafe { listen(slow.as_raw_fd(), 8) }, 0);
        drop(slow.accept().expect("what filled the queue"));
        let serves = std::thread::spawn(move || {
            let first = slow.accept().expect("a connection").0;
            let second = slow.accept().expect("the one beside it").0;
            // One of them has the request, and the other is idle.
            for connection in [first, second] {
                let timeout = Some(Duration::from_millis(500));
                connection.set_read_timeout(timeout).expect("a timeout");
                if connection.peek(&mut [0]).is_ok() {
                    connection.set_read_timeout(None).expect("no timeout");
                    answers(connection);
                }
            }
        });
        let (id, reply) = next(&mut net);
        assert_eq!((id, &reply.body[..]), (to_slow, &b"ok"[..]));
        serves.join().expect("both came");
        net.finish();
        println!("net_process_connects: every row holds");
    }
}
