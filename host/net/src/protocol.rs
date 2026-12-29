//! The network process protocol, version 23: a message crosses a pipe as frames, each a u32 little-endian payload length and the payload:
//! a byte saying whether another piece of the message follows (1) or not (0), and the piece. A message is the magic `ACNP`, the version
//! as a u16, a kind byte and the kind's fields; an integer is little-endian, a byte string its u64 length and its bytes. The zone's first
//! message is one Configure. Every Send is answered by one Reply or Error carrying its id, as its transfer ends. While a send is out the
//! process may ask a Connect for it, of a connect job by its number; the zone says when it has the addresses (Resolved) and hands a
//! socket that it connected (Connected, apiclient_sandbox::socket), until the job is over (JobEnded). Written states once, before a
//! send's answer, that its whole request is written. A Send's body, if any, follows in UploadChunk messages, each in one frame, the last
//! marked. A CONNECT a proxy answers 407 states its challenge (ProxyAuthChallenge), its connection kept, and the zone answers once:
//! RestartWithAuth, CancelAuth or ProxyAuthFailed (docs/net-stack-design.md §3, HTTP authentication). A send the zone gives up (Cancel)
//! is answered too, by an Error the zone drops. Where a Send says that its body `streams`, its Reply is the head alone, and the body
//! follows in the pieces of `FromStream`, for as many bytes as the zone has room (Taken); one that is given up behind its head says no
//! more. A WebSocket has its own messages (Socket). One of either whose connection reaches a space that it was not let go to waits before a byte of
//! it goes over that (Reaches), and the zone has it go on (GoesOn) or gives it up.
//!
//! Each side refuses a message that does not decode to exactly one well-formed one. The process asserts on the zone's frames, which this
//! codebase computed; the zone refuses the process's as input, since the process parses every server's bytes.

use std::collections::BTreeMap;

use apiclient_sandbox::frame::{BadFrame, FrameBuffer, FrameReader};

use crate::address_space::{Space, Spaces};
use crate::load_timing::LoadTiming;
use crate::stream::FromStream;
use crate::web_socket::{FromSocket, ToSocket};
use crate::{Header, PrivacyMode, Protocol, Reply, Request, RequestPriority, SendError};
/// The connect handshake's types are the transport pool's, whose Connected answer and Connect question they are.
pub use apiclient_net_stack::socket::transport_client_socket_pool::{
    ConnectCause, Handed, NoConnection, Tls,
};

const MAGIC: &[u8; 4] = b"ACNP";
pub const VERSION: u16 = 23;

/// The largest frame payload either side writes or reads. A message of any length crosses, in as many frames
/// as its pieces need.
pub const MAX_PAYLOAD: usize = 1 << 30;

/// The longest piece of a message one frame carries: the payload less its continuation byte.
const MAX_PIECE: usize = MAX_PAYLOAD - 1;

/// The continuation byte of a frame whose piece is a message's last, and of one another piece follows.
const LAST: u8 = 0;
const MORE: u8 = 1;

/// An UploadChunk message's bytes other than its chunk: the magic, the version, the kind, the id, the last flag
/// and the chunk's length.
const UPLOAD_CHUNK_OVERHEAD: usize = 4 + 2 + 1 + 8 + 1 + 8;

/// The longest chunk of a body one UploadChunk carries, so that each crosses in one frame.
pub const MAX_UPLOAD_CHUNK: usize = MAX_PIECE - UPLOAD_CHUNK_OVERHEAD;

/// A request without its body: what a Send carries beside the body's kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestHead {
    pub method: String,
    pub url: String,
    pub headers: Vec<Header>,
    pub priority: RequestPriority,
    pub priority_incremental: bool,
}

impl RequestHead {
    /// `request`'s head.
    pub fn of(request: &Request) -> Self {
        Self {
            method: request.method.clone(),
            url: request.url.clone(),
            headers: request.headers.clone(),
            priority: request.priority,
            priority_incremental: request.priority_incremental,
        }
    }

    /// The request of this head and `body`.
    pub fn with_body(self, body: Option<Vec<u8>>) -> Request {
        Request {
            method: self.method,
            url: self.url,
            headers: self.headers,
            body,
            priority: self.priority,
            priority_incremental: self.priority_incremental,
        }
    }
}

/// A message from the zone to the network process.
#[derive(Debug, PartialEq, Eq)]
pub enum ToProcess {
    /// The process's settings, first and once: the roots its certificate verifier trusts beside the Chrome Root
    /// Store, each a DER certificate (CertVerifyProc's InstanceParams.additional_trust_anchors, which Chrome takes
    /// from enterprise policy), such as a test server's root or a TLS-intercepting proxy's.
    Configure {
        additional_trust_anchors: Vec<Vec<u8>>,
    },
    /// Sends `request` in the partition `partition` (the top-level site its connections belong to) at
    /// `privacy_mode`, which with the partition keys the connections and TLS sessions it may share, its
    /// connections made through `proxy` (`http://host:port` or `socks5h://host:port`) or straight to the URL's
    /// host; the zone's broker decides the peer each Connect reaches. `supports_spdy`: whether the server spoke HTTP/2 in this partition
    /// before (GetSupportsSpdy). `streams`: whether the reply's body is wanted as it comes. `spaces`: what it may reach without a question.
    /// `body_length` is None for a request with no
    /// body, else the length of its body, whose bytes follow in UploadChunk messages.
    Send {
        id: u64,
        partition: String,
        privacy_mode: PrivacyMode,
        request: RequestHead,
        body_length: Option<u64>,
        proxy: Option<String>,
        supports_spdy: bool,
        streams: bool,
        spaces: Spaces,
    },
    /// The next bytes of send `id`'s body; `last` on the body's last chunk, which only that one may leave empty.
    UploadChunk {
        id: u64,
        bytes: Vec<u8>,
        last: bool,
    },
    /// The host that `job` connects to has its addresses, and the zone connects now.
    Resolved {
        job: u64,
    },
    /// The answer to the Connect of `job`: the connection the zone made, its hand-off's bytes beside the
    /// socket, or why the zone made no connection.
    Connected {
        job: u64,
        socket: Result<Handed<Vec<u8>>, NoConnection>,
    },
    /// The zone's answer to `job`'s ProxyAuthChallenge: CONNECT again on the kept connection, carrying
    /// `proxy_authorization` (HttpProxyConnectJob's RestartWithAuthCredentials).
    RestartWithAuth {
        job: u64,
        proxy_authorization: Option<Vec<u8>>,
    },
    /// The zone's answer to `job`'s ProxyAuthChallenge when no round follows: the tunnel fails with `error`,
    /// the challenge's result.
    ProxyAuthFailed {
        job: u64,
        error: i32,
    },
    /// The zone's answer to `job`'s ProxyAuthChallenge when no identity answers it (CancelAuth): the 407 is
    /// the send's response, whose body Read refuses with ERR_TUNNEL_CONNECTION_FAILED.
    CancelAuth {
        job: u64,
    },
    /// Send `id` has no reader any more (URLLoader's disconnect, URLRequest::Cancel): it leaves the process as it stands, a
    /// request that waits for a connection never written, and one on the wire has its connection or stream closed. The
    /// process answers it ERR_ABORTED once its connect job is over, unless its answer crossed this message.
    Cancel {
        id: u64,
    },
    /// The zone has taken this many bytes of the body of send `id`, which streams.
    Taken {
        id: u64,
        bytes: u64,
    },
    /// The send or the WebSocket of a Reaches goes on over the connection that it has, and over any other to a space that is as public.
    GoesOn {
        id: u64,
    },
    /// Each connection that no send has now is closed.
    ClosesIdle,
    Socket {
        id: u64,
        message: ToSocket,
    },
}

