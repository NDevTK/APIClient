//! The zone's side of the send. The network stack (libcurl-impersonate over BoringSSL, nghttp2 and c-ares) is C
//! that parses every server's bytes, so it runs in its own sandboxed process (host/net_process), which only the
//! zone drives, as Chromium's network service does. The zone hands it one fully computed request, every header
//! included, and takes the reply back; this crate is that protocol and its client. apiclient-host's zone fetch
//! (host/src/fetch.rs) is its caller.

pub mod protocol;

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::time::Duration;

use apiclient_sandbox::frame::FrameBuffer;
use apiclient_sandbox::pump::{Peer, PeerEvent, Pump};
use apiclient_sandbox::{END_GRACE, Exit, Refused, Role, Sandboxed, Spec};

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

/// The running network process, held in the zone's pump. Requests are answered one at a time, in order.
pub struct NetProcess {
    /// The process and its channel; None once it broke or ended.
    peer: Option<Peer>,
    frames: FrameBuffer,
    next_id: u64,
    /// Why the process is no longer trusted to answer, once it broke the protocol or ended.
    broken: Option<String>,
}

impl NetProcess {
    /// Starts the network process `binary` in `pump`, which verifies servers against the CA bundle
    /// `ca_bundle`, or answers why the system cannot sandbox it; the zone sends nothing without it.
    pub fn spawn(pump: &Pump, binary: &Path, ca_bundle: &Path) -> Result<NetProcess, Refused> {
        NetProcess::start(pump, binary, ca_bundle, &[])
    }

    /// Test only: the process started with `extra` after its CA bundle. `--sandbox-control exec` is the
    /// sandbox's armed control: once sealed, the process attempts execve(2) (SIGSYS where the sandbox holds).
    pub fn spawn_with_args_for_test(
        pump: &Pump,
        binary: &Path,
        ca_bundle: &Path,
        extra: &[&OsStr],
    ) -> Result<NetProcess, Refused> {
        NetProcess::start(pump, binary, ca_bundle, extra)
    }

    fn start(
        pump: &Pump,
        binary: &Path,
        ca_bundle: &Path,
        extra: &[&OsStr],
    ) -> Result<NetProcess, Refused> {
        let (chan, child_end) = apiclient_sandbox::channel();
        let env = proxy_env();
        let env_refs: Vec<&OsStr> = env.iter().map(OsString::as_os_str).collect();
        let mut args = vec![
            binary.as_os_str(),
            OsStr::new("--ca-bundle"),
            ca_bundle.as_os_str(),
        ];
        args.extend_from_slice(extra);
        let child = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: binary,
            args: &args,
            env: &env_refs,
            read: &[ca_bundle],
            channel: child_end,
        })?;
        Ok(NetProcess {
            peer: Some(pump.add(child, chan)),
            frames: protocol::frames(),
            next_id: 1,
            broken: None,
        })
    }

    /// Closes the channel, which ends the process's loop, and answers how it ended within the pump's grace.
    pub fn finish(mut self) -> Exit {
        match self.peer.take() {
            Some(p) => p.end_and_reap(END_GRACE),
            None => panic!(
                "the network process broke ({:?}) and was ended",
                self.broken
            ),
        }
    }

    /// The next frame's payload from the process. Err once its channel closed, with the grace a process that
    /// closed its channel has to end itself, or at once for a frame that breaks the framing.
    fn frame(&mut self) -> Result<Vec<u8>, (String, Duration)> {
        loop {
            if let Some(f) = self.frames.take() {
                return f.map_err(|e| {
                    (
                        format!("the network process broke the framing: {}", e.0),
                        Duration::ZERO,
                    )
                });
            }
            let peer = self.peer.as_mut().expect("a live process has its peer");
            match peer.next_event() {
                PeerEvent::Bytes(b) => self.frames.push(&b),
                PeerEvent::Closed | PeerEvent::Ended(_) => {
                    let why = match self.frames.finish() {
                        Ok(()) => "the network process ended".to_owned(),
                        Err(e) => format!("the network process ended inside a frame: {}", e.0),
                    };
                    return Err((why, END_GRACE));
                }
            }
        }
    }

    /// One exchange: `m` out, its answer back, checked as input. A failure breaks the process for good.
    fn exchange(&mut self, m: impl FnOnce(u64) -> ToProcess) -> Result<FromProcess, SendError> {
        if let Some(why) = &self.broken {
            return Err(SendError::Network(why.clone()));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.peer
            .as_ref()
            .expect("a live process has its peer")
            .send(m(id).encode());
        let first = id == 1;
        let answer = self.frame().and_then(|p| {
            let broke = |why: String| (why, Duration::ZERO);
            let a = FromProcess::decode(&p)
                .map_err(|e| broke(format!("the network process broke the protocol: {}", e.0)))?;
            if a.id() == id {
                Ok(a)
            } else {
                Err(broke(format!(
                    "the network process answered id {} for {id}",
                    a.id()
                )))
            }
        });
        if first && answer.is_ok() {
            // The program has run since it answered, so its pid is in its sandbox's list.
            let peer = self.peer.as_ref().expect("a live process has its peer");
            apiclient_check::emit(&apiclient_sandbox::process_record(
                Role::Network,
                &peer.pids(),
            ));
        }
        answer.map_err(|(why, grace)| self.break_with(why, grace))
    }

    /// Stops trusting the process: it has `grace` to end itself, is then killed and reaped, and every later
    /// send answers `why` with how it ended.
    fn break_with(&mut self, why: String, grace: Duration) -> SendError {
        let exit = self
            .peer
            .take()
            .expect("the process is held until it breaks")
            .end_and_reap(grace);
        let why = format!("{why} (the network process ended: {exit:?})");
        self.broken = Some(why.clone());
        SendError::Network(why)
    }

    /// Sends `request` in the network partition `partition` (Fetch §2.7 Network partition keys: here the
    /// top-level site), whose connections no other partition shares.
    ///
    /// Named residual. Not covered: an end for a wire that stays silent; the zone waits for the whole reply.
    /// Next diff streams the reply through the pump and ends a send whose head has not begun within Firefox's
    /// `network.http.response.timeout` (Chrome has none), graded a decline. Its absence shows as a run whose zone
    /// stops stepping while a server holds a response open.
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
                Duration::ZERO,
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

/// The proxy configuration curl reads (curl(1) ENVIRONMENT), each variable as this process's environment spells
/// its name: the network process's environment is nothing else, and curl reads the lower-case name of each before
/// the upper-case one. Matching the spelled names, never looking each name up, passes one entry per variable
/// where names ignore case (Windows).
fn proxy_env() -> Vec<OsString> {
    const NAMES: &[&str] = &[
        "http_proxy",
        "HTTP_PROXY",
        "https_proxy",
        "HTTPS_PROXY",
        "all_proxy",
        "ALL_PROXY",
        "no_proxy",
        "NO_PROXY",
    ];
    std::env::vars_os()
        .filter(|(n, _)| NAMES.iter().any(|m| n == m))
        .map(|(mut e, v)| {
            e.push("=");
            e.push(v);
            e
        })
        .collect()
}
