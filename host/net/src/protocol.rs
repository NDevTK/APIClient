//! The network process protocol, version 6: a message crosses a pipe as one or more frames, each a u32
//! little-endian payload length and the payload, which is a byte saying whether another piece of the message
//! follows (1) or not (0) and the piece. A message is the magic `ACNP`, the version as a u16, a kind byte and
//! the kind's fields; an integer is little-endian, and a byte string is its u64 length and its bytes. Every Send is
//! answered by exactly one Reply or Error carrying its id; sends are answered as their transfers end, in any
//! order, so several are out at once. While a send is out the process may ask a Connect for it, each answered
//! by one Connected, which hands it a socket the zone connected (apiclient_sandbox::socket), and it states once,
//! before the answer, when every byte of the send's request is written (Written).
//!
//! Each side refuses a message that does not decode to exactly one well-formed message. The process asserts on
//! the zone's frames, which this codebase computed; the zone refuses the process's frames as input, since the
//! process parses every server's bytes and may be compromised.

use apiclient_sandbox::frame::{BadFrame, FrameBuffer, FrameReader};

use crate::{Header, Protocol, Reply, Request, SendError};

const MAGIC: &[u8; 4] = b"ACNP";
pub const VERSION: u16 = 6;

/// The largest frame payload either side writes or reads. A message of any length crosses, in as many frames
/// as its pieces need.
pub const MAX_PAYLOAD: usize = 1 << 30;

/// The longest piece of a message one frame carries: the payload less its continuation byte.
const MAX_PIECE: usize = MAX_PAYLOAD - 1;

/// The continuation byte of a frame whose piece is a message's last, and of one another piece follows.
const LAST: u8 = 0;
const MORE: u8 = 1;

/// A message from the zone to the network process.
#[derive(Debug, PartialEq, Eq)]
pub enum ToProcess {
    /// Sends `request` in the partition `partition` (the top-level site its connections belong to), its
    /// connections made through `proxy` (curl's CURLOPT_PROXY spelling) or straight to the URL's host; `peer`
    /// is the `host:port` (IPv6 bracketed) those connections reach, the proxy's or the URL's.
    Send {
        id: u64,
        partition: String,
        request: Request,
        proxy: Option<String>,
        peer: String,
    },
    /// The answer to the Connect for send `id`: the bytes of the connected socket's hand-off, whose socket
    /// arrives beside them, or why the zone made no connection.
    Connected {
        id: u64,
        socket: Result<Vec<u8>, String>,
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
    /// Send `id` needs a new connection: the zone connects one to the peer it decided for that send.
    Connect {
        id: u64,
    },
    /// Every byte of send `id`'s request, its head and its body, has been handed to the connection's transport,
    /// so nothing of it remains for the process to send but what the transport holds. At most once per send,
    /// before its Reply or Error; a send that ends before all of it was written has none.
    Written {
        id: u64,
    },
}

const SEND: u8 = 1;
const CONNECTED: u8 = 2;
const REPLY: u8 = 0x81;
const ERROR: u8 = 0x82;
const CONNECT: u8 = 0x83;
const WRITTEN: u8 = 0x84;

struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u8) -> Writer {
        let mut w = Writer(Vec::new());
        w.0.extend_from_slice(MAGIC);
        w.0.extend_from_slice(&VERSION.to_le_bytes());
        w.0.push(kind);
        w
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u64(v.len() as u64);
        self.0.extend_from_slice(v);
    }
    fn headers(&mut self, hs: &[Header]) {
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

struct Reader<'a> {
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
    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Malformed> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }
    fn u64(&mut self) -> Result<u64, Malformed> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, Malformed> {
        let n = self.u64()?;
        let n = usize::try_from(n).map_err(|_| Malformed(format!("a byte string of {n} bytes")))?;
        Ok(self.take(n)?.to_vec())
    }
    fn string(&mut self) -> Result<String, Malformed> {
        String::from_utf8(self.bytes()?)
            .map_err(|_| Malformed("a string field is not UTF-8".to_owned()))
    }
    fn headers(&mut self) -> Result<Vec<Header>, Malformed> {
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
                request: r,
                proxy,
                peer,
            } => {
                let mut w = Writer::new(SEND);
                w.u64(*id);
                w.bytes(partition.as_bytes());
                match proxy {
                    Some(p) => {
                        w.u8(1);
                        w.bytes(p.as_bytes());
                    }
                    None => w.u8(0),
                }
                w.bytes(peer.as_bytes());
                w.bytes(r.method.as_bytes());
                w.bytes(r.url.as_bytes());
                w.headers(&r.headers);
                match &r.body {
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                    None => w.u8(0),
                }
                w.u16(r.priority_weight);
                w.frame()
            }
            ToProcess::Connected { id, socket } => {
                let mut w = Writer::new(CONNECTED);
                w.u64(*id);
                match socket {
                    Ok(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                    Err(why) => {
                        w.u8(0);
                        w.bytes(why.as_bytes());
                    }
                }
                w.frame()
            }
        }
    }

    pub fn decode(payload: &[u8]) -> Result<ToProcess, Malformed> {
        let (mut r, kind) = Reader::open(payload)?;
        let m = match kind {
            SEND => {
                let id = r.u64()?;
                let partition = r.string()?;
                let proxy = match r.u8()? {
                    0 => None,
                    1 => Some(r.string()?),
                    b => return Err(Malformed(format!("a proxy flag of {b}"))),
                };
                let peer = r.string()?;
                let method = r.string()?;
                let url = r.string()?;
                let headers = r.headers()?;
                let body = match r.u8()? {
                    0 => None,
                    1 => Some(r.bytes()?),
                    b => return Err(Malformed(format!("a body flag of {b}"))),
                };
                let priority_weight = r.u16()?;
                ToProcess::Send {
                    id,
                    partition,
                    request: Request {
                        method,
                        url,
                        headers,
                        body,
                        priority_weight,
                    },
                    proxy,
                    peer,
                }
            }
            CONNECTED => ToProcess::Connected {
                id: r.u64()?,
                socket: match r.u8()? {
                    1 => Ok(r.bytes()?),
                    0 => Err(r.string()?),
                    b => return Err(Malformed(format!("a connection flag of {b}"))),
                },
            },
            k => return Err(Malformed(format!("zone message kind {k:#x}"))),
        };
        r.end()?;
        Ok(m)
    }
}