/// A message from the network process to the zone.
#[derive(Debug, PartialEq, Eq)]
pub enum FromProcess {
    Reply {
        id: u64,
        reply: Reply,
    },
    Error {
        id: u64,
        error: SendError,
    },
    /// The connect job `job` needs a connection, for `cause`: the zone connects one to the peer it decided for `send`, which is out and
    /// which the job is for as it asks; the connection may serve another of its group. A job's number is greater than those before
    /// it, and the job asks again once its last Connect was answered.
    Connect {
        job: u64,
        send: u64,
        cause: ConnectCause,
    },
    /// `job` is over and asks no more. A connection that is being made for it is wanted no more.
    JobEnded {
        job: u64,
    },
    /// The send or the WebSocket has a connection to this space, none of its own, and waits.
    Reaches {
        id: u64,
        space: Space,
    },
    /// Every byte of send `id`'s request, its head and its body, has been handed to the connection's transport,
    /// so nothing of it remains for the process to send but what the transport holds. At most once per send,
    /// before its Reply or Error; a send that ends before all of it was written has none.
    Written {
        id: u64,
    },
    /// Sessions (SSL_SESSION_to_bytes) the TLS connection numbered `connection` made since it last stated any.
    Sessions {
        connection: u64,
        sessions: Vec<Vec<u8>>,
    },
    /// The TLS connection numbered `connection` is gone: it states no more sessions.
    Released {
        connection: u64,
    },
    /// The CONNECT of `job` met a 407, which `send` hears of: `head` is the response's head after SanitizeProxyAuth, in
    /// HttpResponseHeaders' raw form (the status line and each field line, each ended by a NUL, then a NUL). The
    /// tunnel's connection is kept until the zone answers RestartWithAuth, CancelAuth or ProxyAuthFailed, once.
    ProxyAuthChallenge {
        job: u64,
        send: u64,
        head: Vec<u8>,
    },
    /// Of the body of a send that streams, behind its Reply.
    Stream {
        id: u64,
        message: FromStream,
    },
    Socket {
        id: u64,
        message: FromSocket,
    },
}

const SEND: u8 = 1;
const CONNECTED: u8 = 2;
const UPLOAD_CHUNK: u8 = 3;
const CONFIGURE: u8 = 4;
const RESTART_WITH_AUTH: u8 = 5;
const PROXY_AUTH_FAILED: u8 = 6;
const CANCEL_AUTH: u8 = 7;
const CANCEL: u8 = 8;
const SOCKET: u8 = 9;
const RESOLVED: u8 = 10;
const TAKEN: u8 = 11;
const CLOSES_IDLE: u8 = 12;
const GOES_ON: u8 = 13;

/// A Send's body kinds.
const NO_BODY: u8 = 0;
const SIZED_BODY: u8 = 1;
const REPLY: u8 = 0x81;
const ERROR: u8 = 0x82;
const CONNECT: u8 = 0x83;
const WRITTEN: u8 = 0x84;
const SESSIONS: u8 = 0x85;
const RELEASED: u8 = 0x86;
const PROXY_AUTH_CHALLENGE: u8 = 0x87;
const FROM_SOCKET: u8 = 0x88;
const JOB_ENDED: u8 = 0x89;
const FROM_STREAM: u8 = 0x8A;
const REACHES: u8 = 0x8B;

/// A Connected's TLS kinds.
const CLEARTEXT: u8 = 0;
const OFFER: u8 = 1;

pub(crate) struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u8) -> Writer {
        let mut w = Writer(Vec::new());
        w.0.extend_from_slice(MAGIC);
        w.0.extend_from_slice(&VERSION.to_le_bytes());
        w.0.push(kind);
        w
    }
    pub(crate) fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub(crate) fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn bytes(&mut self, v: &[u8]) {
        self.u64(v.len() as u64);
        self.0.extend_from_slice(v);
    }
    pub(crate) fn optional_bytes(&mut self, v: Option<&[u8]>) {
        match v {
            Some(b) => {
                self.u8(1);
                self.bytes(b);
            }
            None => self.u8(0),
        }
    }
    pub(crate) fn error(&mut self, error: &SendError) {
        let (kind, why) = match error {
            SendError::Refused(why) => (1, why),
            SendError::Network(why) => (2, why),
        };
        self.u8(kind);
        self.bytes(why.as_bytes());
    }
    pub(crate) fn headers(&mut self, hs: &[Header]) {
        self.u64(hs.len() as u64);
        for h in hs {
            self.bytes(&h.name);
            self.bytes(&h.value);
        }
    }
    /// The message's frames.
    fn frame(self) -> Vec<u8> {
        frames_of(&self.0, MAX_PIECE)
    }
}

/// `message` as frames whose pieces are at most `max_piece` bytes, each payload its continuation byte and its
/// piece.
fn frames_of(message: &[u8], max_piece: usize) -> Vec<u8> {
    assert!(
        (1..=MAX_PIECE).contains(&max_piece),
        "a piece of {max_piece} bytes does not fit a frame of at most {MAX_PAYLOAD}"
    );
    let mut out =
        Vec::with_capacity(message.len() + (message.len() / max_piece + 1) * (LEN_BYTES + 1));
    let mut pieces = message.chunks(max_piece).peekable();
    while let Some(piece) = pieces.next() {
        let len = u32::try_from(piece.len() + 1)
            .expect("a piece of at most MAX_PIECE bytes has a u32 length");
        out.extend_from_slice(&len.to_le_bytes());
        out.push(if pieces.peek().is_some() { MORE } else { LAST });
        out.extend_from_slice(piece);
    }
    out
}

