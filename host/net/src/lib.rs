//! The zone's side of the send. The network stack (host/net_stack) parses every server's bytes, so it runs in its
//! own sandboxed process (host/net_process), which only the zone drives, as Chromium's network service does. The zone hands it one fully computed request, every header
//! included but those the process's HttpNetworkTransaction and HTTP/2 stream derive, and takes the reply back; this crate is that protocol and its client. apiclient-host's zone fetch
//! (host/src/fetch.rs) is its caller.

pub mod address_space;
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
pub mod load_timing;
pub mod protocol;
pub mod proxy;
pub mod proxy_auth;
pub mod server_auth;
mod server_properties;
pub mod stream;
mod tcp_connect_job;
mod tcp_socket_options;
pub mod tls_sessions;
pub mod web_socket;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use apiclient_sandbox::pump::{Next, Peer, PeerEvent, Pump};
use apiclient_sandbox::{END_GRACE, Exit, Priority, Refused, Role, Sandboxed, Spec};

use address_space::{Space, Spaces};
use apiclient_net_stack::base::auth::{AuthChallengeInfo, AuthCredentials};
use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_address::IpAddress;
#[cfg(unix)]
use apiclient_net_stack::base::net_errors_posix::map_io_error;
#[cfg(windows)]
use apiclient_net_stack::base::net_errors_win::map_io_error;
use apiclient_net_stack::http::http_response_headers::HttpResponseHeaders;
use load_timing::LoadTiming;
use protocol::{FromProcess, ToProcess};
pub use proxy_auth::CredentialState;
use stream::FromStream;
use web_socket::{FromSocket, ToSocket};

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

/// One reply: the final response's status with its text, its header fields in arrival order (Set-Cookie among them, for the zone's jar), and
/// the body decoded through its content codings. Chrome reads no trailer field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    /// Empty over HTTP/2, which has none.
    pub status_text: Vec<u8>,
    pub protocol: Protocol,
    pub headers: Vec<Header>,
    pub body: Vec<u8>,
    pub timing: LoadTiming,
    /// How long the body was before its codings, or 0 of one that streams, whose `FromStream::Ended` says it.
    pub encoded_length: u64,
    /// What the connection reached that it came over.
    pub space: Space,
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
    /// protocol or ended.
    Network(String),
}

/// One send's answer: the reply, or why there is none.
pub type Answer = Result<Reply, SendError>;

/// What the zone decided of a send's connections as it issued the send: its partition, privacy mode, URL and proxy, the
/// peer they reach, and whether the person's credentials may ride on them.
#[derive(Clone)]
struct Route {
    partition: String,
    privacy_mode: PrivacyMode,
    url: String,
    proxy: Option<String>,
    peer: broker::Peer,
    credentials: CredentialState,
    /// A WebSocket's, whose URL here is the http or https one its connection is for (ChangeWebSocketSchemeToHttpScheme).
    is_socket: bool,
}

impl Route {
    /// The HTTP proxy that its connections are CONNECT tunnels through.
    fn tunnels_through(&self) -> Option<&str> {
        let proxy = self.proxy.as_deref()?;
        let tunnels = self.is_socket || self.url.starts_with("https:");
        (proxy.starts_with("http:") && tunnels).then_some(proxy)
    }

    /// The server that a tunnel leads to and that a TLS session is of.
    fn server(&self) -> HostPortPair {
        let (host, port) = proxy::host_port(&self.url);
        let literal = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
        HostPortPair::new(literal.unwrap_or(host), port)
    }
}

/// A send that is out.
struct Out {
    route: Route,
    /// The zone gave the send up (`cancel`): its answer is dropped.
    cancelled: bool,
    streams: bool,
}

/// A WebSocket the process holds, from its `Open` to its end.
struct Socket {
    route: Route,
    told: web_socket::Told,
}

/// A connect job of the process, by the route of the send that it asked for last. Its connection may serve another of the pool's group,
/// and stand when that send has its answer.
struct Job {
    route: Route,
    cause: protocol::ConnectCause,
    /// The connection being made for its Connect, until that is answered.
    connecting: Option<broker::Connecting>,
}

/// The most connect jobs that a process may have, each of which can hold a thread: Chrome's pools have at most 512 connections to
/// servers and 256 to each proxy.
const MOST_JOBS: usize = 2048;

