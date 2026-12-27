//! The zone's side of the send. The network stack (host/net_stack) parses every server's bytes, so it runs in its
//! own sandboxed process (host/net_process), which only the zone drives, as Chromium's network service does. The zone hands it one fully computed request, every header
//! included but those the process's HttpNetworkTransaction and HTTP/2 stream derive, and takes the reply back; this crate is that protocol and its client. apiclient-host's zone fetch
//! (host/src/fetch.rs) is its caller.

mod broker;
#[cfg(target_os = "linux")]
pub mod dns_client_sockets;
/// Named residual. Not covered: the DnsConfig reads of Windows (dns_config_service_win.cc: the registry's
/// TCP/IP parameters and policies, and GetAdaptersAddresses' servers and suffixes) and of macOS
/// (dns_config_service_posix.cc's res_ninit and the SystemConfiguration watcher). Next diff: the Windows reads,
/// ported beside this one. Absence shows as a zone on Windows or macOS with no DnsConfig to hand the stack's DNS
/// client.
#[cfg(target_os = "linux")]
pub mod dns_config_service_linux;
pub mod dns_socket_protocol;
pub mod host_resolver_system_task;
pub mod protocol;
pub mod proxy;
pub mod proxy_auth;
mod tcp_socket_options;
pub mod tls_sessions;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use apiclient_sandbox::pump::{Peer, PeerEvent, Pump, Waker};
use apiclient_sandbox::{END_GRACE, Exit, Priority, Refused, Role, Sandboxed, Spec};

use apiclient_net_stack::base::auth::AuthCredentials;
use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::net_errors::ERR_ABORTED;
#[cfg(unix)]
use apiclient_net_stack::base::net_errors_posix::map_io_error;
#[cfg(windows)]
use apiclient_net_stack::base::net_errors_win::map_io_error;
use apiclient_net_stack::http::http_response_headers::HttpResponseHeaders;
use protocol::{FromProcess, ToProcess};
pub use proxy_auth::CredentialState;

pub use apiclient_net_stack::base::privacy_mode::PrivacyMode;
pub use apiclient_net_stack::base::request_priority::{
    RequestPriority, request_priority_to_string,
};

/// One header field, its name as the wire spells it and its value, both byte sequences (Fetch §2.2.2 Headers).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Header {
    pub name: Vec<u8>,
    pub value: Vec<u8>,
}

/// One request, fully computed by the zone. `headers` is in wire order; `body` is None for a request with no
/// body. `priority` and `priority_incremental` are HttpRequestInfo's: the network process derives the HTTP/2
/// stream weight and the RFC 9218 `priority` field from them, and orders its work by them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<Header>,
    pub body: Option<Vec<u8>>,
    pub priority: RequestPriority,
    pub priority_incremental: bool,
}

/// The protocol a reply arrived over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Http09,
    Http10,
    Http11,
    H2,
}