/// The frames of send `id`'s body as UploadChunk messages of at most `max_chunk` bytes, in order; a body of no
/// bytes is one empty last chunk.
pub fn upload_chunk_frames(
    id: u64,
    body: &[u8],
    max_chunk: usize,
) -> impl Iterator<Item = Vec<u8>> + '_ {
    assert!(
        (1..=MAX_UPLOAD_CHUNK).contains(&max_chunk),
        "upload chunks of {max_chunk} bytes"
    );
    let count = body.len().div_ceil(max_chunk).max(1);
    (0..count).map(move |i| {
        let chunk = &body[(i * max_chunk).min(body.len())..((i + 1) * max_chunk).min(body.len())];
        upload_chunk(id, chunk, i + 1 == count)
    })
}

/// The frame of one UploadChunk message.
fn upload_chunk(id: u64, bytes: &[u8], last: bool) -> Vec<u8> {
    assert!(
        bytes.len() <= MAX_UPLOAD_CHUNK,
        "an upload chunk of {} bytes, over MAX_UPLOAD_CHUNK",
        bytes.len()
    );
    let mut w = Writer::new(UPLOAD_CHUNK);
    w.u64(id);
    w.u8(u8::from(last));
    w.bytes(bytes);
    w.frame()
}

/// The bodies the network process joins from their UploadChunk messages, each held with what waits for it.
pub struct UploadBodies<T> {
    open: BTreeMap<u64, Joining<T>>,
}

struct Joining<T> {
    waiter: T,
    length: u64,
    bytes: Vec<u8>,
}

impl<T> Default for UploadBodies<T> {
    fn default() -> Self {
        Self {
            open: BTreeMap::new(),
        }
    }
}

impl<T> UploadBodies<T> {
    /// Send `id` stated a body of `length` bytes, which `waiter` waits for.
    pub fn expect(&mut self, id: u64, length: u64, waiter: T) {
        let capacity =
            usize::try_from(length).expect("the zone sent a body that fits this process's memory");
        let joining = Joining {
            waiter,
            length,
            bytes: Vec::with_capacity(capacity),
        };
        assert!(
            self.open.insert(id, joining).is_none(),
            "the zone sent send {id} twice"
        );
    }

    /// One chunk of send `id`'s body: its waiter and the whole body once the last chunk arrived. Every check is
    /// of the zone's own message, so a broken one is fatal.
    pub fn chunk(&mut self, id: u64, bytes: Vec<u8>, last: bool) -> Option<(T, Vec<u8>)> {
        let joining = self.open.get_mut(&id).unwrap_or_else(|| {
            panic!("the zone sent a chunk of send {id}, which has no body being sent")
        });
        assert!(
            last || !bytes.is_empty(),
            "the zone sent an empty chunk of send {id} that is not its last"
        );
        joining.bytes.extend_from_slice(&bytes);
        let got = joining.bytes.len() as u64;
        assert!(
            got <= joining.length,
            "the zone sent {got} bytes of send {id}'s body of {}",
            joining.length
        );
        if !last {
            return None;
        }
        assert_eq!(
            got, joining.length,
            "the zone ended send {id}'s body of {} bytes after {got}",
            joining.length
        );
        let joining = self.open.remove(&id).expect("the body being joined");
        Some((joining.waiter, joining.bytes))
    }

    /// Whether no body is being joined.
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }
}

/// Joins the pieces of a message as their frames arrive.
#[derive(Default)]
pub struct Pieces {
    /// The pieces of a message whose last has not arrived.
    partial: Option<Vec<u8>>,
}

impl Pieces {
    /// Takes one frame's payload: the whole message once its last piece arrived, or a refusal of a payload
    /// with no continuation byte or another byte there.
    pub fn piece(&mut self, payload: Vec<u8>) -> Result<Option<Vec<u8>>, BadFrame> {
        let Some((&more, piece)) = payload.split_first() else {
            return Err(BadFrame("a frame with no continuation byte".to_owned()));
        };
        let mut message = self.partial.take().unwrap_or_default();
        message.extend_from_slice(piece);
        match more {
            LAST => Ok(Some(message)),
            MORE => {
                self.partial = Some(message);
                Ok(None)
            }
            b => Err(BadFrame(format!("a continuation byte of {b}"))),
        }
    }

    /// Whether the channel ends between messages, not inside one.
    pub fn finish(&self) -> Result<(), BadFrame> {
        match &self.partial {
            None => Ok(()),
            Some(m) => Err(BadFrame(format!(
                "the channel ended {} bytes into a message whose last piece never came",
                m.len()
            ))),
        }
    }
}

/// Reads messages from bytes as they arrive: frames, joined into messages.
pub struct MessageBuffer {
    frames: FrameBuffer,
    pieces: Pieces,
}

impl MessageBuffer {
    pub fn push(&mut self, bytes: &[u8]) {
        self.frames.push(bytes);
    }

    /// The next whole message, a refusal of the framing, or None until more bytes arrive.
    pub fn take(&mut self) -> Option<Result<Vec<u8>, BadFrame>> {
        while let Some(frame) = self.frames.take() {
            match frame.and_then(|payload| self.pieces.piece(payload)) {
                Ok(None) => {}
                Ok(Some(message)) => return Some(Ok(message)),
                Err(e) => return Some(Err(e)),
            }
        }
        None
    }

    /// Whether the bytes ended between messages.
    pub fn finish(&self) -> Result<(), BadFrame> {
        self.frames.finish()?;
        self.pieces.finish()
    }
}

/// Why a payload did not decode.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