/// How the network process is started, each time that there is none.
struct Program {
    binary: PathBuf,
    /// Behind its name.
    args: Vec<OsString>,
    additional_trust_anchors: Vec<Vec<u8>>,
}

impl Program {
    /// A sealed process, which was told its settings.
    fn start(&self, pump: &Pump) -> Result<Peer, Refused> {
        let (chan, child_end) = apiclient_sandbox::channel();
        let args = self.args.iter().map(OsString::as_os_str);
        let args: Vec<&OsStr> = [self.binary.as_os_str()].into_iter().chain(args).collect();
        let child = Sandboxed::spawn(Spec {
            role: Role::Network,
            program: &self.binary,
            args: &args,
            env: &[],
            read: &[],
            channel: child_end,
            region: None,
            priority: Priority::UserBlocking,
        })?;
        let peer = pump.add(child, chan);
        let configure = ToProcess::Configure {
            additional_trust_anchors: self.additional_trust_anchors.clone(),
        };
        peer.send(configure.encode());
        Ok(peer)
    }
}

/// The running network process, held in the zone's pump. One that broke or ended fails the sends that were out, and the next send
/// starts another (content's network_service_instance_impl.cc, GetNetworkService), with the proxy credentials and
/// what is known of the servers kept here. Sends are issued without waiting: each is answered once, in whatever order its transfer
/// ends, through an event the zone's pump reports for this process's peer (`take`), so a server holding one reply open holds no other
/// send and no other peer.
pub struct NetProcess {
    program: Program,
    /// The process and its channel; None once it broke or ended, until the next send.
    peer: Option<Peer>,
    messages: protocol::MessageBuffer,
    next_id: u64,
    /// The sends out, by id, each answered exactly once.
    out: BTreeMap<u64, Out>,
    /// The WebSockets, by ids of the sends' numbers, and what the process told of them since `take_socket_events`.
    sockets: BTreeMap<u64, Socket>,
    socket_events: Vec<(u64, FromSocket)>,
    /// The replies whose bodies stream, by their sends, each with how many bytes the zone was told and has not taken, and what it was
    /// told of them since `take_stream_events`.
    streams: BTreeMap<u64, usize>,
    stream_events: Vec<(u64, FromStream)>,
    /// The routes of those that the zone dropped, whose Connect may be on its way.
    dropped: BTreeMap<u64, Route>,
    /// The TLS session cache and what it keeps of each TLS connection handed to the process.
    tls_sessions: tls_sessions::TlsSessions,
    /// What the zone knows of the servers.
    servers: server_properties::ServerProperties,
    /// The proxy authentication cache and each tunnelling send's controller.
    proxy_auth: proxy_auth::ProxyAuth,
    /// Test only: the person's answer to every prompt, in place of the panel's.
    /// The connect jobs whose proxy asks a person for credentials, each with the send that it is for, or none where no person is there. Those of
    /// `prompts` were not told by `take_prompts` yet.
    prompted: Option<BTreeSet<u64>>,
    prompts: Vec<(u64, u64, AuthChallengeInfo)>,
    /// The sends and the sockets that wait (`FromProcess::Reaches`), and those that `take_asked` has yet to say.
    waits: BTreeSet<u64>,
    asked: Vec<(u64, Space)>,
    /// The sends out whose request the process stated written (FromProcess::Written).
    written: BTreeSet<u64>,
    /// How the zone resolves each peer it connects.
    resolver: broker::Resolver,
    /// The process's connect jobs, by their numbers, and the number of the last.
    jobs: BTreeMap<u64, Job>,
    last_job: u64,
    /// The zone's pump, which each connection's thread wakes.
    pump: Pump,
    /// Whether the process has answered once, after which its pid is in its sandbox's list.
    answered: bool,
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
        let program = Program {
            binary: binary.to_owned(),
            args: extra.iter().map(|arg| (*arg).to_owned()).collect(),
            additional_trust_anchors: additional_trust_anchors.to_vec(),
        };
        Ok(NetProcess {
            peer: Some(program.start(pump)?),
            program,
            messages: protocol::messages(),
            next_id: 1,
            out: BTreeMap::new(),
            sockets: BTreeMap::new(),
            socket_events: Vec::new(),
            streams: BTreeMap::new(),
            stream_events: Vec::new(),
            dropped: BTreeMap::new(),
            tls_sessions: tls_sessions::TlsSessions::default(),
            servers: server_properties::ServerProperties::default(),
            proxy_auth: proxy_auth::ProxyAuth::default(),
            prompted: None,
            prompts: Vec::new(),
            waits: BTreeSet::new(),
            asked: Vec::new(),
            written: BTreeSet::new(),
            resolver: broker::Resolver::default(),
            jobs: BTreeMap::new(),
            last_job: 0,
            pump: pump.clone(),
            answered: false,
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
            None => panic!("the network process broke and was ended"),
        }
    }