impl Protocol {
    /// The ALPN protocol ID's spelling, which is also how the replay driver prints it.
    pub fn name(self) -> &'static str {
        match self {
            Protocol::Http09 => "http/0.9",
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

/// url::kMaxURLChars (url/url_constants.h at 159.0.8154.112), the longest URL Chromium passes between processes:
/// url/mojom/url_gurl_mojom_traits.cc sends a longer one as the empty URL. The Fetch standard sets no limit, and
/// Chrome is followed, measured in CfT 155.0.8059.84: a fetch() of a URL of
/// 2097152 characters is sent, and one of 2097153 rejects with "TypeError: Failed to fetch", nothing reaching
/// the server, which is Fetch §4.7 HTTP-network fetch's network error.
pub const MAX_URL_CHARS: usize = 2 * 1024 * 1024;

/// Why a send produced no reply. Fetch answers either with a network error; they differ in whose bytes failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The request is not one HTTP can carry: a method that is not a token, a URL holding NUL or longer than
    /// MAX_URL_CHARS, a header that is not a Fetch header, or a body on GET or HEAD. Nothing was sent.
    Refused(String),
    /// The connection, the TLS handshake or the server's reply failed, or the network process broke the
    /// protocol or ended, after which this client sends nothing more.
    Network(String),
}

/// One send's answer: the reply, or why there is none.
pub type Answer = Result<Reply, SendError>;

/// A send that is out, as the zone decided it when it issued it: its partition, privacy mode, URL and proxy, the
/// peer its new connections reach, and whether the person's credentials may ride on it.
struct Out {
    partition: String,
    privacy_mode: PrivacyMode,
    url: String,
    proxy: Option<String>,
    peer: broker::Peer,
    credentials: CredentialState,
    /// The zone gave the send up (`cancel`): its answer is dropped.
    cancelled: bool,
}

/// The running network process, held in the zone's pump. Sends are issued without waiting: each is answered
/// once, in whatever order its transfer ends, through an event the zone's pump reports for this process's peer
/// (`take`), so a server holding one reply open holds no other send and no other peer.
pub struct NetProcess {
    /// The process and its channel; None once it broke or ended.
    peer: Option<Peer>,
    messages: protocol::MessageBuffer,
    next_id: u64,
    /// The sends out, by id, each answered exactly once.
    out: BTreeMap<u64, Out>,
    /// The TLS session cache and what it keeps of each TLS connection handed to the process.
    tls_sessions: tls_sessions::TlsSessions,
    /// The proxy authentication cache and each tunnelling send's controller.
    proxy_auth: proxy_auth::ProxyAuth,
    /// Test only: the person's answer to every prompt, in place of the panel's.
    prompt_answer_for_test: Option<AuthCredentials>,
    /// The sends out whose request the process stated written (FromProcess::Written).
    written: BTreeSet<u64>,
    /// How the zone resolves each peer it connects.
    resolver: broker::Resolver,
    /// The connection being made for the process's Connect, which it waits on; one at a time.
    connecting: Option<broker::Connecting>,
    /// Wakes the zone's pump when a connection is made.
    waker: Waker,
    /// Whether the process has answered once, after which its pid is in its sandbox's list.
    answered: bool,
    /// Why the process is no longer trusted to answer, once it broke the protocol or ended.
    broken: Option<String>,
    /// Which proxy each send's connections go through, decided here from this process's environment.
    proxies: proxy::ProxyConfig,
    /// The longest chunk of a body one UploadChunk message carries.
    upload_chunk: usize,
}

/// The DER certificates of the PEM file at `path` (its CERTIFICATE blocks), the operator's additional trust
/// anchors: a test server's root, or a TLS-intercepting proxy's, as Chrome's enterprise policy adds one.
pub fn read_trust_anchors(path: &Path) -> Result<Vec<Vec<u8>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut tokenizer = apiclient_net_stack::pki::pem::PemTokenizer::new(&text, &["CERTIFICATE"]);
    let mut anchors = Vec::new();
    while tokenizer.get_next() {
        anchors.push(tokenizer.data().to_vec());
    }
    if anchors.is_empty() {
        return Err(format!("{} holds no CERTIFICATE block", path.display()));
    }
    Ok(anchors)
}

impl NetProcess {
    /// Starts the network process `binary` in `pump`, whose verifier trusts `additional_trust_anchors` (DER
    /// certificates) beside the Chrome Root Store, or answers why the system cannot sandbox it; the zone sends
    /// nothing without it.
    pub fn spawn(
        pump: &Pump,
        binary: &Path,
        additional_trust_anchors: &[Vec<u8>],
    ) -> Result<NetProcess, Refused> {
        NetProcess::start(pump, binary, additional_trust_anchors, &[])
    }