pub(crate) struct Reader<'a> {
    b: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        if self.b.len() < n {
            return Err(Malformed(format!(
                "the payload ends {} bytes short",
                n - self.b.len()
            )));
        }
        let (head, rest) = self.b.split_at(n);
        self.b = rest;
        Ok(head)
    }
    pub(crate) fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u16(&mut self) -> Result<u16, Malformed> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }
    pub(crate) fn u64(&mut self) -> Result<u64, Malformed> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }
    pub(crate) fn bytes(&mut self) -> Result<Vec<u8>, Malformed> {
        let n = self.u64()?;
        let n = usize::try_from(n).map_err(|_| Malformed(format!("a byte string of {n} bytes")))?;
        Ok(self.take(n)?.to_vec())
    }
    pub(crate) fn optional_bytes(&mut self, what: &str) -> Result<Option<Vec<u8>>, Malformed> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.bytes()?)),
            b => Err(Malformed(format!("{what} flag of {b}"))),
        }
    }
    pub(crate) fn string(&mut self) -> Result<String, Malformed> {
        String::from_utf8(self.bytes()?)
            .map_err(|_| Malformed("a string field is not UTF-8".to_owned()))
    }
    pub(crate) fn headers(&mut self) -> Result<Vec<Header>, Malformed> {
        let n = self.u64()?;
        // Each header is at least its two 8-byte lengths, which bounds a count before anything is allocated.
        if n > (self.b.len() / 16) as u64 {
            return Err(Malformed(format!("{n} headers in {} bytes", self.b.len())));
        }
        (0..n)
            .map(|_| {
                Ok(Header {
                    name: self.bytes()?,
                    value: self.bytes()?,
                })
            })
            .collect()
    }
    pub(crate) fn error(&mut self) -> Result<SendError, Malformed> {
        let kind = self.u8()?;
        let why = self.string()?;
        match kind {
            1 => Ok(SendError::Refused(why)),
            2 => Ok(SendError::Network(why)),
            k => Err(Malformed(format!("error kind {k}"))),
        }
    }
    pub(crate) fn flag(&mut self, what: &str) -> Result<bool, Malformed> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(Malformed(format!("{what} flag of {b}"))),
        }
    }
    pub(crate) fn space(&mut self) -> Result<Space, Malformed> {
        let of = Space::ALL.get(usize::from(self.u8()?)).copied();
        of.ok_or_else(|| Malformed("an address space past the three".to_owned()))
    }
    pub(crate) fn spaces(&mut self) -> Result<Spaces, Malformed> {
        let of = Spaces::of_bits(self.u8()?);
        of.ok_or_else(|| Malformed("address spaces past the three".to_owned()))
    }
    pub(crate) fn privacy_mode(&mut self) -> Result<PrivacyMode, Malformed> {
        PrivacyMode::ALL
            .get(usize::from(self.u8()?))
            .copied()
            .ok_or_else(|| Malformed("a privacy mode past the four".to_owned()))
    }
    /// The magic, the version and the kind byte.
    fn open(b: &'a [u8]) -> Result<(Reader<'a>, u8), Malformed> {
        let mut r = Reader { b };
        if r.take(4)? != MAGIC {
            return Err(Malformed("no ACNP magic".to_owned()));
        }
        let v = r.u16()?;
        if v != VERSION {
            return Err(Malformed(format!(
                "protocol version {v}, where this side speaks {VERSION}"
            )));
        }
        let kind = r.u8()?;
        Ok((r, kind))
    }
    fn end(self) -> Result<(), Malformed> {
        if self.b.is_empty() {
            Ok(())
        } else {
            Err(Malformed(format!(
                "{} bytes follow the message",
                self.b.len()
            )))
        }
    }
}

impl ToProcess {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            ToProcess::Send {
                id,
                partition,
                privacy_mode,
                request: r,
                body_length,
                proxy,
                supports_spdy,
                streams,
                spaces,
            } => {
                let mut w = Writer::new(SEND);
                w.u64(*id);
                w.bytes(partition.as_bytes());
                w.u8(*privacy_mode as u8);
                match proxy {
                    Some(p) => {
                        w.u8(1);
                        w.bytes(p.as_bytes());
                    }
                    None => w.u8(0),
                }
                w.bytes(r.method.as_bytes());
                w.bytes(r.url.as_bytes());
                w.headers(&r.headers);
                match body_length {
                    Some(n) => {
                        w.u8(SIZED_BODY);
                        w.u64(*n);
                    }
                    None => w.u8(NO_BODY),
                }
                w.u8(u8::from(*supports_spdy));
                w.u8(u8::from(*streams));
                w.u8(spaces.bits());
                w.u8(r.priority as u8);
                w.u8(u8::from(r.priority_incremental));
                w.frame()
            }
            ToProcess::UploadChunk { id, bytes, last } => upload_chunk(*id, bytes, *last),
            ToProcess::Configure {
                additional_trust_anchors,
            } => {
                let mut w = Writer::new(CONFIGURE);
                w.u64(additional_trust_anchors.len() as u64);
                for anchor in additional_trust_anchors {
                    w.bytes(anchor);
                }
                w.frame()
            }
            ToProcess::Resolved { job } => {
                let mut w = Writer::new(RESOLVED);
                w.u64(*job);
                w.frame()
            }
            ToProcess::Connected { job, socket } => {
                let mut w = Writer::new(CONNECTED);
                w.u64(*job);
                match socket {
                    Ok(handed) => {
                        w.u8(1);
                        w.bytes(&handed.socket);
                        match &handed.tls {
                            Tls::Cleartext => w.u8(CLEARTEXT),
                            Tls::Offer {
                                connection,
                                session,
                            } => {
                                w.u8(OFFER);
                                w.u64(*connection);
                                w.optional_bytes(session.as_deref());
                            }
                        }
                        w.optional_bytes(handed.proxy_authorization.as_deref());
                    }
                    Err(no) => {
                        w.u8(0);
                        w.0.extend_from_slice(&no.error.to_le_bytes());
                        w.bytes(no.why.as_bytes());
                    }
                }
                w.frame()
            }
            ToProcess::RestartWithAuth {
                job,
                proxy_authorization,
            } => {
                let mut w = Writer::new(RESTART_WITH_AUTH);
                w.u64(*job);
                w.optional_bytes(proxy_authorization.as_deref());
                w.frame()
            }
            ToProcess::ProxyAuthFailed { job, error } => {
                let mut w = Writer::new(PROXY_AUTH_FAILED);
                w.u64(*job);
                w.0.extend_from_slice(&error.to_le_bytes());
                w.frame()
            }
            ToProcess::CancelAuth { job } => {
                let mut w = Writer::new(CANCEL_AUTH);
                w.u64(*job);
                w.frame()
            }
            ToProcess::Cancel { id } => {
                let mut w = Writer::new(CANCEL);
                w.u64(*id);
                w.frame()
            }
            ToProcess::ClosesIdle => Writer::new(CLOSES_IDLE).frame(),
            ToProcess::GoesOn { id } => {
                let mut w = Writer::new(GOES_ON);
                w.u64(*id);
                w.frame()
            }
            ToProcess::Taken { id, bytes } => {
                let mut w = Writer::new(TAKEN);
                w.u64(*id);
                w.u64(*bytes);
                w.frame()
            }
            ToProcess::Socket { id, message } => {
                let mut w = Writer::new(SOCKET);
                w.u64(*id);
                message.write(&mut w);
                w.frame()
            }
        }
    }

    pub fn decode(payload: &[u8]) -> Result<ToProcess, Malformed> {
        let (mut r, kind) = Reader::open(payload)?;
        let m = match kind {
            CONFIGURE => {
                let n = r.u64()?;
                let mut additional_trust_anchors = Vec::new();
                for _ in 0..n {
                    additional_trust_anchors.push(r.bytes()?);
                }
                ToProcess::Configure {
                    additional_trust_anchors,
                }
            }
            SEND => {
                let id = r.u64()?;
                let partition = r.string()?;
                let privacy_mode = r.privacy_mode()?;
                let proxy = match r.u8()? {
                    0 => None,
                    1 => Some(r.string()?),
                    b => return Err(Malformed(format!("a proxy flag of {b}"))),
                };
                let method = r.string()?;
                let url = r.string()?;
                let headers = r.headers()?;
                let body_length = match r.u8()? {
                    NO_BODY => None,
                    SIZED_BODY => Some(r.u64()?),
                    b => return Err(Malformed(format!("a body kind of {b}"))),
                };
                let supports_spdy = match r.u8()? {
                    0 => false,
                    1 => true,
                    b => return Err(Malformed(format!("an HTTP/2 flag of {b}"))),
                };
                let streams = r.flag("a stream")?;
                let spaces = r.spaces()?;
                let priority = match RequestPriority::ALL.get(usize::from(r.u8()?)) {
                    Some(&p) => p,
                    None => return Err(Malformed("a request priority past HIGHEST".to_owned())),
                };
                let priority_incremental = match r.u8()? {
                    0 => false,
                    1 => true,
                    b => return Err(Malformed(format!("an incremental flag of {b}"))),
                };
                ToProcess::Send {
                    id,
                    partition,
                    privacy_mode,
                    request: RequestHead {
                        method,
                        url,
                        headers,
                        priority,
                        priority_incremental,
                    },
                    body_length,
                    proxy,
                    supports_spdy,
                    streams,
                    spaces,
                }
            }
            UPLOAD_CHUNK => {
                let id = r.u64()?;
                let last = match r.u8()? {
                    0 => false,
                    1 => true,
                    b => return Err(Malformed(format!("a last-chunk flag of {b}"))),
                };
                ToProcess::UploadChunk {
                    id,
                    last,
                    bytes: r.bytes()?,
                }
            }
            RESOLVED => ToProcess::Resolved { job: r.u64()? },
            CONNECTED => ToProcess::Connected {
                job: r.u64()?,
                socket: match r.u8()? {
                    1 => {
                        let socket = r.bytes()?;
                        let tls = match r.u8()? {
                            CLEARTEXT => Tls::Cleartext,
                            OFFER => Tls::Offer {
                                connection: r.u64()?,
                                session: r.optional_bytes("a session")?,
                            },
                            b => return Err(Malformed(format!("a TLS kind of {b}"))),
                        };
                        let proxy_authorization = r.optional_bytes("a proxy authorization")?;
                        Ok(Handed {
                            socket,
                            tls,
                            proxy_authorization,
                        })
                    }
                    0 => Err(NoConnection {
                        error: i32::from_le_bytes(r.take(4)?.try_into().expect("four bytes")),
                        why: r.string()?,
                    }),
                    b => return Err(Malformed(format!("a connection flag of {b}"))),
                },
            },
            RESTART_WITH_AUTH => ToProcess::RestartWithAuth {
                job: r.u64()?,
                proxy_authorization: r.optional_bytes("a proxy authorization")?,
            },
            PROXY_AUTH_FAILED => ToProcess::ProxyAuthFailed {
                job: r.u64()?,
                error: i32::from_le_bytes(r.take(4)?.try_into().expect("four bytes")),
            },
            CANCEL_AUTH => ToProcess::CancelAuth { job: r.u64()? },
            CANCEL => ToProcess::Cancel { id: r.u64()? },
            CLOSES_IDLE => ToProcess::ClosesIdle,
            GOES_ON => ToProcess::GoesOn { id: r.u64()? },
            TAKEN => ToProcess::Taken {
                id: r.u64()?,
                bytes: r.u64()?,
            },
            SOCKET => ToProcess::Socket {
                id: r.u64()?,
                message: ToSocket::read(&mut r)?,
            },
            k => return Err(Malformed(format!("zone message kind {k:#x}"))),
        };
        r.end()?;
        Ok(m)
    }
}