    /// Sends `request` in the network partition `partition` (Fetch §2.7 Network partition keys: here the
    /// top-level site) at `privacy_mode`, whose connections and TLS sessions no other partition or privacy mode
    /// shares, carrying the person's proxy credentials only where `credentials` says, and answers the id its
    /// answer carries; Err at once where there is no process and the system starts none.
    ///
    /// Named residual. Not covered: an end for a wire that stays silent. Next diff ends a send whose head has not begun within Firefox's
    /// `network.http.response.timeout` (Chrome has none), graded a decline. Its absence shows as a request whose server never answers
    /// staying out.
    pub fn issue(
        &mut self,
        partition: &str,
        privacy_mode: PrivacyMode,
        request: &Request,
        credentials: CredentialState,
    ) -> Result<u64, SendError> {
        let how = (false, Spaces::ALL);
        self.send(partition, privacy_mode, request, credentials, how)
    }

    /// `issue` of a request whose reply is answered with an empty body once its head is there, and whose body comes in pieces behind that
    /// (`take_stream_events`).
    pub fn issue_streaming(
        &mut self,
        partition: &str,
        privacy_mode: PrivacyMode,
        request: &Request,
        credentials: CredentialState,
    ) -> Result<u64, SendError> {
        let how = (true, Spaces::ALL);
        self.send(partition, privacy_mode, request, credentials, how)
    }