    /// As `spawn`, the zone resolving hosts by Chromium's test switch `--host-resolver-rules`, so a test
    /// server's names reach its listener: the one rule `MAP * <IPv4 address>`, every host resolving to that
    /// address. Any other rule is the zone's caller asking for what it does not carry, and fatal.
    pub fn spawn_with_host_resolver_rules(
        pump: &Pump,
        binary: &Path,
        additional_trust_anchors: &[Vec<u8>],
        rules: &str,
    ) -> Result<NetProcess, Refused> {
        let words: Vec<&str> = rules.split_ascii_whitespace().collect();
        let address = match words.as_slice() {
            ["MAP", "*", a] => a.parse::<std::net::Ipv4Addr>().unwrap_or_else(|e| {
                panic!("the host resolver rule {rules:?} maps to no IPv4 address: {e}")
            }),
            _ => panic!(
                "the host resolver rules {rules:?} are not the one rule the zone carries, `MAP * <IPv4 address>`"
            ),
        };
        let mut n = NetProcess::start(pump, binary, additional_trust_anchors, &[])?;
        n.resolver.map_all = Some(address);
        Ok(n)
    }

    /// Test only: the process started with the arguments `extra`. `--sandbox-control exec` is the
    /// sandbox's armed control: once sealed, the process attempts execve(2) (SIGSYS where the sandbox holds).
    pub fn spawn_with_args_for_test(
        pump: &Pump,
        binary: &Path,
        additional_trust_anchors: &[Vec<u8>],
        extra: &[&OsStr],
    ) -> Result<NetProcess, Refused> {
        NetProcess::start(pump, binary, additional_trust_anchors, extra)
    }