impl FromProcess {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            FromProcess::Reply { id, reply } => {
                let mut w = Writer::new(REPLY);
                w.u64(*id);
                w.u16(reply.status);
                w.u8(match reply.protocol {
                    Protocol::Http10 => 0,
                    Protocol::Http11 => 1,
                    Protocol::H2 => 2,
                    Protocol::Http09 => 3,
                });
                w.headers(&reply.headers);
                w.bytes(&reply.status_text);
                w.bytes(&reply.body);
                reply.timing.write(&mut w);
                w.u64(reply.encoded_length);
                w.u8(reply.space as u8);
                w.frame()
            }
            FromProcess::Error { id, error } => {
                let mut w = Writer::new(ERROR);
                w.u64(*id);
                w.error(error);
                w.frame()
            }
            FromProcess::JobEnded { job } => {
                let mut w = Writer::new(JOB_ENDED);
                w.u64(*job);
                w.frame()
            }
            FromProcess::Connect { job, send, cause } => {
                let mut w = Writer::new(CONNECT);
                w.u64(*job);
                w.u64(*send);
                w.u8(match cause {
                    ConnectCause::Job => 0,
                    ConnectCause::AuthReconnect => 1,
                    ConnectCause::AuthReconnectAfterClose => 2,
                });
                w.frame()
            }
            FromProcess::Reaches { id, space } => {
                let mut w = Writer::new(REACHES);
                w.u64(*id);
                w.u8(*space as u8);
                w.frame()
            }
            FromProcess::Written { id } => {
                let mut w = Writer::new(WRITTEN);
                w.u64(*id);
                w.frame()
            }
            FromProcess::Sessions {
                connection,
                sessions,
            } => {
                let mut w = Writer::new(SESSIONS);
                w.u64(*connection);
                w.u64(sessions.len() as u64);
                for session in sessions {
                    w.bytes(session);
                }
                w.frame()
            }
            FromProcess::Released { connection } => {
                let mut w = Writer::new(RELEASED);
                w.u64(*connection);
                w.frame()
            }
            FromProcess::ProxyAuthChallenge { job, send, head } => {
                let mut w = Writer::new(PROXY_AUTH_CHALLENGE);
                w.u64(*job);
                w.u64(*send);
                w.bytes(head);
                w.frame()
            }
            FromProcess::Stream { id, message } => {
                let mut w = Writer::new(FROM_STREAM);
                w.u64(*id);
                message.write(&mut w);
                w.frame()
            }
            FromProcess::Socket { id, message } => {
                let mut w = Writer::new(FROM_SOCKET);
                w.u64(*id);
                message.write(&mut w);
                w.frame()
            }
        }
    }

    pub fn decode(payload: &[u8]) -> Result<FromProcess, Malformed> {
        let (mut r, kind) = Reader::open(payload)?;
        let m = match kind {
            REPLY => {
                let id = r.u64()?;
                let status = r.u16()?;
                let protocol = match r.u8()? {
                    0 => Protocol::Http10,
                    1 => Protocol::Http11,
                    2 => Protocol::H2,
                    3 => Protocol::Http09,
                    p => return Err(Malformed(format!("protocol {p}"))),
                };
                let headers = r.headers()?;
                let status_text = r.bytes()?;
                let body = r.bytes()?;
                let timing = LoadTiming::read(&mut r)?;
                let encoded_length = r.u64()?;
                let space = r.space()?;
                FromProcess::Reply {
                    id,
                    reply: Reply {
                        status,
                        protocol,
                        headers,
                        status_text,
                        body,
                        timing,
                        encoded_length,
                        space,
                    },
                }
            }
            ERROR => {
                let id = r.u64()?;
                let error = r.error()?;
                FromProcess::Error { id, error }
            }
            JOB_ENDED => FromProcess::JobEnded { job: r.u64()? },
            CONNECT => FromProcess::Connect {
                job: r.u64()?,
                send: r.u64()?,
                cause: match r.u8()? {
                    0 => ConnectCause::Job,
                    1 => ConnectCause::AuthReconnect,
                    2 => ConnectCause::AuthReconnectAfterClose,
                    k => return Err(Malformed(format!("connect cause {k}"))),
                },
            },
            WRITTEN => FromProcess::Written { id: r.u64()? },
            REACHES => FromProcess::Reaches {
                id: r.u64()?,
                space: r.space()?,
            },
            SESSIONS => {
                let connection = r.u64()?;
                let n = r.u64()?;
                let mut sessions = Vec::new();
                for _ in 0..n {
                    sessions.push(r.bytes()?);
                }
                FromProcess::Sessions {
                    connection,
                    sessions,
                }
            }
            RELEASED => FromProcess::Released {
                connection: r.u64()?,
            },
            PROXY_AUTH_CHALLENGE => FromProcess::ProxyAuthChallenge {
                job: r.u64()?,
                send: r.u64()?,
                head: r.bytes()?,
            },
            FROM_SOCKET => FromProcess::Socket {
                id: r.u64()?,
                message: FromSocket::read(&mut r)?,
            },
            FROM_STREAM => FromProcess::Stream {
                id: r.u64()?,
                message: FromStream::read(&mut r)?,
            },
            k => return Err(Malformed(format!("process message kind {k:#x}"))),
        };
        r.end()?;
        Ok(m)
    }
}

