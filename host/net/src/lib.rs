//! The zone's side of the send. The network stack (libcurl-impersonate over BoringSSL, nghttp2 and c-ares) is C
//! that parses every server's bytes, so it runs in its own sandboxed process (host/net_process), which only the
//! zone drives, as Chromium's network service does. The zone hands it one fully computed request, every header
//! included, and takes the reply back; this crate is that protocol and its client. apiclient-host's zone fetch
//! (host/src/fetch.rs) is its caller.

pub mod protocol;

use std::collections::BTreeSet;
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

/// One send's answer: the reply, or why there is none.
pub type Answer = Result<Reply, SendError>;

/// The running network process, held in the zone's pump. Sends are issued without waiting: each is answered
/// once, in whatever order its transfer ends, through an event the zone's pump reports for this process's peer
/// (`take`), so a server holding one reply open holds no other send and no other peer.
pub struct NetProcess {
    /// The process and its channel; None once it broke or ended.
    peer: Option<Peer>,
    frames: FrameBuffer,
    next_id: u64,
    /// The sends out, by id, each answered exactly once.
    out: BTreeSet<u64>,
    /// Whether the process has answered once, after which its pid is in its sandbox's list.
    answered: bool,
    /// Why the process is no longer trusted to answer, once it broke the protocol or ended.
    broken: Option<String>,
}

impl NetProcess {
    /// Starts the network process `binary` in `pump`, which verifies servers against the CA bundle
    /// `ca_bundle`, or answers why the system cannot sandbox it; the zone sends nothing without it.
    pub fn spawn(pump: &Pump, binary: &Path, ca_bundle: &Path) -> Result<NetProcess, Refused> {
        NetProcess::start(pump, binary, ca_bundle, &[])
    }

