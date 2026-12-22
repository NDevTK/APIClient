//! net/socket/socks5_client_socket_unittest.cc at 159.0.8154.112, case for case, over StaticSocketDataProvider as
//! Chrome's are. The NetLog's entries the cases also check are not ported, nor Tag, which reads Android's socket
//! tagging. The transport is connected when the case starts, as BuildMockSocket's TCP connect leaves it.

use std::cell::RefCell;
use std::rc::Rc;

use super::socket_test_util::*;
use super::socks5_client_socket::Socks5ClientSocket;
use super::stream_socket::StreamSocket;
use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::ssl::ssl_info::SslInfo;

/// The transport, shared so the test can run its posted callbacks as the transport's owner does.
#[derive(Clone)]
struct SharedSocket(Rc<RefCell<MockTcpClientSocket>>);

impl StreamSocket for SharedSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        self.0.borrow_mut().read_if_ready(buf)
    }
    fn write(&mut self, buf: &[u8]) -> NetError {
        self.0.borrow_mut().write(buf)
    }
    fn disconnect(&mut self) {
        self.0.borrow_mut().disconnect();
    }
    fn is_connected(&self) -> bool {
        self.0.borrow().is_connected()
    }
    fn is_connected_and_idle(&self) -> bool {
        self.0.borrow().is_connected_and_idle()
    }
    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        self.0.borrow().get_peer_address()
    }
    fn was_ever_used(&self) -> bool {
        self.0.borrow().was_ever_used()
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

/// What a posted transport callback completes.
#[derive(Debug, PartialEq, Eq)]
enum Completed {
    /// The SOCKS handshake's Connect, or a read the tunnel's user waits on, with the readiness result.
    Read(NetError),
    Write(NetError),
}

struct Env {
    tasks: TaskRunner,
    tcp_sock: SharedSocket,
    user_sock: Socks5ClientSocket,
}

impl Env {
    /// BuildMockSocket: the tunnel to `hostname`:`port` over a connected mock transport.
    fn new(reads: &[MockRead], writes: &[MockWrite], hostname: &str, port: u16) -> Self {
        let tasks = TaskRunner::default();
        let data: Rc<RefCell<dyn SocketDataProvider>> =
            Rc::new(RefCell::new(StaticSocketDataProvider::new(reads, writes)));
        let tcp_sock = SharedSocket(Rc::new(RefCell::new(MockTcpClientSocket::new(
            data, &tasks,
        ))));
        assert!(tcp_sock.is_connected());
        let user_sock = Socks5ClientSocket::new(
            Box::new(tcp_sock.clone()),
            &HostPortPair::new(hostname, port),
        );
        Self {
            tasks,
            tcp_sock,
            user_sock,
        }
    }

    /// Runs the next posted transport callback.
    fn run_task(&mut self) -> Completed {
        let task = self
            .tasks
            .borrow_mut()
            .pop_front()
            .expect("a task runs while the operation waits");
        match task {
            Task::ReadIfReadyCallback(r) => Completed::Read(
                self.tcp_sock
                    .0
                    .borrow_mut()
                    .run_read_if_ready_callback(r)
                    .expect("a read waits"),
            ),
            Task::WriteCallback(r) => {
                Completed::Write(self.tcp_sock.0.borrow_mut().run_write_callback(r))
            }
            _ => unreachable!("a static provider's socket posts only its callbacks"),
        }
    }

    /// TestCompletionCallback::WaitForResult over the handshake: forwards each callback to the tunnel.
    fn wait_for_connect(&mut self) -> NetError {
        loop {
            let done = match self.run_task() {
                Completed::Read(r) => self.user_sock.on_transport_read_ready(r),
                Completed::Write(r) => self.user_sock.on_transport_write_complete(r),
            };
            if let Some(rv) = done {
                return rv;
            }
        }
    }
}

/// The CONNECT request for `host`, port 80.
fn ok_request(host: &str) -> Vec<u8> {
    let mut request = vec![0x05, 0x01, 0x00, 0x03, host.len() as u8];
    request.extend_from_slice(host.as_bytes());
    request.extend_from_slice(&[0x00, 0x50]);
    request
}

fn w(mode: IoMode, data: &[u8]) -> MockWrite {
    MockWrite::new(mode, 0, data)
}

fn r(mode: IoMode, data: &[u8]) -> MockRead {
    MockRead::new(mode, 0, data)
}

/// A complete handshake, data both ways through the tunnel, and the disconnect.
#[test]
fn complete_handshake() {
    let payload_write = b"random data";
    let payload_read = b"moar random data";
    let ok = ok_request("localhost");
    let writes = [
        w(IoMode::Async, K_SOCKS5_GREET_REQUEST),
        w(IoMode::Async, &ok),
        w(IoMode::Async, payload_write),
    ];
    let reads = [
        r(IoMode::Async, K_SOCKS5_GREET_RESPONSE),
        r(IoMode::Async, K_SOCKS5_OK_RESPONSE),
        r(IoMode::Async, payload_read),
    ];
    let mut env = Env::new(&reads, &writes, "localhost", 80);

    // The TCP connection is complete, the SOCKS handshake not.
    assert!(env.tcp_sock.is_connected());
    assert!(!env.user_sock.is_connected());

    assert_eq!(env.user_sock.connect(), ERR_IO_PENDING);
    assert!(!env.user_sock.is_connected());
    assert_eq!(env.wait_for_connect(), OK);
    assert!(env.user_sock.is_connected());
    // The handshake used the transport, not the tunnel: an idle tunnel is still unused to the pool.
    assert!(env.tcp_sock.was_ever_used());
    assert!(!env.user_sock.was_ever_used());

    assert_eq!(env.user_sock.write(payload_write), ERR_IO_PENDING);
    assert_eq!(
        env.run_task(),
        Completed::Write(payload_write.len() as NetError)
    );

    let mut read_buffer = vec![0; payload_read.len()];
    assert_eq!(
        env.user_sock.read_if_ready(&mut read_buffer),
        ERR_IO_PENDING
    );
    assert_eq!(env.run_task(), Completed::Read(OK));
    assert_eq!(
        env.user_sock.read_if_ready(&mut read_buffer),
        payload_read.len() as NetError
    );
    assert_eq!(read_buffer, payload_read);
    assert!(env.user_sock.was_ever_used());

    env.user_sock.disconnect();
    assert!(!env.tcp_sock.is_connected());
    assert!(!env.user_sock.is_connected());
}

/// Connect runs again after Disconnect.
#[test]
fn connect_and_disconnect_twice() {
    let hostname = "my-host-name";
    let request = ok_request(hostname);
    for _ in 0..2 {
        let writes = [
            w(IoMode::Synchronous, K_SOCKS5_GREET_REQUEST),
            w(IoMode::Synchronous, &request),
        ];
        let reads = [
            r(IoMode::Synchronous, K_SOCKS5_GREET_RESPONSE),
            r(IoMode::Synchronous, K_SOCKS5_OK_RESPONSE),
        ];
        let mut env = Env::new(&reads, &writes, hostname, 80);
        assert_eq!(env.user_sock.connect(), OK);
        assert!(env.user_sock.is_connected());
        env.user_sock.disconnect();
        assert!(!env.user_sock.is_connected());
    }
}

/// A host longer than 255 bytes fails before anything is written or read.
#[test]
fn large_host_name_fails() {
    let large_host_name = "x".repeat(256);
    let writes = [MockWrite::result(IoMode::Async, OK, 0)];
    let reads = [MockRead::result(IoMode::Async, OK, 0)];
    let mut env = Env::new(&reads, &writes, &large_host_name, 80);
    assert_eq!(env.user_sock.connect(), ERR_SOCKS_CONNECTION_FAILED);
    assert!(env.tasks.borrow().is_empty());
}

/// Each request written in parts, and each reply read in parts.
#[test]
fn partial_read_writes() {
    let hostname = "www.google.com";
    let ok = ok_request(hostname);
    let a = IoMode::Async;

    // A partial greeting write.
    {
        let writes = [w(a, &[0x05, 0x01]), w(a, &[0x00]), w(a, &ok)];
        let reads = [r(a, K_SOCKS5_GREET_RESPONSE), r(a, K_SOCKS5_OK_RESPONSE)];
        let mut env = Env::new(&reads, &writes, hostname, 80);
        assert_eq!(env.user_sock.connect(), ERR_IO_PENDING);
        assert_eq!(env.wait_for_connect(), OK);
        assert!(env.user_sock.is_connected());
    }

    // A partial greeting reply.
    {
        let writes = [w(a, K_SOCKS5_GREET_REQUEST), w(a, &ok)];
        let reads = [r(a, &[0x05]), r(a, &[0x00]), r(a, K_SOCKS5_OK_RESPONSE)];
        let mut env = Env::new(&reads, &writes, hostname, 80);
        assert_eq!(env.user_sock.connect(), ERR_IO_PENDING);
        assert_eq!(env.wait_for_connect(), OK);
        assert!(env.user_sock.is_connected());
    }

    // The request written in two parts.
    {
        let (part1, part2) = ok.split_at(3);
        let writes = [w(a, K_SOCKS5_GREET_REQUEST), w(a, part1), w(a, part2)];
        let reads = [r(a, K_SOCKS5_GREET_RESPONSE), r(a, K_SOCKS5_OK_RESPONSE)];
        let mut env = Env::new(&reads, &writes, hostname, 80);
        assert_eq!(env.user_sock.connect(), ERR_IO_PENDING);
        assert_eq!(env.wait_for_connect(), OK);
        assert!(env.user_sock.is_connected());
    }

    // The reply read in two parts.
    {
        const K_SPLIT_POINT: usize = 6;
        let writes = [w(a, K_SOCKS5_GREET_REQUEST), w(a, &ok)];
        let reads = [
            r(a, K_SOCKS5_GREET_RESPONSE),
            r(a, &K_SOCKS5_OK_RESPONSE[..K_SPLIT_POINT]),
            r(a, &K_SOCKS5_OK_RESPONSE[K_SPLIT_POINT..]),
        ];
        let mut env = Env::new(&reads, &writes, hostname, 80);
        assert_eq!(env.user_sock.connect(), ERR_IO_PENDING);
        assert_eq!(env.wait_for_connect(), OK);
        assert!(env.user_sock.is_connected());
    }
}

/// This port's own cases: each refusal of the proxy's replies RFC 1928 §3 and §6 define, and a reply bound to a
/// domain name, whose length byte sizes the rest.
#[test]
fn refused_and_domain_replies() {
    let ok = ok_request("host");
    let s = IoMode::Synchronous;
    let run = |greet: &[u8], reply: &[u8]| {
        let writes = [w(s, K_SOCKS5_GREET_REQUEST), w(s, &ok)];
        let reads = [r(s, greet), r(s, reply)];
        let mut env = Env::new(&reads, &writes, "host", 80);
        let rv = env.user_sock.connect();
        (rv, env.user_sock.is_connected())
    };
    // Username/password chosen, which was not offered.
    assert_eq!(
        run(&[0x05, 0x02], K_SOCKS5_OK_RESPONSE).0,
        ERR_SOCKS_CONNECTION_FAILED
    );
    // Version 4.
    assert_eq!(
        run(&[0x04, 0x00], K_SOCKS5_OK_RESPONSE).0,
        ERR_SOCKS_CONNECTION_FAILED
    );
    // REP general failure, RSV not zero, an unknown ATYP.
    for reply in [
        &[0x05, 0x01, 0x00, 0x01, 127, 0, 0, 1, 0x00, 0x50][..],
        &[0x05, 0x00, 0x01, 0x01, 127, 0, 0, 1, 0x00, 0x50][..],
        &[0x05, 0x00, 0x00, 0x02, 127, 0, 0, 1, 0x00, 0x50][..],
    ] {
        assert_eq!(
            run(K_SOCKS5_GREET_RESPONSE, reply).0,
            ERR_SOCKS_CONNECTION_FAILED
        );
    }
    // Bound to the 3-byte domain name "abc" and port 80.
    assert_eq!(
        run(
            K_SOCKS5_GREET_RESPONSE,
            &[0x05, 0x00, 0x00, 0x03, 3, b'a', b'b', b'c', 0x00, 0x50]
        ),
        (OK, true)
    );
}