    fn start(
        pump: &Pump,
        binary: &Path,
        additional_trust_anchors: &[Vec<u8>],
        extra: &[&OsStr],
    ) -> Result<NetProcess, Refused> {
        let proxies = proxy::ProxyConfig::from_env(|n| std::env::var(n).ok())
            .map_err(|why| Refused(format!("the proxy configuration: {why}")))?;
        let (chan, child_end) = apiclient_sandbox::channel();
        let mut args = vec![binary.as_os_str()];
        args.extend_from_slice(extra);
        let child = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: binary,
            args: &args,
            env: &[],
            read: &[],
            channel: child_end,
            region: None,
            priority: Priority::UserBlocking,
        })?;
        let peer = pump.add(child, chan);
        peer.send(
            protocol::ToProcess::Configure {
                additional_trust_anchors: additional_trust_anchors.to_vec(),
            }
            .encode(),
        );
        Ok(NetProcess {
            peer: Some(peer),
            messages: protocol::messages(),
            next_id: 1,
            out: BTreeMap::new(),
            tls_sessions: tls_sessions::TlsSessions::default(),
            proxy_auth: proxy_auth::ProxyAuth::default(),
            prompt_answer_for_test: None,
            written: BTreeSet::new(),
            resolver: broker::Resolver::default(),
            connecting: None,
            waker: pump.waker(),
            answered: false,
            broken: None,
            proxies,
            upload_chunk: protocol::MAX_UPLOAD_CHUNK,
        })
    }

    /// The pump's id for this process's peer, whose events `take` reads; None once it broke or ended.
    pub fn peer_id(&self) -> Option<u64> {
        self.peer.as_ref().map(Peer::id)
    }

    /// Whether send `id`, which is out, has had every byte of its request written (FromProcess::Written).
    pub fn written(&self, id: u64) -> bool {
        assert!(
            self.out.contains_key(&id),
            "whether send {id} is written was asked of a send that is not out"
        );
        self.written.contains(&id)
    }

    /// How many sends are out.
    pub fn outstanding(&self) -> usize {
        self.out.len()
    }

    /// Closes the channel, which ends the process's loop, and answers how it ended within the pump's grace.
    pub fn finish(mut self) -> Exit {
        let unanswered = self.out.values().filter(|o| !o.cancelled).count();
        assert!(
            unanswered == 0,
            "the network process was ended with {unanswered} sends unanswered"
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
    /// top-level site) at `privacy_mode`, whose connections and TLS sessions no other partition or privacy mode
    /// shares, carrying the person's proxy credentials only where `credentials` says, and answers the id its
    /// answer carries; Err at once when the process broke earlier.
    ///
    /// Named residual. Not covered: an end for a wire that stays silent, and a reply's body before its end; the
    /// zone is answered once the whole reply arrived. Next diff streams the reply's body as it arrives
    /// and ends a send whose head has not begun within Firefox's
    /// `network.http.response.timeout` (Chrome has none), graded a decline. Its absence shows as a request
    /// whose server holds its response open staying unanswered, its body read by no flow before its end.
    pub fn issue(
        &mut self,
        partition: &str,
        privacy_mode: PrivacyMode,
        request: &Request,
        credentials: CredentialState,
    ) -> Result<u64, SendError> {
        if request.url.len() > MAX_URL_CHARS {
            return Err(SendError::Refused(format!(
                "a URL of {} characters, over Chromium's url::kMaxURLChars of {MAX_URL_CHARS}",
                request.url.len()
            )));
        }
        if let Some(why) = &self.broken {
            return Err(SendError::Network(why.clone()));
        }
        let id = self.next_id;
        self.next_id += 1;
        let proxy = match self.proxies.route(&request.url) {
            proxy::Route::Direct => None,
            proxy::Route::Proxy(p) => Some(p),
        };
        let peer = broker::Peer::of(&request.url, proxy.as_deref());
        let m = ToProcess::Send {
            id,
            partition: partition.to_owned(),
            privacy_mode,
            request: protocol::RequestHead::of(request),
            body_length: request.body.as_ref().map(|b| b.len() as u64),
            proxy: proxy.clone(),
        };
        let channel = self.peer.as_ref().expect("a live process has its peer");
        channel.send(m.encode());
        if let Some(body) = &request.body {
            for chunk in protocol::upload_chunk_frames(id, body, self.upload_chunk) {
                channel.send(chunk);
            }
        }
        self.out.insert(
            id,
            Out {
                partition: partition.to_owned(),
                privacy_mode,
                url: request.url.clone(),
                proxy,
                peer,
                credentials,
                cancelled: false,
            },
        );
        Ok(id)
    }

    /// Gives up send `id`, which is out: the process ends it as it stands and no answer of it is handed on.
    pub fn cancel(&mut self, id: u64) {
        let out = self
            .out
            .get_mut(&id)
            .expect("a send is cancelled while it is out");
        assert!(!out.cancelled, "send {id} is cancelled once");
        out.cancelled = true;
        self.peer
            .as_ref()
            .expect("a process with a send out has its peer")
            .send(ToProcess::Cancel { id }.encode());
    }

    /// Test only: the zone sends bodies in UploadChunk messages of at most `bytes` bytes, so a test crosses a
    /// body of many chunks without one of many frames.
    pub fn set_upload_chunk_for_test(&mut self, bytes: usize) {
        assert!(
            (1..=protocol::MAX_UPLOAD_CHUNK).contains(&bytes),
            "upload chunks of {bytes} bytes"
        );
        self.upload_chunk = bytes;
    }

    /// The answers one event of this process's peer completes (`Pump::next_any` reported it under `peer_id`),
    /// each checked as input. A frame that breaks the protocol, or the channel's end, breaks the process for
    /// good and answers every send still out with why.
    pub fn take(&mut self, ev: PeerEvent) -> Vec<(u64, Answer)> {
        let mut done = Vec::new();
        match ev {
            PeerEvent::Bytes(b) => self.messages.push(&b),
            PeerEvent::Closed | PeerEvent::Ended(_) => {
                let why = match self.messages.finish() {
                    Ok(()) => "the network process ended".to_owned(),
                    Err(e) => format!("the network process ended inside a message: {}", e.0),
                };
                let why = match ev {
                    PeerEvent::Ended(exit) => {
                        drop(self.peer.take());
                        let why = format!("{why} (the network process ended: {exit:?})");
                        self.set_broken(&why);
                        why
                    }
                    _ => self.break_with(why, END_GRACE),
                };
                self.answer_all(&why, &mut done);
                return done;
            }
        }
        while let Some(f) = self.messages.take() {
            match f
                .map_err(|e| format!("the network process broke the framing: {}", e.0))
                .and_then(|p| self.message(&p))
            {
                Ok(a) => done.extend(a),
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
            // The process waits on its connection, so nothing arrives from it before the connection is made.
            if let Some(c) = &self.connecting {
                let made = c.wait();
                self.hand(made);
                continue;
            }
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

    /// One message: an answer to a send that is out, or a Connect for one, which starts its
    /// connection and answers nothing yet.
    fn message(&mut self, payload: &[u8]) -> Result<Option<(u64, Answer)>, String> {
        let a = FromProcess::decode(payload)
            .map_err(|e| format!("the network process broke the protocol: {}", e.0))?;
        let (id, answer) = match a {
            FromProcess::Reply { id, reply } => (id, Ok(reply)),
            FromProcess::Error { id, error } => (id, Err(error)),
            FromProcess::Written { id } => {
                if !self.out.contains_key(&id) {
                    return Err(format!(
                        "the network process stated send {id} written, which is no send that is out"
                    ));
                }
                if !self.written.insert(id) {
                    return Err(format!(
                        "the network process stated send {id} written twice"
                    ));
                }
                return Ok(None);
            }
            FromProcess::Connect { id, cause } => {
                let Some(Out {
                    partition, peer, ..
                }) = self.out.get(&id)
                else {
                    return Err(format!(
                        "the network process asked a connection for id {id}, which is no send that is out"
                    ));
                };
                if let Some(c) = &self.connecting {
                    return Err(format!(
                        "the network process asked a connection for send {id} while the one for send {} was \
                         being made, which it waits on",
                        c.send
                    ));
                }
                if cause != protocol::ConnectCause::Job && !self.proxy_auth.may_reconnect(id) {
                    return Err(format!(
                        "the network process asked send {id} a connection for {cause:?}, though no challenge of \
                         its tunnel was answered"
                    ));
                }
                self.connecting = Some(broker::Connecting::start(
                    &self.resolver,
                    partition,
                    id,
                    cause,
                    peer.clone(),
                    self.waker.clone(),
                ));
                return Ok(None);
            }
            FromProcess::Sessions {
                connection,
                sessions,
            } => {
                self.tls_sessions.learn(connection, &sessions)?;
                return Ok(None);
            }
            FromProcess::Released { connection } => {
                self.tls_sessions.release(connection)?;
                return Ok(None);
            }
            FromProcess::ProxyAuthChallenge { id, head } => {
                self.proxy_auth_challenge(id, &head)?;
                return Ok(None);
            }
        };
        let Some(out) = self.out.remove(&id) else {
            return Err(format!(
                "the network process answered id {id}, which is no send that is out"
            ));
        };
        self.proxy_auth.end(id);
        self.written.remove(&id);
        self.record_once();
        Ok((!out.cancelled).then_some((id, answer)))
    }

    /// Send `id`'s CONNECT met a 407 whose sanitized head is `head`, which is input: a send that is out through an
    /// HTTP proxy to an https URL, and a parsed 407. The zone's controller answers it.
    ///
    /// Named residual. Not covered: the person's answer to a prompt (Chrome's LoginHandler, shown with the
    /// AuthChallengeInfo), so a challenge only the person can answer is cancelled at once. Next diff: the panel's
    /// prompt, the send waiting with its tunnel kept until the person's ProxyAuth::set_auth or cancel_auth. Its
    /// absence shows as a send through a proxy whose credentials the cache does not hold failing
    /// ERR_TUNNEL_CONNECTION_FAILED where Chrome asks the person for them.
    fn proxy_auth_challenge(&mut self, id: u64, head: &[u8]) -> Result<(), String> {
        let Some(out) = self.out.get(&id) else {
            return Err(format!(
                "the network process stated a proxy challenge for id {id}, which is no send that is out"
            ));
        };
        if !(out.url.starts_with("https:")
            && out.proxy.as_deref().is_some_and(|p| p.starts_with("http:")))
        {
            return Err(format!(
                "the network process stated a proxy challenge for send {id}, which makes no CONNECT tunnel"
            ));
        }
        let headers = HttpResponseHeaders::new(head);
        let code = headers.response_code();
        if code != 407 {
            return Err(format!(
                "the network process stated a proxy challenge for send {id} whose head has the status {code}"
            ));
        }
        let Some(answer) = self.proxy_auth.challenge(id, headers) else {
            return Err(format!(
                "the network process stated a proxy challenge for send {id}, which was handed no tunnel"
            ));
        };
        let (answer, identity) = match answer {
            proxy_auth::Answer::Prompt(_) => match &self.prompt_answer_for_test {
                Some(credentials) => (self.proxy_auth.set_auth(id, credentials), "person"),
                None => (self.proxy_auth.cancel_auth(id), "person"),
            },
            a => (a, "cache"),
        };
        let m = match answer {
            proxy_auth::Answer::Restart(proxy_authorization) => {
                if proxy_authorization.is_some() {
                    record_proxy_authorization(out, identity);
                }
                ToProcess::RestartWithAuth {
                    id,
                    proxy_authorization,
                }
            }
            proxy_auth::Answer::Fail(error) => ToProcess::ProxyAuthFailed { id, error },
            proxy_auth::Answer::Cancel => ToProcess::CancelAuth { id },
            proxy_auth::Answer::Prompt(_) => unreachable!("a prompt was cancelled above"),
        };
        self.peer
            .as_ref()
            .expect("a live process has its peer")
            .send(m.encode());
        Ok(())
    }

    /// Hands the process the connection made for its Connect, if it is made: called whenever the zone's pump
    /// was woken (`Next::Woken`), which the connection's thread does once it is done.
    pub fn connected(&mut self) {
        if let Some(made) = self.connecting.as_ref().and_then(broker::Connecting::poll) {
            self.hand(made);
        }
    }

    /// Answers the process's Connect with `made`: the socket handed beside the answer, or why there is none.
    fn hand(&mut self, made: Result<broker::Made, protocol::NoConnection>) {
        let c = self
            .connecting
            .take()
            .expect("a connection is handed once it was being made");
        let Some(peer) = &self.peer else {
            // The process broke or ended meanwhile; the socket closes here.
            return;
        };
        let Some(out) = self.out.get(&c.send) else {
            // An HTTP/2 session that stood meanwhile served the send, and the pool gave its connect job up
            // (cancel_connect_job): the socket closes here, and the pool, which asks one Connect at a time, is told.
            let why = protocol::NoConnection {
                error: ERR_ABORTED,
                why: "its send was served over another connection".to_owned(),
            };
            let m = ToProcess::Connected {
                id: c.send,
                socket: Err(why),
            };
            peer.send(m.encode());
            return;
        };
        // The broker reaches only the peer the zone decided for the send, at one of the addresses it resolved.
        let decided = &out.peer;
        assert!(
            *decided == c.peer,
            "a connection for send {} was made to {:?}, where the zone decided {decided:?}",
            c.send,
            c.peer
        );
        let socket = made.and_then(|m| -> Result<_, protocol::NoConnection> {
            let at = m.stream.peer_addr().map_err(|e| protocol::NoConnection {
                error: map_io_error(&e),
                why: format!("the connection closed: {e}"),
            })?;
            assert!(
                m.resolved.contains(&at) && at.port() == decided.port,
                "the connection for send {} reached {at}, none of {:?} its peer {decided:?} resolved to",
                c.send,
                m.resolved
            );
            let tls = if out.url.starts_with("https:") {
                let (host, port) = proxy::host_port(&out.url);
                let host = host
                    .strip_prefix('[')
                    .and_then(|h| h.strip_suffix(']'))
                    .unwrap_or(host);
                let address = match at.ip() {
                    std::net::IpAddr::V4(a) => IpAddress::from_bytes(&a.octets()),
                    std::net::IpAddr::V6(a) => IpAddress::from_bytes(&a.octets()),
                };
                let (connection, session) = self.tls_sessions.offer(
                    HostPortPair::new(host, port),
                    &out.partition,
                    out.privacy_mode,
                    &proxy::proxy_chain(out.proxy.as_deref()),
                    address,
                );
                protocol::Tls::Offer {
                    connection,
                    session,
                }
            } else {
                protocol::Tls::Cleartext
            };
            // A tunnel's first CONNECT on this connection carries the field the controller has now.
            let proxy_authorization = match out.proxy.as_deref() {
                Some(proxy) if proxy.starts_with("http:") && out.url.starts_with("https:") => {
                    let (host, port) = proxy::host_port(&out.url);
                    let host = host
                        .strip_prefix('[')
                        .and_then(|h| h.strip_suffix(']'))
                        .unwrap_or(host);
                    let field = self.proxy_auth.round(
                        c.send,
                        proxy,
                        HostPortPair::new(host, port),
                        &out.partition,
                        out.credentials,
                        c.cause,
                    );
                    field.map(|f| {
                        record_proxy_authorization(out, f.identity);
                        f.value
                    })
                }
                _ => None,
            };
            let h = peer
                .hand_off(m.stream)
                .map_err(|e| protocol::NoConnection {
                    error: map_io_error(&e),
                    why: format!("the socket could not be handed to the network process: {e}"),
                })?;
            Ok((h, tls, proxy_authorization))
        });
        let id = c.send;
        match socket {
            Ok((h, tls, proxy_authorization)) => {
                let m = ToProcess::Connected {
                    id,
                    socket: Ok(protocol::Handed {
                        socket: h.bytes.clone(),
                        tls,
                        proxy_authorization,
                    }),
                };
                peer.send_handing(m.encode(), h);
            }
            Err(why) => peer.send(
                ToProcess::Connected {
                    id,
                    socket: Err(why),
                }
                .encode(),
            ),
        }
    }

    /// Test only: every prompt is answered with `credentials`, as the person would answer the panel's prompt.
    pub fn answer_prompts_for_test(&mut self, credentials: AuthCredentials) {
        self.prompt_answer_for_test = Some(credentials);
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
        self.connecting = None;
        self.written.clear();
        for (id, out) in std::mem::take(&mut self.out) {
            self.proxy_auth.end(id);
            if !out.cancelled {
                done.push((id, Err(SendError::Network(why.to_owned()))));
            }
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
        self.set_broken(&why);
        why
    }

    /// Residual. Not covered: another network process in its place, as Chrome starts one (NetworkService's restart): every later
    /// send fails. The next diff starts one for the next send. Absence shows as a page that loads nothing behind an @NETWORKGONE.
    fn set_broken(&mut self, why: &str) {
        eprintln!(
            "[host] @NETWORKGONE {}",
            apiclient_net_stack::json_object!("why": why)
        );
        self.broken = Some(why.to_owned());
    }

    /// Test endpoints only: resolves `host:port:address` (Chromium's `--host-resolver-rules`-style triple) in `partition`, in
    /// the zone's resolver. The product never calls it.
    pub fn endpoint_for_test(&mut self, partition: &str, host_port_address: &str) {
        let mut f = host_port_address.rsplitn(3, ':');
        let (address, port, host) = (f.next(), f.next(), f.next());
        let (Some(address), Some(port), Some(host)) = (address, port, host) else {
            panic!("a test endpoint is host:port:address, not {host_port_address:?}")
        };
        let peer = broker::Peer {
            host: host.to_ascii_lowercase(),
            port: port.parse().expect("a test endpoint's port is a number"),
        };
        let address = address
            .parse()
            .expect("a test endpoint's address is an IP address");
        self.resolver
            .endpoints
            .insert((partition.to_owned(), peer), address);
    }
}

/// A send's record of a CONNECT that carried a `Proxy-Authorization` field: the identity it came from, never the
/// field (docs/net-stack-design.md §3, Recording), beside the send's `@SEND` line.
fn record_proxy_authorization(out: &Out, identity: &str) {
    eprintln!(
        "[host] @PROXY_AUTHORIZATION {{\"url\":{:?},\"proxy\":{:?},\"identity\":{:?}}}",
        out.url,
        out.proxy
            .as_deref()
            .expect("a tunnelling send has its proxy"),
        identity
    );
}