impl FromProcess {
    pub fn id(&self) -> u64 {
        match self {
            FromProcess::Reply { id, .. }
            | FromProcess::Error { id, .. }
            | FromProcess::Connect { id }
            | FromProcess::Written { id } => *id,
        }
    }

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
                });
                w.headers(&reply.headers);
                w.headers(&reply.trailers);
                w.bytes(&reply.body);
                w.frame()
            }
            FromProcess::Error { id, error } => {
                let mut w = Writer::new(ERROR);
                w.u64(*id);
                let (k, why) = match error {
                    SendError::Refused(why) => (1, why),
                    SendError::Network(why) => (2, why),
                };
                w.u8(k);
                w.bytes(why.as_bytes());
                w.frame()
            }
            FromProcess::Connect { id } => {
                let mut w = Writer::new(CONNECT);
                w.u64(*id);
                w.frame()
            }
            FromProcess::Written { id } => {
                let mut w = Writer::new(WRITTEN);
                w.u64(*id);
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
                if !(100..=999).contains(&status) {
                    return Err(Malformed(format!("a status of {status}")));
                }
                let protocol = match r.u8()? {
                    0 => Protocol::Http10,
                    1 => Protocol::Http11,
                    2 => Protocol::H2,
                    p => return Err(Malformed(format!("protocol {p}"))),
                };
                let headers = r.headers()?;
                let trailers = r.headers()?;
                let body = r.bytes()?;
                FromProcess::Reply {
                    id,
                    reply: Reply {
                        status,
                        protocol,
                        headers,
                        trailers,
                        body,
                    },
                }
            }
            ERROR => {
                let id = r.u64()?;
                let k = r.u8()?;
                let why = r.string()?;
                let error = match k {
                    1 => SendError::Refused(why),
                    2 => SendError::Network(why),
                    k => return Err(Malformed(format!("error kind {k}"))),
                };
                FromProcess::Error { id, error }
            }
            CONNECT => FromProcess::Connect { id: r.u64()? },
            WRITTEN => FromProcess::Written { id: r.u64()? },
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
                request: Request {
                    method: "POST".into(),
                    url: "https://example.com/a".into(),
                    headers: vec![h("content-type", "text/plain"), h("x-empty", "")],
                    body: Some(b"\0body".to_vec()),
                    priority_weight: 220,
                },
                proxy: Some("http://127.0.0.1:3128".into()),
                peer: "127.0.0.1:3128".into(),
            },
            ToProcess::Connected {
                id: 7,
                socket: Ok(vec![]),
            },
            ToProcess::Connected {
                id: 8,
                socket: Err("refused".into()),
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
                    trailers: vec![],
                    body: vec![0, 1, 2],
                },
            },
            FromProcess::Error {
                id: 9,
                error: SendError::Network("reset".into()),
            },
            FromProcess::Connect { id: 8 },
            FromProcess::Written { id: 8 },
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
                trailers: vec![],
                body: vec![],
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

    /// A Send whose message is cut into frames of 7-byte pieces arrives whole, from bytes split anywhere and
    /// from a stream. Controls: the same frames less the last deliver nothing and end inside a message, and a
    /// payload with no continuation byte, another byte there, or the version 5 framing is refused.
    #[test]
    fn a_message_longer_than_one_frame_crosses() {
        let send = || ToProcess::Send {
            id: 3,
            partition: "https://example.com".into(),
            request: Request {
                method: "PUT".into(),
                url: "https://example.com/upload".into(),
                headers: vec![],
                body: Some((0..=255).collect()),
                priority_weight: 147,
            },
            proxy: None,
            peer: "example.com:443".into(),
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
}
