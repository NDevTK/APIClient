//! The zone's side of the send. The network stack (libcurl-impersonate over BoringSSL, nghttp2 and c-ares) is C
//! that parses every server's bytes, so it runs in its own sandboxed process (host/net_process), which only the
//! zone drives, as Chromium's network service does. The zone hands it one fully computed request, every header
//! included, and takes the reply's raw bytes back; this crate is that protocol and its client.
//!
//! Named residual. Not covered: apiclient-host starts the process but pays no request through it. Next diff:
//! the zone's egress decision over each pending request calling `NetProcess::send`. Its absence shows as the
//! host's DFAIL on a frontier that owes a request.

pub mod protocol;

use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use protocol::{FromProcess, ToProcess};

/// One header field, its name as the wire spells it and its value, both byte sequences (Fetch §2.2.2 Headers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub name: Vec<u8>,
    pub value: Vec<u8>,
}

/// One request, fully computed by the zone. `headers` is in wire order; `body` is None for a request with no
/// body. `priority_weight` is the HTTP/2 stream weight (RFC 9113 §6.2 HEADERS) the followed Chrome derives from
/// the request's priority, 1 to 256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<Header>,
    pub body: Option<Vec<u8>>,
    pub priority_weight: u16,
}

/// The protocol a reply arrived over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Http10,
    Http11,
    H2,
}

impl Protocol {
    /// The ALPN protocol ID's spelling, which is also how the replay driver prints it.
    pub fn name(self) -> &'static str {
        match self {
            Protocol::Http10 => "http/1.0",
            Protocol::Http11 => "http/1.1",
            Protocol::H2 => "h2",
        }
    }
}

/// One reply: the final response's status and header fields in arrival order (Set-Cookie among them, for the
/// zone's jar), the trailer fields that followed its body, and the body bytes as sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub protocol: Protocol,
    pub headers: Vec<Header>,
    pub trailers: Vec<Header>,
    pub body: Vec<u8>,
}

/// Why a send produced no reply. Fetch answers either with a network error; they differ in whose bytes failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The request is not one HTTP can carry: a method that is not a token, a URL holding NUL, a header that is
    /// not a Fetch header, or a body on GET or HEAD. Nothing was sent.
    Refused(String),
    /// The connection, the TLS handshake or the server's reply failed, or the network process broke the
    /// protocol or ended, after which this client sends nothing more.
    Network(String),
}

/// The running network process and the pipe to it. Requests are answered one at a time, in order.
pub struct NetProcess {
    child: Child,
    /// The pipe's write end; Drop closes it, which the process reads as the end of its work.
    to: Option<ChildStdin>,
    from: ChildStdout,
    next_id: u64,
    /// Why the process is no longer trusted to answer, once it broke the protocol or ended.
    broken: Option<String>,
}

impl NetProcess {
    /// Starts the network process `binary`, which verifies servers against the CA bundle `ca_bundle`. A
    /// process that cannot be started is fatal: the zone has no other way to send.
    pub fn spawn(binary: &Path, ca_bundle: &Path) -> NetProcess {
        let mut child = Command::new(binary)
            .arg("--ca-bundle")
            .arg(ca_bundle)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap_or_else(|e| {
                panic!(
                    "the network process {} did not start: {e}",
                    binary.display()
                )
            });
        let to = child
            .stdin
            .take()
            .expect("the network process's stdin was piped");
        let from = child
            .stdout
            .take()
            .expect("the network process's stdout was piped");
        NetProcess {
            child,
            to: Some(to),
            from,
            next_id: 1,
            broken: None,
        }
    }

    /// One exchange: `m` out, its answer back, checked as input. A failure breaks the process for good.
    fn exchange(&mut self, m: impl FnOnce(u64) -> ToProcess) -> Result<FromProcess, SendError> {
        if let Some(why) = &self.broken {
            return Err(SendError::Network(why.clone()));
        }
        let id = self.next_id;
        self.next_id += 1;
        let frame = m(id).encode();
        let to = self.to.as_mut().expect("the pipe is open until Drop");
        let answer = to
            .write_all(&frame)
            .and_then(|()| to.flush())
            .and_then(|()| protocol::read_frame(&mut self.from))
            .map_err(|e| format!("the pipe to the network process failed: {e}"))
            .and_then(|p| p.ok_or_else(|| "the network process ended".to_owned()))
            .and_then(|p| {
                FromProcess::decode(&p)
                    .map_err(|e| format!("the network process broke the protocol: {}", e.0))
            })
            .and_then(|a| {
                if a.id() == id {
                    Ok(a)
                } else {
                    Err(format!(
                        "the network process answered id {} for {id}",
                        a.id()
                    ))
                }
            });
        answer.map_err(|why| self.break_with(why))
    }

    /// Stops trusting the process: it is killed, and every later send answers `why`. The kill's own failure
    /// means the process had already exited, which is the state this establishes.
    fn break_with(&mut self, why: String) -> SendError {
        let _ = self.child.kill();
        self.broken = Some(why.clone());
        SendError::Network(why)
    }

    /// Sends `request` in the network partition `partition` (Fetch §2.7 Network partition keys: here the
    /// top-level site), whose connections no other partition shares.
    pub fn send(&mut self, partition: &str, request: &Request) -> Result<Reply, SendError> {
        let request = request.clone();
        let partition = partition.to_owned();
        match self.exchange(|id| ToProcess::Send {
            id,
            partition,
            request,
        })? {
            FromProcess::Reply { reply, .. } => Ok(reply),
            FromProcess::Error { error, .. } => Err(error),
            FromProcess::TestEndpointSet { .. } => Err(self.break_with(
                "the network process answered a send with a test endpoint's acknowledgement"
                    .to_owned(),
            )),
        }
    }

    /// Test endpoints only: resolves `host:port:address` in `partition` (curl's CURLOPT_RESOLVE). The product
    /// never calls it.
    pub fn endpoint_for_test(&mut self, partition: &str, host_port_address: &str) {
        let (partition, host_port_address) = (partition.to_owned(), host_port_address.to_owned());
        let a = self.exchange(|id| ToProcess::TestEndpoint {
            id,
            partition,
            host_port_address,
        });
        assert!(
            matches!(a, Ok(FromProcess::TestEndpointSet { .. })),
            "the network process did not acknowledge a test endpoint: {a:?}"
        );
    }
}

impl Drop for NetProcess {
    /// Closing the pipe ends the process's loop; it is then reaped.
    fn drop(&mut self) {
        drop(self.to.take());
        let _ = self.child.wait();
    }
}