    /// Either of the two. A request whose connection reaches none of these `spaces` waits there for `goes_on`, or for `cancel`: `take_asked`.
    pub fn send(
        &mut self,
        partition: &str,
        privacy_mode: PrivacyMode,
        request: &Request,
        credentials: CredentialState,
        (streams, spaces): (bool, Spaces),
    ) -> Result<u64, SendError> {
        if request.url.len() > MAX_URL_CHARS {
            return Err(SendError::Refused(format!(
                "a URL of {} characters, over Chromium's url::kMaxURLChars of {MAX_URL_CHARS}",
                request.url.len()
            )));
        }
        self.start_again().map_err(SendError::Network)?;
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
            supports_spdy: self.servers.supports_spdy(&request.url, partition),
            streams,
            spaces,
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
                route: Route {
                    partition: partition.to_owned(),
                    privacy_mode,
                    url: request.url.clone(),
                    proxy,
                    peer,
                    credentials,
                    is_socket: false,
                },
                cancelled: false,
                streams,
            },
        );
        Ok(id)
    }

    /// Opens the WebSocket `open`, whose proxy is decided here, and answers the id its events carry
    /// (`take_socket_events`); an error at once where the process broke earlier.
    pub fn open_socket(
        &mut self,
        mut open: web_socket::Open,
        credentials: CredentialState,
    ) -> Result<u64, String> {
        self.start_again()?;
        let id = self.next_id;
        self.next_id += 1;
        open.proxy = match self.proxies.route(&open.url) {
            proxy::Route::Direct => None,
            proxy::Route::Proxy(p) => Some(p),
        };
        let url = open
            .url
            .strip_prefix("ws")
            .map(|rest| format!("http{rest}"))
            .expect("a WebSocket's URL is a ws or wss one");
        let route = Route {
            partition: open.partition.clone(),
            privacy_mode: open.privacy_mode,
            peer: broker::Peer::of(&url, open.proxy.as_deref()),
            url,
            proxy: open.proxy.clone(),
            credentials,
            is_socket: true,
        };
        let told = web_socket::Told::default();
        self.sockets.insert(id, Socket { route, told });
        self.tell_socket(id, ToSocket::Open(open));
        Ok(id)
    }

    /// The sends and the WebSockets that wait at a connection to this space, none of those that they were let go to.
    pub fn take_asked(&mut self) -> Vec<(u64, Space)> {
        std::mem::take(&mut self.asked)
    }

    /// One of these goes on.
    pub fn goes_on(&mut self, id: u64) {
        if self.waits.remove(&id) {
            let peer = self.peer.as_ref();
            peer.expect("a process whose send waits has its peer")
                .send(ToProcess::GoesOn { id }.encode());
        }
    }

    fn tell_socket(&self, id: u64, message: ToSocket) {
        self.peer
            .as_ref()
            .expect("a process that holds a WebSocket has its peer")
            .send(ToProcess::Socket { id, message }.encode());
    }

    fn socket_mut(&mut self, id: u64) -> &mut Socket {
        self.sockets
            .get_mut(&id)
            .expect("a WebSocket is spoken to until its last event was taken")
    }

    /// How many bytes WebSocket `id` takes now.
    pub fn socket_room(&self, id: u64) -> usize {
        let sent = self.sockets.get(&id).map_or(0, |s| s.told.sent);
        web_socket::CAPACITY - usize::try_from(sent).expect("the zone sends within the room")
    }

    /// Sends the next piece of a message on WebSocket `id`, within its room.
    pub fn send_on_socket(
        &mut self,
        id: u64,
        kind: web_socket::MessageType,
        is_final: bool,
        bytes: Vec<u8>,
    ) {
        assert!(
            bytes.len() <= self.socket_room(id),
            "a WebSocket is sent no more than its room"
        );
        self.socket_mut(id).told.sent += bytes.len() as u64;
        self.tell_socket(
            id,
            ToSocket::Frame {
                kind,
                is_final,
                bytes,
            },
        );
    }

    /// Begins WebSocket `id`'s closing handshake, once what was sent before has gone.
    pub fn close_socket(&mut self, id: u64, code: u16, reason: String) {
        self.tell_socket(id, ToSocket::Close { code, reason });
    }

    /// The zone has taken `bytes` of the frames WebSocket `id` told, so as many more may come.
    pub fn socket_taken(&mut self, id: u64, bytes: u64) {
        let told = &mut self.socket_mut(id).told;
        told.untaken = told
            .untaken
            .checked_sub(bytes)
            .expect("the zone takes what it was told");
        self.tell_socket(id, ToSocket::Taken { bytes });
    }

    /// Ends WebSocket `id` before it is open, of which this is told as its failure.
    pub fn fail_socket(&mut self, id: u64, why: &str) {
        self.drop_socket(id);
        let message = why.to_owned();
        self.socket_events
            .push((id, FromSocket::Failed { message }));
    }

    /// Ends WebSocket `id` as it stands. No event of it follows, those not yet taken included.
    pub fn drop_socket(&mut self, id: u64) {
        self.socket_events.retain(|(of, _)| *of != id);
        if let Some(socket) = self.sockets.remove(&id) {
            self.dropped.insert(id, socket.route);
            self.waits.remove(&id);
            self.asked.retain(|(of, _)| *of != id);
            self.tell_socket(id, ToSocket::Drop);
        }
    }

    /// What the process told of its WebSockets since the last call, in order. After `Failed` or `Dropped` the
    /// WebSocket is no more.
    pub fn take_socket_events(&mut self) -> Vec<(u64, FromSocket)> {
        std::mem::take(&mut self.socket_events)
    }

    /// A WebSocket's message, held to what the process may say of it.
    fn socket_message(&mut self, id: u64, message: FromSocket) -> Result<(), String> {
        let Some(socket) = self.sockets.get_mut(&id) else {
            // One that the zone dropped may have been told of meanwhile; any other id is no WebSocket's.
            if id < self.next_id && !self.out.contains_key(&id) {
                return Ok(());
            }
            return Err(format!(
                "the network process told of a WebSocket {id}, which is none"
            ));
        };
        socket.told.check(&message)?;
        if matches!(
            message,
            FromSocket::Failed { .. } | FromSocket::Dropped { .. }
        ) {
            self.sockets.remove(&id);
            self.proxy_auth.end(id);
        }
        self.socket_events.push((id, message));
        Ok(())
    }

    /// What came of the bodies that stream since the last call, in order. After `Ended` a body is no more.
    pub fn take_stream_events(&mut self) -> Vec<(u64, FromStream)> {
        std::mem::take(&mut self.stream_events)
    }

    /// The zone has taken `bytes` of what it was told of the body of send `id`, so as many more may come.
    pub fn stream_taken(&mut self, id: u64, bytes: usize) {
        // One that ended has its last bytes taken as well.
        if let Some(untaken) = self.streams.get_mut(&id) {
            let left = untaken.checked_sub(bytes);
            *untaken = left.expect("the zone takes what it was told");
            let bytes = bytes as u64;
            let peer = self.peer.as_ref();
            peer.expect("a process whose reply streams has its peer")
                .send(ToProcess::Taken { id, bytes }.encode());
        }
    }

    /// The body of send `id` is wanted no more. No event of it follows, those not yet taken included.
    pub fn drop_stream(&mut self, id: u64) {
        self.stream_events.retain(|(of, _)| *of != id);
        if self.streams.remove(&id).is_some() {
            let peer = self.peer.as_ref();
            peer.expect("a process whose reply streams has its peer")
                .send(ToProcess::Cancel { id }.encode());
        }
    }

    /// The next of a body that streams, which is input.
    fn stream_message(&mut self, id: u64, message: FromStream) -> Result<(), String> {
        let refuse = |why: &str| {
            Err(format!(
                "the network process told of the body of send {id}, {why}"
            ))
        };
        let Some(untaken) = self.streams.get_mut(&id) else {
            // One that the zone gave up may have been told of meanwhile.
            return match id < self.next_id && !self.out.contains_key(&id) {
                true => Ok(()),
                false => refuse("which has no head"),
            };
        };
        match &message {
            FromStream::Bytes(bytes) => {
                *untaken += bytes.len();
                if bytes.is_empty() || *untaken > stream::CAPACITY {
                    return refuse("no bytes or more than its room");
                }
            }
            FromStream::Ended(_) => {
                self.streams.remove(&id);
            }
        }
        self.stream_events.push((id, message));
        Ok(())
    }

    /// What the zone decided of a send or a WebSocket, which may ask for a connection.
    fn route(&self, id: u64) -> Option<&Route> {
        let send = self.out.get(&id).map(|out| &out.route);
        let socket = || self.sockets.get(&id).map(|socket| &socket.route);
        send.or_else(socket).or_else(|| self.dropped.get(&id))
    }

    /// Has no connection rest, and forgets the TLS sessions of all that there were: a server knows a client again by either.
    pub fn forgets(&mut self) {
        self.tls_sessions.forgets();
        if let Some(peer) = &self.peer {
            peer.send(ToProcess::ClosesIdle.encode());
        }
    }

    /// Gives up send `id`, which is out: the process ends it as it stands and no answer of it is handed on.
    pub fn cancel(&mut self, id: u64) {
        // What was made for it by now goes first, so that its request leaves as if the zone had looked in time.
        self.connected();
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
    /// each checked as input. A frame that breaks the protocol, or the channel's end, ends the process
    /// and answers every send still out with why.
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
                        record_gone(&why);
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
    /// pump through `next_any` (a test driver), while a send is out. None once a proxy asks: see `take_prompts`.
    pub fn next_answers(&mut self) -> Vec<(u64, Answer)> {
        assert!(!self.out.is_empty(), "no send is out to be answered");
        loop {
            let ev = match self.pump.next_any(None).expect("the process is a peer") {
                Next::Peer(peer, ev) => {
                    assert_eq!(Some(peer), self.peer_id(), "the pump has one peer");
                    ev
                }
                Next::Woken => {
                    self.connected();
                    continue;
                }
                next => panic!("{next:?} came of a pump that is asked for its peers"),
            };
            let done = self.take(ev);
            if !done.is_empty() || !self.prompts.is_empty() {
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
            FromProcess::Reply { id, reply } => {
                if let (Protocol::H2, Some(out)) = (reply.protocol, self.out.get(&id)) {
                    let route = &out.route;
                    self.servers.set_supports_spdy(&route.url, &route.partition);
                }
                (id, Ok(reply))
            }
            FromProcess::Error { id, error } => (id, Err(error)),
            FromProcess::Reaches { id, space } => {
                let is_out = self.out.contains_key(&id) || self.sockets.contains_key(&id);
                if !is_out || !self.waits.insert(id) {
                    return Err(format!(
                        "the network process has {id} wait, which is not under way or waits"
                    ));
                }
                let is_wanted = self.out.get(&id).is_none_or(|out| !out.cancelled);
                self.asked.extend(is_wanted.then_some((id, space)));
                return Ok(None);
            }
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
            FromProcess::Connect { job, send, cause } => {
                self.connect(job, send, cause)?;
                return Ok(None);
            }
            FromProcess::JobEnded { job } => {
                // What is being made for it closes as it comes.
                if self.jobs.remove(&job).is_none() {
                    return Err(format!(
                        "the network process ended connect job {job}, which is none"
                    ));
                }
                self.proxy_auth.end_job(job);
                if let Some(prompted) = &mut self.prompted {
                    prompted.remove(&job);
                }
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
            FromProcess::ProxyAuthChallenge { job, send, head } => {
                self.proxy_auth_challenge(job, send, &head)?;
                return Ok(None);
            }
            FromProcess::Socket { id, message } => {
                self.socket_message(id, message)?;
                return Ok(None);
            }
            FromProcess::Stream { id, message } => {
                self.stream_message(id, message)?;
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
        self.waits.remove(&id);
        self.record_once();
        if let (true, false, Ok(reply)) = (out.streams, out.cancelled, &answer) {
            if !reply.body.is_empty() {
                return Err(format!(
                    "the network process told a body in the head of send {id}"
                ));
            }
            self.streams.insert(id, 0);
        }
        Ok((!out.cancelled).then_some((id, answer)))
    }

    /// The process asks a connection for its connect job `job`, which is input: a job that has none under way, for a send that is out.
    fn connect(
        &mut self,
        job: u64,
        send: u64,
        cause: protocol::ConnectCause,
    ) -> Result<(), String> {
        let refuse = |why: &str| {
            Err(format!(
                "the network process asked a connection for its connect job {job} and send {send}, {why}"
            ))
        };
        let Some(route) = self.route(send).cloned() else {
            return refuse("which is no send that is out");
        };
        let is_known = match self.jobs.get(&job) {
            Some(of) if of.connecting.is_some() => {
                return refuse("while the last one is being made");
            }
            Some(_) => true,
            None => false,
        };
        if !is_known && (job <= self.last_job || self.jobs.len() >= MOST_JOBS) {
            return refuse("a job that is over, or one more than there may be");
        }
        if cause != protocol::ConnectCause::Job && !self.proxy_auth.may_reconnect(job) {
            return refuse("again, though no challenge of its tunnel was answered");
        }
        self.last_job = self.last_job.max(job);
        let connecting = Some(broker::Connecting::start(
            &self.resolver,
            &route.partition,
            route.peer.clone(),
            self.pump.waker(),
        ));
        let new = Job {
            route,
            cause,
            connecting,
        };
        self.jobs.insert(job, new);
        Ok(())
    }

    /// The CONNECT of `job`, which `send` hears of, met a 407 whose sanitized head is `head`, which is input: a send that is out through
    /// an HTTP proxy to an https URL, and a parsed 407. The zone's controller answers it.
    ///
    /// One that a person alone can answer waits with its tunnel until `answer_prompt`, where one is there.
    fn proxy_auth_challenge(&mut self, job: u64, send: u64, head: &[u8]) -> Result<(), String> {
        let refuse = |why: &str| {
            Err(format!(
                "the network process stated a proxy challenge of its connect job {job} for send {send}, {why}"
            ))
        };
        let Some(route) = self.route(send).cloned() else {
            return refuse("which is no send that is out");
        };
        if route.tunnels_through().is_none() {
            return refuse("which makes no CONNECT tunnel");
        }
        let headers = HttpResponseHeaders::new(head);
        if headers.response_code() != 407 {
            return refuse(&format!(
                "whose head has the status {}",
                headers.response_code()
            ));
        }
        let of = (send, route.credentials);
        let Some(answer) = self.proxy_auth.challenge(job, of, headers) else {
            return refuse("where the job was handed no tunnel");
        };
        let (answer, identity) = match answer {
            proxy_auth::Answer::Prompt(info) => match &mut self.prompted {
                None => (self.proxy_auth.cancel_auth(job), "person"),
                Some(prompted) => {
                    prompted.insert(job);
                    self.prompts.push((job, send, info));
                    return Ok(());
                }
            },
            a => (a, "cache"),
        };
        self.answer_tunnel(job, &route, answer, identity);
        Ok(())
    }

    /// From here on a person is there whom a proxy may ask.
    pub fn asks_person(&mut self) {
        self.prompted.get_or_insert_default();
    }

    /// The connect jobs whose proxy asks for credentials since the last call, each with the send that it is for, for which
    /// `answer_prompt` is owed as long as `is_prompted`.
    pub fn take_prompts(&mut self) -> Vec<(u64, u64, AuthChallengeInfo)> {
        std::mem::take(&mut self.prompts)
    }

    pub fn is_prompted(&self, job: u64) -> bool {
        self.prompted.as_ref().is_some_and(|of| of.contains(&job))
    }

    /// The person gave these for the proxy of the job, or none.
    pub fn answer_prompt(&mut self, job: u64, credentials: Option<&AuthCredentials>) {
        let prompted = self.prompted.as_mut().is_some_and(|of| of.remove(&job));
        assert!(prompted, "a proxy that asks is answered once");
        let answer = match credentials {
            Some(credentials) => self.proxy_auth.set_auth(job, credentials),
            None => self.proxy_auth.cancel_auth(job),
        };
        let route = self
            .jobs
            .get(&job)
            .expect("a job that asks lives")
            .route
            .clone();
        self.answer_tunnel(job, &route, answer, "person");
    }

    /// Tells the process what follows for the tunnel of the job. `identity`: who gave what it carries, for the record.
    fn answer_tunnel(
        &mut self,
        job: u64,
        route: &Route,
        answer: proxy_auth::Answer,
        identity: &str,
    ) {
        let m = match answer {
            proxy_auth::Answer::Restart(proxy_authorization) => {
                if proxy_authorization.is_some() {
                    record_proxy_authorization(route, identity);
                }
                ToProcess::RestartWithAuth {
                    job,
                    proxy_authorization,
                }
            }
            proxy_auth::Answer::Fail(error) => ToProcess::ProxyAuthFailed { job, error },
            proxy_auth::Answer::Cancel => ToProcess::CancelAuth { job },
            proxy_auth::Answer::Prompt(_) => unreachable!("a prompt is answered by a person"),
        };
        self.peer
            .as_ref()
            .expect("a live process has its peer")
            .send(m.encode());
    }

    /// Tells the process how far its connections are, and hands it those that are made: called whenever the zone's pump
    /// was woken (`Next::Woken`), which each connection's thread does.
    pub fn connected(&mut self) {
        let making = self.jobs.iter().filter(|(_, job)| job.connecting.is_some());
        let making: Vec<u64> = making.map(|(job, _)| *job).collect();
        for job in making {
            let of = &self.jobs[&job];
            let connecting = of.connecting.as_ref().expect("filtered on it");
            let mut made = None;
            while let Some(step) = connecting.poll() {
                match step {
                    broker::Step::Resolved => {
                        let peer = self.peer.as_ref().expect("a process with a job lives");
                        peer.send(ToProcess::Resolved { job }.encode());
                    }
                    broker::Step::Made(last) => {
                        made = Some(last);
                        break;
                    }
                }
            }
            if let Some(made) = made {
                self.hand(job, made);
            }
        }
    }

    /// Answers the Connect of `job` with `made`: the socket handed beside the answer, or why there is none.
    fn hand(&mut self, job: u64, made: Result<broker::Made, protocol::NoConnection>) {
        let of = self.jobs.get_mut(&job).expect("its connection was made");
        of.connecting = None;
        let (route, cause) = (&of.route, of.cause);
        let peer = self.peer.as_ref().expect("a process with a job lives");
        let socket = made.and_then(|m| -> Result<_, protocol::NoConnection> {
            let at = m.stream.peer_addr().map_err(|e| protocol::NoConnection {
                error: map_io_error(&e),
                why: format!("the connection closed: {e}"),
            })?;
            // The broker reaches only the peer the zone decided for the send, at one of the addresses it resolved.
            assert!(
                m.resolved.contains(&at) && at.port() == route.peer.port,
                "the connection of job {job} reached {at}, none of {:?} its peer {:?} resolved to",
                m.resolved,
                route.peer
            );
            let tls = if route.url.starts_with("https:") {
                let address = match at.ip() {
                    std::net::IpAddr::V4(a) => IpAddress::from_bytes(&a.octets()),
                    std::net::IpAddr::V6(a) => IpAddress::from_bytes(&a.octets()),
                };
                let (connection, session) = self.tls_sessions.offer(
                    route.server(),
                    &route.partition,
                    route.privacy_mode,
                    &proxy::proxy_chain(route.proxy.as_deref()),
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
            let field = route.tunnels_through().and_then(|proxy| {
                self.proxy_auth.round(
                    job,
                    proxy,
                    route.server(),
                    &route.partition,
                    route.credentials,
                    cause,
                )
            });
            let proxy_authorization = field.map(|f| {
                record_proxy_authorization(route, f.identity);
                f.value
            });
            let h = peer
                .hand_off(m.stream)
                .map_err(|e| protocol::NoConnection {
                    error: map_io_error(&e),
                    why: format!("the socket could not be handed to the network process: {e}"),
                })?;
            Ok((h, tls, proxy_authorization))
        });
        match socket {
            Ok((h, tls, proxy_authorization)) => {
                let m = ToProcess::Connected {
                    job,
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
                    job,
                    socket: Err(why),
                }
                .encode(),
            ),
        }
    }

    /// Starts another process where the last one is gone. It knows no connection and no job of that.
    fn start_again(&mut self) -> Result<(), String> {
        if self.peer.is_some() {
            return Ok(());
        }
        let peer = self.program.start(&self.pump);
        let peer = peer.map_err(|refused| format!("no network process starts: {}", refused.0))?;
        self.peer = Some(peer);
        self.messages = protocol::messages();
        self.last_job = 0;
        self.answered = false;
        Ok(())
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
        for job in std::mem::take(&mut self.jobs).into_keys() {
            self.proxy_auth.end_job(job);
        }
        self.written.clear();
        self.waits.clear();
        self.asked.clear();
        self.tls_sessions.process_ended();
        self.dropped.clear();
        for id in std::mem::take(&mut self.sockets).into_keys() {
            self.proxy_auth.end(id);
            let message = why.to_owned();
            self.socket_events
                .push((id, FromSocket::Failed { message }));
        }
        for id in std::mem::take(&mut self.streams).into_keys() {
            let error = SendError::Network(why.to_owned());
            self.stream_events.push((id, FromStream::Ended(Err(error))));
        }
        for (id, out) in std::mem::take(&mut self.out) {
            self.proxy_auth.end(id);
            if !out.cancelled {
                done.push((id, Err(SendError::Network(why.to_owned()))));
            }
        }
    }

    /// Stops trusting the process: it has `grace` to end itself, and is then killed and reaped. `why`, with how it ended.
    fn break_with(&mut self, why: String, grace: Duration) -> String {
        let exit = self
            .peer
            .take()
            .expect("the process is held until it breaks")
            .end_and_reap(grace);
        let why = format!("{why} (the network process ended: {exit:?})");
        record_gone(&why);
        why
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

/// That the network process is gone, for who reads the host's output: a browser of ours is not to lose one.
fn record_gone(why: &str) {
    eprintln!(
        "[host] @NETWORKGONE {}",
        apiclient_net_stack::json_object!("why": why)
    );
}

/// A send's record of a CONNECT that carried a `Proxy-Authorization` field: the identity it came from, never the
/// field (docs/net-stack-design.md §3, Recording), beside the send's `@SEND` line.
fn record_proxy_authorization(route: &Route, identity: &str) {
    eprintln!(
        "[host] @PROXY_AUTHORIZATION {{\"url\":{:?},\"proxy\":{:?},\"identity\":{:?}}}",
        route.url,
        route
            .proxy
            .as_deref()
            .expect("a tunnelling send has its proxy"),
        identity
    );
}