/// The framing: a u32 length (apiclient_sandbox::frame).
pub const LEN_BYTES: usize = 4;

/// Reads messages from a blocking stream: frames, joined into messages.
pub struct MessageReader<R: std::io::Read> {
    frames: FrameReader<R>,
    pieces: Pieces,
}

impl<R: std::io::Read> MessageReader<R> {
    pub fn new(r: R) -> Self {
        MessageReader {
            frames: FrameReader::new(r, LEN_BYTES, MAX_PAYLOAD as u64),
            pieces: Pieces::default(),
        }
    }

    /// The next whole message, a refusal of the framing (the stream ending inside a message among them), or
    /// None at the stream's end between messages.
    pub fn read_message(&mut self) -> std::io::Result<Option<Result<Vec<u8>, BadFrame>>> {
        loop {
            let Some(frame) = self.frames.read_frame()? else {
                return Ok(self.pieces.finish().err().map(Err));
            };
            match frame.and_then(|payload| self.pieces.piece(payload)) {
                Ok(None) => {}
                Ok(Some(message)) => return Ok(Some(Ok(message))),
                Err(e) => return Ok(Some(Err(e))),
            }
        }
    }
}

/// A reader of either side's messages, as their bytes arrive.
pub fn messages() -> MessageBuffer {
    MessageBuffer {
        frames: FrameBuffer::new(LEN_BYTES, MAX_PAYLOAD as u64),
        pieces: Pieces::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load_timing::ConnectTiming;

    /// The message a single frame carries.
    fn payload(frame: &[u8]) -> &[u8] {
        assert_eq!(
            u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize,
            frame.len() - 4
        );
        assert_eq!(frame[4], LAST, "one frame holds the whole message");
        &frame[5..]
    }

    #[test]
    fn round_trips() {
        let h = |n: &str, v: &str| Header {
            name: n.into(),
            value: v.into(),
        };
        let to = [
            ToProcess::Send {
                id: 7,
                partition: "https://example.com".into(),
                privacy_mode: PrivacyMode::Enabled,
                request: RequestHead {
                    method: "POST".into(),
                    url: "https://example.com/a".into(),
                    headers: vec![h("content-type", "text/plain"), h("x-empty", "")],
                    priority: RequestPriority::Medium,
                    priority_incremental: true,
                },
                body_length: Some(5),
                proxy: Some("http://127.0.0.1:3128".into()),
                supports_spdy: false,
                streams: false,
                spaces: Spaces::ALL,
            },
            ToProcess::Send {
                id: 6,
                partition: "https://example.com".into(),
                privacy_mode: PrivacyMode::Disabled,
                request: RequestHead {
                    method: "GET".into(),
                    url: "https://example.com/".into(),
                    headers: vec![],
                    priority: RequestPriority::Highest,
                    priority_incremental: false,
                },
                body_length: None,
                proxy: None,
                supports_spdy: false,
                streams: false,
                spaces: Spaces::ALL,
            },
            ToProcess::Configure {
                additional_trust_anchors: vec![vec![0x30, 0x82], vec![]],
            },
            ToProcess::Configure {
                additional_trust_anchors: vec![],
            },
            ToProcess::UploadChunk {
                id: 7,
                bytes: b"\0bo".to_vec(),
                last: false,
            },
            ToProcess::UploadChunk {
                id: 7,
                bytes: vec![],
                last: true,
            },
            ToProcess::Connected {
                job: 7,
                socket: Ok(Handed {
                    socket: vec![],
                    tls: Tls::Cleartext,
                    proxy_authorization: None,
                }),
            },
            ToProcess::Connected {
                job: 9,
                socket: Ok(Handed {
                    socket: vec![1],
                    tls: Tls::Offer {
                        connection: 3,
                        session: None,
                    },
                    proxy_authorization: Some(b"Basic Zm9vOmJhcg==".to_vec()),
                }),
            },
            ToProcess::Connected {
                job: 10,
                socket: Ok(Handed {
                    socket: vec![2],
                    tls: Tls::Offer {
                        connection: 4,
                        session: Some(b"\x30\x00".to_vec()),
                    },
                    proxy_authorization: None,
                }),
            },
            ToProcess::RestartWithAuth {
                job: 9,
                proxy_authorization: Some(b"Basic Zm9vOmJhcg==".to_vec()),
            },
            ToProcess::RestartWithAuth {
                job: 9,
                proxy_authorization: None,
            },
            ToProcess::ProxyAuthFailed {
                job: 9,
                error: -407,
            },
            ToProcess::CancelAuth { job: 9 },
            ToProcess::Resolved { job: 9 },
            ToProcess::Cancel { id: 9 },
            ToProcess::ClosesIdle,
            ToProcess::GoesOn { id: 5 },
            ToProcess::Taken {
                id: 9,
                bytes: 70000,
            },
            ToProcess::Connected {
                job: 8,
                socket: Err(NoConnection {
                    error: -102,
                    why: "refused".into(),
                }),
            },
        ];
        for m in to {
            assert_eq!(ToProcess::decode(payload(&m.encode())), Ok(m));
        }
        let from = [
            FromProcess::Reply {
                id: 7,
                reply: Reply {
                    status: 200,
                    protocol: Protocol::H2,
                    headers: vec![h("set-cookie", "a=1")],
                    status_text: b"OK".to_vec(),
                    body: vec![0, 1, 2],
                    timing: LoadTiming {
                        connection: Some(ConnectTiming {
                            lookup: Some([1, 2]),
                            connect: [2, 9],
                            secure: Some(5),
                        }),
                        request_start: 10,
                        response_start: 11,
                        head_start: 12,
                    },
                    encoded_length: 3,
                    space: Space::Local,
                },
            },
            FromProcess::Error {
                id: 9,
                error: SendError::Network("reset".into()),
            },
            FromProcess::Connect {
                job: 3,
                send: 8,
                cause: ConnectCause::Job,
            },
            FromProcess::Connect {
                job: 3,
                send: 8,
                cause: ConnectCause::AuthReconnect,
            },
            FromProcess::Connect {
                job: 3,
                send: 8,
                cause: ConnectCause::AuthReconnectAfterClose,
            },
            FromProcess::JobEnded { job: 3 },
            FromProcess::Stream {
                id: 7,
                message: FromStream::Bytes(vec![1, 2]),
            },
            FromProcess::Stream {
                id: 7,
                message: FromStream::Ended(Ok(7)),
            },
            FromProcess::Stream {
                id: 7,
                message: FromStream::Ended(Err(SendError::Network("reset".into()))),
            },
            FromProcess::Written { id: 8 },
            FromProcess::Reaches {
                id: 8,
                space: Space::Loopback,
            },
            FromProcess::Sessions {
                connection: 4,
                sessions: vec![vec![0x30], vec![]],
            },
            FromProcess::Sessions {
                connection: 5,
                sessions: vec![],
            },
            FromProcess::Released { connection: 4 },
            FromProcess::ProxyAuthChallenge {
                job: 3,
                send: 9,
                head: b"HTTP/1.1 407 Proxy Authentication Required\0Proxy-Authenticate: Basic realm=\"r\"\0\0"
                    .to_vec(),
            },
        ];
        for m in from {
            assert_eq!(FromProcess::decode(payload(&m.encode())), Ok(m));
        }
    }

    /// Truncation at every length, a trailing byte, another version and an unknown kind are each refused.
    #[test]
    fn refusals() {
        let m = FromProcess::Reply {
            id: 1,
            reply: Reply {
                status: 204,
                protocol: Protocol::Http11,
                headers: vec![],
                status_text: Vec::new(),
                body: vec![],
                timing: LoadTiming::default(),
                encoded_length: 0,
                space: Space::Public,
            },
        };
        let p = payload(&m.encode()).to_vec();
        for n in 0..p.len() {
            assert!(
                FromProcess::decode(&p[..n]).is_err(),
                "a payload cut to {n} bytes decoded"
            );
        }
        let mut longer = p.clone();
        longer.push(0);
        assert!(FromProcess::decode(&longer).is_err());
        let mut other = p.clone();
        other[4] = 1;
        assert!(FromProcess::decode(&other).is_err());
        let mut kind = p;
        kind[6] = 0x99;
        assert!(FromProcess::decode(&kind).is_err());
        assert!(
            ToProcess::decode(payload(&m.encode())).is_err(),
            "a process message decoded as a zone message"
        );
    }

    /// A Sessions message cut anywhere is refused, as is one whose count promises more sessions than follow;
    /// a Connected's TLS kind and session flag past their values are refused, and the well-formed ones are the
    /// control.
    #[test]
    fn tls_refusals() {
        let m = FromProcess::Sessions {
            connection: 2,
            sessions: vec![vec![0x30, 0], vec![1]],
        };
        let p = payload(&m.encode()).to_vec();
        assert_eq!(FromProcess::decode(&p), Ok(m));
        for n in 0..p.len() {
            assert!(
                FromProcess::decode(&p[..n]).is_err(),
                "a payload cut to {n} bytes decoded"
            );
        }
        let mut more = p.clone();
        more[15] += 1;
        assert!(
            FromProcess::decode(&more).is_err(),
            "a count past the sessions that follow"
        );
        let offer = ToProcess::Connected {
            job: 1,
            socket: Ok(Handed {
                socket: vec![],
                tls: Tls::Offer {
                    connection: 2,
                    session: Some(vec![]),
                },
                proxy_authorization: None,
            }),
        };
        let p = payload(&offer.encode()).to_vec();
        assert_eq!(ToProcess::decode(&p), Ok(offer));
        // The id, the flag 1 and an empty hand-off: the TLS kind is at 7 + 8 + 1 + 8, the session flag 9 later,
        // and the proxy authorization's flag after the session's empty bytes.
        let (kind, flag) = (7 + 8 + 1 + 8, 7 + 8 + 1 + 8 + 9);
        let authorization = flag + 1 + 8;
        assert_eq!((p[kind], p[flag], p[authorization]), (OFFER, 1, 0));
        for (at, value) in [(kind, 2), (flag, 2), (authorization, 2)] {
            let mut bad = p.clone();
            bad[at] = value;
            assert!(
                ToProcess::decode(&bad).is_err(),
                "byte {at} set to {value} decoded"
            );
        }
    }

    /// A Send's privacy mode follows its partition, and its last two bytes are its priority and incremental
    /// flag: a privacy mode past the four, a priority past HIGHEST and a flag other than 0 or 1 are refused, and
    /// DISABLED with HIGHEST and 1 is the control.
    #[test]
    fn privacy_and_priority_refusals() {
        let m = ToProcess::Send {
            id: 1,
            partition: "https://a.test".into(),
            privacy_mode: PrivacyMode::Disabled,
            request: RequestHead {
                method: "GET".into(),
                url: "https://a.test/".into(),
                headers: vec![],
                priority: RequestPriority::Highest,
                priority_incremental: true,
            },
            body_length: None,
            proxy: None,
            supports_spdy: false,
            streams: false,
            spaces: Spaces::ALL,
        };
        let p = payload(&m.encode()).to_vec();
        let n = p.len();
        assert_eq!(&p[n - 2..], [5, 1]);
        assert_eq!(ToProcess::decode(&p), Ok(m));
        let mut past = p.clone();
        past[n - 2] = 6;
        assert_eq!(
            ToProcess::decode(&past),
            Err(Malformed("a request priority past HIGHEST".to_owned()))
        );
        let mut flag = p.clone();
        flag[n - 1] = 2;
        assert_eq!(
            ToProcess::decode(&flag),
            Err(Malformed("an incremental flag of 2".to_owned()))
        );
        // The magic, the version, the kind, the id and the partition's length and bytes come first.
        let at = 4 + 2 + 1 + 8 + 8 + "https://a.test".len();
        assert_eq!(p[at], PrivacyMode::Disabled as u8);
        let mut privacy = p;
        privacy[at] = 4;
        assert_eq!(
            ToProcess::decode(&privacy),
            Err(Malformed("a privacy mode past the four".to_owned()))
        );
    }

    /// A message cut into frames of 7-byte pieces arrives whole, from bytes split anywhere and from a stream.
    /// Controls: the same frames less the last deliver nothing and end inside a message, and a payload with no
    /// continuation byte, another byte there, or the version 5 framing is refused.
    #[test]
    fn a_message_longer_than_one_frame_crosses() {
        let send = || ToProcess::UploadChunk {
            id: 3,
            bytes: (0..=255).collect(),
            last: true,
        };
        let message = payload(&send().encode()).to_vec();
        let wire = frames_of(&message, 7);
        assert_eq!(wire.len(), message.len() + message.len().div_ceil(7) * 5);
        for split in [1, 3, 5, 6, 64, wire.len()] {
            let mut b = messages();
            let mut got = vec![];
            for bytes in wire.chunks(split) {
                b.push(bytes);
                while let Some(whole) = b.take() {
                    got.push(whole.expect("well framed"));
                }
            }
            assert_eq!(
                got,
                std::slice::from_ref(&message),
                "bytes split every {split}"
            );
            assert_eq!(b.finish(), Ok(()));
            assert_eq!(ToProcess::decode(&got[0]), Ok(send()));
        }
        let mut r = MessageReader::new(&wire[..]);
        assert_eq!(r.read_message().unwrap(), Some(Ok(message.clone())));
        assert_eq!(r.read_message().unwrap(), None);

        let last = wire.len() - (message.len() % 7 + 5);
        let mut b = messages();
        b.push(&wire[..last]);
        assert_eq!(b.take(), None, "a message without its last piece");
        assert!(b.finish().is_err());
        let mut r = MessageReader::new(&wire[..last]);
        assert!(matches!(r.read_message().unwrap(), Some(Err(_))));

        let mut pieces = Pieces::default();
        assert!(pieces.piece(vec![]).is_err());
        assert!(pieces.piece(vec![2, 0]).is_err());
        let v5 = [&(message.len() as u32).to_le_bytes()[..], &message].concat();
        let mut b = messages();
        b.push(&v5);
        assert!(matches!(b.take(), Some(Err(_))), "a version 5 frame");
    }

    /// The messages of a body, decoded from their frames as the process reads them and joined.
    fn join(id: u64, length: u64, wire: &[u8]) -> (Vec<u8>, usize) {
        let mut b = messages();
        b.push(wire);
        let mut bodies = UploadBodies::default();
        bodies.expect(id, length, "waiter");
        let mut chunks = 0;
        let mut whole = None;
        while let Some(m) = b.take() {
            let ToProcess::UploadChunk { id, bytes, last } =
                ToProcess::decode(&m.expect("well framed")).expect("a message decodes")
            else {
                panic!("a body crosses as chunks only");
            };
            chunks += 1;
            assert!(whole.is_none(), "a chunk after the last");
            whole = bodies.chunk(id, bytes, last);
        }
        assert!(bodies.is_empty());
        let (waiter, body) = whole.expect("the last chunk arrived");
        assert_eq!(waiter, "waiter");
        (body, chunks)
    }

    /// A body hundreds of chunks long crosses, each chunk a message of its own frame, and the joined bytes are
    /// the body's; so does a body of no bytes, as one empty last chunk. An UploadChunk's frame is its chunk and
    /// UPLOAD_CHUNK_OVERHEAD, so a chunk of MAX_UPLOAD_CHUNK bytes fills one frame exactly.
    #[test]
    fn a_body_far_larger_than_one_chunk_round_trips() {
        let body: Vec<u8> = (0..300_007u32).map(|i| (i % 251) as u8).collect();
        let wire: Vec<u8> = upload_chunk_frames(9, &body, 1000).flatten().collect();
        let (joined, chunks) = join(9, body.len() as u64, &wire);
        assert_eq!(chunks, 301);
        assert!(joined == body, "the joined body differs");

        let wire: Vec<u8> = upload_chunk_frames(4, &[], 1000).flatten().collect();
        assert_eq!(join(4, 0, &wire), (vec![], 1));

        let frame = upload_chunk(1, b"abc", true);
        assert_eq!(frame.len(), LEN_BYTES + 1 + UPLOAD_CHUNK_OVERHEAD + 3);
        assert_eq!(MAX_UPLOAD_CHUNK + UPLOAD_CHUNK_OVERHEAD, MAX_PIECE);
    }

    /// The joiner's checks of the zone's chunks, each armed.
    #[test]
    #[should_panic(expected = "which has no body being sent")]
    fn a_chunk_of_no_body() {
        UploadBodies::<()>::default().chunk(1, vec![1], true);
    }

    #[test]
    #[should_panic(expected = "that is not its last")]
    fn an_empty_chunk_before_the_last() {
        let mut bodies = UploadBodies::default();
        bodies.expect(1, 1, ());
        bodies.chunk(1, vec![], false);
    }

    #[test]
    #[should_panic(expected = "the zone sent 3 bytes of send 1's body of 2")]
    fn a_chunk_past_the_length() {
        let mut bodies = UploadBodies::default();
        bodies.expect(1, 2, ());
        bodies.chunk(1, vec![1, 2, 3], false);
    }

    #[test]
    #[should_panic(expected = "the zone ended send 1's body of 2 bytes after 1")]
    fn a_last_chunk_short_of_the_length() {
        let mut bodies = UploadBodies::default();
        bodies.expect(1, 2, ());
        bodies.chunk(1, vec![1], true);
    }
}