    /// As `spawn`, the process resolving hosts by Chromium's test switch `--host-resolver-rules` (the network
    /// process's stack.rs states the rule it carries), so a test server's names reach its listener.
    pub fn spawn_with_host_resolver_rules(
        pump: &Pump,
        binary: &Path,
        ca_bundle: &Path,
        rules: &str,
    ) -> Result<NetProcess, Refused> {
        let flag = OsStr::new("--host-resolver-rules");
        NetProcess::start(pump, binary, ca_bundle, &[flag, OsStr::new(rules)])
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
            out: BTreeSet::new(),
            answered: false,
            broken: None,
        })
    }

    /// The pump's id for this process's peer, whose events `take` reads; None once it broke or ended.
    pub fn peer_id(&self) -> Option<u64> {
        self.peer.as_ref().map(Peer::id)
    }

    /// How many sends are out.
    pub fn outstanding(&self) -> usize {
        self.out.len()
    }

    /// Closes the channel, which ends the process's loop, and answers how it ended within the pump's grace.
    pub fn finish(mut self) -> Exit {
        assert!(
            self.out.is_empty(),
            "the network process was ended with {} sends unanswered",
            self.out.len()
        );
        match self.peer.take() {
            Some(p) => p.end_and_reap(END_GRACE),
            None => panic!(
                "the network process broke ({:?}) and was ended",
                self.broken
            ),
        }
    }

    /// Sends `request` in the network partition `partition` (Fetch §2.7 Network partition keys: here the
    /// top-level site), whose connections no other partition shares, and answers the id its answer carries; Err
    /// at once when the process broke earlier.
    ///
    /// Named residual. Not covered: an end for a wire that stays silent, and a reply's body before its end; the
    /// zone is answered once the whole reply arrived. Next diff streams the reply's body as it arrives
    /// (qjs_provide_body) and ends a send whose head has not begun within Firefox's
    /// `network.http.response.timeout` (Chrome has none), graded a decline. Its absence shows as a request
    /// whose server holds its response open staying unanswered, its body read by no flow before its end.
    pub fn issue(&mut self, partition: &str, request: &Request) -> Result<u64, SendError> {
        if let Some(why) = &self.broken {
            return Err(SendError::Network(why.clone()));
        }
        let id = self.next_id;
        self.next_id += 1;
        let m = ToProcess::Send {
            id,
            partition: partition.to_owned(),
            request: request.clone(),
        };
        self.peer
            .as_ref()
            .expect("a live process has its peer")
            .send(m.encode());
        self.out.insert(id);
        Ok(id)
    }

    /// The answers one event of this process's peer completes (`Pump::next_any` reported it under `peer_id`),
    /// each checked as input. A frame that breaks the protocol, or the channel's end, breaks the process for
    /// good and answers every send still out with why.
    pub fn take(&mut self, ev: PeerEvent) -> Vec<(u64, Answer)> {
        let mut done = Vec::new();
        match ev {
            PeerEvent::Bytes(b) => self.frames.push(&b),
            PeerEvent::Closed | PeerEvent::Ended(_) => {
                let why = match self.frames.finish() {
                    Ok(()) => "the network process ended".to_owned(),
                    Err(e) => format!("the network process ended inside a frame: {}", e.0),
                };
                let why = match ev {
                    PeerEvent::Ended(exit) => {
                        drop(self.peer.take());
                        let why = format!("{why} (the network process ended: {exit:?})");
                        self.broken = Some(why.clone());
                        why
                    }
                    _ => self.break_with(why, END_GRACE),
                };
                self.answer_all(&why, &mut done);
                return done;
            }
        }
        while let Some(f) = self.frames.take() {
            match f
                .map_err(|e| format!("the network process broke the framing: {}", e.0))
                .and_then(|p| self.answer_of(&p))
            {
                Ok(a) => done.push(a),
                Err(why) => {
                    let why = self.break_with(why, Duration::ZERO);
                    self.answer_all(&why, &mut done);
                    return done;
                }
            }
        }
        done
    }

    /// The next answers, read from this process's own peer: for a caller that serves no other peer of the
    /// pump through `next_any` (a test driver), while a send is out.
    pub fn next_answers(&mut self) -> Vec<(u64, Answer)> {
        assert!(!self.out.is_empty(), "no send is out to be answered");
        loop {
            let ev = self
                .peer
                .as_mut()
                .expect("a process with a send out has its peer")
                .next_event();
            let done = self.take(ev);
            if !done.is_empty() {
                return done;
            }
        }
    }

    /// One frame's message, which must answer a send that is out.
    fn answer_of(&mut self, payload: &[u8]) -> Result<(u64, Answer), String> {
        let a = FromProcess::decode(payload)
            .map_err(|e| format!("the network process broke the protocol: {}", e.0))?;
        let (id, answer) = match a {
            FromProcess::Reply { id, reply } => (id, Ok(reply)),
            FromProcess::Error { id, error } => (id, Err(error)),
            FromProcess::TestEndpointSet { id } => {
                return Err(format!(
                    "the network process acknowledged a test endpoint ({id}) the zone did not ask for"
                ));
            }
        };
        if !self.out.remove(&id) {
            return Err(format!(
                "the network process answered id {id}, which is no send that is out"
            ));
        }
        self.record_once();
        Ok((id, answer))
    }

    /// The process's record, once its first answer shows its program has run.
    fn record_once(&mut self) {
        if self.answered {
            return;
        }
        self.answered = true;
        let peer = self.peer.as_ref().expect("a live process has its peer");
        apiclient_check::emit(&apiclient_sandbox::process_record(
            Role::Network,
            &peer.pids(),
        ));
    }

    /// Every send still out, answered `why`.
    fn answer_all(&mut self, why: &str, done: &mut Vec<(u64, Answer)>) {
        for id in std::mem::take(&mut self.out) {
            done.push((id, Err(SendError::Network(why.to_owned()))));
        }
    }

    /// Stops trusting the process: it has `grace` to end itself, is then killed and reaped, and every later
    /// send answers `why` with how it ended.
    fn break_with(&mut self, why: String, grace: Duration) -> String {
        let exit = self
            .peer
            .take()
            .expect("the process is held until it breaks")
            .end_and_reap(grace);
        let why = format!("{why} (the network process ended: {exit:?})");
        self.broken = Some(why.clone());
        why
    }

    /// Test endpoints only: resolves `host:port:address` in `partition` (curl's CURLOPT_RESOLVE), waiting for its
    /// acknowledgement on this process's own peer. The product never calls it.
    pub fn endpoint_for_test(&mut self, partition: &str, host_port_address: &str) {
        assert!(
            self.out.is_empty() && self.broken.is_none(),
            "a test endpoint is set on a live process with no send out"
        );
        let id = self.next_id;
        self.next_id += 1;
        let m = ToProcess::TestEndpoint {
            id,
            partition: partition.to_owned(),
            host_port_address: host_port_address.to_owned(),
        };
        let peer = self.peer.as_mut().expect("a live process has its peer");
        peer.send(m.encode());
        let payload = loop {
            if let Some(f) = self.frames.take() {
                break f.expect("the process frames its acknowledgement");
            }
            match peer.next_event() {
                PeerEvent::Bytes(b) => self.frames.push(&b),
                ev => panic!(
                    "the network process ended before it acknowledged a test endpoint: {ev:?}"
                ),
            }
        };
        let a = FromProcess::decode(&payload);
        assert!(
            a == Ok(FromProcess::TestEndpointSet { id }),
            "the network process did not acknowledge a test endpoint: {a:?}"
        );
        self.record_once();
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
